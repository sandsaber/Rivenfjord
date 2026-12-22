"""Cross-check the five towers against the pre-change RVT1 inventory."""
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
import zipfile

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from tower_storage import TRIALS, compare, validate


class TowerStorage(unittest.TestCase):
    def setUp(self):
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/towers-95/traces.zip"
        with zipfile.ZipFile(archive) as source:
            self.inventory = json.loads(source.read("inventory.json"))
            self.runs = {device: [json.loads(source.read(f"{device}/{mode}/trace.json")) for mode in TRIALS]
                         for device in ("Mac", "A16", "repeat-Mac", "repeat-A16")}

    def test_inventory_and_allocation_totals(self):
        templates = self.inventory["templates"]
        self.assertEqual(self.inventory["distinct_pages"], sum(row["pages"] for row in templates.values()))
        dense = ids = blocks = 0
        for row in templates.values():
            amount = row["bytes"]
            indices = 2*((amount+15)//16)
            payload = row["blocks"]*16
            if amount >= 4096 and indices+payload <= amount*7/8:
                ids += indices
                blocks += payload
            else:
                dense += amount
        for device, runs in self.runs.items():
            compare(*runs)
            for record in runs:
                self.assertEqual(record["film"], not device.startswith("repeat-"))
                self.assertEqual(record["platform"], "macOS" if device.endswith("Mac") else "Android")
                self.assertEqual({part[2] for part in record["parts"].values()}, set(templates))
                self.assertEqual(record["stages"], self.runs["Mac"][int(record["trial"] == "shared")]["stages"])
            live = runs[1]["stages"][0]["live"]
            self.assertEqual((live["dense_bytes"], live["index_bytes"], live["block_bytes"]), (dense, ids, blocks))

    def test_missing_index_and_double_counted_snapshot(self):
        data = self.runs["Mac"][1]
        data["stages"][0]["live"]["index_bytes"] = 0
        with self.assertRaisesRegex(ValueError, "missing dictionary"):
            validate(data)
        data = self.runs["A16"][1]
        data["stages"][1]["held"]["edit_bytes"] *= 2
        with self.assertRaisesRegex(ValueError, "page sharing"):
            validate(data)

    def test_wrong_owner_and_mutated_snapshot(self):
        data = self.runs["repeat-A16"][1]
        data["stages"][2]["changed_sources"].append("Salt")
        with self.assertRaisesRegex(ValueError, "ownership"):
            validate(data)
        data["stages"][2]["changed_sources"].clear()
        data["stages"][2]["previous"] = data["stages"][2]["delta"]
        with self.assertRaisesRegex(ValueError, "snapshot mismatch"):
            validate(data)
