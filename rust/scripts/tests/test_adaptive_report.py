"""Check switch evidence separately from timing comparisons."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from adaptive_report import CASES, DEVICES, ORDERS, TRIALS, check, path, summarize


class AdaptiveReport(unittest.TestCase):
    def test_partial_work_is_observable(self):
        row = dict(tick=100, wall=12, digest="wall", fragments=["a"], cold=False,
                   fallback="budget", checks=16, affected=200)
        decisions = {}
        check([row], [row], True, "adaptive", decisions)
        for key, wrong in [("checks", 0), ("fallback", "cooldown"), ("fragments", []),
                           ("digest", "other"), ("wall", 11)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                check([dict(row, **{key: wrong})], [row], True, "adaptive", decisions)
        with self.assertRaises(ValueError):
            path(row, "incremental")

    def test_sum_sequences_before_median(self):
        rows = [(d, k, t, o, i, 1000000 if i == CASES.index(k) else 1000, 10, 500)
                for d in DEVICES for k in CASES for t in TRIALS for o in ORDERS for i in range(6)]
        with patch("builtins.print"):
            stats = summarize(rows)
        self.assertAlmostEqual(stats["Mac", "all", "adaptive"][0], 1.003)
        for bad in [rows[:-1], rows+[rows[0]]]:
            with self.assertRaises(ValueError):
                summarize(bad)
