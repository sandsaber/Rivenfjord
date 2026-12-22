"""Excavate a boulder and breach a flooded cellar window on both devices."""
import math

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.probe96"
TRIALS = ("rock", "cellar")
FRAMES = 360
START = 81_600_000


def install(demo):
    configure_scene(demo, "res://tools/sluice.tscn")


def validate(data):
    mode = data["trial"]
    rock = mode == "rock"
    track = data["track"]
    require(mode in TRIALS and not data["errors"] and len(track) == FRAMES
            and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid run")
    require(data["saved"] == data["loaded"] == data["final"], "changed ownership on restore")
    for record in [*data["strikes"], data["final"]]:
        pieces = record["pieces"]
        require(record["wall"]+sum(n for _, n, _ in pieces) == record["total"] == data["initial"]
                and all(paint == (1 if rock else 6) and n > 0 and len(code) == 64 for paint, n, code in pieces),
                "material imbalance")
        kg = (1600 if rock else 2200)*(data["initial"]-record["wall"])*(.125 if rock else .0625)**3
        require(math.isclose(kg, record["mass"], rel_tol=1e-5), "mass mismatch")
    if rock:
        (zero, first), (side, middle), (release, last) = data["anchors"]
        require(zero == 0 and 36 <= side < 96 <= release < 152 and release == data["release"]
                and first > middle > last == 0, "missing anchors")
        require(data["bed_equal"] and data["final"]["wall"] == 0 and len(data["final"]["pieces"]) == 1
                and all(abs(y-7.15) < .001 for x, y, z in track[:release]) and
                0 < track[-1][1] < 5.15, "incorrect release")
        require(data["rays"] == [[20,"static"],[85,"static"],[220,"open"],[265,"open"]]
                and data["body_ray"] == "debris", "incorrect rock collision")
        return first, middle, release, track[-1][1]
    require(not data["weak"] and data["rays"] == [[30,"static","static"],[85,"open","static"],
            [155,"open","open"],[248,"open","open"]], "incorrect pane collision")
    high, low = data["strikes"]
    require(data["initial"] > high["wall"] > low["wall"] > 0 and low == data["final"]
            and len(low["pieces"]) > len(high["pieces"]) > 1, "incorrect glass split")
    require(data["checked_steps"] == FRAMES-206 and data["resume_ml"] == track[205][:2], "wrong checkpoint")
    before = 0
    for tick, (a, b, transfer, y, area) in enumerate(track):
        require(a+b == START and b-before == transfer >= 0 and a/32 >= b/24,
                "water imbalance")
        require((area > 0) == (tick >= 44) and (transfer > 0) == (tick >= 100), "false flow")
        before = b
    require(track[-1][3]-track[90][3] > .45 and track[-1][1] > 24_000_000, "crate failed to float")
    return len(low["pieces"]), before, track[-1][3]


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, FRAMES, install, PACKAGE, ["--sluice-audit"], "Rivenfjord 9.6", validate)
