import csv
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from haul_report import MODES, compare, validate


def replay(mode):
    rows = []
    gated = mode in ("gate", "lamp", "shadow", "collapse")
    collapse = mode == "collapse"
    wagon = mode not in ("empty", "pose", "walk")
    for t in range(1, 601):
        band = sum(t >= crossing for crossing in (83, 340, 500))
        z = min(33900, 15900+40*t)
        if gated and t >= 159:
            z = min(33900, 22250+40*max(0, t-250))
        if collapse:
            z = min(z, 30000)
        hit = 8 if gated and 159 <= t <= 250 else 4 if collapse and t >= 444 else 0
        cut = int(collapse and t in (350, 388))
        rows.append([t, z-1850 if mode != "empty" else 0, z if wagon else 0, True, hit,
                     252 << (2*band), 6+2*band, 2*band, 0, 5, 10, cut, 20, 200, t])
    return {"trial": mode, "failed": False, "solver": "JoltPhysicsDirectSpaceState3D",
            "rows": rows, "clearance": [[342, 1], [470, 1/3 if collapse else 1]] if wagon else []}


class HaulRoad(unittest.TestCase):
    def test_published_runs_and_events(self):
        study = Path(__file__).resolve().parents[3]/"research"/"mine-haul"
        with (study/"runs.csv").open() as stream:
            runs = list(csv.DictReader(stream))
        with (study/"events.csv").open() as stream:
            events = list(csv.DictReader(stream))
        devices = ("Mac", "A16", "S26")
        self.assertEqual([(r["device"], r["mode"]) for r in runs],
                         [(device, m) for device in devices for m in MODES])
        for r in runs:
            mode = r["mode"]
            rows = replay(mode)["rows"]
            self.assertEqual([int(r["miner_end_mm"]), int(r["cart_end_mm"])], rows[-1][1:3])
            self.assertEqual(int(r["gate_ticks"]), sum(x[4] == 8 for x in rows))
            self.assertEqual(int(r["roof_ticks"]), sum(x[4] == 4 for x in rows))
            self.assertLessEqual(float(r["interval_median_us"]), int(r["interval_p95_us"]))
            self.assertLessEqual(int(r["interval_p95_us"]), int(r["interval_max_us"]))
            expected = [83, 340, 500]
            if mode in ("gate", "lamp", "shadow", "collapse"):
                expected.extend([159, 251])
            if mode == "collapse":
                expected.extend([350, 388, 444])
            ticks = [int(e["tick"]) for e in events if e["mode"] == mode and e["device"] == r["device"]]
            self.assertEqual(ticks, sorted(expected))

    def test_controls_share_paths(self):
        runs = {mode: replay(mode) for mode in MODES}
        for data in runs.values():
            validate(data)
        paths = {m: data["rows"] for m, data in runs.items()}
        compare(paths)
        paths["walk"][90][1] += 1
        with self.assertRaisesRegex(ValueError, "diverged"):
            compare(paths)

    def test_reject_false_stop_and_lost_contact(self):
        for tick, column, value in [(83, 3, False), (340, 5, 252), (159, 4, 0),
                                    (388, 11, 0), (444, 4, 8), (500, 2, 30030)]:
            data = replay("collapse")
            data["rows"][tick-1][column] = value
            with self.subTest(tick=tick), self.assertRaises(ValueError):
                validate(data)

    def test_stop_requires_a_blocked_sweep(self):
        data = replay("collapse")
        data["clearance"][1][1] = 1
        with self.assertRaisesRegex(ValueError, "clearance"):
            validate(data)
