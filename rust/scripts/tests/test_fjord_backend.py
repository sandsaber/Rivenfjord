"""Exercise the settings used for the supported desktop builds without building a ZIP."""
from pathlib import Path
import json
import runpy
from types import SimpleNamespace
import sys
import unittest
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parents[1]
with patch.object(sys, "path", [str(SCRIPTS), *sys.path]):
    checker = runpy.run_path(str(SCRIPTS / "check-castle-package.py"))
    package = runpy.run_path(str(SCRIPTS / "package-fjord.py"))
    physics_settings = package["physics_settings"]
    host_package = package["host_package"]


class PhysicsSettings(unittest.TestCase):
    def test_jolt_default_and_comparison_share_solver_settings(self):
        source = (SCRIPTS.parent / "demo/project.godot").read_bytes()
        self.assertIn(b'3d/physics_engine="Jolt Physics"', source)
        self.assertEqual(physics_settings(source, True), source)
        comparison = physics_settings(source, False)
        self.assertIn(b'3d/physics_engine="GodotPhysics3D"', comparison)
        self.assertEqual(comparison.replace(b"GodotPhysics3D", b"Jolt Physics"), source)

    def test_ambiguous_selector_is_rejected(self):
        for source in (b"[physics]", b'[physics]\n3d/physics_engine="Jolt Physics"\n3d/physics_engine="DEFAULT"'):
            with self.assertRaises(SystemExit):
                physics_settings(source, False)

    def test_native_package_matches_launcher_and_descriptor(self):
        descriptor = (SCRIPTS.parent / "demo/voxel.gdextension").read_text()
        launcher = (SCRIPTS.parent / "demo/start.sh").read_text()
        for system, arch, label, lib in (
            ("Darwin", "arm64", "macos-arm64", "libvoxel_gdext.dylib"),
            ("Darwin", "x86_64", "macos-x86_64", "libvoxel_gdext.dylib"),
            ("Linux", "aarch64", "linux-aarch64", "libvoxel_gdext.so"),
            ("Linux", "x86_64", "linux-x86_64", "libvoxel_gdext.so"),
        ):
            self.assertEqual(host_package(system, arch), (label, lib))
            self.assertIn("res://bin/" + lib, descriptor)
            self.assertIn("library=" + lib, launcher)
        with self.assertRaises(SystemExit):
            host_package("Windows", "arm64")


class PackageReport(unittest.TestCase):
    def test_require_one_matching_report(self):
        args = SimpleNamespace(backend="jolt", revision="abc")
        data = {"physics_backend": checker["BACKENDS"]["jolt"], "binary_revision": "abc"}
        line = "MOTION_JSON " + json.dumps(data) + "\n"

        def parse(text):
            return checker["read_report"](SimpleNamespace(stdout=text), "MOTION_JSON", "single", args)

        self.assertEqual(parse("startup\n" + line), data)
        for text in ("", line * 2, line.replace("abc", "def"), line.replace("Jolt", "Godot")):
            with self.assertRaises(ValueError):
                parse(text)

    def test_pass_marker_cannot_mask_an_error(self):
        marker = "CASTLE MOTION PASS"
        for code, suffix in ((1, ""), (0, "SCRIPT ERROR: failed"), (0, "panicked at src/lib.rs")):
            result = SimpleNamespace(returncode=code, stdout=marker + "\n" + suffix)
            self.assertFalse(checker["passed"](result, marker))
