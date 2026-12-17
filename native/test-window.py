"""Opt-in, own-HWND Windows smoke test. No global input events or desktop captures."""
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
with tempfile.TemporaryDirectory(prefix="mc-隐身-") as folder:
    settings = Path(folder) / "settings.dpapi"
    def seed(on):
        value = json.dumps(dict(setup=True, stealth=on, toggle="", shot="", alpha=55)).encode()
        settings.write_bytes(win32crypt.CryptProtectData(value, "test", None, None, None, 1))
    def saved():
        return json.loads(win32crypt.CryptUnprotectData(settings.read_bytes(),None,None,None,1)[1])["stealth"]
    def smoke(expected, change):
        env = dict(os.environ, MC_NATIVE_HOME=folder)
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
            time.sleep(.65)
            _,_,width,height=gui.GetClientRect(hwnd)
            def check():
                val=c.c_ulong()
                assert api.GetWindowDisplayAffinity(c.c_void_p(hwnd),c.byref(val)), "readback failed"
                print("Expected", expected, "affinity", val.value, width, height,flush=True)
                assert val.value == (17 if expected else 0)
            check()
            def click(x,y):
                point=win32api.MAKELONG(round(x*width/940),round(y*height/560))
                gui.PostMessage(hwnd,wc.WM_MOUSEMOVE,0,point)

                gui.PostMessage(hwnd,wc.WM_LBUTTONDOWN,wc.MK_LBUTTON,point)

                gui.PostMessage(hwnd,wc.WM_LBUTTONUP,0,point)
                time.sleep(.6)
            if change:
                click(800,29)
                click(875,140)
                print("saved preference", saved(),flush=True)
                check()
                assert saved() != expected, "toggle was not persisted"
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
print("PASS: protected, unprotected, protected again with persisted settings")
