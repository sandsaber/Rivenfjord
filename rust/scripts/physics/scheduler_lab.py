"""Rotate the three publication policies. Capture only after measuring."""
import sys

import gallery
from compute_lab import SIDES, compile_shader
from rockfall import configure_scene
from rockfall_report import require

ORDERS = ("abc", "bca", "cab")
PACKAGE = "org.rivenfjord.schedulerlab"
STEPS = 48


def install(demo):
    configure_scene(demo, "res://tools/scheduler_lab.tscn")
    compile_shader(demo, "direct_faces.comp", "surface_lab.gd", "SURFACE_CODE", "-O0")


def validate(data):
    require(not data["errors"] and data["trial"] in ORDERS, "scheduler run failed")
    require([r["side"] for r in data["runs"]] == list(SIDES), "wrong grid sequence")
    for r in data["runs"]:
        require(r["guard"] and len(r["pressure"]) == 6 and len(r["batches"]) == 3*STEPS, "failed fallback or incomplete trace")
    return [sum(s[4] for s in r["batches"] if s[0] == "c") for r in data["runs"]]


if __name__ == "__main__":
    orders = ORDERS[:1] if "--film" in sys.argv else ORDERS
    gallery.suite(__doc__, orders, 9*STEPS, install, PACKAGE, ["--scheduler-lab"], "Scheduler Lab",
                  validate, timeout=420, configurable_port=True, render_all=True, quit_after=2000)
