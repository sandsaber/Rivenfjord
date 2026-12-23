"""Regression checks for the matched city walks and timing windows."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from walk_lab import PLAN, validate
    from walk_report import summary


def fixture():
    runs = []
    for mode in PLAN+PLAN[::-1]:
        count = {"camera":0, "fixed":0, "rigid":100}.get(mode)
        runs.append(dict(mode=mode,count=int(mode) if count is None else count,
                         animated=mode!="rigid",meshes=0,uploads=0,
                         frames=[10000]*400,host=[20]*400))
    return dict(errors=[], trial="walk", houses=126, pose_pixels=2314, still_pixels=1,
                visible_roots=100, moving_roots=100, platform="macOS", profile="high",
                size=[1280,720], scale=1, runs=runs)


class WalkLab(unittest.TestCase):
    def test_summary_keeps_reverse_pass(self):
        rows = list(summary("Mac",fixture()))
        self.assertEqual(len(rows),14)
        self.assertEqual(rows[5][3:11],["forward","100",100,400,4000000,100,10,10])
        self.assertEqual(rows[8][3:6],["reverse","100",100])

    def test_motion_and_visibility(self):
        for key,value in [("pose_pixels",50),("still_pixels",2300),("visible_roots",99),
                          ("moving_roots",98)]:
            data = fixture()
            data[key] = value
            with self.subTest(key=key),self.assertRaises(ValueError):
                validate(data)

    def test_reject_incomplete_or_contaminated_runs(self):
        for key,value in [("animated",False),("count",50),("meshes",1),("uploads",1),
                          ("mode","fixed"),("frames",[9000]*400),("host",[])]:
            data = fixture()
            data["runs"][5][key] = value
            with self.subTest(key=key),self.assertRaises(ValueError):
                validate(data)
