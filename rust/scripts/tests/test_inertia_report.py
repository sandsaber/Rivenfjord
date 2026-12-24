import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from inertia_lab import box_reference, check_frame
    from inertia_report import summarize


class InertiaReport(unittest.TestCase):
    def test_ballast_and_partition(self):
        full = box_reference("cold")
        left, right, back, front = map(box_reference, ("left", "right", "back", "front"))
        self.assertAlmostEqual(full[0], 30703.125)
        self.assertAlmostEqual(full[0]-box_reference("notch")[0], 8*5500/512)
        self.assertLess(full[6], -23000)
        for parent, first, second in [(full, left, right), (right, front, back)]:
            self.assertAlmostEqual(parent[0], first[0]+second[0])
            for i in range(1, 4):
                self.assertAlmostEqual(parent[0]*parent[i], first[0]*first[i]+second[0]*second[i])

    def test_axes_must_reconstruct_the_tensor(self):
        stats = box_reference("cold")
        diagonal = stats[4::4]
        with self.assertRaisesRegex(ValueError, "principal frame"):
            check_frame("cold", [13440, *stats, *diagonal, 1, 0, 0, 0, 1, 0, 0, 0, 1])

    def test_query_savings_do_not_imply_sequence_savings(self):
        pair = [[200, [[10, 50, 0]]*9], [220, [[5, 0, 88]]*9]]
        rows = list(summarize([pair]*12))
        self.assertEqual(rows[-2], ["queries", 90, 45, 50, 12])
        self.assertEqual(rows[-1], ["sequence", 200, 220, -10, 0])
        with self.assertRaises(ValueError):
            list(summarize([pair]*11))
