"""Independent face coverage checks for the D1 cube mesh."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from host_report import expand, exposed


class HostReport(unittest.TestCase):
    def test_padding_and_adjacent_cells(self):
        cells = bytearray(18*14*4)
        start = (18+1)*14+1
        cells[start] = 4
        self.assertEqual(len(exposed(cells)), 6)
        cells[start+14] = 5
        sides = exposed(cells)
        self.assertEqual(len(sides), 10)
        self.assertNotIn((0, 1, 0, 0), sides)
        self.assertEqual(sides[0, 2, 0, 0], 1)

    def test_merged_faces_and_duplicate_coverage(self):
        quad = bytes([0,0,0, 0,2,1, 0,0,1, 0,0,0, 0,2,0, 0,2,1])
        self.assertEqual(expand(quad), {(0,0,0,0): 1, (0,0,1,0): 1})
        self.assertEqual(expand(quad*2)[0,0,1,0], 2)
        with self.assertRaises(ValueError):
            expand(quad[:-1])
        with self.assertRaises(ValueError):
            expand(quad[:9]*2)

    def test_shared_edge_must_be_diagonal(self):
        with self.assertRaises(ValueError):
            expand(bytes([0,0,0, 0,1,0, 0,0,1, 0,0,0, 0,1,0, 0,1,1]))
