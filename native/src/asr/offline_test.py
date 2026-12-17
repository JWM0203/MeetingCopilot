"""Cache-only wrapper for the ignored local-model test. Never used by the app."""
import functools
import importlib
import os
import runpy
import sys

os.environ.update(HF_HUB_OFFLINE="1", TRANSFORMERS_OFFLINE="1", HF_HUB_DISABLE_TELEMETRY="1")


def offline(event, args):
    if event == "socket.connect" and args[1][0] not in ("127.0.0.1", "::1"):
        raise OSError("Only loopback is permitted for fixture tests")
    if event == "socket.getaddrinfo" and args[0] not in (None, "localhost", "127.0.0.1", "::1"):
        raise OSError("Offline fixture test")


sys.addaudithook(offline)
sys.argv.pop(0)
if sys.argv[0] == "-c":
    exec(sys.argv.pop(1))
else:
    if sys.argv[0].endswith("funasr_stream_server.py"):
        hub = importlib.import_module("modelscope.hub.snapshot_download")
        hub.snapshot_download = functools.partial(hub.snapshot_download, local_files_only=True)
    sys.path.insert(0, os.path.dirname(sys.argv[0]))
    runpy.run_path(sys.argv[0], run_name="__main__")
