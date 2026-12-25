"""Compare measured policies with a switch-aware hindsight schedule."""
import argparse
import csv
from pathlib import Path
from statistics import median

from grouping_report import p95
from mine_report import DEVICES
from policy_lab import POLICIES, SCENES, load, require


def hindsight(times, penalty):
    # All runs start local and independent. Costs are per measured update.
    previous = [penalty, 0, penalty]
    for step in zip(*times):
        previous = [cost+min(p+penalty*(src != dest) for src, p in enumerate(previous))
                    for dest, cost in enumerate(step)]
    return min(previous)


def switches(plan):
    return sum(a != b for a, b in zip([1]+plan, plan))


def summarize(samples):
    rows = []
    for arm, name in enumerate(POLICIES[:3]):
        savings, tails = [], []
        for totals, p95s in samples:
            savings.append(100*(1-totals[3]/totals[arm]))
            tails.append(100*(p95s[3]/p95s[arm]-1))
        wins = sum(d > 0 for d in savings)
        passed = median(savings) >= 5 and wins >= 10 and median(tails) <= 5
        rows.append([name, round(median(savings), 3), wins, round(median(tails), 3), int(passed)])
    return rows


def collect(root):
    tables = {
        "fit": [["device", "launch", "fit_us", "switch_us", "bucket", "full", "independent", "shared", "noise"]],
        "runs": [["device", "launch", "group", "order", *[n+"_us" for n in POLICIES], "hindsight_us",
                  "switches", *[n+"_p95_us" for n in POLICIES]]],
        "steps": [["device", "launch", "group", "scene", "tick", "commands", "bucket", "chosen",
                   *[n+"_us" for n in POLICIES]]],
        "comparison": [["device", "against", "median_saving_pct", "wins", "median_p95_change_pct", "pass"]],
    }
    reference = None
    for device in DEVICES:
        pairs = []
        for launch, run in enumerate(load(root, device)):
            if reference is None:
                reference = run["audit"]
            require(reference == run["audit"], "device or launch changed the outcome")
            for bucket, costs in enumerate(run["costs"]):
                tables["fit"].append([device, launch, run["fit_us"], run["penalty"], bucket, *costs])
            for group, (order, scenes) in enumerate(run["groups"]):
                totals = [sum(scene[k][0] for scene in scenes) for k in range(4)]
                tails = [p95([r[2] for scene in scenes for r in scene[k][1]]) for k in range(4)]
                pairs.append((totals, tails))
                best, changes = 0, 0
                for index, scene in enumerate(scenes):
                    times = [[r[2] for r in rows] for _, rows in scene]
                    best += hindsight(times[:3], run["penalty"])
                    plan = scene[3][1]
                    changes += switches([row[0] for row in plan])
                    for tick, (chosen, bucket, _) in enumerate(plan):
                        tables["steps"].append([device, launch, group, SCENES[index], tick,
                                                run["commands"][index][tick], bucket, chosen,
                                                *[v[tick] for v in times]])
                tables["runs"].append([device, launch, group, "".join(map(str, order)), *totals,
                                       best, changes, *tails])
        require(len(pairs) == 12, "missing pair")
        tables["comparison"].extend([device, *row] for row in summarize(pairs))
    return tables


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    args = parser.parse_args()
    args.save.mkdir(exist_ok=True, parents=True)
    for name, rows in collect(args.root).items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)


if __name__ == "__main__":
    main()
