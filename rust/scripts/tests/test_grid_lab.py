"""Ensure the grid report rejects invalid coarse cells and hidden flow."""
import base64
from pathlib import Path
import struct
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from grid_lab import CELLS, STEPS, WIDTH, validate
    from grid_report import summary


def encode(data):
    return base64.b64encode(data).decode()


def fixture(mode):
    cells = [100000]*CELLS
    water = encode(struct.pack(f"<{CELLS}i", *cells))
    cuts = [(51, 0), (105, 21), (150, 21), (195, 39), (240, 39), (285, 57), (320, 57), (370, 71)]
    rows = []
    for t in [*range(0, STEPS, 6), STEPS-1]:
        detail = bytearray(CELLS)
        if mode == "adaptive":
            if t < 360:
                for z in range(12, 20):
                    detail[z*WIDTH+12:z*WIDTH+30] = bytes([1])*18
            elif t >= 1200:
                for z in range(12):
                    detail[z*WIDTH+2:z*WIDTH+12] = bytes([1])*10
            else:
                for i in [68, 69, 100, 101]:
                    detail[i] = 2
        rows.append([t, 0, (CELLS-25*WIDTH)*100000, water, encode(detail)])
    return dict(trial=mode, steps=STEPS, failed=False, errors=[], peak_error=0, spill=[10]*3,
                arrival=123, rejected=0, rows=rows, blocked=list(range(770, 777)), walls=encode(bytes(CELLS)),
                times=[16000]*STEPS, grid_us=[20]*STEPS, water_us=[55]*STEPS,
                events=[[1170+30*i, "wall", n, count] for i, (n, count) in enumerate(cuts)])


class GridLab(unittest.TestCase):
    def test_shared_volume_counts_once(self):
        runs = {m: fixture(m) for m in ("uniform", "adaptive")}
        self.assertEqual(validate(runs["adaptive"])[1], 1)
        result = summary("Mac", runs, "adaptive", "settling")
        self.assertEqual(result["min_volumes"], CELLS-3)
        self.assertEqual(result["max_depth_error_mm"], 0)

    def test_bad_front_and_unrecorded_section_transfer(self):
        data = fixture("uniform")
        with self.assertRaises(ValueError):
            validate(dict(data, arrival=-1))
        data["rows"][30][2] += 1
        with self.assertRaises(ValueError):
            validate(data)

    def test_partial_block_missing_inlet_and_obstacle(self):
        for tick, indices, flag in [(0, [400], 0), (1200, [2], 0), (600, [69], 0),
                                    (600, [770, 771, 802, 803], 2)]:
            data = fixture("adaptive")
            row = data["rows"][tick//6]
            mask = bytearray(base64.b64decode(row[4]))
            for i in indices:
                mask[i] = flag
            row[4] = encode(mask)
            with self.subTest(tick=tick, indices=indices), self.assertRaises(ValueError):
                validate(data)
