"""Verify the assigned exit, mask transitions and movement restrictions."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from repeat_lab import WIDTH, audit, blocked


def resident():
    # The first westbound lane leads around the first closure. Cross back
    # once between the two rooms and approach the assigned blue exit.
    cells = [(22,30),(22,29)]
    cells.extend((x,29) for x in range(21,14,-1))
    cells.extend((15,y) for y in range(28,17,-1))
    cells.extend((x,18) for x in range(16,23))
    cells.extend((22,y) for y in range(17,-1,-1))
    return dict(n=1,trace=[[x+WIDTH*y] for x,y in cells],labels=[2],
                planning=[1]*(len(cells)-1),frames=[20000]*400,host=[50]*400,
                outbound=True,meshes=0,uploads=0)


class RepeatLab(unittest.TestCase):
    def test_two_closures(self):
        for x,y,tick in [(22,25,1),(15,12,11)]:
            p = y*WIDTH+x
            self.assertFalse(blocked(p,tick-1))
            self.assertTrue(blocked(p,tick))
            self.assertTrue(blocked(p+3,0))
        self.assertEqual(audit(resident()),(0,0,0,[44]))

    def test_wrong_exit_and_mask_violation(self):
        row = resident()
        row["trace"][2] = [28*WIDTH+22]
        with self.assertRaisesRegex(ValueError,"closure"):
            audit(row)
        row = resident()
        row["trace"].pop()
        row["trace"].extend([[WIDTH+x] for x in range(21,13,-1)])
        row["trace"].append([14])
        row["planning"] = [1]*(len(row["trace"])-1)
        with self.assertRaisesRegex(ValueError,"individual"):
            audit(row)

    def test_wrong_label_and_forced_reversal(self):
        row = resident()
        row["labels"] = [1]
        with self.assertRaisesRegex(ValueError,"residents"):
            audit(row)
        row = resident()
        row["trace"][2] = row["trace"][0]
        with self.assertRaisesRegex(ValueError,"reversal"):
            audit(row)
