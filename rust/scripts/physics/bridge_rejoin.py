"""Drop the live Jolt bridge process and reconnect the same render clients."""
import argparse
import os
from pathlib import Path
from types import SimpleNamespace

import gallery
from rejoin_lab import run, TRIALS
from rockfall import configure_scene, export, ROOT
from rockfall_report import require

PACKAGE = "org.rivenfjord.span"
SERVER = ROOT/"voxel-jolt/target/release/bridge_server"
OPTIONS = ["--bridge-rejoin"]
WORLD = 15476
SAVE = 204


def install(demo):
    scene = demo/"tools/portability.tscn"
    scene.write_text(scene.read_text().replace("portability.gd", "bridge_client.gd"))
    configure_scene(demo, "res://tools/portability.tscn")
    project = demo/"project.godot"
    project.write_text(project.read_text().replace("common/physics_interpolation=true",
                                                  "common/physics_interpolation=false"))


def validate(data):
    require(not data["failed"] and not data["errors"] and len(data["frames"]) == 300, "missing frames")
    restart = data["trial"] == "restart"
    require(data["drops"] == int(restart), "wrong connection count")
    if restart:
        require(data["lost"] == SAVE-1 and data["joined"] == SAVE and
                data["gap_us"] > 0 and data["attempts"] > 0, "missing reconnect")
    for t, (at, epoch, digest, count, error, _) in enumerate(data["frames"]):
        require(at == t and epoch == 1+int(restart and t >= SAVE) and len(digest) == 64
                and count == (19 if t >= 159 else 0) and 0 <= error < 1e-5, "invalid pose receipt")
    return data["role"], data["joined"], data["gap_us"]


def client(args, device, role, serial, trial):
    settings = SimpleNamespace(output=args.output/device, device=serial, godot=args.godot,
                               film=args.film, listen_port=42916+2*role)
    slots = ("",)*(2*role-2)+TRIALS
    pictures = 150+int(trial == "restart")
    gallery.run(settings, trial, slots, pictures*2, install, PACKAGE, OPTIONS, validate,
                rendered=True, quit_after=0, timeout=360)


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
        export(args.godot, args.output, install, PACKAGE, "Bridge Rejoin", OPTIONS)
        return
    peers = [("Mac", None)]
    if args.a16 or args.s26:
        require(args.a16 and args.s26 and args.a16 != args.s26, "expected two distinct devices")
        peers.extend([("A16", args.a16), ("S26", args.s26)])
    for trial in TRIALS:
        run(args, peers, trial, server=SERVER, world=WORLD, launch=client)


if __name__ == "__main__":
    main()
