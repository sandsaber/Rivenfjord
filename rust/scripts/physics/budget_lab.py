"""Run the punch comparison, or measure rendered frames without capture."""
import math

import gallery
from punch_lab import validate as validate_punch
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.budgetlab"
TRIALS = ("raw", "deferred", "adaptive")
ORDER = ("012", "120", "201", "210", "021", "102")


def install(demo):
    configure_scene(demo, "res://tools/budget_lab.tscn")


def validate(data):
    if data["trial"] != "gpu":
        return validate_punch(data, TRIALS)
    require(not data["errors"] and not data["film"] and data["viewport"] == [1280, 720],
            "wrong GPU setup")
    require(len(data["windows"]) == 72 and len(data["runs"]) == 6, "incomplete GPU run")
    for i, w in enumerate(data["windows"]):
        block, slot = divmod(i % 36, 3)
        policy = TRIALS[int(ORDER[block % len(ORDER)][slot])]
        require((w["copies"], w["block"], w["slot"], w["policy"]) ==
                (1 if i < 36 else 16, block, slot, policy), "unbalanced GPU windows")
        require(len(w["gpu"]) == 16 and all(math.isfinite(x) and x > 0 for x in w["gpu"]),
                "missing GPU timer")
    return "72 GPU windows"


if __name__ == "__main__":
    gallery.suite(__doc__, TRIALS, 540, install, PACKAGE, ["--budget-lab"], "Budget Lab", validate,
                  timeout=420, configurable_port=True, gpu_trial="gpu")
