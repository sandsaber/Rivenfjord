"""Run the same offline-compiled compute shader on desktop and Android."""
import base64
import os
from pathlib import Path
import subprocess

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.computelab"
SIDES = (32, 64, 128)
SAMPLES = 12
PASSES = 9


def install(demo):
    configure_scene(demo, "res://tools/compute_lab.tscn")
    # Keep compiled shaders out of the checkout and avoid a runtime GLSL compiler.
    binary = subprocess.check_output([os.getenv("GLSLC", "glslc"), "--target-env=vulkan1.1",
                                      "-O", str(Path(__file__).with_name("face_masks.comp")), "-o", "-"])
    path = demo/"tools/compute_lab.gd"
    source = path.read_text()
    token = 'const BYTECODE := ""'
    require(source.count(token) == 1, "wrong shader injection point")
    path.write_text(source.replace(token, f'const BYTECODE := "{base64.b64encode(binary).decode()}"'))


def validate(data):
    require(not data["errors"] and data["hardware"] and data["trial"] == "compute", "no compute result")
    require(data["passes"] == PASSES, "wrong pass count")
    for run in data["runs"]:
        require(run["side"] in SIDES and 0 < run["visible"] <= run["solid"] < run["side"]**3,
                "bad voxel count")
        require(len(run["samples"]) == (0 if data["film"] else SAMPLES), "incomplete samples")
        require(run["checks"] == (1 if data["film"] else 4*(SAMPLES+1)), "incomplete verification")
    require([r["side"] for r in data["runs"]] == list(SIDES), "wrong grid order")
    return [r["visible"] for r in data["runs"]]


if __name__ == "__main__":
    gallery.suite(__doc__, ("compute",), 360, install, PACKAGE, ["--compute-lab"], "Compute Lab",
                  validate, timeout=360, configurable_port=True, render_all=True)
