"""Record the same structural cuts against two builds of the Godot extension."""
import os
from pathlib import Path
import shutil

import gallery
import rockfall
from rockfall_report import require

TRIALS = ("mine", "castle", "town")
PACKAGE = "org.rivenfjord.paths"
TOOLS = rockfall.ROOT/"demo/tools"


def install(demo):
    for suffix in ("gd", "tscn"):
        name = "portability."+suffix
        shutil.copyfile(TOOLS/name, demo/"tools"/name)
    rockfall.configure_scene(demo, "res://tools/portability.tscn")


def validate(data):
    trial, events, drop = data["trial"], data["events"], data["drop"]
    require(not data["failed"] and len(drop) == 120, "incomplete trial")
    if trial == "mine":
        require(events == [[16, 16], [16, 34], [16, 52], [16, 70]] and data["release"] == 70,
                "unexpected mine release")
    elif trial == "castle":
        require(events == [[], [], [], [["RavenEaves"], ["RavenSpire"]]], "wrong tower waves")
    else:
        require(events == [[0, 0], [1, 0], [2, 0], [3, 1]], "wrong last wall")
    require(max(map(abs, drop[:69])) < 10 and drop[-1] > 2000, "missing or premature fall")
    return trial, drop[-1]


if __name__ == "__main__":
    if os.environ.get("RIVEN_BASE_RUST"):
        rockfall.ROOT = Path(os.environ["RIVEN_BASE_RUST"]).resolve(strict=True)
    gallery.suite(__doc__, TRIALS, 240, install, PACKAGE, ["--support-paths"],
                  "Rivenfjord E1", validate, timeout=180, configurable_port=True,
                  render_all=True, quit_after=5000)
