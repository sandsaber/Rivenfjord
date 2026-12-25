"""Check the published D8 trace independently of the local video files."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from rack_report import LENGTH, TOTAL


class TimberTrace(unittest.TestCase):
    def test_release_follows_load_across_the_repeated_tick(self):
        path = Path(__file__).resolve().parents[3]/"research/d8-timber/trace.csv"
        with path.open() as source:
            rows = [list(map(int, row)) for row in list(csv.reader(source))[1:]]
        self.assertEqual(len(rows), LENGTH)
        self.assertEqual(rows[60][1:], rows[61][1:])
        self.assertEqual(rows[60][1:6], [74, 63, 4, 8470, 3765])
        previous = 0
        for i, row in enumerate(rows):
            frame, tick, mask, caught, load, filtered, release, total, past, crc, pinned, other, front, rear = row
            self.assertEqual([frame, tick], [i, max(27, i+14-int(i >= 61))])
            self.assertEqual(total, TOTAL)
            self.assertGreaterEqual(front-rear, 3*280)
            if i <= 64 and i != 61:
                self.assertEqual(filtered, previous+int((load-previous)/8))
            previous = filtered
            if tick < 77:
                self.assertEqual((release, past, crc), (0, pinned, other))
                self.assertLessEqual(filtered, 5500)
            else:
                self.assertEqual((release, caught), (77, 0))
                self.assertGreater(min(load, filtered), 5500)
                self.assertGreater(past, pinned)
            if 140 <= i <= 150:
                self.assertEqual(mask & 4, 0)
        self.assertEqual(rows[-1][8]-rows[-1][10], 7_924_381)
        self.assertGreater(rows[-1][-1], 8800)
