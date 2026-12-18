"""Windows Remote Control E2E. Isolated profile, pinned loopback TLS or a real HTTPS relay with --wan, synthetic microphone. No billing without --cloud."""

import argparse
import base64
import ctypes
import hashlib
import ipaddress
import json
import os
import re
import select
import socket
import socketserver
import ssl
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import wave
from contextlib import contextmanager
from pathlib import Path

import numpy as np
import psutil
import win32api
import win32con as wc
import win32crypt
import win32gui as gui
import win32process
import zxingcpp
from cryptography import x509
from cryptography.hazmat.primitives import serialization as ser
from PIL import ImageGrab
from playwright.sync_api import sync_playwright

ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))

WAN_TIMEOUT = 45
WAN_QR = re.compile(
    r"https://([a-z0-9-]{8,63}\.tunnl\.gg)/pair/"
    r"[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}"
)


def wait(check, limit=6):
    t = time.monotonic() + limit
    while time.monotonic() < t:
        result = check()
        if result:
            return result
        time.sleep(0.075)
    raise RuntimeError("timeout")


class Desktop:
    def __init__(self, directory, mode, exe, wan=False):
        self.home = directory
        self.mode = mode
        self.exe = exe
        self.wan = wan
        self.saved = Path(os.environ["APPDATA"]) / "MeetingCopilotNative/settings.dpapi"
        self.original = (
            hashlib.sha256(self.saved.read_bytes()).digest()
            if mode == "cloud"
            else None
        )
        cfg = {
            "setup": True,
            "stealth": False,
            "alpha": 100,
            "frost": False,
            "libraryEnabled": False,
            "toggle": "",
            "shot": "",
            "checkUpdates": False,
            "uiEn": False,
            "language": "zh",
            "backend": "cloud-realtime",
            "inputMode": "mic",
            "brief": True,
            "trayNoticeShown": True,
            "upgradeNoticeShown": True,
        }
        if mode == "cloud":
            original = json.loads(
                win32crypt.CryptUnprotectData(
                    self.saved.read_bytes(), None, None, None, 1
                )[1]
            )
            for k, host, scheme in [
                ("text", "api.deepseek.com", "https"),
                ("realtime", "aliyuncs.com", "wss"),
            ]:
                d = original[k]
                u = urllib.parse.urlparse(d["url"])
                assert d["key"] and u.scheme == scheme and not d.get("proxy")
                assert u.hostname == host or u.hostname.endswith("." + host)
                cfg[k] = d
        (directory / "settings.dpapi").write_bytes(
            win32crypt.CryptProtectData(
                json.dumps(cfg).encode("utf8"), "fixture", None, None, None, 1
            )
        )
        env = {k: v for k, v in os.environ.items() if not k.startswith("MC_REMOTE")}
        env["MC_NATIVE_HOME"] = str(directory)
        startup = subprocess.STARTUPINFO()
        startup.dwFlags |= subprocess.STARTF_USESHOWWINDOW
        startup.wShowWindow = wc.SW_HIDE
        self.p = subprocess.Popen(
            [self.exe],
            env=env,
            startupinfo=startup,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        self.proc = psutil.Process(self.p.pid)
        self.hwnd = 0

    def find(self):
        def enum(w, _):
            if (
                win32process.GetWindowThreadProcessId(w)[1] == self.p.pid
                and gui.GetWindowText(w) == "MeetingCopilot"
                and gui.IsWindowVisible(w)
            ):
                self.hwnd = w

        gui.EnumWindows(enum, None)
        return self.hwnd

    def ports(self):
        return [
            (c.laddr.ip, c.laddr.port)
            for c in self.proc.net_connections(kind="tcp")
            if c.status == "LISTEN"
        ]

    def init(self):
        wait(self.find, 10)
        time.sleep(2)
        _, _, self.w, self.h = gui.GetClientRect(self.hwnd)
        assert not self.ports()
        print(
            "Started isolated Rust window:",
            self.w,
            self.h,
            "listener off by default",
            flush=True,
        )
        self.click(855, 27)
        self.click(890, 68)

    def click(self, x, y):
        assert win32process.GetWindowThreadProcessId(self.hwnd)[1] == self.p.pid
        lp = win32api.MAKELONG(round(x * self.w / 940), round(y * self.h / 560))
        saved = gui.GetCursorPos()
        target = gui.ClientToScreen(
            self.hwnd, (round(x * self.w / 940), round(y * self.h / 560))
        )
        assert gui.WindowFromPoint(target) == self.hwnd, "Test window occluded"
        try:
            win32api.SetCursorPos(target)
            time.sleep(0.08)
            # After a cursor leave, winit can filter a repeated position before
            # egui sees it. Deliver a distinct in-window move before the click.
            gui.PostMessage(self.hwnd, wc.WM_MOUSEMOVE, 0, lp - 3)
            gui.PostMessage(self.hwnd, wc.WM_MOUSEMOVE, 0, lp)
            for event, fp in [(wc.WM_LBUTTONDOWN, 1), (wc.WM_LBUTTONUP, 0)]:
                gui.PostMessage(self.hwnd, event, fp, lp)
            time.sleep(0.60)
        finally:
            if gui.GetCursorPos() == target:
                win32api.SetCursorPos(saved)
        time.sleep(0.14)

    def shot(self):
        assert win32process.GetWindowThreadProcessId(self.hwnd)[1] == self.p.pid
        im = ImageGrab.grab(window=self.hwnd)
        assert im.width in range(self.w - 2, self.w + 3)
        return im

    def close(self):
        if (
            self.p.poll() is None
            and self.find()
            and win32process.GetWindowThreadProcessId(self.hwnd)[1] == self.p.pid
        ):
            gui.PostMessage(self.hwnd, wc.WM_CLOSE, 0, 0)
            self.p.wait(timeout=20)
        if self.original:
            assert self.original == hashlib.sha256(self.saved.read_bytes()).digest()
        print(
            "Quit. Original profile verified."
            if self.original
            else "Quit isolated desktop.",
            flush=True,
        )

    def pair_url(self):
        if self.wan:
            self.click(817, 143)
            self.click(653, 225)

            def read_qr():
                image = np.array(self.shot().convert("RGB"))
                pane = image[:, int(self.w * 0.60) :]
                for code in zxingcpp.read_barcodes(
                    pane, formats=zxingcpp.BarcodeFormat.QRCode
                ):
                    if WAN_QR.fullmatch(code.text):
                        return code.text

            url = wait(read_qr, 50)
            ports = self.ports()
            assert len(ports) == 1 and ports[0][0] == "127.0.0.1"
            self.port = ports[0][1]
            print("WAN QR validated. One loopback listener.", flush=True)
            return url
        self.click(627, 143)
        wait(self.ports)
        assert len(self.ports()) == 1 and self.ports()[0][0] == "127.0.0.1"
        self.port = self.ports()[0][1]
        snap = np.array(self.shot().convert("RGB"))
        x = int(self.w * 0.60)
        data = snap[:, x:]
        found = zxingcpp.read_barcode(data)
        if not found:
            raise RuntimeError("QR not found")
        assert found.text.startswith("https://127.0.0.1:" + str(self.port) + "/#")
        return found.text


def pin(port):
    cert = ssl.get_server_certificate(("127.0.0.1", port), timeout=4)
    key = x509.load_pem_x509_certificate(cert.encode()).public_key()
    der = key.public_bytes(ser.Encoding.DER, ser.PublicFormat.SubjectPublicKeyInfo)
    return base64.b64encode(hashlib.sha256(der).digest()).decode()


def browser(pw, desk, sample, link):
    assert desk.ports() == [("127.0.0.1", desk.port)]
    tls_args = (
        ["--disable-quic"]
        if desk.wan
        else ["--ignore-certificate-errors-spki-list=" + pin(desk.port)]
    )
    b = pw.chromium.launch(
        args=[
            *tls_args,
            "--use-fake-device-for-media-stream",
            *(["--use-fake-ui-for-media-stream"] if desk.mode == "cloud" else []),
            "--use-file-for-fake-audio-capture=" + str(sample),
            "--autoplay-policy=no-user-gesture-required",
            "--proxy-server=http://127.0.0.1:" + str(link.server_address[1]),
            "--proxy-bypass-list=<-loopback>",
        ]
    )
    return b


def init_browser(b, desk, url):
    page = b.new_page(
        viewport={"width": 390, "height": 844}, is_mobile=True, has_touch=True
    )
    page.set_default_timeout(WAN_TIMEOUT * 1000 if desk.wan else 6000)
    response = page.goto(url)
    if desk.wan:
        assert response and response.status == 200
        expected = urllib.parse.urlsplit(url)
        if urllib.parse.urlsplit(page.url).netloc == "tunnl.gg":
            # Follow the public service's ordinary browser notice only for our
            # just-created preview. Never bypass a browser certificate error.
            assert page.url.startswith("https://tunnl.gg/")
            source = response.request.redirected_from
            assert source and source.url == url
            location = source.response().headers["location"]
            assert location.startswith("https://tunnl.gg/#/warning?")
            redirect = urllib.parse.parse_qs(
                urllib.parse.urlsplit(location).fragment.partition("?")[2]
            )
            assert redirect.get("redirect") == [url]
            page.get_by_role("button", name="Continue to site", exact=True).click()
            print("Temporary site notice verified and acknowledged.", flush=True)
        page.wait_for_function(
            "location.origin === " + json.dumps("https://" + expected.netloc),
            timeout=45000,
        )
        page.wait_for_load_state("domcontentloaded")
        assert page.evaluate("location.origin") == "https://" + expected.netloc
    page.wait_for_timeout(700)

    page.locator("#code").wait_for(timeout=WAN_TIMEOUT * 1000 if desk.wan else 4800)
    assert page.evaluate(
        "isSecureContext && !location.hash && !state && document.querySelector('#code').textContent.length===6"
    )
    if desk.wan:
        assert page.evaluate(
            "typeof sealedSocket === 'function' && !(socket instanceof WebSocket) && socket.readyState === WebSocket.OPEN"
        )
    return page


def fixture(directory, cloud, wan=False):
    if not cloud:
        return (
            Path(__file__).resolve().parents[1] / "resources/test-audio/asr-test-zh.wav"
        )
    # Offline speech synthesis to a private temporary file, never to speakers.
    script = """$speaker=New-Object -ComObject SAPI.SpVoice
$speaker.Voice=($speaker.GetVoices()|Where-Object {$_.GetDescription().Contains("Huihui")}|Select-Object -First 1)
$speaker.Rate=0
$out=New-Object -ComObject SAPI.SpFileStream
$out.Format.Type=18
$out.Open("$env:RC_SAMPLE",3,$false)
try{
 $speaker.AudioOutputStream=$out
 $null=$speaker.Speak("请用一句话解释，为什么天空是蓝色的？")
}finally{$out.Close()}
"""
    path = directory / "speech.wav"
    subprocess.run(
        ["pwsh", "-NoProfile", "-Command", "$ErrorActionPreference='Stop';" + script],
        env=dict(os.environ, RC_SAMPLE=str(path)),
        check=True,
        capture_output=True,
    )
    sample = directory / "synth.wav"
    with wave.open(str(path)) as src:
        assert (
            src.getnchannels() == 1
            and src.getframerate() == 16000
            and src.getsampwidth() == 2
        )
        frames = src.readframes(src.getnframes())
    with wave.open(str(sample), "wb") as dst:
        dst.setparams((1, 2, 16000, 0, "NONE", ""))
        # Start the spoken question after the WAN microphone-ready round trip.
        dst.writeframes(bytes(76800 if wan else 19200) + frames + bytes(32000 * 10))
    return sample


def until(page, code, timeout=8):
    start = time.monotonic()
    while time.monotonic() - start < timeout:
        if page.evaluate("Boolean(" + code + ")"):
            return round(time.monotonic() - start, 2)
        page.wait_for_timeout(100)
    print(
        "state check failed",
        code,
        page.evaluate(
            "state ? [state.problem, state.lines.length,state.turn?.state, state.mic, state.ask,state.translations, state.busy, !!state.stream, state.receiving] : [socket?.readyState,finished]"
        ),
    )
    raise RuntimeError("deadline")


def ctrl(p, act):
    return p.locator('[data-act="' + act + '"]')


def toggle_grant(d, p, y, condition):
    # OS mouse input can arrive between cursor alignment and delivery of
    # WM_LBUTTONUP. Observe the actual peer state before retrying a missed click.
    for _ in range(3):
        if p.evaluate(condition):
            return
        d.click(900, y)
        p.wait_for_timeout(1500 if d.wan else 400)
    until(p, condition, WAN_TIMEOUT if d.wan else 8)


def approve(d, p):
    d.click(622, 195)
    until(
        p,
        "state && !state.mic && !state.ask && !state.lines.length",
        WAN_TIMEOUT if d.wan else 8,
    )
    assert ctrl(p, "mic").is_disabled() and ctrl(p, "ask").is_disabled()


def grant(d, p):
    approve(d, p)
    toggle_grant(d, p, 186, "state.ask && !state.mic")
    toggle_grant(d, p, 234, "state.ask && state.mic")
    if d.mode == "cloud":
        toggle_grant(d, p, 283, "state.translations")
    print(
        "Separate desktop grants OK; provider", p.evaluate("state.provider"), flush=True
    )


def begin(p, wan=False):
    ctrl(p, "mic").tap()
    p.locator("#confirm").tap()
    until(p, "state?.receiving && recording?.active", WAN_TIMEOUT if wan else 8)


def check_records(d, expected=1):
    f = d.home / "sessions.json"
    wait(lambda: f.exists())
    time.sleep(0.9)
    book = json.loads(f.read_text("utf8"))
    s = book["sessions"][0]
    print(
        "Persisted on desktop:",
        len(s["segments"]),
        "segments",
        len(s["turns"]),
        "turns",
    )
    assert len(s["turns"]) == expected
    return s


def browser_edge(host):
    # The route helper sees only the public DNS name. Never write the invitation.
    address = ""
    if scratch := os.environ.get("MC_TEST_WAN_DIR"):
        directory = Path(scratch)
        (directory / "host.txt").write_text(host, encoding="utf-8")
        edge = directory / "edge.txt"
        deadline = time.monotonic() + 25
        while time.monotonic() < deadline:
            try:
                address = edge.read_text(encoding="utf-8-sig").strip()
            except (FileNotFoundError, PermissionError):
                pass
            if address:
                break
            time.sleep(0.1)
    ip = ipaddress.IPv4Address(address or os.environ["MC_TEST_EDGE_IP"])
    assert ip.is_global and not ip.is_multicast
    return str(ip)


class Wire(socketserver.BaseRequestHandler):
    def handle(self):
        # Forward opaque TLS only to the exact endpoint selected by this run.
        origin = self.server.destination
        self.request.settimeout(3)
        with self.request.makefile("rb", buffering=0) as src:
            request = src.readline(256)
            notice = self.server.wan and request == b"CONNECT tunnl.gg:443 HTTP/1.1\r\n"
            if (
                not notice
                and request != b"CONNECT " + origin.encode("ascii") + b" HTTP/1.1\r\n"
            ):
                return
            for _ in range(24):
                if src.readline(1024) == b"\r\n":
                    break
            else:
                return
        if self.server.block.is_set():
            return
        try:
            with self.server.upstream(notice) as remote:
                if self.server.block.is_set():
                    return
                self.request.sendall(b"HTTP/1.1 200 Connection established\r\n\r\n")
                while not self.server.block.is_set():
                    for sock in select.select([self.request, remote], [], [], 0.04)[0]:
                        data = sock.recv(4096)
                        if not data:
                            return
                        if not self.server.stalled.is_set():
                            (remote if sock is self.request else self.request).sendall(
                                data
                            )
        except OSError:
            # Disconnects and interrupted CONNECT attempts are expected here.
            return


class Link(socketserver.ThreadingTCPServer):
    daemon_threads = True

    def __init__(self, port, relay=None):
        self.wan = relay is not None
        self.checked = 0
        self.route_lock = threading.Lock()
        self.invalid_route = threading.Event()
        if self.wan:
            self.destination = f"{relay}:443"
            self.adapter = int(os.environ["MC_TEST_BROWSER_IFINDEX"])
            assert 0 < self.adapter < 2**24
            source = ipaddress.IPv4Address(os.environ["MC_TEST_BROWSER_IP"])
            assert not (
                source.is_unspecified or source.is_loopback or source.is_multicast
            )
            self.source = str(source)
            assert self.source != os.environ.get("MC_RELAY_SOURCE_IPV4")
            self.edge = browser_edge(relay)
        else:
            self.destination = f"127.0.0.1:{port}"
        super().__init__(("127.0.0.1", 0), Wire)
        self.port = port
        self.block = threading.Event()
        self.stalled = threading.Event()
        threading.Thread(target=self.serve_forever, daemon=True).start()

    @contextmanager
    def upstream(self, notice=False):
        if not self.wan:
            with socket.create_connection(("127.0.0.1", self.port), timeout=3) as sock:
                yield sock
            return
        with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as sock:
            # WinSock ws2ipdef.h. Set in network byte order, read in host order.
            option = getattr(socket, "IP_UNICAST_IF", 31)
            sock.setsockopt(socket.IPPROTO_IP, option, self.adapter.to_bytes(4, "big"))
            sock.bind((self.source, 0))
            sock.settimeout(15)
            # The provider notice is hosted at a separate public origin.
            edge = self.edge
            if notice:
                resolved = socket.getaddrinfo(
                    "tunnl.gg", 443, socket.AF_INET, socket.SOCK_STREAM
                )
                allowed = [
                    entry[-1][0]
                    for entry in resolved
                    if ipaddress.ip_address(entry[-1][0]).is_global
                ]
                assert allowed
                # Prefer the address routed by the test runner when both names share it.
                edge = self.edge if self.edge in allowed else allowed[0]
            sock.connect((edge, 443))
            if (
                sock.getsockopt(socket.IPPROTO_IP, option) != self.adapter
                or sock.getsockname()[0] != self.source
                or sock.getpeername() != (edge, 443)
            ):
                self.invalid_route.set()
                raise OSError("Unexpected route")
            with self.route_lock:
                self.checked += 1
            yield sock

    def check_route(self, previous=0):
        if self.wan:
            assert not self.invalid_route.is_set() and self.checked > previous
            print(
                "Verified WAN adapter and edge on",
                self.checked,
                "connections.",
                flush=True,
            )

    def interrupt(self, page):
        before = self.checked
        self.block.set()
        try:
            until(page, "!state && !recording", 20 if self.wan else 4)
            page.wait_for_timeout(1300)
            assert page.evaluate("!state && !recording")
            if self.wan:
                assert page.evaluate(
                    """!finished && !document.querySelector('.line') &&
                    [...document.querySelectorAll('#lines,#partial,.quote,article h2,.body,.scope')]
                      .every(el => !el.textContent)"""
                )
        finally:
            self.block.clear()
        elapsed = until(
            page,
            "state && !recording && !state.stream && !state.busy",
            WAN_TIMEOUT if self.wan else 20,
        )
        self.check_route(before)
        return elapsed


def negative(d, p, b, url, link):
    import http.client

    c = ssl.create_default_context(
        cadata=ssl.get_server_certificate(("127.0.0.1", d.port), timeout=3)
    )
    for path, headers in [
        ("/", {"Host": "wrong.invalid"}),
        (
            "/link",
            {
                "Origin": "https://wrong.invalid",
                "Upgrade": "websocket",
                "Connection": "Upgrade",
                "Sec-WebSocket-Key": base64.b64encode(os.urandom(16)).decode(),
                "Sec-WebSocket-Version": "13",
            },
        ),
    ]:
        h = http.client.HTTPSConnection("127.0.0.1", d.port, context=c, timeout=4)
        h.request("GET", path, headers=headers)
        r = h.getresponse()
        print("Invalid host or origin rejected", r.status, flush=True)
        assert r.status in (400, 403, 421)
        h.close()
    second = b.new_page()
    second.goto(url)
    until(
        second,
        "finished && !joined && !state && !document.querySelector('#code').textContent",
    )
    second.close()
    print("Used invite rejected.", flush=True)
    p.evaluate("send('start',{stream:6})")
    p.wait_for_timeout(450)
    assert p.evaluate("!state && !recording")
    grant(d, p)
    # Chromium denies unlisted permissions for this disposable origin.
    p.context.grant_permissions([], origin=p.evaluate("location.origin"))
    assert (
        p.evaluate("navigator.permissions.query({name:'microphone'}).then(x=>x.state)")
        == "denied"
    )
    ctrl(p, "mic").tap()
    p.locator("#confirm").tap()
    until(
        p,
        "document.querySelector('.toast').textContent.includes('未授权') && !recording && !state.stream",
    )
    p.wait_for_timeout(600)
    toggle_grant(d, p, 235, "!state.mic && state.ask")
    p.evaluate("send('start',{stream:77})")
    p.wait_for_timeout(450)
    assert p.evaluate("!state.stream && !state.problem && !state.busy")
    print("Denied microphone and unapproved commands OK.", flush=True)
    link.stalled.set()
    try:
        until(p, "!state && !recording", 13)
    finally:
        link.stalled.clear()
    until(p, "state && !state.mic && state.ask && !state.stream", 12)
    print("Heartbeat timeout and resync OK.", flush=True)
    d.click(910, 26)
    d.click(230, 27)
    d.click(96, 75)
    until(p, 'finished && !state && !recording && !document.querySelector(".line")', 5)
    wait(lambda: not d.ports())
    print("Meeting switch clears the browser and releases the port.", flush=True)


def revoke(d, p):
    d.click(665, 141)
    until(
        p,
        """finished && !state && !recording && !document.querySelector(".line") &&
        [...document.querySelectorAll('#code,#lines,#partial,.quote,article h2,.body,.info,.scope,.toast')]
          .every(el => !el.textContent)""",
        WAN_TIMEOUT if d.wan else 4,
    )
    wait(lambda: not d.ports(), 15 if d.wan else 6)
    print("Revocation stopped the service and cleared the browser.", flush=True)


def wan_dry(d, p, link):
    approve(d, p)
    sid = p.evaluate("state.sid")
    assert sid and p.evaluate("!!document.querySelector('.scope').textContent")
    print("Read-only approval OK. WAN reconnect in", link.interrupt(p), "s", flush=True)
    assert p.evaluate("state.sid") == sid
    assert p.evaluate("!state.mic && !state.ask && !state.lines.length && !state.turn")
    assert ctrl(p, "mic").is_disabled() and ctrl(p, "ask").is_disabled()
    assert d.ports() == [("127.0.0.1", d.port)]
    revoke(d, p)


def disconnections(d, p, link):
    grant(d, p)
    assert p.evaluate('state.provider==="bailian"')
    p.evaluate("""() => {
    window.approvals=0
    window.tracks=[]
    const nativeGet=navigator.mediaDevices.getUserMedia.bind(navigator.mediaDevices)
    navigator.mediaDevices.getUserMedia=async hints=>{
      approvals++
      const src=await nativeGet(hints)
      tracks.push(...src.getAudioTracks())
      return src
    }
 }""")
    begin(p, d.wan)
    p.wait_for_timeout(1350)
    print(
        "WAN drop during capture, resume check in"
        if d.wan
        else "Physical loopback drop during capture, resume check in",
        link.interrupt(p),
        "s",
        flush=True,
    )
    assert p.evaluate(
        "state.mic && state.ask && approvals===1 && tracks.every(t=>t.readyState==='ended') && !recording"
    )
    p.wait_for_timeout(1250)
    assert p.evaluate("!state.receiving && !state.stream && approvals===1")
    old = p.evaluate("state.lines.length")
    begin(p, d.wan)
    p.wait_for_timeout(8500 if d.wan else 6700)
    assert p.evaluate("state.receiving && approvals===2")
    ctrl(p, "mic").tap()
    until(
        p,
        "state && !state.busy && state.lines.length>" + str(old),
        WAN_TIMEOUT if d.wan else 20,
    )
    until(
        p,
        'state.lines.some(l=>l.text.includes("天空")&&/sky/i.test(l.translation))',
        WAN_TIMEOUT if d.wan else 25,
    )
    print("Recognized sky question and its English translation.", flush=True)
    assert p.evaluate("tracks.every(t=>t.readyState==='ended') && approvals===2")
    i = p.evaluate(
        'state.lines.findLastIndex(l=>l.text.includes("天空")&&/sky/i.test(l.translation))'
    )
    if d.wan:
        assert i >= old
        assert p.evaluate(
            "i => /为什么.*天空.*蓝/.test(state.lines[i].text) && /blue/i.test(state.lines[i].translation)",
            i,
        )
        print(
            "New segment after reconnection contains the full sky question and translation.",
            flush=True,
        )
    p.locator(".line").nth(i).tap()
    # Duplicate the logical request before the WAN wrapper encrypts each frame.
    p.evaluate("""() => {
    const original=socket.send.bind(socket)
    socket.send=packet=>{
        original(packet)
        if(typeof packet==='string' && JSON.parse(packet).type==='ask'){
            window.rid=JSON.parse(packet).request
            original(packet)
        }
    }
 }""")
    ctrl(p, "ask").tap()
    until(p, 'state.turn?.state==="streaming"', WAN_TIMEOUT if d.wan else 8)
    print(
        "WAN drop during answer, resume check in"
        if d.wan
        else "Physical loopback drop during answer, resume check in",
        link.interrupt(p),
        "s",
        flush=True,
    )
    p.evaluate("send('ask',{request:rid,segment:selection})")
    until(p, 'state.turn?.state==="done"', WAN_TIMEOUT if d.wan else 36)
    assert p.evaluate("!state.stream && approvals===2 && state.turn.body.length>8")
    if d.wan:
        assert p.evaluate("/散射|波长|scattering|wavelength/i.test(state.turn.body)")
        print("Answer correctly references scattering or wavelength.", flush=True)
    p.wait_for_timeout(1250)
    data = check_records(d)
    turns = data["turns"]
    assert turns[0]["id"] == p.evaluate("state.turn.id")
    assert turns[0]["text"].startswith(p.evaluate("state.turn.body"))
    assert data["segments"][i]["translation"] == p.evaluate(
        "state.lines[" + str(i) + "].translation"
    )
    assert data["segments"][i]["text"] == p.evaluate("state.lines[" + str(i) + "].text")
    print("Same ID, one persisted answer, all tracks ended.", flush=True)
    for w, h in [(320, 568), (390, 844), (844, 390), (1290, 782)]:
        p.set_viewport_size({"width": w, "height": h})
        p.wait_for_timeout(200)
        assert p.evaluate(
            "Array.from(document.querySelectorAll('header,footer,main')).every(e=>e.scrollWidth<=e.clientWidth+1)"
        )
        assert ctrl(p, "ask").is_visible() and ctrl(p, "mic").is_visible()
    print("Mobile and desktop viewport checks OK.", flush=True)
    revoke(d, p)


def run():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path, help="Path to the trusted Windows build")
    parser.add_argument(
        "--wan",
        action="store_true",
        help="Use the HTTPS relay with MC_TEST_BROWSER_IFINDEX, MC_TEST_BROWSER_IP and MC_TEST_WAN_DIR or MC_TEST_EDGE_IP",
    )
    parser.add_argument(
        "--cloud",
        action="store_true",
        help="Opt in to billable synthetic speech recognition and translation/reply using the saved Aliyun and DeepSeek endpoints",
    )
    parser.add_argument(
        "--expiry",
        action="store_true",
        help="Wait for the initial QR to expire and check that the listener closes",
    )
    parser.add_argument(
        "--reject", action="store_true", help="Reject the pairing at the desktop"
    )
    args = parser.parse_args()
    if not __debug__ or sum([args.cloud, args.expiry, args.reject]) > 1:
        parser.error("Use assertions and only one mode")
    with (
        tempfile.TemporaryDirectory(prefix="remote-e2e-") as tmp,
        sync_playwright() as pw,
    ):
        sample = fixture(Path(tmp), args.cloud, args.wan)
        assert sample.is_file()
        desk = Desktop(
            Path(tmp),
            "cloud" if args.cloud else "dry",
            args.exe.resolve(strict=True),
            wan=args.wan,
        )
        try:
            desk.init()
            url = desk.pair_url()
            if args.expiry:
                wait(lambda: not desk.ports(), 308 if args.wan else 68)
                assert desk.p.poll() is None
                print("Unused invitation expired and listener closed.")
                return
            relay = urllib.parse.urlsplit(url).hostname if args.wan else None
            link = Link(desk.port, relay)
            try:
                b = browser(pw, desk, sample, link)
                try:
                    page = init_browser(b, desk, url)
                    link.check_route()
                    if args.cloud:
                        disconnections(desk, page, link)
                    elif args.reject:
                        desk.click(686, 195)
                        until(
                            page, "finished && !state", WAN_TIMEOUT if args.wan else 8
                        )
                        wait(lambda: not desk.ports())
                        print("Desktop rejection revoked invitation.")
                    elif args.wan:
                        wan_dry(desk, page, link)
                    else:
                        negative(desk, page, b, url, link)
                    assert not link.invalid_route.is_set()
                finally:
                    b.close()
            finally:
                link.shutdown()
                link.server_close()
        finally:
            desk.close()


if __name__ == "__main__":
    try:
        run()
    except Exception as exc:  # noqa: BLE001 - redact Playwright URLs
        # Playwright exceptions can contain the one-use URL. Never print its argument.
        import traceback

        line = next(
            f.lineno
            for f in reversed(traceback.extract_tb(exc.__traceback__))
            if f.filename == __file__
        )
        sys.exit(f"{type(exc).__name__} at line {line}")
