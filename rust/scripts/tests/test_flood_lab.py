"""Regression checks for the two mine routes and their separate water budgets."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from flood_lab import validate
    from flood_report import compare, summary


def fixture(rubble=True):
    events = [[100, "post0", 0, 0, 0], [124, "post0", 0, 0, 0],
              [165, "post1", 0, 0, 0], [189, "post1", 0, 0, 25]] if rubble else []
    cuts = [(51, 0), (105, 21), (150, 21), (195, 39), (240, 39), (285, 57), (320, 57), (370, 71)]
    events.extend([337+36*i, "wall", mined, holes, 25 if rubble else 0]
                  for i, (mined, holes) in enumerate(cuts))
    rows = []
    for t in [*range(0, 1560, 15), 1559]:
        wet = max(t-700, 0)
        pores, over, free, bypass = (wet, 0, 0, wet*2) if rubble else (0, 0, wet*4, wet)
        rows.append([t, max(0, t-373)*10000, pores, over, free, bypass, pores+over+free+bypass,
                     int(rubble)*9, (1.4 if rubble else .8) if wet else 0, .1 if wet else 0])
    return dict(trial="rubble" if rubble else "clear", solver="JoltPhysicsDirectSpaceState3D",
                platform="Android", profile="low", scale=.75, steps=1560, errors=[], failed=False,
                arrival=1350 if rubble else 1050, events=events, peak_error=0, rows=rows,
                times=[16000]*1560, water_us=[0]*373+[470]*1187)


class FloodLab(unittest.TestCase):
    def test_control_and_diversion(self):
        clear = summary("A16", "clear", fixture(False))
        rubble = summary("A16", "rubble", fixture())
        compare(clear, rubble)
        self.assertEqual(rubble["median_update_us"], 470)
        with self.assertRaises(ValueError):
            compare(clear, dict(rubble, arrival_s=clear["arrival_s"]))

    def test_blind_cut_leak_and_unbalanced_flux(self):
        for index, field, value in [(24, 1, 2000), (-1, 6, 42), (-1, 8, -1)]:
            data = fixture()
            data["rows"][index][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                validate(data)
        with self.assertRaises(ValueError):
            validate(dict(fixture(), peak_error=1))

    def test_bypass_and_overflow_cannot_count_as_pores(self):
        for target in [3, 5]:
            data = fixture()
            for row in data["rows"]:
                row[target] += row[2]
                row[2] = 0
            with self.subTest(target=target), self.assertRaises(ValueError):
                validate(data)
