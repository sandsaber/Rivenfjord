"""Reject missing GPU samples, order bias and measurements of a different view."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from budget_report import DEVICES, ORDER, TRIALS, gpu_windows, paired


class BudgetReport(unittest.TestCase):
    def test_require_consistent_paired_savings_before_quoting_frames(self):
        raw = [1.] * 12
        self.assertIsNone(paired(raw, [.5]*9 + [2.]*3, 1100)[2])
        self.assertIsNone(paired(raw, raw, 1100)[2])
        self.assertEqual(paired(raw, [.5]*10 + [2.]*2, 1100), (.5, 10, 3))

    def test_gpu_matrix(self):
        geometry = {(t, 0): (i*100,) for i, t in enumerate(TRIALS)}
        rows = [[d, n, b, j, TRIALS[int(k)], 10000-n*int(k)*100, *([.75]*16)]
                for d in DEVICES for n in (1, 16) for b in range(12) for j, k in enumerate(ORDER[b % 6])]
        self.assertEqual(len(gpu_windows(rows, geometry)), 216)
        for field, value in [(3, 1), (5, 9999), (6, 0), (6, float("nan"))]:
            bad = rows[0].copy()
            bad[field] = value
            with self.assertRaises(ValueError):
                gpu_windows([bad, *rows[1:]], geometry)
        with self.assertRaises(ValueError):
            gpu_windows(rows[:-1], geometry)
