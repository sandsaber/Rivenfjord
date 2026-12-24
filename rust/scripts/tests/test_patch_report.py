from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from patch_report import gate, paired
    from patch_faces import compare
    from journal_lab import ORDERS


def controls():
    return [dict(device="test", launch=k, order=order, arm=arm,
                 total_us={"A": 2000, "B": 2032, "C": 1900}[arm],
                 cart_us=210 if arm == "C" else 200,
                 tick1_us=100, tick2_us=100, tick3_us=100, tick4_us=100,
                 tick5_us=105 if arm == "C" else 100)
            for k in (1, 2) for order in ORDERS for arm in order]


class PatchReport(unittest.TestCase):
    def test_face_counts_include_both_sides_of_the_change(self):
        rows = list(compare())
        self.assertEqual([r[1:] for r in rows], [
            (36, 42, 54, 96), (36, 42, 174, 216), (20, 44, 14, 58),
            (0, 0, 0, 0), (1, 0, 6, 6)])

    def test_exact_gate_and_paired_costs(self):
        rows = controls()
        pairs = list(paired(rows, "test"))
        self.assertTrue(gate(pairs)["promote"])
        self.assertEqual(pairs[0]["collect_us"], 32)
        self.assertEqual(pairs[0]["avoided_us"], 132)
        self.assertEqual(pairs[0]["net_us"], 100)
        self.assertFalse(gate(pairs[:-1])["promote"])
        for metric in ("cart_us", "tick5_us", "total_us"):
            with self.subTest(metric=metric):
                data = [dict(r) for r in rows]
                for r in data:
                    if r["arm"] == "C":
                        r[metric] += 1
                self.assertFalse(gate(list(paired(data, "test")))["promote"])

    def test_wins_and_incomplete_groups(self):
        rows = controls()
        for bad in (rows[:-1], rows + rows[:1], rows[3:]):
            with self.assertRaises(ValueError):
                list(paired(bad, "test"))
        pairs = list(paired(rows, "test"))
        for r in pairs[:3]:
            r.update(gain_pct=-1, net_us=-20)
        self.assertFalse(gate(pairs)["promote"])
