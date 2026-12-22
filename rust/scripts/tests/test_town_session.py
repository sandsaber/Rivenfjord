"""Audit city coverage and timing independently of the movie encoder."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

RUST = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RUST / "scripts" / "physics"))
from graphics_movie import NAMES, check_town, compare


class TownSession(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        with zipfile.ZipFile(RUST/"docs/benchmarks/town-104/runs.zip") as archive:
            archive.extractall(self.root)
        self.summary = json.loads((self.root/"summary.json").read_text())

    def test_shared_city(self):
        report, _, frames = compare(self.root, town=True)
        self.assertEqual(self.summary, report)
        self.assertEqual(report["town"]["houses"], sum(report["town"]["districts"].values()))
        self.assertEqual([tick for _,tick,_ in frames[-1]], [780]*len(NAMES))
        full, optimized = (report["medians"][mode]["A16"] for mode in ("full","auto"))
        self.assertLess(optimized["primitives"], full["primitives"])
        self.assertLess(optimized["draws"], full["draws"])

    def test_different_layout_is_not_an_optimization(self):
        folder = self.root/"auto1"
        meta = json.loads((folder/"frames.json").read_text())
        layout = dict(self.summary["town"], layout=0)
        with self.assertRaisesRegex(ValueError, "layout mismatch"):
            check_town(meta, (folder/"A16.log").read_text(), "A16", "auto", layout)

    def test_reject_captured_timing_sample(self):
        path = self.root/"bare1"/"frames.json"
        data = json.loads(path.read_text())
        data["record"] = True
        path.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "wrong timing run"):
            compare(self.root, town=True)
