"""Keep support release and material ownership separate from the chosen split."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from slice_report import compare, summarize


class SliceReport(unittest.TestCase):
    def setUp(self):
        self.ref = dict(case="beam", stroke=0, pieces=2, before=20, wall=5, sizes=[4, 5, 6],
                        fragments=["a", "b", "panel"], parent="wall", exterior="uv",
                        triangles=100, interior=30)

    def test_simplifying_changes_only_interior(self):
        row = dict(self.ref, triangles=90, interior=20)
        compare(row, self.ref, "compact")
        for key, wrong in [("wall", 6), ("triangles", 89), ("sizes", [5, 4, 6]),
                           ("exterior", "changed"), ("parent", "another")]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                compare(dict(row, **{key: wrong}), self.ref, "compact")

    def test_voronoi_changes_pieces_and_keeps_panel(self):
        row = dict(self.ref, fragments=["x", "y", "panel"])
        compare(row, self.ref, "voronoi")
        for wrong in [self.ref, dict(row, fragments=["x", "y", "other"])]:
            with self.assertRaises(ValueError):
                compare(wrong, self.ref, "voronoi")

    def test_reject_incomplete_matrix(self):
        with self.assertRaises(ValueError):
            summarize([])
