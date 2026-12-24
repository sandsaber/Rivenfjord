"""Report matched timing groups and reject incorrect edit or publication histories."""
import argparse
import csv
import json
from pathlib import Path
from statistics import median

from journal_lab import MODES, validate
from mine_report import DEVICES
from rockfall_report import require


def audit(data, orders=None, read_mask=3):
    validate(data, orders)
    expected = [(0, True), (1, True), (3, True), (2, False), (5, True), (5, False), (4, False)]
    trace = data["trace"]
    require([(r[0], r[3]) for r in trace if len(r) == 4] == expected, "publication order")
    pending = set()
    for r in trace:
        item = tuple(r[:2])
        if len(r) == 3:
            require(item not in pending and r[1] > 0, "bad request")
            pending.add(item)
        else:
            require(item in pending, "unrequested result")
            pending.remove(item)
    require(not pending, "undrained job")
    if data["trial"] != "journal":
        return
    require(data["reads"] == [v for x in range(2) for y in (-1, 0) for z in range(2)
                              for v in (x, y, z, read_mask)], "missing input or halo")
    state = {}
    actual = []
    for k in range(0, len(data["regions"]), 16):
        event, tick, x, y, z, mask, *stamps = data["regions"][k:k+16]
        key = x, y, z
        old, new = stamps[:5], stamps[5:]
        require(old == state.get(key, [0]*5), "inconsistent previous revision")
        if tick == 6:
            want = [0 if event == 6 else event, 0, 0, 0, 0]
        else:
            want = [old[0]]+[event if mask & (1 << axis) else old[axis+1] for axis in range(4)]
        require(new == want, "wrong channel invalidation")
        state[key] = new
        actual.append((event, tick, key, mask))
    regions = [(x, 0, z) for x in range(2) for z in range(2)]
    writes = [(0, regions), (1, [(0, 0, 0)]), (2, regions[::2]), (3, regions[1::2]),
              (5, [(0, 0, 1)]), (6, [(1, 0, 1)]), (6, [(1, 0, 1)])]
    require(actual == [(i, t, key, 2 if t == 1 else 15)
                       for i, (t, keys) in enumerate(writes, 1) for key in keys], "wrong region or mask")


def load(root, device, film):
    runs = {}
    for mode in MODES:
        folder = root/(device if film else device+"Timing")/mode
        data = json.loads((folder/"trace.json").read_text())
        require(data["film"] is film and data["trial"] == mode and
                data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong run")
        audit(data)
        runs[mode] = data
    return runs


def rows_for(device, runs):
    for launch, mode in enumerate(MODES, 1):
        for group in runs[mode]["groups"]:
            order = "".join(r[0] for r in group)
            for arm, write, build, busy, cart, total, frames in group:
                yield dict(device=device, launch=launch, order=order, arm=arm, edits_us=write,
                           rebuild_us=build, busy_us=busy, cart_us=cart, total_us=total,
                           **{f"tick{i}_us": t for i, t in enumerate(frames, 1)})


def summarize(rows, device):
    groups = {}
    for row in rows:
        if row["device"] == device:
            key = row["launch"], row["order"]
            group = groups.setdefault(key, {})
            require(row["arm"] not in group, "duplicate timing")
            group[row["arm"]] = row
    require(len(groups) == 12 and all(set(g) == set("ABC") for g in groups.values()), "missing arm")

    def delta(column, a, b):
        return median(int(g[a][column])-int(g[b][column]) for g in groups.values())

    def cost(column, arm):
        return median(int(g[arm][column]) for g in groups.values())

    def p95(arm):
        intervals = sorted(int(g[arm][f"tick{i}_us"]) for g in groups.values() for i in range(1, 6))
        return intervals[56]  # Nearest rank over 60 physics intervals.

    tax = delta("edits_us", "B", "A")
    return dict(device=device, **{f"{arm}_{field}": cost(field, arm) for arm in "ABC"
                                for field in ("edits_us", "rebuild_us", "busy_us", "cart_us", "total_us")},
                **{f"{arm}_p95_us": p95(arm) for arm in "ABC"},
                write_tax_us=tax, write_equivalent_pct=round(100*tax/cost("rebuild_us", "A"), 2),
                collect_us=delta("total_us", "B", "A"), reuse_us=delta("total_us", "B", "C"),
                net_us=delta("total_us", "A", "C"),
                paired_gain_pct=round(100*median(1-int(g["C"]["total_us"])/int(g["A"]["total_us"])
                                                 for g in groups.values()), 3),
                wins=sum(int(g["C"]["total_us"]) < int(g["A"]["total_us"]) for g in groups.values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    parser.add_argument("--devices", nargs="+", choices=DEVICES, default=DEVICES)
    args = parser.parse_args()
    require(len(set(args.devices)) == len(args.devices), "repeated device")
    rows = [r for device in args.devices for r in rows_for(device, load(args.root, device, False))]
    stats = {device: summarize(rows, device) for device in args.devices}
    args.save.parent.mkdir(exist_ok=True, parents=True)
    for path, values in ((args.save, rows), (args.save.with_name("summary.csv"), list(stats.values()))):
        with path.open("w", newline="") as out:
            writer = csv.DictWriter(out, fieldnames=values[0], lineterminator="\n")
            writer.writeheader()
            writer.writerows(values)
    if args.movie:
        from journal_movie import render
        films = {device: load(args.root, device, True) for device in args.devices}
        args.movie.parent.mkdir(exist_ok=True, parents=True)
        render(args.root, args.movie, films, stats)


if __name__ == "__main__":
    main()
