import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from present_report import statistics, surface_times, trace_waits


class Presentation(unittest.TestCase):
    def setUp(self):
        self.data = {"origin": 1000, "monotonic": 2000, "boot": 3000,
                     "marks": [1000, 2_001_000, 10_001_000]}

    def test_surface_overlap_and_invalid_fences(self):
        row = [9, 6_000_000, 5_000_000]
        self.data["surface"] = [
            [11_111_111, [[0, 0, 0], [1, 2**63-1, 2], row]],
            [11_111_111, [row, [0, 17_111_111, 0]]],
        ]
        times, period = surface_times(self.data)
        self.assertEqual(len(times), 2)
        self.assertEqual(times[0], (5000, 1000))
        self.assertIsNone(times[1][1])
        self.assertAlmostEqual(period, 11111.111)

    def test_ring_loss_during_measurement_is_fatal(self):
        self.data["surface"] = [[10_000_000, [[0, t, t]]] for t in (8_000_000, 21_000_000)]
        with self.assertRaisesRegex(ValueError, "lost"):
            surface_times(self.data)

    def test_presentation_rate_uses_intervals_even_with_more_draws(self):
        self.data["frames"] = [[0, t, 3, 0, 20, 8800] for t in range(0, 10_000_000, 10000)]
        samples = [(t, 1200) for t in range(0, 10_000_000, 20000)]
        stats, intervals, _ = statistics(self.data, samples, 10000, "walk")
        self.assertEqual(stats[2], 50)
        self.assertEqual(stats[7], len(intervals))
        self.assertGreater(stats[9], stats[1])
        with self.assertRaisesRegex(ValueError, "not covered"):
            statistics(self.data, samples[:200], 10000, "walk")

    def test_gpu_wait_must_be_on_a_distinct_thread(self):
        trace = "utid,kind,us,wait_us\n"+"1,AcquireNextImageKHR,200,0\n"*120
        trace += "1,swappy_present,18000,14000\n1,gpu_completion,12000,0\n"
        with patch("present_report.subprocess.check_output", return_value=trace):
            with self.assertRaisesRegex(ValueError, "attribution"):
                trace_waits("trace_processor_shell", "local", self.data)
