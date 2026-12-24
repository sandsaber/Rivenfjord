from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from grouping_lab import validate_transient
    from transient_report import ORDERS, compare, saving


class TransientLab(unittest.TestCase):
    def setUp(self):
        self.arms = []
        for peak, journal in [(128, 0), (256, 10), (128, 0)]:
            row = [1, 64, 0, 0, 0, 0, 0, 0, 1000000, 320, peak, 0, journal]
            self.arms.append((50, [row]))

    def test_refuse_history_and_fallback_in_timing_sample(self):
        validate_transient(self.arms)
        for arm, field, value in [(0, 1, 65537), (1, 10, 128), (2, 9, 0), (2, 10, 256), (2, 12, 1)]:
            row = self.arms[arm][1][0]
            prev, row[field] = row[field], value
            with self.assertRaises(ValueError):
                validate_transient(self.arms)
            row[field] = prev

    def test_win_over_retention_does_not_replace_primary_gate(self):
        pairs = [(order, [100, 150, 100], [100, 150, 100], [100, 150, 100]) for order in ORDERS*2]
        self.assertFalse(compare(pairs, 0)[-1])
        self.assertTrue(compare(pairs, 1)[-1])
        self.assertEqual(compare(pairs, 0)[2], 0)
        self.assertEqual(saving(100, 95), 5)

    def test_opening_latency_uses_the_selected_baseline(self):
        pairs = [(order, [110, 110, 100], [100, 100, 100], [90, 100, 100]) for order in ORDERS*2]
        self.assertFalse(compare(pairs, 0)[-1])
        self.assertTrue(compare(pairs, 1)[-1])
        with self.assertRaises(ValueError):
            compare(pairs[:-1]+pairs[:1], 0)
