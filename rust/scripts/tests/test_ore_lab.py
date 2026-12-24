"""Fixture failures that a visually plausible cave-in could hide."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

with patch.object(sys, "path", [str(Path(__file__).resolve().parents[1]/"physics"), *sys.path]):
    from ore_lab import validate
    from ore_report import summary


def fixture(trial="ore"):
    order = {"held": [], "ore": [0, 1], "reverse": [1, 0]}[trial]
    events = [[126+36*i, "rock", mined, gold, 0] for i, (mined, gold) in enumerate(
        [(39, 26), (76, 59), (139, 116), (181, 155), (186, 159), (219, 182), (277, 206)])]
    checks = [[t, 0, 0, 4.2, 18, False] for t in (0, 414, 540, 611, 620, 696, 839)]
    if order:
        for i, t in enumerate([444, 480, 576, 612]):
            events.append([t, f"post{order[i//2]}", 277, 206, 25 if i == 3 else 0])
        checks[-3:] = [[620, 0, .08, 4.1, 0, False], [696, 18, 3, .7, 0, True],
                       [839, 18, 3.2, .7, 0, True]]
    return dict(trial=trial, errors=[], solver="JoltPhysicsDirectSpaceState3D", steps=840,
                events=events, checks=checks, initial=1528, remaining=1322, broken=order,
                released=25 if order else 0, miss=True, cooldown=True, profile="low",
                scale=.75, platform="Android", times=[20000]*840, pick_us=[11770]*len(events))


class OreLab(unittest.TestCase):
    def test_control_and_both_orders(self):
        for trial in ["held", "ore", "reverse"]:
            row = summary("A16", trial, fixture(trial))
            self.assertEqual(row["fallen"], 0 if trial == "held" else 18)
            self.assertEqual((row["fps"], row["pick_ms"]), (50, 11.77))

    def test_stale_hit_and_double_credit(self):
        for key in ["miss", "cooldown", "remaining"]:
            with self.subTest(key=key), self.assertRaises(ValueError):
                validate(dict(fixture(), **{key: 0}))
        data = fixture()
        data["events"][2][3] += 1
        with self.assertRaises(ValueError):
            validate(data)

    def test_early_release_or_passing_through_floor(self):
        for index, field, value in [(3, 4, 0), (4, 2, 3), (6, 3, -1), (6, 1, 17), (6, 5, False)]:
            data = fixture()
            data["checks"][index][field] = value
            with self.subTest(index=index, field=field), self.assertRaises(ValueError):
                validate(data)
        with self.assertRaises(ValueError):
            validate(dict(fixture("reverse"), broken=[0, 1]))
