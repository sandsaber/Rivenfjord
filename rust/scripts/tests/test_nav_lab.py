"""Path validation must detect collisions between decision samples."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from nav_lab import audit_path, WIDTH


class Routes(unittest.TestCase):
    def test_open_passage_and_unannounced_closure(self):
        path = [[row*WIDTH+10] for row in range(13,-1,-1)]
        self.assertEqual(audit_path(1,path),(0,{0}))
        with self.assertRaisesRegex(ValueError,"rubble"):
            audit_path(-1,path)
        with self.assertRaisesRegex(ValueError,"stranded"):
            audit_path(1,path[:-1])

    def test_reject_shortcuts(self):
        start = 13*WIDTH+10
        for offset in (-WIDTH-1,-WIDTH+1,-2*WIDTH):
            with self.subTest(offset=offset),self.assertRaisesRegex(ValueError,"jump"):
                audit_path(1,[[start],[start+offset]])

    def test_reject_merging_and_turn_conflicts(self):
        initial = [13*WIDTH+(10+i*8)%WIDTH for i in range(9)]
        # Walker eight starts one cell to the right of the leader.
        self.assertEqual(initial[8], initial[0]+1)
        for turn,reason in [(0,"duplicate"),(-WIDTH,"turning")]:
            following = initial.copy()
            following[0] += turn
            following[8] -= 1
            with self.subTest(turn=turn),self.assertRaisesRegex(ValueError,reason):
                audit_path(9,[initial,following])
