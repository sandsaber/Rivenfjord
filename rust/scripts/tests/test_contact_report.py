"""Cross-check the published castle measurements without raw captures."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from contact_report import CUTS, DEVICES


def rows(name):
    path = Path(__file__).resolve().parents[3]/"research/e3-contacts"/(name+".csv")
    with path.open() as source:
        return list(csv.DictReader(source))


class CastleContacts(unittest.TestCase):
    def test_only_the_last_lost_contact_releases_the_roof(self):
        edits = rows("contacts")
        self.assertEqual(len(edits), 4)
        for i, edit in enumerate(edits):
            self.assertEqual(int(edit["frame"]), CUTS[i])
            self.assertEqual(edit["post"], f"RavenStave{i}")
            self.assertEqual(int(edit["active_links"]), 198-i)
            self.assertEqual(int(edit["remaining_samples"]), 54)
            self.assertEqual([edit["first_wave"], edit["second_wave"]],
                             ["RavenEaves", "RavenSpire"] if i == 3 else ["", ""])

    def test_same_drop_after_reloading_with_two_bearings(self):
        summary, motion = rows("comparisons"), rows("motion")
        self.assertEqual([s["device"] for s in summary], list(DEVICES))
        for run in summary:
            series = [r for r in motion if r["device"] == run["device"]]
            self.assertEqual([int(r["frame"]) for r in series], list(range(120)))
            self.assertEqual(int(run["samples"]), len(series))
            self.assertEqual((int(run["full_edges"]), int(run["staged_edges"])), (836, 8))
            for path in ("full_mm", "restore_mm"):
                first = next(int(r["frame"]) for r in series if int(r[path]))
                self.assertEqual(first, CUTS[-1]+1)
                self.assertEqual(first, int(run["first_motion"]))
            self.assertEqual(run["final_mm"], series[-1]["restore_mm"])
            self.assertGreater(int(run["final_mm"]), 2000)
            delta = max(abs(int(r["full_mm"])-int(r["restore_mm"])) for r in series)
            self.assertEqual(delta, int(run["max_delta_mm"]))
            self.assertLessEqual(delta, 1)
