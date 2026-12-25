"""Check the E1 evidence without device binaries or untracked recordings."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from portability_lab import TRIALS, validate
    from portability_report import DEVICES

STUDY = Path(__file__).resolve().parents[3]/"research/e1-support"


class Portability(unittest.TestCase):
    def test_motion_and_decisions(self):
        with (STUDY/"motion.csv").open() as source:
            rows = list(csv.DictReader(source))
        with (STUDY/"comparisons.csv").open() as source:
            summary = list(csv.DictReader(source))
        self.assertEqual(len(rows), len(TRIALS)*len(DEVICES)*120)
        self.assertEqual([(r["scene"], r["device"]) for r in summary],
                         [(scene, device) for scene in TRIALS for device in DEVICES])
        for record in summary:
            series = [r for r in rows if (r["scene"], r["device"]) ==
                      (record["scene"], record["device"])]
            self.assertEqual([int(r["frame"]) for r in series], list(range(120)))
            for key in ["before_mm", "after_mm"]:
                self.assertEqual(series[-1][key], record[key])
                self.assertEqual(next(int(r["frame"]) for r in series if int(r[key]) > 0), 70)
            self.assertEqual(int(record["max_delta_mm"]), 0)
            self.assertTrue(all(r["before_mm"] == r["after_mm"] for r in series))

    def test_wrong_direction_and_premature_release_are_detected(self):
        data = {"trial": "castle", "events": [[], [], [], [["RavenSpire"], ["RavenEaves"]]],
                "drop": [0]*70+[4030]*50, "failed": False}
        with self.assertRaises(ValueError):
            validate(data)
        data["trial"] = "town"
        data["events"] = [[0, 0], [1, 0], [2, 1], [3, 1]]
        with self.assertRaises(ValueError):
            validate(data)
