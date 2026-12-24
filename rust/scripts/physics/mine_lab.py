"""Run a fixed tour in the streamed underground district."""
import os

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.mine"
SHOTS = ("North Keep", "The old portal", "Lantern hall", "Switch No. 4", "Haulage drift",
         "Amethyst vault", "The ore seam", "High gallery", "Flooded hoist", "The underground lake")
PATHS = {"landing", "deep", "shore", "west", "rise", "link", "ore", "cellar"}
FRAMES = 70


def install(demo):
    configure_scene(demo, "res://tools/mine_lab.tscn")


def validate(data, *, preview=False):
    require(not data["errors"] and data["trial"] == "mine" and data["paths"] == len(PATHS)
            and data["segments"] in (107, 109, 117) and 183 < data["metres"] < 184, "wrong layout")
    expected = {107: (24, 39, 171), 109: (25, 42, 171), 117: (28, 73, 207)}[data["segments"]]
    require(data["meshes"] > 0 and (data["supports"], data["lights"], data["crystals"]) == expected
            and data["carts"] == 5, "missing mine details")
    require(data["shadow"] and data["lamp_delta"] > .005, "no visible headlamp response")
    require(data["entry"] > 9 and data["grounded"], "failed to walk through the portal")
    require(data["walk"].keys() == PATHS, "missing route")
    for route, row in data["walk"].items():
        require(row["samples"] > 20 and row["sdf"] > .3 and row["blocked"] == row["gaps"] == 0,
                f"no continuous route along {route}")
    runs = data["runs"]
    require(len(runs) == (0 if preview else len(SHOTS)), "incomplete tour")
    for i, row in enumerate(runs):
        frames = row["frames"]
        require(row["shot"] == i and row["clearance"] > .2 and row["rebuilt"] == 0,
                f"invalid terrain at {SHOTS[i]}")
        require(frames and all(isinstance(t, int) and t > 0 for t in frames)
                and sum(frames[:-1]) < 2_500_000 <= sum(frames), "invalid timing window")
    return [len(row["frames"]) for row in runs]


if __name__ == "__main__":
    scout = "RV_MINE_SCOUT" in os.environ
    count = 4 if scout else FRAMES
    gallery.suite(__doc__, ("mine",), 2*count*len(SHOTS), install, PACKAGE, ["--mine-lab"],
                  "Abandoned mine", lambda data: validate(data, preview=scout), timeout=420,
                  configurable_port=True, render_all=True, quit_after=None)
