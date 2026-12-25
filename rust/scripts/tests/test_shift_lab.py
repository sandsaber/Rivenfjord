import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from shift_lab import check_routes, compare
    from shift_prefetch import check_stream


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


class PrefetchReplay(unittest.TestCase):
    def setUp(self):
        self.trace = {"live": [], "markers": {}, "loaded": 44, "evicted": 38, "rebuilt": 68,
                      "prefetch": True, "frames": [[9, 63, 6, 2, 2, 2, 521, 730]],
                      "paging": [[9, 2, 1, 0, 130, 120, 10, 400, 1]]}

    def test_control_cannot_include_early_work(self):
        check_stream(self.trace, self.trace)
        self.trace["prefetch"] = False
        with self.assertRaisesRegex(ValueError, "control"):
            check_stream(self.trace, self.trace)

    def test_no_overclaim_or_unbounded_staging(self):
        for field, invalid in ((0, 12), (1, 3), (2, 2), (3, 1), (7, 530), (8, 3)):
            original = self.trace["paging"][0][field]
            self.trace["paging"][0][field] = invalid
            with self.assertRaisesRegex(ValueError, "budget"):
                check_stream(self.trace, self.trace)
            self.trace["paging"][0][field] = original

    def test_all_fallbacks_cannot_count_as_prefetch(self):
        self.trace["paging"][0][1] = 0
        with self.assertRaisesRegex(ValueError, "never used"):
            check_stream(self.trace, self.trace)
