from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from room_lab import STATES, validate
    from room_report import summarize


class RoomReport(unittest.TestCase):
    def setUp(self):
        self.data = dict(failed=False, solver="JoltPhysicsDirectSpaceState3D", trial="tree",
                         samples=20448, bytes=12345, instance_bytes=123, bake_us=10, load_us=9)

    def test_release_needs_the_last_wall(self):
        drop = [0]*96 + [200]*12 + [2500]*40
        film = dict(self.data, film=True, groups=[], states=STATES[:5], drop=drop)
        validate(film)
        drop[95] = 100
        with self.assertRaises(ValueError):
            validate(film)

    def test_ground_removal_must_recheck_the_unchanged_grid(self):
        runs = [[[10, 8, n, 4, 512, *state]
                 for n, state in zip([119232, 21000, 32000, 24000, 23000, 119232, 3584, 3584], STATES)]
                for _ in range(4)]
        record = dict(self.data, film=False, groups=[runs]*6, states=STATES, drop=[])
        validate(record)
        runs[1][5][2] = 0
        with self.assertRaises(ValueError):
            validate(record)

    def test_sum_within_each_run_before_taking_median(self):
        groups = []
        for i in range(12):
            group = [[[10, 5] for _ in STATES] for _ in range(4)]
            group[1][1+i%4][0] = 30
            groups.append(group)
        totals = [row for row in summarize(groups) if row[:2] == ["four", "tree"]]
        self.assertEqual(totals, [["four", "tree", 60, 20, -50, 0]])
