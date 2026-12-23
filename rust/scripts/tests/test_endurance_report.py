"""Check the telemetry source, switch forecast and revision protections."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from endurance_lab import android_reading
    from endurance_report import Forecast, audit_window


class Endurance(unittest.TestCase):
    def test_only_live_skin_temperatures_are_eligible(self):
        cache = "Thermal Status: 0\nTemperature{mValue=39.1, mType=3, mName=SKIN, mStatus=0}"
        self.assertEqual(android_reading(cache), (0, 0, -1, -1, 0))
        data = cache + "\nCurrent temperatures from HAL:\nTemperature{mValue=28.7, mType=3, mName=SKIN, mStatus=0}"
        self.assertEqual(android_reading(data+"\ntemperature: 259\nsaver=1"), (0, 1, 287, 259, 0))

    def test_directional_prediction_excludes_current_observation(self):
        f = Forecast()
        f.observe("cpu", 30, 0)
        f.observe("upload", 40, 1)
        f.observe("upload", 12, 0)
        self.assertEqual(f.observe("cpu", 130, 1), (30, 0, 100))
        self.assertEqual(f.observe("upload", 32, 1), (12, 0, 20))
        self.assertEqual(f.observe("cpu", 48, 1), (30, 100, 18))
        with self.assertRaisesRegex(ValueError, "forecast mismatch"):
            f.observe("upload", 50, 1, (12, 38))

    def test_cannot_skip_a_revision(self):
        w = dict(mode="c", start_ms=1, calibration=[["cpu", 5, 6, 0]]*30,
                 frames=[[125, 1, 0, 0, 5, 6, 16667, 1, 0, 0, 5, 0]])
        with self.assertRaisesRegex(ValueError, "skipped revision"):
            audit_window("Mac", 2, w, [[0]])

    def test_cannot_keep_a_new_revision(self):
        w = dict(mode="c", start_ms=1, calibration=[["cpu", 5, 6, 0]]*30,
                 frames=[[0, 0, 3, 0, 2, 4, 16667, 1, 0, 0, 0, 0]])
        with self.assertRaisesRegex(ValueError, "stale surface"):
            audit_window("Mac", 2, w, [[0]])
