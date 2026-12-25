"""Audit an irregular aperture, its surviving shoulders and the cut material."""
import json

import gallery
from rockfall import configure_scene
from rockfall_report import require

MODES = ("blocked", "oblique", "voronoi")
PACKAGE = "org.rivenfjord.arch"


def install(demo):
    configure_scene(demo, "res://tools/member_cut.tscn")


def validate(data):
    require(not data["failed"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid replay")
    require(len(data["groups"]) == 6 and len(data["audit"]) == 7, "missing comparisons")
    require(len(data["pieces"]) == 7 and min(data["pieces"]) > 0 and sum(data["pieces"]) == 744,
            "lost material")
    require(len(set(data["fragments"])) == 7 and len(data["parent"]) == 64, "missing fragments")
    mass, center, tensor = data["moments"]
    require(abs(mass-25959.375) < .01 and 0 <= center < 1e-5 and 0 <= tensor < 1e-5, "moment drift")
    require(data["audit"][5][1:] == [19704, 14904, 14, 72, 20448, 1920, 1929], "broken arch")
    require(data["audit"][6][1:5] == [19068, 540, 1022, 0], "unsupported deck still held")
    require(all(min(pair) > 0 for pair in data["groups"]), "missing solver timings")
    if data["film"]:
        blocked = data["trial"] == "blocked"
        require(data["drop_mm"] > 500 and data["debris_hit"] == blocked
                and data["crossed"] != blocked and (blocked or data["clear"]), "unexpected cart contact")
    return data["pieces"], data["moments"], data.get("drop_mm")


def load(root, device, film):
    runs = {}
    for mode in MODES:
        folder = root/(device if film else device+"Timing")
        data = json.loads((folder/mode/"trace.json").read_text())
        require(data["trial"] == mode and data["film"] == film, "wrong pass")
        require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
        validate(data)
        runs[mode] = data
    require(runs["blocked"]["fragments"] == runs["oblique"]["fragments"], "different arch material")
    require(runs["oblique"]["fragments"] != runs["voronoi"]["fragments"], "split did not change")
    return runs


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 256, install, PACKAGE, ["--arch"], "Arch", validate,
                  timeout=180, configurable_port=True, render_all=True, quit_after=3000)
