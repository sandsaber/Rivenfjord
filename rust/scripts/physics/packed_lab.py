"""Check greedy cube meshing, collider publication and the rail opening."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.packedlab"
MODES = ("scalar", "packed")
CASES = ("solid16", "solid32", "solid64", "flat", "checker", "shards", "vault")
TICKS = (0, 60, 117, 138, 159, 180, 201, 222, 393)
STEPS = 444


def install(demo):
    configure_scene(demo, "res://tools/packed_lab.tscn")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES
            and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid packed replay")
    states = data["states"]
    require(len(states) == len(TICKS) and all(t == TICKS[i] and len(counts) == 2 and min(counts) > 0
            and clear == (4 <= i < 8) for i, (t, counts, clear) in enumerate(states)), "wrong clearance or surfaces")
    require(states[0][1] == states[-1][1] and states[1][1][0] > states[0][1][0], "reveal or reset failed")
    if data["film"]:
        require(not data["cases"] and not data["routes"], "recording in timed session")
    else:
        require([row[0] for row in data["cases"]] == list(CASES), "missing fixtures")
        for i, (_, counts, groups) in enumerate(data["cases"]):
            if i < 5:
                require(counts == [[6], [6], [6], [14], [49]][i], "different quads")
            else:
                require(len(counts) == 2 and min(counts) > 0, "missing glass")
            require(len(groups) == 6 and all(len(g) == 2 and all(len(r) == 2 and min(r) > 0 for r in g)
                                             for g in groups), "invalid case timing")
        require(len(data["routes"]) == 6 and all(len(g) == 2 for g in data["routes"]), "missing routes")
        for group in data["routes"]:
            for busy, clear, total, intervals in group:
                require(0 < busy <= total and 0 < clear <= total and len(intervals) == 7
                        and min(intervals) > 0, "bad route timer")
    return [data["trial"], len(data["routes"]), [r[1] for r in states]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--packed-lab"],
                  "Packed wall", validate, timeout=240, configurable_port=True, render_all=True,
                  quit_after=5000)
