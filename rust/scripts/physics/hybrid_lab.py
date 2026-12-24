"""Compare grid water and local volume-carrying spray at 60 Hz."""
import os

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.hybrid"
MODES = ("grid", "hybrid", "adaptive")
STEPS = 1200


def install(demo):
    configure_scene(demo, "res://tools/hybrid_lab.tscn")


def validate(data):
    require(data["steps"] == STEPS and not data["failed"] and not data["errors"]
            and data["trial"] in MODES and data["solver"] == "JoltPhysicsDirectSpaceState3D",
            "invalid scene, clock or grid step")
    cuts = [(51, 0), (105, 21), (150, 21), (195, 39), (240, 39), (285, 57), (320, 57), (370, 71)]
    require(data["events"] == [[36+30*i, "wall", n, holes] for i, (n, holes) in enumerate(cuts)],
            "different breach")
    require(len(data["times"]) == len(data["water_us"]) == STEPS and min(data["times"]) > 0
            and min(data["water_us"]) >= 0 and 0 < data["jam"] < data["failure"] < STEPS-66,
            "incomplete timings or jam did not break")
    rows = data["rows"]
    require(data["peak_error"] == 0 and [r[0] for r in rows] == [*range(0, STEPS, 6), STEPS-1],
            "lost water or samples")
    previous = [0]*3
    actions = [0, 0, 0]
    for t, count, store, spill, flying, emitted, landed, _, _, _, *changes in rows:
        if data["trial"] == "adaptive":
            require(len(changes) == 3 and all(a <= b for a, b in zip(actions, changes)),
                    "missing or decreasing adaptation counters")
            actions = changes
        else:
            require(not any(changes), "control changed particle detail")
        require(0 <= count <= data["peak"] <= data["budget"] <= 2048 and store >= 0, "budget exceeded")
        require(len(flying) == len(emitted) == len(landed) == 3 and min(flying+landed) >= 0
                and all(previous[k] <= emitted[k] == landed[k]+flying[k] for k in range(3)),
                "unbalanced source")
        require((store == 2110000000) == (t < 66) and (spill > 0) == (t >= 720),
                "premature debit or dry outlet")
        if data["trial"] == "grid":
            require(count == sum(emitted) == 0, "control emitted parcels")
        else:
            require(spill == emitted[1] and (count > 0) == (sum(flying) > 0), "invalid flight inventory")
            if 720 <= t < data["first_drop"]:
                require(landed[1] == 0 and flying[1] > 0, "premature waterfall return")
        previous = emitted
    if data["trial"] == "adaptive":
        require(min(actions[:2]) > 0, "inactive adaptation")
    if data["trial"] == "adaptive" or "particle_steps" in data:
        sampled = sum(r[1] for r in rows)
        fall = sum(r[1] for r in rows if 720 <= r[0] < 1110)
        require(len(rows[-1]) == 13 and fall <= data["fall_steps"] <= 390*data["peak"]
                and data["fall_steps"]+sampled-fall <= data["particle_steps"] <= STEPS*data["peak"],
                "invalid particle totals")
    if data["trial"] != "grid":
        require(740 < data["first_drop"] < 775 and min(landed) > 0 and flying[1] == 0
                and data["peak"] > 0, "dry source, delayed return or stuck waterfall")
    else:
        require(data["first_drop"] == -1 and data["peak"] == 0, "unexpected spray")
    return [data["peak_error"], data["peak"], data["first_drop"], data["failure"]]


if __name__ == "__main__":
    stride = 30 if "RV_HYBRID_SCOUT" in os.environ else 3
    gallery.suite(__doc__, MODES, 2*STEPS//stride, install, PACKAGE, ["--hybrid-lab"],
                  "Hybrid water", validate, timeout=420, configurable_port=True, render_all=True,
                  quit_after=None)
