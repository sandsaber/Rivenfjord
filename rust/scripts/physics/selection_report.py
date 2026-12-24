"""Paired update costs, transition-aware hindsight and cross-device replay."""
import argparse
import csv
import json
from math import ceil
from pathlib import Path
from statistics import median

from mine_report import DEVICES
from rockfall_report import require
from selection_lab import MODES, POLICIES, TRACES, predict, validate

PRICES = ("basic", "extended")
CONSUMERS = ("faces", "columns")


def p95(values):
    return sorted(values)[ceil(.95*len(values))-1]


def score(pairs):
    require(len(pairs) == 12, "need twelve matched groups")
    changes = [100*(1-c/a) for a, c in pairs]
    return [round(median(changes), 3), round(min(changes), 3), round(max(changes), 3),
            sum(c < a for a, c in pairs)]


def diagnostic(arms, modes, fit):
    # Observed prices for both counterfactual paths come from the two
    # matched fixed runs. Charge measured directional entry costs once.
    total = wrong = switches = count = previous = 0
    for full, local, selected in zip(arms[0], arms[1], modes):
        if not full[1]:
            continue
        for c in range(2):
            costs = [full[9+c], local[9+c]]
            old = (previous >> c) & 1
            new = (selected >> c) & 1
            costs[1-old] += fit[c*16+(1-old)*8+7]
            total += costs[new]
            wrong += costs[new] > costs[1-new]
            switches += old != new
            count += 1
        previous = selected
    return [round(total), wrong, switches, count]


def transfer(arms, fit):
    mode, modes = 0, []
    for row in arms[2]:
        mode = predict(fit, row, mode)
        modes.append(mode)
    return modes


def fit_surface(training, extra):
    """Isolate the face term without the occupancy sample, offline."""
    dim = 4 + int(extra)
    a = [[0.]*(dim+1) for _ in range(dim)]
    for n, _, _, row in training:
        if row[5] != 3:
            continue
        x = [1., n**3/4096, row[1]/4096, row[2]/4096, row[3]/4096][:dim]
        for i in range(dim):
            for j in range(dim):
                a[i][j] += x[i]*x[j]
            a[i][dim] += x[i]*row[9]
    for i in range(dim):
        a[i][i] += .001
    for i in range(dim):
        a[i] = [v/a[i][i] for v in a[i]]
        for j in range(dim):
            if i != j:
                a[j] = [v-a[j][i]*p for v, p in zip(a[j], a[i])]
    return [r[-1] for r in a]


