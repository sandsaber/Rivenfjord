"""Receive live client viewport JPEGs on loopback. Compare by host arrival time."""
import argparse
import bisect
import csv
from concurrent.futures import ThreadPoolExecutor
import json
import re
from pathlib import Path
import socket
import struct
import subprocess
import time

PORTS = {"Mac": 42823, "A16": 42822}


def receive(folder, name, port=None):
    out = folder/name
    out.mkdir()
    with socket.socket() as listener:
        listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        listener.bind(("127.0.0.1", port or PORTS[name]))
        listener.listen(1)
        listener.settimeout(240)
        print(f"Waiting for {name}", flush=True)
        client, _ = listener.accept()
        with client, client.makefile("rb") as stream, (out/"times.csv").open("w") as log:
            client.settimeout(60)
            print(f"Capturing {name}", flush=True)
            index = 0
            total = 0
            while index < 6000:
                header = stream.read(8)
                if not header:
                    break
                stamp = time.clock_gettime_ns(time.CLOCK_MONOTONIC)
                size, tick = struct.unpack("<Ii", header)
                if not 0 < size <= 4_000_000 or not -1 <= tick <= 780:
                    raise ValueError(f"{name} invalid header")
                jpeg = stream.read(size)
                if len(jpeg) != size or jpeg[:2] != b"\xff\xd8":
                    raise ValueError(f"{name} incomplete JPEG")
                # A welcome can arrive a draw before the first full pose,
                # including on a second connection during the recording.
                if tick < 0:
                    continue
                total += size
                if total > 2_000_000_000:
                    raise ValueError("capture limit exceeded")
                (out/f"{index:05d}.jpg").write_bytes(jpeg)
                print(stamp, tick, index, sep=",", file=log, flush=True)
                index += 1
            print(f"Captured {name} frames={index}", flush=True)


def receipts(folder, names=PORTS):
    log = (folder/"server.log").read_text()
    verified, joined = {}, {}
    for name in names:
        visits = re.findall(r'JOIN peer=(\d+) name="' + name + r'" tick=(\d+)', log)
        if not visits:
            raise ValueError(f"{name} missing join")
        joined[name] = int(visits[0][1])
        verified[name] = {}
        last = -1
        for i, (peer, start) in enumerate(visits):
            first = int(start)
            pairs = re.findall(rf'ACK peer={peer} name="{name}" tick=(\d+) hash=([0-9a-f]{{8}})', log)
            if not pairs or first <= last:
                raise ValueError(f"{name} invalid rejoin")
            last = int(pairs[-1][0])
            expected = [first, *range((first//3+1)*3, last+1, 3)]
            if [int(t) for t, _ in pairs] != expected or (i == len(visits)-1 and last != 780):
                raise ValueError(f"{name} incomplete receipt stream")
            verified[name].update(pairs)
    common = set.intersection(*(set(values) for values in verified.values()))
    if any(len({values[t] for values in verified.values()}) != 1 for t in common):
        raise ValueError("state checksum mismatch")
    if log.count("COLLAPSE peer=") != int(joined["Mac"] == 0) or "LIVE ticks=780 " not in log:
        raise ValueError("incomplete server run")
    return dict(joined=joined, pairs=len(common), final_crc32c=verified["Mac"]["780"])


def compose(folder, movie, verified=None):
    if verified is None:
        verified = receipts(folder)
    rows = {}
    for name in PORTS:
        with (folder/name/"times.csv").open() as f:
            frames = [tuple(map(int, row)) for row in csv.reader(f)]
        # A draw can consume more than one update. Receipts above still
        # require the join tick and every broadcast on both connections.
        first = verified["joined"][name]
        if not frames or not first <= frames[0][1] <= first + 6 or frames[-1][1] != 780:
            raise ValueError(f"{name} missing start or end")
        backwards = [(a[1], b[1]) for a, b in zip(frames, frames[1:]) if a[1] > b[1]]
        # Only a verified cold restart may roll back to the committed tick.
        if backwards and (len(backwards) != 1 or "restore_tick" not in verified
                          or not verified["restore_tick"] <= backwards[0][1] <= verified["restore_tick"]+6):
            raise ValueError(f"{name} tick regression")
        rows[name] = frames
    start = rows["Mac"][0][0]
    both = max(r[0][0] for r in rows.values())
    end = min(r[-1][0] for r in rows.values())
    fps = 30
    count = int((end-start)/1e9*fps)
    first_common = (int(both-start)*fps+10**9-1)//10**9
    # Include the last update on both sides, then hold for half a second.
    total = max(next(t for t, tick, _ in r if tick == 780) for r in rows.values())
    length = int((total-start)/1e9*fps) + 1 + fps//2
    if count - first_common < fps:
        raise ValueError("insufficient recording overlap")
    ticks = {}
    inputs = []
    for name, frames in rows.items():
        stamps = [r[0] for r in frames]
        ticks[name] = []
        playlist = folder/f"{name}.ffconcat"
        with playlist.open("w") as f:
            for i in range(length):
                # Use the latest frame actually received from each device
                # at the same instant, without aligning by simulation tick.
                n = bisect.bisect_right(stamps, start + i*10**9//fps) - 1
                _, tick, index = frames[max(n, 0)]
                ticks[name].append(tick)
                print(f"file '{name}/{index:05d}.jpg'", file=f)
        inputs.extend(["-f", "concat", "-i", playlist])
    skew = sorted(abs(a-b) for a, b in zip(ticks["Mac"][first_common:count], ticks["A16"][first_common:count]))
    report = dict(frames={k: len(v) for k, v in rows.items()}, samples=len(skew), receipts=verified,
                  fps=fps, tick_gap=[skew[len(skew)//2], skew[(95*len(skew)-1)//100], skew[-1]])
    print(report)
    (folder/"timing.json").write_text(json.dumps(report, indent=2)+"\n")
    panels = [f"[{i}:v]crop=trunc(ih*4/9)*2:ih,scale=960:1080,setsar=1,settb=1/30,setpts=N[v{i}]" for i in range(2)]
    stack = "[v0][v1]hstack,drawbox=x=958:y=0:w=4:h=ih:c=0x102529:t=fill[v]"
    if first_common:
        # The Mac may already be watching a restored server when Android
        # joins. Keep it full width until the phone's first live image.
        panels[0] = "[0:v]split[left][wide];" + panels[0].replace("[0:v]", "[left]")
        panels.append("[wide]scale=1920:1080,setsar=1,settb=1/30,setpts=N[solo]")
        stack = stack[:-3] + f"[pair];[pair][solo]overlay=enable='lt(n,{first_common})'[v]"
    subprocess.run(["ffmpeg", "-nostdin", "-loglevel", "error", "-n", *inputs,
                    "-filter_complex", ";".join(panels+[stack]), "-map", "[v]", "-r", str(fps),
                    "-frames:v", str(length), "-c:v", "libx264", "-threads", "6",
                    "-crf", "19", "-pix_fmt", "yuv420p", "-movflags", "+faststart", movie], check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--trio", action="store_true")
    parser.add_argument("--encode", type=Path)
    opts = parser.parse_args()
    if opts.encode:
        compose(opts.folder, opts.encode)
    else:
        opts.folder.mkdir(exist_ok=True)
        ports = {**PORTS, "S26":42824} if opts.trio else PORTS
        with ThreadPoolExecutor(len(ports)) as pool:
            jobs = [pool.submit(receive, opts.folder, name, port) for name,port in ports.items()]
            for job in jobs:
                job.result()
