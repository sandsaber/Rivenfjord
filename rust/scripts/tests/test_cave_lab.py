import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from cave_lab import STOP, ledger

REPORT = Path(__file__).resolve().parents[3]/"research/cave-water"


def records(name):
    with (REPORT/(name+".csv")).open() as stream:
        return list(csv.reader(stream))[1:]


class CaveLab(unittest.TestCase):
    def test_committed_ledger_and_recovery(self):
        rows = [[*map(int, r[:-1]), r[-1]] for r in records("ledger")]
        self.assertEqual(list(range(1,601)), [r[0] for r in rows])
        for r in rows:
            ledger(r)
        self.assertEqual(1, len({r[1] for r in rows[99:179]}))
        self.assertEqual(rows[STOP-1][2], 5_000_000)
        self.assertEqual(next(r[0] for r in rows if r[3] == r[4]), 549)
        recovered = records("recovery")
        self.assertCountEqual([r[0] for r in recovered], ["Mac","A16","S26"])
        for device, stop, tick, transit, saved, final in recovered:
            self.assertEqual(stop, "SIGKILL" if device == "Mac" else "force-stop")
            self.assertEqual((int(tick), int(transit)), (STOP, rows[STOP-1][2]))
            self.assertEqual((saved, final), (rows[STOP-1][-1], rows[-1][-1]))

    def test_balanced_leak_and_false_connection_are_rejected(self):
        line = records("ledger")[119]
        row = [*map(int,line[:-1]),line[-1]]
        ledger(row)
        row[1] -= 1
        row[6] += 1
        with self.assertRaisesRegex(ValueError, "control"):
            ledger(row)
        row[1] += 1
        row[6] -= 1
        row[8] = 1
        with self.assertRaisesRegex(ValueError, "connectivity"):
            ledger(row)

    def test_paged_boundary_intervals(self):
        crossings = records("crossings")
        runs = records("runs")
        self.assertEqual(len(runs), 6)
        for device, mode, *data in runs:
            points = [r for r in crossings if r[0] == device]
            self.assertEqual(len(points), 12)
            self.assertEqual([int(r[4]) for r in points], [30,60,56,60,30,15]*2)
            stream = mode == "stream"
            self.assertEqual(int(data[4]), max(int(r[3 if stream else 2]) for r in points))
            self.assertEqual(int(data[5]), 4 if stream else 6)
            self.assertEqual(int(data[6]), 10 if stream else 0)
            self.assertGreater(int(data[8]), 0)
