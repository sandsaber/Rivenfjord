"""Check group ownership at launch, activation of the second wave and break-up."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from group_lab import audit


def fixture():
    # Two groups launch at each wave. One splits on the very first step.
    ticks = []
    for step in range(180):
        groups = 2 if not step else (1 if step < 36 else 3)
        n = 8 if step < 36 else 16
        ticks.extend([n-3*groups, 1, int(step==0), 0, 0, 0, 0, groups, n*64, n*64])
    return ticks


class GroupAudit(unittest.TestCase):
    def test_count_active_children_once(self):
        result = audit(fixture(), "split", 16)
        self.assertEqual(result[:4], [2+35*5+144*7, 2+35+144*3, 4, 1])
        self.assertEqual(result[-3:], [1,1,0])

    def test_reject_duplicate_child_or_stale_parent(self):
        for slot in (10,17,360,367):
            ticks = fixture()
            ticks[slot] += 1
            with self.assertRaises(ValueError):
                audit(ticks,"split",16)

    def test_reject_missing_work_and_false_dust(self):
        for slot in (4,5,18,369):
            ticks = fixture()
            ticks[slot] += 1
            with self.assertRaises(ValueError):
                audit(ticks,"split",16)
        with self.assertRaisesRegex(ValueError,"dust"):
            audit(fixture(),"dust",16)