def measure(device, launch, data, mac_fit, tables):
    rows = []
    fit = data["fit"]
    for j in range(8):
        tables["fit"].append([device, launch, PRICES[j//4], CONSUMERS[j//2 % 2],
                              ("full", "local")[j % 2], *fit[8*j:8*j+8]])
    for n, order, index, row in data["train"]:
        tables["training"].append([device, launch, n, order, index, *row[1:6], *row[8:11]])
    base_fit, face_fit = [fit_surface(data["train"], extra) for extra in (False, True)]
    require(all(abs(a-b) <= 1e-4*max(abs(b), 1.) for a, b in zip(base_fit, fit[8:12])), "coefficient mismatch")
    for order, runs, draws in data["groups"]:
        key = [device, launch, order]
        for name, arms in zip(TRACES, runs):
            paths = [[r[5] for r in run] for run in arms]
            offline = diagnostic(arms, paths[4], fit)[0]
            paths.append(transfer(arms, mac_fit))
            for method, path in zip((*POLICIES, "mac_fit"), paths):
                diag = diagnostic(arms, path, fit)
                require(offline <= diag[0]+1, "hindsight optimum exceeded")
                tables["decisions"].append([*key, name, method, *diag, "".join(map(str, path))])
            residuals = [[], [], []]
            for i, step in enumerate(zip(*arms)):
                if not step[0][1]:
                    continue
                full, local, basic, extended, _ = step
                x = [1., 64., *[v/4096 for v in extended[1:4]], extended[4]/4]
                for sample, coefficients in zip(residuals, (base_fit, face_fit, fit[40:46])):
                    forecast = max(0., sum(v*b for v, b in zip(x, coefficients)))
                    sample.append(abs(forecast-local[9]))
                tables["steps"].append([*key, name, i, *extended[1:5], local[6], *full[9:11], *local[9:11],
                                        basic[7], extended[7], *[r[11] for r in step]])
            tables["errors"].append([*key, name, *[round(sum(r)/len(r)) for r in residuals]])
        metrics = {}
        for j, method in enumerate(POLICIES):
            primary = [r for arms in runs[:2] for r in arms[j]]
            times = [r[11] for r in primary]
            render = draws[j] if j < 3 else []
            costs = [sum(times), p95(times), max(times), sum(r[11] for r in runs[2][j]),
                     sum(r[7] for r in primary), sum(r[8] for r in primary),
                     sum(r[9]+r[10] for r in primary), sum(render), p95(render) if render else 0,
                     max(render, default=0)]
            metrics[method] = costs
            tables["groups"].append([*key, method, *costs])
        rows.append(metrics)
    return rows


def collect(root):
    tables = {
        "errors": [["device", "launch", "order", "trace", "basic_mae_ns", "face_mae_ns", "extended_mae_ns"]],
        "fit": [["device", "launch", "model", "consumer", "path", "bias", "N", "K", "B", "DF",
                 "sample", "error_ns", "entry_ns"]],
        "training": [["device", "launch", "side", "order", "tick", "flips", "boundary", "faces",
                      "sample", "mode", "transition_ns", "surface_ns", "columns_ns"]],
        "decisions": [["device", "launch", "order", "trace", "policy", "priced_ns", "slower_choices",
                       "switches", "choices", "modes"]],
        "steps": [["device", "launch", "order", "trace", "tick", "flips", "boundary", "faces", "sample",
                   "expanded", "full_surface_ns", "full_columns_ns", "local_surface_ns", "local_columns_ns",
                   "basic_features_ns", "extended_features_ns", *[p+"_ns" for p in POLICIES]]],
        "groups": [["device", "launch", "order", "policy", "primary_ns", "p95_ns", "worst_ns", "bridge_ns",
                    "features_ns", "transition_ns", "kernels_ns", "draw_sum_us", "draw_p95_us", "draw_max_us"]],
        "summary": [["device", "policy", "primary_ms", "p95_ms", "worst_ms", "bridge_ms", "draw_sum_ms"]],
        "paired": [["device", "baseline", "saving_pct", "min_pct", "max_pct", "wins", "p95_saving_pct",
                    "probe_us", "repay_replays", "passed"]],
    }
    films, stats, mac = {}, {}, {}
    for device in DEVICES:
        films[device], stats[device] = {}, {}
        groups, probes = [], []
        for launch in MODES:
            for film in (False, True):
                folder = root/(device if film else device+"Timing")/launch
                data = json.loads((folder/"trace.json").read_text())
                validate(data)
                require(data["trial"] == launch and data["film"] == film
                        and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong run")
                if film:
                    films[device][launch] = data["frames"]
                else:
                    if device == "Mac":
                        mac[launch] = data["fit"]
                    groups.extend(measure(device, launch, data, mac[launch], tables))
                    probes.append(data["probe_us"])
        for a, b in zip(*films[device].values()):
            require(a[1][:2] == b[1][:2] and a[2:4] == b[2:4], "capture geometry mismatch")
        for method in POLICIES:
            values = [median(g[method][i] for g in groups) for i in range(10)]
            summary = [round(values[0]/1e6, 4), round(values[1]/1e6, 4),
                       round(max(g[method][2] for g in groups)/1e6, 4), round(values[3]/1e6, 4),
                       round(values[7]/1000, 3) if values[7] else ""]
            tables["summary"].append([device, method, *summary])
            stats[device][method] = summary
        for base in POLICIES[:2]:
            pairs = [(g[base][0], g["basic"][0]) for g in groups]
            pct, lo, hi, wins = score(pairs)
            tail = score([(g[base][1], g["basic"][1]) for g in groups])[0]
            saving = median(a-c for a, c in pairs)
            repay = ceil(median(probes)*1000/saving) if saving > 0 else ""
            tables["paired"].append([device, base, pct, lo, hi, wins, tail, median(probes), repay,
                                     pct >= 5 and wins >= 10 and tail >= -5])
        print(device, stats[device]["basic"], tables["paired"][-2:])
    return tables, films, stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables, films, stats = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as stream:
            csv.writer(stream, lineterminator="\n").writerows(rows)
    if args.movie:
        from selection_movie import render
        render(args.root, args.movie, films, stats)
