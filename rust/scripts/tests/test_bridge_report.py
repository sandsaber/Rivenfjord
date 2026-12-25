"""Recompute E4 equilibrium and compare saved crossings from published tables."""
import csv
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from bridge_lab import TRIALS, validate


def rows(name):
    path = Path(__file__).resolve().parents[3]/"research/e4-bridge"/(name+".csv")
    with path.open() as source:
        return list(csv.DictReader(source))


class BridgeLoads(unittest.TestCase):
    def test_force_balance_pressure_and_handoff(self):
        geometry, trace, motion, runs = map(rows, ("geometry", "reactions", "motion", "runs"))
        self.assertCountEqual([(r["device"], r["trial"]) for r in runs],
                              [(dev, trial) for dev in ("Mac", "A16", "S26") for trial in TRIALS])
        for run in runs:
            trial = run["trial"]
            model = "intact" if trial == "intact" else "notched"
            parts = [r for r in geometry if r["trial"] == model]
            self.assertEqual([r["part"] for r in parts], ["left", "right", "span", "rails"])
            points = [[float(r[k]) for k in ("x_m", "z_m", attr)] for r in parts
                      for attr in ("area_m2", "mass_kg") if r[attr]]
            source = "notched" if trial == "reload" else trial
            steps = [[float(row[k]) for k in ("tick", "cart_x_m", "left_n", "right_n",
                                               "left_pa", "right_pa", "residual_nm")]
                     for row in trace if row["trial"] == source]
            drop = [0]*300 if trial in ("light", "intact") else [
                int(row[trial+"_mm"]) for row in motion if row["device"] == run["device"]]
            tick = int(run["failure_tick"])
            self.assertEqual(max(drop), int(run["peak_drop_mm"]))
            self.assertEqual(points[1][2], float(run["right_m2"]))
            self.assertEqual(max(s[5] for s in steps), float(run["peak_pa"]))
            failure, force, moment = validate(dict(trial=trial, seats=points[:2], loads=points[2:],
                steps=steps, drop=drop, pieces=18, released=tick, cargo_kg=float(run["kg"]),
                restored=trial == "reload", errors=[]))
            self.assertEqual(failure, 159 if trial in ("notched", "reload") else -1)
            self.assertAlmostEqual(force, float(run["force_error_n"]))
            self.assertAlmostEqual(moment, float(run["moment_error_nm"]))

    def test_same_version_matches_and_alternate_diverges_after_release(self):
        versions = rows("versions")
        self.assertEqual(len(versions), 300)
        self.assertEqual(next(int(r["tick"]) for r in versions if r["matched_mm"] != r["alternate_mm"]), 165)
        motion = rows("motion")
        for dev in ("Mac", "A16", "S26"):
            samples = [r for r in motion if r["device"] == dev]
            self.assertEqual([int(r["tick"]) for r in samples], list(range(300)))
            for row, version in zip(samples, versions):
                self.assertEqual(row["reload_mm"], row["notched_mm"])
                self.assertEqual(row["reload_mm"], version["matched_mm"])
