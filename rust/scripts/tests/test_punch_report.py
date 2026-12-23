"""Only the superseded wall can differ between cut reduction schedules."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from punch_report import compare, contacts


class PunchReport(unittest.TestCase):
    def test_intermediate_wall_is_excluded_but_all_fragments_must_match(self):
        ref = dict(case="slashes", stroke=0, pieces=2, sizes=[3, 5], before=20, wall=12,
                   parent="wall", fragments=["f", "g"], hashes=["a", "b"], final=80, interim=40)
        compare(dict(ref, final=90, interim=50), ref)
        for key, wrong in [("hashes", ["a", "c"]), ("final", 82), ("sizes", [4, 4]),
                           ("parent", "other"), ("fragments", ["g", "f"])]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                compare(dict(ref, **{key: wrong}), ref)

    def test_missing_impact_or_impossible_clear_count(self):
        for hits, clear in [(0, 3), (2, 9)]:
            with self.assertRaisesRegex(ValueError, "invalid contact"):
                contacts([["Mac", "tight", 0, 8, 41, hits, 13, 5, clear]])
