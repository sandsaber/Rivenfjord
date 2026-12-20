"""Exercise the settings used for both Linux variants without building a ZIP."""
from pathlib import Path
import runpy
import sys
import unittest
from unittest.mock import patch


SCRIPTS = Path(__file__).resolve().parents[1]
with patch.object(sys, "path", [str(SCRIPTS), *sys.path]):
    physics_settings = runpy.run_path(str(SCRIPTS / "package-fjord.py"))["physics_settings"]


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
