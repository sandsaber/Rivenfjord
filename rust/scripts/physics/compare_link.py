"""Verify matching live trials, report timings and optionally stack the first A/B pair."""
import argparse
import bisect
import csv
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess

from check_live import decode
from record_live import PORTS, receipts


def percentiles(values):
    ordered = sorted(values)
    return [round(ordered[(p*len(ordered)-1)//100], 1) for p in (50, 95, 100)]


def verify_wire(path, acks, codec):
    rows = path.read_bytes().splitlines(keepends=True)
    if len(acks) != len(rows) or len(rows) != 261:
        raise ValueError(f"Incomplete run {path}")
    digest = hashlib.sha256()
    previous = None
    for tick, (row, ack) in enumerate(zip(rows, acks)):
        stamp, line = row.split(b" ", 1)
        msg = json.loads(line)
        if tick == 0:
            start = int(stamp)
            epoch = msg["epoch"]
        assert msg["epoch"] == epoch and msg["tick"] == int(ack[0]) == tick*3
        assert msg["hash"] == ack[1] and len(line) == int(ack[3])
        assert msg["type"] == ("packed" if codec == "packed1" else "frame")
        state = decode(line, msg, previous)
        previous = msg["tick"], state
        digest.update(struct.pack("<II", msg["tick"], msg["damage"]))
        digest.update(state)
    return start, digest.hexdigest()


def trial(folder):
    verified = receipts(folder)
    log = (folder/"server.log").read_text()
    profile = (folder/"proxy.log").read_text().split()[1]
    codec = re.search(r"codec=(\w+)", log)[1]
    peers = {}
    starts = []
    hashes = set()
    for name in PORTS:
        peer = re.search(r'JOIN peer=(\d+) name="' + name + '"', log)[1]
        acks = re.findall(rf'ACK peer={peer} name="{name}" tick=(\d+) hash=([a-f0-9]+) elapsed_us=(\d+) bytes=(\d+)', log)
        summary = re.search(rf'PEER peer={peer} name="{name}" codec={codec} down_bytes=(\d+) up_bytes=(\d+) '
                            r'frame_bytes=(\d+) frames=261 superseded=0', log)
        down, up, size = map(int, summary.groups())
        assert sum(int(a[3]) for a in acks) == size
        start, digest = verify_wire(folder/f"peer-{int(peer)-1}.wire", acks, codec)
        starts.append(start)
        hashes.add(digest)
        peers[name] = dict(down=down, up=up, snapshots=size,
                           ack_ms=percentiles([int(a[2])/1000 for a in acks]))
    assert len(hashes) == 1 and verified["pairs"] == 261
    frames = {}
    for name in PORTS:
        with (folder/name/"times.csv").open() as f:
            rows = [tuple(map(int, row)) for row in csv.reader(f)]
        if rows[0][1] > 6 or rows[-1][1] != 780 or rows != sorted(rows):
            raise ValueError(f"Check {folder}/{name} recording")
        if any(a[1] > b[1] for a, b in zip(rows, rows[1:])):
            raise ValueError("Tick regression")
        frames[name] = [(ts-min(starts), tick, index) for ts, tick, index in rows]
        ages = [t/1e6-tick*1000/60 for t, tick, _ in frames[name] if tick < 780]
        peers[name].update(captures=len(ages), age_ms=percentiles(ages))
    return dict(profile=profile, codec=codec, pairs=verified["pairs"], **peers), hashes.pop(), frames


def movie(pair, output, card=None):
    # Align sessions at tick-zero ingress. Use the latest actual JPEG received
    # at each wall-clock sample. A slow viewport keeps its previous image.
    panels = [(folder, name, frames[name]) for folder, frames in pair for name in PORTS]
    start = max(rows[0][0] for _, _, rows in panels)
    end = max(next(t for t, tick, _ in rows if tick == 780) for _, _, rows in panels)
    length = (end-start)*30//10**9 + 20
    inputs, filters = [], []
    for i, (folder, name, rows) in enumerate(panels):
        stamps = [r[0] for r in rows]
        playlist = folder/f"{name}.ffconcat"
        with playlist.open("w") as f:
            for n in range(length):
                index = bisect.bisect_right(stamps, start+n*10**9//30)-1
                print(f"file '{name}/{rows[index][2]:05d}.jpg'", file=f)
        inputs.extend(["-f", "concat", "-i", playlist])
        filters.append(f"[{i}:v]crop=trunc(ih*2/3)*2:ih,scale=960:720,setsar=1,settb=1/30,setpts=N[v{i}]")
    filters.append("[v0][v1][v2][v3]xstack=inputs=4:layout=0_0|w0_0|0_h0|w0_h0,"
                   "drawbox=x=958:y=0:w=4:h=ih:c=0x102529:t=fill,"
                   "drawbox=x=0:y=718:w=iw:h=4:c=0x102529:t=fill[v]")
    if card:
        inputs.extend(["-i", card])
        filters[-1] = filters[-1].removesuffix("[v]") + "[views]"
        filters.append("[views][4:v]vstack=inputs=2[v]")
    subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-n", *inputs,
                    "-filter_complex", ";".join(filters), "-map", "[v]", "-r", "30",
                    "-frames:v", str(length), "-c:v", "libx264", "-threads", "6",
                    "-crf", "19", "-pix_fmt", "yuv420p", "-movflags", "+faststart", output], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folders", type=Path, nargs="+")
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    runs, hashes, pair = [], set(), {}
    for folder in args.folders:
        run, digest, frames = trial(folder)
        runs.append(run)
        hashes.add(digest)
        if run["profile"] == "mobile":
            pair.setdefault(run["codec"], (folder, frames))
        print(folder.name, run, flush=True)
    if len(hashes) != 1:
        raise ValueError("Reconstructed bodies or damage differ between trials")
    report = dict(state_sha256=hashes.pop(), percentiles=[50, 95, 100], runs=runs)
    args.report.write_text(json.dumps(report, indent=2)+"\n")
    if args.movie:
        movie([pair["json"], pair["packed1"]], args.movie)
