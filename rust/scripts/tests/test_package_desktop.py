"""Third-party notice regressions. These tests never run cargo or Godot."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch


script = Path(__file__).resolve().parents[1] / "package-desktop.py"


def load_script(name):
    spec = importlib.util.spec_from_file_location(name, script.with_name(name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


with patch.object(sys, "path", [str(script.parent), *sys.path]):
    desktop = load_script("package-desktop")


class DependencyNotices(unittest.TestCase):
    def prepare(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        root = Path(work.name)
        scalar = root / "voxel-core/src/generators/fast_noise2/scalar.rs"
        scalar.parent.mkdir(parents=True)
        scalar.write_text("MIT notice for FastNoise2\n//! docs\n", encoding="utf-8")
        return root

    def notices_for(self, root, tree, packages, members=()):
        for package in packages:
            package.setdefault("id", package["name"])
        responses = ["host: x86_64-unknown-linux-gnu\n", tree, json.dumps({"packages": packages, "workspace_members": members})]
        with (patch.object(desktop, "ROOT", root),
              patch.object(desktop.subprocess, "check_output", side_effect=responses)):
            return desktop.dependency_notices([])

    def test_workspace_crates_are_excluded_but_vendored_dependencies_remain(self):
        root = self.prepare()
        (root / "LICENSE").write_text("Vendor licence", encoding="utf-8")
        packages = [{"name": name, "version": "0.1.0", "source": None,
                     "manifest_path": str(root / "Cargo.toml")}
                    for name in ("riven-crowd", "voxel-third-party")]
        notices = self.notices_for(root, "riven-crowd v0.1.0\nvoxel-third-party v0.1.0",
                                   packages, ["riven-crowd"])
        self.assertNotIn("riven-crowd", notices)
        self.assertIn("Vendor licence", notices)

    def test_missing_license_field_renders_a_fallback_and_the_licence_text(self):
        root = self.prepare()
        plain = root / "vendor/plain"
        plain.mkdir(parents=True)
        (plain / "LICENSE").write_text("Plain licence text\n", encoding="utf-8")

        notices = self.notices_for(
            root, "plain-crate v1.2.3\n",
            [{"name": "plain-crate", "version": "1.2.3", "license": None,
              "manifest_path": str(plain / "Cargo.toml")}])

        self.assertTrue(notices.startswith("FastNoise2\nMIT notice"))
        self.assertIn("no license field", notices)
        self.assertIn("Plain licence text", notices)

    def test_an_undecodable_licence_file_exits_with_the_file_named(self):
        root = self.prepare()
        broken = root / "vendor/broken"
        broken.mkdir(parents=True)
        (broken / "LICENSE").write_bytes(b"latin-1 \xe9 byte")

        with self.assertRaises(SystemExit) as raised:
            self.notices_for(
                root, "broken-crate v0.1.0\n",
                [{"name": "broken-crate", "version": "0.1.0", "license": "MIT",
                  "manifest_path": str(broken / "Cargo.toml")}])

        self.assertIn("LICENSE", str(raised.exception))
        self.assertIn("broken-crate", str(raised.exception))


if __name__ == "__main__":
    unittest.main()
