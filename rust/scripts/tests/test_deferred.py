"""Check recorded command order, recovery and material ownership on both devices."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zipfile

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from deferred import TRIALS, compare


class Deferred(unittest.TestCase):
    def setUp(self):
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/deferred-94/traces.zip"
        with zipfile.ZipFile(archive) as source:
            self.data = {device: {mode: json.loads(source.read(f"{device}/{mode}/trace.json"))
                                  for mode in TRIALS}
                         for device in ("Mac", "A16", "repeat-Mac", "repeat-A16")}

    def test_device_runs_and_repeats(self):
        reference = compare(self.data["Mac"])
        for device, records in self.data.items():
            for record in records.values():
                self.assertEqual(record["film"], not device.startswith("repeat-"))
                self.assertEqual(record["platform"], "macOS" if device.endswith("Mac") else "Android")
            self.assertEqual(compare(records), reference)

    def test_duplicate_replay(self):
        runs = self.data["A16"]
        runs["resume"]["receipts"].insert(0, runs["interrupt"]["receipts"][0])
        with self.assertRaisesRegex(ValueError, "repeated cut"):
            compare(runs)

    def test_wrong_owner_and_ignored_reordering(self):
        runs = self.data["Mac"]
        runs["resume"]["reloaded"]["parts"][0][0] = "B"
        with self.assertRaisesRegex(ValueError, "generation"):
            compare(runs)
        runs["reverse"]["ready"] = runs["ordered"]["ready"]
        with self.assertRaisesRegex(ValueError, "worker order"):
            compare(runs)

    def test_wrong_motion_or_material(self):
        runs = self.data["repeat-A16"]
        runs["resume"]["receipts"][0][2] += .125
        with self.assertRaisesRegex(ValueError, "position mismatch"):
            compare(runs)
        runs["interrupt"]["splits"][0]["ledger"]["counts"][0] += 1
        with self.assertRaisesRegex(ValueError, "material changed"):
            compare(runs)
