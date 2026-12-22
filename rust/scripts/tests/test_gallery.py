"""Recheck equilibrium and the material ledger from both devices."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zipfile

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from gallery import TRIALS, validate


class Gallery(unittest.TestCase):
    def setUp(self):
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/gallery-92/traces.zip"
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
                self.assertEqual(trial["failed_at"], reference["failed_at"])
                validate(trial)
                for actual, expected in zip(trial["stages"], reference["stages"]):
                    self.assertEqual(actual["ratios"], expected["ratios"])
                    self.assertEqual(actual["props_n"], expected["props_n"])

    def test_force_balance_alone_does_not_prove_moment_balance(self):
        trial = self.data["Mac/thin"]
        row = trial["stages"][0]
        row["props_n"][0] += 100
        row["root_n"] -= 100
        with self.assertRaisesRegex(ValueError, "moment imbalance"):
            validate(trial)

    def test_cargo_cannot_fall_early_or_lose_material(self):
        trial = self.data["A16/thin"]
        trial["heights"][10] -= .5
        with self.assertRaisesRegex(ValueError, "premature motion"):
            validate(trial)
        trial["accounted"] -= 1
        with self.assertRaisesRegex(ValueError, "missing fracture"):
            validate(trial)
