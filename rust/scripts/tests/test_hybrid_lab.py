"""Audit wet transfers independently of the visible water sheet."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from hybrid_lab import STEPS, validate
    from hybrid_report import summary


def fixture():
    cuts = [(51, 0), (105, 21), (150, 21), (195, 39), (240, 39), (285, 57), (320, 57), (370, 71)]
    rows = []
    for t in [*range(0, STEPS, 6), STEPS-1]:
        jet = 500 if t >= 66 else 0
        fall = 1400 if t >= 720 else 0
        wake = 20 if t >= 240 else 0
        flying = [jet if t < 90 else 0, fall if t < 756 else 0, wake if t < 270 else 0]
        emitted = [jet, fall, wake]
        returned = [a-b for a, b in zip(emitted, flying)]
        rows.append([t, int(sum(flying) > 0), 2110000000-jet-fall, fall,
                     flying, emitted, returned, 0, 0, 0.])
    return dict(trial="hybrid", errors=[], solver="JoltPhysicsDirectSpaceState3D",
                platform="Android", profile="low", scale=.75, steps=STEPS, failed=False,
                events=[[36+30*i, "wall", n, count] for i, (n, count) in enumerate(cuts)],
                peak_error=0, peak=1, budget=1024, jam=350, failure=450, rows=rows,
                first_drop=756, rejected=0, times=[20000]*STEPS, water_us=[1000]*STEPS)


class HybridWater(unittest.TestCase):
    def test_return_and_delay(self):
        row = summary("A16", "hybrid", fixture())
        self.assertEqual(row["fall_ms"], 600)
        self.assertEqual(row["landed_ml"], 1920)
        self.assertEqual(row["airborne_ml"], 0)

    def test_cannot_credit_flight_twice_or_early(self):
        data = fixture()
        data["rows"][120][6][1] = 1400
        with self.assertRaises(ValueError):
            validate(data)
        data["rows"][120][4][1] = 0
        data["rows"][120][1] = 0
        with self.assertRaises(ValueError):
            validate(data)

    def test_lost_volume_excess_budget_and_wrong_mode(self):
        for key, value in (("peak_error", 1), ("peak", 1025), ("trial", "grid"), ("first_drop", 720)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(dict(fixture(), **{key: value}))

    def test_adaptive_actions_and_totals(self):
        data = dict(fixture(), trial="adaptive", particle_steps=90, fall_steps=36)
        for row in data["rows"]:
            row.extend([int(row[0]>=720), int(row[0]>=756), 0])
        result = summary("A16", "adaptive", data)
        self.assertEqual((result["merged"], result["split"], result["fall_ms"]), (1, 1, 600))
        for change in ({"trial": "hybrid"}, {"particle_steps": 36}, {"fall_steps": 0}):
            with self.assertRaises(ValueError):
                validate(dict(data, **change))
        data["rows"][-1][11] = 0
        with self.assertRaises(ValueError):
            validate(data)
        for row in data["rows"]:
            row[11] = 0
        with self.assertRaises(ValueError):
            validate(data)
