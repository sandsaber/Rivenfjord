"""Run the 4.4 wet pine trace with direct, dual-lane and GPU dispatch."""
import gallery
from compute_lab import compile_shader
from rockfall import configure_scene
from rockfall_report import require
from wet_deck_lab import STEPS, validate_live

PACKAGE = "org.rivenfjord.deckdispatch"
MODES = ("direct", "pair", "gpu")
ARMS = (*MODES, "packed")
KERNELS = ("fracture", "bed", "water")


def install(demo):
    configure_scene(demo, "res://tools/dispatch_lab.tscn")
    # Match the mobile-compatible loop compilation used by the direct surface lab.
    compile_shader(demo, "deck_dispatch.comp", "deck_compute.gd", "BYTECODE", "-O0")


COUNTS = [1, 419, 540]
# Four bytes per word. The fracture packet includes three layout words.
PAYLOAD = [17057292, 1973760]


def check_gpu(metrics, counts):
    require(len(metrics) == len(counts) and [r[0] for r in metrics] == counts, "wrong submission count")
    for row in metrics:
        require(len(row) == 8 and min(row) >= 0 and sum(row[1:7]) == row[7]
                and (row[0] > 0) == (row[7] > 0), "invalid dispatch clock")


def check_counters(mode, counters):
    require(len(counters) == 9 and counters[0] == 0 and min(counters) >= 0, "dispatch rejected")
    if mode == "direct":
        require(not any(counters), "reference unexpectedly routed")
    else:
        require(counters[1:4] == COUNTS and counters[7:] == PAYLOAD, "missing or extra work")


def signature(data):
    return [r[:23]+r[25:]+row[1:5] for row in data["live"] for r in [row[0]]]


def validate(data):
    mode = data["trial"]
    require(mode in MODES and not data["failed"] and data["hardware"] and data["setup_us"] > 0
            and data["solver"] == "JoltPhysicsDirectSpaceState3D", "failed dispatch or missing hardware")
    validate_live(data["live"], "pine")
    require(len(data["visual"]) == STEPS, "incomplete submission trace")
    check_gpu(data["gpu_live"], COUNTS if mode == "gpu" else [0]*3)
    for t, (render, counts) in enumerate(data["visual"], 1):
        wanted = [int(t == 122), int(t >= 122), 1] if mode != "direct" else [0]*3
        require(render >= 0 and counts[:4] == [0, *wanted], "wrong live kernel")
    check_counters(mode, list(map(sum, zip(*(r[1] for r in data["visual"])))))
    if data["film"]:
        require(not data["checked"] and not data["groups"] and not data["batch"], "timed during film")
    else:
        require(data["checked"] == STEPS and len(data["groups"]) == 4, "incomplete audit or replay")
        require([(a, b) for a, b, _ in data["batch"]] ==
                [(k, n) for k in (1, 2) for n in (1, 8, 64)], "missing batch sizes")
        for _, _, metrics in data["batch"]:
            check_gpu([metrics], [5])
        live = data["live"]
        last = live[-1][0]
        expected = [sum(r[0][21] for r in live), last[18], last[2], last[15], *last[25:27]]
        for order, runs in data["groups"]:
            require(sorted(order) == list(range(4)) and len(runs) == 4, "missing policy")
            for arm, (setup, total, p95, worst, counts, metrics, outcome) in zip(ARMS, runs):
                require(setup > 0 and total >= worst >= p95 > 0 and outcome == expected, "replay drift")
                check_counters(arm, counts)
                check_gpu(metrics, COUNTS if arm == "gpu" else [0]*3)
                require(sum(r[7] for r in metrics) <= total, "GPU accounting exceeds wall time")
    return [mode, data["checked"], len(data["groups"]), [r[0] for r in data["gpu_live"]]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--deck-dispatch"],
                  "Deck dispatch", validate, timeout=600, configurable_port=True, render_all=True,
                  quit_after=30000)
