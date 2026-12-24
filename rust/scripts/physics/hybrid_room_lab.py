"""Compare authored seams, dense cells and hybrid cuts in the harbour loft."""
from itertools import permutations
from math import isclose, isfinite

import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.hybridroom"
MODES = ("authored", "voxel", "hybrid")
TICKS = (27, 54, 81, 114, 147, 219, 252, 282, 312, 326)
STEPS = 438


def install(demo):
    configure_scene(demo, "res://tools/hybrid_room_lab.tscn")


def validate_event(index, mode, event):
    solve, install, state, grams, free = event
    miss, dirty, cells, held, moving, expanded, nodes, *area = state
    editable = mode != 0
    brush = index in (3, 4, 5, 6, 7, 9)
    require(miss == (brush and not editable) and dirty == (brush and editable),
            "false capability or stale collider")
    expected = (20448, 20448, 20448, 20309, 19870, 20158, 19870, 19852, 19852, 19773)
    require(cells == (expected[index] if editable else 20448), "wrong material count")
    require(held == (0 if index >= 8 else cells - (1440, 3360, 4800)[min(index, 2)])
            and moving == (1023 if index >= 8 else (2, 6, 14)[min(index, 2)])
            and free == (index >= 8), "wrong support release")
    require(abs(grams-(1000000-(20448-cells)*250000/1920)) <= 1, "mass mismatch")
    require(area == [0 if free else 78 if index == 7 and editable else 96, 0,
                     96 if index == 0 else 0, 72 if index < 2 else 0], "wrong joint patch")
    require(expanded == (20448 if mode == 1 else 1920 if mode == 2 and index >= 3 else 0)
            and nodes == {0: 10, 1920: 1929, 20448: 20448}[expanded], "incorrect member promotion")
    require(0 <= solve <= install and install > 0, "missing owner cost")


def validate_bonds(values):
    require(len(values) == 28*17 and all(map(isfinite, values)), "invalid bond controls")
    for pos in range(28):
        wall, case = divmod(pos, 7)
        r = values[17*pos:17*pos+17]
        holds = case in (0, 1, 3)
        require(r[:3] == [wall, case, 1500] and r[7:11] == [case != 5, case != 5, holds, holds]
                and isclose(r[11], r[12], abs_tol=1e-6) and isclose(r[13], r[14], abs_tol=1e-9)
                and 0 <= r[15] <= 1e-10 and 0 <= r[16] <= 8, "bearing solver disagreement")


def validate(data):
    require(not data["failed"] and data["trial"] in MODES and
            data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid hybrid run")
    validate_bonds(data["bonds"])
    require(min(data["template_bytes"], data["source_bytes"], data["source_us"]) > 0,
            "missing preparation data")
    if data["film"]:
        mode = MODES.index(data["trial"])
        drop = data["drop"]
        require(not data["groups"] and [t for t, _ in data["frames"]] == list(TICKS)
                and len(drop) == STEPS//3 and all(abs(v) < 2 for v in drop[:104])
                and 0 < drop[108] < 1000 and all(abs(v-2500) < 40 for v in drop[-12:]),
                "missing impact or incorrect fall")
        require(data["crossed"] == (mode != 0) and data["stopped"] == (mode == 0), "wrong cart outcome")
        for i, (_, event) in enumerate(data["frames"]):
            validate_event(i, mode, event)
    else:
        require(not data["frames"] and len(data["audit"]) == 3 and data["sweeps_us"] > 0
                and all(min(r) > 0 for r in data["audit"]), "missing restore or stale-job audit")
        require(sorted(tuple(g[0]) for g in data["groups"]) == list(permutations(range(3))),
                "missing balanced group")
        for _, runs in data["groups"]:
            require(len(runs) == 3, "missing representation")
            for mode, (create, events) in enumerate(runs):
                require(create >= 0 and len(events) == len(TICKS), "missing command")
                for i, (elapsed, clear, event) in enumerate(events):
                    validate_event(i, mode, event)
                    require(elapsed >= event[1] and clear == (mode != 0 and i in (4, 6, 7)),
                            "bad interval or passage")
    return [data["trial"], len(data["groups"]), len(data["frames"]), data["drop"][-1:]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--hybrid-room"],
                  "Split bearings", validate, timeout=300, configurable_port=True, render_all=True,
                  quit_after=20000)
