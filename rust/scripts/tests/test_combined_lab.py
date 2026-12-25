import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from combined_report import DEVICES, PAIRS, POLICIES, SCENES, decision
    from combined_lab import validate_render

ROOT = Path(__file__).resolve().parents[3]/"research"/"c5-combined"


def read(name):
    with (ROOT/(name+".csv")).open() as stream:
        return list(csv.reader(stream))[1:]


class Combined(unittest.TestCase):
    def test_decisions_from_published_pairs(self):
        rows = read("runs")
        summary = read("comparison")
        for device in DEVICES:
            for scene in SCENES:
                runs = [r for r in rows if r[:2] == [device, scene]]
                self.assertEqual(len(runs), 48)
                pairs = []
                for i in range(0, 48, 4):
                    block = runs[i:i+4]
                    self.assertEqual([r[5] for r in block], list(POLICIES))
                    self.assertEqual(len({tuple(r[:5]) for r in block}), 1)
                    self.assertEqual(len({r[15] for r in block}), 1)
                    pairs.append([list(map(int, r[6:9])) for r in block])
                expected = [list(map(str, decision(pairs, a, b))) for a, b in PAIRS]
                self.assertEqual([r[2:] for r in summary if r[:2] == [device, scene]], expected)

    def test_no_pass_on_a_single_regressing_endpoint(self):
        pairs = [[[100, 100, 100], [90, 100, 100]] for _ in range(12)]
        self.assertEqual(decision(pairs, 0, 1)[-1], 1)
        for k in (1, 2):
            for pair in pairs:
                pair[1][k] = 106
            self.assertEqual(decision(pairs, 0, 1)[-1], 0)
            for pair in pairs:
                pair[1][k] = 100
        for pair in pairs[:3]:
            pair[1][0] = 101
        self.assertEqual(decision(pairs, 0, 1)[-1], 0)

    def test_reject_stale_gate_missing_restore_or_wrong_policy(self):
        audit = [list(map(int, row[1:])) for row in read("state") if row[0] == "castle"]
        rows = [[0, 2, int(i == 6), 3, 5, 4, int(i == 6 or r[1] > 0)*64, 32, r[5]]
                for i, r in enumerate(audit)]
        run = [10, 200, rows]
        validate_render(run, 0, [], audit)
        for col in (0, 2, 8):
            rows[6][col] ^= 1
            with self.assertRaises(ValueError):
                validate_render(run, 0, [], audit)
            rows[6][col] ^= 1
