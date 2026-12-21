"""Smoke the actual packaged app's normal startup on Windows/macOS; no providers."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
import shutil
import sys
import tempfile
import time

EXE = Path(sys.argv[1]).resolve(strict=True)


def run_until(env, verify, observed):
    with tempfile.TemporaryFile() as stderr:
        launch(env, verify, observed, stderr)


def launch(env, verify, observed, stderr):
    proc = subprocess.Popen([str(EXE)], env=env, cwd=EXE.parent, stderr=stderr)
    try:
        deadline = time.monotonic() + 30
        while time.monotonic() < deadline:
            assert proc.poll() is None, f"Native startup exited: {proc.returncode}; {observed()}"
            if verify():
                time.sleep(2)
                assert proc.poll() is None, "Native app exited after reading the profile"
                stderr.seek(0)
                assert b"Cannot read the local settings" not in stderr.read(), (
                    "Native startup could not reopen protected settings"
                )
                return
            time.sleep(.15)
        stderr.seek(0)
        status = [line.decode("ascii", "replace") for line in stderr.read().splitlines()
                  if line.startswith((b"MeetingCopilot keychain ", b"MeetingCopilot migration "))]
        raise AssertionError(f"Packaged startup timed out; {observed()}; {status}")
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=10)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=10)


def write(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")


with ExitStack() as cleanup:
    root = Path(cleanup.enter_context(tempfile.TemporaryDirectory(prefix="mc-legacy-start-")))
    env = dict(os.environ)
    env.pop("MC_NATIVE_HOME", None)
    if sys.platform == "win32":
        base = root / "Roaming"
        env["APPDATA"] = str(base)
        env["LOCALAPPDATA"] = str(root / "Local")
        settings_name = "settings.dpapi"
    elif sys.platform == "darwin":
        if (os.getenv("GITHUB_ACTIONS") != "true"
                or os.getenv("RUNNER_ENVIRONMENT") != "github-hosted"):
            raise SystemExit("macOS packaged smoke requires a fresh GitHub-hosted runner")
        # Keep the same HOME as the security utility that set up this runner's
        # disposable keychain. Never replace or read a pre-existing profile.
        base = Path(env["HOME"]) / "Library/Application Support"
        settings_name = "settings.sealed"
    else:
        raise SystemExit("Requires a Windows or macOS packaged application")
    legacy = base / "MeetingCopilot"
    native = base / "MeetingCopilotNative"
    if sys.platform == "darwin":
        native.mkdir(parents=True, exist_ok=False)
        cleanup.callback(shutil.rmtree, native)
    legacy.mkdir(parents=True, exist_ok=False)
    if sys.platform == "darwin":
        cleanup.callback(shutil.rmtree, legacy)
    old_book = legacy / "sessions.json"
    old_settings = legacy / "settings.json"
    new_book = native / "sessions.json"
    new_settings = native / settings_name
    lock = native / "instance.lock"

    def observed():
        return f"lock={lock.exists()} history={new_book.exists()} settings={new_settings.exists()}"

    write(old_book, {
        "currentId": "electron-original",
        "sessions": [{
            "id": "electron-original", "name": "迁移测试", "createdAt": 123,
            "segments": [{"id": 3, "speaker": "me", "text": "模拟记录", "startTs": 0.5}],
            "turns": [{"id": "old-turn", "kind": "free", "label": "问题", "text": "模拟回答", "status": "done"}],
            "memo": "模拟摘要", "ragScope": {"enabled": True, "includePaths": ["fixture.md"]},
        }],
    })
    write(old_settings, {
        "version": 2, "llm": {"baseUrl": "https://example.invalid/v1", "model": "legacy-test"},
        "ui": {"lang": "en", "theme": "light", "autoLaunch": True},
        "audio": {"micEnabled": True}, "rag": {"enabled": True, "rootPath": str(root / "unused")},
    })
    snapshot = [path.read_bytes() for path in (old_book, old_settings)]
    run_until(env, lambda: new_book.is_file() and new_settings.is_file(), observed)
    migrated = json.loads(new_book.read_text(encoding="utf-8"))
    assert migrated["electronImported"] and len(migrated["sessions"]) == 1
    (meeting,) = migrated["sessions"]
    assert meeting["id"] == migrated["currentId"] and meeting["id"] != "electron-original"
    assert meeting["name"] == "迁移测试" and meeting["segments"][0]["text"] == "模拟记录"
    assert meeting["turns"][0]["text"] == "模拟回答" and meeting["memo"] == "模拟摘要"
    assert not meeting["rag"] and meeting["paths"] == ["fixture.md"]
    assert [path.read_bytes() for path in (old_book, old_settings)] == snapshot
    native_book_bytes, native_settings_bytes = [path.read_bytes() for path in (new_book, new_settings)]
    lock.unlink()
    run_until(env, lock.exists, observed)
    assert new_book.read_bytes() == native_book_bytes, "Restart rewrote or duplicated history"
    assert new_settings.read_bytes() == native_settings_bytes, "Restart replaced native preferences"
    assert [path.read_bytes() for path in (old_book, old_settings)] == snapshot

    # Simulate an already-used Native profile: retain its real protected
    # settings, but seed a distinct active Native meeting with no import marker.
    write(new_book, {
        "currentId": "native-existing",
        "sessions": [{"id": "native-existing", "name": "Native original", "turns": [],
                      "segments": [], "memo": "existing notes"}],
    })
    write(old_settings, {
        "version": 2, "llm": {"baseUrl": "https://other.example.invalid/v1", "model": "other"},
        "ui": {"lang": "zh", "theme": "dark"},
    })
    snapshot = [path.read_bytes() for path in (old_book, old_settings)]
    lock.unlink()
    run_until(env, lambda: json.loads(new_book.read_bytes()).get("electronImported"), observed)
    merged = json.loads(new_book.read_bytes())
    assert merged["currentId"] == "native-existing"
    assert len(merged["sessions"]) == 2
    assert {entry["name"]: entry["memo"] for entry in merged["sessions"]} == {
        "Native original": "existing notes", "迁移测试": "模拟摘要",
    }
    assert new_settings.read_bytes() == native_settings_bytes
    assert [path.read_bytes() for path in (old_book, old_settings)] == snapshot

    isolated = root / "isolated-native"
    override = dict(env, MC_NATIVE_HOME=str(isolated))
    run_until(override, lambda: (isolated / "instance.lock").exists(), observed)
    assert not (isolated / "sessions.json").exists() and not (isolated / settings_name).exists()
    print("Packaged startup, restart and isolated profile checks passed")
