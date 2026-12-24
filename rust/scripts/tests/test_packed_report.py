import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from packed_lab import TICKS, validate
    from packed_report import summary


class PackedReport(unittest.TestCase):
    def test_paired_savings_and_tie(self):
        self.assertEqual(summary([(10, 5), (10, 15), (30, 30)]), (10, 15, 0, 1))

    def test_passage_must_open_on_fourth_edit_and_close_on_reset(self):
        states = [[t, [6 if i != 1 else 8, 2], 4 <= i < 8] for i, t in enumerate(TICKS)]
        data = dict(trial="scalar", film=True, failed=False, solver="JoltPhysicsDirectSpaceState3D",
                    routes=[], cases=[], states=states)
        validate(data)
        for i in (3, 4, 8):
            with self.subTest(step=i), self.assertRaises(ValueError):
                bad = [row[:] for row in states]
                bad[i][2] = not bad[i][2]
                validate(dict(data, states=bad))

    def test_recompute_published_pairs(self):
        study = Path(__file__).resolve().parents[3]/"research"/"rd04-2b-packed"
        groups = {}
        with (study/"groups.csv").open() as stream:
            for device, case, metric, launch, group, a, b in list(csv.reader(stream))[1:]:
                runs = groups.setdefault((device, case, metric), {})
                self.assertNotIn((launch, group), runs)
                runs[launch, group] = (int(a), int(b))
        self.assertEqual(len(groups), 3 * (7*2 + 3))
        with (study/"summary.csv").open() as stream:
            for device, case, metric, _, *values in list(csv.reader(stream))[1:]:
                pairs = groups.pop((device, case, metric))
                self.assertEqual(len(pairs), 12)
                self.assertEqual(summary(list(pairs.values())), tuple(map(float, values)))
        self.assertFalse(groups)
