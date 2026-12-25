"""Calibrate on a slab. Score the frozen policy on a bridge and a spread edit."""
import json

import gallery
from rockfall import configure_scene
from rockfall_report import require

MODES = ("run0", "run1", "run2")
PACKAGE = "org.rivenfjord.policy"
POLICIES = ("full", "independent", "shared", "adaptive")
SCENES = ("bridge", "spread")


def install(demo):
    configure_scene(demo, "res://tools/policy_lab.tscn")


def classify(count, loose, reload):
    if reload:
        return 5
    size = count+2*loose
    return sum(size > threshold for threshold in (0, 64, 1024, 8192))


def choose(costs, current, penalty):
    best = min((current, 0, 1, 2), key=lambda k: costs[k])
    return best if costs[current]-costs[best] > costs[3]+penalty else current


def decisions(rows, sizes, costs, penalty, restart=6):
    current, loose = 1, 0
    schedule = []
    require(len(rows) == len(sizes), "missing command counts")
    for i, (row, n) in enumerate(zip(rows, sizes)):
        bucket = classify(n, loose, i == restart)
        current = choose(costs[bucket], current, penalty)
        schedule.append([current, bucket])
        loose = row[3]
    return schedule


def validate(data):
    require(not data["failed"] and not data["film"], "failed audit or capture requested")
    require(len(data["groups"]) == 4 and len(data["costs"]) == 6, "incomplete policy run")
    require(data["fit_us"] > 0 and data["switch_samples"] == 84 and data["penalty"] >= 0, "missing fit")
    require([len(rows) for rows in data["audit"]] == [12, 11], "missing workload")
    plans = [decisions(rows, counts, data["costs"], data["penalty"])
             for rows, counts in zip(data["audit"], data["commands"])]
    for j in range(4):
        require(sorted(order[j] for order, _ in data["groups"]) == list(range(4)), "unbalanced order")
    for order, scenes in data["groups"]:
        require(sorted(order) == list(range(4)) and len(scenes) == 2, "wrong comparisons")
        for plan, runs in zip(plans, scenes):
            require(len(runs) == 4, "missing comparator")
            for arm, (elapsed, rows) in enumerate(runs):
                require(elapsed > 0 and len(rows) == len(plan) and min(r[2] for r in rows) >= 0, "timing")
                expected = plan if arm == 3 else [[arm, -1]]*len(plan)
                require([r[:2] for r in rows] == expected, "different policy decisions")
    return data["fit_us"], data["penalty"]


def load(root, device):
    traces = []
    for mode in MODES:
        data = json.loads((root/(device+"Timing")/mode/"trace.json").read_text())
        require(data["trial"] == mode and data["platform"] == ("macOS" if device == "Mac" else "Android"),
                "wrong launch")
        validate(data)
        traces.append(data)
    return traces


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 0, install, PACKAGE, ["--policy"], "Policy", validate,
                  timeout=200, configurable_port=True, render_all=True, quit_after=5000)
