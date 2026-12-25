"""Verify the E5 restart tables and reject invalid client receipts."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from bridge_rejoin import SAVE, validate


def rows(name):
    path = Path(__file__).resolve().parents[3]/"research/e5-rejoin"/(name+".csv")
    with path.open() as source:
        return list(csv.DictReader(source))


class BridgeRejoin(unittest.TestCase):
    def test_checkpoint_is_during_a_live_fall(self):
        steps = rows("steps")
        self.assertEqual([int(row["tick"]) for row in steps], list(range(300)))
        self.assertEqual([int(row["bodies"]) for row in steps], [0]*159+[19]*141)
        self.assertGreater(int(steps[SAVE]["contact_pairs"]), 0)
        self.assertGreater(float(steps[SAVE+1]["centre_drop_mm"]), float(steps[SAVE]["centre_drop_mm"]))
        self.assertEqual(float(steps[SAVE]["cold_max_mm"]), 0)
        self.assertGreater(float(steps[SAVE+1]["cold_max_mm"]), 0)
        self.assertGreater(max(float(r["cold_max_mm"]) for r in steps[SAVE:]), 1000)
        self.assertEqual(len({r["packet_sha256"] for r in steps}), 300)

    def test_rejoin_rejects_wrong_epochs_missing_members_and_stale_poses(self):
        clients = rows("clients")
        self.assertEqual([c["device"] for c in clients], ["Mac", "A16", "S26"])
        for c in clients:
            self.assertEqual((c["lost"], c["joined"], c["states"]), ("203", "204", "300"))
            self.assertLess(float(c["max_pose_error_m"]), 1e-5)
        frames = [[i, 1+int(i >= SAVE), r["packet_sha256"], int(r["bodies"]), 0, 0]
                  for i, r in enumerate(rows("steps"))]
        data = dict(role=1, trial="restart", frames=frames, drops=1, attempts=1, gap_us=1,
                    lost=SAVE-1, joined=SAVE, failed=False, errors=[])
        validate(data)
        for column, value in ((0, SAVE-1), (1, 1), (3, 18), (4, .01)):
            row = frames[SAVE].copy()
            row[column] = value
            with self.assertRaises(ValueError):
                validate(dict(data, frames=frames[:SAVE]+[row]+frames[SAVE+1:]))
