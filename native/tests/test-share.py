"""Local test call. Shares a guarded test area to a second browser and verifies decoded recordings."""

import argparse
import base64
import ctypes as c
import json
import os
import shutil
import subprocess
import tempfile
import time
from concurrent.futures import Future
from contextlib import ExitStack, contextmanager, nullcontext
from pathlib import Path
from queue import Empty, Queue
from threading import Thread

import cv2
import numpy as np
import win32api as api
import win32con as wc
import win32crypt
import win32gui as gui
import win32process
from playwright.sync_api import sync_playwright

if not __debug__:
    raise RuntimeError("This test requires Python assertions")
user = c.windll.user32
user.SetProcessDpiAwarenessContext(c.c_void_p(-4))
user.GetWindow.restype = c.c_void_p
parser = argparse.ArgumentParser()
parser.add_argument("exe", type=lambda s: Path(s).resolve(strict=True))
parser.add_argument("output", type=Path)
source = parser.add_mutually_exclusive_group()
source.add_argument("--window", action="store_true", help="Select the copilot window itself")
source.add_argument(
    "--document", action="store_true", help="Select the synthetic document behind it"
)
parser.add_argument("--protected", choices=["both", "on", "off"], default="both")
parser.add_argument("--edge", action="store_true")
parser.add_argument(
    "--live",
    action="store_true",
    help="One off/on/off/on monitor share. Physically drag the test settings header.",
)
parser.add_argument(
    "--position-pointer",
    action="store_true",
    help="Briefly align the pointer with each test-window click and restore it.",
)
parser.add_argument(
    "--appearance", action="store_true", help="Exercise blur and all opacity presets"
)
opt = parser.parse_args()
if opt.live and (opt.window or opt.document or opt.protected == "on"):
    parser.error("--live starts with a visible control and requires monitor sharing")
opt.output.mkdir(parents=True, exist_ok=True)
if opt.live and any(opt.output.iterdir()):
    parser.error("Use an empty directory for each --live test")
js = Path(__file__).with_name("share-probe.js").read_text(encoding="utf8")
sw, sh = api.GetSystemMetrics(0), api.GetSystemMetrics(1)
assert api.GetSystemMetrics(80) == 1, "This fixture requires a single display"
blue = (197, 150, 25)
class_name = "MCShareTest-" + str(os.getpid())
wcdef = gui.WNDCLASS()
brush = gui.CreateSolidBrush(api.RGB(*reversed(blue)))


marker_position = 0


def window_proc(window, message, w, l):
    if message == wc.WM_PAINT:
        dc, paint = gui.BeginPaint(window)
        # Present background and marker in one blit. Moving a child STATIC
        # can leave a captured frame with both the old and new marker.
        rect = gui.GetClientRect(window)
        width, height = rect[2:]
        back = gui.CreateCompatibleDC(dc)
        bitmap = gui.CreateCompatibleBitmap(dc, width, height)
        old = gui.SelectObject(back, bitmap)
        try:
            gui.FillRect(back, rect, brush)
            left = PAD + marker_position * STEP
            gui.FillRect(back, (left, 18, left + MARKER_W, 46), gui.GetStockObject(wc.WHITE_BRUSH))
            gui.BitBlt(dc, 0, 0, width, height, back, 0, 0, wc.SRCCOPY)
        finally:
            gui.SelectObject(back, old)
            gui.DeleteObject(bitmap)
            gui.DeleteDC(back)
            gui.EndPaint(window, paint)
        return 0
    return gui.DefWindowProc(window, message, w, l)


wcdef.lpfnWndProc = window_proc
wcdef.hInstance = api.GetModuleHandle(None)
wcdef.lpszClassName = class_name
wcdef.hbrBackground = brush
gui.RegisterClass(wcdef)
PAD = 64
STEP = (26 if opt.appearance else 28) if opt.live else (38 if opt.appearance else 50)
MARKER_W = 24 if opt.live else 36
TRAY_MENU = "MeetingCopilot.TrayMenu"


def mark_x(index):
    return PAD + index * STEP + MARKER_W // 2


def owned(hwnd, pid):
    return gui.IsWindow(hwnd) and win32process.GetWindowThreadProcessId(hwnd)[1] == pid


@contextmanager
def pointer(hwnd, pid, point):
    """Never click or restore over a user-initiated move."""
    saved = api.GetCursorPos()
    pos = [saved]

    def move(to):
        assert api.GetCursorPos() == pos[0], "Pointer moved outside the test"
        assert owned(hwnd, pid) and gui.WindowFromPoint(to) == hwnd, "Test window occluded"
        api.SetCursorPos(to)
        pos[0] = to
        idle(0.065)
        assert api.GetCursorPos() == to and gui.WindowFromPoint(to) == hwnd, "Target changed"

    assert not any(api.GetAsyncKeyState(k) & 0x8000 for k in (wc.VK_LBUTTON, wc.VK_RBUTTON))
    try:
        move(point)
        yield move
    finally:
        if api.GetCursorPos() == pos[0]:
            api.SetCursorPos(saved)


