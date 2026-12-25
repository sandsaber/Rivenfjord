"""Run one 60 Hz local castle simulation, or export the same probe for Android."""
import argparse
import json
import os
from pathlib import Path
import runpy
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
from types import SimpleNamespace

from rockfall_report import analyze
from publication_report import timeline

SCRIPTS = Path(__file__).resolve().parents[1]
ROOT = SCRIPTS.parent
PACKAGE = "org.rivenfjord.probe91"
ENGINE = ["--fixed-fps", "60"]
OPTIONS = ["--cascade", "--rockfall-audit"]


def install(demo):
    (demo/"tools/rockfall_audit.tscn").write_text(
        '[gd_scene load_steps=2 format=3]\n'
        '[ext_resource type="Script" path="res://tools/rockfall_route.gd" id="1"]\n'
        '[node name="Rockfall" type="Node"]\nscript = ExtResource("1")\n')
    shutil.copyfile(SCRIPTS/"physics/rockfall_audit.gd", demo/"tools/rockfall_audit.gd")
    configure_scene(demo, "res://tools/rockfall_audit.tscn")


def configure_scene(demo, scene):
    project = demo/"project.godot"
    config = project.read_text().replace('stretch/mode="canvas_items"', 'stretch/mode="viewport"')
    config = config.replace('stretch/aspect="expand"', 'stretch/aspect="keep"')
    config = config.replace("viewport_width=1920", "viewport_width=1280")
    config = config.replace("viewport_height=1080", "viewport_height=720")
    project.write_text(config.replace("res://world.tscn", scene))


def export(godot, output, installer=install, package=PACKAGE, title="Rivenfjord 9.1", options=OPTIONS, *, engine_args=ENGINE):
    sys.path.insert(0, str(SCRIPTS))
    bench = runpy.run_path(str(SCRIPTS/"benchmark-android.py"))
    setup = SimpleNamespace(
        demo=ROOT/"demo", package=package, template=None, godot=godot,
        library=ROOT/"target/aarch64-linux-android/release/libvoxel_gdext.so",
        keystore=Path(os.environ.get("RV_ANDROID_KEYSTORE", Path.home()/".android/debug.keystore")),
        keystore_alias=os.environ.get("RV_ANDROID_KEYSTORE_ALIAS", "androiddebugkey"),
        password=os.environ.get("RV_ANDROID_KEYSTORE_PASSWORD", "android"))
    with tempfile.TemporaryDirectory() as work:
        folder = Path(work)
        demo, _ = bench["materialize"](setup, folder)
        installer(demo)
        preset = demo/"export_presets.cfg"
        config = bench["setting"](preset.read_text(), "permissions/internet", "true")
        preset.write_text(bench["setting"](config, "package/name", title))
        subprocess.run([godot, "--headless", "--path", demo, "--import"], check=True)
        bench["export"](setup, demo, folder/"export.log", options, engine_args=engine_args)
        shutil.copyfile(folder/"rivenfjord.apk", output)


def receive(conn, args):
    conn.settimeout(100)
    schedule = [255, *args.offsets] if args.offsets else [args.delay]
    flags = int(args.film) | (2 if args.split_debris else 0)
    flags |= (4 if args.control_contacts else 0) | (8 if args.filter_chips else 0)
    conn.sendall(bytes([args.workers, args.control, flags, *schedule]))
    expected = 0
    with conn.makefile("rb") as stream:
        while True:
            header = stream.read(8)
            if len(header) != 8:
                raise ValueError(f"Missing report after {expected//2} images")
            frame, size = struct.unpack("<iI", header)
            if not 0 < size <= 4_000_000:
                raise ValueError("Invalid packet size")
            data = stream.read(size)
            if len(data) != size:
                raise ValueError("Truncated packet")
            if frame == -1:
                if expected != (516 if args.film else 0):
                    raise ValueError("Incomplete recording")
                return json.loads(data)
            if not args.film or frame != expected or frame >= 516 or not data.startswith(b"\xff\xd8"):
                raise ValueError("Unexpected video frame")
            (args.output/f"{frame//2:04d}.jpg").write_bytes(data)
            expected += 2


