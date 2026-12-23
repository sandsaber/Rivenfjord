"""Reject timing and capture pairs that produced different geometry."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from support_report import compare, read_trace, summarize


class SupportReport(unittest.TestCase):
    def setUp(self):
        self.reference = [dict(tick=48, digest="first", wall=4, fragments=["a"], cold=False),
                          dict(tick=60, digest="second", wall=3, fragments=["b"], cold=False)]
        self.film = [self.reference[0].copy(), dict(self.reference[1], fragments=["a", "b"])]

    def test_capture_keeps_earlier_fragments(self):
        compare(self.film, self.reference, "full", True, {})
        for key, wrong in [("digest", "other"), ("wall", 2), ("fragments", ["b"]),
                           ("fragments", ["b", "a"]), ("cold", True)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                compare([self.film[0], dict(self.film[1], **{key: wrong})],
                        self.reference, "full", True, {})

    def test_trial_label_must_match(self):
        with patch("support_report.validate"), patch.object(
                Path, "read_text", return_value='{"trial":"full","platform":"macOS","film":false}'):
            with self.assertRaisesRegex(ValueError, "wrong trace"):
                read_trace(Path("."), "Mac", "incremental", False)

    def test_incomplete_table(self):
        with self.assertRaisesRegex(ValueError, "incomplete sequence"):
            summarize([])
