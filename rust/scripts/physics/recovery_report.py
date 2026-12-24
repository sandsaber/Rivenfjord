"""Compare uncaptured recovery with the reference and the matching recordings."""
import argparse
import csv
from pathlib import Path

from mine_report import DEVICES
from recovery_lab import TRIALS, compare, read_runs, require, signature


def collect(root):
    tables = {
        "summary": [["device", "stop", "publish_us", "restore_us", "replay_us", "anchor_bytes",
                     "journal_bytes", "save_bytes", "full_bytes", "first_contact", "erosion",
                     "excavated", "final_ml", "patch_bytes", "full_view_bytes", "saved_pct"]],
        "subscriber": [["device", "tick", "patch_bytes", "full_bytes", "sand", "gravel",
                        "water_ml", "flux_ml", "bypass", "lane_grains", "clear_rows"]],
        "audit": [["device", "tick", "field", "probes", "forces", "bodies", "bed",
                   "fault_field", "fault_probes", "fault_forces", "fault_bodies", "fault_bed"]],
    }
    for device in DEVICES:
        runs = read_runs(root/(device+"Timing"))
        films = read_runs(root/device)
        for group, film in ((runs, False), (films, True)):
            contact = compare(group)
            for name in TRIALS:
                r = group[name]
                require(r["film"] == film and r["platform"] == ("macOS" if device == "Mac" else "Android"),
                        "unexpected source")
                require(r["checks"] == runs[name]["checks"] and r["views"] == runs[name]["views"]
                        and signature(r["live"]) == signature(runs[name]["live"]), "capture drift")
        ref, interrupted, resumed, fault, _ = [runs[n] for n in TRIALS]
        wire = resumed["wire"]
        patched = sum(r[0] for r in wire)
        total = sum(r[1] for r in wire)
        last = resumed["live"][-1][0]
        tables["summary"].append([
            device, interrupted["stop"], interrupted["publish_us"], resumed["restore_us"], resumed["replay_us"],
            interrupted["anchor_bytes"], interrupted["log_bytes"], interrupted["save_bytes"],
            interrupted["full_bytes"], contact, last[2], sum(last[8:10]), last[18], patched, total,
            round(100*(1-patched/total), 2)])
        for tick, (length, full, _) in enumerate(wire, 241):
            state = ref["live"][tick-1][0]
            tables["subscriber"].append([device, tick, length, full, *state[6:8], state[18], state[21], int(sum(state[8:10]) > 0),
                                          *resumed["cover"][tick-241]])
        broken = {r[0]: r[1:] for r in fault["checks"]}
        for expected, actual in zip(ref["checks"][11:], resumed["checks"]):
            tick = expected[0]
            match = [int(x == y) for x, y in zip(expected[1:], actual[1:])]
            negative = [int(x == y) for x, y in zip(expected[1:], broken[tick])] if tick in broken else [""]*5
            tables["audit"].append([device, tick, *match, *negative])
    return tables


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", required=True, type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables = collect(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(rows)
    if args.movie:
        from recovery_movie import render
        render(args.root, args.movie, tables["summary"][1:], tables["subscriber"][1:])
