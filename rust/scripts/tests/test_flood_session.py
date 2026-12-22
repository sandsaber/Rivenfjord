"""Check both clients against the server and keep the original capture lag."""
import json
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

RUST = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RUST / "scripts" / "physics"))
from flood_movie import audit, timeline


class FloodSession(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        self.unpack("flood-10")

    def unpack(self, fixture):
        with zipfile.ZipFile(RUST / "docs/benchmarks" / fixture / "session.zip") as archive:
            for name in ("server.log", "Mac/times.csv", "A16/times.csv", "timing.json", "Mac.log", "A16.log"):
                archive.extract(name, self.folder)

    def test_three_breaches(self):
        self.unpack("breaches-101")
        report = json.loads((self.folder / "timing.json").read_text())
        verified, headers, captures = audit(self.folder)
        self.assertEqual(verified["jets"], [[267, 1], [375, 3], [477, 7], [555, 6]])
        self.assertEqual(headers[780], report["final"])
        self.assertEqual(headers[780]["ml"], 26_833_916)
        self.assertLess(headers[267]["flow_ml"], headers[375]["flow_ml"])
        self.assertLess(headers[375]["flow_ml"], headers[477]["flow_ml"])
        self.assertGreater(headers[555]["flow_ml"], headers[780]["flow_ml"])
        gaps = sorted(abs(a[1]-b[1]) for a, b in timeline(captures))
        self.assertEqual([gaps[len(gaps)//2], gaps[(95*len(gaps)-1)//100], gaps[-1]],
                         report["gap_ticks"])

    def test_late_jet_is_detected(self):
        self.unpack("breaches-101")
        path = self.folder / "A16.log"
        path.write_text(path.read_text().replace("JETS tick=555", "JETS tick=558"))
        with self.assertRaisesRegex(ValueError, "jets out of sync"):
            audit(self.folder)

    def test_paired_recording(self):
        report = json.loads((self.folder / "timing.json").read_text())
        verified, headers, captures = audit(self.folder)
        self.assertEqual(verified["pairs"], 261)
        self.assertEqual(headers[780], report["final"])
        self.assertEqual(headers[414]["ml"], 0)
        self.assertEqual(headers[417]["opened"], 415)
        self.assertEqual(headers[780]["ml"], 30602134)
        gaps = sorted(abs(a[1]-b[1]) for a, b in timeline(captures))
        self.assertEqual(len(gaps), report["samples"])
        self.assertEqual([gaps[len(gaps)//2], gaps[(95*len(gaps)-1)//100], gaps[-1]],
                         report["gap_ticks"])
        self.assertGreater(max(gaps), 0)

    def test_missing_breach_sample(self):
        path = self.folder / "server.log"
        path.write_text(path.read_text().replace("FLOOD tick=417 ", "MISSING tick=417 "))
        with self.assertRaisesRegex(ValueError, "missing header"):
            audit(self.folder)