def drag_header(hwnd, pid, point):
    # winit's StartDrag enters a native interactive move loop. Posted moves
    # alone cannot exercise it. Keep the whole drag inside the blue padding.
    start = gui.GetWindowRect(hwnd)
    with pointer(hwnd, pid, point) as move:
        assert owned(hwnd, pid) and gui.WindowFromPoint(point) == hwnd
        api.mouse_event(wc.MOUSEEVENTF_LEFTDOWN, 0, 0)
        try:
            idle(0.08)
            for step in range(1, 6):
                move((point[0] + 6 * step, point[1] + 3 * step))
        finally:
            api.mouse_event(wc.MOUSEEVENTF_LEFTUP, 0, 0)
        idle(0.15)
    finish = gui.GetWindowRect(hwnd)
    dx, dy = finish[0] - start[0], finish[1] - start[1]
    assert 3 <= dx <= 36 and 0 <= dy <= 20, ("Settings header did not drag", dx, dy)
    assert finish[2] - start[2] == dx and finish[3] - start[3] == dy, "Unexpected resize"
    return [dx, dy]


def idle(seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        gui.PumpWaitingMessages()
        time.sleep(0.016)


@contextmanager
def fixture(folder, on):
    cfg = {
        "setup": True,
        "stealth": on,
        "toggle": "F24" if not opt.window else "",
        "shot": "",
        "alpha": 55 if opt.appearance else 75,
        "frost": opt.appearance,
        "uiEn": False,
        "launch": False,
        "backend": "local",
        "trayNoticeShown": True,
    }
    (folder / "settings.dpapi").write_bytes(
        win32crypt.CryptProtectData(json.dumps(cfg).encode(), "test", None, None, None, 1)
    )
    startup = subprocess.STARTUPINFO()
    startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    startup.wShowWindow = wc.SW_HIDE
    p = subprocess.Popen(
        [opt.exe], env=dict(os.environ, MC_NATIVE_HOME=str(folder)), startupinfo=startup
    )
    global marker_position
    marker_position = 0
    hwnd = patch = None
    try:
        found = []
        for _ in range(90):
            gui.EnumWindows(
                lambda h, _: (
                    found.append(h)
                    if gui.IsWindowVisible(h)
                    and win32process.GetWindowThreadProcessId(h)[1] == p.pid
                    and gui.GetWindowText(h) == "MeetingCopilot"
                    else None
                ),
                None,
            )
            if found:
                hwnd = found[0]
                break
            idle(0.1)
        assert hwnd, "No visible test window"
        idle(0.6)
        if not opt.window:
            targets = []
            gui.EnumWindows(
                lambda h, _: (
                    targets.append(h)
                    if win32process.GetWindowThreadProcessId(h)[1] == p.pid
                    and gui.GetClassName(h) == "global_hotkey_app"
                    else None
                ),
                None,
            )
            assert len(targets) == 1, "Expected one hotkey window in the test process"
        if opt.window:
            gui.SetWindowText(hwnd, class_name)
            assert gui.GetWindowText(hwnd) == class_name

        def protection(target=hwnd):
            assert owned(target, p.pid), "Test window closed"
            affinity = c.c_ulong()
            assert user.GetWindowDisplayAffinity(c.c_void_p(target), c.byref(affinity))
            assert affinity.value in (0, 17), ("Unexpected affinity", affinity.value)
            return affinity.value == 17

        assert protection() == on
        _, _, cw, ch = gui.GetClientRect(hwnd)
        w, h = (cw + 2 * PAD + 1) // 2 * 2, (ch + 2 * PAD + 1) // 2 * 2
        assert mark_x(len(stages) - 1) + MARKER_W // 2 < w - 10
        x, y = (sw - w) // 2, (sh - h) // 2
        assert min(x, y) > 60 and abs(cw / ch - 940 / 560) < 0.03, "Test surface too large"
        # Some Chromium builds still include a moving pointer in monitor
        # frames. Leave it outside the panel where possible without moving it.
        mx, my = api.GetCursorPos()
        if x < mx < x + w and y < my < y + h:
            x = sw - w - 64 if mx < sw // 2 else 64
            # Stay clear of OS/driver notification corners.
            if x + PAD - 30 < mx < x + w - PAD + 30:
                y = sh - h - 80 if my < sh // 2 else max(64, min(y, my - h + PAD - 30))
        flags = wc.SWP_NOACTIVATE | wc.SWP_SHOWWINDOW
        gui.SetWindowPos(hwnd, wc.HWND_TOPMOST, x + PAD, y + PAD, cw, ch, flags)
        patch = gui.CreateWindowEx(
            (wc.WS_EX_APPWINDOW if opt.document else wc.WS_EX_TOOLWINDOW | wc.WS_EX_NOACTIVATE)
            | wc.WS_EX_TOPMOST,
            class_name,
            class_name if opt.document else "Screen share test",
            wc.WS_POPUP | wc.WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            0,
            0,
            wcdef.hInstance,
            None,
        )
        gui.SetWindowPos(patch, hwnd, x, y, w, h, flags)
        gui.UpdateWindow(patch)
        idle(0.3)
        assert gui.WindowFromPoint((x + 10, y + 10)) == patch
        dc = gui.GetDC(patch)
        color = gui.GetPixel(dc, 10, 10)
        gui.ReleaseDC(patch, dc)
        assert color == api.RGB(*reversed(blue)), "Missing test backing"
        assert gui.WindowFromPoint((x + PAD + 100, y + PAD + 100)) == hwnd

        popup = None

        def find_owned(window_class, *, visible=False):
            found = []

            def collect(handle, _):
                if (
                    owned(handle, p.pid)
                    and gui.GetClassName(handle) == window_class
                    and (not visible or gui.IsWindowVisible(handle))
                ):
                    found.append(handle)

            gui.EnumWindows(collect, None)
            assert len(found) <= 1, ("Duplicate test window", window_class)
            return found[0] if found else None

        def popup_bounds():
            # Only the exact, protected HWND opened by this callback may be
            # above the fixture. Its entire rectangle stays in the measured crop.
            assert popup and on and protection(popup), "Unprotected tray popup"
            assert gui.IsWindowVisible(popup) and gui.GetClassName(popup) == TRAY_MENU
            left, top, right, bottom = gui.GetWindowRect(popup)
            assert x + 10 <= left < right <= x + w - 10, "Tray popup escaped test backing"
            assert y + PAD - 8 <= top < bottom <= y + h - 10, "Tray popup escaped test backing"
            assert gui.WindowFromPoint(((left + right) // 2, (top + bottom) // 2)) == popup
            return [left - x, top - y, right - x, bottom - y]

        def guard(retry=True):
            assert owned(hwnd, p.pid) and gui.IsWindowVisible(patch), "Missing fixture"
            assert gui.GetWindowRect(patch) == (x, y, x + w, y + h)
            if popup:
                popup_bounds()
            # Do not read any foreign titles or pixels. Abort on overlap and
            # keep all unverified recordings in the disposable folder.
            above = user.GetWindow(c.c_void_p(patch), wc.GW_HWNDPREV)
            seen = set()
            while above:
                assert above not in seen, "Fixture Z order changed during check"
                seen.add(above)
                if gui.IsWindowVisible(above) and above not in (hwnd, popup):
                    left, top, right, bottom = gui.GetWindowRect(above)
                    if max(left, x) < min(right, x + w) and max(top, y) < min(bottom, y + h):
                        cloaked = c.c_ulong()
                        hr = c.windll.dwmapi.DwmGetWindowAttribute(
                            c.c_void_p(above), 14, c.byref(cloaked), c.sizeof(cloaked)
                        )
                        if (retry and hr == 0 and not cloaked.value and gui.GetClassName(above)
                                in ("CEF-OSC-WIDGET", "CodexComputerUseCursorOverlay")):
                            # Recording and cursor overlays can reorder themselves during a run.
                            # Raise only our test surfaces, then recheck the entire stack once.
                            gui.SetWindowPos(hwnd, wc.HWND_TOPMOST, 0, 0, 0, 0,
                                             wc.SWP_NOMOVE | wc.SWP_NOSIZE | wc.SWP_NOACTIVATE)
                            gui.SetWindowPos(patch, hwnd, 0, 0, 0, 0,
                                             wc.SWP_NOMOVE | wc.SWP_NOSIZE | wc.SWP_NOACTIVATE)
                            if popup:
                                gui.SetWindowPos(popup, wc.HWND_TOPMOST, 0, 0, 0, 0,
                                                 wc.SWP_NOMOVE | wc.SWP_NOSIZE | wc.SWP_NOACTIVATE)
                            idle(0.05)
                            return guard(False)
                        assert hr == 0 and cloaked.value, (
                            "Test surface was covered", gui.GetClassName(above),
                            (left, top, right, bottom), win32process.GetWindowThreadProcessId(above)[1],
                        )
                above = user.GetWindow(c.c_void_p(above), wc.GW_HWNDPREV)
            if popup:
                assert popup in seen, "Tray popup moved behind the test backing"

        def mark(i):
            global marker_position
            marker_position = i
            gui.InvalidateRect(patch, (0, 18, w, 46), False)
            gui.UpdateWindow(patch)

        def stage(i, action, a, b):
            nonlocal on, popup
            if action == "guard":
                guard()
                if on or gui.IsWindowVisible(hwnd):
                    assert protection() == on
                return on
            guard()
            # Attribute each decoded frame by its in-band marker, not by
            # arrival time. Start the protected interval on WDA readback
            # and end it just before the intentional off click.
            enabling = action == "shield" and not on
            if not enabling:
                mark(i)
                if action == "shield":
                    # The marker is a separate DWM surface. Commit the
                    # impending OFF marker before intentionally revealing
                    # the app. The preceding protected stage remains strict.
                    assert c.windll.dwmapi.DwmFlush() == 0
                    idle(0.12)
                    assert protection()
            if action == "tray":
                assert opt.live and on and protection()
                assert not popup and not find_owned(TRAY_MENU, visible=True)
                icon = find_owned("tray_icon_app")
                assert icon, "Missing tray callback window"
                # The popup reads the click position via GetCursorPos. Only
                # move after the tray stage marker has reached the compositor.
                assert c.windll.dwmapi.DwmFlush() == 0
                idle(0.12)
                cursor = gui.ClientToScreen(hwnd, (round(a * cw / 940), round(b * ch / 560)))
                with pointer(hwnd, p.pid, cursor):
                    for event in (wc.WM_RBUTTONDOWN, wc.WM_RBUTTONUP):
                        assert owned(icon, p.pid) and gui.GetClassName(icon) == "tray_icon_app"
                        gui.PostMessage(icon, 6002, 0, event)
                    deadline = time.monotonic() + 2
                    while not (popup := find_owned(TRAY_MENU, visible=True)):
                        assert time.monotonic() < deadline, "Missing standalone tray popup"
                        idle(0.02)
                    assert api.GetCursorPos() == cursor, "Pointer moved during tray callback"
                    bounds = popup_bounds()
                left, top, right, bottom = bounds
                origin = [cursor[0] - x, cursor[1] - y]
                scale = user.GetDpiForWindow(c.c_void_p(popup)) / 96
                assert scale > 0
                assert abs(right - left - 160 * scale) <= 3, ("Unexpected tray width", bounds)
                assert abs(bottom - top - 140 * scale) <= 3, ("Unexpected tray height", bounds)
                assert abs(right - origin[0]) <= 3 and abs(bottom + 6 * scale - origin[1]) <= 3, (
                    "Tray popup not anchored at callback cursor",
                    bounds,
                    origin,
                )
                guard()
                return {"origin": origin, "bounds": bounds, "affinity": 17}
            elif action == "tray-hover":
                assert popup and protection(popup)
                _, _, width, height = gui.GetClientRect(popup)
                point = (width // 2, round(height * 54 / 140))  # Settings row
                assert gui.WindowFromPoint(gui.ClientToScreen(popup, point)) == popup
                gui.PostMessage(popup, wc.WM_MOUSEMOVE, 0, api.MAKELONG(*point))
            elif action == "tray-escape":
                assert popup and protection(popup)
                gui.PostMessage(popup, wc.WM_KEYDOWN, wc.VK_ESCAPE, 1)
                deadline = time.monotonic() + 2
                while find_owned(TRAY_MENU, visible=True):
                    assert time.monotonic() < deadline, "Tray popup ignored Escape"
                    idle(0.02)
                popup = None
                assert on and protection()
            elif action == "key":
                gui.PostMessage(hwnd, wc.WM_KEYDOWN, a, 1)
                gui.PostMessage(hwnd, wc.WM_KEYUP, a, 0xC0000001)
            elif action == "visibility":
                # Exercise the app's real hide/restore path. Only notify our
                # own process (keyboard-types Code::F24 = 183 in Cargo.lock).
                gui.PostMessage(targets[0], wc.WM_HOTKEY, 183, wc.VK_F24 << 16)
                for _ in range(80):
                    idle(0.02)
                    hit = gui.WindowFromPoint((x + PAD + 100, y + PAD + 100))
                    if hit == (hwnd if a else patch):
                        break
                else:
                    raise AssertionError(
                        f"Visibility mismatch, wanted visible={a}, hit document={hit == patch}, "
                        f"enabled={user.IsWindowEnabled(c.c_void_p(hwnd))}, "
                        f"foreground app={gui.GetForegroundWindow() == hwnd}, "
                        f"foreground document={gui.GetForegroundWindow() == patch}"
                    )
                if on:
                    assert bool(user.IsWindowEnabled(c.c_void_p(hwnd))) == bool(a)
                    assert protection()
            else:
                client = (round(a * cw / 940), round(b * ch / 560))
                target = gui.ClientToScreen(hwnd, client)
                assert gui.WindowFromPoint(target) == hwnd, "Test control is occluded"
                if action == "drag":
                    assert on and protection(), "Drag must run with protection on"
                    return drag_header(hwnd, p.pid, target), [target[0] - x, target[1] - y]
                pt = api.MAKELONG(*client)
                click = action in ("click", "shield")
                align = click and opt.position_pointer
                with pointer(hwnd, p.pid, target) if align else nullcontext():
                    gui.PostMessage(hwnd, wc.WM_MOUSEMOVE, 0, pt)
                    if click:
                        gui.PostMessage(hwnd, wc.WM_LBUTTONDOWN, wc.MK_LBUTTON, pt)
                        gui.PostMessage(hwnd, wc.WM_LBUTTONUP, 0, pt)
                    if action == "shield":
                        until = time.monotonic() + 2
                        while protection() == on:
                            if time.monotonic() >= until:
                                raise AssertionError("Shield did not apply on the current HWND")
                            gui.PumpWaitingMessages()
                            time.sleep(0.004)
                        on = not on
                        if enabling:
                            mark(i)
                    if align:
                        idle(0.16)

        rect = {
            "x": x,
            "y": y,
            "w": w,
            "h": h,
            "screenW": sw,
            "screenH": sh,
            "windowOnly": opt.window or opt.document,
            "markers": [mark_x(i) for i in range(len(stages))],
        }
        print("fixture", rect, flush=True)
        guard()
        yield rect, stage
    finally:
        if hwnd and p.poll() is None and owned(hwnd, p.pid):
            gui.PostMessage(hwnd, wc.WM_CLOSE, 0, 0)
        try:
            p.wait(timeout=6)
        except subprocess.TimeoutExpired:
            p.terminate()
            p.wait(timeout=4)
        if patch:
            gui.DestroyWindow(patch)


@contextmanager
def live_fixture(folder, on):
    if not opt.document:
        with fixture(folder, on) as scene:
            yield scene
        return

    # Window capture may synchronously request WM_PRINT while Playwright
    # waits for the browser. Always pump the document on its own UI thread.
    requests = Queue()
    ready = Future()

    def owner():
        try:
            with fixture(folder, on) as (rect, stage):
                ready.set_result(rect)
                while True:
                    gui.PumpWaitingMessages()
                    try:
                        task = requests.get(timeout=0.01)
                    except Empty:
                        continue
                    if task is None:
                        break
                    args, reply = task
                    try:
                        reply.set_result(stage(*args))
                    except Exception as error:
                        reply.set_exception(error)
                        raise
        except Exception as error:
            if not ready.done():
                ready.set_exception(error)
            else:
                raise

    def dispatch(*args):
        done = Future()
        requests.put((args, done))
        return done.result(timeout=5)

    thread = Thread(target=owner)
    thread.start()
    try:
        yield ready.result(timeout=15), dispatch
    finally:
        requests.put(None)
        thread.join(timeout=12)
        assert not thread.is_alive(), "Document did not close"


def page(browser):
    ctx = browser.new_context(permissions=[])

    def respond(route):
        if route.request.url == "http://127.0.0.1:38993/":
            route.fulfill(status=200, content_type="text/html", body="<button>Test share</button>")
        else:
            route.abort()

    ctx.route("**/*", respond)
    tab = ctx.new_page()
    tab.goto("http://127.0.0.1:38993/")
    tab.add_script_tag(content=js)
    return tab


def measure(img):
    # Allow VP8/H.264 compression noise, but count even one high-contrast
    # pixel. A whole-window share may show either the backdrop or black.
    panel = img if opt.window else img[PAD:-PAD, PAD:-PAD]
    if opt.live:
        # Include the whole drag path and any shadow, excluding the marker strip.
        panel = img[PAD - 8 : -10, 10:-10]
    background = cv2.countNonZero(cv2.inRange(panel, (161, 114, 0), (233, 186, 61)))
    if opt.window:
        black = cv2.countNonZero(cv2.inRange(panel, (0, 0, 0), (30, 30, 30)))
        background = max(background, black)
    return panel.shape[0] * panel.shape[1] - background


def frame(tab):
    data = tab.evaluate("received()")
    assert data, "No frame received"
    return cv2.imdecode(np.frombuffer(base64.b64decode(data), dtype=np.uint8), cv2.IMREAD_COLOR)


def decode(path, drag_origin, tray_origin=None):
    cap = cv2.VideoCapture(str(path))
    try:
        return inspect_frames(cap, path, drag_origin, tray_origin)
    finally:
        # Windows keeps a failed replay locked until the decoder releases it.
        cap.release()


def inspect_frames(cap, path, drag_origin, tray_origin=None):
    assert cap.isOpened(), path
    counts = []
    seen = set()
    backdrop = 0
    black = 0
    phases = [{"frames": 0, "maxChangedPixels": 0} for _ in stages]
    while True:
        ok, img = cap.read()
        if not ok:
            break
        counts.append(measure(img))
        if opt.window and counts[-1] == 0:
            if int(img[0, 0, 0]) > 150:
                backdrop += 1
            else:
                black += 1
        if not opt.window:
            markers = [i for i in range(len(stages)) if img[30, mark_x(i)].min() > 200]
            if opt.live:
                assert len(markers) == 1, (
                    "Ambiguous frame marker",
                    path.name,
                    len(counts),
                    markers,
                )
            for i in markers:
                seen.add(i)
                phase = phases[i]
                phase["frames"] += 1
                # Both capture backends can include a software cursor even
                # with cursor=never. Only accept the six known drag positions
                # (including one frame before the marker catches up) or the
                # single tray anchor while invoking the callback. Do not mask
                # a region, tooltip or unrelated small change.
                changed = counts[-1]
                tray = stages[i][0] == "tray-menu"
                if (
                    opt.live
                    and (tray or stages[i][0] in ("settings", "settings-drag"))
                    and 100 <= changed <= 225
                ):
                    panel = img[PAD - 8 : -10, 10:-10]
                    delta = cv2.bitwise_not(cv2.inRange(panel, (161, 114, 0), (233, 186, 61)))
                    x, y, width, height = cv2.boundingRect(delta)
                    x += 10
                    y += PAD - 8
                    origin, top = tray_origin if tray else drag_origin
                    # Compare the entire observed 12 x 22 arrow outline
                    # within one YUV 4:2:0 chroma sample at either edge.
                    on_path = any(
                        abs(x - origin - step * 6) <= 2
                        and abs(x + width - (origin + step * 6 + 12)) <= 2
                        and abs(y - top - step * 3) <= 2
                        and abs(y + height - (top + step * 3 + 22)) <= 2
                        for step in range(1 if tray else 6)
                    )
                    if on_path and 11 <= width <= 14 and 20 <= height <= 24:
                        phase["cursorFrames"] = phase.get("cursorFrames", 0) + 1
                        phase["cursorBounds"] = [x, y, width, height]
                        changed = 0
                    else:
                        phase.setdefault("unclassified", []).append([x, y, width, height, changed])
                if opt.live and changed > 0:
                    if "firstChange" not in phase:
                        # Retain numeric diagnostics even when verification discards the video.
                        roi = img[PAD - 8 : -10, 10:-10]
                        out = cv2.bitwise_not(cv2.inRange(roi, (161, 114, 0), (233, 186, 61)))
                        x0, y0, w0, h0 = cv2.boundingRect(out)
                        phase["observedBounds"] = [x0 + 10, y0 + PAD - 8, w0, h0]
                        phase["firstChange"] = phase["frames"]
                    phase["lastChange"] = phase["frames"]
                phase["maxChangedPixels"] = max(phase["maxChangedPixels"], changed)
    assert len(counts) > 12, "Empty/frozen recording"
    return {
        "frames": len(counts),
        "maxChangedPixels": max(counts),
        "minChangedPixels": min(counts),
        "markers": sorted(seen),
        "backdropFrames": backdrop,
        "blackFrames": black,
        "phases": {s[0]: phase for s, phase in zip(stages, phases, strict=True)},
    }


stages = [
    ("main", "hover", 360, 32),
    ("shield-hover", "hover", 796, 28),
    ("more-panel", "click", 906, 29),
    ("menu-hover", "hover", 866, 139),
    ("outside", "click", 454, 385),
    ("opacity", "click", 750, 29),
    ("blur-hover", "hover", 751, 162),
    ("dismiss", "click", 451, 403),
    ("settings", "click", 851, 29),
    ("models", "click", 753, 69),
    ("audio", "click", 680, 68),
    ("speech", "click", 820, 117),
    ("dropdown", "click", 850, 163),
    ("selection-hover", "hover", 856, 201),
    ("keyboard", "key", wc.VK_TAB, 0),
]
changes = {
    "frost-off": (752, 165, 55, False),
    "frost-on": (748, 166, 55, True),
    "light": (557, 132, 15, True),
    "clear": (680, 132, 80, True),
    "solid": (743, 130, 100, True),
    "default": (620, 131, 55, True),
}
if opt.appearance:
    stages[7:7] = [(name, "click", x, y) for name, (x, y, _, _) in changes.items()]
if opt.live:
    stages[2:2] = [("shield-on", "shield", 800, 29), ("protected-hover", "hover", 796, 28)]
    settings = next(i for i, stage in enumerate(stages) if stage[0] == "settings")
    stages.insert(settings + 1, ("settings-drag", "drag", 720, 29))
    stages.extend([
        ("dismiss-list", "key", wc.VK_ESCAPE, 0),
        ("close-settings", "click", 415, 345),
        ("tray-menu", "tray", 630, 285),
        ("tray-hover", "tray-hover", 0, 0),
        ("dismiss-tray", "tray-escape", 0, 0),
    ])
if not opt.window:
    for n in (1, 2):
        stages.extend([(f"hidden-{n}", "visibility", 0, 0), (f"restored-{n}", "visibility", 1, 0)])
if opt.live:
    stages.extend(
        [
            ("shield-off", "shield", 800, 29),
            ("visible-again", "hover", 796, 28),
            ("shield-on-again", "shield", 800, 29),
            ("final-hover", "hover", 796, 28),
        ]
    )


def verify(result):
    assert result["rtp"][0] > 20 and result["rtp"][1] > 0, "No active video receive path"
    assert result["droppedGuard"] == 0, "Test area was covered"
    for name, (changed, marker) in result["stages"].items():
        assert marker, "Stale frame in " + name
        if result["protection"][name] or opt.document or name.startswith("hidden-"):
            assert changed == 0, ("Unexpected pixels", name, changed)
        else:
            assert changed > 100000, ("Missing control", name, changed)
    for key in ["receiverReplay"] if opt.window else ["receiverReplay", "desktopReplay"]:
        replay = result[key]
        if not opt.window:
            assert replay["markers"] == list(range(len(stages))), ("Incomplete replay", key)
        if opt.live:
            for name, phase in replay["phases"].items():
                assert phase["frames"] > 0
                if result["protection"][name]:
                    assert phase["maxChangedPixels"] == 0, (
                        "Inspect protected phase",
                        key,
                        name,
                        phase,
                    )
                else:
                    assert phase["maxChangedPixels"] > 100000, ("Missing off control", key, name)
        elif result["protected"] or (opt.document and key == "receiverReplay"):
            assert replay["maxChangedPixels"] == 0, ("Inspect replay for exposure", key)
        else:
            assert replay["maxChangedPixels"] > 100000, "Missing positive control"
    if opt.window and result["receiverReplay"]["backdropFrames"]:
        print(
            "WARNING: underlying desktop visible when the protected app is shared directly.",
            flush=True,
        )


def stop_recorder(proc):
    if proc.poll() is None:
        try:
            proc.communicate(input=b"q", timeout=6)
        except subprocess.TimeoutExpired:
            proc.kill()
            proc.wait(timeout=5)


def test(pw, on, folder):
    prefix = (
        ("edge" if opt.edge else "chrome")
        + ("-live" if opt.live else "")
        + ("-appearance" if opt.appearance else "")
        + ("-window-" if opt.window else "-document-" if opt.document else "-screen-")
        + ("on" if on else "off")
    )
    base = folder / prefix
    args = [
        "--auto-select-window-capture-source-by-title=" + class_name
        if opt.window or opt.document
        else "--auto-select-screen-capture-source",
        "--disable-backgrounding-occluded-windows",
        "--disable-renderer-backgrounding",
        "--disable-background-timer-throttling",
        "--window-size=520,380",
        "--window-position=0,0",
        "--disable-sync",
    ]
    sender = pw.chromium.launch(
        channel="msedge" if opt.edge else "chrome", headless=False, args=args
    )
    receiver = pw.chromium.launch(channel="chrome" if opt.edge else "msedge", headless=True)
    proc = None
    try:
        tx, rx = page(sender), page(receiver)
        print(prefix, sender.version, "->", receiver.version, flush=True)
        with (
            tempfile.TemporaryDirectory(prefix="share-") as tmp,
            live_fixture(Path(tmp), on) as (rect, stage),
            ExitStack() as cleanup,
        ):
            # Stop all capture while the opaque test backdrop is still up,
            # including on assertion failures or WebRTC errors.
            cleanup.callback(sender.close)
            stage(0, "guard", 0, 0)
            tx.evaluate("r=>document.querySelector('button').onclick=()=>{share(r)}", rect)
            tx.click("button", timeout=5000)
            tx.wait_for_function("window.started || fail", polling=100, timeout=14000)
            print("display source", tx.evaluate("[mode,fail,samples]"), flush=True)
            assert not tx.evaluate("fail"), "Display capture failed"
            idle(0.5)
            print(
                "source readiness",
                tx.evaluate(
                    "[samples,video.videoWidth,video.videoHeight,[9,fixture.width-10].flatMap(x=>[9,fixture.height-10].map(y=>near(ctx.getImageData(x,y,1,1).data)))]"
                ),
                flush=True,
            )
            offer = tx.evaluate("description()")
            answer = rx.evaluate("s=>description(s)", offer)
            tx.evaluate("s=>peer.setRemoteDescription(s)", answer)
            idle(1.2)
            print(
                "network",
                tx.evaluate("[samples,peer.connectionState]"),
                rx.evaluate("[peer.connectionState,video.videoWidth]"),
                flush=True,
            )
            rx.wait_for_function(
                "w=>video.videoWidth===w", arg=rect["w"], polling=100, timeout=15000
            )
            idle(0.7)
            stage(0, "guard", 0, 0)
            tx.evaluate("armed=true")
            rx.evaluate("record()")
            if not opt.window:
                src = "ddagrab=draw_mouse=0:framerate=12:offset_x={x}:offset_y={y}:video_size={w}x{h}".format(
                    **rect
                )
                proc = subprocess.Popen(
                    [
                        "ffmpeg.exe",
                        "-nostats",
                        "-loglevel",
                        "error",
                        "-y",
                        "-f",
                        "lavfi",
                        "-i",
                        src,
                        "-vf",
                        "hwdownload,format=bgra",
                        "-c:v",
                        "libx264",
                        "-pix_fmt",
                        "yuv420p",
                        "-crf",
                        "16",
                        "-preset",
                        "ultrafast",
                        "-an",
                        str(base.with_suffix(".mp4")),
                    ],
                    stdin=subprocess.PIPE,
                    creationflags=subprocess.CREATE_NO_WINDOW,
                )
                cleanup.callback(stop_recorder, proc)
            result = {
                "sender": sender.version,
                "receiver": receiver.version,
                "protected": on,
                "protection": {},
                "stages": {},
            }
            for i, (name, action, x, y) in enumerate(stages):
                delta = stage(i, action, x, y)
                if action == "drag":
                    result["dragPixels"], result["dragOrigin"] = delta
                if action == "tray":
                    result["trayPopup"] = delta
                if action == "shield":
                    on = not on
                idle(1.15 if action in ("hover", "tray-hover") else 0.75)
                assert stage(i, "guard", 0, 0) == on, ("Unexpected protection", name)
                result["protection"][name] = on
                if name in changes or action == "shield":
                    sealed = (Path(tmp) / "settings.dpapi").read_bytes()
                    cfg = json.loads(win32crypt.CryptUnprotectData(sealed, None, None, None, 1)[1])
                    if action == "shield":
                        assert cfg["stealth"] == on, ("Live preference was not saved", name)
                    else:
                        assert (cfg["alpha"], cfg["frost"]) == changes[name][2:], name
                img = frame(rx)
                assert img.shape[:2] == (rect["h"], rect["w"]), "Receiver resolution changed"
                count = measure(img)
                if opt.live and not on:
                    # A black WDA_MONITOR rectangle must not pass as a visible
                    # control. Require actual light application text/icons.
                    panel = img[PAD:-PAD, PAD:-PAD]
                    assert cv2.countNonZero(cv2.inRange(panel, (140,) * 3, (255,) * 3)) > 100
                marker = opt.window or img[30, mark_x(i)].min() > 200
                print(name, count, bool(marker), flush=True)
                result["stages"][name] = [count, bool(marker)]
                if name in (
                    "main",
                    "more-panel",
                    "settings",
                    "selection-hover",
                    "opacity",
                    "tray-menu",
                    "tray-hover",
                ) or action in ("drag", "shield"):
                    cv2.imwrite(str(base) + "-" + name + ".png", img)
            if proc:
                stop_recorder(proc)
                assert proc.returncode == 0, "Desktop Duplication failed"
            result["rtp"] = rx.evaluate("stats()")
            data = rx.evaluate("finish()")
            base.with_suffix(".webm").write_bytes(base64.b64decode(data))
            result["droppedGuard"] = tx.evaluate("lost")
            tx.evaluate("stop()")
            rx.evaluate("stop()")
            stage(0, "guard", 0, 0)
        tray_origin = result.get("trayPopup", {}).get("origin")
        result["receiverReplay"] = decode(
            base.with_suffix(".webm"), result.get("dragOrigin"), tray_origin
        )
        if not opt.window:
            result["desktopReplay"] = decode(
                base.with_suffix(".mp4"), result.get("dragOrigin"), tray_origin
            )
        (opt.output / f"{prefix}.json").write_text(json.dumps(result, indent=2), encoding="utf-8")
        print(result, flush=True)
        verify(result)
    finally:
        sender.close()
        receiver.close()


with sync_playwright() as pw:
    runs = [False, True] if opt.protected == "both" and not opt.live else [opt.protected == "on"]
    for on in runs:
        # Publish only verified recordings. Discard unverified pixels on a
        # failed exercise, leaving just numeric diagnostics for debugging.
        with tempfile.TemporaryDirectory(prefix="mc-share-recording-") as tmp:
            test(pw, on, Path(tmp))
            for artifact in Path(tmp).iterdir():
                shutil.copyfile(artifact, opt.output / artifact.name)
