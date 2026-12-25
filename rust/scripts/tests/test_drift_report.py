"""Regression checks for the D9 trace shipped without device recordings."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from drift_report import LENGTH, TOTAL, tick_at


class SupportTrace(unittest.TestCase):
    def test_continuous_contact_survives_restart_then_releases_on_excavation(self):
        path = Path(__file__).resolve().parents[3]/"research/d9-drift/trace.csv"
        with path.open() as source:
            rows = list(csv.DictReader(source))
        self.assertEqual(len(rows), LENGTH)
        for i, row in enumerate(rows):
            self.assertEqual(int(row["frame"]), i)
            tick = int(row["tick"])
            self.assertEqual(tick, tick_at(i))
            self.assertEqual(int(row["total_ml"]), TOTAL)
            self.assertEqual(int(row["pieces"]), 2 if tick >= 2 else 0)
            if 114 <= tick < 170:
                self.assertEqual(int(row["contact_ticks"]), tick-113)
            if tick >= 170:
                self.assertEqual(int(row["contact_ticks"]), 0)
        self.assertEqual(rows[173], dict(rows[172], frame="173"))
        self.assertEqual(int(rows[172]["contact_ticks"]), 37)
        self.assertLess(int(rows[172]["downstream_ml"]), int(rows[172]["wide_downstream_ml"]))
        self.assertGreater(abs(int(rows[-1]["wide_axis1_z_1e4"])), 9000)
        for key in ("z1_mm", "z2_mm"):
            self.assertLess(int(rows[172][key]), 13200)
            self.assertGreater(int(rows[-1][key]), 13200)
