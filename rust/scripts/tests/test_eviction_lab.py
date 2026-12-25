import csv
from hashlib import sha256
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from eviction_report import receipts

REPORT = Path(__file__).resolve().parents[3]/"research/rift-eviction"


def records(name):
    with (REPORT/(name+".csv")).open() as f:
        return list(csv.DictReader(f))


class Eviction(unittest.TestCase):
    def setUp(self):
        self.packets = []
        frames = []
        for t in range(361):
            away = 112 <= t < 156
            count = 0 if away else 4+8*int(t > 48)+8*int(t > 264)
            ack = int(t >= 112)+int(t >= 211)+int(t >= 265)
            packet = json.dumps(dict(tick=t,ack=ack,bodies=[0]*count)).encode()
            self.packets.append(packet)
            if not 112 <= t < 124:
                frames.append([t, 1+int(t >= 112)+int(t >= 211), sha256(packet).hexdigest(),
                               count, ack, 3 if away else 4])
        self.data = dict(actor=1, trial="restart", frames=frames, film=False,
                         photos=[], gaps=[[111,1,100],[210,2,100]], failed=False)

    def test_controller_cannot_skip_a_live_tick(self):
        receipts(self.data,self.packets,112)
        self.data["frames"].pop(173)
        with self.assertRaisesRegex(ValueError, "cursor"):
            receipts(self.data,self.packets,112)

    def test_stale_epoch_payload_or_duplicate_body_is_rejected(self):
        row = self.data["frames"][199]
        for index, value in [(1,2), (2,"0"*64), (3,20), (4,1), (5,3)]:
            old = row[index]
            row[index] = value
            with self.assertRaises(ValueError):
                receipts(self.data,self.packets,112)
            row[index] = old

    def test_controller_must_retry_both_unacknowledged_commands(self):
        for gap in self.data["gaps"]:
            previous = gap[1]
            gap[1] = 0
            with self.assertRaisesRegex(ValueError, "retry"):
                receipts(self.data,self.packets,112)
            gap[1] = previous

    def test_stored_trace_has_exactly_one_owner_and_conserves_water(self):
        rows = records("ledger")
        hit, plug = records("server")
        self.assertEqual([int(row["tick"]) for row in rows], list(range(361)))
        first = int(hit["tick"])
        self.assertEqual(int(plug["tick"]), 211)
        self.assertGreater(int(rows[first]["contacts"]), 0)
        self.assertGreater(int(rows[156]["lower_ml"]), int(rows[first]["lower_ml"]))
        for t, row in enumerate(rows):
            hidden = first <= t < 156
            self.assertEqual(row["owner"], "archive" if hidden else "live")
            self.assertEqual(int(row["viewers_mask"]), 0 if hidden else 3 if t < first else 7)
            self.assertEqual(int(row["bodies"]), 4+8*int(t>48)+8*int(t>264))
            self.assertEqual(int(row["accepted"]), sum(t > edit for edit in (48,210,264)))
            self.assertEqual(int(row["path"]), int(48 < t <= 210 or t > 264))
            self.assertEqual(sum(int(row[k]) for k in ("upper_ml","shaft_ml","lower_ml","side_ml")),168125000)
        clients = records("clients")
        self.assertEqual([(r["device"],int(r["receipts"]),int(r["pending"])) for r in clients],
                         [("Mac",349,1),("Mac",349,2),("A16",361,0),("A16",361,0),("S26",205,0)])
