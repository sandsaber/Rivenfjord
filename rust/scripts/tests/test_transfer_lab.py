"""Independent checks for hidden work, stale data and mismatched physics."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from transfer_lab import STEPS, validate
    from transfer_report import pair, summary


def trace(mode):
    rows = []
    total = 0
    for tick in range(STEPS):
        opened = tick < 225 or 336 <= tick < 610
        total += 10 if opened else 0
        rows.append([int(opened), int(opened), total, 17, 7])
    full = mode == "full"
    return dict(trial=mode, steps=STEPS, capacity=1024, platform="Android", scale=.75,
                rows=rows, probe=True, fallbacks=0, failed=False, errors=[], film=False,
                times=[20000]*STEPS, water_us=[800]*STEPS, peak_error=0, rejected=0,
                bytes=(1024*STEPS if full else 499)*64, writes=STEPS if full else 499,
                outlets=[2250, 1370, 1370])


class TransferTests(unittest.TestCase):
    def test_idle_steps_and_phase_boundaries(self):
        runs = {m: trace(m) for m in ("active", "full")}
        pair("A16", runs, False)
        route = summary("A16", runs["active"], "route")
        self.assertEqual((route["skipped"], route["update_bytes"]), (221, 499*64))
        self.assertEqual(summary("A16", runs["full"], "single")["update_bytes"], 225*65536)
        self.assertEqual(summary("A16", runs["active"], "triple")["update_bytes"], 274*64)

    def test_stale_prefix_overwrite_and_empty_writes_fail(self):
        for key, value in (("probe", False), ("fallbacks", 1), ("bytes", 65536*STEPS),
                           ("writes", STEPS), ("peak_error", 1), ("outlets", [4990, 0, 0])):
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(dict(trace("active"), **{key: value}))

    def test_identical_counts_cannot_hide_a_changed_trajectory(self):
        runs = {m: trace(m) for m in ("active", "full")}
        runs["active"]["rows"][36][3] += 1
        with self.assertRaises(ValueError):
            pair("A16", runs, False)
