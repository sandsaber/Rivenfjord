"""Lossless harbour deltas and experiment controls."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"physics"))
from check_flood import expand_town
from district_report import compare


class District(unittest.TestCase):
    def test_partial_tail_and_new_header(self):
        base = bytes([0,0,0,0,1,1,1])+bytes(289)
        head = bytes([3,0,0,0,129,1,1])
        delta = head+bytes([0,4])+bytes(range(9))
        expected = bytes([3,0,0,0,1,1,1])+bytes(280)+bytes(range(9))
        self.assertEqual(expand_town(delta,base),expected)
        for bad in (delta[:-1],delta+b"x"):
            with self.assertRaises(AssertionError):
                expand_town(bad,base)
        self.assertEqual(base[0],0)

    def test_no_reused_capture_or_timing_trials(self):
        with self.assertRaisesRegex(ValueError,"distinct trials"):
            compare([Path("a"),Path("b"),Path("c"),Path("d")],Path("d"))
