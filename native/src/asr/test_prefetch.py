"""No-network prefetch checks, run on native CI before actual model tests."""
import tempfile
import unittest
import sys
import types
from pathlib import Path
from unittest.mock import patch

from prefetch import prefetch, required_files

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

    def test_empty_file_not_ready_and_unknown_model_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            (Path(tmp) / "empty").touch()
            self.assertFalse(required_files(tmp, ("empty",)))
            with self.assertRaises(ValueError):
                prefetch("arbitrary/unknown", tmp)


if __name__ == "__main__":
    unittest.main()
