"""Check the direct cuts before comparing baseline and split debris recordings."""
import argparse
import json
from pathlib import Path
import subprocess

from publication_report import timeline
from rockfall_report import analyze, require

DEVICES = {"Mac": "macOS", "A16": "Android"}
MODES = ("base", "split")


def measure(data):
    audit = analyze(data)
    schedule = timeline(data)
    require(not data["control"] and data["workers"] == 4, "unexpected fixture")
    require(data["offsets"] == [8, 14, 34, 22], "different commit targets")
    hosts = data["hosts"]
    require(len(hosts) == 516 and all(isinstance(n, int) and 0 <= n <= 128 for n in hosts), "bad host series")
    rows = data["direct"]
    require([r["source"] for r in rows] == list(schedule["direct"]), "wrong direct hits")
    cuts = []
    for row in rows:
        event = schedule["direct"][row["source"]]
        require(row["frame"]+1 == event["commit"], "misaligned hit")
        require(0 < row["pieces"] <= (5 if data["split_debris"] else 16), "piece limit")
        require(0 <= row["chips"] <= 64, "chip budget")
        source = next(t for t in event["transfers"] if t[0] == row["source"])
        require(0 < row["samples"] <= source[1] and row["retained"] >= 0, "invalid sample count")
        # Exclude only the direct subdivision. Preserve the structural body count.
        transfers = [(name, samples, bodies - (row["pieces"] if name == row["source"] else 0))
                     for name, samples, bodies, lost in event["transfers"]]
        require(all(count >= 0 for _, _, count in transfers), "missing physical pieces")
        cuts.append([row["source"], row["samples"], row["retained"], event["members"], transfers])
    return dict(pieces=sum(r["pieces"] for r in rows), chips=sum(r["chips"] for r in rows),
                peak_hosts=max(hosts), secondary_hits=data["secondary_hits"], cuts=cuts,
                spire_m=audit["endpoint_m"], failures=audit["failures"], late=schedule["late"],
                contacts=audit["first_four_hash"])


def compare(trials):
    reference = None
    results = {}
    for key, data in trials.items():
        device, mode = key.split("-")[-2:]
        require(data["platform"] == DEVICES[device] and mode in MODES
                and data["split_debris"] == (mode == "split"), "mislabeled trial")
        item = measure(data)
        signature = (data["revision"], item["contacts"], item.pop("cuts"))
        if reference is None:
            reference = signature
        require(signature == reference, "contact, material or structural release changed")
        results[key] = item
    for device in DEVICES:
        base, split = (results[f"{device}-{mode}"] for mode in MODES)
        require(split["pieces"] < base["pieces"], "no reduction in direct pieces")
    return dict(revision=reference[0], cuts=reference[2], trials=results)


