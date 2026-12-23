"""An equal final CRC alone cannot establish recovery of a three-client world."""
import base64
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from city_report import HEADER, NAMES, flood_states, recovery


def session(folder):
    for name in NAMES:
        (folder/f"{name}.log").write_text(
            "CASTLE JOIN id=1 epoch=10 tick=0\nCASTLE LOST tick=609\n"
            "CASTLE JOIN id=2 epoch=11 tick=600\nCASTLE RESUMED tick=600\n")
    for idx, (stem, start, end) in enumerate([("server", 0, 609), ("restored", 600, 780)]):
        with (folder/f"{stem}.log").open("w") as log:
            print(f"LISTENING port=1 epoch={10+idx}", file=log)
            print(f"WORLD pid={idx} world=1 tick=600 revision=2 bodies=27 strikes=1 state=abc", file=log)
            print("RESTORE tick=600 slot=1" if idx else "COMMIT tick=600 slot=1", file=log)
            for tick in range(start, end+1, 3):
                # The discarded future can legitimately differ from resumed play.
                value = tick + int(idx and tick > 600)
                for peer, name in enumerate(NAMES):
                    print(f'ACK peer={peer} name="{name}" tick={tick} hash={value:08x} bytes=1', file=log)
            if idx:
                print("LIVE ticks=780 done", file=log)


class CityReport(unittest.TestCase):
    def test_checkpoint_must_match_before_and_after(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            session(folder)
            self.assertEqual(recovery(folder)["pairs"], 261)
            log = folder/"restored.log"
            log.write_text(log.read_text().replace("tick=600 hash=00000258", "tick=600 hash=deadbeef"))
            with self.assertRaisesRegex(ValueError, "disagreement"):
                recovery(folder)

    def test_missing_receipt_and_wrong_world_fail(self):
        with tempfile.TemporaryDirectory() as work:
            folder = Path(work)
            session(folder)
            log = folder/"restored.log"
            original = log.read_text()
            log.write_text(original.replace('name="S26" tick=636', 'name="other" tick=636'))
            with self.assertRaisesRegex(ValueError, "incomplete receipt"):
                recovery(folder)
            log.write_text(original.replace("world=1", "world=2"))
            with self.assertRaisesRegex(ValueError, "incorrect restart"):
                recovery(folder)

    def test_water_balance_and_release(self):
        def row(tank, lower):
            raw = HEADER.pack(450, lower, tank, 1, 0, 0, 0, 256, 320, 0, *([0.]*42))
            return "FLOOD tick=450 revision=2 hash=12345678 header="+base64.b64encode(raw).decode()
        self.assertEqual(flood_states(row(81599999,439))[450]["ml"], 1)
        with self.assertRaisesRegex(ValueError, "invalid flood"):
            flood_states(row(81600000,439))
        with self.assertRaisesRegex(ValueError, "invalid breach"):
            flood_states(row(81599999,0))
