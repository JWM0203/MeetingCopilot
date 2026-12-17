"""Local test call. Shares a guarded test area to a second browser and verifies decoded recordings."""

import argparse
import base64
import ctypes as c
import json
import os
import subprocess
import tempfile
import time
from concurrent.futures import Future
from contextlib import ExitStack, contextmanager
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
    "--appearance", action="store_true", help="Exercise blur and all opacity presets"
)
opt = parser.parse_args()
opt.output.mkdir(parents=True, exist_ok=True)
js = Path(__file__).with_name("share-probe.js").read_text(encoding="utf8")
sw, sh = api.GetSystemMetrics(0), api.GetSystemMetrics(1)
assert api.GetSystemMetrics(80) == 1, "This fixture requires a single display"
blue = (197, 150, 25)
class_name = "MCShareTest-" + str(os.getpid())
wcdef = gui.WNDCLASS()
brush = gui.CreateSolidBrush(api.RGB(*reversed(blue)))


def window_proc(window, message, w, l):
    if message == wc.WM_PAINT:
        dc, paint = gui.BeginPaint(window)
        gui.FillRect(dc, gui.GetClientRect(window), brush)
        gui.EndPaint(window, paint)
        return 0
    return gui.DefWindowProc(window, message, w, l)


wcdef.lpfnWndProc = window_proc
wcdef.hInstance = api.GetModuleHandle(None)
wcdef.lpszClassName = class_name
wcdef.hbrBackground = brush
gui.RegisterClass(wcdef)
PAD = 64
STEP = 40 if opt.appearance else 55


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
    hwnd = patch = marker = None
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
        affinity = c.c_ulong()
        assert user.GetWindowDisplayAffinity(c.c_void_p(hwnd), c.byref(affinity))
        assert affinity.value == (17 if on else 0)
        _, _, cw, ch = gui.GetClientRect(hwnd)
        w, h = (cw + 2 * PAD + 1) // 2 * 2, (ch + 2 * PAD + 1) // 2 * 2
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
        marker = gui.CreateWindowEx(
            0,
            "STATIC",
            "",
            wc.WS_CHILD | wc.WS_VISIBLE | wc.SS_WHITERECT,
            PAD,
            18,
            36,
            28,
            patch,
            0,
            None,
            None,
        )
        gui.UpdateWindow(patch)
        idle(0.3)
        assert gui.WindowFromPoint((x + 10, y + 10)) == patch
        dc = gui.GetDC(patch)
        color = gui.GetPixel(dc, 10, 10)
        gui.ReleaseDC(patch, dc)
        assert color == api.RGB(*reversed(blue)), "Missing test backing"
        assert gui.WindowFromPoint((x + PAD + 100, y + PAD + 100)) == hwnd

        def stage(i, action, a, b):
            gui.SetWindowPos(
                marker, 0, PAD + i * STEP, 18, 36, 28, wc.SWP_NOACTIVATE | wc.SWP_NOZORDER
            )
            gui.UpdateWindow(patch)
            if action == "key":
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
                    assert user.GetWindowDisplayAffinity(c.c_void_p(hwnd), c.byref(affinity))
                    assert affinity.value == 17
            else:
                pt = api.MAKELONG(round(a * cw / 940), round(b * ch / 560))
                gui.PostMessage(hwnd, wc.WM_MOUSEMOVE, 0, pt)
                if action == "click":
                    gui.PostMessage(hwnd, wc.WM_LBUTTONDOWN, wc.MK_LBUTTON, pt)
                    gui.PostMessage(hwnd, wc.WM_LBUTTONUP, 0, pt)

        rect = {
            "x": x,
            "y": y,
            "w": w,
            "h": h,
            "screenW": sw,
            "screenH": sh,
            "windowOnly": opt.window or opt.document,
        }
        print("fixture", rect, flush=True)
        yield rect, stage
    finally:
        if hwnd and gui.IsWindow(hwnd):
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
        done.result(timeout=5)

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
    background = cv2.countNonZero(cv2.inRange(panel, (161, 114, 0), (233, 186, 61)))
    if opt.window:
        black = cv2.countNonZero(cv2.inRange(panel, (0, 0, 0), (30, 30, 30)))
        background = max(background, black)
    return panel.shape[0] * panel.shape[1] - background


