"""Cross-check demo documentation with its runnable scenes and benchmark inputs."""
import re
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    import rollin_chart

ROOT = Path(__file__).resolve().parents[3]
SITE = ROOT/"doc/source"


class DemoGuides(unittest.TestCase):
    def test_gallery_targets_and_scene_commands(self):
        gallery = SITE/"demos/index.md"
        text = gallery.read_text()
        cards = re.findall(r"^- \[!\[.*?\]\(([^)]+)\)\]\(([^)]+)\)", text, re.M)
        self.assertTrue(cards)
        listed = set()
        for image, link in cards:
            self.assertTrue((gallery.parent/image).is_file(), image)
            page = (gallery.parent/link).resolve()
            self.assertTrue(page.is_file(), link)
            self.assertNotIn(page, listed)
            listed.add(page)
        self.assertTrue(set(gallery.parent.glob("*.md")) - {gallery} <= listed)
        for page in [*listed, SITE/"mine.md", ROOT/"README.md", ROOT/"rust/demo/README.md"]:
            for scene in re.findall(r"res://([\w/-]+\.tscn)", page.read_text()):
                self.assertTrue((ROOT/"rust/demo"/scene).is_file(), (page, scene))

    def test_benchmark_charts_match_samples(self):
        for mobile in (False, True):
            name = "engine-defaults-mobile.svg" if mobile else "engine-defaults.svg"
            chart = SITE/"images/performance"/name
            self.assertEqual(chart.read_text(), rollin_chart.render(mobile=mobile))
