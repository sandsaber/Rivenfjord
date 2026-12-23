"""Reject timing comparisons from mismatched render streams."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from projection_report import BUILDS, CASES, DEVICES, ORDERS, compare_mesh, mesh_signature, summarize


class ProjectionReport(unittest.TestCase):
    def test_edit_order_and_attributes(self):
        rows = [dict(tick=18, mesh="a"*64, vertices=12), dict(tick=24, mesh="b"*64, vertices=12)]
        reference = mesh_signature(rows)
        compare_mesh(rows, reference)
        for changed in [rows[::-1], rows[:1], [dict(rows[0], vertices=9), rows[1]]]:
            with self.assertRaises(ValueError):
                compare_mesh(changed, reference)
        for invalid in [dict(rows[0], mesh=""), dict(rows[0], vertices=0)]:
            with self.assertRaises(ValueError):
                mesh_signature([invalid])

    def test_repeated_builds_and_pair_totals(self):
        rows = [(d, k, b, o, i, 12, 1000 if i == CASES.index(k) else 100)
                for d in DEVICES for k in CASES for b in BUILDS for o in ORDERS for i in range(6)]
        with patch("builtins.print"):
            stats = summarize(rows)
        self.assertAlmostEqual(stats["Mac", "all", "before"], 1.3)
        for bad in [rows[:-1], [*rows, rows[0]], [(*rows[0][:5], 13, 1000), *rows[1:]]]:
            with self.assertRaises(ValueError):
                summarize(bad)
