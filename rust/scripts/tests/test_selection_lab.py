import csv
import itertools
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from selection_lab import hindsight, predict


def fit():
    # Full = 40, local = 10 + 5 per 4096 flips. Each path has 2 ns error.
    return ([40, 0, 0, 0, 0, 0, 2, 5]+[10, 0, 5, 0, 0, 0, 2, 6])*4


class SelectionLab(unittest.TestCase):
    def test_published_basic_errors_use_fitted_coefficients(self):
        study = Path(__file__).resolve().parents[3]/"research"/"rd04-3-selection"
        with (study/"fit.csv").open() as stream:
            fits = {(r["device"], r["launch"]): [float(r[col]) for col in ("bias", "N", "K", "B")]
                    for r in csv.DictReader(stream)
                    if (r["model"], r["consumer"], r["path"]) == ("basic", "faces", "local")}
        self.assertEqual(len(fits), 6)
        errors = {}
        with (study/"steps.csv").open() as stream:
            for r in csv.DictReader(stream):
                key = tuple(r[k] for k in ("device", "launch", "order", "trace"))
                a, b, c, d = fits[key[:2]]
                pred = a+64*b+(c*int(r["flips"])+d*int(r["boundary"]))/4096
                errors.setdefault(key, []).append(abs(max(pred, 0)-int(r["local_surface_ns"])))
        self.assertEqual(len(errors), 108)
        with (study/"errors.csv").open() as stream:
            for device, launch, order, trace, basic, _, _ in list(csv.reader(stream))[1:]:
                values = errors.pop((device, launch, order, trace))
                self.assertEqual(round(sum(values)/len(values)), int(basic))
        self.assertFalse(errors)

    def test_strict_margin_and_idle(self):
        self.assertEqual(predict(fit(), [0, 4096*4, 0, 0, 0], 0), 0)
        self.assertEqual(predict(fit(), [0, 4096*3, 0, 0, 0], 0), 3)
        self.assertEqual(predict(fit(), [0, 0, 0, 0, 0], 1), 1)
        self.assertEqual(predict(fit(), [0, 4096*12, 0, 0, 0], 3), 0)

    def test_oracle_matches_exhaustive_search(self):
        pairs = [(9, 3, 2, 7), (0, 0, 0, 0), (12, 4, 2, 3), (1, 7, 8, 1), (2, 9, 11, 1)]
        rows = [[[0]*9+list(pair[offset:offset+2]) for pair in pairs] for offset in (0, 2)]
        path = hindsight(*rows, fit())

        def price(plan):
            current = total = 0
            for mode, costs in zip(plan, pairs):
                if not any(costs) and current != mode:
                    return float("inf")
                for c in range(2):
                    choice = (mode >> c) & 1
                    total += costs[choice*2+c]
                    if (mode ^ current) & (1 << c):
                        total += (5, 6)[choice]
                current = mode
            return total

        best = min(map(price, itertools.product(range(4), repeat=len(pairs))))
        self.assertEqual(price(path), best)
        self.assertEqual(path[0], path[1])
