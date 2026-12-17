//! The window's current display affinity is independent of the saved launch preference.
use std::{
    io,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::{LocalFree, HWND},
    Security::Cryptography::*,
    UI::WindowsAndMessaging::*,
};

#[path = "platform/desktop.rs"]
mod desktop;
pub use desktop::Desktop;
#[path = "platform/region.rs"]
mod region;
pub use region::select_region;

pub fn prefer_english() -> bool {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // PRIMARYLANGID strips the sublanguage (e.g. zh-CN and zh-HK).
    let lang = unsafe { GetUserDefaultUILanguage() };
    lang != 0 && (lang & 0x03ff) != 4
}

pub fn protected(hwnd: isize) -> Option<bool> {
    let mut affinity = 0;
    if hwnd == 0 || unsafe { GetWindowDisplayAffinity(hwnd as HWND, &mut affinity) } == 0 {
        return None;
    }
    match affinity {
        WDA_EXCLUDEFROMCAPTURE => Some(true),
        WDA_NONE => Some(false),
        // WDA_MONITOR can produce a black rectangle, not full exclusion.
        _ => None,
    }
}

pub fn protect(hwnd: isize, enabled: bool) -> Result<bool, String> {
    let affinity = if enabled {
        WDA_EXCLUDEFROMCAPTURE
    } else {
        WDA_NONE
    };
    if hwnd == 0 {
        return Err("无效窗口 · Invalid window".into());
    }
    if unsafe { SetWindowDisplayAffinity(hwnd as HWND, affinity) } == 0 {
        return Err(format!(
            "无法设置窗口保护 · Window protection failed ({})",
            io::Error::last_os_error()
        ));
    }
    protected(hwnd)
        .filter(|actual| *actual == enabled)
        .ok_or_else(|| "无法确认窗口保护 · Window protection unconfirmed".into())
}

/// Keep the protected redirection surface alive. SW_HIDE followed by SW_SHOW
/// can produce a black rectangle even with an affinity readback of 0x11.
pub fn cloak(hwnd: isize, hidden: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        EnableWindow, GetActiveWindow, SetActiveWindow,
    };
    let value = i32::from(hidden);
    let hwnd = hwnd as HWND;
    unsafe {
        if DwmSetWindowAttribute(
            hwnd,
            DWMWA_CLOAK as u32,
            std::ptr::from_ref(&value).cast(),
            size_of_val(&value) as u32,
        ) < 0
        {
            return false;
        }
        // A cloaked window can still have keyboard focus. The tray and
        // hotkey use separate event windows and remain available.
        EnableWindow(hwnd, i32::from(!hidden));
        if hidden && GetActiveWindow() == hwnd {
            SetActiveWindow(null_mut());
        }
    }
    true
}

/// DPAPI, scoped to the signed-in user. Never substitute cleartext on failure.
pub fn crypt(bytes: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes
            .len()
            .try_into()
            .map_err(|_| io::ErrorKind::InvalidInput)?,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB {
        cbData: 0,
        pbData: null_mut(),
    };
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        if out.pbData.is_null() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        if !encrypt {
            for i in 0..out.cbData as usize {
                out.pbData.add(i).write_volatile(0);
            }
        }
        LocalFree(out.pbData.cast());
        Ok(result)
    }
}

// A GDI region clips input and the client but Windows 11 can still compose
// a rectangular acrylic surface behind it. Keep its system curve in sync.
pub const WINDOW_RADIUS: u8 = 8;

fn round_backdrop(hwnd: isize) {
    use windows_sys::Win32::Graphics::Dwm::*;
    for (attribute, value) in [
        (DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND as u32),
        (DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE),
    ] {
        // On older systems the GDI region remains the fallback.
        unsafe {
            DwmSetWindowAttribute(
                hwnd as HWND,
                attribute as u32,
                std::ptr::from_ref(&value).cast(),
                size_of_val(&value) as u32,
            );
        }
    }
}

/// The window takes ownership of the region only when SetWindowRgn succeeds.
pub fn clip_corners(hwnd: isize, width: i32, height: i32, radius: i32) -> bool {
    use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
    if hwnd == 0 || width < radius * 2 || height < radius * 2 {
        return false;
    }
    unsafe {
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius * 2, radius * 2);
        if region.is_null() {
            return false;
        }
        if SetWindowRgn(hwnd as HWND, region, 1) == 0 {
            DeleteObject(region);
            return false;
        }
    }
    round_backdrop(hwnd);
    true
}

