"""Exercise resident GPU debris buffers in the same harbour scene on every device."""
from math import isclose, isfinite
import sys

import gallery
from compute_lab import compile_shader
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.debris2"
CASES = {
    "scale": [[64, 8, 4, True], [32, 16, 4, True], [16, 32, 4, True]],
    "detail": [[32, 16, 4, False], [8, 16, 4, True], [4, 16, 4, True]],
    "surge": [[16, 32, 16, True]],
    "budget": [[64, 8, 16, True], [32, 16, 16, True]],
}


def install(demo):
    configure_scene(demo, "res://tools/debris_lab.tscn")
    # Keep the same SPIR-V optimization level as the direct surface lab.
    compile_shader(demo, "debris.comp", "debris_gpu.gd", "BYTECODE", "-O0")


def oracle(data):
    require(data["ticks"] == [64, 32, 16, 0, 0, 0, 0, 64], "incorrect pair accounting")
    require(len(data["state"]) == 64*8 and len(data["draw"]) == 64*16, "incomplete oracle")
    for i in range(64):
        sign = -1 if i%2 == 0 else 1
        speed = sign*(.30 if i < 32 else 1.)
        x = sign*(.012+.32*(.032*.92-.024))+speed/120
        expected = [x, 1-9.81/120**2, (i//2-16)*.125, 0, speed, -9.81/120, 0, 0]
        state = data["state"][8*i:8*i+8]
        require(all(isclose(a,b,abs_tol=2e-6) for a,b in zip(state,expected)), "incorrect impulse")
        draw = data["draw"][16*i:16*i+16]
        require(all(isclose(draw[4*k+3],state[k],abs_tol=2e-6) for k in range(3)), "stale instance")


def validate(data):
    trial = data["trial"]
    require(not data["errors"] and trial in CASES, "failed debris trial")
    oracle(data["oracle"])
    require([row["spec"] for row in data["runs"]] == CASES[trial], "wrong workload")
    steps = 180
    for row in data["runs"]:
        mm,width,sites,collide = row["spec"]
        n = row["count"]
        require(n == 2*width**3*sites and len(row["ticks"]) == steps*8, "wrong sample count")
        require(0 < row["changed_pixels"] <= 8192 and (mm<16 or row["changed_pixels"] >= 100),
                "missing viewport coverage")
        require(len(row["triangles"]) == steps and min(row["triangles"]) >= 8*n, "missing draw")
        require(len(row["frames_us"]) == (0 if data["film"] else steps) and
                all(x>0 for x in row["frames_us"]), "bad timing")
        require(len(row["state"]) == 8 and len(row["draw"]) == 16 and
                all(map(isfinite, row["state"]+row["draw"])), "invalid state")
        require(all(isclose(row["draw"][4*k+3],row["state"][k],abs_tol=2e-5)
                    for k in range(3)), "stale draw")
        for moving, pairs, hit, floor, clipped, invalid, limited, air in zip(*[iter(row["ticks"])]*8):
            require(0 <= moving <= n and 0 <= air <= n and 0 <= hit <= pairs and
                    0 <= floor <= n and 0 <= limited <= n and clipped == 0 and invalid == 0,
                    "bad physics counters")
            require(collide or not pairs, "contact in ballistic mode")
        require(row["ticks"][0] == n and max(row["ticks"][7::8]) > n//2, "missing burst")
        require(not collide or max(row["ticks"][2::8]) > 0, "missing collisions")
    return [r["count"] for r in data["runs"]]


if __name__ == "__main__":
    # The million-fragment trial can exhaust a mobile graphics device.
    if not any(arg == "--trial" or arg.startswith("--trial=") for arg in sys.argv):
        sys.argv.extend(["--trial", "scale"])
    frames = {k: 180*len(v) for k,v in CASES.items()}
    gallery.suite(__doc__, tuple(CASES), frames, install, PACKAGE, ["--debris-lab"],
                  "Rivenfjord Debris", validate, timeout=360, configurable_port=True,
                  render_all=True, quit_after=2000)
