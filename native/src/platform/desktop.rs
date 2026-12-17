//! Both libraries dispatch Windows events through hidden windows on the UI thread.
#[path = "desktop/popup.rs"]
mod popup;
use global_hotkey::{
    hotkey::{HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use std::{
    cell::{Cell, RefCell},
    sync::Once,
};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            IsIconic, PostMessageW, ShowWindowAsync, SW_RESTORE, WM_CONTEXTMENU, WM_LBUTTONUP,
            WM_NCDESTROY, WM_PAINT, WM_RBUTTONDBLCLK, WM_RBUTTONDOWN, WM_RBUTTONUP,
        },
    },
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
    right_pressed: bool,
    menu: popup::Options,
    open_menu: fn(popup::Options),
}

enum Signal {
    Action(&'static str),
    Hotkey(u32),
}

// The libraries accept a handler only once. Replacing Desktop when settings
// change must replace the recipient too, without retaining an old HWND.
thread_local! {
    static INBOX: RefCell<Option<Inbox>> = const { RefCell::new(None) };
    static TRAY_CLICK_SEEN: Cell<bool> = const { Cell::new(false) };
}

fn deliver(signal: Signal) {
    let restore = matches!(signal, Signal::Action("show" | "settings" | "audio"));
    let hwnd = INBOX.with_borrow_mut(|slot| {
        let inbox = slot.as_mut()?;
        inbox.events.push(signal);
        Some(inbox.hwnd)
    });
    let Some(hwnd) = hwnd else { return };
    unsafe {
        // A minimized winit viewport can skip painting until it is restored.
        // The app handles hidden/cloaked windows itself on the next update.
        if restore && IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        // Hidden windows receive no regular paint notifications. Explicitly
        // queue one so winit runs the next update even with no active timer.
        PostMessageW(hwnd, WM_PAINT, 0, 0);
    }
}

fn tray_click(button: MouseButton, state: MouseButtonState) {
    match button {
        MouseButton::Left if state == MouseButtonState::Up => {
            popup::close();
            deliver(Signal::Action("show"));
        }
        MouseButton::Right => {
            // Windows may dismiss the overflow flyout before we see Up.
            // Also accept an Up on its own, but never reopen a menu on release.
            let down = state == MouseButtonState::Down;
            let request = INBOX.with_borrow_mut(|slot| {
                let inbox = slot.as_mut()?;
                let paired = std::mem::replace(&mut inbox.right_pressed, down) && !down;
                (!paired).then_some((inbox.open_menu, inbox.menu, inbox.hwnd))
            });
            if let Some((open, mut options, hwnd)) = request {
                options.hidden |= unsafe { IsIconic(hwnd) != 0 };
                // A protection toggle may have happened since the last egui
                // update. Never open an unprotected menu on an unknown readback.
                options.protected |= crate::platform::protected(hwnd as isize) != Some(false);
                open(options);
            }
        }
        _ => {}
    }
}

fn tray_event(event: TrayIconEvent) {
    let (button, state) = match event {
        TrayIconEvent::Click {
            button,
            button_state,
            ..
        } => (button, button_state),
        TrayIconEvent::DoubleClick { button, .. } => (button, MouseButtonState::Down),
        _ => return,
    };
    TRAY_CLICK_SEEN.set(true);
    tray_click(button, state);
}

// tray-icon 0.21's private WM_USER_TRAYICON. Its Windows handler drops the
// entire click if Explorer cannot supply the icon bounds. We use the cursor
// instead. Always run the library first, and only recover a
// missed click on this tray icon's own hidden HWND.
const WM_TRAY_CALLBACK: u32 = 6002;

unsafe extern "system" fn tray_fallback(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(tray_fallback), id);
    }
    if msg != WM_TRAY_CALLBACK {
        return DefSubclassProc(hwnd, msg, wparam, lparam);
    }
    let previous = TRAY_CLICK_SEEN.replace(false);
    let result = DefSubclassProc(hwnd, msg, wparam, lparam);
    if !TRAY_CLICK_SEEN.replace(previous) {
        match lparam as u32 {
            WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => {
                tray_click(MouseButton::Right, MouseButtonState::Down)
            }
            WM_RBUTTONUP | WM_CONTEXTMENU => tray_click(MouseButton::Right, MouseButtonState::Up),
            WM_LBUTTONUP => tray_click(MouseButton::Left, MouseButtonState::Up),
            _ => {}
        }
    }
    result
}

fn install_handlers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                deliver(Signal::Hotkey(event.id()));
            }
        }));
        TrayIconEvent::set_event_handler(Some(tray_event));
    });
}

