"""Verify the recorded rock handoff and every water transfer on both devices."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zipfile

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from sluice import TRIALS, validate


class Sluice(unittest.TestCase):
    def setUp(self):
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/sluice-96/traces.zip"
        with zipfile.ZipFile(archive) as source:
            self.data = {name.rsplit("/", 1)[0]: json.loads(source.read(name)) for name in source.namelist()}

    def test_device_runs_and_repeats(self):
        for mode in TRIALS:
            reference = self.data["Mac/"+mode]
            for device in ("Mac", "A16", "repeat-Mac", "repeat-A16"):
                trial = self.data[device+"/"+mode]
                self.assertEqual(trial["trial"], mode)
                self.assertEqual(trial["film"], not device.startswith("repeat-"))
                self.assertEqual(trial["platform"], "macOS" if device.endswith("Mac") else "Android")
                validate(trial)
                self.assertEqual(trial["final"], reference["final"])
                if mode == "rock":
                    self.assertEqual(trial["anchors"], reference["anchors"])
                else:
                    self.assertEqual(trial["track"], reference["track"])

    def test_early_detachment_and_stale_collision(self):
        data = self.data["A16/rock"]
        data["anchors"][1][1] = 0
        with self.assertRaisesRegex(ValueError, "missing anchors"):
            validate(data)
        data = self.data["Mac/rock"]
        data["rays"][-1][1] = "static"
        with self.assertRaisesRegex(ValueError, "rock collision"):
            validate(data)

    def test_dry_hole_and_lost_water(self):
        data = self.data["Mac/cellar"]
        row = data["track"][60]
        row[0] -= 1
        row[1] += 1
        row[2] += 1
        with self.assertRaisesRegex(ValueError, "false flow"):
            validate(data)
        data = self.data["A16/cellar"]
        data["track"][-1][0] -= 1
        with self.assertRaisesRegex(ValueError, "water imbalance"):
            validate(data)

    def test_wrong_owner_and_reset_during_reload(self):
        data = self.data["repeat-Mac/cellar"]
        data["strikes"][0]["pieces"][0][0] = 1
        with self.assertRaisesRegex(ValueError, "material imbalance"):
            validate(data)
        data = self.data["repeat-A16/cellar"]
        data["resume_ml"].reverse()
        with self.assertRaisesRegex(ValueError, "wrong checkpoint"):
            validate(data)
