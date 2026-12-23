"""Replay four structures on the local device with three support policies."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.supportlab"
TRIALS = ("full", "incremental", "adaptive")
CASES = ("tower", "bridge", "house", "solid")
TICKS = [*range(18, 90, 6), 92, 100, 108, 116, 124]


def install(demo):
    configure_scene(demo, "res://tools/adaptive_lab.tscn")


def validate(data):
    require(not data["errors"] and data["trial"] in TRIALS, "bad support run")
    require([case["fixture"] for case in data["cases"]] == list(CASES), "fixture mismatch")
    for case in data["cases"]:
        require(not case["errors"] and case["pitch"] == .125 and case["initial"] > 0, "bad fixture")
        runs = [case["stages"]] if data["film"] else case["runs"]
        require(len(runs) == (1 if data["film"] else 6), "wrong repetition count")
        for run in runs:
            require([r["tick"] for r in run] == TICKS and all(r["ns"] > 0 for r in run),
                    "missing support check")
    return [case["initial"] for case in data["cases"]]


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, 600, install, PACKAGE, ["--adaptive-lab"], "Support Lab", validate,
                  timeout=240, configurable_port=True)
