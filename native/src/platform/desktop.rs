//! Hotkeys stay on the UI thread. Explorer and popup focus changes have their
//! own message queue and can only post actions back to the main window.
#[path = "desktop/popup.rs"]
mod popup;
use global_hotkey::{
    hotkey::{HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc, Once,
    },
    time::Duration,
};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::{
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

pub struct Desktop {
    pub warning: String,
    tray: Option<TrayWorker>,
    events: mpsc::Receiver<Signal>,
    manager: Option<GlobalHotKeyManager>,
    bindings: Vec<(HotKey, &'static str)>,
}

#[derive(Clone)]
struct Inbox {
    hwnd: isize,
    events: mpsc::Sender<Signal>,
}

enum Signal {
    Action(&'static str),
    Hotkey(u32),
}

thread_local! {
    static INBOX: RefCell<Option<Inbox>> = const { RefCell::new(None) };
}

fn deliver(signal: Signal) {
    let restore = matches!(signal, Signal::Action("show" | "settings" | "audio"));
    let hwnd = INBOX.with_borrow(|slot| {
        let inbox = slot.as_ref()?;
        inbox.events.send(signal).ok()?;
        Some(inbox.hwnd as HWND)
    });
    let Some(hwnd) = hwnd else { return };
    unsafe {
        if restore && IsIconic(hwnd) != 0 {
            ShowWindowAsync(hwnd, SW_RESTORE);
        }
        // Hidden windows receive no regular paints. Explicitly wake winit.
        PostMessageW(hwnd, WM_PAINT, 0, 0);
    }
}

// tray-icon 0.21's WM_USER_TRAYICON. Handle mouse notifications directly:
// its default handler synchronously asks Explorer for bounds on every move
// and may drop a click entirely when the overflow flyout is closing.
const WM_TRAY_CALLBACK: u32 = 6002;
const OPEN_MENU: u32 = WM_APP + 1;
const TRAY_STATE: u32 = WM_APP + 2;
const STOP_TRAY: u32 = WM_APP + 3;

unsafe extern "system" fn tray_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_NCDESTROY {
        RemoveWindowSubclass(hwnd, Some(tray_proc), id);
    }
    if msg != WM_TRAY_CALLBACK {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }
    // Let Explorer finish its button sequence before a popup takes focus.
    match lp as u32 {
        WM_RBUTTONUP | WM_CONTEXTMENU => {
            PostMessageW(hwnd, OPEN_MENU, 0, 0);
        }
        WM_LBUTTONUP => {
            popup::close();
            deliver(Signal::Action("show"));
        }
        _ => {}
    }
    0
}

struct TrayWorker {
    hwnd: HWND,
    available: Arc<AtomicBool>,
    state: mpsc::Sender<popup::Options>,
    menu: popup::Options,
}

const INITIAL: popup::Options = popup::Options {
    en: false,
    light: false,
    protected: true,
    hidden: false,
};

impl TrayWorker {
    fn start(inbox: Inbox) -> Option<Self> {
        let (ready, receiver) = mpsc::sync_channel(0);
        let (state, updates) = mpsc::channel();
        let available = Arc::new(AtomicBool::new(false));
        let live = available.clone();
        std::thread::Builder::new()
            .name("tray".into())
            .spawn(move || {
                let Ok(tray) = tray_icon() else { return };
                let hwnd = tray.window_handle();
                let main = inbox.hwnd;
                INBOX.replace(Some(inbox));
                if ready.send(hwnd as isize).is_err() {
                    return;
                }
                let mut options = INITIAL;
                unsafe {
                    // Keep the last-restore-path check off the render thread too.
                    let timer = SetTimer(hwnd, 0x4d43, 3000, None);
                    live.store(tray.rect().is_some(), Ordering::Release);
                    let mut msg = std::mem::zeroed();
                    while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                        if msg.hwnd == hwnd {
                            match msg.message {
                                STOP_TRAY => break,
                                TRAY_STATE => {
                                    if let Some(next) = updates.try_iter().last() {
                                        options = next;
                                        popup::close();
                                    }
                                    continue;
                                }
                                OPEN_MENU => {
                                    let mut current = options;
                                    current.hidden |= IsIconic(main as HWND) != 0;
                                    current.protected |=
                                        crate::platform::protected(main) != Some(false);
                                    popup::open(current);
                                    continue;
                                }
                                WM_TIMER if msg.wParam == timer => {
                                    live.store(tray.rect().is_some(), Ordering::Release);
                                    continue;
                                }
                                _ => {}
                            }
                        }
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                    KillTimer(hwnd, timer);
                }
                live.store(false, Ordering::Release);
                popup::close();
                INBOX.take();
            })
            .ok()?;
        let hwnd = receiver.recv_timeout(Duration::from_secs(1)).ok()? as HWND;
        Some(Self {
            hwnd,
            available,
            state,
            menu: INITIAL,
        })
    }

    fn update(&mut self, options: popup::Options) {
        if self.menu != options
            && self.state.send(options).is_ok()
            && unsafe { PostMessageW(self.hwnd, TRAY_STATE, 0, 0) } != 0
        {
            self.menu = options;
        }
    }
}

impl Drop for TrayWorker {
    fn drop(&mut self) {
        // Never wait for Explorer or a pending activation from the UI thread.
        unsafe {
            PostMessageW(self.hwnd, STOP_TRAY, 0, 0);
        }
    }
}

fn install_handlers() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        GlobalHotKeyEvent::set_event_handler(Some(|event: GlobalHotKeyEvent| {
            if event.state == HotKeyState::Pressed {
                deliver(Signal::Hotkey(event.id()));
            }
        }));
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
    if unsafe { SetWindowSubclass(tray.window_handle(), Some(tray_proc), 1, 0) } == 0 {
        return Err("Unable to attach tray listener".into());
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
        let (sender, events) = mpsc::channel();
        let inbox = Inbox {
            hwnd,
            events: sender,
        };
        INBOX.replace(Some(inbox.clone()));
        let tray = TrayWorker::start(inbox);
        if tray.is_none() {
            warnings.push("托盘不可用 · Tray unavailable".into());
        }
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
        Self {
            events,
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
        self.tray
            .as_ref()
            .is_some_and(|tray| tray.available.load(Ordering::Acquire))
    }

    pub fn set_tray_state(&mut self, en: bool, light: bool, protected: bool, hidden: bool) {
        let options = popup::Options {
            en,
            light,
            protected,
            hidden,
        };
        if let Some(tray) = &mut self.tray {
            tray.update(options);
        }
    }

    pub fn poll(&mut self) -> Vec<String> {
        self.events
            .try_iter()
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
    use windows_sys::w;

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
        let (sender, events) = mpsc::channel();
        INBOX.replace(Some(Inbox {
            hwnd: hwnd as isize,
            events: sender,
        }));
        Desktop {
            events,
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

    #[test]
    fn right_click_defers_focus_until_release_without_querying_explorer() {
        let main = hidden_window();
        let tray = hidden_window();
        let mut desktop = test_desktop(main);
        unsafe {
            assert_ne!(SetWindowSubclass(tray, Some(tray_proc), 2, 0), 0);
            let click = |event| SendMessageW(tray, WM_TRAY_CALLBACK, 0, event as LPARAM);
            let pending = || {
                let mut msg = std::mem::zeroed();
                PeekMessageW(&mut msg, tray, OPEN_MENU, OPEN_MENU, PM_REMOVE) != 0
            };
            for _ in 0..20 {
                click(WM_MOUSEMOVE);
                click(WM_RBUTTONDOWN);
                assert!(!pending());
                click(WM_RBUTTONUP);
                assert!(pending());
                assert!(!pending());
                assert!(desktop.poll().is_empty());
            }
            click(WM_CONTEXTMENU);
            assert!(pending());
            click(WM_LBUTTONUP);
            assert_eq!(desktop.poll(), ["show"]);
            assert_eq!(IsWindowVisible(main), 0);
            DestroyWindow(tray);
            DestroyWindow(main);
        }
    }
}
