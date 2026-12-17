//! AppKit surfaces are owned by the eframe main thread. Capture behavior depends on the recording client.
use base64::{engine::general_purpose::STANDARD, Engine};
use global_hotkey::{
    hotkey::{HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use std::io;
use std::os::unix::fs::DirBuilderExt;
pub const WINDOW_RADIUS: u8 = 12;
unsafe extern "C" {
    fn mc_english() -> bool;
    fn mc_visibility(view: isize, hidden: bool) -> bool;
    fn mc_glass(view: isize, on: bool);
    fn mc_outline(view: isize) -> bool;
    fn mc_menu(flags: i32) -> i32;
    fn mc_login(on: bool) -> bool;
    fn mc_crypt(
        src: *const u8,
        n: usize,
        encrypt: bool,
        test: bool,
        dst: *mut u8,
        capacity: usize,
    ) -> isize;
    fn mc_digest(src: *const u8, n: usize, dst: *mut u8);
}
pub fn prefer_english() -> bool {
    unsafe { mc_english() }
}
pub fn crypt(bytes: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
    let mut out = vec![0; bytes.len() + 32];
    let n = unsafe {
        mc_crypt(
            bytes.as_ptr(),
            bytes.len(),
            encrypt,
            cfg!(test),
            out.as_mut_ptr(),
            out.len(),
        )
    };
    if n < 0 {
        return Err(io::Error::other("Keychain or sealed data unavailable"));
    }
    out.truncate(n as usize);
    Ok(out)
}
pub fn digest(bytes: &[u8]) -> [u8; 32] {
    let mut d = [0; 32];
    unsafe { mc_digest(bytes.as_ptr(), bytes.len(), d.as_mut_ptr()) }
    d
}
unsafe extern "C" {
    fn mc_shield(view: isize, mode: i32) -> i32;
    fn mc_present(view: isize, w: i32, h: i32);
}
fn protection_state(view: isize, mode: i32) -> Option<bool> {
    if view == 0 {
        return None;
    }
    match unsafe { mc_shield(view, mode) } {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}
pub fn protected(view: isize) -> Option<bool> {
    protection_state(view, -1)
}
pub fn protect(view: isize, enabled: bool) -> Result<bool, String> {
    protection_state(view, i32::from(enabled))
        .filter(|&state| state == enabled)
        .ok_or_else(|| "窗口保护未确认，请暂停共享 · Protection unconfirmed. Pause sharing.".into())
}
pub fn present_protected(view: isize, w: i32, h: i32) {
    if view != 0 && w > 0 && h > 0 {
        unsafe { mc_present(view, w, h) }
    }
}
pub fn cloak(view: isize, hidden: bool) -> bool {
    view != 0 && unsafe { mc_visibility(view, hidden) }
}
pub fn glass(view: isize, on: bool) {
    if view != 0 {
        unsafe { mc_glass(view, on) }
    }
}
pub fn clip_corners(view: isize, _: i32, _: i32, _: i32) -> bool {
    view != 0 && unsafe { mc_outline(view) }
}
pub fn auto_launch(on: bool) -> Result<(), String> {
    if unsafe { mc_login(on) } {
        Ok(())
    } else {
        Err("请检查系统设置中的登录项 · Check Login Items in System Settings.".into())
    }
}
pub fn select_region() -> Result<Option<String>, String> {
    let dir = std::env::temp_dir().join(format!("mc-shot-{}", uuid::Uuid::new_v4()));
    let failed = "截图失败，请检查屏幕录制权限 · Check Screen Recording permission.";
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&dir)
        .map_err(|_| failed)?;
    let path = dir.join("selection.jpg");
    let result = std::process::Command::new("/usr/sbin/screencapture")
        .args(["-i", "-s", "-x", "-t", "jpg"])
        .arg(&path)
        .status();
    let bytes = std::fs::read(&path);
    let _ = std::fs::remove_file(&path);
    let _ = std::fs::remove_dir(&dir);
    match (result, bytes) {
        (Ok(status), Ok(bytes)) if status.success() && bytes.starts_with(&[0xff, 0xd8]) => Ok(
            Some(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes))),
        ),
        (Ok(_), Err(e)) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        _ => Err(failed.into()),
    }
}

pub struct Desktop {
    pub warning: String,
    manager: Option<GlobalHotKeyManager>,
    bindings: Vec<(HotKey, &'static str)>,
    tray: bool,
    flags: i32,
}

impl Desktop {
    pub fn new(_: isize, toggle: &str, shot: &str) -> Self {
        let manager = GlobalHotKeyManager::new().ok();
        let mut bindings = Vec::new();
        let mut warnings = vec![];
        for (text, action) in [(toggle, "toggle"), (shot, "shot")] {
            if text.trim().is_empty() {
                continue;
            }
            if let Ok(key) = text.trim().parse::<HotKey>() {
                let function = key
                    .key
                    .to_string()
                    .strip_prefix('F')
                    .is_some_and(|n| n.parse::<u8>().is_ok());
                if (function
                    || key
                        .mods
                        .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER))
                    && !bindings.iter().any(|&(k, _)| k == key)
                    && manager.as_ref().is_some_and(|m| m.register(key).is_ok())
                {
                    bindings.push((key, action));
                    continue;
                }
            }
            warnings.push(format!("快捷键不可用 · Shortcut unavailable ({text})"));
        }
        Self {
            warning: warnings.join("\n"),
            manager,
            bindings,
            tray: unsafe { mc_menu(0) != 0 },
            flags: 0,
        }
    }
    pub fn tray_available(&self) -> bool {
        self.tray
    }
    pub fn can_hide(&self) -> bool {
        self.tray || self.bindings.iter().any(|(_, a)| *a == "toggle")
    }
    pub fn set_tray_state(&mut self, en: bool, _: bool, protected: bool, hidden: bool) {
        let next = i32::from(en) | (i32::from(hidden) << 1) | (i32::from(protected) << 2);
        if next != self.flags {
            self.flags = next;
            self.tray = unsafe { mc_menu(next) != 0 }
        }
    }
    pub fn poll(&mut self) -> Vec<String> {
        let mut out = vec![];
        while let Ok(e) = GlobalHotKeyEvent::receiver().try_recv() {
            if e.state == HotKeyState::Pressed {
                if let Some((_, a)) = self.bindings.iter().find(|(k, _)| k.id() == e.id()) {
                    out.push((*a).to_owned());
                }
            }
        }
        loop {
            let action = match unsafe { mc_menu(-2) } {
                1 => "show",
                2 => "hide",
                3 => "settings",
                4 => "audio",
                5 => "quit",
                6 => "protect",
                7 => "unprotect-show",
                _ => break,
            };
            out.push(action.into());
        }
        out
    }
}
impl Drop for Desktop {
    fn drop(&mut self) {
        if let Some(manager) = &self.manager {
            for (key, _) in &self.bindings {
                let _ = manager.unregister(*key);
            }
        }
        unsafe {
            mc_menu(-1);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_roundtrip_rejects_tampering() {
        let mut data = crypt(b"unit test", true).unwrap();
        assert_eq!(crypt(&data, false).unwrap(), b"unit test");
        data[12] ^= 1;
        assert!(crypt(&data, false).is_err());
        assert!(protect(0, true).is_err());
        assert_ne!(protected(0), Some(true));
    }
}
