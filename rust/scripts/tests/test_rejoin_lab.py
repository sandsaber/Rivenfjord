import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from rejoin_report import receipts, TICKS


class RejoinAudit(unittest.TestCase):
    def setUp(self):
        self.hashes = {t: f"{t:064x}" for t in TICKS}
        frames = [[t,1+int(t>=230),self.hashes[t],4+12*(t>180)+12*(t>360),
                   int(t>=230)+int(t>360)] for t in TICKS]
        self.data = dict(trial="restart", actor=1, film=False, failed=False, drops=1,
                         retries=2, gap_us=3000, joined_at=230, lost_at=229, pending_at_loss=1,
                         frames=frames, photos=[])

    def test_receipt_must_be_contiguous(self):
        receipts(self.data, self.hashes, 230)
        self.data["frames"].pop(110)
        with self.assertRaisesRegex(ValueError, "tick gap"):
            receipts(self.data, self.hashes, 230)

    def test_received_world_and_command_cursor_both_matter(self):
        for index, value in ((1,1), (2,"f"*64), (3,28), (4,0)):
            row = self.data["frames"][110]
            old = row[index]
            row[index] = value
            with self.assertRaises(ValueError):
                receipts(self.data, self.hashes, 230)
            row[index] = old

    def test_reconnect_cannot_mask_an_early_ack(self):
        self.data["frames"][109][4] = 1
        with self.assertRaisesRegex(ValueError, "acknowledgement"):
            receipts(self.data, self.hashes, 230)

    def test_observer_cannot_submit_the_controller_retry(self):
        self.data["actor"] = 2
        with self.assertRaisesRegex(ValueError, "lost command"):
            receipts(self.data, self.hashes, 230)
