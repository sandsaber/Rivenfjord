"""Local effects must leave cover and flood routes unchanged at every transition."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from city_debris_report import check


class CityDebris(unittest.TestCase):
    def setUp(self):
        self.breaches = [[0,0],[258,111],[324,222],[441,333]]
        self.base = dict(samples=261, cover=[[0,15],[450,11],[504,9],[564,8],[582,0]],
                         breaches=self.breaches, count=6912, start=582, draws=72, p95_us=29000,
                         steps=180, end=674, invalid=0, splits=1727, pairs=160000,
                         bodies=713130, setup_us=10000)

    def test_control_and_intermediate_budget(self):
        check(self.base,"A16",True,self.breaches)
        check(dict(self.base, count=0, steps=0, end=-1, setup_us=0),"A16",False,self.breaches)
        with self.assertRaises(ValueError):
            check(self.base,"S26",True,self.breaches)

    def test_matching_final_state_cannot_hide_a_bad_transition(self):
        for change in [dict(cover=self.base["cover"][:1]+self.base["cover"][2:]),
                       dict(breaches=self.breaches[1:]),dict(samples=260),dict(mismatch=504),
                       dict(invalid=1),dict(steps=179),dict(end=671),dict(start=579),
                       dict(pairs=0),dict(splits=1729)]:
            with self.subTest(change=change), self.assertRaises(ValueError):
                check(dict(self.base,**change),"A16",True,self.breaches)
