"""Offline unit tests. No decoder package or checkpoint is required."""
import math
import unittest
from unittest.mock import Mock

from whisper import choose_language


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
