"""Verify the three live clients with and without image capture."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

RUST = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RUST / "scripts" / "physics"))
from drift_movie import NAMES, audit, recording


class DriftSession(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        with zipfile.ZipFile(RUST / "docs/benchmarks/drift-102/runs.zip") as archive:
            archive.extractall(self.root)

    def test_recorded_release(self):
        path = self.root / "session"
        report, rows, frames = recording(path)
        self.assertEqual(report, json.loads((path/"timing.json").read_text()))
        self.assertEqual([tick for _, tick, _ in frames[-1]], [780]*3)
        self.assertEqual(report["release"], 440)
        self.assertEqual(rows[438]["poses"][3:], rows[0]["poses"][3:])
        self.assertLess(rows[480]["poses"][3][1], rows[441]["poses"][3][1])
        self.assertGreater(rows[780]["poses"][3][1], rows[540]["poses"][3][1])
        self.assertLess(rows[780]["poses"][4][1], .3)
        self.assertGreater(rows[780]["depth"], rows[780]["ml"]/24e6)

    def test_uncaptured_run(self):
        path = self.root / "bench"
        report, _ = audit(path)
        summary = json.loads((path/"frames.json").read_text())
        self.assertFalse(summary["record"])
        self.assertEqual(report["final_crc32c"],summary["receipts"]["final_crc32c"])
        for name in NAMES:
            row = summary[name+"_perf"]
            self.assertAlmostEqual(row["frames"]*1000/row["elapsed_ms"], row["fps"], delta=.1)
            self.assertEqual(summary[name],summary["Mac"])

    def test_missing_third_receipt(self):
        path = self.root / "session"
        server = path/"server.log"
        server.write_text(server.read_text().replace('name="S26" tick=480 hash=', 'name="lost" tick=480 hash='))
        with self.assertRaisesRegex(ValueError, "S26 incomplete"):
            recording(path)
