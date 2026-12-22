"""Audit the measured rendering profiles separately from the captured video."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

RUST = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RUST / "scripts" / "physics"))
from graphics_movie import compare, graphics, measurements


class GraphicsSession(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        with zipfile.ZipFile(RUST/"docs/benchmarks/graphics-103/runs.zip") as archive:
            archive.extractall(self.root)

    def test_profiles_and_timing(self):
        report, _, frames = compare(self.root)
        self.assertEqual(report, json.loads((self.root/"summary.json").read_text()))
        self.assertEqual([tick for _,tick,_ in frames[-1]], [780,780,780])
        levels = report["graphics"]
        self.assertEqual([levels[n]["height"] for n in ("Mac","A16","S26")],[720,720,1080])
        self.assertTrue(levels["A16"]["room_culling"])
        before, after = (report["medians"][mode] for mode in ("before","after"))
        self.assertGreater(after["A16"]["fps"],before["A16"]["fps"])
        self.assertLess(after["A16"]["shadows"],before["A16"]["shadows"])

    def test_reject_capture_in_timing_sample(self):
        path = self.root/"before"/"frames.json"
        data = json.loads(path.read_text())
        data["record"] = True
        path.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "wrong timing run"):
            measurements(self.root)

    def test_reject_low_profile_in_ultra_slot(self):
        path = self.root/"session"/"S26.log"
        path.write_text((path.parent/"A16.log").read_text())
        with self.assertRaisesRegex(ValueError, "unexpected profile"):
            graphics(path.parent, "S26", True)
