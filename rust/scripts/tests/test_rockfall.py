"""Invariants and counterexamples for the native and Godot physics probes."""
import copy
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    import jolt_repeat as native_replay
    import rockfall_report as audit


class Energy(unittest.TestCase):
    def test_gain_is_relative_to_running_minimum(self):
        rows = [[13.5, .6, 3, -3]]*20 + [[4.5, .6, 0, 3]]*40
        self.assertAlmostEqual(audit.passive(rows)["end_j"], 5.1)
        # Reheating after a loss still violates passivity below the initial energy.
        rows[50] = [4.5, .7, 0, 3]
        with self.assertRaisesRegex(ValueError, "violation"):
            audit.passive(rows)

    def test_momentum_and_nonfinite_record(self):
        for bad in ([4.5, .6, 0, 4], [4.5, float("nan"), 0, 3]):
            with self.assertRaises(ValueError):
                audit.passive([[13.5, .6, 3, -3]]*59 + [bad])

    def test_origin_offset_and_local_inertia(self):
        # A quarter turn around z takes local x to world y.
        body = dict(mass=2, center=[3, 0, 0], inertia=[5, 6, 7])
        state = dict(position=[0, 1, 0], rotation=[0, 0, 2**-.5, 2**-.5],
                     linear=[2, 0, 0], angular=[0, 3, 0])
        self.assertAlmostEqual(native_replay.mechanical(body, state), 2*9.8*4 + 4 + 5*9/2)

    def test_terrain_change_forbids_passive_verdict(self):
        with self.assertRaisesRegex(ValueError, "terrain"):
            native_replay.passive_castle(dict(terrain=[dict(tick=30)]), [])


class Repeatability(unittest.TestCase):
    def test_bit_difference_precedes_visible_motion(self):
        body = dict(key=dict(id=5, generation=2), position=[0, 0, 0], rotation=[0, 0, 0, 1],
                    linear=[0, 0, 0], angular=[0, 0, 0], sleeping=False)
        original = [[dict(copy.deepcopy(body), tick=t)] for t in range(3)]
        other = copy.deepcopy(original)
        self.assertIsNone(native_replay.compare(original, other)["first_difference"])
        other[1][0]["angular"][0] = 1e-8
        other[2][0]["position"][1] = .012
        result = native_replay.compare(original, other)
        self.assertEqual(result["first_difference"], [1, 5])
        self.assertEqual(result["first_cm_difference"], [2, 5])

    def test_contacts_group_by_shape_without_changing_primary(self):
        point = dict(target="roof", member="a", shape=4, closing_mps=1, normal_ns=5)
        result = audit.contact_summary(dict(after_frame=361, points=[
            point, dict(point, normal_ns=3), dict(point, shape=5, closing_mps=4),
            dict(point, member="b", closing_mps=None)]))
        self.assertEqual((result["groups"], result["fastest"], result["normal_ns"]), (3, 2, 8))
        self.assertEqual(result["closing_mps"], 1)

    def test_release_order_and_first_centimetre(self):
        a = dict(control=False, revision="abc", hits=[], passive=[],
                 releases=[[2, "a"], [2, "b"]], poses=[dict(frame=3, center=[0, 0, 0], source="spire")])
        b = copy.deepcopy(a)
        b["releases"].reverse()
        self.assertIsNone(audit.compare(a, b)["first_release_difference"])
        b["releases"][0][0] = 4
        b["poses"][0]["center"][0] = .01
        result = audit.compare(a, b)
        self.assertEqual(result["first_release_difference"], 2)
        self.assertEqual(result["first_cm_difference"], 3)


class ArchivedTraces(unittest.TestCase):
    def test_returning_spire_keeps_the_endpoint_failure(self):
        import json
        import zipfile
        archive = Path(__file__).resolve().parents[2]/"docs/benchmarks/physics-91/traces.zip"
        with zipfile.ZipFile(archive) as source:
            hit = json.loads(source.read("Mac-1-hit/trace.json"))
            control = json.loads(source.read("Mac-1-control/trace.json"))
        row = audit.analyze(hit)
        self.assertGreater(row["peak_m"], 2)
        self.assertLess(row["endpoint_m"], 1)
        self.assertEqual(row["failures"], ["final displacement under 1 m"])
        self.assertFalse(audit.analyze(control)["failures"])
        with self.assertRaisesRegex(ValueError, "different shot patterns"):
            audit.compare(hit, control)
        hit["poses"].pop(-2)
        with self.assertRaisesRegex(ValueError, "missing spire samples"):
            audit.analyze(hit)
