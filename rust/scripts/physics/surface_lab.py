"""Run live MultiMesh face publication or its independent validation and timing pass."""
import sys

import gallery
from compute_lab import SIDES, compile_shader
from rockfall import configure_scene
from rockfall_report import require

ORDERS = ("cpu_first", "gpu_first")
PACKAGE = "org.rivenfjord.surfacelab"


def install(demo):
    configure_scene(demo, "res://tools/surface_lab.tscn")
    # Both mobile drivers failed to create the optimized loop pipeline.
    # Run the same SPIR-V on all devices, including Metal.
    compile_shader(demo, "direct_faces.comp", "surface_lab.gd", "SURFACE_CODE", "-O0")


def validate(data):
    require(not data["errors"] and data["trial"] in ORDERS, "surface run failed")
    require([r["side"] for r in data["runs"]] == list(SIDES), "wrong grid sequence")
    for r in data["runs"]:
        n, counts = r["side"], r["faces"]
        require(r["capacity"] == 24*n*n and len(counts) == 3 and
                all(0 < value <= r["capacity"] for value in counts), "incomplete face sets")
        if data["film"]:
            require(not r["samples"] and data["trial"] == "cpu_first", "unexpected film order")
        else:
            require(r["overflow"] == n**3+2*n*n > r["capacity"], "overflow control failed")
            require(len(r["samples"]) == 72, "incomplete timing run")
    return [r["faces"] for r in data["runs"]]


if __name__ == "__main__":
    # The film stream is always CPU then GPU for each grid.
    trials = ORDERS[:1] if "--film" in sys.argv else ORDERS
    gallery.suite(__doc__, trials, 576, install, PACKAGE, ["--surface-lab"], "Surface Lab",
                  validate, timeout=420, configurable_port=True, render_all=True)
