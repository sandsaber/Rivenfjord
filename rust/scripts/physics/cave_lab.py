"""Cross a cave seam, interrupt a fall, evict the shaft and reload both pages."""
import argparse
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import threading

import gallery
from rockfall import configure_scene, export
from rockfall_report import require

PACKAGE = "org.rivenfjord.rift"
OPTIONS = ["--rift-lab"]
MODES = ("resident", "stream", "interrupt", "resume")
STOP = 64
PROBES = (2, 30, 60, 64, 100, 180, 280, 360, 450, 528, 600)


def install(demo):
    configure_scene(demo, "res://tools/cave_lab.tscn")


def receive(conn, folder, trial, film, trials, frames, timeout, device):
    conn.settimeout(timeout)
    conn.sendall(bytes([trials.index(trial), film]))
    header = bytearray()
    while len(header) < 4:
        part = conn.recv(4-len(header))
        require(part, "truncated process header")
        header.extend(part)
    pid = struct.unpack("<I", header)[0]
    require(pid > 0, "missing process")
    stop = threading.Event()
    samples = []

    def memory():
        cmd = (["adb", "-s", device, "shell", "ps", "-p", str(pid), "-o", "RSS"]
               if device else ["ps", "-o", "rss=", "-p", str(pid)])
        while not stop.is_set():
            try:
                result = subprocess.run(cmd, capture_output=True, timeout=4, text=True)
                values = result.stdout.split()
                if result.returncode == 0 and values and values[-1].isdigit():
                    samples.append(int(values[-1]))
            except subprocess.TimeoutExpired:
                break
            stop.wait(.15)

    reader = threading.Thread(target=memory)
    if not film:
        reader.start()
    try:
        data = gallery.receive(conn, folder, trial, film, trials, frames, timeout, greeted=True)
    finally:
        stop.set()
        if not film:
            reader.join()
    data["rss_kib"] = samples
    return data


def ledger(row):
    t, upper, transit, lower, capacity, dry, side, regions, path, digest = row
    opened = 60 <= t < 100 or t >= 180
    require(regions == 7-int(opened) and path == int(opened), "cavity connectivity drift")
    require(min(upper, transit, lower) >= 0 and side == 32_500_000 and dry == 0, "leak into control")
    require(upper+transit+lower == 135_625_000, "lost or duplicated volume")
    require(capacity == 58_750_000 and lower <= capacity, "ceiling exceeded")
    require((lower > 0) == (t >= 67) and (t >= 60 or not transit), "early or late arrival")
    require(len(digest) == 64, "missing state")
    if t == STOP:
        require(transit > 0 and lower == 0, "no falling water at crash")
    if t == 600:
        require(lower == capacity and upper > 0, "no upstream remainder")


def validate(data):
    mode = data["trial"]
    start, end = (STOP if mode == "resume" else 0), (STOP if mode == "interrupt" else 600)
    require(not data["failed"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid run")
    require([r[0] for r in data["rows"]] == list(range(start+1, end+1)), "missing tick")
    for row in data["rows"]:
        ledger(row)
    samples = data["samples"]
    require([s[0] for s in samples] == list(range(start+2, end+1, 2)), "missing batch")
    for _, solve, dt, mask, loads, evictions in samples:
        require(0 < solve <= dt and 0 <= loads <= 1, "bad timers or jump")
        if mode == "resident":
            require(mask == 63 and not evictions, "resident lost a page")
        else:
            require(mask in (15, 30, 60, 56), "wrong residency")
    if mode in ("stream", "resume"):
        require(samples[-1][3] == 15 and samples[-1][5] == 10, "missing return trip")
    expected = []
    for t in PROBES:
        if start < t <= end:
            floor = 7500 if t < 60 or 100 <= t < 180 else 1000
            if mode != "resident" and t in (280, 450):
                floor = -1
            expected.append([t, floor, floor])
    require(data["rays"] == expected, "seam collider changed or survived eviction")
    if mode == "interrupt":
        require(data["staged"] and data["stop"] == ("SIGKILL" if data["platform"] == "macOS" else "force-stop"),
                "missing process stop")
    if not data["film"] and mode in MODES[:2]:
        require(len(data["rss_kib"]) >= 2 and min(data["rss_kib"]) > 0, "missing RSS samples")
    return [mode, end, samples[-1][5], len(data["rss_kib"])]


def load(root, film):
    runs = {}
    for mode in MODES:
        if film and mode == "stream":
            continue
        data = json.loads((root/mode/"trace.json").read_text())
        require(data["trial"] == mode and data["film"] == film, "wrong mode")
        validate(data)
        runs[mode] = data
    reference = runs["resident"]["rows"]
    if not film:
        require(runs["stream"]["rows"] == reference, "paging changed the state")
    require(runs["interrupt"]["rows"]+runs["resume"]["rows"] == reference, "recovery diverged")
    require(runs["resume"]["loaded_digest"] == reference[STOP-1][-1], "wrong save")
    require(len({r[1] for r in reference[99:179]}) == 1 and reference[119][2] == 0,
            "water crossed the plug")
    return runs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--device")
    group.add_argument("--export", action="store_true")
    parser.add_argument("--listen-port", type=int, default=42910)
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    if args.export:
        require(not args.output.exists(), "choose a fresh APK path")
        export(args.godot, args.output, install, PACKAGE, "Rift", OPTIONS)
        return
    with tempfile.TemporaryDirectory() as profile:
        for mode in MODES:
            if args.film and mode == "stream":
                continue
            frames = {"interrupt": STOP, "resume": 600-STOP}.get(mode, 600)
            gallery.run(args, mode, MODES, frames, install, PACKAGE, OPTIONS, validate, profile=profile,
                        interrupt=mode == "interrupt", rendered=True, timeout=300, quit_after=9000,
                        receiver=receive)
    load(args.output, args.film)


if __name__ == "__main__":
    main()
