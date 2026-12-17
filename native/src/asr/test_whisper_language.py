"""Offline unit tests. No decoder package or checkpoint is required."""
import math
import unittest
from unittest.mock import Mock, call

from whisper import choose_language, resolve_model


class WhisperCacheTest(unittest.TestCase):
    def test_hf_cache_before_network(self):
        lookup = Mock(side_effect=[FileNotFoundError(), "hf-model"])
        self.assertEqual(resolve_model("large-v3", "app-cache", lookup=lookup, offline=False), "hf-model")
        self.assertEqual(lookup.call_args_list, [
            call("large-v3", cache_dir="app-cache", local_files_only=True),
            call("large-v3", cache_dir=None, local_files_only=True),
        ])

    def test_offline_miss_never_downloads_or_substitutes_a_model(self):
        lookup = Mock(side_effect=FileNotFoundError)
        with self.assertRaises(FileNotFoundError):
            resolve_model("large-v3-turbo", "app-cache", lookup=lookup, offline=True)
        self.assertEqual(lookup.call_count, 2)
        self.assertTrue(all(args.kwargs["local_files_only"] for args in lookup.call_args_list))

    def test_uncached_download_goes_to_app_cache(self):
        lookup = Mock(side_effect=[ValueError(), FileNotFoundError(), "downloaded"])
        self.assertEqual(resolve_model("large-v3-turbo", "app-cache", lookup=lookup, offline=False), "downloaded")
        lookup.assert_called_with("large-v3-turbo", cache_dir="app-cache")


class WhisperRoutingTest(unittest.TestCase):
    def route(self, zh, en, prior="zh"):
        detector = Mock()
        detector.detect_language.return_value = ("fr", 0.9, [("zh", zh), ("en", en)])
        return choose_language(detector, None, None, prior)

    def test_weak_or_missing_evidence_keeps_prior(self):
        self.assertEqual(self.route(0.03, 0.07), "zh")
        self.assertEqual(self.route(0.07, 0.03, "en"), "en")
        self.assertEqual(self.route(0, 0, "en"), "en")
        self.assertEqual(choose_language(object(), None, None, "zh"), "zh")

    def test_logit_margin_at_and_above_one_switches(self):
        self.assertEqual(self.route(1 / math.e, 1), "en")
        self.assertEqual(self.route(0.08, 0.01, "en"), "zh")
        self.assertEqual(self.route(0, 0.02), "en")
        self.assertEqual(self.route(0.01, 0, "en"), "zh")

    def test_explicit_or_sticky_input_skips_detection(self):
        engine = Mock()
        self.assertEqual(choose_language(engine, None, "en", "zh"), "en")
        engine.detect_language.assert_not_called()


if __name__ == "__main__":
    unittest.main()
