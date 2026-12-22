"""Verify the impact recording against server contacts and client receipts."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

RUST = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RUST / "scripts" / "physics"))
from graphics_movie import compare, impacts


class ImpactSession(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        with zipfile.ZipFile(RUST/"docs/benchmarks/impact-105/runs.zip") as archive:
            archive.extractall(self.root)

    def test_receipts_and_local_damage(self):
        report, _, frames = compare(self.root, impact=True)
        self.assertEqual(report, json.loads((self.root/"summary.json").read_text()))
        self.assertEqual(report["town"]["houses"],126)
        self.assertEqual([tick for _,tick,_ in frames[-1]], [780]*3)
        for run in [report["impact"], *report["trials"]]:
            self.assertLess(run["peak_hot"], 12)
            self.assertGreater(run["panels"], 0)
            self.assertEqual(run["final_active"], 0)

    def test_missing_client_panel_set(self):
        folder = self.root/"session"
        log = folder/"A16.log"
        log.write_text(log.read_text().replace("CASTLE BREAK", "DROPPED", 1))
        with self.assertRaisesRegex(ValueError, "different damaged lots"):
            impacts(folder)
