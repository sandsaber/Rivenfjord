"""Cross-check published D10 measurements without raw captures."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from twin_report import DEVICES, LENGTH, TOTAL, tick_at
from statistics import median


def rows(name):
    path = Path(__file__).resolve().parents[3]/"research/d10-twin"/(name+".csv")
    with path.open() as source:
        return list(csv.DictReader(source))


class TwinTrace(unittest.TestCase):
    def test_both_pieces_clear_the_first_gap_before_the_second_contact(self):
        trace = rows("trace")
        self.assertEqual(len(trace), LENGTH)
        for i, row in enumerate(trace):
            tick = tick_at(i)
            self.assertEqual((int(row["frame"]), int(row["tick"])), (i, tick))
            self.assertEqual(int(row["total_ml"]), TOTAL)
            self.assertLessEqual(int(row["past2_ml"]), int(row["past1_ml"]))
            self.assertEqual(int(row["offset_contact2_ticks"]), 0)
            self.assertEqual(int(row["contact1_ticks"]), tick-110 if 111 <= tick <= 169 else 0)
            self.assertEqual(int(row["contact2_ticks"]), max(0, tick-318))
            if tick == 250:
                self.assertTrue(all(13200 < int(row[z]) < 18800 for z in ("z1_mm", "z2_mm")))
        self.assertEqual(trace[162]["mask1"], "3")
        self.assertEqual(trace[362]["mask2"], "3")
        self.assertEqual(trace[363], dict(trace[362], frame="363"))
        self.assertEqual(trace[363]["contact2_ticks"], "22")

    def test_recompute_paired_reload_medians(self):
        runs, samples = rows("runs"), rows("reload")
        self.assertEqual([r["device"] for r in runs], list(DEVICES))
        for run in runs:
            group = [r for r in samples if r["device"] == run["device"]]
            self.assertEqual(len(group), 24)
            for mode, built in [("rebuild", 10), ("reuse", 0)]:
                selected = [r for r in group if r["mode"] == mode]
                self.assertEqual([int(r["pair"]) for r in selected], list(range(12)))
                self.assertTrue(all(int(r["rebuilt"]) == built for r in selected))
                elapsed = [int(r["restore_ns"])+int(r["submit_ns"]) for r in selected]
                self.assertEqual(float(run[mode+"_median_ns"]), median(elapsed))

    def test_sweep_counts_only_sustained_contacts(self):
        sweep = rows("sweep")
        self.assertEqual(len(sweep), 28)
        twice = [r for r in sweep if min(int(r[k]) for k in ("first_ticks", "second_ticks")) >= 15]
        self.assertEqual(len(twice), 4)
        self.assertEqual(sum(r["first_mask"] == r["second_mask"] == "3" for r in twice), 3)
