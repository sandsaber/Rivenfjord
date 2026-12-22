"""Reconcile both devices and reject invalid dynamic fracture evidence."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zipfile

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from landing import TRIALS, validate


class Landing(unittest.TestCase):
    def setUp(self):
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/landing-93/traces.zip"
        with zipfile.ZipFile(archive) as source:
            self.data = {name.rsplit("/", 1)[0]: json.loads(source.read(name)) for name in source.namelist()}

    def test_device_runs_and_repeats(self):
        for mode in TRIALS:
            reference = validate(self.data["Mac/"+mode])
            for device in ("Mac", "A16", "repeat-Mac", "repeat-A16"):
                trial = self.data[device+"/"+mode]
                self.assertEqual(trial["trial"], mode)
                self.assertEqual(trial["film"], not device.startswith("repeat-"))
                self.assertEqual(trial["platform"], "macOS" if device.endswith("Mac") else "Android")
                self.assertEqual(validate(trial), reference)

    def test_one_support_and_duplicate_episode_are_rejected(self):
        data = self.data["Mac/hard"]
        hit = data["events"][0]
        hit["points"] = [8, 0]
        with self.assertRaisesRegex(ValueError, "missing bearing"):
            validate(data)
        data["events"].append(hit)
        with self.assertRaisesRegex(ValueError, "one landing"):
            validate(data)

    def test_rejects_double_work_and_incorrect_bond(self):
        data = self.data["A16/weak"]
        data["events"][0]["work_j"] *= 2
        with self.assertRaisesRegex(ValueError, "work mismatch"):
            validate(data)
        data["events"][0]["work_j"] /= 2
        data["events"][0]["failed"] = 1
        with self.assertRaisesRegex(ValueError, "wrong joint"):
            validate(data)

    def test_rejects_changed_topology_and_missing_material(self):
        data = self.data["Mac/brick"]
        data["restored"] = [0]
        with self.assertRaisesRegex(ValueError, "reload"):
            validate(data)
        data["restored_samples"] -= 1
        with self.assertRaisesRegex(ValueError, "ownership"):
            validate(data)
