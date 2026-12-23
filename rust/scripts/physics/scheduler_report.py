"""Audit scheduling decisions and compare frame tails and switching costs."""
import argparse
import csv
import json
from math import ceil
from pathlib import Path
from statistics import median

from rockfall_report import require
from scheduler_lab import ORDERS, SIDES, STEPS, validate
from support_report import DEVICES

POLICIES = ("a", "b", "c")
PATHS = ("cpu", "upload", "resident")
COLUMNS = "policy tick revision path switched host_us frame_us viewport_us queue_est_us queue_us decision_us".split()
FILES = [("batches.csv", ["device", "order", "side", *COLUMNS]),
         ("pressure.csv", "device order side step path switched host_us".split()),
         ("geometry.csv", "device side intact breach section pairs gpu_mae auto_mae".split())]


def still(root, device, k, policy, frame):
    return root/device/"abc"/"abc"/f"{(3*k+policy)*(STEPS//2)+frame:04d}.jpg"


def film_errors(root, device, k):
    from PIL import Image, ImageChops, ImageStat

    errors = [0., 0.]
    for i in range(STEPS//2):
        images = []
        for j in range(3):
            with Image.open(still(root, device, k, j, i)) as im:
                require(im.size == (1280, 720), "wrong capture resolution")
                images.append(im.crop((430, 180, 850, 560)).convert("RGB"))
        for j in range(2):
            diff = ImageChops.difference(images[0], images[j+1])
            errors[j] = max(errors[j], sum(ImageStat.Stat(diff).mean)/3)
    return [round(x, 5) for x in errors]


def collect(root):
    batches, pressure, geometry = [], [], []
    for device in DEVICES:
        counts = {}
        for order in ORDERS:
            data = json.loads((root/device/order/order/"trace.json").read_text())
            validate(data)
            require(data["trial"] == order and data["film"] == (order == "abc")
                    and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong run")
            for k, row in enumerate(data["runs"]):
                n = row["side"]
                require([s[0] for s in row["batches"]] == [p for p in order for _ in range(STEPS)],
                        "incorrect order")
                batches.extend([device, order, n, *s] for s in row["batches"])
                pressure.extend([device, order, n, i, *s] for i, s in enumerate(row["pressure"]))
                require(counts.setdefault(n, row["faces"]) == row["faces"], "different replay")
                if order == "abc":
                    geometry.append([device, n, *row["faces"], STEPS//2, *film_errors(root, device, k)])
    return batches, pressure, geometry


def expected_path(history, previous, gpu, draw, delay):
    # Independently reproduce the integer decision from the recorded prefix.
    if delay >= 16667:
        return "cpu"
    if len(history["cpu"]) < 4:
        return "cpu"
    reuse = gpu == "upload" and len(history["resident"]) >= 4 and len(history[gpu]) > 0
    if len(history[gpu]) < 4 and not reuse:
        return gpu

    def upper(path, field):
        values = sorted(r[field] for r in history[path][-9:])
        return values[len(values)//2]

    host = [upper(p, "host_us") for p in ("cpu", gpu)]
    score = [max(h, draw, upper(p, "frame_us")) for h, p in zip(host, ("cpu", gpu))]
    if reuse:
        score[1] = max(score[1], upper("resident", "frame_us"))
    score[1] += delay
    if max(score) <= 16667:
        score = [s + h//8 for s, h in zip(score, host)]
    if abs(score[0]-score[1]) <= max(100, min(score)//50):
        return "cpu" if previous == "cpu" else gpu
    return "cpu" if score[0] < score[1] else gpu


def check_trace(samples, policy):
    history = {p: [] for p in PATHS}
    resident, previous, delay = None, None, 0
    require(len(samples) == STEPS, "incomplete replay")
    for tick, row in enumerate(samples):
        path, revision = row["path"], row["revision"]
        require(row["tick"] == tick and revision == tick//8 and row["queue_est_us"] == delay,
                "wrong sequence or queue estimate")
        require(0 <= row["decision_us"] <= row["host_us"] and row["frame_us"] > 0
                and row["viewport_us"] >= 0 and row["queue_us"] >= 0, "invalid timing")
        gpu = "resident" if resident == revision else "upload"
        expected = "cpu" if policy == "a" else gpu
        if policy == "c":
            expected = expected_path(history, previous, gpu, row["viewport_us"], delay)
        require(path == expected, "wrong backend or stale GPU revision")
        changed = previous is not None and (previous == "cpu") != (path == "cpu")
        require(row["switched"] == int(changed), "incorrect transition count")
        if path != "cpu":
            resident = revision
            delay = row["queue_us"]
        else:
            require(row["queue_us"] == 0, "unexpected CPU queue")
            delay //= 2
        history[path].append(row)
        previous = path


def summarize(batches, pressure, geometry):
    faces, seen = {}, set()
    for device, side, a, b, c, pairs, left, right in geometry:
        n, counts = int(side), (int(a), int(b), int(c))
        require((device, n) not in seen and faces.setdefault(n, counts) == counts
                and min(counts) > 0 and int(pairs) == STEPS//2 and
                all(0 <= float(value) <= 3 for value in (left, right)), "different geometry")
        seen.add((device, n))
    require(seen == {(d, n) for d in DEVICES for n in SIDES}, "missing film")
    groups = {}
    for d, order, side, *sample in batches:
        require(len(sample) == len(COLUMNS), "bad sample")
        row = {k: v if k in ("path", "policy") else int(v) for k, v in zip(COLUMNS, sample)}
        groups.setdefault((d, order, int(side), row["policy"]), []).append(row)
    keys = {(d, o, n) for d in DEVICES for o in ORDERS for n in SIDES}
    require(groups.keys() == {(*k, p) for k in keys for p in POLICIES}, "missing control")
    for key, samples in groups.items():
        check_trace(samples, key[-1])
    probes = set()
    for d, order, side, step, path, switched, host in pressure:
        n, i = int(side), int(step)
        key = (d, order, n, i)
        was_gpu = groups[d, order, n, "c"][-1]["path"] != "cpu"
        require(key not in probes and path == ("upload" if i%2 else "cpu") and
                int(switched) == int(i > 0 or was_gpu) and int(host) > 0, "pressure check failed")
        probes.add(key)
    require(probes == {(*k, i) for k in keys for i in range(6)}, "missing pressure probe")
    stats = {}
    print("Device   Side Policy  Host   Frame     P95   CPU  Send Reuse Switches Decision us")
    for d in DEVICES:
        for n in SIDES:
            for p in POLICIES:
                flat = [r for o in ORDERS for r in groups[d, o, n, p]]
                frames = sorted(r["frame_us"] for r in flat)
                host = median(r["host_us"] for r in flat)/1000
                frame, tail = median(frames)/1000, frames[ceil(.95*len(frames))-1]/1000
                counts = [sum(r["path"] == path for r in flat) for path in PATHS]
                changes = sum(r["switched"] for r in flat)
                decision = median(r["decision_us"] for r in flat)
                stats[d, n, p] = host, frame, tail
                print(f"{d:8} {n:4} {p:5} {host:6.3f} {frame:7.3f} {tail:7.3f}",
                      *(f"{v:4}" for v in counts), f"{changes:5} {decision:10.1f}")
    print("Device   Side  Matched switches   Median extra host us")
    for d in DEVICES:
        for n in SIDES:
            extra = []
            for o in ORDERS:
                for r in groups[d, o, n, "c"]:
                    if not r["switched"]:
                        continue
                    control = "a" if r["path"] == "cpu" else "b"
                    fixed = groups[d, o, n, control][r["tick"]]
                    if r["path"] == fixed["path"]:
                        extra.append(r["host_us"] - fixed["host_us"])
            print(f"{d:8} {n:4} {len(extra):12}", median(extra) if extra else "n/a")
    return stats, groups, faces


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("--save", type=Path)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    if (args.source/"Mac").is_dir():
        tables = collect(args.source)
    else:
        if args.save or args.movie:
            parser.error("Export requires raw captures")
        tables = []
        for name, header in FILES:
            with (args.source/name).open() as stream:
                reader = csv.reader(stream)
                require(next(reader) == header, "wrong CSV header")
                tables.append(list(reader))
    stats, groups, faces = summarize(*tables)
    if args.save:
        args.save.mkdir(exist_ok=True, parents=True)
        for (name, header), table in zip(FILES, tables):
            with (args.save/name).open("w", newline="") as stream:
                writer = csv.writer(stream, lineterminator="\n")
                writer.writerow(header)
                writer.writerows(table)
    if args.movie:
        from scheduler_movie import render
        render(args.source, args.movie, stats, groups, faces)


if __name__ == "__main__":
    main()
