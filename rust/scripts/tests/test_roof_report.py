"""Check the first closed tick, the pause boundary and unloaded spans."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from roof_report import LENGTH, STEPS, pose


class RoofReport(unittest.TestCase):
    def test_last_open_frame_and_first_blocked_frame(self):
        self.assertEqual(pose(28, 29, True), [0, 3200, 1, 1])
        self.assertEqual(pose(44, 29, True), [29, 1974, 1, 1])
        self.assertEqual(pose(45, 29, True), [29, 1805, 0, 0])
        self.assertEqual(pose(81, 56, False), [56, 0, -1, -1])
        self.assertEqual(pose(81, 56, True), [56, 0, 0, 0])

    def test_published_trace(self):
        path = Path(__file__).resolve().parents[3]/"research/d6-roofs/trace.csv"
        with path.open() as source:
            rows = [list(map(int, row)) for row in list(csv.reader(source))[1:]]
        self.assertEqual(len(rows), LENGTH)
        self.assertEqual(rows[73][1:], rows[74][1:])
        self.assertEqual(sum(r[3] < l[3] or r[4] < l[4] for l, r in zip(rows, rows[1:])), len(STEPS))
        for i, (frame, tick, mask, h1, h2, open1, open2) in enumerate(rows):
            self.assertEqual(frame, i)
            for bits, release, height, clear in [(80, 29, h1, open1), (1280, 56, h2, open2)]:
                self.assertEqual(pose(tick, release, mask & bits == bits)[1:], [height, clear, clear])
        self.assertEqual(rows[174][2] & 1280, 0)
        self.assertEqual(rows[174][4], 0)
        self.assertEqual(rows[-1][6], 0)
