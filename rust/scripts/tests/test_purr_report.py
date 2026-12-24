import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from purr_lab import TICKS, CASES, METHODS, validate
    from purr_report import summarize


class PurrReport(unittest.TestCase):
    def test_isolated_cut_and_restoration(self):
        states = []
        for i, t in enumerate(TICKS):
            n = [0, 3, 9, 15, 17, 17, 15, 17, 15, 0][i]
            unique = [0, 3, 3, 3, 8, 8, 3, 8, 3, 0][i]
            counts = [4096 if not n else 2568]*5
            if i in (4, 5, 7):
                counts[2] = 2464 if i == 5 else 2144
            states.append([t, counts, n, unique, n*4096, unique*4096, unique*144, 0])
        film = dict(states=states, trial="adaptive", failed=False, film=True, groups=[])
        validate(film)
        states[5][1][0] = 2464
        with self.assertRaisesRegex(ValueError, "peer changed"):
            validate(film)

    def test_exclude_idle_and_sum_before_median(self):
        groups = []
        for i in range(12):
            rows = [[1+int(i < 4), 1], [1+int(4 <= i < 8), 1], [100, 100]]
            groups.append([[rows]*len(METHODS) for _ in CASES])
        summary = list(summarize(groups))
        self.assertEqual(summary[0][2:8], [3, 1, 1, 100, 0, 0])
        with self.assertRaisesRegex(ValueError, "twelve"):
            list(summarize(groups[:-1]))