def frame(tab):
    data = tab.evaluate("received()")
    assert data, "No frame received"
    return cv2.imdecode(np.frombuffer(base64.b64decode(data), dtype=np.uint8), cv2.IMREAD_COLOR)


def decode(path):
    cap = cv2.VideoCapture(str(path))
    assert cap.isOpened(), path
    counts = []
    seen = set()
    backdrop = 0
    black = 0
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
            for i in range(len(stages)):
                if img[30, PAD + 18 + i * STEP].min() > 200:
                    seen.add(i)
    cap.release()
    assert len(counts) > 12, "Empty/frozen recording"
    return {
        "frames": len(counts),
        "maxChangedPixels": max(counts),
        "minChangedPixels": min(counts),
        "markers": sorted(seen),
        "backdropFrames": backdrop,
        "blackFrames": black,
    }


stages = [
    ("main", "hover", 360, 32),
    ("shield-hover", "hover", 796, 28),
    ("shield-panel", "click", 800, 29),
    ("menu-hover", "hover", 866, 139),
    ("outside", "click", 454, 385),
    ("opacity", "click", 750, 29),
    ("blur-hover", "hover", 751, 162),
    ("dismiss", "click", 451, 403),
    ("settings", "click", 851, 29),
    ("models", "click", 753, 69),
    ("dropdown", "click", 886, 157),
    ("selection-hover", "hover", 856, 194),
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
if not opt.window:
    for n in (1, 2):
        stages.extend([(f"hidden-{n}", "visibility", 0, 0), (f"restored-{n}", "visibility", 1, 0)])


def verify(result):
    assert result["rtp"][0] > 20 and result["rtp"][1] > 0, "No active video receive path"
    assert result["droppedGuard"] == 0, "Test area was covered"
    for name, (changed, marker) in result["stages"].items():
        assert marker, "Stale frame in " + name
        if result["protected"] or opt.document or name.startswith("hidden-"):
            assert changed == 0, ("Unexpected pixels", name, changed)
        else:
            assert changed > 100000, ("Missing control", name, changed)
    for key in ["receiverReplay"] if opt.window else ["receiverReplay", "desktopReplay"]:
        replay = result[key]
        if not opt.window:
            assert replay["markers"] == list(range(len(stages))), ("Incomplete replay", key)
        if result["protected"] or (opt.document and key == "receiverReplay"):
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


def test(pw, on):
    prefix = (
        ("edge" if opt.edge else "chrome")
        + ("-appearance" if opt.appearance else "")
        + ("-window-" if opt.window else "-document-" if opt.document else "-screen-")
        + ("on" if on else "off")
    )
    base = opt.output / prefix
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
                "stages": {},
            }
            for i, (name, action, x, y) in enumerate(stages):
                stage(i, action, x, y)
                idle(1.15 if action == "hover" else 0.75)
                if name in changes:
                    sealed = (Path(tmp) / "settings.dpapi").read_bytes()
                    cfg = json.loads(win32crypt.CryptUnprotectData(sealed, None, None, None, 1)[1])
                    assert (cfg["alpha"], cfg["frost"]) == changes[name][2:], name
                img = frame(rx)
                assert img.shape[:2] == (rect["h"], rect["w"]), "Receiver resolution changed"
                count = measure(img)
                marker = opt.window or img[30, PAD + 18 + i * STEP].min() > 200
                print(name, count, bool(marker), flush=True)
                result["stages"][name] = [count, bool(marker)]
                if name in ("main", "shield-panel", "settings", "selection-hover", "opacity"):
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
        result["receiverReplay"] = decode(base.with_suffix(".webm"))
        if not opt.window:
            result["desktopReplay"] = decode(base.with_suffix(".mp4"))
        base.with_suffix(".json").write_text(json.dumps(result, indent=2), encoding="utf-8")
        print(result, flush=True)
        verify(result)
    finally:
        sender.close()
        receiver.close()


with sync_playwright() as pw:
    for on in [False, True] if opt.protected == "both" else [opt.protected == "on"]:
        test(pw, on)
