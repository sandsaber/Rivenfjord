"""Regression checks for the D4 free-dig route."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from aim_report import DEVICES, SHOTS, validate


class AimReport(unittest.TestCase):
    def test_published_hits_include_the_miss_and_both_layers(self):
        path = Path(__file__).resolve().parents[3]/"research/d4-aim/strokes.csv"
        with path.open() as stream:
            rows = list(csv.DictReader(stream))
        self.assertEqual(len(rows), len(DEVICES)*len(SHOTS))
        for device in DEVICES:
            samples = [r for r in rows if r["device"] == device]
            self.assertEqual([int(r["frame"]) for r in samples], list(SHOTS))
            self.assertEqual(sum(int(r["removed"]) for r in samples), 164)
            tick = 27
            for r in samples:
                hit = tuple(int(r[k]) for k in ("x", "y", "z", "removed"))
                self.assertEqual(hit, SHOTS[int(r["frame"])])
                tick += int(hit[-1] > 0)
                self.assertEqual(int(r["tick"]), tick)
                self.assertEqual(int(r["save_ns"]) > 0, hit[-1] > 0)

    def test_rejects_stale_hits_partial_updates_and_missing_eviction(self):
        rows = []
        tick = 27
        for i in range(270):
            hit = SHOTS.get(i, (0, 0, 0, 0))
            tick += int(hit[3] > 0)
            dirty = 0 if not hit[3] else 4 if i == 81 else 12 if i == 90 else 48 if 121 <= i <= 151 else 20
            rows.append([i, tick, 61440 if i == 189 else 63, dirty, 0, 0, 0, 10,
                         0, 0, 0, 0, 0, 0, *hit, 4 if i in SHOTS else 0, int(hit[3] > 0)])
        validate(rows)
        for i, index, changed in [(27, 16, 31), (32, 19, 1), (90, 3, 4), (189, 2, 63), (240, 1, 27)]:
            copy = [row[:] for row in rows]
            copy[i][index] = changed
            with self.assertRaises(ValueError):
                validate(copy)
