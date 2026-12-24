"""Compare engine defaults and forced controls on new inputs."""
from itertools import permutations

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.rolloutlab"
MODES = ("scalar", "default")
TICKS = (0, 42, 72, 102, 132, 162, 192, 222, 252, 282, 312, 354)
STEPS = 396


def install(demo):
    configure_scene(demo, "res://tools/rollout_lab.tscn")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES, "rollout audit failed")
    if data["film"]:
        frames = data["frames"]
        require(not data["groups"] and [f[0] for f in frames] == list(TICKS)
                and frames[0][1:] == frames[-1][1:] and min(f[2] for f in frames) > 0
                and len(set(f[2] for f in frames)) >= 6, "incomplete gate sequence")
        return [r[2] for r in frames]
    counts = data["counts"]
    require(len(counts) == 14 and min(counts) > 0 and counts[-1] == 98304,
            "missing collision audit")
    require(sorted(tuple(g[0]) for g in data["groups"]) == list(permutations(range(3))),
            "unbalanced order")
    for _, runs in data["groups"]:
        require(len(runs) == 3, "missing path")
        for index, (costs, draws, sand, gravel, mass, palette) in enumerate(runs):
            require([v for _, v in costs] == [4*counts[i] for i in (3, 12, 13)]
                    and all(t > 0 for t, _ in costs), "vertex count mismatch")
            require(len(draws) == len(TICKS) and all(0 < a <= b for a, b in draws),
                    "invalid frame interval")
            require(len(sand) == len(gravel) == 3 and min(sand+gravel) > 0
                    and len(palette) == 12 and min(palette) > 0, "missing solver results")
            require(mass[0] > 0 and mass[1] > 0 and (mass[2] > 0) == (index != 0)
                    and (not index or mass[1] < runs[0][4][1]), "mass cache unused")
    return counts


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--rollout-lab"],
                  "Sea gate", validate, timeout=360, configurable_port=True, render_all=True,
                  quit_after=30000)
