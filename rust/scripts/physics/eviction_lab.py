"""Two Jolt process losses, an evicted cave, a delayed retry and a late observer."""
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
from rejoin_lab import await_file, PORT, TRIALS
from rockfall import configure_scene, export, ROOT
from rockfall_report import require

PACKAGE = "org.rivenfjord.riftreplay"
OPTIONS = ["--eviction-lab"]
SERVER = ROOT/"voxel-jolt/target/release/rift_server"
WORLD = 15476
RETURN = 156
SECOND = 211
END = 360
DELAY = 12


def install(demo):
    configure_scene(demo, "res://tools/eviction_lab.tscn")
    project = demo/"project.godot"
    project.write_text(project.read_text().replace("common/physics_interpolation=true",
                                                  "common/physics_interpolation=false"))


def validate(data):
    actor = data["actor"]
    restart = data["trial"] == "restart"
    require(not data["failed"] and actor in (1, 2, 3), "failed client")
    expected = list(range(RETURN if actor == 3 else 0, END+1))
    gaps = data["gaps"]
    require(len(gaps) == (2-int(actor == 3) if restart else 0), "wrong number of disconnects")
    if restart:
        require(gaps[-1][0] == SECOND-1, "wrong second boundary")
        if actor == 1:
            lost = gaps[0][0]
            del expected[lost+1:lost+1+DELAY]
        for epoch, (last, pending, duration) in enumerate(gaps, 1+int(actor == 3)):
            require(pending == (epoch if actor == 1 else 0) and duration > 0, "missing retry")
    require([r[0] for r in data["frames"]] == expected, "wrong client cursor")
    return [actor, len(expected), gaps]


def client(args, device, role, serial, trial):
    settings = SimpleNamespace(output=args.output/device, device=serial, godot=args.godot,
                               film=args.film, listen_port=42916+2*role)
    trials = ("",)*(2*role-2)+TRIALS
    pictures = (END//3 if role != 3 else (END-RETURN)//3+1)
    if trial == "restart":
        pictures += 2-int(role == 3)-int(role == 1)*(DELAY//3)
    gallery.run(settings, trial, trials, pictures*2, install, PACKAGE, OPTIONS, validate,
                rendered=True, quit_after=0, timeout=360)


@contextmanager
def authority(mode, folder, count):
    with (folder/(mode+".log")).open("wb") as stream:
        process = subprocess.Popen([SERVER, mode, folder, str(PORT), str(count), str(WORLD)],
                                   stdout=stream, stderr=subprocess.STDOUT)
        try:
            yield process
        finally:
            if process.poll() is None:
                process.kill()
                process.wait(timeout=10)


def run(args, peers, trial):
    folder = args.output/trial
    folder.mkdir(parents=True)
    count = len(peers)
    modes = ["reference"] if trial == "reference" else ["depart","bridge","finish"]
    stops = []
    processes = set()
    with ThreadPoolExecutor(max_workers=count) as pool:
        for i, mode in enumerate(modes):
            with authority(mode, folder, count) as process:
                require(process.pid not in processes, "process was not replaced")
                processes.add(process.pid)
                if i == 0:
                    jobs = [pool.submit(client, args, device, role, serial, trial)
                            for role,(device, serial) in enumerate(peers, 1)]
                if mode in ("depart", "bridge"):
                    marker = folder/("parked"+str(i+1))
                    await_file(process, marker, jobs)
                    process.kill()
                    require(process.wait(timeout=10) == -9, "no SIGKILL")
                    stops.append([int(marker.read_text()), 9, (folder/"region.jolt").stat().st_size])
                    time.sleep(.4)
                else:
                    require(process.wait(timeout=300) == 0, "authority failed")
        for job in jobs:
            job.result()
    (folder/"stops.json").write_text(json.dumps(stops))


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
        export(args.godot, args.output, install, PACKAGE, "Rift Recovery", OPTIONS)
        return
    peers = [("Mac", None)]
    if args.a16 or args.s26:
        require(args.a16 and args.s26 and args.a16 != args.s26, "expected two distinct devices")
        peers.extend([("A16",args.a16), ("S26",args.s26)])
    for trial in TRIALS:
        run(args, peers, trial)


if __name__ == "__main__":
    main()
