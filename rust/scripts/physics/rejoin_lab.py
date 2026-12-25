"""Kill an authoritative Jolt process with an unacknowledged mine cut."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import json
import os
from pathlib import Path
import subprocess
import time
from types import SimpleNamespace

import gallery
from rockfall import configure_scene, export, ROOT
from rockfall_report import require

PACKAGE = "org.rivenfjord.rejoin"
TRIALS = ("reference", "restart")
OPTIONS = ["--mine-rejoin"]
SERVER = ROOT/"voxel-jolt/target/release/mine_server"
PORT = 42924
WORLD = 15475


def install(demo):
    configure_scene(demo, "res://tools/rejoin_lab.tscn")
    # Snapshots arrive between physics ticks. Render the exact committed pose.
    project = demo/"project.godot"
    project.write_text(project.read_text().replace("common/physics_interpolation=true",
                                                  "common/physics_interpolation=false"))


def validate(data):
    require(not data["failed"] and [r[0] for r in data["frames"]] == list(range(120, 601)), "tick gap")
    stopped = data["trial"] == "restart"
    require(data["drops"] == int(stopped), "wrong disconnect count")
    if stopped:
        require(data["retries"] >= 1 and data["gap_us"] > 0 and
                data["joined_at"] == data["lost_at"]+1 and
                data["pending_at_loss"] == int(data["actor"] == 1), "missing rejoin or lost command")
    for t, epoch, digest, count, ack in data["frames"]:
        require(epoch == (2 if stopped and t >= data["joined_at"] else 1)
                and len(digest) == 64 and count == 4+12*(t>180)+12*(t>360), "invalid ownership or epoch")
    return [data["actor"], len(data["frames"]), data["gap_us"]]


def client(args, device, role, serial, trial):
    settings = SimpleNamespace(output=args.output/device, device=serial, godot=args.godot,
                               film=args.film, listen_port=42916+2*role)
    trials = ("",)*(2*role-2)+TRIALS
    pictures = 162 if trial == "restart" else 160
    gallery.run(settings, trial, trials, pictures*2, install, PACKAGE, OPTIONS, validate,
                rendered=True, quit_after=0, timeout=360)


@contextmanager
def authority(mode, folder, count, server=SERVER, world=WORLD):
    port = PORT+int(mode == "resume")
    with (folder/(mode+".log")).open("wb") as stream:
        process = subprocess.Popen([server, mode, folder, str(port), str(count), str(world)],
                                   stdout=stream, stderr=subprocess.STDOUT)
        try:
            yield process
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=10)


def await_file(process, marker, futures):
    until = time.monotonic()+300
    while time.monotonic() < until:
        for future in futures:
            if future.done():
                future.result()
        require(process.poll() is None, "authority exited before publication")
        if marker.is_file() and marker.stat().st_size:
            return
        time.sleep(.005)
    raise TimeoutError("no published contact")


def run(args, peers, trial, *, server=SERVER, world=WORLD, launch=client):
    folder = args.output/trial
    folder.mkdir(parents=True)
    count = len(peers)
    with ThreadPoolExecutor(max_workers=count) as pool:
        with authority("reference" if trial == "reference" else "stop", folder, count, server, world) as process:
            jobs = [pool.submit(launch, args, device, i, serial, trial)
                    for i,(device, serial) in enumerate(peers, 1)]
            if trial == "restart":
                await_file(process, folder/"parked", jobs)
                process.kill()
                require(process.wait(timeout=10) == -9, "no SIGKILL")
                started = time.monotonic()
                time.sleep(.4)
                with authority("resume", folder, count, server, world) as replacement:
                    require(replacement.pid != process.pid, "missing new authority")
                    (folder/"stop.json").write_text(json.dumps({
                        "signal": 9, "fresh_process": True, "launch_delay_ms": round((time.monotonic()-started)*1000)}))
                    require(replacement.wait(timeout=300) == 0, "resume failed")
            else:
                require(process.wait(timeout=300) == 0, "reference failed")
        for job in jobs:
            job.result()
    if trial == "restart":
        with authority("cold", folder, 0, server, world) as cold:
            require(cold.wait(timeout=30) == 0, "cold control failed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    parser.add_argument("--a16")
    parser.add_argument("--s26")
    parser.add_argument("--film", action="store_true")
    parser.add_argument("--export", action="store_true")
    args = parser.parse_args()
    require(not args.output.exists(), "choose a fresh output")
    if args.export:
        export(args.godot, args.output, install, PACKAGE, "Mine Rejoin", OPTIONS)
        return
    peers = [("Mac", None)]
    if args.a16 or args.s26:
        require(args.a16 and args.s26 and args.a16 != args.s26, "expected two distinct devices")
        peers.extend([("A16",args.a16), ("S26",args.s26)])
    for trial in TRIALS:
        run(args, peers, trial)


if __name__ == "__main__":
    main()
