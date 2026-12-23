"""Cross-bin contacts, draw publication, coverage and budget selection."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from debris_lab import oracle
    from debris_report import CASES, DEVICES, buffer_bytes, choose, replay


def oracle_result():
    state, draw = [], []
    for i in range(64):
        direction = -1 if i%2 == 0 else 1
        velocity = (0.3 if i < 32 else 1.0)*direction
        p = [.0137408*direction + velocity/120, .99931875, (i//2-16)/8]
        state.extend([*p, 0, velocity, -.08175, 0, 0])
        draw.extend([.032,0,0,p[0],0,.032,0,p[1],0,0,.032,p[2],0,0,0,1])
    return {"ticks":[64,32,16,0,0,0,0,64], "state":state, "draw":draw}


def sample(device, trial, spec):
    mm, width, sites, collide = spec
    n = 2*width**3*sites
    return dict(device=device, trial=trial, pitch_mm=mm, sites=sites, collide=int(collide),
                fragments=n, buffer_bytes=buffer_bytes(n), frames=180, fps=60,
                median_us=15000, p95_us=17000, p99_us=18000, worst_us=19000,
                peak_pairs=int(collide), impulse_pairs=int(collide), clipped=0, invalid=0,
                peak_moving=n, end_moving=1, peak_airborne=n, min_triangles=n*8, coverage=500)


class DebrisReport(unittest.TestCase):
    def test_approaching_and_separating_pairs(self):
        data = oracle_result()
        oracle(data)
        data["state"][4] = -1.0
        with self.assertRaisesRegex(ValueError, "impulse"):
            oracle(data)
        data = oracle_result()
        data["ticks"][4] = 256
        with self.assertRaisesRegex(ValueError, "accounting"):
            oracle(data)
        data = oracle_result()
        data["draw"][3] = 0
        with self.assertRaisesRegex(ValueError, "stale"):
            oracle(data)

    def test_pitch_preserves_source_volume_and_respects_budget(self):
        rows = [sample("Mac", k, s) for k in ("budget", "surge") for s in CASES[k]]
        self.assertEqual(len({r["fragments"] * r["pitch_mm"]**3 for r in rows}), 1)
        self.assertEqual(buffer_bytes(1048576), 155195008)
        self.assertEqual(choose(rows, 6, 0, 160, False)["pitch_mm"], 16)
        rows[-1]["p95_us"] = 40000
        self.assertEqual(choose(rows, 6, 0, 160, False)["pitch_mm"], 32)
        for args in [(6,0,8,False), (40,0,160,False), (6,6,160,False), (6,0,160,True)]:
            self.assertEqual(choose(rows,*args)["pitch_mm"], 64)
        self.assertIsNone(choose(rows, 6, 0, 1, False))

    def test_replay_never_accepts_missing_draws_or_silent_failures(self):
        rows = [sample(d, k, s) for d in DEVICES for k in CASES for s in CASES[k]
                if not (d == "A16" and k == "surge")]
        replay(rows, ["A16"])
        with self.assertRaisesRegex(ValueError, "incomplete"):
            replay(rows, [])
        with self.assertRaisesRegex(ValueError, "duplicate"):
            replay(rows+[rows[0]], ["A16"])
        rows[0]["clipped"] = 1
        with self.assertRaisesRegex(ValueError, "contact"):
            replay(rows, ["A16"])
        rows[0].update(clipped=0, coverage=0)
        with self.assertRaisesRegex(ValueError, "frame"):
            replay(rows, ["A16"])
