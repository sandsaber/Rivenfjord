import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from member_cut import MODES, validate

ROOT = Path(__file__).resolve().parents[3]/"research"/"c2-arch"


def read(name):
    with (ROOT/(name+".csv")).open() as stream:
        return list(csv.reader(stream))[1:]


class MemberCut(unittest.TestCase):
    def test_fragment_ledger_and_live_contact(self):
        support = [list(map(int, row)) for row in read("support")]
        runs = read("runs")
        self.assertEqual(len(runs), 9)
        for device, mode, _, mass, center, tensor, clear, contact, crossed, drop in runs:
            split = "oblique" if mode == "blocked" else mode
            parts = [row for row in read("fragments") if row[0] == split]
            pairs = [list(map(int, row[3:])) for row in read("graph") if row[:2] == [device, mode]]
            data = dict(trial=mode, film=True, failed=False, solver="JoltPhysicsDirectSpaceState3D",
                        audit=support, groups=pairs, moments=list(map(float, [mass, center, tensor])),
                        pieces=[int(r[2]) for r in parts], fragments=[r[3] for r in parts], parent="a"*64,
                        clear=bool(int(clear)), crossed=bool(int(crossed)), debris_hit=bool(int(contact)),
                        drop_mm=int(drop))
            self.assertIn(mode, MODES)
            validate(data)
            data["debris_hit"] = not data["debris_hit"]
            with self.assertRaises(ValueError):
                validate(data)
            data["debris_hit"] = not data["debris_hit"]
            data["moments"][2] = .01
            with self.assertRaises(ValueError):
                validate(data)
