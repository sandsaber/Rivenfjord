from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from grouping_lab import validate_trace
    from grouping_report import ORDERS, decision, differences, p95


class GroupingLab(unittest.TestCase):
    def setUp(self):
        self.pairs = [[order, 100, 110, 93, 100, 104, 100, 105] for order in ORDERS*2]

    def test_collection_savings_do_not_imply_a_net_win(self):
        collect, avoided, net, gain = differences([100, 120, 110])
        self.assertEqual([20, 10, -10], [collect, avoided, net])
        self.assertLess(gain, 0)
        self.assertFalse(decision([[r[0], 100, 120, 110, *r[4:]] for r in self.pairs])[-1])

    def test_decision_rejects_order_bias_latency_regression_and_too_few_wins(self):
        self.assertTrue(decision(self.pairs)[-1])
        with self.assertRaises(ValueError):
            decision(self.pairs[:-1]+self.pairs[:1])
        self.assertFalse(decision([r[:-1]+[106] for r in self.pairs])[-1])
        for r in self.pairs[:3]:
            r[3] = 100
        self.assertFalse(decision(self.pairs)[-1])

    def test_compare_paired_ratios_before_taking_medians(self):
        for i, r in enumerate(self.pairs):
            r[1], r[3] = [(10, 4), (100, 110), (1000, 900)][i % 3]
        self.assertAlmostEqual(decision(self.pairs)[3], 10)
        self.assertEqual(p95(range(1, 25)), 23)

    def test_one_missing_millilitre_rejects_an_otherwise_quiet_trace(self):
        rows = [[t, 64 if t <= 6 else 0, 0, 0, 0, 0, 0, 0, 1000000] for t in range(1, 9)]
        validate_trace(rows, 2)
        rows[3][-1] += 1
        with self.assertRaises(ValueError):
            validate_trace(rows, 2)
