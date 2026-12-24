from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from hybrid_room_lab import validate_event
    from hybrid_room_report import compare, costs


class HybridRoom(unittest.TestCase):
    def test_bad_geometry_and_false_authored_hits_are_rejected(self):
        state = [0, 1, 19870, 15070, 14, 1920, 1929, 96, 0, 0, 0]
        validate_event(4, 2, [20, 200, state, 924740, 0])
        for column in range(len(state)):
            broken = state.copy()
            broken[column] += 1
            with self.assertRaises(ValueError):
                validate_event(4, 2, [20, 200, broken, 924740, 0])
        with self.assertRaises(ValueError):
            validate_event(4, 0, [20, 200, state, 924740, 0])
        with self.assertRaises(ValueError):
            validate_event(4, 2, [20, 200, state, 1000000, 0])

    def test_misses_are_excluded_after_the_first_three_seams(self):
        events = [[300, False, [10, 100]] for _ in range(10)]
        self.assertEqual(costs(events, "authored"), [300]+[None]*7)
        self.assertEqual(costs(events, "hybrid"), [300, 100, 100, 300, 300, 100, 1000, 3000])

    def test_paired_savings_and_missing_runs(self):
        self.assertEqual(compare([[None]*18, [10, 100, 120]*6, [15, 50, 90]*6]),
                         [None, 100, 50, 25, 12])
        with self.assertRaises(ValueError):
            compare([[None]*18, [3]*17, [1]*18])
