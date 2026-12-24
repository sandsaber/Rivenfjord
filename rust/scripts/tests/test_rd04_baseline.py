"""Check the published pilot against the preflight and its failure controls."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[3]
STUDY = ROOT/"research"/"rd04-method"
with patch.object(sys, "path", [str(STUDY), str(ROOT/"rust"/"scripts"/"physics"), *sys.path]):
    import gate
    from rd04_baseline import FIELDS, summarize


class MethodTests(unittest.TestCase):
    def test_gate_records_and_phase_inventories(self):
        results = [gate.run(case) for case in gate.CASES]
        with (STUDY/"gate.csv").open(newline="") as stream:
            self.assertEqual(list(csv.DictReader(stream)),
                             [{k: str(v) for k, v in row.items()} for row in results])
        water, dry, submerged = results
        self.assertEqual(water["water_ml"], 480000)
        self.assertEqual(dry["solid_ml"], submerged["solid_ml"])
        self.assertEqual(dry["extent_mm"], submerged["extent_mm"])
        self.assertEqual(submerged["water_ml"]+submerged["solid_ml"], 2560000)
        self.assertGreater(water["extent_mm"], dry["extent_mm"])

    def test_wake_set_includes_both_neighbours(self):
        case = gate.CASES[1]
        state, awake = gate.step(case, gate.initial(case), range(gate.COLUMNS-1))
        self.assertEqual(awake, {6, 7, 8})
        full, _ = gate.step(case, state, range(gate.COLUMNS-1))
        incomplete, _ = gate.step(case, state, [7])
        self.assertNotEqual(full, incomplete)

    def test_incomplete_or_impossible_profile_fails(self):
        with (STUDY/"ore.csv").open(newline="") as stream:
            reader = csv.reader(stream)
            self.assertEqual(tuple(next(reader)), FIELDS)
            rows = [tuple(map(int, row)) for row in reader]
        self.assertEqual(len(summarize(rows)), 3)
        with self.assertRaises(ValueError):
            summarize(rows[:-1])
        rows[0] = (*rows[0][:5], rows[0][4]+1, rows[0][-1])
        with self.assertRaises(ValueError):
            summarize(rows)
