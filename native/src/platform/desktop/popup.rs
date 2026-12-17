//! Independent top-level menu. Never expose the main window just to show it.
use super::{deliver, Signal};
use std::{
    cell::Cell,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

#[link(name = "user32")]
unsafe extern "system" {
    fn GetDpiForWindow(hwnd: HWND) -> u32;
}
const WIDTH: i32 = 160;
const HEIGHT: i32 = 140;
const ROW_HEIGHT: i32 = 30;
const INSET: i32 = 4;
const TOPS: [i32; 4] = [5, 39, 69, 105];
const DIVIDERS: [i32; 2] = [37, 102];
const CLASS: *const u16 = w!("MeetingCopilot.TrayMenu");
const MOUSE_LEAVE: u32 = 0x02a3;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Options {
    pub en: bool,
    pub light: bool,
    pub protected: bool,
    pub hidden: bool,
}

impl Options {
    fn rows(self) -> [(&'static str, &'static str, &'static str); 4] {
        let local = |zh, en| if self.en { en } else { zh };
        [
            if self.hidden {
                ("show", local("显示主窗口", "Show window"), "\u{e923}")
            } else {
                ("hide", local("隐藏主窗口", "Hide window"), "\u{e921}")
            },
            ("settings", local("设置", "Settings"), "\u{e713}"),
            ("audio", local("音频设置", "Audio settings"), "\u{e720}"),
            ("quit", local("退出", "Quit"), "\u{e7e8}"),
        ]
    }
}

#[derive(Clone, Copy)]
struct Menu {
    hwnd: HWND,
    options: Options,
    dpi: i32,
    hover: Option<usize>,
    pressed: Option<usize>,
}

thread_local! {
    static MENU: Cell<Option<Menu>> = const { Cell::new(None) };
}

fn px(dpi: i32, n: i32) -> i32 {
    (n * dpi + 48) / 96
}

fn placement(cursor: POINT, work: RECT, dpi: i32) -> RECT {
    let s = |n| px(dpi, n);
    let (width, height) = (s(WIDTH), s(HEIGHT));
    let left = (cursor.x - width)
        .min(work.right - width - s(4))
        .max(work.left + s(4));
    let above = cursor.y - height - s(6);
    let top = if above >= work.top + s(4) {
        above
    } else {
        cursor.y + s(6)
    }
    .min(work.bottom - height - s(4))
    .max(work.top + s(4));
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn hit(dpi: i32, x: i32, y: i32) -> Option<usize> {
    if !(px(dpi, INSET)..px(dpi, WIDTH - INSET)).contains(&x) {
        return None;
    }
    TOPS.iter()
        .position(|&top| (px(dpi, top)..px(dpi, top + ROW_HEIGHT)).contains(&y))
}

pub(super) fn close() {
    if let Some(menu) = MENU.take() {
        unsafe {
            DestroyWindow(menu.hwnd);
        }
    }
}

pub(super) fn open(options: Options) {
    close();
    unsafe {
        let mut cursor = zeroed();
        if GetCursorPos(&mut cursor) == 0 {
            return;
        }
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..zeroed()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..zeroed()
        };
        // This class stays registered across tray recreation and preference changes.
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            CLASS,
            null(),
            WS_POPUP,
            cursor.x,
            cursor.y,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let dpi = (GetDpiForWindow(hwnd) as i32).max(96);
        let rect = placement(cursor, info.rcWork, dpi);
        let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            rect.left,
            rect.top,
            width,
            height,
            SWP_NOACTIVATE,
        ) == 0
        {
            DestroyWindow(hwnd);
            return;
        }
        let radius = px(dpi, 16);
        let shape = CreateRoundRectRgn(0, 0, width + 1, height + 1, radius, radius);
        if !shape.is_null() && SetWindowRgn(hwnd, shape, 0) == 0 {
            DeleteObject(shape);
        }
        // No WS_VISIBLE and no painting until SetWindowDisplayAffinity and
        // its readback both confirm WDA_EXCLUDEFROMCAPTURE on this exact HWND.
        if options.protected && crate::platform::protect(hwnd as isize, true) != Ok(true) {
            DestroyWindow(hwnd);
            return;
        }
        MENU.set(Some(Menu {
            hwnd,
            options,
            dpi,
            hover: None,
            pressed: None,
        }));
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
    }
}

fn pick(menu: Menu, index: usize) {
    let action = menu.options.rows()[index].0;
    close();
    deliver(Signal::Action(action));
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let Some(mut menu) = MENU.get().filter(|menu| menu.hwnd == hwnd) else {
        return DefWindowProcW(hwnd, msg, wp, lp);
    };
    let previous = menu.hover;
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            paint(menu);
            return 0;
        }
        WM_NCDESTROY => {
            MENU.set(None);
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_CLOSE => {
            close();
            return 0;
        }
        // Never destroy the focused window during Win32 focus transfer.
        WM_KILLFOCUS | WM_CANCELMODE | WM_ACTIVATE
            if msg != WM_ACTIVATE || wp as u16 == WA_INACTIVE as u16 =>
        {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
            return 0;
        }
        WM_KEYDOWN => match wp as u16 {
            VK_ESCAPE => {
                close();
                return 0;
            }
            VK_HOME => menu.hover = Some(0),
            VK_END => menu.hover = Some(TOPS.len() - 1),
            VK_DOWN => menu.hover = Some(previous.map_or(0, |i| (i + 1) % TOPS.len())),
            VK_UP => menu.hover = Some((previous.unwrap_or(0) + TOPS.len() - 1) % TOPS.len()),
            VK_RETURN | VK_SPACE => {
                if let Some(row) = previous {
                    pick(menu, row);
                }
                return 0;
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        },
        MOUSE_LEAVE => menu.hover = None,
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let row = hit(menu.dpi, lp as i16 as i32, (lp >> 16) as i16 as i32);
            menu.hover = row;
            if msg == WM_MOUSEMOVE {
                TrackMouseEvent(&mut TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                });
            } else if msg == WM_LBUTTONDOWN {
                menu.pressed = row;
                SetCapture(hwnd);
            } else {
                if GetCapture() == hwnd {
                    ReleaseCapture();
                }
                if let Some(index) = row.filter(|_| menu.pressed == row) {
                    pick(menu, index);
                    return 0;
                }
                menu.pressed = None;
            }
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    MENU.set(Some(menu));
    if menu.hover != previous {
        InvalidateRect(hwnd, null(), 0);
    }
    0
}

unsafe fn font(height: i32, face: *const u16) -> HFONT {
    CreateFontW(
        -height,
        0,
        0,
        0,
        FW_NORMAL as i32,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        CLEARTYPE_QUALITY as u32,
        0,
        face,
    )
}

unsafe fn paint(menu: Menu) {
    let mut ps = zeroed();
    let target = BeginPaint(menu.hwnd, &mut ps);
    let s = |n| px(menu.dpi, n);
    let (w, h) = (s(WIDTH), s(HEIGHT));
    let dc = CreateCompatibleDC(target);
    let bitmap = CreateCompatibleBitmap(target, w, h);
    let old = SelectObject(dc, bitmap);
    let saved = SaveDC(dc);
    // COLORREF is BGR. Both themes have a separate hairline and a subdued icon color.
    let (bg, line, text, icon, hover, quit) = if menu.options.light {
        (0xfcfcfc, 0xdfdedd, 0x252322, 0x666361, 0xefeeed, 0x3633bd)
    } else {
        (0x242221, 0x433f3c, 0xf5f4f2, 0xc4bfba, 0x393634, 0x9693ff)
    };
    SelectObject(dc, GetStockObject(DC_BRUSH));
    SelectObject(dc, GetStockObject(DC_PEN));
    SetDCBrushColor(dc, bg);
    SetDCPenColor(dc, line);
    RoundRect(dc, 0, 0, w, h, s(16), s(16));
    for y in DIVIDERS {
        MoveToEx(dc, s(12), s(y), null_mut());
        LineTo(dc, w - s(12), s(y));
    }
    let labels = font(
        s(13),
        if menu.options.en {
            w!("Segoe UI")
        } else {
            w!("Microsoft YaHei UI")
        },
    );
    let icons = font(s(14), w!("Segoe MDL2 Assets"));
    SetBkMode(dc, TRANSPARENT as i32);
    for (i, (action, label, glyph)) in menu.options.rows().into_iter().enumerate() {
        let top = s(TOPS[i]);
        let bottom = s(TOPS[i] + ROW_HEIGHT);
        if menu.hover == Some(i) {
            SetDCBrushColor(dc, hover);
            SetDCPenColor(dc, hover);
            RoundRect(dc, s(INSET), top, w - s(INSET), bottom, s(10), s(10));
        }
        for (value, face, left, color) in [(glyph, icons, 14, icon), (label, labels, 37, text)] {
            SelectObject(dc, face);
            SetTextColor(
                dc,
                if action == "quit" && menu.hover == Some(i) {
                    quit
                } else {
                    color
                },
            );
            let mut rect = RECT {
                left: s(left),
                top,
                right: w - s(10),
                bottom,
            };
            let value: Vec<u16> = value.encode_utf16().collect();
            DrawTextW(
                dc,
                value.as_ptr(),
                value.len() as i32,
                &mut rect,
                DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );
        }
    }
    BitBlt(target, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    RestoreDC(dc, saved);
    SelectObject(dc, old);
    DeleteObject(bitmap);
    DeleteObject(labels);
    DeleteObject(icons);
    DeleteDC(dc);
    EndPaint(menu.hwnd, &ps);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{hidden_window, test_desktop};
    use super::*;

    const OPTIONS: Options = Options {
        en: false,
        light: false,
        protected: true,
        hidden: true,
    };

    #[test]
    fn position_and_targets_follow_dpi_on_negative_coordinate_monitors() {
        let work = RECT {
            left: -1920,
            top: -600,
            right: 0,
            bottom: 440,
        };
        for dpi in [96, 120, 144, 192] {
            let s = |n| px(dpi, n);
            let normal = placement(POINT { x: -400, y: 100 }, work, dpi);
            assert_eq!((normal.right, normal.bottom), (-400, 100 - s(6)));
            assert_eq!(normal.right - normal.left, s(WIDTH));
            assert_eq!(normal.bottom - normal.top, s(HEIGHT));
            let upper = placement(POINT { x: -1920, y: -599 }, work, dpi);
            assert_eq!((upper.left, upper.top), (-1920 + s(4), -599 + s(6)));
            let taskbar = placement(POINT { x: -1, y: 460 }, work, dpi);
            assert_eq!((taskbar.right, taskbar.bottom), (-s(4), 440 - s(4)));
            for (i, y) in [20, 54, 84, 120].into_iter().enumerate() {
                assert_eq!(hit(dpi, s(WIDTH / 2), s(y)), Some(i));
                assert_eq!(hit(dpi, -1, s(y)), None);
            }
            for y in [0, 37, 102, HEIGHT] {
                assert_eq!(hit(dpi, s(WIDTH / 2), s(y)), None);
            }
        }
    }

    #[test]
    fn hidden_main_receives_actions_only_on_selection_or_none_on_escape() {
        let main = hidden_window();
        let mut desktop = test_desktop(main);
        let menu = |options| {
            let hwnd = hidden_window();
            MENU.set(Some(Menu {
                hwnd,
                options,
                dpi: 96,
                hover: None,
                pressed: None,
            }));
            hwnd
        };
        let key = |hwnd, vk: u16| unsafe { window_proc(hwnd, WM_KEYDOWN, vk as WPARAM, 0) };
        let hwnd = menu(OPTIONS);
        key(hwnd, VK_DOWN);
        assert!(desktop.poll().is_empty());
        key(hwnd, VK_ESCAPE);
        assert!(MENU.get().is_none() && desktop.poll().is_empty());
        for (hidden, action) in [(true, "show"), (false, "hide")] {
            let options = Options {
                en: true,
                hidden,
                ..OPTIONS
            };
            assert!(options.rows().iter().all(|row| row.1.is_ascii()));
            let hwnd = menu(options);
            key(hwnd, VK_HOME);
            key(hwnd, VK_RETURN);
            assert_eq!(desktop.poll(), [action]);
            assert!(MENU.get().is_none());
        }
        let hwnd = menu(OPTIONS);
        key(hwnd, VK_UP);
        key(hwnd, VK_RETURN);
        assert_eq!(desktop.poll(), ["quit"]);
        let hwnd = menu(OPTIONS);
        unsafe {
            // Simulate a pressed row without capturing the user's pointer.
            MENU.set(Some(Menu {
                pressed: Some(2),
                ..MENU.get().unwrap()
            }));
            window_proc(hwnd, WM_LBUTTONUP, 0, (84 << 16) | 80);
            assert_eq!(desktop.poll(), ["audio"]);
            let hwnd = menu(OPTIONS);
            window_proc(hwnd, WM_KILLFOCUS, 0, 0);
            let mut msg = zeroed();
            assert_ne!(
                PeekMessageW(&mut msg, hwnd, WM_CLOSE, WM_CLOSE, PM_REMOVE),
                0
            );
            assert!(MENU.get().is_some());
            window_proc(hwnd, msg.message, msg.wParam, msg.lParam);
            assert!(MENU.get().is_none() && desktop.poll().is_empty());
            assert_eq!(IsWindowVisible(main), 0);
            DestroyWindow(main);
        }
    }
}
