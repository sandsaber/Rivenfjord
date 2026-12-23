"""The block study compares physical shapes as well as mesh output."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from block_report import Audit


class BlockAudit(unittest.TestCase):
    def setUp(self):
        self.audit = Audit()
        self.timed = dict(tick=124, fragments=["piece"], collision="geometry", blocks=[300, 6],
                          counts=[80, 6], ns=14000, collision_us=7, rebuild_us=210)
        self.film = dict(tick=124, fragments=["piece"], static_boxes=-1, body_boxes=[6],
                         body_blocks=[6], installed="installed")
        self.observe(self.timed)
        self.observe(self.film, "film")

    def observe(self, row, order="AB"):
        self.audit.observe("Mac", "tower", "after", order, 0, [row], [self.timed])

    def test_support_timer_is_inside_rebuild(self):
        self.assertEqual(self.audit.times["Mac", "tower", "after"], [[21]])
        self.assertEqual(self.audit.rows[0][-2:], [1, 6])

    def test_detect_mismatched_collider_data(self):
        for key, wrong in [("collision", "other"), ("blocks", [300, 5]), ("counts", [80, 4])]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.observe(dict(self.timed, **{key: wrong}))

    def test_check_actual_installation_and_static_fallback(self):
        for key, wrong in [("installed", "other"), ("body_blocks", [-1]),
                           ("body_boxes", [5]), ("static_boxes", 80)]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                self.observe(dict(self.film, **{key: wrong}), "film")
