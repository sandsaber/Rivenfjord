"""Breach the mine lake with and without a Jolt cave-in."""
import os

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.flood"
MODES = ("clear", "rubble")
STEPS = 1560


def install(demo):
    configure_scene(demo, "res://tools/flood_lab.tscn")


def validate(data):
    require(data["trial"] in MODES and data["steps"] == STEPS and not data["failed"]
            and not data["errors"] and data["solver"] == "JoltPhysicsDirectSpaceState3D",
            "wrong scene, clock or solver")
    rubble = data["trial"] == "rubble"
    impacts = [[100, "post0", 0, 0, 0], [124, "post0", 0, 0, 0],
               [165, "post1", 0, 0, 0], [189, "post1", 0, 0, 25]] if rubble else []
    cuts = [(51, 0), (105, 21), (150, 21), (195, 39), (240, 39), (285, 57), (320, 57), (370, 71)]
    impacts.extend([337+36*i, "wall", cells, holes, 25 if rubble else 0]
                   for i, (cells, holes) in enumerate(cuts))
    require(data["events"] == impacts, "different impacts or opening profile")
    rows = data["rows"]
    require([r[0] for r in rows] == [*range(0, STEPS, 15), STEPS-1], "incomplete sampling")
    require(data["peak_error"] == 0, "mass balance failure")
    previous = 0
    for tick, lost, pores, over, free, bypass, behind, blocked, near, far in rows:
        require(previous <= lost <= 2110000000 and (lost > 0) == (tick >= 373), "early flow or invalid lake volume")
        require(behind == pores+over+free+bypass and 0 <= behind <= lost, "section imbalance")
        require(near >= 0 and far >= 0 and 0 <= blocked <= 10, "bad depth or obstruction")
        if not rubble:
            require(pores == over == blocked == 0, "phantom rubble")
        previous = lost
    require(373 < data["arrival"] < STEPS and far > .05 and bypass > 0, "missing downstream flow")
    if rubble:
        require(blocked > 0 and pores > 0 and any(r[2] > 0 and r[3] == 0 for r in rows),
                "no measured through-flow before overtopping")
    else:
        require(free > 0, "dry rail tunnel")
    require(len(data["times"]) == len(data["water_us"]) == STEPS
            and min(data["times"]) > 0 and min(data["water_us"]) >= 0, "incomplete timing")
    return rows[-1]


if __name__ == "__main__":
    stride = 39 if "RV_FLOOD_SCOUT" in os.environ else 3
    gallery.suite(__doc__, MODES, 2*STEPS//stride, install, PACKAGE, ["--flood-lab"],
                  "Lake breach", validate, timeout=420, configurable_port=True, render_all=True,
                  quit_after=None)