def movie(folder, output, trials, results):
    from PIL import Image, ImageDraw
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, View, header, label

    def frames(device):
        keys = [f"{device}-{mode}" for mode in MODES]
        views = [View(folder/k) for k in keys]
        require(not any(results["trials"][k]["late"] for k in keys), "late cut in synchronized film")
        title = views[0].title
        for frame in range(0, 516, 2):
            canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
            draw = ImageDraw.Draw(canvas)
            slow = 174 <= frame < 228 or 304 <= frame < 376
            header(draw, title, "Local Jolt    /    0.5×" if slow else "Local Jolt    /    1×",
                   frame, stage="09.1b")
            for i, key in enumerate(keys):
                x = 40 + i*930
                color = (GOLD, TEAL)[i]
                label(draw, (x, 178), ("Baseline", "Split debris")[i], 34, color, True)
                label(draw, (x+910, 178), f'{trials[key]["hosts"][frame]} debris bodies', 29, WHITE, True, "rm")
                # Pan to Beacon, then follow the opposite roof through the fifth hit.
                beacon = max(0, min(1, (frame-128)/46, (252-frame)/36))
                raven = max(0, min(1, (frame-270)/40, (458-frame)/72))
                zoom = 1 - .45*beacon - .38*raven
                image = views[i].picture(frame, 910, 570, zoom, 320-95*raven, 640-220*beacon+175*raven)
                canvas.paste(image, (x, 215))
                events = [r for r in trials[key]["direct"] if r["frame"] < frame]
                pieces = sum(r["pieces"] for r in events)
                chips = sum(r["chips"] for r in events)
                label(draw, (x, 846), f"{pieces} physical pieces", 36, WHITE, True)
                label(draw, (x+910, 846), f"{chips} local chips", 36, color, True, "rm")
                draw.rounded_rectangle((x, 900, x+910, 916), radius=7, fill="#233942")
                if pieces:
                    draw.rounded_rectangle((x, 900, x+910*pieces/44, 916), radius=7, fill=color)
            label(draw, (40, 980), "Direct hits only    /    The bars count physical pieces. Local chips carry no mass.", 29)
            label(draw, (40, 1031), "The live body count includes secondary damage and counts a joined structure once.", 25, GREY)
            yield canvas, 2 if slow else 1

    def summary():
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        draw = ImageDraw.Draw(canvas)
        label(draw, (62, 70), "RIVENFJORD    /    09.1b    +    FOUR DIRECT CUTS", 25, TEAL, True)
        label(draw, (60, 161), "Same material, fewer physical pieces", 58, WHITE, True)
        total = sum(row[1] for row in results["cuts"])
        label(draw, (62, 249), f"{total:,} solid samples in each run. Structural releases counted separately.", 33, GREY)
        for x, name in zip((60, 640, 945, 1280, 1650), ("Recording", "Direct pieces", "Local chips", "Peak bodies", "Spire travel")):
            label(draw, (x, 364), name, 29, GREY, True)
        for n, key in enumerate(f"{device}-{mode}" for device in DEVICES for mode in MODES):
            item = results["trials"][key]
            y = 456 + n*111
            color = TEAL if key.endswith("split") else GOLD
            draw.line((60, y-53, 1860, y-53), fill="#27424c", width=2)
            label(draw, (60, y), key.replace("A16", "Galaxy A16").replace("-base", "   /   Baseline").replace("-split", "   /   Split"), 37, color, True)
            for x, field in zip((640, 945, 1280), ("pieces", "chips", "peak_hosts")):
                label(draw, (x, y), str(item[field]), 42, WHITE, True)
            label(draw, (1650, y), f'{item["spire_m"]:.2f} m', 38, "#ff907e" if item["spire_m"] < 1 else WHITE, True)
        label(draw, (60, 917), "The spire must move at least 1 m after the fifth hit. Red marks a missed threshold.", 31)
        label(draw, (60, 996), "Independent simulations at 60 Hz. Playback follows simulation time. Capture affects frame rate.", 28, GREY)
        return canvas

    cmd = ["ffmpeg", "-v", "error", "-n", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", "1920x1080",
           "-framerate", "30", "-i", "-", "-c:v", "libx264", "-crf", "17", "-pix_fmt", "yuv420p",
           "-movflags", "+faststart", str(output)]
    with subprocess.Popen(cmd, stdin=subprocess.PIPE) as encoder:
        for device in DEVICES:
            for image, copies in frames(device):
                encoder.stdin.write(image.tobytes()*copies)
        card = summary().tobytes()
        for _ in range(165):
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
              if p.parent.name in {f"{prefix}{dev}-{mode}" for prefix in ("", "repeat-", "first-")
                                   for dev in DEVICES for mode in MODES}}
    report = compare(trials)
    args.out.write_text(json.dumps(report, indent=2)+"\n")
    if args.movie:
        movie(args.folder, args.movie, trials, report)
    if any(item["failures"] or item["late"] for item in report["trials"].values()):
        raise SystemExit("Motion or timing checks failed. See the saved report.")
