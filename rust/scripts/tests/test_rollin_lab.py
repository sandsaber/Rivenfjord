from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from rollin_report import check_film, summary, tower_key


class Rollin(unittest.TestCase):
    def test_fragment_ownership_accumulates_only_in_live_scene(self):
        a = dict(tick=1, wall=10, digest="first", fragments=["pier"])
        b = dict(tick=2, wall=8, digest="second", fragments=["arch"])
        check_film([a, dict(b, fragments=["pier", "arch"])], [a, b])
        with self.assertRaises(ValueError):
            check_film([a, b], [a, b])

    def test_mesh_differences_count_even_if_occupancy_matches(self):
        row = dict(tick=1, wall=10, digest="same", fragments=[], changed=7, vertices=9, mesh="red")
        self.assertNotEqual(tower_key([row]), tower_key([dict(row, mesh="green")]))
        self.assertEqual(tower_key([row]), tower_key([dict(row, ns=5)]))

    def test_totals_before_median_and_distinct_units(self):
        rows = [["A16", "new", name, i, 1500000, 5000, i*1000, (7-i)*1000]
                for name in ("Timing", "Repeat") for i in range(1, 7)]
        self.assertEqual(summary(rows, "A16", "new"), (1.5, 5, 7))
        with self.assertRaises(ValueError):
            summary(rows[:-1], "A16", "new")
