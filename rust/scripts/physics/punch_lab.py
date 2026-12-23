"""Run tight, inset and deferred punch trials in separate Jolt processes."""
import gallery
from rockfall import configure_scene
from rockfall_report import require
from slice_lab import CUTS

PACKAGE = "org.rivenfjord.punchlab"
TRIALS = ("tight", "clearance", "deferred")


def install(demo):
    configure_scene(demo, "res://tools/punch_lab.tscn")


def validate(data, trials=TRIALS):
    require(not data["errors"] and data["trial"] in trials, "bad punch run")
    require(data["solver"] == "JoltPhysicsDirectSpaceState3D", "wrong solver")
    require(len(data["runs"]) == (1 if data["film"] else 6), "wrong repetition count")
    for run in data["runs"]:
        require([(row["case"], row["stroke"]) for row in run] == CUTS, "incomplete sequence")
        require(run[2]["before"] == run[1]["wall"], "missing first stroke")
        for r in run:
            require(r["before"] == r["wall"] + sum(r["sizes"]) and 0 < r["wall"] < r["before"],
                    "material count mismatch")
            require(r["us"] > 0 and r["raw"] - r["saved"] == r["final"] > 0 and
                    1 < r["pieces"] <= len(r["sizes"]) == len(r["fragments"]), "missing output")
    return [r["escaped"] if data["film"] else r["saved"] for r in data["runs"][0]]


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, 540, install, PACKAGE, ["--punch-lab"], "Punch Lab", validate,
                  timeout=240, configurable_port=True)
