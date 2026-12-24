"""Recompute the series conclusions using only the tracked measurement tables."""
import argparse
import csv
from itertools import permutations
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
DEVICES = ("Mac", "A16", "S26")
SCENES = ("castle", "mine")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def read(stage, table, **filters):
    path = HERE.parent/("rd04-"+stage)/(table+".csv")
    with path.open(encoding="utf-8") as source:
        rows = [r for r in csv.DictReader(source) if all(r[k] == v for k, v in filters.items())]
    require(rows, f"Missing data in {path.name} for {filters}")
    return rows


def one(*args, **kwargs):
    rows = read(*args, **kwargs)
    require(len(rows) == 1, "Expected a unique summary")
    return rows[0]


def matched(rows, key, arms):
    # The 4.4 file repeats order labels within a process. Each consecutive
    # group contains one row per arm in canonical order.
    size = len(arms)
    require(len(rows) == 12*size, "Incomplete comparison")
    result = []
    for pos in range(0, len(rows), size):
        block = rows[pos:pos+size]
        require([r[key] for r in block] == list(arms), "Missing or duplicate arm")
        ids = {tuple(r.get(k) for k in ("launch", "process", "sequence", "order")) for r in block}
        require(len(ids) == 1, "Crossed group boundary")
        result.append(dict(zip(arms, block)))
    return result


def compare(rows, a, b, field):
    values = []
    for group in rows:
        x, y = float(group[a][field]), float(group[b][field])
        require(x > 0 and y > 0, "Invalid clock")
        values.append(100*(x-y)/x)
    return median(values), sum(v > 0 for v in values)


def verify_early(device):
    rollout = matched(read("rollout", "groups", device=device), "path", ["scalar", "default", "control"])
    for metric in ("gate", "ore", "shards", "install", "frames", "sand", "gravel", "mass", "palette"):
        saving, wins = compare(rollout, "scalar", "default", metric+"_us")
        s = one("rollout", "summary", device=device, metric=metric, path="default")
        require(abs(saving-float(s["paired_saving_pct"])) < .001 and wins == int(s["wins"]), "Rollout drift")
    wet = matched(read("4-deck", "pairs", device=device), "arm", ["pinned", "dense", "active"])
    for group in wet:
        for name in ("net_ml", "erosion_tick", "shifts", "water_ml", "sump_sand", "sump_gravel"):
            require(group["dense"][name] == group["active"][name], "Different sediment outcome")
    require(compare(wet, "dense", "active", "elapsed_us")[1] == 0, "Wet scheduling decision changed")
    jobs = matched(read("5-dispatch", "groups", device=device), "mode", ["direct", "pair", "gpu", "packed"])
    for arm in ("pair", "gpu"):
        require(compare(jobs, "direct", arm, "total_us")[1] == 0, "Dispatch decision changed")
    audit = read("6-recovery", "audit", device=device)
    require([int(r["tick"]) for r in audit] == list(range(133, 541)), "Missing recovered tick")
    require(all(r[k] == "1" for r in audit for k in ("field", "probes", "forces", "bodies", "bed")),
            "Restart drift")
    require(audit[0]["fault_bodies"] == "0" and audit[10]["fault_field"] == "0", "Fault control failed")
    views = read("6-recovery", "subscriber", device=device)
    require([int(r["tick"]) for r in views] == list(range(241, 541)), "Subscriber gap")
    require(int(views[178]["clear_rows"]) == 0 and min(int(v["clear_rows"]) for v in views[179:]) >= 5,
            "Bypass regression")
    return int(views[-1]["water_ml"])


def results():
    require(any(r["private_pages"] == "15" and r["shared_pages"] == "3"
                for r in read("2e-purr", "panels")), "Page sharing control missing")
    table = [["device", "scene", "stage", "baseline", "candidate", "groups", "wins", "saving_pct",
              "p95_regression_pct", "opening_regression_pct", "timing_pass", "payload_saving_pct"]]
    for device in DEVICES:
        remaining = verify_early(device)
        require(remaining == int(one("6-recovery", "summary", device=device)["final_ml"]), "Water drift")
        for scene in SCENES:
            expected_bytes = None
            for stage, arms, candidate, select in [
                ("7-grouping", "ABC", "C", {}),
                ("7a-transient", "ACT", "T", {"baseline": "A"}),
                ("7b-faces", "FPH", "P", {"arm": "P"}),
                ("7b-faces", "FPH", "H", {"arm": "H"}),
            ]:
                faces = stage == "7b-faces"
                src = read(stage, "runs" if faces else "frames", device=device, scene=scene)
                groups = matched(src, "arm", arms)
                for process in ("0", "1"):
                    orders = [g[arms[0]]["order"] for g in groups if g[arms[0]]["process"] == process]
                    require(sorted(orders) == sorted("".join(p) for p in permutations(arms)), "Order bias")
                baseline = arms[0]
                gain, wins = compare(groups, baseline, candidate, "total_us")
                tail = -compare(groups, baseline, candidate, "p95_us")[0]
                opening = -compare(groups, baseline, candidate, "opening_us")[0]
                passed = gain >= 5 and wins >= 10 and tail <= 5 and opening <= 5
                summary = one(stage, "summary", device=device, scene=scene, **select)
                for key, value in [("gain_pct", gain), ("p95_regression_pct", tail),
                                   ("opening_regression_pct", opening), ("wins", wins)]:
                    require(abs(float(summary[key])-value) < .001, f"Summary mismatch in {stage} {key}")
                require(summary["timing_pass" if faces else "passed"] == str(passed), "Decision drift")
                field = "bytes" if faces else "face_bytes"
                if expected_bytes is None:
                    expected_bytes = int(src[0][field])
                require(all(int(g[baseline][field]) == expected_bytes for g in groups), "Full payload drift")
                reduction = compare(groups, baseline, candidate, field)[0]
                table.append([device, scene, "4."+stage.split("-")[0], baseline, candidate, len(groups), wins,
                              round(gain, 3), round(tail, 3), round(opening, 3), passed, round(reduction, 3)])
    return table


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    output = HERE/"comparisons.csv"
    computed = results()
    if args.write:
        with output.open("w", newline="", encoding="utf-8") as stream:
            csv.writer(stream, lineterminator="\n").writerows(computed)
    with output.open(encoding="utf-8") as stream:
        require(list(csv.reader(stream)) == [list(map(str, r)) for r in computed], "Stale comparisons")
    print(f"{len(computed)-1} comparisons checked, {sum(row[-2] for row in computed[1:])} timing passes")
