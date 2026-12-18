"""Own-HWND Windows smoke test. Optional compositor check samples synthetic markers."""
import ctypes as c
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

import win32api
import win32con as wc
import win32crypt
import win32gui as gui
import win32process

api = c.windll.user32
api.SetProcessDpiAwarenessContext(c.c_void_p(-4))
exe = Path(sys.argv[1]).resolve(strict=True)


def check_outline(hwnd):
    # A transparent painted corner alone still leaves rectangular acrylic.
    _, _, w, h = gui.GetClientRect(hwnd)
    gdi = c.windll.gdi32
    gdi.CreateRectRgn.restype = c.c_void_p
    region = c.c_void_p(gdi.CreateRectRgn(0, 0, 0, 0))
    assert region.value
    try:
        assert api.GetWindowRgn(c.c_void_p(hwnd), region) == 3, "Expected a rounded window region"
        for x, y in ((0, 0), (w - 1, 0), (w - 1, h - 1), (0, h - 1)):
            assert not gdi.PtInRegion(region, x, y), ("Square corner", x, y)
        assert gdi.PtInRegion(region, w - 1, h // 2)
        assert gdi.PtInRegion(region, w // 2, h - 1)
    finally:
        gdi.DeleteObject(region)


def check_backdrop(hwnd):
    """Check actual composited pixels. A rounded hit region alone can pass
    even when the acrylic layer is a dark rectangle outside the client."""
    l, t, r, b = gui.GetWindowRect(hwnd)
    patch = gui.CreateWindowEx(
        wc.WS_EX_NOACTIVATE | wc.WS_EX_TOOLWINDOW | wc.WS_EX_TOPMOST,
        "STATIC", "", wc.WS_POPUP | wc.SS_BLACKRECT | wc.SS_NOTIFY,
        l-24, t-24, r-l+48, b-t+48, 0, 0, 0, None,
    )
    try:
        gui.SetWindowPos(patch, hwnd, 0, 0, 0, 0, wc.SWP_NOACTIVATE |
                         wc.SWP_SHOWWINDOW | wc.SWP_NOMOVE | wc.SWP_NOSIZE)
        gui.UpdateWindow(patch)
        time.sleep(.45)
        c.windll.dwmapi.DwmFlush()
        assert gui.GetWindowRect(hwnd) == (l,t,r,b)
        dc = gui.GetDC(0)
        try:
            for x, y, dx, dy in ((l,t,1,1), (r-1,t,-1,1), (r-1,b-1,-1,-1), (l,b-1,1,-1)):
                def sample(n, owner):
                    pt = (x + dx*n, y + dy*n)
                    assert gui.WindowFromPoint(pt) == owner, ("Corner occluded", pt)
                    color = gui.GetPixel(dc, *pt)
                    assert 0 <= color <= 0xffffff
                    return tuple((color >> shift) & 255 for shift in (0,8,16))
                outside, corner, inside = sample(-1, patch), sample(0, patch), sample(18, hwnd)
                # Allow a smooth system drop shadow but no abrupt step at (0,0).
                assert max(abs(a-b) for a,b in zip(outside, corner)) <= 6, (outside, corner)
                assert max(abs(a-b) for a,b in zip(outside, inside)) >= 12, (outside, inside)
        finally:
            gui.ReleaseDC(0, dc)
    finally:
        gui.DestroyWindow(patch)


def sample_marker(hwnd, xy, expected):
    """Compare a single pixel over two system-color patches behind this app.

    Never save captured data. A single GDI path does not cover meeting clients.
    """
    x, y = gui.ClientToScreen(hwnd, xy)
    samples = []
    for style in (wc.SS_BLACKRECT, wc.SS_WHITERECT):
        patch = gui.CreateWindowEx(
            wc.WS_EX_NOACTIVATE | wc.WS_EX_TOOLWINDOW | wc.WS_EX_TOPMOST,
            "STATIC", "", wc.WS_POPUP | style, x - 15, y - 15, 31, 31,
            0, 0, 0, None,
        )
        try:
            gui.SetWindowPos(patch, hwnd, x - 15, y - 15, 31, 31,
                             wc.SWP_NOACTIVATE | wc.SWP_SHOWWINDOW)
            gui.UpdateWindow(patch)
            c.windll.dwmapi.DwmFlush()
            time.sleep(.16)
            assert gui.WindowFromPoint((x, y)) == hwnd, "The test surface is occluded"
            dc = gui.GetDC(0)
            dest = gui.CreateCompatibleDC(dc)
            pixel = gui.CreateCompatibleBitmap(dc, 1, 1)
            old = gui.SelectObject(dest, pixel)
            try:
                gui.BitBlt(dest, 0, 0, 1, 1, dc, x, y, wc.SRCCOPY | 0x40000000)
                color = gui.GetPixel(dest,0,0)
                assert 0 <= color <= 0xffffff
                samples.append(tuple((color >> shift) & 255 for shift in (0,8,16)))
            finally:
                gui.SelectObject(dest, old)
                gui.DeleteObject(pixel)
                gui.DeleteDC(dest)
                gui.ReleaseDC(0, dc)
        finally:
            gui.DestroyWindow(patch)
    # STATIC rectangles use system colors. SS_BLACKRECT is dark gray on some themes.
    colors = [win32api.GetSysColor(i) for i in (wc.COLOR_3DDKSHADOW, wc.COLOR_3DHILIGHT)]
    assert colors[0] != colors[1], "Indistinguishable test colors"
    follows_patch = all(
        abs(sample - ((color >> (8 * i)) & 255)) < 8
        for rgb, color in zip(samples, colors)
        for i, sample in enumerate(rgb)
    )
    print("GDI marker visible through app:", follows_patch, flush=True)
    assert follows_patch == expected, "Unexpected GDI marker result"


with tempfile.TemporaryDirectory(prefix="mc-隐身-") as folder:
    settings = Path(folder) / "settings.dpapi"
    def seed(on, setup=True, **options):
        value = json.dumps(dict(setup=setup, stealth=on, toggle="", shot="", alpha=55, **options)).encode()
        settings.write_bytes(win32crypt.CryptProtectData(value, "test", None, None, None, 1))
    def preferences():
        return json.loads(win32crypt.CryptUnprotectData(settings.read_bytes(),None,None,None,1)[1])
    def smoke(expected, change, setup_phase=0, *, sample=False, tray=False):
        env = dict(os.environ, MC_NATIVE_HOME=folder)
        if sample:
            env.update(MC_ASR_OFFLINE="1", HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1")
        startup = subprocess.STARTUPINFO()
        startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
        startup.wShowWindow = wc.SW_HIDE
        p = subprocess.Popen([exe],env=env,startupinfo=startup)
        found = []
        def collect(hwnd,_):
            if win32process.GetWindowThreadProcessId(hwnd)[1] == p.pid and gui.GetWindowText(hwnd) == 'MeetingCopilot' and gui.IsWindowVisible(hwnd):
                found.append(hwnd)
        try:
            for _ in range(100):
                gui.EnumWindows(collect,None)
                if found: break
                time.sleep(.1)
            assert found,("window not found",p.poll())
            hwnd = found[0]
            time.sleep(1.7)
            _,_,width,height=gui.GetClientRect(hwnd)
            def check(on=expected):
                val=c.c_ulong()
                # SetWindowDisplayAffinity precedes encrypted persistence. Wait for
                # both to settle without clicking again or accepting a stale state.
                deadline = time.monotonic() + 3
                while True:
                    assert api.GetWindowDisplayAffinity(c.c_void_p(hwnd),c.byref(val)), "readback failed"
                    if val.value == (17 if on else 0) and preferences()["stealth"] == on:
                        break
                    assert time.monotonic() < deadline, (on, val.value, "protection did not settle")
                    time.sleep(.05)
                print("Expected", on, "affinity", val.value, width, height,flush=True)
            check()
            def click(x,y):
                point=win32api.MAKELONG(round(x*width/940),round(y*height/560))
                if "--position-pointer" in sys.argv:
                    # Align physical and posted positions. Windows can send
                    # extra moves when a button captures/releases the mouse.
                    target = gui.ClientToScreen(hwnd, (round(x*width/940), round(y*height/560)))
                    assert gui.WindowFromPoint(target) == hwnd, "Test window is occluded"
                    saved = gui.GetCursorPos()
                    win32api.SetCursorPos(target)
                    time.sleep(.08)
                try:
                    # Restoring the original cursor can emit WM_MOUSELEAVE, so winit
                    # needs a distinct in-window move before a repeated coordinate.
                    gui.PostMessage(hwnd,wc.WM_MOUSEMOVE,0,point-3)
                    gui.PostMessage(hwnd,wc.WM_MOUSEMOVE,0,point)
                    gui.PostMessage(hwnd,wc.WM_LBUTTONDOWN,wc.MK_LBUTTON,point)
                    gui.PostMessage(hwnd,wc.WM_LBUTTONUP,0,point)
                    time.sleep(.6)
                finally:
                    if "--position-pointer" in sys.argv and gui.GetCursorPos() == target:
                        win32api.SetCursorPos(saved)
            if not expected and not change and not tray and not sample and not setup_phase:
                for factor in (1, .9):
                    if factor != 1:
                        gui.SetWindowPos(hwnd, 0, 0, 0, round(width*factor), round(height*factor),
                                         wc.SWP_NOACTIVATE | wc.SWP_NOMOVE | wc.SWP_NOZORDER)
                        time.sleep(.6)
                    check_outline(hwnd)
                    check_backdrop(hwnd)
                print("PASS: actual acrylic corner pixels before and after resize", flush=True)
                return
            if tray:
                # Post the exact shell callback to this process only. This
                # exercises the overflow path even if Explorer hides the icon.
                targets = []
                def collect_tray(window, _):
                    if (win32process.GetWindowThreadProcessId(window)[1] == p.pid
                            and gui.GetClassName(window) == "tray_icon_app"):
                        targets.append(window)
                gui.EnumWindows(collect_tray, None)
                assert len(targets) == 1
                def thread(window):
                    return win32process.GetWindowThreadProcessId(window)[0]
                assert thread(targets[0]) != thread(hwnd), "Explorer shares the render thread"
                def right_click(protected):
                    for event in (wc.WM_RBUTTONDOWN, wc.WM_RBUTTONUP):
                        gui.PostMessage(targets[0], 6002, 0, event)
                    time.sleep(.45)
                    popups = []
                    def collect_popup(window, _):
                        if (win32process.GetWindowThreadProcessId(window)[1] == p.pid
                                and gui.GetClassName(window) == "MeetingCopilot.TrayMenu"
                                and gui.IsWindowVisible(window)):
                            popups.append(window)
                    gui.EnumWindows(collect_popup, None)
                    assert len(popups) == 1, "No standalone tray popup"
                    menu = popups[0]
                    assert thread(menu) == thread(targets[0])
                    l, t, r, b = gui.GetWindowRect(menu)
                    scale = api.GetDpiForWindow(c.c_void_p(menu)) / 96
                    assert abs(r-l-160*scale) <= 1 and abs(b-t-140*scale) <= 1, (r-l,b-t)
                    val = c.c_ulong()
                    assert api.GetWindowDisplayAffinity(c.c_void_p(menu), c.byref(val))
                    assert val.value == (17 if protected else 0), "Incorrect tray protection"
                    return menu
                def choose(menu, row):
                    for key in [wc.VK_HOME] + [wc.VK_DOWN] * row + [wc.VK_RETURN]:
                        gui.PostMessage(menu, wc.WM_KEYDOWN, key, 1)
                        time.sleep(.05)
                    time.sleep(.55)
                    assert not gui.IsWindow(menu) or not gui.IsWindowVisible(menu)
                for _ in range(3):
                    right_click(expected)
                    menu = right_click(expected)
                    gui.PostMessage(menu, wc.WM_KEYDOWN, wc.VK_ESCAPE, 1)
                    time.sleep(.2)
                    assert not gui.IsWindow(menu)
                    # A responsive Win32 pump alone does not prove egui handles input.
                    for value in (not expected, expected):
                        click(800, 29)
                        check(value)
                        assert preferences()["stealth"] == value
                choose(right_click(expected), 1)  # Settings
                click(894, 69)    # More
                click(897, 228)   # Live protection below the closed pairing section
                check(not expected)
                click(822, 531)   # Cancel the remaining draft
                assert preferences()["stealth"] != expected
                check(not expected)
                target = gui.ClientToScreen(hwnd, (120, 110))
                choose(right_click(not expected), 0)  # Hide
                assert gui.WindowFromPoint(target) != hwnd, "Hide failed"
                menu = right_click(not expected)
                assert gui.WindowFromPoint(target) != hwnd, "Right-click revealed the hidden app"
                gui.PostMessage(menu, wc.WM_KEYDOWN, wc.VK_ESCAPE, 1)
                time.sleep(.3)
                assert not gui.IsWindow(menu) or not gui.IsWindowVisible(menu)
                assert gui.WindowFromPoint(target) != hwnd, "Dismissal revealed the hidden app"
                choose(right_click(not expected), 2)  # Restore directly into Audio
                assert gui.WindowFromPoint(target) == hwnd, "Tray restore failed"
                check(not expected)
                click(910, 26)
                choose(right_click(not expected), 0)
                assert gui.WindowFromPoint(target) != hwnd
                choose(right_click(not expected), 3)  # Quit with the main window hidden
                assert p.wait(timeout=5) == 0
                print("PASS: standalone tray settings, toggle, cancel, hidden menu, audio and quit")
                return
            if sample:
                import psutil
                worker = psutil.Process(p.pid)
                assert preferences()["backend"] == "local-realtime"
                assert not (Path(folder) / "sessions.json").exists()
                click(851, 28)  # Preferences
                click(680, 69)  # Audio
                click(821, 114)  # Speech recognition
                click(615, 208)  # Bundled speech, no capture
                deadline = time.monotonic() + 90
                while worker.children() and time.monotonic() < deadline:
                    time.sleep(.2)
                assert not worker.children(), "Local decoder did not exit"
                time.sleep(.6)
                click(890, 530)  # Save the verdict
                verdict = preferences()["verdicts"][5]
                assert verdict and verdict["ok"], "No final words from the local decoder"
                assert not (Path(folder) / "sessions.json").exists(), "Trial touched meeting history"
                print("Packaged Paraformer returned final text without meeting history", flush=True)
            elif setup_phase == 1:
                click(886, 530)  # Plan -> models
                click(622, 530)  # Save for later
                cfg = preferences()
                assert not cfg["setup"] and cfg["setupStep"] == 1
                print("Quick setup saved at Models", flush=True)
            elif setup_phase == 2:
                click(884, 531)  # Models -> local meters
                click(888, 532)  # Meters -> review
                click(891, 529)  # Finish
                cfg = preferences()
                assert cfg["setup"] and cfg["setupStep"] == 0
                assert not any(cfg[role]["key"] for role in ("text", "vision", "realtime", "segment"))
                print("Quick setup resumed and finished without credentials", flush=True)
            elif change:
                if "--check-compositor" in sys.argv:
                    def window_classes():
                        visible = {}
                        def owned(window, _):
                            if win32process.GetWindowThreadProcessId(window)[1] == p.pid and gui.IsWindowVisible(window):
                                visible[window] = (gui.GetClassName(window), len(gui.GetWindowText(window)))
                        gui.EnumWindows(owned, None)
                        return visible
                    baseline = window_classes()
                    assert hwnd in baseline and all(
                        key == hwnd or value == ("Winit Thread Event Target", 0)
                        for key,value in baseline.items()
                    ), "Unexpected window at startup"
                    # Keep hover and click distinct so winit sees a new pointer
                    # position when the OS cursor is outside the test window.
                    point = win32api.MAKELONG(round(796*width/940),round(28*height/560))
                    gui.PostMessage(hwnd,wc.WM_MOUSEMOVE,0,point)
                    time.sleep(1.15)
                    assert window_classes() == baseline, "New window on hover"
                click(800,29)
                check(not expected)
                assert preferences()["stealth"] != expected, "toggle was not persisted"
                if "--check-compositor" in sys.argv:
                    assert window_classes() == baseline, "New window on shield click"
                    for x,y in ((680,100),(320,300)):
                        sample_marker(hwnd,(round(x*width/940),round(y*height/560)),not expected)
                print("saved preference", preferences()["stealth"],flush=True)
            elif "--check-compositor" in sys.argv:
                def appearance(alpha, frost):
                    cfg = preferences()
                    value = c.c_int()
                    hr = c.windll.dwmapi.DwmGetWindowAttribute(
                        c.c_void_p(hwnd), 38, c.byref(value), c.sizeof(value))
                    print("Opacity / frost / backdrop / HRESULT:", cfg["alpha"],
                          cfg["frost"], value.value, hr, flush=True)
                    assert (cfg["alpha"], cfg["frost"]) == (alpha, frost)
                    if hr == 0:
                        assert value.value == (3 if frost and alpha < 100 else 1)
                click(750, 29)
                appearance(55, True)
                click(752, 165)
                appearance(55, False)
                click(748, 166)
                appearance(55, True)
                click(557, 132)
                appearance(15, True)
                click(680, 132)
                appearance(80, True)
                click(743, 130)
                appearance(100, True)
                click(620, 131)
                appearance(55, True)
                check_outline(hwnd)
                gui.SetWindowPos(hwnd, 0, 0, 0, round(width * .9), round(height * .9),
                                 wc.SWP_NOACTIVATE | wc.SWP_NOMOVE | wc.SWP_NOZORDER)
                time.sleep(.6)
                check_outline(hwnd)
                check()
                print("PASS: four clipped corners before and after resize")
        finally:
            for window in found:
                if gui.IsWindow(window): gui.PostMessage(window,wc.WM_CLOSE,0,0)
            try: p.wait(timeout=5)
            except subprocess.TimeoutExpired:
                p.terminate()
                p.wait(timeout=3)
            assert p.returncode == 0, p.returncode
    seed(True)
    smoke(True,True)
    smoke(False,True)
    smoke(True,False)
    if "--check-compositor" in sys.argv:
        seed(False, frost=True)
        smoke(False, False)
        seed(True, setup=False)
        smoke(True,False,1)
        smoke(True,False,2)
    if "--check-tray" in sys.argv:
        for on in (False, True):
            seed(on, trayNoticeShown=True)
            smoke(on, False, tray=True)
    if "--check-local-asr" in sys.argv:
        seed(False, backend="local-realtime", localModel="paraformer-zh-streaming", language="zh")
        smoke(False, False, sample=True)
print("PASS: protected, unprotected, protected again with persisted settings")
