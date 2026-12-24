import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from shift_lab import check_routes, compare


class MineReplay(unittest.TestCase):
    def setUp(self):
        self.data = {"probes": [[375, 72, True, True, 15], [378, 80, False, False, 16]],
                     "markers": {"378": "d"*64}}

    def test_partial_save_replays_only_uncommitted_inputs(self):
        check_routes(self.data, 369, 378)
        self.data["probes"].insert(0, [369, 72, False, False, 16])
        with self.assertRaises(ValueError):
            check_routes(self.data, 369, 378)

    def test_cart_cannot_cross_the_fallen_span(self):
        self.data["probes"][1][3] = True
        with self.assertRaises(ValueError):
            check_routes(self.data, 369, 378)

    def test_missing_world_marker(self):
        self.data["markers"].clear()
        with self.assertRaises(ValueError):
            check_routes(self.data, 369, 378)

    def test_mixed_world_is_rejected_even_when_future_ticks_match(self):
        ref = {"markers": {"378": "d"*64}, "live": [[1]]*1800}
        resume = {"markers": {}, "live": ref["live"][378:], "loaded_digest": "e"*64}
        with self.assertRaisesRegex(ValueError, "mixed commit"):
            compare({"resident": ref, "resume": resume})
