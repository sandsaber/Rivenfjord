"""Regression cases for the two local Jolt debris modes."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zipfile

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from debris_comparison import compare


class DebrisComparison(unittest.TestCase):
    def setUp(self):
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/debris-91b/traces.zip"
        with zipfile.ZipFile(archive) as source:
            self.data = {name.split("/")[0]: json.loads(source.read(name)) for name in source.namelist()
                         if name.startswith(("Mac-", "A16-", "first-", "repeat-"))}

    def test_device_recordings(self):
        results = compare(self.data)["trials"]
        for device in ("Mac", "A16"):
            base, split = (results[f"{device}-{key}"] for key in ("base", "split"))
            self.assertEqual((base["pieces"], split["pieces"]), (39, 20))
            self.assertGreater(split["chips"], base["chips"])
            self.assertLess(split["peak_hosts"], base["peak_hosts"])
        self.assertEqual(results["first-A16-base"]["late"][0]["missed_by"], 4)
        self.assertIn("final displacement under 1 m", results["Mac-base"]["failures"])

    def test_preserve_parent_and_structural_transfer(self):
        self.data["Mac-split"]["direct"][0]["retained"] += 1
        with self.assertRaisesRegex(ValueError, "material"):
            compare(self.data)
        self.data["Mac-split"]["direct"][0]["retained"] -= 1
        self.data["Mac-split"]["releases"][0][3] += 1
        with self.assertRaisesRegex(ValueError, "structural"):
            compare(self.data)

    def test_wrong_limit_and_missing_frames(self):
        trial = self.data["Mac-split"]
        trial["direct"][0]["pieces"] = 6
        with self.assertRaisesRegex(ValueError, "piece limit"):
            compare(self.data)
        trial["hosts"].pop()
        with self.assertRaisesRegex(ValueError, "host series"):
            compare(self.data)
