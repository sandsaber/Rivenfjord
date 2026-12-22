"""Reconcile both contact queues against the castle and the isolated chip fixture."""
import argparse
from collections import Counter
import json
from math import isfinite
from pathlib import Path
import subprocess

from debris_comparison import DEVICES, measure
from rockfall_report import require

MODES = {"base": "9.1b baseline", "rank": "Ranked hits", "filter": "Ranked + chip filter"}
OUTCOMES = {
    "actor": {"weaker", "replaced", "full", "evicted", "stale", "invalid", "busy", "capacity",
              "refused", "aborted", "published", "cancelled"},
    "pair": {"weaker", "replaced", "full", "stale", "accepted", "refused", "cancelled"},
}


def reconcile(data):
    probe = data["pair_probe"]
    filtered = data["filter_chips"]
    require(probe["hull"] and probe["clean"] and probe["picked"] == 6 and
            probe["crossed"] == [filtered, False, False] and probe["exceptions"] == int(filtered),
            "collision filter or picking failed")
    log = data["contact_log"]
    require(not log["dropped"], "contact trace overflow")
    counts, pending = Counter(), Counter()
    last = -1
    for tick, event, src, dst, generation, score in log["events"]:
        require(last <= tick <= data["end"] + data["drain"] and isfinite(score) and score > 0,
                "invalid contact record")
        last = tick
        queue, action = event.split("_")
        key = queue, src, dst, generation, score
        if action == "candidate":
            pending[key] += 1
        else:
            require(action in OUTCOMES[queue] and pending[key], "unmatched outcome")
            pending[key] -= 1
        counts[event] += 1
    require(not +pending and dict(counts) == log["counts"], "missing contact outcome")
    require(counts["actor_published"] + counts["pair_accepted"] == data["secondary_hits"],
            "secondary hit total disagrees")
    return dict(counts)


def compare(trials):
    common = None
    results = {}
    for key, data in trials.items():
        device, mode = key.split("-")[-2:]
        require(data["platform"] == DEVICES[device] and data["split_debris"]
                and data["control_contacts"] == (mode != "base")
                and data["filter_chips"] == (mode == "filter") and mode in MODES, "wrong mode")
        item = measure(data)
        signature = (data["revision"], item.pop("contacts"), item.pop("cuts"), item["pieces"])
        if common is None:
            common = signature
        require(common == signature, "different impact, opening counts or structural transfer")
        results[key] = dict(item, outcomes=reconcile(data), eligible_pairs=data["chip_pairs"],
                            filtered_pairs=data["chip_pairs"] if data["filter_chips"] else 0)
    require(all(f"{d}-{m}" in results for d in DEVICES for m in MODES), "incomplete comparison")
    return dict(revision=common[0], contacts=common[1], cuts=common[2], trials=results)


def movie(folder, output, trials, results):
    from PIL import Image, ImageDraw
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, View, header, label

    colors = [GOLD, "#97c9ff", TEAL]

    def footage(device):
        keys = [f"{device}-{mode}" for mode in MODES]
        views = [View(folder/k) for k in keys]
        for frame in range(0, 516, 2):
            slow = 172 <= frame < 222 or 300 <= frame < 394
            speed = "0.5×" if slow else "1×"
            canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
            draw = ImageDraw.Draw(canvas)
            header(draw, views[0].title, f"Secondary impacts    /    {speed}", frame, "09.1c")
            left = max(0, min(1, (frame-106)/54, (248-frame)/42))
            right = max(0, min(1, (frame-270)/44, (506-frame)/88))
            for col, key in enumerate(keys):
                x = 40 + col*618
                color = colors[col]
                data = trials[key]
                label(draw, (x, 184), list(MODES.values())[col], 34, color, True)
                canvas.paste(views[col].picture(frame, 602, 612, 1-.21*(left+right),
                                                330-134*right, 640-197*left+158*right), (x, 224))
                events = [e for e in data["contact_log"]["events"] if e[0] <= frame]
                hits = [e for e in events if e[1] in ("actor_published", "pair_accepted")]
                label(draw, (x, 884), f"{len(hits)} secondary hits", 31, WHITE, True)
                label(draw, (x+598, 884), f'{data["hosts"][frame]} bodies', 26, GREY, anchor="rm")
                last = "Waiting for a secondary hit"
                if hits:
                    tick, _, src, dst, *_ = hits[-1]
                    last = f"{tick}    {src}  →  {dst}"
                label(draw, (x, 944), last, 24, color)
            label(draw, (40, 1030), "Same four cuts and 20 direct pieces. Each run solves its own collapse at 60 Hz.", 28, GREY)
            yield canvas, 2 if slow else 1

    def summary():
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw, (62, 68), "RIVENFJORD    /    09.1c    +    CASTLE RECORDINGS", 25, TEAL, True)
        label(draw, (60, 154), "Which hits reached the castle?", 54, WHITE, True)
        cols = (60, 750, 1110, 1440, 1680)
        for x, name in zip(cols, ("Mode", "Wall hits / offers", "Other hits", "Pairs off", "Spire travel")):
            label(draw, (x, 264), name, 29, GREY, True)
        for i, device in enumerate(DEVICES):
            for j, mode in enumerate(MODES):
                key = f"{device}-{mode}"
                row = results[key]
                y = 345+86*(i*3+j)+30*i
                counts = Counter(row["outcomes"])
                draw.line((60, y-44, 1860, y-44), fill="#27424c", width=2)
                label(draw, (60, y), f"{device}    /    {MODES[mode]}", 32, colors[j], True)
                label(draw, (750, y), f'{counts["actor_published"]} / {counts["actor_candidate"]}', 36, WHITE, True)
                label(draw, (1110, y), str(counts["pair_accepted"]), 36, WHITE, True)
                label(draw, (1440, y), str(row["filtered_pairs"]), 36, WHITE, True)
                label(draw, (1680, y), f'{row["spire_m"]:.2f} m', 34,
                      "#ff907e" if row["spire_m"] < 1 else WHITE, True)
        label(draw, (60, 908), "Wall hits count published cuts. Other hits count accepted strikes on moving debris or terrain.", 29)
        label(draw, (60, 983), "Pairs off counts collision exclusions. Red marks a spire displacement below 1 m.", 27, GREY)
        return canvas

    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for device in DEVICES:
            for image, copies in footage(device):
                encoder.stdin.write(image.tobytes()*copies)
        card = summary().tobytes()
        for _ in range(180):
            encoder.stdin.write(card)
        encoder.stdin.close()
        if encoder.wait():
            raise RuntimeError("Movie encoding failed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    trials = {p.parent.name: json.loads(p.read_text()) for p in sorted(args.folder.glob("*/trace.json"))
              if p.parent.name.split("-")[-2:] in [[d, m] for d in DEVICES for m in MODES]}
    report = compare(trials)
    args.out.write_text(json.dumps(report, indent=2)+"\n")
    if args.movie:
        movie(args.folder, args.movie, trials, report["trials"])
    if any(item["failures"] or item["late"] for item in report["trials"].values()):
        raise SystemExit("Motion or timing checks failed. See the saved report.")
