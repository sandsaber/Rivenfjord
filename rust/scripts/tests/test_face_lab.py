import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from face_lab import check_policies


def choices(span_count, covered, full, grow=False):
    def run(writes, slots, fallback):
        row = [100, 120, 25, 4, 25, span_count, writes, slots*64, int(grow), 0, int(fallback), 10000]
        return [1000, [[[], row, 12, 14]]]
    return [run(1, 100, False), run(span_count, covered, False),
            run(1, 100, True) if full else run(span_count, covered, False)]


class FaceLab(unittest.TestCase):
    def test_fragmentation_and_coverage_thresholds(self):
        check_policies(choices(12, 59, False))
        check_policies(choices(13, 30, True))
        check_policies(choices(1, 60, True))
        with self.assertRaises(ValueError):
            check_policies(choices(12, 59, True))
        with self.assertRaises(ValueError):
            check_policies(choices(13, 59, False))

    def test_growth_is_mandatory_and_separate_from_fallback(self):
        check_policies(choices(1, 100, False, grow=True))
        with self.assertRaises(ValueError):
            check_policies(choices(1, 100, True, grow=True))

    def test_hash_capacity_is_measured_independently_of_the_commands(self):
        runs = choices(8, 41, False)
        runs[2][1][0][1][11] += 8
        check_policies(runs)

    def test_different_relocations_cannot_count_as_the_same_algorithm(self):
        runs = choices(8, 41, False)
        runs[2][1][0][1][3] += 1
        with self.assertRaises(ValueError):
            check_policies(runs)
