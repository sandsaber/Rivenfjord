"""Audit E5 wire frames and applied poses against the uninterrupted Jolt process."""
import argparse
import csv
from hashlib import sha256
import json
from math import dist
from pathlib import Path

from bridge_rejoin import SAVE, TRIALS, WORLD, validate
from rejoin_report import lines
from rockfall_report import require
from stream_report import DEVICES


def audit(root, devices=DEVICES):
    log = root/"restart"
    stop = json.loads((log/"stop.json").read_text())
    require(stop["signal"] == 9 and stop["fresh_process"], "missing process replacement")
    require(int((log/"parked").read_text()) == SAVE, "wrong crash boundary")
    raw = lines(root/"reference", "reference")
    before, after, cold = (lines(log, mode) for mode in ("stop", "resume", "cold"))
    require(len(raw) == 300 and len(before) == SAVE and before+after == raw, "replay drift")
    require(len(cold) == len(after) and cold[0] == after[0], "invalid cold control")
    frames = [json.loads(packet) for packet in raw]
    digests = [sha256(packet).hexdigest() for packet in raw]
    rows = [["tick", "bodies", "contact_pairs", "centre_drop_mm", "cold_max_mm", "packet_sha256"]]
    for t, frame in enumerate(frames):
        require(frame["tick"] == t and frame["world"] == WORLD and frame["geometry"] == frames[0]["geometry"],
                "wrong tick, world or geometry")
        bodies = frame["bodies"]
        require(frame["released"] == (None if t < 159 else 159) and len(bodies) == (0 if t < 159 else 19),
                "missing or repeated handoff")
        require((frame["pressure"] > 1600000) == (t >= 159), "unexpected pressure")
        for i, body in enumerate(bodies, 1):
            require(body["key"] == {"id": i, "generation": 1} and body["tick"] == t, "wrong owner")
        if t == 159:
            require(abs(bodies[-1]["linear"][0]-8.5/3) < 1e-4, "lost cart velocity")
        if t == SAVE:
            require(frame["contacts"] and bodies[9]["linear"][1] < -1 and 14 < bodies[9]["position"][1] < 27,
                    "no contact during the fall")
        error = ""
        if t >= SAVE:
            control = json.loads(cold[t-SAVE])
            require(control["tick"] == t and [b["key"] for b in control["bodies"]] ==
                    [b["key"] for b in bodies], "wrong cold ownership")
            error = max(dist(a["position"], b["position"]) for a, b in zip(bodies, control["bodies"]))
            error = round(1000*error, 6)
        drop = round((28-bodies[9]["position"][1])*1000, 3) if bodies else 0
        rows.append([t, len(bodies), len(frame["contacts"]), drop, error, digests[t]])
    require(rows[-1][3] > 3000, "missing fall")
    clients = [["device", "version", "role", "states", "lost", "joined", "attempts", "film_gap_us",
                "max_pose_error_m"]]
    for role, device in enumerate(devices, 1):
        for trial in TRIALS:
            path = root/device/trial
            data = json.loads((path/"trace.json").read_text())
            validate(data)
            require(data["role"] == role and data["trial"] == trial and
                    data["platform"] == ("macOS" if role == 1 else "Android"), "wrong client")
            photos = list(range(0, 300, 2))
            if trial == "restart":
                photos.insert(SAVE//2, -1)
            require(data["photos"] == (photos if data["film"] else []), "bad photo sequence")
            for t, _, digest, _, _, cart in data["frames"]:
                row = frames[t]
                x = row["cart_x"] if not row["bodies"] else row["bodies"][-1]["position"][0]
                require(digests[t] == digest and abs(cart-x) < 1e-5, "receipt or cart mismatch")
            if trial == "restart":
                clients.append([device, data["version"].split("-")[0], role, len(data["frames"]),
                                data["lost"], data["joined"], data["attempts"], data["gap_us"],
                                max(r[4] for r in data["frames"])])
    return clients, rows


def movie(root, clients, rows):
    from PIL import Image, ImageDraw
    from mine_movie import NAMES
    from rockfall_movie import BACKGROUND, GOLD, GREY, TEAL, WHITE, label

    for t in [*range(0, SAVE, 2), SAVE-1, *range(SAVE, 300, 2)]:
        lost = t == SAVE-1
        canvas = Image.new("RGB", (1920, 1080), BACKGROUND)
        pen = ImageDraw.Draw(canvas)
        label(pen, (40, 35), "RIVENFJORD    /    E5     +     JOLT SERVER", 22, TEAL, True)
        title = "One 10 t cart, three live clients"
        if t >= 159:
            title = "The right bearing fails. Jolt takes over 19 bodies."
        if lost:
            title = "Server killed. Clients hold the last confirmed step."
        if t >= SAVE:
            title = "A new process restores contact and all clients rejoin"
        if t >= 230:
            title = "The same fall continues on both Godot versions"
        label(pen, (38, 89), title, 39, WHITE, True)
        label(pen, (1880, 35), f"STEP   {t:03}", 22, GREY, True, "rm")
        label(pen, (1880, 89), "OFFLINE" if lost else ("RECONNECTED" if t >= SAVE else "CONNECTED"),
              26, GOLD if lost else TEAL, True, "rm")
        pen.line((40, 130, 1880, 130), fill="#27424c", width=4)
        pen.line((40, 130, 40+1840*(t+1)/300, 130), fill=TEAL, width=4)
        for marker in (159, SAVE):
            x = 40+1840*marker/300
            pen.line((x, 121, x, 139), fill=GOLD, width=4)
        for col, dev in enumerate(DEVICES):
            x = 40+620*col
            label(pen, (x, 165), NAMES[dev], 29, WHITE, True)
            label(pen, (x+598, 165), "Godot "+clients[col+1][1], 21, GREY, True, "rm")
            for y, mode, text, color in [(195, "reference", "CONTINUOUS", TEAL),
                                          (550, "restart", "SERVER RESTART", GOLD)]:
                # The reference is sampled at even ticks. Hold step 202
                # while the disconnected clients display their own step 203.
                i = t//2 + int(mode == "restart" and t >= SAVE-1)
                with Image.open(root/dev/mode/f"{i:04d}.jpg") as pic:
                    require(pic.size == (1280, 720), "wrong viewport")
                    canvas.paste(pic.resize((600, 338), Image.Resampling.LANCZOS), (x, y))
                pen.rectangle((x, y, x+193, y+34), fill=BACKGROUND)
                label(pen, (x+10, y+17), text, 18, color, True)
        r = rows[t+1]
        panels = [("MOVING BODIES", str(r[1])), ("CONTACT PAIRS", str(r[2])),
                  ("CENTRE DROP", f"{r[3]/1000:.2f} m"), ("MATCHED STEPS", f"{300 if t == 298 else t+1} / 300")]
        for i, (name, value) in enumerate(panels):
            label(pen, (40+465*i, 940), name, 21, TEAL, True)
            label(pen, (40+465*i, 1000), value, 39, WHITE, True)
        yield canvas, {0: 24, 160: 24, SAVE-1: 40, SAVE: 40, 298: 36}.get(t, 3 if 158 <= t <= 272 else 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--save", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    clients, rows = audit(args.root)
    args.save.mkdir(parents=True, exist_ok=True)
    for name, table in (("clients", clients), ("steps", rows)):
        with (args.save/(name+".csv")).open("w", newline="") as out:
            csv.writer(out, lineterminator="\n").writerows(table)
    if args.movie:
        from nav_movie import encode
        args.movie.parent.mkdir(parents=True, exist_ok=True)
        encode(args.movie, movie(args.root, clients, rows), fps=20)


if __name__ == "__main__":
    main()