fn tray_icon() -> Result<TrayIcon, Box<dyn std::error::Error>> {
    let image = image::load_from_memory(include_bytes!("../../../resources/tray/tray@2x.png"))?
        .into_rgba8();
    let (width, height) = image.dimensions();
    let icon = Icon::from_rgba(image.into_raw(), width, height)?;
    // No shell tooltip or system popup. The protected popup handles right click.
    let tray = TrayIconBuilder::new()
        .with_icon(icon)
        .with_menu_on_left_click(false)
        .build()?;
    // The normal TrayIconEvent handler still works if subclassing is unavailable.
    unsafe {
        SetWindowSubclass(tray.window_handle(), Some(tray_fallback), 1, 0);
    }
    Ok(tray)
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
            right_pressed: false,
            menu: popup::Options {
                en: false,
                light: false,
                protected: true,
                hidden: false,
            },
            open_menu: popup::open,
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

    pub fn set_tray_state(&mut self, en: bool, light: bool, protected: bool, hidden: bool) {
        let options = popup::Options {
            en,
            light,
            protected,
            hidden,
        };
        let changed = INBOX.with_borrow_mut(|slot| {
            slot.as_mut()
                .is_some_and(|inbox| std::mem::replace(&mut inbox.menu, options) != options)
        });
        if changed {
            popup::close();
        }
    }

    pub fn poll(&mut self) -> Vec<String> {
        let signals = INBOX.with_borrow_mut(|slot| {
            slot.as_mut()
                .map(|inbox| std::mem::take(&mut inbox.events))
                .unwrap_or_default()
        });
        signals
            .into_iter()
            .filter_map(|signal| match signal {
                Signal::Action(action) => Some(action),
                Signal::Hotkey(id) => self
                    .bindings
                    .iter()
                    .find(|(key, _)| key.id() == id)
                    .map(|(_, action)| *action),
            })
            .map(str::to_owned)
            .collect()
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        popup::close();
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
    use windows_sys::{w, Win32::UI::WindowsAndMessaging::*};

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

    pub(super) fn hidden_window() -> HWND {
        use std::ptr::{null, null_mut};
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
        hwnd
    }

    pub(super) fn test_desktop(hwnd: HWND) -> Desktop {
        INBOX.replace(Some(Inbox {
            hwnd,
            events: Vec::new(),
            right_pressed: false,
            menu: popup::Options {
                en: false,
                light: false,
                protected: true,
                hidden: false,
            },
            open_menu: |_| deliver(Signal::Action("test-open")),
        }));
        Desktop {
            warning: String::new(),
            tray: None,
            manager: None,
            bindings: Vec::new(),
        }
    }

    #[test]
    fn queued_actions_wake_only_the_hidden_test_window() {
        let hwnd = hidden_window();
        let key = parse_shortcut("Ctrl+B").unwrap();
        let mut desktop = test_desktop(hwnd);
        desktop.bindings.push((key, "toggle"));
        deliver(Signal::Action("show"));
        deliver(Signal::Action("audio"));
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
        assert_eq!(desktop.poll(), ["show", "audio", "toggle"]);
        assert!(desktop.poll().is_empty());
        desktop.bindings.clear();
        assert!(!desktop.can_hide());
        drop(desktop);
        assert!(INBOX.take().is_none());
        unsafe {
            DestroyWindow(hwnd);
        }
    }

    // Emulate the library with (wparam = 1) and without (0) a valid tray
    // rect. Neither the taskbar nor an existing application is touched.
    unsafe extern "system" fn test_tray(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        id: usize,
        _: usize,
    ) -> LRESULT {
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(test_tray), id);
        }
        if msg == WM_TRAY_CALLBACK && wparam == 1 {
            tray_event(TrayIconEvent::Click {
                id: Default::default(),
                position: Default::default(),
                rect: Default::default(),
                button: MouseButton::Right,
                button_state: if lparam as u32 == WM_RBUTTONDOWN {
                    MouseButtonState::Down
                } else {
                    MouseButtonState::Up
                },
            });
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    #[test]
    fn right_click_opens_once_even_if_explorer_loses_the_icon_bounds() {
        let main = hidden_window();
        let tray = hidden_window();
        let mut desktop = test_desktop(main);
        unsafe {
            assert_ne!(SetWindowSubclass(tray, Some(test_tray), 1, 0), 0);
            assert_ne!(SetWindowSubclass(tray, Some(tray_fallback), 2, 0), 0);
        }
        let click = |has_rect, event| unsafe {
            SendMessageW(tray, WM_TRAY_CALLBACK, has_rect, event as LPARAM)
        };
        for (down, up) in [(1, 1), (1, 0), (0, 1), (0, 0)] {
            click(down, WM_RBUTTONDOWN);
            assert_eq!(desktop.poll(), ["test-open"]);
            click(up, WM_RBUTTONUP);
            assert!(desktop.poll().is_empty());
        }
        click(0, WM_RBUTTONUP);
        click(0, WM_CONTEXTMENU);
        click(0, WM_LBUTTONDOWN);
        click(0, WM_LBUTTONUP);
        click(0, WM_MOUSEMOVE);
        click(0, WM_MBUTTONUP);
        assert_eq!(desktop.poll(), ["test-open", "test-open", "show"]);
        unsafe {
            let mut msg = std::mem::zeroed();
            assert_ne!(
                PeekMessageW(&mut msg, main, WM_PAINT, WM_PAINT, PM_REMOVE),
                0
            );
            assert_eq!(msg.hwnd, main);
            assert_eq!(IsWindowVisible(main), 0);
            DestroyWindow(tray);
            DestroyWindow(main);
        }
    }
}
