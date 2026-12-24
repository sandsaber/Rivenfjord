import itertools
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from rollout_lab import validate
    from rollout_report import describe, measures


def fixture():
    def run(index):
        return [[[100, 8], [48, 4], [300, 393216]], [[4, 9] for _ in range(12)],
                [20, 2, 4], [22, 3, 5], [100, 4, 88] if index else [110, 40, 0],
                [2000]*12]
    return {"failed": False, "trial": "scalar", "film": False,
            "counts": [2]*12+[1, 98304],
            "groups": [[order, [run(i) for i in range(3)]] for order in itertools.permutations(range(3))]}


class Rollout(unittest.TestCase):
    def test_intervals_and_units(self):
        data = fixture()
        self.assertEqual(validate(data), data["counts"])
        self.assertEqual(measures(data["groups"][0][1][0]), [20, 3, 150, 48, 108, 26, 30, 110, 24])
        self.assertEqual(describe([[5, 50, 100], [3, 40, 120]])[1], [40, 20, 2])

    def test_mismatched_results_rejected(self):
        for slot, replacement in [(0, [[10, 4]]*3), (1, [[12, 4]]*12), (4, [1, 40, 0]), (5, [])]:
            data = fixture()
            data["groups"][0][1][1][slot] = replacement
            with self.assertRaises(ValueError):
                validate(data)
        data = fixture()
        data["groups"][1] = data["groups"][0]
        with self.assertRaises(ValueError):
            validate(data)
