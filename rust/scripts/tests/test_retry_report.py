"""Cross-check the published E2 replay without storing raw world files."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from retry_report import DEVICES, LENGTH, tick_at


def rows(name):
    path = Path(__file__).resolve().parents[3]/"research/e2-retry"/(name+".csv")
    with path.open() as source:
        return list(csv.DictReader(source))


class RetryTrace(unittest.TestCase):
    def test_only_new_cuts_remove_attached_members(self):
        trace = rows("trace")
        self.assertEqual(len(trace), LENGTH)
        before = 0xff818181ff818181
        for i, row in enumerate(trace):
            self.assertEqual((int(row["frame"]), int(row["tick"])), (i, tick_at(i)))
            after = int(row["attached_mask"], 16)
            self.assertEqual(after & ~before, 0)
            self.assertEqual(bin(before ^ after).count("1"), {12: 1, 24: 9, 48: 1, 62: 9}.get(i, 0))
            self.assertEqual(int(row["pieces"]), int(i >= 24) + int(i >= 62))
            self.assertEqual(int(row["reply"]), {34: 1, 38: 2, 74: 2}.get(i, 0))
            self.assertEqual(int(row["total_ml"]), 53_760_000)
            before = after
        self.assertGreater(int(trace[-1]["past_gap_ml"]), 0)

    def test_checkpoint_retains_motion_across_restart(self):
        trace = rows("trace")
        self.assertEqual(trace[30], dict(trace[29], frame="30"))
        self.assertLess(int(trace[30]["vy1_1e4_m_s"]), 0)
        self.assertLess(int(trace[31]["height1_1e4_m"]), int(trace[30]["height1_1e4_m"]))
        runs = rows("runs")
        self.assertEqual([r["device"] for r in runs], list(DEVICES))
        for run in runs:
            self.assertEqual(int(run["states"]), len(trace))
            self.assertEqual(run["checkpoint_tick"], trace[30]["tick"])
            self.assertEqual(run["checkpoint_image_equal"], "1")
            self.assertEqual(run["final_pieces"], trace[-1]["pieces"])
            for key, code in (("stale", "1"), ("duplicates", "2")):
                self.assertEqual(int(run[key]), sum(r["reply"] == code for r in trace))
