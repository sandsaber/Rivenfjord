import itertools
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from dispatch_lab import COUNTS, PAYLOAD, check_counters, check_gpu, signature
    from dispatch_report import orders_ok, p95, paired


class DispatchLab(unittest.TestCase):
    def test_exact_work_and_no_substitution(self):
        full = [0, *COUNTS, 0, 0, 0, *PAYLOAD]
        check_counters("gpu", full)
        for col in (0, 1, 2, 3, 7, 8):
            bad = full.copy()
            bad[col] += 1
            with self.assertRaises(ValueError):
                check_counters("gpu", bad)
        with self.assertRaises(ValueError):
            check_counters("direct", full)

    def test_live_counters_cannot_include_audit_or_lose_sync_time(self):
        stages = [[n, 10, 20, 30, 40, 50, 60, 210] for n in COUNTS]
        check_gpu(stages, COUNTS)
        with self.assertRaises(ValueError):
            check_gpu([[v*2 for v in row] for row in stages], COUNTS)
        stages[1][4] = 0
        with self.assertRaises(ValueError):
            check_gpu(stages, COUNTS)

    def test_replay_signature_excludes_only_timers(self):
        row = [list(range(27)), 1, 2, 3, 4, 5, 6]
        data = {"live": [row]}
        before = signature(data)
        row[0][23:25] = [100, 101]
        row[5:] = [102, 103]
        self.assertEqual(signature(data), before)
        row[0][25] += 1
        self.assertNotEqual(signature(data), before)

    def test_balanced_diagnostic_and_paired_statistic(self):
        orders = list(itertools.permutations(range(3)))*2
        orders = [list(v[:i % 4]) + [3] + list(v[i % 4:]) for i, v in enumerate(orders)]
        self.assertTrue(orders_ok(orders))
        self.assertFalse(orders_ok(orders[:-1]))
        self.assertEqual(p95(range(1, 541)), 513)
        groups = [[[0, a], [0, b]] for a, b in [(20, 15), (30, 45), (50, 25)]*4]
        self.assertEqual(paired(groups, 1), [25, 25., -50., 50., 8])
        with self.assertRaises(ValueError):
            paired(groups[:-1], 1)
