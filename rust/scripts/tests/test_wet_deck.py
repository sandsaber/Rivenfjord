import csv
from itertools import permutations
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from wet_deck_lab import validate_live
    from wet_deck_report import discharge, load_kg, schedule


class WetDeck(unittest.TestCase):
    def trace(self):
        study = Path(__file__).resolve().parents[3]/"research"/"rd04-4-deck"
        rows = []
        with (study/"live.csv").open() as stream:
            for device, mode, *values in list(csv.reader(stream))[1:]:
                if (device, mode) == ("A16", "pine"):
                    numbers = list(map(int, values))
                    rows.append([numbers[:27], *numbers[27:]])
        return rows

    def test_live_accounting_and_windows(self):
        rows = self.trace()
        validate_live(rows, "pine")
        for r, *_ in rows:
            self.assertEqual(load_kg(r[6], r[7])+load_kg(*r[8:10])+load_kg(*r[25:27]), 9240.)
        self.assertAlmostEqual(discharge(rows, 390, 419), sum(r[0][21] for r in rows[389:419])*2e-6)
        self.assertGreater(discharge(rows, 61, 120), discharge(rows, 195, 214))

    def test_ledger_drift_and_spurious_release_fail_closed(self):
        rows = self.trace()
        for tick, column in [(12, 19), (225, 18), (440, 8), (256, 25), (115, 2), (276, 15)]:
            rows[tick][0][column] += 1
            with self.assertRaises(ValueError):
                validate_live(rows, "pine")
            rows[tick][0][column] -= 1
        with self.assertRaises(ValueError):
            validate_live(rows, "pinned")

    def test_unbalanced_orders_cannot_claim_a_win(self):
        groups = [(p, [[], [0, 10, 4], [0, 9, 3]]) for p in permutations(range(3))]*2
        self.assertEqual(schedule(groups), [10, 9, 4, 3, 10., 10., 10., 12])
        with self.assertRaises(ValueError):
            schedule(groups[:-1])
