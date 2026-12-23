"""Check the evidence needed to distinguish a probe from a normal switch."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from probe_report import check_event, measure, summarize, WINDOWS, DEVICES


class ProbeReport(unittest.TestCase):
    def test_only_adaptive_probes_need_a_cooldown(self):
        check_event("a", 1, 200)
        check_event("b", 0, 0)
        check_event("c", 0, 2)
        check_event("c", 1, 4050)
        with self.assertRaisesRegex(ValueError, "disabled probe"):
            check_event("b", 1, 5000)
        with self.assertRaisesRegex(ValueError, "early adaptive"):
            check_event("c", 1, 3000)
        with self.assertRaisesRegex(ValueError, "early adaptive"):
            check_event("c", 1, 5000, reversed_probe=True)
        check_event("c", 1, 12000, reversed_probe=True)

    def test_measure_immediate_return_and_validate_selection(self):
        frames = [[125*i, i, 0, 0, 5, 6, 6, 0, 0, 0, 5, i//80] for i in range(160)]
        frames[40] = [5000, 40, 1, 1, 9, 10, 10, 0, 1, 0, 0, 0]
        frames[41][3] = 1
        w = dict(mode="c", probe_mode=2, start_ms=0, end_ms=20000,
                 calibration=[["cpu", 5, 6, 0]]*30, frames=frames)
        row, events = measure("Mac", 2, w, [[0], [10000]])
        self.assertEqual(row[3:8], [160, 160, 1, 2, 1])
        self.assertEqual([e[-1] for e in events], [1, 0])
        w["probe_mode"] = 0
        with self.assertRaisesRegex(ValueError, "wrong probe selection"):
            measure("Mac", 2, w, [[0], [10000]])

    def test_replay_rejects_lost_transitions_and_false_returns(self):
        runs = [[d, i, mode, 456, 160, 0, 0, 0, 1000, 30, 60, 90]
                for d in DEVICES for i, mode in enumerate(WINDOWS)]
        runs[0][6] = 2
        with self.assertRaisesRegex(ValueError, "switch totals"):
            summarize(runs, [])
        events = [["Mac", 0, "a", 25, "cpu", 10, 30, 40, 1, 0, 1],
                  ["Mac", 0, "a", 76, "upload", 40, 10, 0, 3, 0, 0]]
        with self.assertRaisesRegex(ValueError, "switch order"):
            summarize(runs, events)
