import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from sluice_report import DEVICES, MODES, arrival, differences

ROOT = Path(__file__).resolve().parents[3]/"research"/"c3-sluice"


def read(name):
    with (ROOT/(name+".csv")).open() as stream:
        return list(csv.DictReader(stream))


class Sluice(unittest.TestCase):
    def test_arrival_requires_sustained_difference(self):
        a = [[0]*29 for _ in range(10)]
        b = [v.copy() for v in a]
        for i in [1, 2, 4, 5, 6]:
            b[i][17] = 5
        self.assertEqual(arrival(a, b, 0), 5)
        with self.assertRaises(ValueError):
            arrival(a, b, 5)
        self.assertEqual(differences(a, b), [["downstream_mm", 0, 5, 5]])
        b[4][6] += 1
        with self.assertRaises(ValueError):
            differences(a, b)

    def test_each_mineral_balances_independently(self):
        inventory = read("inventory")
        for device in DEVICES:
            for mode in MODES:
                samples = [v for v in inventory if v["device"] == device and v["mode"] == mode]
                self.assertEqual(int(samples[-1]["tick"]), 540)
                for sample in samples:
                    for m in ("sand", "gravel"):
                        self.assertEqual(sum(int(sample[m+s]) for s in ("", "_removed", "_exported")), 1344)
        self.assertEqual(len(read("runs")), 12)
        self.assertEqual(len(read("recovery")), 27)
        self.assertEqual(max(int(r["max_abs"]) for r in read("drift") if r["field_vs_mac"] == "water_ml"), 22)
