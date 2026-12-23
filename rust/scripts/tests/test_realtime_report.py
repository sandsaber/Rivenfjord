"""Audit timing and admission independently of the Godot runner."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from realtime_report import choose, energy, feedback, timing


class RealtimeReport(unittest.TestCase):
    def test_matched_pacing_and_recovery(self):
        frames = [[(i*100000+2)//3, 4, 0, (i*100000+2)//3+500] for i in range(1,46)]
        self.assertEqual(timing(frames, False)[0], 1500500)
        with self.assertRaisesRegex(ValueError, "incorrect step"):
            timing(frames, True)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            timing(frames[:-1], False)
        stalled = [[100000,6,6,100100], [120000,6,2,120100], [133334,4,0,133834], *frames[4:]]
        self.assertEqual(timing(stalled, False)[-2:], (6,2))
        bad = deepcopy(stalled)
        bad[0][2] = 0
        with self.assertRaisesRegex(ValueError, "debt"):
            timing(bad, False)

    def test_feedback_and_pressure(self):
        cap = feedback(16384,16384,9000,0)
        self.assertEqual(choose(cap,8,0,32<<20,0)[:2], (32,131072))
        self.assertEqual(choose(cap,8,0,32<<20,1)[0],64)
        self.assertEqual(choose(cap,8,0,32<<20,2)[0],128)
        self.assertEqual(choose(cap,8,0,2<<20,0)[0],128)
        self.assertEqual(choose(cap,8,12567,32<<20,0)[0],128)
        self.assertIsNone(choose(cap,8,0,1<<20,0))
        self.assertEqual(feedback(cap,131072,10000,7),16384)
        self.assertEqual(feedback(16384,16384,40000,0),2048)

    def test_missing_gpu_step_cannot_pass_on_total_time_alone(self):
        values = [8,2,2,0,0,0,0,8,512,512]*180
        self.assertEqual(energy(values,8),[1,1,0])
        values[18] += 1
        with self.assertRaisesRegex(ValueError, "boundary"):
            energy(values,8)
