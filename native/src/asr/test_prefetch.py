"""No-network prefetch checks, run on native CI before actual model tests."""
import hashlib
import tempfile
import unittest
import sys
import types
from pathlib import Path
from unittest.mock import patch

from prefetch import MIRRORS, MARKER, fetch_mirror, prefetch, required_files

WHISPER = ("model.bin", "config.json", "tokenizer.json", "preprocessor_config.json", "vocabulary.json")


class PrefetchTests(unittest.TestCase):
    def test_complete_existing_whisper_no_network(self):
        with tempfile.TemporaryDirectory() as tmp:
            for file in WHISPER:
                (Path(tmp) / file).write_bytes(b"x")
            api = types.ModuleType("faster_whisper.utils")
            def download(name, cache_dir=None, local_files_only=False):
                self.assertEqual(name, "large-v3-turbo")
                self.assertTrue(local_files_only)
                return tmp
            api.download_model = download
            with patch.dict(sys.modules, {"faster_whisper.utils": api}):
                prefetch("whisper", tmp)

    def test_partial_preferred_cache_repaired(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "config.json").write_bytes(b"x")
            calls = []
            api = types.ModuleType("faster_whisper.utils")
            def download(name, cache_dir=None, local_files_only=False):
                calls.append((cache_dir, local_files_only))
                if not local_files_only:
                    for file in WHISPER:
                        (Path(tmp) / file).write_bytes(b"x")
                return tmp
            api.download_model = download
            with patch.dict(sys.modules, {"faster_whisper.utils": api}):
                prefetch("whisper", tmp)
            self.assertEqual(calls, [(tmp, True), (tmp, False)])

    def test_mirror_checks_every_file_before_publishing_and_reuses(self):
        expected = {"one.bin": b"abc", "sub/tokens": b"def"}
        spec = ("official/model", "fixed-revision", {k: hashlib.sha256(v).hexdigest() for k,v in expected.items()})
        with tempfile.TemporaryDirectory() as tmp, patch.dict(MIRRORS, {"fun-asr-nano": spec}):
            calls = []
            def download(repo, *, revision, local_dir, token, allow_patterns, force_download=False):
                self.assertEqual((repo, revision, token), ("official/model", "fixed-revision", False))
                calls.append((allow_patterns, force_download))
                for name in allow_patterns:
                    path = Path(local_dir) / name
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(expected[name])
            fetch_mirror("fun-asr-nano", tmp, download=download)
            self.assertEqual((Path(tmp)/MARKER).read_text(), "fixed-revision")
            self.assertEqual(len(calls), 1)
            fetch_mirror("fun-asr-nano", tmp, download=download)
            self.assertEqual(len(calls), 1)
            (Path(tmp)/"one.bin").write_bytes(b"bad")
            fetch_mirror("fun-asr-nano", tmp, download=download)
            self.assertEqual(calls[-1], (["one.bin"], True))
            self.assertEqual((Path(tmp)/"one.bin").read_bytes(), b"abc")

    def test_mirror_refuses_bad_checksum_and_never_publishes_marker(self):
        spec = ("official/model", "fixed", {"model.pt": hashlib.sha256(b"right").hexdigest()})
        with tempfile.TemporaryDirectory() as tmp, patch.dict(MIRRORS, {"fun-asr-nano": spec}):
            def bad_download(repo, *, revision, local_dir, token, allow_patterns, force_download=False):
                (Path(local_dir)/"model.pt").write_bytes(b"wrong")
            with self.assertRaisesRegex(RuntimeError, "checksum mismatch"):
                fetch_mirror("fun-asr-nano", tmp, download=bad_download)
            self.assertFalse((Path(tmp)/MARKER).exists())

    def test_primary_default_and_explicit_mirror_dont_switch_automatically(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cache = root/"ms"
            cache.mkdir()
            mirror = root/"mirror"
            snapshot_calls = []
            api = types.ModuleType("modelscope.hub.snapshot_download")
            def snapshot(repo, *, revision, local_files_only=False):
                snapshot_calls.append(local_files_only)
                if local_files_only:
                    raise FileNotFoundError("not cached")
                for name in ("configuration.json","config.yaml","model.pt","tokens.json","am.mvn","seg_dict"):
                    (cache/name).write_bytes(b"x")
                return cache
            api.snapshot_download = snapshot
            with patch.dict(sys.modules, {"modelscope.hub.snapshot_download": api}), patch("prefetch.fetch_mirror") as fetch:
                prefetch("paraformer-zh-streaming", tmp, mirror, False)
                fetch.assert_not_called()
                self.assertEqual(snapshot_calls, [True, False])
                snapshot_calls.clear()
                prefetch("paraformer-zh-streaming", tmp, mirror, True)
                self.assertEqual(snapshot_calls, [True])
                fetch.assert_called_once_with("paraformer-zh-streaming", mirror)


    def test_empty_file_not_ready_and_unknown_model_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "empty").touch()
            self.assertFalse(required_files(tmp, ("empty",)))
            with self.assertRaises(ValueError):
                prefetch("arbitrary/unknown", tmp)


if __name__ == "__main__":
    unittest.main()
