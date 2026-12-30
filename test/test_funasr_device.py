import unittest
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import Mock

from tools.funasr_device import device_candidates, model_source, run_with_device_fallback


class _Flag:
    def __init__(self, value):
        self.value = value

    def is_available(self):
        return self.value

    def is_built(self):
        return self.value


class _Torch:
    def __init__(self, cuda=False, mps=False):
        self.cuda = _Flag(cuda)
        self.backends = type("Backends", (), {"mps": _Flag(mps)})()


class FunasrDeviceTest(unittest.TestCase):
    def test_complete_snapshot_uses_local_path_without_network(self):
        with TemporaryDirectory(prefix="asr-缓存-") as root:
            snapshot = Mock(return_value=root)
            required = ["model.pt", "config.yaml"]
            for name in required:
                (Path(root) / name).write_bytes(b"cached")
            source = model_source("repo/model", "alias", required, offline=False, snapshot=snapshot)
            self.assertEqual(source, root)
            snapshot.assert_called_once_with("repo/model", revision="master", local_files_only=True)

    def test_missing_or_empty_weights_require_download_or_an_offline_error(self):
        with TemporaryDirectory() as root:
            required = ["model.pt"]
            for snapshot in (Mock(return_value=root), Mock(side_effect=FileNotFoundError)):
                (Path(root) / "model.pt").touch()
                source = model_source("repo/model", "alias", required, offline=False, snapshot=snapshot)
                self.assertEqual(source, "alias")
                with self.assertRaises(FileNotFoundError):
                    model_source("repo/model", "alias", required, offline=True, snapshot=snapshot)
                self.assertTrue(all(call.kwargs["local_files_only"] for call in snapshot.call_args_list))

    def test_verified_mirror_remains_usable_with_a_corrupt_primary_cache(self):
        with TemporaryDirectory() as root, TemporaryDirectory() as mirror:
            required = ["model.pt", "config.yaml"]
            snapshot = Mock(return_value=root)
            for name in required:
                (Path(mirror) / name).write_bytes(b"mirror")
            # No verification marker must not expose a partial mirror.
            with self.assertRaises(FileNotFoundError):
                model_source("repo/model", "alias", required, offline=True,
                             snapshot=snapshot, mirror=mirror, mirror_revision="pinned")
            (Path(mirror) / ".mc-verified-revision").write_text("pinned")
            self.assertEqual(model_source("repo/model", "alias", required, offline=True,
                                         snapshot=snapshot, mirror=mirror, mirror_revision="pinned"), mirror)
            for name in required:
                (Path(root) / name).write_bytes(b"primary")
            self.assertEqual(model_source("repo/model", "alias", required, offline=True,
                                         snapshot=snapshot, mirror=mirror, mirror_revision="pinned"), mirror)
            self.assertEqual(model_source("repo/model", "alias", required, offline=True,
                                         snapshot=snapshot), root)

    def test_auto_order_is_cuda_then_mps_then_cpu(self):
        self.assertEqual(device_candidates("auto", _Torch(cuda=True, mps=True)), ["cuda:0", "cpu"])
        self.assertEqual(device_candidates("auto", _Torch(mps=True)), ["mps", "cpu"])
        self.assertEqual(device_candidates("auto", _Torch()), ["cpu"])

    def test_explicit_device_is_not_rewritten(self):
        self.assertEqual(device_candidates("cpu", _Torch(mps=True)), ["cpu"])

    def test_failed_mps_initialization_retries_on_cpu(self):
        calls = []

        def load(device):
            calls.append(device)
            if device == "mps":
                raise RuntimeError("MPS unavailable")
            return "loaded"

        device, result = run_with_device_fallback(load, "auto", _Torch(mps=True))
        self.assertEqual((device, result), ("cpu", "loaded"))
        self.assertEqual(calls, ["mps", "cpu"])


if __name__ == "__main__":
    unittest.main()
