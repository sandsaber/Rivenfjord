import csv
from itertools import permutations
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from mine_updates import BLOCKED, EDITS, MASKS, ROUTES, dispatch, validate

STUDY = Path(__file__).resolve().parents[3]/"research"/"c1-mine"


def table(name):
    with (STUDY/(name+".csv")).open() as stream:
        return list(csv.reader(stream))[1:]


def example():
    return dict(trial="shared", solver="JoltPhysicsDirectSpaceState3D", failed=False, rss_kib=[],
                live=[[int(x) for x in row] for row in table("flow")],
                frames=[[t, EDITS.get(t, 0), MASKS.get(t, 0), bin(MASKS.get(t, 0)).count("1"),
                         0, 0, 1, 1] for t in range(2, 481, 2)],
                probes=[[t, loc, t not in BLOCKED, t not in BLOCKED, 1] for t, loc in ROUTES.items()],
                film=True, audit=[[int(t), a, b] for t, a, b in table("audit")])


class MineUpdates(unittest.TestCase):
    def test_published_outcomes_and_rejected_drift(self):
        validate(example())
        for field, index, col, bad in [("live", 320, 3, 3200), ("live", 400, 10, 0),
                                       ("frames", 11, 2, 4), ("probes", 9, 3, True)]:
            data = example()
            data[field][index][col] = bad
            with self.subTest(field=field, index=index), self.assertRaises(ValueError):
                validate(data)

    def test_dispatch_requires_all_orders_and_counts(self):
        cycles = [[[i, [[1, n*32] for n in EDITS.values()]] for i in order]
                  for order in permutations(range(3))]
        dispatch(cycles)
        with self.assertRaises(ValueError):
            dispatch(cycles[:-1]+cycles[:1])
        cycles[0][0][1][0][1] -= 1
        with self.assertRaises(ValueError):
            dispatch(cycles)

    def test_event_costs_sum_to_each_rendered_run(self):
        runs, events = table("runs"), table("events")
        self.assertEqual(len(runs), 9)
        for device, mode, _, rebuilt, size, work, publish, *_ in runs:
            rows = [r for r in events if r[:2] == [device, mode]]
            self.assertEqual(len(rows), 11)
            self.assertEqual(sum(int(r[5]) for r in rows), int(rebuilt))
            self.assertEqual(int(rebuilt)*18**3, int(size))
            self.assertEqual(sum(int(r[7]) for r in rows), int(publish))
            self.assertEqual(sum(int(r[8]) for r in rows), int(work))
