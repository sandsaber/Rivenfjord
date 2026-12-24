"""Interrupt the coupled wet deck and deliver a late view over the gallery socket."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import struct
import tempfile

import gallery
import rockfall
from rockfall_report import require
from wet_deck_lab import validate_live

PACKAGE = "org.rivenfjord.deckrecovery"
OPTIONS = ["--deck-recovery"]
SPANS = {"continuous": (1, 540), "interrupt": (1, 132), "resume": (133, 540),
         "lost_velocity": (133, 180), "viewer": (241, 540)}
TRIALS = tuple(SPANS)


def install(demo):
    rockfall.configure_scene(demo, "res://tools/recovery_lab.tscn")


class Replica:
    """A read-only late subscriber. Only publish a complete checked revision."""
    def __init__(self):
        self.tick = 0
        self.view = b""
        self.cover = []

    def apply(self, packet):
        require(44 <= len(packet) <= 51000, "invalid patch length")
        tick, base, size = struct.unpack_from("<3i", packet)
        require(base == self.tick and tick == (base+1 if base else 241) and tick <= 540,
                "unexpected revision")
        require(3248 <= size <= 3248+2688*16 and (size-3248) % 16 == 0, "invalid view length")
        view = bytearray(self.view[:size])
        view.extend(bytes(size-len(view)))
        pos, last = 44, -1
        while pos < len(packet):
            require(pos+4 <= len(packet), "missing offset")
            offset, = struct.unpack_from("<I", packet, pos)
            pos += 4
            n = min(size-offset, 512)
            require(offset % 512 == 0 and last < offset < size and pos+n <= len(packet), "invalid range")
            view[offset:offset+n] = packet[pos:pos+n]
            pos += n
            last = offset
        require(hashlib.sha256(view).digest() == packet[12:44], "damaged revision")
        t, broken, bypass, sand, gravel, water, flux, erosion = struct.unpack_from("<8i", view)
        require(t == tick and broken == 63 and bypass == (t >= 420) and 122 < erosion <= t
                and 0 <= sand <= 1344 and 0 <= gravel <= 1344 and water > 0
                and size == 3248+16*(sand+gravel), "inconsistent joint or cover state")
        floats = struct.unpack_from("<804f", view, 32)
        require(all(math.isfinite(x) for x in floats) and floats[18:228:19] == (72.,)*12
                and min(floats[228:]) >= 0, "invalid bodies or surface")
        cells = set()
        count = 0
        covered = 0
        for x, y, z, kind in struct.iter_unpack("<4i", view[3248:]):
            require(0 <= x < 64 and 0 <= z < 32 and 0 <= y < 64 and kind in (1, 2), "invalid grain")
            cells.add((x, y, z))
            count += kind == 1
            covered += z >= 24
        free_rows = 8-len({z for _, _, z in cells if z >= 24})
        require(count == sand and len(cells) == sand+gravel, "duplicate or missing grain")
        self.cover.append([covered, free_rows])
        self.tick, self.view = tick, bytes(view)
        return self.view


class Relay:
    def __init__(self):
        self.replica = Replica()
        self.views = []
        self.sizes = []

    def receive(self, conn, folder, trial, film, trials, frames, timeout, device):
        conn.settimeout(timeout)
        conn.sendall(bytes([trials.index(trial), film]))
        images = frames//2 if film else 0
        count = 0
        sent = 0
        with conn.makefile("rb") as stream:
            while True:
                if trial == "viewer":
                    # Stream one frame at a time to avoid blocking on a full
                    # duplex socket while the viewer sends its captures.
                    limit = min(300, 3*count+1) if film and count < images else 300
                    while sent < limit:
                        data = self.views[sent]
                        conn.sendall(struct.pack("<I", len(data))+data)
                        sent += 1
                header = stream.read(8)
                require(len(header) == 8, "lost gallery connection")
                index, size = struct.unpack("<iI", header)
                require(0 < size <= 4_000_000, "invalid frame size")
                data = stream.read(size)
                require(len(data) == size, "truncated frame")
                if index == -2:
                    require(trial == "resume", "unexpected delta")
                    self.views.append(self.replica.apply(data))
                    self.sizes.append(len(data))
                elif index == -1:
                    report = json.loads(data)
                    require(not report["failed"] and count == images, "incomplete "+trial)
                    if trial == "resume":
                        require(len(self.views) == 300, "incomplete subscriber")
                        report["cover"] = self.replica.cover
                        report["wire"] = [[n, len(v), hashlib.sha256(v).hexdigest()]
                                          for n, v in zip(self.sizes, self.views)]
                    return report
                else:
                    require(index == count*2 and count < images and data.startswith(b"\xff\xd8"), "missing image")
                    (folder/f"{count:04d}.jpg").write_bytes(data)
                    count += 1


def validate(data):
    mode = data["trial"]
    first, end = SPANS[mode]
    require(not data["failed"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "Jolt required")
    if mode == "viewer":
        require(len(data["views"]) == 300 and not data["live"], "viewer simulated locally")
        return len(data["views"])
    require([r[0][0] for r in data["live"]] == list(range(first, end+1)), "tick gap")
    require([r[0] for r in data["checks"]] == list(range(max(122, first), end+1)), "missing audit")
    if mode == "interrupt":
        require(data["staged"] and data["stop"] == ("SIGKILL" if data["platform"] == "macOS" else "force-stop"),
                "missing kill")
    if mode in ("resume", "lost_velocity"):
        require(data["restore_us"] > data["replay_us"] > 0, "no journal replay")
    return [len(data["live"]), data.get("stop"), data.get("restore_us")]


def signature(rows):
    return [r[:23]+r[25:]+body[:4] for r, *body in rows]


def compare(runs):
    for name in TRIALS:
        require(runs[name]["trial"] == name, "wrong arm")
        validate(runs[name])
    ref, killed, resumed, fault, client = (runs[name] for name in TRIALS)
    require(len({r["platform"] for r in runs.values()}) == len({r["film"] for r in runs.values()}) == 1,
            "mixed traces")
    require(killed["saved"] == resumed["saved"] == fault["saved"] and killed["publish_us"] > 0,
            "different checkpoint")
    live = killed["live"]+resumed["live"]
    validate_live(ref["live"], "pine")
    validate_live(live, "pine")
    require(signature(ref["live"]) == signature(live), "ledger, force or motion drift")
    require(ref["checks"] == killed["checks"]+resumed["checks"], "coupled state drift")
    require(len(resumed["wire"]) == 300 and ref["views"] == client["views"] ==
            [r[2] for r in resumed["wire"]], "late view differs from uninterrupted reference")
    cover = resumed["cover"]
    require(len(cover) == 300 and cover[419-241][0] > 0 and cover[419-241][1] == 0
            and all(0 < free <= 8 for count, free in cover[420-241:]), "no clear sediment lane")
    require(all(len(row) == 6 and all(len(h) == 64 for h in row[1:]) for row in ref["checks"]),
            "missing state digest")
    # The fault should affect probe velocities immediately and reach the
    # fluid on contact. Comparing aggregate body positions alone misses it.
    def first_change(column):
        return next((r[0] for r, f in zip(resumed["checks"], fault["checks"])
                     if r[column] != f[column]), None)
    contact = next((r[0][0] for r in live if any(r[3:5])), None)
    require(first_change(2) == first_change(4) == 133 and contact is not None
            and first_change(1) == first_change(3) == contact, "lost velocity control failed")
    return contact


def read_runs(root):
    return {name: json.loads((root/name/"trace.json").read_text()) for name in TRIALS}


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
        if args.output.exists():
            parser.error("Choose a fresh APK path")
        rockfall.export(args.godot, args.output, install, PACKAGE, "Rivenfjord 4.6", OPTIONS)
        return
    relay = Relay()
    with tempfile.TemporaryDirectory() as profile:
        for mode, (first, end) in SPANS.items():
            gallery.run(args, mode, TRIALS, 2*((end-first+1)//3), install, PACKAGE, OPTIONS, validate,
                        profile=profile, interrupt=mode == "interrupt", quit_after=6000, timeout=180,
                        rendered=True, receiver=relay.receive)
    compare(read_runs(args.output))


if __name__ == "__main__":
    main()
