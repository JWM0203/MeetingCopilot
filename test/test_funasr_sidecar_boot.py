"""Import and exercise actual FunASR sidecar cold boot without model downloads.

Only the external model/torch interfaces are lightweight QA doubles. The
sidecar itself, NumPy, its module globals, device routing, executor and
recognition functions are real. This is not model accuracy verification.
"""
import importlib
import os
import sys
import types
import unittest
from pathlib import Path
from unittest.mock import patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))


class FunasrSidecarBootTest(unittest.TestCase):
    def test_real_module_initializes_and_routes_both_models(self):
        server = importlib.import_module("funasr_stream_server")
        torch = types.ModuleType("torch")
        torch.__version__ = "boot-test-double"
        torch.cuda = types.SimpleNamespace(is_available=lambda: False)
        torch.from_numpy = lambda a: a
        funasr = types.ModuleType("funasr")

        class AutoModel:
            def __init__(self, model, disable_update, disable_pbar, device):
                self.model = model
                self.device = device
                self.asserted_array = False

            def generate(self, **kwargs):
                self.asserted_array = isinstance(kwargs["input"], np.ndarray)
                return [{"text": "boot test"}]

        funasr.AutoModel = AutoModel
        with patch.dict(sys.modules, {"torch": torch, "funasr": funasr}):
            with patch.dict(os.environ, {"MC_ASR_OFFLINE": "0", "MC_ASR_PREFER_CACHE": "0"}):
                # Do not patch _models/_executor/_infer_ms or the sidecar's
                # own load path; missing initialization must fail this test.
                server.load_model("both", "cpu")
                self.assertEqual(server.pick_mode("fun-asr-nano"), "oneshot")
                self.assertEqual(server.pick_mode("paraformer-zh-streaming"), "stream")
                self.assertEqual(server._models["oneshot"].model, server.NANO_MODEL_ID)
                self.assertEqual(server._models["stream"].model, "paraformer-zh-streaming")
                pcm = np.zeros(1600, dtype=np.float32)
                self.assertEqual(server._infer_oneshot(pcm), "boot test")
                self.assertEqual(server._infer_stream(pcm, {}, True), "boot test")
                self.assertTrue(server._models["stream"].asserted_array)
                self.assertTrue(server._models["oneshot"].asserted_array)
                self.assertGreaterEqual(len(server._infer_ms), 2)
                self.assertEqual(server._executor.submit(lambda: "worker ready").result(timeout=2), "worker ready")


if __name__ == "__main__":
    unittest.main()
