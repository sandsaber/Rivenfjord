import csv
from itertools import product
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from policy_lab import choose, classify
    from policy_report import DEVICES, hindsight, summarize, switches

ROOT = Path(__file__).resolve().parents[3]/"research"/"c4-policy"


class Policy(unittest.TestCase):
    def test_motion_switching_and_hysteresis(self):
        self.assertEqual([classify(n, 0, False) for n in (0, 64, 65, 1024, 1025, 8193)], [0, 1, 2, 2, 3, 4])
        self.assertEqual(classify(1, 32, False), 2)
        self.assertEqual(classify(0, 0, True), 5)
        self.assertEqual(choose([90, 50, 42, 3], 1, 5), 1)
        self.assertEqual(choose([90, 50, 42, 3], 1, 4), 2)
        self.assertEqual(choose([25, 50, 42, 3], 2, 4), 0)

    def test_hindsight_includes_entry_and_transition_costs(self):
        times = [[4, 3, 7, 1], [6, 8, 4, 8], [5, 2, 5, 7]]
        for penalty in [0, 1.5, 5, 100]:
            best = min(sum(times[p][i] for i, p in enumerate(plan))+penalty*switches(list(plan))
                       for plan in product(range(3), repeat=4))
            self.assertEqual(hindsight(times, penalty), best)

    def test_published_decisions(self):
        with (ROOT/"runs.csv").open() as f:
            runs = list(csv.reader(f))[1:]
        with (ROOT/"comparison.csv").open() as f:
            published = list(csv.reader(f))[1:]
        for device in DEVICES:
            pairs = [(list(map(int, row[4:8])), list(map(int, row[10:]))) for row in runs if row[0] == device]
            self.assertEqual(len(pairs), 12)
            self.assertEqual([list(map(str, r)) for r in summarize(pairs)],
                             [r[1:] for r in published if r[0] == device])
