"""Calibrate two update policies and replay unseen castle and bridge edits."""
import math
import gallery
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.selectionlab"
MODES = ("full", "adaptive")
POLICIES = ("full", "local", "basic", "extended", "offline")
TRACES = ("quiet", "reversal", "bridge")
TICKS = (0, 45, 87, 126, 168, 216, 255, 303, 351, 387, 426)
STEPS = 468


def install(demo):
    configure_scene(demo, "res://tools/selection_lab.tscn")


def predict(fit, row, current, rich=False, side=64):
    """Replay only the online decision, without accessing future rows."""
    if row[1] == 0:
        return current
    x = [1., side**3/4096, row[1]/4096, row[2]/4096, row[3]/4096, row[4]*side**3/1048576]
    selected = 0
    for consumer in range(2):
        before = (current >> consumer) & 1
        start = 32*int(rich)+16*consumer
        paths = [fit[start:start+8], fit[start+8:start+16]]
        cost = [max(0., sum(a*b for a, b in zip(path, x))) for path in paths]
        other = 1-before
        switch = cost[other]+paths[other][7]+sum(p[6] for p in paths) < cost[before]
        selected |= (other if switch else before) << consumer
    return selected


def hindsight(full, local, fit):
    """Independent two-state dynamic program with the same cold start."""
    result = [0]*len(full)
    for c in range(2):
        costs = [0, float("inf")]
        plans = [[], []]
        for a, b in zip(full, local):
            next_costs, next_plans = [], []
            for target in range(2):
                previous = target
                entry = fit[c*16+target*8+7]
                if a[9+c]+b[9+c] and costs[1-target]+entry < costs[target]:
                    previous = 1-target
                next_costs.append(costs[previous]+(entry if target != previous else 0)+(b if target else a)[9+c])
                next_plans.append(plans[previous]+[target])
            costs, plans = next_costs, next_plans
        for i, decision in enumerate(plans[int(costs[1] < costs[0])]):
            result[i] |= decision << c
    return result


def check_trace(arms, length, fit):
    require(len(arms) == 5 and all(len(run) == length for run in arms), "missing solver or step")
    for run in arms:
        require(all(len(r) == 16 and min(r) >= 0 and r[5] < 4 and r[6] <= 64**3
                    and r[11] >= r[8]+r[9]+r[10] for r in run), "invalid step counters")
        require([r[:2] for r in run] == [r[:2] for r in arms[0]], "unmatched edits")
    for index in (2, 3):
        mode = 0
        for row in arms[index]:
            mode = predict(fit, row, mode, index == 3)
            require(row[5] == mode, "online policy mismatch")
    require([r[5] for r in arms[-1]] == hindsight(*arms[:2], fit), "offline plan mismatch")
    require(all(r[5] == 0 for r in arms[0]) and all(r[5] == 3 for r in arms[1]), "fixed policy changed")


def validate(data):
    fit = data["fit"]
    require(not data["failed"] and data["trial"] in MODES and len(fit) == 64
            and all(map(math.isfinite, fit)), "selection failed")
    require(24 <= len(data["train"]) <= 256 and data["probe_us"] > 0
            and all(n in (16, 32, 48) for n, *_ in data["train"]), "invalid calibration")
    if data["film"]:
        frames = data["frames"]
        require(not data["groups"] and [s[0] for s in frames] == list(TICKS), "missing frames")
        require([s[3] for s in frames] == [True, True, False, True, False, False, False, False, False, True, True],
                "different passage occupancy")
        require(frames[0][2] == frames[-1][2] and all(s[2] > 0 for s in frames), "failed restoration")
    else:
        require(not data["frames"] and sorted(o for o, *_ in data["groups"]) == list(range(6)), "unbalanced groups")
        for _, runs, draw in data["groups"]:
            require(len(runs) == 3 and len(draw) == 3 and all(len(row) == len(TICKS) and min(row) > 0
                    for row in draw), "incomplete replay")
            for arms, length in zip(runs, (69, 20, 8)):
                check_trace(arms, length, fit)
            for index in (2, 3):
                require([r[5] for r in runs[0][index][:7]] == [r[5] for r in runs[1][index][:7]],
                        "different policy before the trace fork")
                require(all(r[1] == 0 and not any(r[8:11]) for r in runs[0][index][7:67]), "idle work")
    return [data["trial"], len(data["groups"]), len(data["train"]), data["probe_us"],
            [s[1][5] for s in data["frames"]]]


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 2*STEPS//3, install, PACKAGE, ["--selection-lab"],
                  "Tidal keep", validate, timeout=360, configurable_port=True, render_all=True,
                  quit_after=60000)
