"""Replay a flooded rail cutting with three brush update policies."""
import argparse
import json
import os
from pathlib import Path

import gallery
from cave_lab import receive
from rockfall import configure_scene, export
from rockfall_report import require

PACKAGE = "org.rivenfjord.coupled"
OPTIONS = ["--coupled-mine"]
MODES = ("full", "independent", "shared", "dispatch")
EDITS = {12: 48, 24: 48, 48: 36, 60: 36, 62: 0, 150: 32, 300: 4, 346: 56,
         362: 56, 396: 32, 422: 32, 458: 112}


def install(demo):
    configure_scene(demo, "res://tools/mine_updates.tscn")


MASKS = {12: 4, 24: 20, 48: 5, 60: 5, 150: 80, 300: 80, 346: 48, 362: 48,
         396: 1280, 422: 1280, 458: 768}
ROUTES = {10: 23, 14: 23, 26: 32, 46: 16, 50: 16, 64: 16, 146: 48, 154: 48, 302: 48,
          330: 48, 344: 40, 348: 40, 364: 40, 394: 80, 424: 80, 450: 80, 460: 72, 478: 72}
BLOCKED = {10, 46, 50, 330, 344, 348, 450}


def dispatch(cycles):
    orders = set()
    for cycle in cycles:
        order = tuple(policy for policy, _ in cycle)
        require(sorted(order) == [0, 1, 2], "incomplete dispatch comparison")
        orders.add(order)
        for _, times in cycle:
            require([n for _, n in times] == [n*32 for n in EDITS.values()], "wrong replica count")
            require(all(t > 0 for t, _ in times), "timer resolution")
    require(len(orders) == len(cycles) == 6, "unbalanced order")


def validate(data):
    require(not data["failed"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid run")
    mode = data["trial"]
    require(mode in MODES, "unknown policy")
    if mode == "dispatch":
        dispatch(data["cycles"])
        return len(data["cycles"])
    rows, frames = data["live"], data["frames"]
    require(len(rows) == 480 and len(frames) == 240, "truncated replay")
    removed = 0
    for tick, row in enumerate(rows, 1):
        removed += EDITS.get(tick, 0)
        require(len(row) == 14 and row[:2] == [tick, removed], "wrong cut")
        require(min(row[10:]) >= 0 and sum(row[10:]) == 53_760_000, "water loss")
        for i, release in ((2, 300), (4, 422)):
            height = max(0, 3200-9810*max(0, tick-release)**2//1800)
            require(row[i:i+2] == [release if tick >= release else 0, height], "roof trajectory")
        if tick < 362:
            require(row[7] == row[13] == 0, "leak into side gallery")
    require(rows[299][6] > 0 and 0 <= rows[329][6] < rows[299][6] and rows[361][7] > 0,
            "missing flow before collapse, restriction or bypass")
    for t, frame in enumerate(frames, 1):
        tick = 2*t
        mask = MASKS.get(tick, 0)
        if mask and mode == "full":
            mask = 65535
        require(frame[:4] == [tick, EDITS.get(tick, 0), mask, bin(mask).count("1")], "page mask")
        require(min(frame[4:]) >= 0 and frame[6] > 0 and frame[7] > 0, "bad timing")
    expected = [[t, z, t not in BLOCKED, t not in BLOCKED] for t, z in ROUTES.items()]
    require([r[:4] for r in data["probes"]] == expected, "Jolt clearance")
    if data["film"]:
        checks = sorted(set(EDITS) | {312, 328, 434, 450, 480})
        require([t for t, _, _ in data["audit"]] == checks, "missing geometry audit")
        require(all(len(a) == len(b) == 64 for _, a, b in data["audit"]), "missing digest")
    else:
        require(data["rss_kib"] and min(data["rss_kib"]) > 0, "missing RSS samples")
    return sum(row[3] for row in frames), len(data["rss_kib"])


def load(root, device, film):
    runs = {}
    for mode in MODES[:3] if film else MODES:
        folder = root/(device if film else device+"Timing")
        data = json.loads((folder/mode/"trace.json").read_text())
        require(data["trial"] == mode and data["film"] == film, "wrong pass")
        require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
        validate(data)
        runs[mode] = data
    for mode in MODES[1:3]:
        for key in ("live", "final_state", "audit"):
            require(runs[mode][key] == runs["full"][key], f"{device} {mode} {key} mismatch")
    return runs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--device")
    group.add_argument("--export", action="store_true")
    parser.add_argument("--listen-port", type=int, default=42910)
    parser.add_argument("--trial", choices=MODES)
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    if args.export:
        require(not args.output.exists(), "choose a fresh APK path")
        export(args.godot, args.output, install, PACKAGE, "Mine Updates", OPTIONS)
        return
    if args.film and args.trial == "dispatch":
        parser.error("dispatch has no viewport capture")
    for mode in [args.trial] if args.trial else (MODES[:3] if args.film else MODES):
        gallery.run(args, mode, MODES, 480, install, PACKAGE, OPTIONS, validate,
                    rendered=True, timeout=300, quit_after=9000, receiver=receive)


if __name__ == "__main__":
    main()
