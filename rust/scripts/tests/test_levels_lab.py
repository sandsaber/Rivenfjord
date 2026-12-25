import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from levels_lab import INITIAL, ledger


class LevelFlow(unittest.TestCase):
    def test_equal_totals_do_not_hide_wrong_destination(self):
        row = [1, INITIAL[0]-100, 100, INITIAL[2], 0, 0, 100, 0, 0, 0, 1, 0]
        with self.assertRaisesRegex(ValueError, "boundary"):
            ledger(INITIAL, row, [])

    def test_outflow_is_in_transit_before_arrival(self):
        row = [1, INITIAL[0]-100, 0, INITIAL[2], 100, 0, 100, 0, 0, 0, 1, 0]
        ledger(INITIAL, row, [])
        landed = [30, row[1], 100, INITIAL[2], 0, 0, 0, 0, 100, 0, 1, 0]
        with self.assertRaisesRegex(ValueError, "landing"):
            ledger(row[1:6], landed, [row])
        landed[0] = 31
        ledger(row[1:6], landed, [row])

    def test_duplicate_landing_increases_total(self):
        row = [31, INITIAL[0], 100, INITIAL[2], 0, 0, 0, 0, 100, 0, 1, 0]
        with self.assertRaisesRegex(ValueError, "total"):
            ledger(INITIAL, row, [])
