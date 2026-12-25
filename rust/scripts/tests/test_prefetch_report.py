"""Verify the D3 control and regenerate its timing summaries."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from prefetch_report import compare, DEVICES, TRAVEL, validate


class PrefetchReport(unittest.TestCase):
    def test_comparison_checks_residency_and_geometry(self):
        base = [[0]*14]
        compare(base, base)
        for column in (6, 13):
            other = [[0]*14]
            other[0][column] = 1
            with self.assertRaises(ValueError):
                compare(base, other)
        with self.assertRaises(ValueError):
            compare(base, [])
        with self.assertRaises(ValueError):
            validate(base, True, True)

    def test_travel_metrics_include_frames_between_crossings(self):
        root = Path(__file__).resolve().parents[3]/"research/d3-prefetch"
        with (root/"travel.csv").open() as source:
            travel = list(csv.DictReader(source))
        with (root/"runs.csv").open() as source:
            runs = list(csv.DictReader(source))
        def key(row):
            return row["device"], row["order"], row["mode"]
        self.assertCountEqual([key(r) for r in runs],
                              [(d, order, mode) for d in DEVICES
                               for order in ("sync-first", "ahead-first") for mode in ("sync", "ahead")])
        self.assertEqual(len(travel), len(TRAVEL)*len(runs))
        for run in runs:
            rows = [r for r in travel if key(r) == key(run)]
            self.assertEqual([int(r["frame"]) for r in rows], list(TRAVEL))
            costs = sorted(int(r["update_ns"]) for r in rows)
            self.assertEqual(float(run["travel_p95_us"]), costs[89]/1000)
            self.assertEqual(float(run["travel_max_us"]), max(costs)/1000)
            self.assertEqual(float(run["travel_sum_us"]), sum(costs)/1000)
            self.assertEqual(int(run["sync_builds"])+int(run["accepted"]), 55)
            self.assertEqual(int(run["rejected"]), int(run["mode"] == "ahead"))