/// Ask DWM for Desktop Acrylic where available. Older versions keep normal alpha.
pub fn glass(hwnd: isize, enabled: bool) {
    use windows_sys::Win32::Graphics::Dwm::*;
    let style = if enabled {
        DWMSBT_TRANSIENTWINDOW
    } else {
        DWMSBT_NONE
    };
    if hwnd != 0 {
        unsafe {
            DwmSetWindowAttribute(
                hwnd as HWND,
                DWMWA_SYSTEMBACKDROP_TYPE as u32,
                std::ptr::from_ref(&style).cast(),
                size_of_val(&style) as u32,
            );
        }
        round_backdrop(hwnd);
    }
}

fn startup_command(exe: &std::path::Path) -> Result<Vec<u16>, String> {
    use std::os::windows::ffi::OsStrExt;
    let mut command = vec![b'"' as u16];
    command.extend(exe.as_os_str().encode_wide());
    command.push(b'"' as u16);
    if command.len() > 260 {
        return Err("开机启动路径过长 · Startup path too long".into());
    }
    command.push(0);
    Ok(command)
}

/// Called only from the explicit settings toggle (or its rollback).
pub fn auto_launch(on: bool) -> Result<(), String> {
    use windows_sys::w;
    use windows_sys::Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::*,
    };
    let run = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = w!("MeetingCopilotNative");
    let command = if on {
        Some(startup_command(
            &std::env::current_exe().map_err(|e| e.to_string())?,
        )?)
    } else {
        None
    };
    let error = |code| {
        format!(
            "开机启动设置失败 · Startup setting failed ({})",
            io::Error::from_raw_os_error(code as i32)
        )
    };
    unsafe {
        let mut key = null_mut();
        let status = if on {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                run,
                0,
                null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                null(),
                &mut key,
                null_mut(),
            )
        } else {
            RegOpenKeyExW(HKEY_CURRENT_USER, run, 0, KEY_SET_VALUE, &mut key)
        };
        if !on && status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        if status != ERROR_SUCCESS {
            return Err(error(status));
        }
        let result = if let Some(value) = command {
            RegSetValueExW(
                key,
                name,
                0,
                REG_SZ,
                value.as_ptr().cast(),
                size_of_val(value.as_slice()) as u32,
            )
        } else {
            RegDeleteValueW(key, name)
        };
        RegCloseKey(key);
        if result == ERROR_SUCCESS || (!on && result == ERROR_FILE_NOT_FOUND) {
            Ok(())
        } else {
            Err(error(result))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip_rejects_plaintext_and_truncation() {
        let value = "示例配置 🔐".as_bytes();
        let encrypted = crypt(value, true).unwrap();
        assert_ne!(encrypted, value);
        assert_eq!(crypt(&encrypted, false).unwrap(), value);
        assert!(crypt(value, false).is_err());
        assert!(crypt(&encrypted[..encrypted.len() / 2], false).is_err());
    }

    #[test]
    fn quoted_startup_path_is_utf16_and_terminated() {
        let path = std::path::Path::new(r"C:\资料 路径\会议助手.exe");
        let command = startup_command(path).unwrap();
        assert_eq!(
            String::from_utf16(&command).unwrap(),
            format!("\"{}\"\0", path.display())
        );
        assert!(startup_command(std::path::Path::new(&"a".repeat(259))).is_err());
    }

    #[test]
    fn absent_window_is_unverified() {
        assert_eq!(protected(0), None);
        assert!(protect(0, false).is_err());
        assert!(protect(0, true).is_err());
    }

    #[test]
    #[ignore = "requires Windows desktop composition with capture exclusion"]
    fn transparent_top_level_retains_protection_across_backdrop_changes() {
        use windows_sys::{
            w,
            Win32::Graphics::{Dwm::*, Gdi::*},
        };
        unsafe {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                w!("STATIC"),
                null(),
                WS_POPUP,
                0,
                0,
                32,
                32,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!hwnd.is_null());
            // Mirror winit's transparency setup for a regular top-level window.
            let region = CreateRectRgn(0, 0, -1, -1);
            let blur = DWM_BLURBEHIND {
                dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION,
                fEnable: 1,
                hRgnBlur: region,
                fTransitionOnMaximized: 0,
            };
            let hr = DwmEnableBlurBehindWindow(hwnd, &blur);
            DeleteObject(region);
            assert!(hr >= 0);
            let id = hwnd as isize;
            assert_eq!(protect(id, true), Ok(true));
            for enabled in [true, false] {
                glass(id, enabled);
                assert_eq!(protected(id), Some(true));
            }
            assert_eq!(protect(id, false), Ok(false));
            assert_eq!(IsWindowVisible(hwnd), 0);
            DestroyWindow(hwnd);
        }
    }
}
