"""Audit mine streaming, including the cost before each boundary crossing."""
import argparse
import csv
import json
from pathlib import Path
from statistics import mean

from grouping_report import p95
from mine_report import DEVICES
from shift_lab import MODES, START, compare, require, validate

ORDER = ("sync", "ahead", "ahead2", "sync2")


def read(path, mode, device, film, ahead):
    data = json.loads((path/mode/"trace.json").read_text())
    require(data["trial"] == mode and data["prefetch"] == ahead and data["film"] == film
            and data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong trace")
    validate(data)
    return data


def check_stream(ref, data):
    require(data["live"] == ref["live"] and data["markers"] == ref["markers"], "world drift")
    require((data["loaded"], data["evicted"], data["rebuilt"]) == (44, 38, 68), "route totals")
    require([r[:6] for r in data["frames"]] == [r[:6] for r in ref["frames"]], "paging drift")
    require(len(data["frames"]) == len(data["paging"]), "missing paging sample")
    hits = 0
    for frame, sample in zip(data["frames"], data["paging"]):
        t, hit, made, stale, stage, art, terrain, total, pending = sample
        require(t == frame[0] and 0 <= hit+stale <= frame[3] and min(hit, made, stale, stage, art, terrain) >= 0
                and made <= 1 and 0 <= pending <= 2 and max(stage, art, terrain) <= total <= frame[6],
                "invalid staging budget")
        if not data["prefetch"]:
            require(not (hit or made or stale or pending or stage), "control prefetched pages")
        hits += hit
    require(not data["prefetch"] or hits > 0, "prefetch never used")


def summary(rows):
    loads = [(f, p) for f, p in rows if f[3]]
    return [len(loads), sum(p[1] for f, p in rows), sum(p[2] for f, p in rows),
            sum(p[3] for f, p in rows), max(p[8] for f, p in rows),
            round(mean(p[7] for f, p in loads)), round(mean(f[6] for f, p in loads)),
            round(mean(f[7] for f, p in loads)), p95([f[7] for f, p in loads]),
            p95([f[6] for f, p in rows]), p95([f[7] for f, p in rows]), max(f[7] for f, p in rows),
            max(p[4] for f, p in rows), sum(p[5] for f, p in rows), sum(p[6] for f, p in rows),
            sum(f[7] for f, p in rows), sum(f[7] > 16667 for f, p in rows),
            sum(f[7] > 33333 for f, p in rows)]


def collect(root):
    tables = {
        "runs": [["device", "order", "policy", "setup_us", "loads", "hits", "prepared", "rejected",
                  "peak_staged", "crossing_sync_mean_us", "crossing_work_mean_us", "crossing_interval_mean_us",
                  "crossing_interval_p95_us", "work_p95_us", "interval_p95_us", "interval_max_us",
                  "stage_max_us", "scenery_sum_us", "terrain_sum_us", "route_us", "over_16ms67", "over_33ms33"]],
        "crossings": [["device", "order", "policy", "tick", "pages", "hits", "work_us", "interval_us",
                       "window_update_us", "staging_us", "scenery_us", "terrain_us"]],
        "restarts": [["device", "mode", "restored_tick", "restore_us", "restored_sha256", "final_sha256"]]
    }
    reference = None
    samples = {}
    for device in DEVICES:
        path = root/(device+"Timing")
        runs = {mode: read(path/"recovery", mode, device, False, mode != "resident")
                for mode in MODES if mode != "stream"}
        runs["stream"] = read(path/"sync", "stream", device, False, False)
        compare(runs)
        for mode, tick in START.items():
            r = runs[mode]
            tables["restarts"].append([device, mode, tick, r["recover_us"], r["loaded_digest"], r["markers"]["1800"]])
        if reference is None:
            reference = runs["stream"]
        for pos, name in enumerate(ORDER, 1):
            ahead = name.startswith("ahead")
            policy = name.rstrip("2")
            data = read(path/name, "stream", device, False, ahead)
            check_stream(reference, data)
            rows = list(zip(data["frames"], data["paging"]))
            samples.setdefault((device, policy), []).extend(rows)
            key = [device, pos, policy]
            tables["runs"].append([*key, data["setup_us"], *summary(rows)])
            for f, p in rows:
                if f[3]:
                    tables["crossings"].append([*key, f[0], f[3], p[1], f[6], f[7], p[7], *p[4:7]])
        for name in ORDER[:2]:
            check_stream(reference, read(root/device/name, "stream", device, True, name == "ahead"))
    tables["summary"] = [["device", "policy", *tables["runs"][0][4:], "crossings_over_10ms", "work_max_us"]]
    for (device, policy), rows in samples.items():
        tables["summary"].append([device, policy, *summary(rows),
                                  sum(f[3] > 0 and f[7] > 10000 for f, _ in rows), max(f[6] for f, _ in rows)])
    return tables, samples


def picture(root, device, arm, index):
    return root/device/arm/"stream"/f"{index:04d}.jpg"


def audit_images(root, device):
    from PIL import Image, ImageChops, ImageStat

    errors = []
    for i in range(300):
        with Image.open(picture(root, device, "sync", i)) as a, Image.open(picture(root, device, "ahead", i)) as b:
            require(a.size == b.size == (1280, 720), "capture dimensions")
            errors.append(mean(ImageStat.Stat(ImageChops.difference(a, b)).mean))
    return [device, errors.count(0), round(mean(errors), 5), round(max(errors), 5), errors.index(max(errors))]


def movie_frames(root, samples):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    values = {key: [(rows[i][0][6]+rows[i+300][0][6])/2000 for i in range(300)]
              for key, rows in samples.items()}
    for i in range(300):
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        frame = samples["Mac", "sync"][i][0]
        tick = frame[0]
        label(pen, (40, 35), "RIVENFJORD    /    DEEP SHIFT", 22, TEAL, True)
        label(pen, (38, 89), "Crossing chunk boundaries", 46, WHITE, True)
        label(pen, (1878, 41), f"TICK   {tick:04}   /   1800", 25, GREY, True, "rm")
        label(pen, (1878, 90), f"{frame[2]} active chunks     /     "+("1×" if i < 150 else "3×"), 29, WHITE, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*tick/1800, 130), fill=TEAL, width=4)
        for col, device in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[device], 30, WHITE, True)
            for y, arm, title, tint in ((194, "sync", "On demand", GOLD), (545, "ahead", "Prefetch", TEAL)):
                with Image.open(picture(root, device, arm, i)) as image:
                    canvas.paste(image.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+268, y+37), fill=BACKGROUND)
                label(pen, (x+10, y+19), title, 21, tint, True)
                label(pen, (x+255, y+19), f"{values[device, arm][i]:.2f} ms", 21, WHITE, True, "rm")
            # Plot the whole route so that spikes preceding a crossing remain visible.
            pen.rectangle((x, 897, x+599, 1002), fill="#102d36")
            for j, (f, _) in enumerate(samples[device, "sync"][:300]):
                if f[3]:
                    pen.line((x+2*j, 897, x+2*j, 1002), fill="#34545a", width=2)
            limit = max(max(values[device, arm]) for arm in ("sync","ahead"))
            for arm, tint in (("sync", GOLD), ("ahead", TEAL)):
                pen.line([(x+j*2, 1001-int(v*98/limit)) for j, v in enumerate(values[device, arm])],
                         fill=tint, width=2)
            pen.line((x+i*2, 897, x+i*2, 1002), fill=WHITE, width=3)
            label(pen, (x, 1039), f"Main thread   /   0–{limit:.1f} ms", 22, GREY)
            label(pen, (x+599, 1039), "Two runs per mode", 21, GREY, anchor="rm")
        yield canvas, 2

    canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
    pen = ImageDraw.Draw(canvas)
    label(pen, (80, 90), "RIVENFJORD    /    DEEP SHIFT", 25, TEAL, True)
    label(pen, (76, 182), "What changed at the 19 crossings?", 56, WHITE, True)
    label(pen, (80, 276), "On demand   →   Prefetch       /       Two runs in opposite order", 34, GOLD)
    for x, name in zip((80, 540, 1020, 1530), ("Device", "Crossing work", "Route p95 interval", "Ready pages")):
        label(pen, (x, 421), name, 32, GREY, True)
    for k, device in enumerate(DEVICES):
        y = 520+k*100
        label(pen, (80, y), NAMES[device], 36, WHITE, True)
        before, after = [summary(samples[device, arm]) for arm in ("sync", "ahead")]
        for x, idx in ((540, 6), (1020, 10)):
            label(pen, (x, y), f"{before[idx]/1000:.2f}  →  {after[idx]/1000:.2f} ms", 33, TEAL, True)
        label(pen, (1530, y), f"{after[1]} / 76", 34, TEAL, True)
    label(pen, (80, 866), "Crossing work averages the main-thread batch when new chunks enter the scene.", 29, GREY)
    label(pen, (80, 925), "Intervals include physics pacing. Measurements and video came from separate runs.", 29, GREY)
    yield canvas, 112


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    tables, samples = collect(args.root)
    tables["images"] = [["device", "identical", "mean_rgb_error", "worst_mean_rgb_error", "worst_frame"]]
    for device in DEVICES:
        tables["images"].append(audit_images(args.root, device))
    args.save.mkdir(parents=True, exist_ok=True)
    for name, rows in tables.items():
        with (args.save/(name+".csv")).open("w", newline="") as output:
            csv.writer(output, lineterminator="\n").writerows(rows)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie_frames(args.root, samples))


if __name__ == "__main__":
    main()
