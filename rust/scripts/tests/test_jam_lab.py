"""Catch spurious pressure failures and unrelated downstream debris."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from jam_lab import STEPS, validate
    from jam_report import summary


def fixture():
    cuts = [(51, 0), (105, 21), (150, 21), (195, 39), (240, 39), (285, 57), (320, 57), (370, 71)]
    rows = []
    for t in [*range(0, STEPS, 6), STEPS-1]:
        release = t >= 546
        jam = 420 <= t < 546
        volume = max(0, t-390)*50000+max(0, t-546)*50000
        rows.append([t, 4 if jam else 0, 3 if release else 0, 1.5 if jam else 5.,
                     1.2 if jam else .8, .7, 12000 if jam else 0, 11000 if jam else 0,
                     6 if release else 3, volume, int(release), 0, 2110000000-volume, int(jam)])
    return dict(trial="break", steps=STEPS, solver="JoltPhysicsDirectSpaceState3D",
                platform="Android", profile="low", scale=.75, failed=False, errors=[],
                events=[[36+30*i, "wall", n, count] for i, (n, count) in enumerate(cuts)],
                peak_error=0, rows=rows, times=[20000]*STEPS, water_us=[1250]*STEPS,
                limit=11900, contact=True, head=.5, jam=354, failure=480, crossing=542,
                failure_n=11930, prior_n=11875, peak_n=11930, ids=7, jam_ids=14,
                timber_travel=6., stone_travel=2.)


class JamLab(unittest.TestCase):
    def test_release_and_recovery(self):
        row = summary("A16", "break", fixture())
        self.assertEqual((row["transported"], row["failure_s"]), (2, 8))
        self.assertEqual((row["before_m3_s"], row["after_m3_s"]), (3., 6.))

    def test_premature_or_unrelated_release(self):
        for key, value in [("contact", False), ("prior_n", 12500), ("failure_n", 11800),
                           ("head", 0), ("crossing", 320), ("ids", 1), ("peak_error", 1)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(dict(fixture(), **{key: value}))

    def test_break_requires_hydraulic_recovery(self):
        data = fixture()
        for row in data["rows"]:
            row[9] = row[0]*50000
        with self.assertRaises(ValueError):
            summary("A16", "break", data)
