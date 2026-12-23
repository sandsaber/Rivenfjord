"""Audit independent replay of scheduler scores, residency and trace coverage."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from scheduler_report import STEPS, check_trace, expected_path


class SchedulerReport(unittest.TestCase):
    def test_force_gpu_requires_one_upload_per_new_revision(self):
        rows = [dict(tick=i, revision=i//8, path="resident" if i%8 else "upload",
                     switched=0, queue_est_us=0, queue_us=0, viewport_us=5000, decision_us=2,
                     host_us=100, frame_us=10000) for i in range(STEPS)]
        check_trace(rows, "b")
        for field, value in (("path", "resident"), ("switched", 1), ("revision", 0), ("queue_est_us", 10)):
            with self.subTest(field=field), self.assertRaises(ValueError):
                bad = rows.copy()
                bad[8] = dict(rows[8], **{field: value})
                check_trace(bad, "b")

    def test_body_of_recent_frames_outweighs_a_fast_initial_upload(self):
        history = {"cpu": [dict(frame_us=20000, host_us=5000)]*4,
                   "upload": [dict(frame_us=10000, host_us=2000)],
                   "resident": [dict(frame_us=29000, host_us=10)]*4}
        self.assertEqual(expected_path(history, "upload", "upload", 15000, 0), "cpu")
        self.assertEqual(expected_path(history, "upload", "resident", 15000, 0), "cpu")
        history["resident"] = [dict(frame_us=18000, host_us=200)]*4
        self.assertEqual(expected_path(history, "cpu", "upload", 15000, 0), "upload")
        self.assertEqual(expected_path(history, "cpu", "resident", 15000, 16667), "cpu")
