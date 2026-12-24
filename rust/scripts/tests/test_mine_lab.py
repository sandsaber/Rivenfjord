"""Regression checks for route clearance, light changes and the mine timing report."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from mine_lab import PATHS, SHOTS, validate
    from mine_report import summary


def fixture():
    return dict(trial="mine", errors=[], paths=8, segments=107, metres=183.4, meshes=501,
                supports=24, carts=5, crystals=171, lights=39, shadow=True, lamp_delta=.027,
                entry=9.6, grounded=True, profile="high", platform="macOS", scale=1,
                walk={k: dict(samples=45, sdf=.6, blocked=0, gaps=0) for k in PATHS},
                runs=[dict(shot=i, frames=[10000]*250, clearance=1.5, rebuilt=0)
                      for i in range(len(SHOTS))])


class MineLab(unittest.TestCase):
    def test_pooled_timings(self):
        data = fixture()
        data["runs"][0]["frames"] = [25000]*100
        rows = list(summary("Mac", data))
        self.assertEqual(len(rows), 11)
        self.assertEqual(rows[0]["fps"], 40)
        self.assertEqual(rows[-1]["fps"], 94)
        self.assertEqual(rows[-1]["p95_ms"], 10)
        self.assertEqual(rows[-1]["max_ms"], 25)

    def test_walk_and_lighting(self):
        for key, value in (("shadow", False), ("lamp_delta", 0), ("entry", 5), ("grounded", False)):
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(dict(fixture(), **{key: value}))
        for key, value in (("blocked", 1), ("gaps", 1), ("sdf", -.1)):
            data = fixture()
            data["walk"]["rise"][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(data)

    def test_incomplete_or_unstable_tour(self):
        for key, value in (("frames", [10000]), ("rebuilt", 1), ("shot", 3), ("clearance", 0)):
            data = fixture()
            data["runs"][1][key] = value
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(data)
        with self.assertRaises(ValueError):
            validate(dict(fixture(), runs=[]))
        with self.assertRaises(ValueError):
            list(summary("A16", fixture()))
