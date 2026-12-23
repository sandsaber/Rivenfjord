"""Reject inconsistent render pairs and incomplete surface timings."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from surface_report import DEVICES, MODES, ORDERS, SIDES, check_geometry, summarize


class SurfaceReport(unittest.TestCase):
    def setUp(self):
        self.audit = [[d, n, 8, 7, 6, 24*n*n, n**3+2*n*n, 47, 1, .2, .5]
                      for d in DEVICES for n in SIDES]

    def test_require_matched_geometry_and_full_capacity_probe(self):
        self.assertEqual(check_geometry(self.audit)[32], (8, 7, 6))
        for field, wrong in [(2, 9), (5, 6), (6, 100), (7, 45), (8, 4), (9, float("nan"))]:
            bad = self.audit[0].copy()
            bad[field] = wrong
            with self.subTest(field=field), self.assertRaises(ValueError):
                check_geometry([bad, *self.audit[1:]])

    def test_require_both_orders_and_device_timestamps(self):
        samples = [[d, o, n, m, b, i, 250, 8000, 3.5,
                    0 if m == "cpu" else 140000, 0 if m == "cpu" else 3500000]
                   for d in DEVICES for n in SIDES for o in ORDERS for m in MODES
                   for b in range(2) for i in range(12)]
        with patch("builtins.print"):
            stats, _ = summarize(samples, self.audit)
        self.assertEqual(stats["Mac", 32, "upload"], (.25, 8., 3.5, .14))
        with self.assertRaises(ValueError):
            summarize(samples[1:], self.audit)
        samples[-1][-2] = 0
        with self.assertRaisesRegex(ValueError, "timestamps"):
            summarize(samples, self.audit)
