"""Compare debris transport through empty, reinforced and breakable catchers."""
import os

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.jam"
MODES = ("empty", "braced", "break")
STEPS = 1440


def install(demo):
    configure_scene(demo, "res://tools/jam_lab.tscn")


def validate(data):
    trial = data["trial"]
    require(data["steps"] == STEPS and trial in MODES and not data["failed"] and not data["errors"]
            and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid clock, solver or grid")
    cuts = [(51, 0), (105, 21), (150, 21), (195, 39), (240, 39), (285, 57), (320, 57), (370, 71)]
    require(data["events"] == [[36+30*i, "wall", n, holes] for i, (n, holes) in enumerate(cuts)],
            "unmatched inflow")
    rows = data["rows"]
    require([r[0] for r in rows] == [*range(0, STEPS, 6), STEPS-1], "incomplete sampling")
    require(len(data["times"]) == len(data["water_us"]) == STEPS and min(data["times"]) > 0
            and min(data["water_us"]) >= 0 and data["peak_error"] == 0, "timing or volume mismatch")
    require(data["limit"] == (90000 if trial == "braced" else 11900), "unexpected pin strength")
    for r in rows:
        require(0 <= r[1]+r[2] <= 8 and 0 <= r[3] <= 5 and min(r[4:6]) >= 0
                and 0 <= r[12] <= 2110000000, "invalid telemetry")
        require(bool(r[10]) == (data["failure"] >= 0 and r[0] >= data["failure"]+66),
                "release flag disagrees with threshold event")
    if trial == "empty":
        require(data["jam"] == data["failure"] == -1 and data["peak_n"] == 0
                and all(r[1] == 0 and r[3] == 5 for r in rows), "empty catcher jammed")
    else:
        require(data["jam"] > 0 and any(r[13] and r[1] >= 2 and r[3] < 3 for r in rows)
                and data["timber_travel"] > 2 and data["stone_travel"] > .35, "no moving jam")
        if trial == "braced":
            require(data["failure"] == -1 and 11900 < data["peak_n"] < data["limit"],
                    "reinforced control did not sustain the test load")
        else:
            require(data["jam"] < data["failure"] < data["crossing"] and data["contact"]
                    and data["prior_n"] <= data["limit"] < data["failure_n"] and data["head"] > 0,
                    "release without pressure and contact")
            require(data["jam_ids"] & data["ids"] and max(r[3] for r in rows if r[10]) > 3.,
                    "no trapped timber passed or channel stayed closed")
    return [data["jam"], data["failure"], data["peak_n"], data["ids"]]


if __name__ == "__main__":
    stride = 30 if "RV_JAM_SCOUT" in os.environ else 3
    gallery.suite(__doc__, MODES, 2*STEPS//stride, install, PACKAGE, ["--jam-lab"],
                  "Timber jam", validate, timeout=420, configurable_port=True, render_all=True,
                  quit_after=None)
