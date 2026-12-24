import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from grain_lab import SIDE, initial, validate
    from grain_report import angle, shape, timings


class GrainReport(unittest.TestCase):
    def test_slope_and_diagonal_check(self):
        self.assertAlmostEqual(angle([4, 3, 2, 1, 0]), 45)
        self.assertAlmostEqual(angle([4, 3.5, 3, 2.5, 2, 1.5, 1, .5, 0]), 26.565051, places=5)
        circle = initial(16, 8)
        square = [int(32 <= x < 64 and 32 <= z < 64) for z in range(SIDE) for x in range(SIDE)]
        self.assertLess(abs(shape(circle)[-1]), 1)
        self.assertLess(shape(square)[-1], -10)

    def test_capture_requires_sleep_and_immediate_wake(self):
        frames = [[3*i, 0, 0, 0, 3*i] for i in range(240)]
        frames[160] = [480, 256, 388, 4, 0]
        data = dict(trial="sand", seed=73191, failed=False, film=True, frames=frames)
        validate(data)
        for i, field, wrong in ((159, 2, 1), (160, 1, 255), (160, 3, 0), (160, 0, 481)):
            with self.subTest(tick=i), self.assertRaises(ValueError):
                bad = [row[:] for row in frames]
                bad[i][field] = wrong
                validate(dict(data, frames=bad))

    def test_recorded_profiles_reproduce_the_angles(self):
        study = Path(__file__).resolve().parents[3]/"research"/"rd04-2a-grains"
        def key(row):
            return row["material"], row["radius"], row["height"]

        profiles = {}
        with (study/"profiles.csv").open(newline="") as src:
            for row in csv.DictReader(src):
                heights = profiles.setdefault(key(row), [0]*SIDE**2)
                start = int(row["z"])*SIDE+int(row["x"])
                values = list(map(int, row["levels"].split()))
                heights[start:start+len(values)] = values
        self.assertEqual(len(profiles), 12)
        with (study/"deposits.csv").open(newline="") as src:
            for row in csv.DictReader(src):
                h = profiles.pop(key(row))
                self.assertEqual(sum(h), int(row["grains"]))
                radial, _, r99, _, bias = shape(h)
                for name, value in (("angle_deg", angle(radial)), ("r99", r99), ("bias_pct", bias)):
                    self.assertAlmostEqual(float(row[name]), value, delta=.000051)
        self.assertFalse(profiles)

    def test_time_phases_are_separate(self):
        rows, summary = timings("test", "sand", [[[100, 50, 20], [110, 1, 5]]]*12)
        self.assertEqual([r["order"] for r in rows], ["DA", "AD"]*6)
        self.assertEqual(summary["release_gain_pct"], -10)
        self.assertEqual(summary["idle_gain_pct"], 98)
        self.assertEqual(summary["wake_wins"], 12)
        self.assertAlmostEqual(summary["quiet_ticks_to_payback"], 120*10/49)
        _, no_savings = timings("test", "sand", [[[100, 1, 2], [105, 2, 1]]])
        self.assertIsNone(no_savings["quiet_ticks_to_payback"])
