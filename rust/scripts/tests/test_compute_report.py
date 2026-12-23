"""Audit timing units, process coverage and rejected compute results."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from compute_report import PASSES, TIMES, metrics, summarize, validate


class ComputeReport(unittest.TestCase):
    def setUp(self):
        self.sample = dict.fromkeys(TIMES, 1)
        self.sample.update(total=7, copy_submit=20, copy_wait=80,
                           batch_submit=10, batch_wait=80)

    def test_logical_bandwidth_and_batch_include_submission(self):
        m = metrics(32, self.sample.values())
        self.assertAlmostEqual(m["gb_s"], 2*4*32**3*PASSES/100000)
        self.assertEqual(m["per_pass"], 10)
        self.assertEqual((m["resident"], m["host"]), (2, 4))

    def test_reject_inconsistent_timings(self):
        for key, value in [("pack", -1), ("total", 5), ("cpu", 0)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                metrics(32, dict(self.sample, **{key: value}).values())
        with self.assertRaises(ValueError):
            summarize([], [])

    def test_reject_incomplete_mask_comparison(self):
        case = dict(side=32, visible=1, solid=1, samples=[], checks=0)
        data = dict(trial="compute", hardware=True, errors=[], film=True, passes=PASSES, runs=[case])
        with self.assertRaisesRegex(ValueError, "incomplete verification"):
            validate(data)