def run(args):
    args.output.mkdir()
    with tempfile.TemporaryDirectory() as work, socket.socket() as listener:
        listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        listener.bind(("127.0.0.1", 42910))
        listener.listen(1)
        listener.settimeout(1)
        proc = None
        if args.device:
            subprocess.run(["adb", "-s", args.device, "shell", "am", "start", "-W", "-n",
                            PACKAGE+"/com.godot.game.GodotAppLauncher"], check=True, timeout=30)
        else:
            demo = Path(work)/"Rivenfjord"
            shutil.copytree(ROOT/"demo", demo, ignore=shutil.ignore_patterns(".godot", "*.uid", "*.import"))
            install(demo)
            display = ["--disable-vsync"] if args.film else ["--headless"]
            with (args.output/"godot.log").open("w") as log:
                proc = subprocess.Popen(["bash", "start.sh", *display, "--resolution", "1280x720",
                                         *ENGINE, "--", *OPTIONS], cwd=demo,
                                        env=dict(os.environ, HOME=work, XDG_DATA_HOME=work, GODOT=args.godot),
                                        stdout=log, stderr=subprocess.STDOUT)
        try:
            for _ in range(60):
                try:
                    conn, _ = listener.accept()
                    break
                except socket.timeout:
                    if proc and proc.poll() is not None:
                        raise RuntimeError("Godot exited before connection. Check godot.log")
            else:
                raise TimeoutError("Probe did not connect")
            with conn:
                report = receive(conn, args)
            report["rendered"] = bool(args.film or args.device)
            report["recorded"] = args.film
            (args.output/"trace.json").write_text(json.dumps(report, allow_nan=False)+"\n")
            if (report["workers"], report["control"], report["delay"]) != (args.workers, args.control, args.delay):
                raise RuntimeError("Unexpected worker count, shot pattern or publication delay")
            if report.get("offsets", []) != args.offsets:
                raise RuntimeError("Unexpected input offsets")
            if report.get("split_debris", False) != args.split_debris:
                raise RuntimeError("Unexpected debris mode")
            if (report.get("control_contacts", False), report.get("filter_chips", False)) != (
                    args.control_contacts, args.filter_chips):
                raise RuntimeError("Unexpected contact policy")
            result = analyze(report)
            if proc:
                code = proc.wait(timeout=20)
                log = (args.output/"godot.log").read_text()
                marker = "CONTROL PASS" if args.control else "ROCKFALL PASS"
                if code or marker not in log or any(tag in log for tag in ("ERROR:", "panicked at", "leaked at exit")):
                    raise RuntimeError(f"Rockfall verification failed (exit {code}). See godot.log")
            schedule = timeline(report)
            if schedule["late"]:
                raise RuntimeError(f'Missed publication targets: {schedule["late"]}')
            if result["failures"]:
                raise RuntimeError(", ".join(result["failures"]))
        finally:
            if proc and proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--export", action="store_true")
    mode.add_argument("--device")
    parser.add_argument("--workers", type=int, choices=[1, 4], default=4)
    parser.add_argument("--film", action="store_true")
    parser.add_argument("--control", action="store_true")
    parser.add_argument("--split-debris", action="store_true", help="Limit direct impact bodies and emit local chips.")
    parser.add_argument("--control-contacts", action="store_true", help="Rank wall contacts and spend accepted hits.")
    parser.add_argument("--filter-chips", action="store_true", help="Skip collisions within small source-matched chips.")
    schedule = parser.add_mutually_exclusive_group()
    schedule.add_argument("--offsets", type=int, nargs=4, choices=range(1, 61), default=[], metavar="N",
                          help="Target lags for the four direct hits. Secondary hits stay asynchronous.")
    schedule.add_argument("--delay", type=int, default=0, choices=range(31), metavar="TICKS",
                        help="Set a publication target 1..30 ticks after input. Zero observes normal play.")
    args = parser.parse_args()
    if args.output.exists():
        parser.error("Choose a fresh destination")
    if args.export:
        export(args.godot, args.output)
    else:
        run(args)
