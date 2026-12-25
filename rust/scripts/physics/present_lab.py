"""Walk Deep Shift on the device clock and sample the game surface separately."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
import shutil
from pathlib import Path
import re
import shlex
import subprocess
import tempfile
import threading
import time

import gallery
from rockfall import configure_scene, export
from rockfall_report import require

PACKAGE = "org.rivenfjord.pacing"
OPTIONS = ["--pacing"]
MODES = ("native", "off", "half", "repeat")
ROOT = Path(__file__).resolve().parent


def install(demo):
    configure_scene(demo, "res://tools/present_lab.tscn")


def unpaced_install(demo):
    install(demo)
    project = demo/"project.godot"
    project.write_text(project.read_text().replace("[display]", "[display]\nwindow/frame_pacing/android/enable_frame_pacing=false"))


def metal_install(demo, library):
    install(demo)
    shutil.copyfile(library, demo/"bin/presentation.dylib")
    (demo/"presentation.gdextension").write_text(
        '[configuration]\nentry_symbol = "presentation_init"\ncompatibility_minimum = "4.7"\n'
        '[libraries]\nmacos = "res://bin/presentation.dylib"\n')
    (demo/".godot").mkdir()
    (demo/".godot/extension_list.cfg").write_text("res://voxel.gdextension\nres://presentation.gdextension\n")


def build_meter(godot, work):
    library = work/"presentation.dylib"
    subprocess.run([godot, "--headless", "--dump-gdextension-interface"], cwd=work, check=True)
    subprocess.run(["clang", "-fobjc-arc", "-dynamiclib", "-I", str(work), "-framework", "Foundation",
                    "-framework", "QuartzCore", "-framework", "Metal", "-o", str(library),
                    str(ROOT/"present_metal.m")], check=True)
    return library


def sample_surface(device, stop):
    def shell(command):
        return subprocess.check_output(["adb", "-s", device, "shell", command], text=True, timeout=6)

    observations = []
    layer = None
    while not stop.is_set():
        if not layer:
            layers = shell("dumpsys SurfaceFlinger --list").splitlines()
            choices = [s for s in layers if PACKAGE in s and "SurfaceView" in s and "Background" not in s]
            if choices:
                name = next((s for s in choices if "BLAST" in s), choices[-1])
                layer = re.sub(r"^RequestedLayerState\{(.*?#\d+)[ }].*$", r"\1", name)
        if layer:
            lines = shell("dumpsys SurfaceFlinger --latency "+shlex.quote(layer)).splitlines()
            if lines and lines[0].isdigit():
                rows = [list(map(int, s.split())) for s in lines[1:] if len(s.split()) == 3]
                observations.append([int(lines[0]), rows])
            if not lines or len(lines) < 2:
                layer = None
        stop.wait(.55)
    return observations


def perfetto(device, folder):
    config = (ROOT/"present.pbtxt").read_bytes()
    with (folder/"frames.trace").open("wb") as stream, (folder/"perfetto.log").open("wb") as log:
        subprocess.run(["adb", "-s", device, "shell", "-T", "perfetto", "--txt", "-c", "-", "-o", "-"],
                       input=config, stdout=stream, stderr=log, check=True, timeout=32)


def receiver(conn, folder, trial, film, trials, frames, timeout, device):
    if film or not device:
        return gallery.receive(conn, folder, trial, film, trials, frames, timeout)
    stop = threading.Event()
    with ThreadPoolExecutor(max_workers=2) as pool:
        capture = pool.submit(sample_surface, device, stop)
        trace = pool.submit(perfetto, device, folder) if os.environ.get("RV_PERFETTO") == "1" else None
        if trace:
            time.sleep(.8)
        try:
            result = gallery.receive(conn, folder, trial, film, trials, frames, timeout)
        finally:
            stop.set()
        result["surface"] = capture.result()
        if trace:
            trace.result()
        return result


def validate(data):
    require(not data["failed"] and not data["fixed"] and data["hz"] == 60 and data["fps_limit"] == 0,
            "invalid clock or scene")
    require(len(data["motion"]) == 660 and data["motion"][-1][2] > 46000 and data["saved"] == 300,
            "incomplete walk")
    require(sum(data["water"]) == 53_760_000 and len(data["digest"]) == 64, "world state")
    require(data["shots"] == (160 if data["film"] else 0), "capture count")
    return [len(data["frames"]), data["vsync"], data["refresh"], len(data.get("surface", []))]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--device")
    group.add_argument("--export", action="store_true")
    parser.add_argument("--trial", choices=MODES)
    parser.add_argument("--without-swappy", action="store_true")
    parser.add_argument("--listen-port", type=int, default=42910)
    parser.add_argument("--film", action="store_true")
    args = parser.parse_args()
    if args.export:
        require(not args.output.exists(), "choose a fresh APK path")
        export(args.godot, args.output, unpaced_install if args.without_swappy else install,
               PACKAGE, "Mine Pacing", OPTIONS, engine_args=[])
        return
    require(not args.without_swappy, "choose --without-swappy when exporting the diagnostic APK")
    modes = [args.trial or "native"] if args.trial or args.film else MODES
    with tempfile.TemporaryDirectory() as work:
        library = None if args.device or args.film else build_meter(args.godot, Path(work))
        for mode in modes:
            installer = install
            if library:
                os.environ["RV_METAL_TIMES"] = str((args.output/mode/"metal.txt").resolve())
                installer = lambda demo: metal_install(demo, library)
            gallery.run(args, mode, MODES, 320, installer, PACKAGE, OPTIONS, validate, realtime=True,
                        receiver=receiver, quit_after=0, timeout=120)


if __name__ == "__main__":
    main()
