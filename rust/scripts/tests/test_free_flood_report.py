"""Validate the published Free Dig flood trace and its restart boundary."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from free_flood_report import LENGTH, TOTAL, tick_at
    from roof_report import pose


class FloodTrace(unittest.TestCase):
    def test_published_trace_conserves_water_and_repeats_only_the_checkpoint(self):
        path = Path(__file__).resolve().parents[3]/"research/d7-flood/trace.csv"
        with path.open() as source:
            rows = [list(map(int, row)) for row in list(csv.reader(source))[1:]]
        self.assertEqual(len(rows), LENGTH)
        for i, (frame, tick, mask, height, lake, approach, south, side, _) in enumerate(rows):
            self.assertEqual((frame, tick), (i, tick_at(i)))
            self.assertEqual(pose(tick, 283, True)[1], height)
            self.assertEqual(lake+approach+south+side, TOTAL)
            self.assertGreaterEqual(min(lake, approach, south, side), 0)
            self.assertEqual(side > 0, i >= 194)
            if 252 <= frame <= 261:
                self.assertEqual(mask & 80, 0)
        self.assertEqual(rows[159][1:], rows[160][1:])
        self.assertEqual(rows[160][1], 299)
        self.assertNotEqual(rows[160][-1], rows[161][-1])
        self.assertGreater(rows[261][7], rows[252][7])
        self.assertEqual(rows[-1][1], 873)
