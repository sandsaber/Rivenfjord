"""Run the same Raven wall edits with dense floods or cached anchor paths."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.supportlab"
TRIALS = ("full", "incremental")
TICKS = [*range(48, 192, 12), 198, 218, 236, 246, 254]


def install(demo):
    configure_scene(demo, "res://tools/support_lab.tscn")


def validate(data):
    require(not data["errors"] and data["trial"] in TRIALS, "bad support run")
    require(data["initial"] > 0 and data["pitch"] == .125, "different resolution")
    runs = [data["stages"]] if data["film"] else data["runs"]
    require(len(runs) == (1 if data["film"] else 6), "wrong repetition count")
    for run in runs:
        require([r["tick"] for r in run] == TICKS and all(r["ns"] > 0 for r in run),
                "missing support check")
    return data["samples"], data["initial"], len(runs)


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, 300, install, PACKAGE, ["--support-lab"], "Rivenfjord Support Lab", validate)
