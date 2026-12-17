//! Both libraries dispatch Windows events through hidden windows on the UI thread.
use global_hotkey::{
    hotkey::{HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use std::{cell::RefCell, sync::Once};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{IsIconic, PostMessageW, ShowWindow, SW_RESTORE, WM_PAINT},
};

pub struct Desktop {
    pub warning: String,
    tray: Option<TrayIcon>,
    manager: Option<GlobalHotKeyManager>,
    bindings: Vec<(HotKey, &'static str)>,
}

struct Inbox {
    hwnd: HWND,
    events: Vec<Signal>,
}

enum Signal {
    Show,
    Menu,
    Hotkey(u32),
}

// The libraries accept a handler only once. Replacing Desktop when settings
// change must replace the recipient too, without retaining an old HWND.
thread_local! {
    static INBOX: RefCell<Option<Inbox>> = const { RefCell::new(None) };
}

fn deliver(signal: Signal) {
    INBOX.with_borrow_mut(|slot| {
        let Some(inbox) = slot else { return };
        inbox.events.push(signal);
        // Hidden windows receive no regular paint notifications. Explicitly
        // queue one so winit runs the next update even with no active timer.
        unsafe {
            PostMessageW(inbox.hwnd, WM_PAINT, 0, 0);
        }
    });
}

fn install_handlers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                deliver(Signal::Hotkey(event.id()));
            }
        }));
        TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                match button {
                    MouseButton::Left => deliver(Signal::Show),
                    MouseButton::Right => deliver(Signal::Menu),
                    MouseButton::Middle => (),
                }
            }
        }));
    });
}

fn tray_icon() -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let image = image::load_from_memory(include_bytes!("../../../resources/tray/tray@2x.png"))?
        .into_rgba8();
    let (width, height) = image.dimensions();
    let icon = Icon::from_rgba(image.into_raw(), width, height)?;
    // No shell tooltip or menu. Right click opens the main window's own menu.
    Ok(TrayIconBuilder::new()
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .build()?)
}

fn parse_shortcut(value: &str) -> Option<HotKey> {
    let normalized = value
        .split('+')
        .map(str::trim)
        .map(|token| {
            if token.eq_ignore_ascii_case("Win") {
                "Super"
            } else {
                token
            }
        })
        .collect::<Vec<_>>()
        .join("+");
    let key: HotKey = normalized.parse().ok()?;
    // Do not intercept normal typing or Shift+letter outside our window.
    let function_key = key
        .key
        .to_string()
        .strip_prefix('F')
        .is_some_and(|n| n.parse::<u8>().is_ok());
    (function_key
        || key
            .mods
            .intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER))
    .then_some(key)
}

impl Desktop {
    pub fn new(hwnd: isize, toggle: &str, shot: &str) -> Self {
        install_handlers();
        let mut warnings = Vec::new();
        let tray = tray_icon()
            .map_err(|_| warnings.push("托盘不可用 · Tray unavailable".into()))
            .ok();
        let mut bindings = Vec::new();
        let manager = GlobalHotKeyManager::new()
            .map_err(|_| warnings.push("快捷键不可用 · Shortcuts unavailable".into()))
            .ok();
        if let Some(manager) = &manager {
            for (value, action) in [(toggle.trim(), "toggle"), (shot.trim(), "shot")] {
                if value.is_empty() {
                    continue;
                }
                let Some(key) = parse_shortcut(value) else {
                    warnings.push(format!(
                        "快捷键格式无效 · Use Ctrl, Alt or Win + key, or F1–F24 ({value})"
                    ));
                    continue;
                };
                if bindings.iter().any(|&(other, _)| other == key) || manager.register(key).is_err()
                {
                    warnings.push(format!(
                        "快捷键冲突或不可用 · Shortcut unavailable ({value})"
                    ));
                    continue;
                }
                bindings.push((key, action));
            }
        }
        INBOX.replace(Some(Inbox {
            hwnd: hwnd as HWND,
            events: Vec::new(),
        }));
        Self {
            warning: warnings.join("\n"),
            tray,
            manager,
            bindings,
        }
    }

    pub fn can_hide(&self) -> bool {
        self.bindings.iter().any(|(_, action)| *action == "toggle") || self.tray_available()
    }

    pub fn tray_available(&self) -> bool {
        self.tray.as_ref().and_then(TrayIcon::rect).is_some()
    }

    pub fn poll(&mut self) -> Vec<String> {
        let (hwnd, signals) = INBOX.with_borrow_mut(|slot| {
            slot.as_mut()
                .map(|inbox| (inbox.hwnd, std::mem::take(&mut inbox.events)))
                .unwrap_or_default()
        });
        let events: Vec<String> = signals
            .into_iter()
            .filter_map(|signal| match signal {
                Signal::Show => Some("show"),
                Signal::Menu => Some("tray"),
                Signal::Hotkey(id) => self
                    .bindings
                    .iter()
                    .find(|(key, _)| key.id() == id)
                    .map(|(_, action)| *action),
            })
            .map(str::to_owned)
            .collect();
        if events
            .iter()
            .any(|action| matches!(action.as_str(), "tray" | "show"))
        {
            unsafe {
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
            }
        }
        events
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        INBOX.take();
        if let Some(manager) = self.manager.as_ref() {
            for (key, _) in &self.bindings {
                let _ = manager.unregister(*key);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_do_not_capture_plain_typing() {
        for invalid in ["", "B", "Shift+F", "Space", "Ctrl+", "Ctrl+Shift+S+P"] {
            assert!(parse_shortcut(invalid).is_none());
        }
        assert_eq!(parse_shortcut("Ctrl+B"), parse_shortcut("control + KeyB"));
        assert!(parse_shortcut("Ctrl+B").is_some());
        assert!(parse_shortcut("Ctrl+Shift+S").is_some());
        assert!(parse_shortcut("Win + Alt + A").is_some());
        assert!(parse_shortcut("F8").is_some());
        assert!(parse_shortcut("Shift+F9").is_some());
    }

    #[test]
    fn queued_actions_wake_only_the_hidden_test_window() {
        use std::ptr::{null, null_mut};
        use windows_sys::{w, Win32::UI::WindowsAndMessaging::*};
        let hwnd = unsafe {
            CreateWindowExW(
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
            )
        };
        assert!(!hwnd.is_null());
        let key = parse_shortcut("Ctrl+B").unwrap();
        let mut desktop = Desktop {
            warning: String::new(),
            tray: None,
            manager: None,
            bindings: vec![(key, "toggle")],
        };
        INBOX.replace(Some(Inbox {
            hwnd,
            events: Vec::new(),
        }));
        deliver(Signal::Show);
        deliver(Signal::Menu);
        deliver(Signal::Hotkey(key.id()));
        deliver(Signal::Hotkey(key.id() + 1));
        unsafe {
            let mut msg = std::mem::zeroed();
            assert_ne!(
                PeekMessageW(&mut msg, hwnd, WM_PAINT, WM_PAINT, PM_REMOVE),
                0
            );
            assert_eq!(msg.hwnd, hwnd);
            assert_eq!(IsWindowVisible(hwnd), 0);
        }
        assert!(desktop.can_hide());
        assert_eq!(desktop.poll(), ["show", "tray", "toggle"]);
        assert!(desktop.poll().is_empty());
        desktop.bindings.clear();
        assert!(!desktop.can_hide());
        drop(desktop);
        assert!(INBOX.take().is_none());
        unsafe {
            DestroyWindow(hwnd);
        }
    }
}
