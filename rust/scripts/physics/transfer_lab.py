"""Compare full and active MultiMesh updates with one and three spillways."""
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.transfers"
MODES = ("full", "active")
STEPS = 720
PHASES = {"single": (0, 225), "triple": (336, 610)}


def install(demo):
    configure_scene(demo, "res://tools/transfer_lab.tscn")


def validate(data):
    mode, rows, capacity = data["trial"], data["rows"], data["capacity"]
    require(mode in MODES and data["steps"] == len(rows) == STEPS
            and not data["failed"] and not data["errors"], "invalid spillway run")
    require(data["probe"] and data["fallbacks"] == 0, "missing GPU range check")
    require(len(data["times"]) == len(data["water_us"]) == STEPS
            and min(data["times"]) > 0 and min(data["water_us"]) > 0, "missing timings")
    live = [r[0] for r in rows]
    require(capacity in (1024, 2048) and min(live) == 0 and max(live) <= capacity,
            "particle limit or empty interval missing")
    count = sum(live) if mode == "active" else STEPS*capacity
    writes = sum(n > 0 for n in live) if mode == "active" else STEPS
    require(data["bytes"] == count*64 and data["writes"] == writes, "incorrect update range")
    require(data["peak_error"] == 0 and len(data["outlets"]) == 3 and min(data["outlets"]) > 0
            and sum(data["outlets"]) == rows[-1][2], "water imbalance")
    previous = 0
    for tick, (n, flying, total, _, _) in enumerate(rows):
        opened = any(a <= tick < b for a, b in PHASES.values())
        require(0 <= flying <= total and (flying > 0) == (n > 0)
                and total >= previous and (total > previous) == opened, "unexpected water transfer")
        previous = total
    require(live[335] == live[-1] == 0, "spray did not settle")
    return [mode, data["bytes"], max(live), data["rejected"]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--transfer-lab"],
                  "Water transfers", validate, timeout=420, configurable_port=True, render_all=True,
                  quit_after=None)
