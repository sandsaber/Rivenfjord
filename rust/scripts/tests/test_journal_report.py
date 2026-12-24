import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[3]
with patch.object(sys, "path", [str(ROOT/"rust"/"scripts"/"physics"), *sys.path]):
    from journal_report import audit, summarize


def control():
    return dict(seed=73191, trial="baseline", saved_bytes=1008, film=True, groups=[],
                failed=False, solver="JoltPhysicsDirectSpaceState3D",
                late=False, reload=False, repair=False,
                events=[[0,384,1],[1,1,2],[2,36,3],[3,20,4],[4,0,4],[5,1,5]],
                checks=[[0,384,False],[1,384,False],[2,348,False],[3,328,True],
                        [3,328,True],[4,328,True],[5,329,False],[5,329,False]],
                trace=[[0,1,1],[0,1,1,True],[1,2,2],[1,2,2,True],[2,3,3],
                       [3,4,4],[3,4,4,True],[2,3,4,False],[4,4,4],[5,5,5],
                       [5,5,5,True],[5,5,5],[5,5,6,False],[4,4,6,False]])


class JournalReport(unittest.TestCase):
    def test_bad_publication_repair_or_occupancy(self):
        audit(control())
        for key in ("late", "reload", "repair", "failed"):
            with self.subTest(key=key), self.assertRaises(ValueError):
                audit(dict(control(), **{key: True}))
        for key, index, col in (("trace", 7, 3), ("checks", 4, 2), ("events", 4, 1)):
            data = control()
            data[key][index][col] = not data[key][index][col]
            with self.assertRaises(ValueError):
                audit(data)

    def test_rebuild_published_summary_from_groups(self):
        root = ROOT/"research"/"rd04-1-journal"
        with (root/"measurements.csv").open(newline="") as src:
            rows = list(csv.DictReader(src))
        with (root/"summary.csv").open(newline="") as src:
            stats = list(csv.DictReader(src))
        self.assertEqual({r["device"] for r in rows}, {r["device"] for r in stats})
        for row in stats:
            result = summarize(rows, row["device"])
            self.assertEqual(row, {k: str(v) for k, v in result.items()})
        with self.assertRaises(ValueError):
            summarize(rows[1:], rows[0]["device"])
