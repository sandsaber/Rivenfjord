"""D5 receipt semantics and published timing pairs."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from save_report import acknowledgements, DEVICES, SHOTS


def receipt(live, confirmed, ns):
    return [0, live] + [0]*18 + [confirmed, ns]


class SaveReport(unittest.TestCase):
    def test_receipts_can_skip_pending_states_but_never_move_back_or_ahead(self):
        rows = [receipt(28, 27, 0), receipt(30, 28, 50), receipt(30, 30, 100)]
        self.assertEqual(acknowledgements(rows), {28: 50, 30: 100})
        for row in [receipt(30, 31, 25), receipt(30, 29, 1), receipt(31, 31, 0)]:
            with self.assertRaises(ValueError):
                acknowledgements(rows + [row])

    def test_all_timed_hits_have_a_completion(self):
        path = Path(__file__).resolve().parents[3]/"research/d5-saves/hits.csv"
        with path.open() as source:
            rows = list(csv.DictReader(source))
        hits = [frame for frame, shot in SHOTS.items() if shot[3]]
        self.assertCountEqual([(r["device"], r["order"], int(r["frame"])) for r in rows],
                              [(d, order, f) for d in DEVICES for order in ("sync-first", "async-first")
                               for f in hits])
        for r in rows:
            self.assertEqual(int(r["tick"]), 28+hits.index(int(r["frame"])))
            self.assertTrue(0 < int(r["sync_save_ns"]) <= int(r["sync_hit_ns"]))
            self.assertTrue(0 < int(r["enqueue_ns"]) <= int(r["async_hit_ns"]))
            self.assertGreater(int(r["completion_ns"]), 0)
