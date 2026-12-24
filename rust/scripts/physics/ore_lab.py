"""Test a mined vein with intact and severed supports under Jolt."""
import os

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.ore"
TRIALS = ("held", "ore", "reverse")
MODES = ("legacy", "paired", *TRIALS)
TICKS = 840


def install(demo):
    configure_scene(demo, "res://tools/ore_lab.tscn")


def validate(data):
    trial = data["trial"]
    require(not data["errors"] and trial in MODES and data["steps"] == TICKS
            and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid physics run")
    require(data["miss"] and data["cooldown"], "out-of-range or duplicate hit")
    order = {"held": [], "reverse": [1, 0]}.get(trial, [0, 1])
    require(data["broken"] == order, "unexpected support order")
    cuts = [(39, 26), (76, 59), (139, 116), (181, 155), (186, 159), (219, 182), (277, 206)]
    expected = [[126+36*i, "rock", mined, gold, 0] for i, (mined, gold) in enumerate(cuts)]
    if order:
        for i, tick in enumerate((444, 480, 576, 612)):
            expected.append([tick, f"post{order[i//2]}", 277, 206, 25 if tick == 612 else 0])
    require(data["events"] == expected, "different hit, inventory or premature collapse")
    require(data["initial"] == 1528 and data["remaining"]+206 == data["initial"], "gold mismatch")
    require(data["released"] == (25 if order else 0), "wrong number of released bodies")
    checks = data["checks"]
    require([row[0] for row in checks] == [0, 414, 540, 611, 620, 696, 839], "missing samples")
    for tick, moved, drop, floor, frozen, blocked in checks:
        require(floor > 0, "rock fell through the floor")
        if not order or tick < 612:
            require(moved == 0 and abs(drop) < .001 and frozen == 18 and not blocked,
                    "supported roof moved or path obstructed")
        elif tick == 620:
            require(0 < drop < .25 and frozen == 0, "roof did not start falling under gravity")
        elif tick == 839:
            require(moved == 18 and 2 < drop < 4.3 and frozen == 0 and blocked, "missing rubble")
    require(len(data["times"]) == TICKS and len(data["pick_us"]) == len(expected)
            and all(isinstance(t, int) and t > 0 for t in data["times"]+data["pick_us"]),
            "invalid frame or hit timings")
    if "journal" in data:
        require(data["journal"] == [7, 277], "ore journal lost edits or duplicated removals")
    return checks[-1]


if __name__ == "__main__":
    stride = 30 if "RV_ORE_SCOUT" in os.environ else 3
    options = ["--ore-lab"]
    if os.environ.get("RV_EDIT_JOURNAL") == "1":
        options.append("--edit-journal")
    gallery.suite(__doc__, MODES, 2*TICKS//stride, install, PACKAGE, options,
                  "Ore and roof supports", validate, timeout=420, configurable_port=True,
                  render_all=True, quit_after=None)
