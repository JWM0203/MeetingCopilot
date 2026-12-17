//! A short-lived overlay runs on its own message-pumping worker. It paints only
//! a tint and a border. Screen pixels are read only after release of a valid drag.
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::jpeg::JpegEncoder, ExtendedColorType};
use std::{
    cell::Cell,
    io,
    mem::zeroed,
    ptr::{null, null_mut},
    sync::OnceLock,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const MAX_EDGE: i32 = 2048;
const MAX_JPEG: usize = 3 * 1024 * 1024;
const CLASS: *const u16 = w!("MeetingCopilotNative.RegionSelector");
const CANCEL: u32 = WM_APP + 1;
const CAPTURE_ERROR: &str = "无法读取选区 · Could not capture region";

thread_local! {
    static HIGHLIGHT: Cell<Option<RECT>> = const { Cell::new(None) };
}

fn selection(bounds: RECT, start: POINT, end: POINT) -> Option<RECT> {
    let area = RECT {
        left: start.x.min(end.x).max(bounds.left),
        top: start.y.min(end.y).max(bounds.top),
        right: start.x.max(end.x).min(bounds.right),
        bottom: start.y.max(end.y).min(bounds.bottom),
    };
    (area.right - area.left >= 3 && area.bottom - area.top >= 3).then_some(area)
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            if !dc.is_null() {
                FillRect(dc, &ps.rcPaint, GetStockObject(BLACK_BRUSH));
                if let Some(mut rect) = HIGHLIGHT.get() {
                    let brush = GetStockObject(DC_BRUSH);
                    SetDCBrushColor(dc, 0x887c61);
                    FillRect(dc, &rect, brush);
                    SetDCBrushColor(dc, 0xffe86b);
                    FrameRect(dc, &rect, brush);
                    InflateRect(&mut rect, -1, -1);
                    FrameRect(dc, &rect, brush);
                }
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_CLOSE | WM_CANCELMODE | WM_KILLFOCUS | WM_DISPLAYCHANGE | WM_CAPTURECHANGED => {
            PostMessageW(hwnd, CANCEL, 0, 0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn overlay_error() -> String {
    format!(
        "无法启动框选 · Selection failed ({})",
        io::Error::last_os_error()
    )
}

struct Overlay(HWND);

impl Drop for Overlay {
    fn drop(&mut self) {
        unsafe {
            if GetCapture() == self.0 {
                ReleaseCapture();
            }
            DestroyWindow(self.0);
        }
        HIGHLIGHT.set(None);
    }
}

impl Overlay {
    fn new(bounds: RECT) -> Result<Self, String> {
        static REGISTERED: OnceLock<Result<(), String>> = OnceLock::new();
        unsafe {
            let instance = GetModuleHandleW(null());
            REGISTERED
                .get_or_init(|| {
                    let class = WNDCLASSW {
                        hInstance: instance,
                        lpszClassName: CLASS,
                        hCursor: LoadCursorW(null_mut(), IDC_CROSS),
                        lpfnWndProc: Some(overlay_proc),
                        ..zeroed()
                    };
                    if RegisterClassW(&class) == 0 {
                        Err(overlay_error())
                    } else {
                        Ok(())
                    }
                })
                .clone()?;
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                CLASS,
                null(),
                WS_POPUP,
                bounds.left,
                bounds.top,
                bounds.right - bounds.left,
                bounds.bottom - bounds.top,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(overlay_error());
            }
            let overlay = Self(hwnd);
            if SetLayeredWindowAttributes(hwnd, 0, 90, LWA_ALPHA) == 0 {
                return Err(overlay_error());
            }
            // Do not display a selector that the compositor won't exclude.
            super::protect(hwnd as isize, true)?;
            Ok(overlay)
        }
    }

    fn choose(&self, bounds: RECT) -> Result<Option<RECT>, String> {
        let hwnd = self.0;
        unsafe {
            ShowWindow(hwnd, SW_SHOW);
            SetForegroundWindow(hwnd);
            SetFocus(hwnd);
            UpdateWindow(hwnd);
            // A hotkey may run while another program has foreground privileges.
            // Keep Esc available in that case, only for the overlay's lifetime.
            if SetTimer(hwnd, 1, 50, None) == 0 {
                return Err(overlay_error());
            }
        }
        self.wait(bounds)
    }

    fn wait(&self, bounds: RECT) -> Result<Option<RECT>, String> {
        let hwnd = self.0;
        let mut start = None;
        unsafe {
            let mut msg: MSG = zeroed();
            loop {
                match GetMessageW(&mut msg, null_mut(), 0, 0) {
                    -1 => return Err(overlay_error()),
                    0 => return Ok(None),
                    _ => {}
                }
                match msg.message {
                    CANCEL | WM_RBUTTONDOWN => return Ok(None),
                    WM_KEYDOWN | WM_SYSKEYDOWN if msg.wParam == VK_ESCAPE as usize => {
                        return Ok(None)
                    }
                    WM_TIMER if GetAsyncKeyState(VK_ESCAPE as i32) < 0 => return Ok(None),
                    WM_LBUTTONDOWN if msg.hwnd == hwnd => {
                        SetCapture(hwnd);
                        if GetCapture() != hwnd {
                            return Err(overlay_error());
                        }
                        start = Some(msg.pt);
                    }
                    WM_MOUSEMOVE if start.is_some() => {
                        // MSG.pt is in full, signed screen coordinates, including
                        // displays to the left and above the primary monitor.
                        let next =
                            start
                                .and_then(|p| selection(bounds, p, msg.pt))
                                .map(|mut rect| {
                                    OffsetRect(&mut rect, -bounds.left, -bounds.top);
                                    rect
                                });
                        let previous = HIGHLIGHT.replace(next);
                        for area in [previous, next].into_iter().flatten() {
                            InvalidateRect(hwnd, &area, 0);
                        }
                    }
                    WM_LBUTTONUP if start.is_some() => {
                        if msg.hwnd != hwnd
                            || GetCapture() != hwnd
                            || GetAsyncKeyState(VK_ESCAPE as i32) < 0
                        {
                            return Ok(None);
                        }
                        return Ok(start.and_then(|p| selection(bounds, p, msg.pt)));
                    }
                    _ => {
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
    }
}

fn output_size(width: i32, height: i32) -> (i32, i32) {
    let longest = width.max(height).max(MAX_EDGE);
    let scale = |dim| ((i64::from(dim) * i64::from(MAX_EDGE) / i64::from(longest)) as i32).max(1);
    (scale(width), scale(height))
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    pixels: *mut u8,
}

impl Surface {
    fn new(source: HDC, width: i32, height: i32) -> Result<Self, String> {
        if !(1..=MAX_EDGE).contains(&width) || !(1..=MAX_EDGE).contains(&height) {
            return Err(CAPTURE_ERROR.into());
        }
        unsafe {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..zeroed()
            };
            let mut pixels = null_mut();
            let dc = CreateCompatibleDC(source);
            if dc.is_null() {
                return Err(CAPTURE_ERROR.into());
            }
            let bitmap =
                CreateDIBSection(source, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            let mut surface = Self {
                dc,
                bitmap,
                previous: null_mut(),
                pixels: pixels.cast(),
            };
            if bitmap.is_null() || pixels.is_null() {
                return Err(CAPTURE_ERROR.into());
            }
            // Monitor layouts can have gaps within their virtual bounding box.
            // Ensure any rows clipped by the driver are initialized to black.
            surface.pixels.write_bytes(0, (width * height * 4) as usize);
            surface.previous = SelectObject(dc, bitmap);
            if surface.previous.is_null() {
                return Err(CAPTURE_ERROR.into());
            }
            Ok(surface)
        }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.previous.is_null() {
                SelectObject(self.dc, self.previous);
            }
            DeleteDC(self.dc);
            if !self.bitmap.is_null() {
                DeleteObject(self.bitmap);
            }
        }
    }
}

fn read_region(source: HDC, area: RECT) -> Result<(Vec<u8>, u32, u32), String> {
    let (sw, sh) = (area.right - area.left, area.bottom - area.top);
    let (w, h) = output_size(sw, sh);
    let surface = Surface::new(source, w, h)?;
    unsafe {
        SetStretchBltMode(surface.dc, HALFTONE);
        SetBrushOrgEx(surface.dc, 0, 0, null_mut());
        if StretchBlt(
            surface.dc,
            0,
            0,
            w,
            h,
            source,
            area.left,
            area.top,
            sw,
            sh,
            SRCCOPY | CAPTUREBLT,
        ) == 0
            || GdiFlush() == 0
        {
            return Err(CAPTURE_ERROR.into());
        }
        // The top-down 32-bit DIB has no row padding and has a bounded size.
        let pixels = std::slice::from_raw_parts(surface.pixels, (4 * w * h) as usize);
        let mut rgb = Vec::with_capacity((3 * w * h) as usize);
        for pixel in pixels.chunks_exact(4) {
            rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        Ok((rgb, w as u32, h as u32))
    }
}

fn data_url(rgb: &[u8], width: u32, height: u32) -> Result<String, String> {
    for quality in [88, 72] {
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, quality)
            .encode(rgb, width, height, ExtendedColorType::Rgb8)
            .map_err(|_| "截图编码失败 · Image encoding failed")?;
        if jpeg.len() <= MAX_JPEG {
            return Ok(format!("data:image/jpeg;base64,{}", STANDARD.encode(jpeg)));
        }
    }
    Err("请框选更小的区域 · Select a smaller region".into())
}

/// Run on a dedicated worker. Cancel never opens the screen DC.
pub fn select_region() -> Result<Option<String>, String> {
    let bounds = unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        RECT {
            left,
            top,
            right: left + GetSystemMetrics(SM_CXVIRTUALSCREEN),
            bottom: top + GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    };
    if bounds.right <= bounds.left || bounds.bottom <= bounds.top {
        return Err(CAPTURE_ERROR.into());
    }
    let overlay = Overlay::new(bounds)?;
    let Some(area) = overlay.choose(bounds)? else {
        return Ok(None);
    };
    drop(overlay);
    let (rgb, width, height) = unsafe {
        if DwmFlush() < 0 {
            return Err(CAPTURE_ERROR.into());
        }
        let screen = GetDC(null_mut());
        if screen.is_null() {
            return Err(CAPTURE_ERROR.into());
        }
        let result = read_region(screen, area);
        ReleaseDC(null_mut(), screen);
        result?
    };
    data_url(&rgb, width, height).map(Some)
}

#[cfg(test)]
mod tests {
    use super::super::{protect, protected};
    use super::*;

    #[test]
    fn reverse_drag_clips_to_virtual_screen_and_ignores_clicks() {
        let bounds = RECT {
            left: -1920,
            top: -540,
            right: 2560,
            bottom: 1440,
        };
        let first = POINT { x: 125, y: 180 };
        let second = POINT { x: -2150, y: -211 };
        let area = selection(bounds, first, second).unwrap();
        assert_eq!(
            (area.left, area.top, area.right, area.bottom),
            (-1920, -211, 125, 180)
        );
        assert!(selection(bounds, first, first).is_none());
        assert!(selection(bounds, first, POINT { x: 126, y: 100 }).is_none());
    }

    #[test]
    fn downscale_never_upscales_or_exceeds_edge_limit() {
        assert_eq!(output_size(300, 180), (300, 180));
        assert_eq!(output_size(7680, 4320), (2048, 1152));
        assert_eq!(output_size(4320, 7680), (1152, 2048));
        assert_eq!(output_size(3, 32000), (1, 2048));
    }

    #[test]
    fn captures_only_the_crop_of_a_synthetic_memory_bitmap() {
        // This test uses a memory DC and never requests the desktop DC.
        let source = Surface::new(null_mut(), 80, 80).unwrap();
        let area = RECT {
            left: 26,
            top: 20,
            right: 58,
            bottom: 52,
        };
        unsafe {
            let whole = RECT {
                left: 0,
                top: 0,
                right: 80,
                bottom: 80,
            };
            let bottom = RECT { top: 36, ..area };
            let brush = GetStockObject(DC_BRUSH);
            SetDCBrushColor(source.dc, 0x00ff00);
            FillRect(source.dc, &whole, brush);
            SetDCBrushColor(source.dc, 0x0000ff);
            FillRect(source.dc, &area, brush);
            SetDCBrushColor(source.dc, 0xff0000);
            FillRect(source.dc, &bottom, brush);
        }
        let (rgb, w, h) = read_region(source.dc, area).unwrap();
        assert_eq!((w, h), (32, 32));
        let mut pixels = rgb.chunks_exact(3);
        assert!(pixels.by_ref().take(32 * 16).all(|p| p == [255, 0, 0]));
        assert!(pixels.all(|p| p == [0, 0, 255]));
        let url = data_url(&rgb, w, h).unwrap();
        let jpeg = STANDARD
            .decode(url.strip_prefix("data:image/jpeg;base64,").unwrap())
            .unwrap();
        assert!(jpeg.len() <= MAX_JPEG);
        let decoded = image::load_from_memory(&jpeg).unwrap().into_rgb8();
        assert_eq!(decoded.dimensions(), (32, 32));
        assert!(decoded.get_pixel(0, 0)[0] > 240);
        assert!(decoded.get_pixel(31, 31)[2] > 240);
    }

    #[test]
    #[ignore = "requires Windows desktop composition with capture exclusion"]
    fn isolated_overlay_is_protected_before_showing() {
        let overlay = Overlay::new(RECT {
            left: 0,
            top: 0,
            right: 32,
            bottom: 32,
        })
        .unwrap();
        let hwnd = overlay.0 as isize;
        assert_eq!(unsafe { IsWindowVisible(overlay.0) }, 0);
        assert_eq!(protected(hwnd), Some(true));
        assert_eq!(protect(hwnd, false), Ok(false));
        assert_eq!(protected(hwnd), Some(false));
        drop(overlay);
        assert_eq!(protected(hwnd), None);
    }

    #[test]
    #[ignore = "requires Windows desktop composition with capture exclusion"]
    fn isolated_overlay_cancels_on_escape_or_right_click() {
        let area = RECT {
            left: 0,
            top: 0,
            right: 32,
            bottom: 32,
        };
        let overlay = Overlay::new(area).unwrap();
        for (msg, key) in [(WM_KEYDOWN, VK_ESCAPE as usize), (WM_RBUTTONDOWN, 0)] {
            assert_ne!(unsafe { PostMessageW(overlay.0, msg, key, 0) }, 0);
            assert!(overlay.wait(area).unwrap().is_none());
        }
        assert_eq!(unsafe { IsWindowVisible(overlay.0) }, 0);
    }
}
