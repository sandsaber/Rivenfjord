"""Run three fixed-step gallery tests in fresh Godot processes on Mac or Android."""
import argparse
import json
from pathlib import Path
import math
import os
import shutil
import socket
import struct
import subprocess
import tempfile

import rockfall
from rockfall_report import require

PACKAGE = "org.rivenfjord.probe92"
OPTIONS = ["--gallery-audit"]
TRIALS = ("legacy", "thin", "deep")


def install(demo):
    rockfall.configure_scene(demo, "res://tools/gallery.tscn")


def validate(data):
    require(data["end"] == 360 and len(data["heights"]) == 360 and not data["busy"]
            and not data["errors"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "invalid run")
    trial = data["trial"]
    require(trial in TRIALS and data["depth"] == (2 if trial == "deep" else 1), "wrong section")
    require(data["initial"] == 8192*data["depth"] and data["cargo_kg"] == 400
            and abs(data["cargo_x"] - 2.25) < .001, "wrong fixture")
    require([s["tick"] for s in data["stages"]] == [0, 60, 150], "missing support change")
    peaks = []
    for row, props in zip(data["stages"], [[-.75, 3.5], [3.5], []]):
        forces = row["props_n"]
        require(row["props"] == props and len(forces) == len(props) and all(f >= 0 for f in forces),
                "invalid bearing")
        mass = data["initial"]*650/512
        require(math.isclose(row["mass_kg"], mass+400) and
                abs(sum(forces)+row["root_n"]-(mass+400)*9.81) < .1, "force imbalance")
        moment = row["root_nm"] + sum((p+4)*f for p, f in zip(props, forces))
        require(abs(moment - (4*mass + (data["cargo_x"]+4)*400)*9.81) < .2, "moment imbalance")
        ratios = row["ratios"]
        require(len(ratios) == 64 and 0 <= row["peak"] < 64 and all(math.isfinite(x) and x >= 0 for x in ratios)
                and ratios[row["peak"]] == max(ratios) and row["legacy"] == 0, "invalid section")
        peaks.append(max(ratios))
    require(0 < peaks[0] < peaks[1] < 1 and peaks[2] > peaks[1] and
            (peaks[2] > 1) == (trial != "deep"), "unexpected failure load")
    require(abs(data["drop"] - (data["heights"][0] - data["heights"][-1])) < .001, "invalid drop")
    if trial == "thin":
        require(150 < data["failed_at"] <= data["released_at"] < 300 and data["pieces"] >= 2
                and data["initial"] == data["accounted"] and data["drop"] > 3, "missing fracture or cargo fall")
    else:
        require(data["failed_at"] == data["released_at"] == -1 and data["pieces"] == 0, "false fracture")
    end = data["released_at"] if trial == "thin" else 360
    require(all(abs(h - data["heights"][0]) < .02 for h in data["heights"][:end]), "premature motion")
    return peaks


def receive(conn, folder, trial, film, trials=TRIALS, frames=360, timeout=100, *, greeted=False):
    conn.settimeout(timeout)
    if not greeted:
        conn.sendall(bytes([trials.index(trial), film]))
    images = frames // 2 if film else 0
    with conn.makefile("rb") as stream:
        for i in range(images+1):
            packet = stream.read(8)
            require(len(packet) == 8, "gallery stream closed early")
            frame, size = struct.unpack("<iI", packet)
            require(0 < size <= 4_000_000, "invalid gallery packet")
            data = stream.read(size)
            require(len(data) == size, "truncated gallery packet")
            if i == images:
                require(frame == -1, "missing report")
                return json.loads(data)
            require(frame == i*2 and data.startswith(b"\xff\xd8"), "missing gallery frame")
            (folder/f"{i:04d}.jpg").write_bytes(data)


def run(args, trial, trials=TRIALS, frames=360, installer=install, package=PACKAGE, options=OPTIONS, check=validate,
        *, profile=None, interrupt=False, quit_after=650, timeout=100, rendered=False, receiver=None, realtime=False):
    folder = args.output/trial
    folder.mkdir(parents=True)
    with tempfile.TemporaryDirectory() as work, socket.socket() as listener:
        listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        port = getattr(args, "listen_port", 42910)
        listener.bind(("127.0.0.1", port))
        listener.listen(1)
        listener.settimeout(1)
        proc = None
        try:
            if args.device:
                adb = ["adb", "-s", args.device, "shell", "am"]
                subprocess.run([*adb, "force-stop", package], check=True, timeout=15)
                subprocess.run([*adb, "start", "-W", "-n", package+"/com.godot.game.GodotAppLauncher"],
                               check=True, timeout=30)
            else:
                demo = Path(work)/"gallery"
                shutil.copytree(rockfall.ROOT/"demo", demo, ignore=shutil.ignore_patterns(".godot", "*.uid", "*.import"))
                installer(demo)
                with (folder/"godot.log").open("w") as log:
                    display = [] if realtime else ["--disable-vsync" if args.film or rendered else "--headless"]
                    proc = subprocess.Popen(["bash", "start.sh", *display,
                                             "--resolution", "1280x720",
                                             *(["--quit-after", str(quit_after)] if quit_after else []),
                                             *([] if realtime else rockfall.ENGINE),
                                             "--", *options], cwd=demo, stdout=log, stderr=subprocess.STDOUT,
                                            env=dict(os.environ, HOME=str(profile or work), GODOT=args.godot,
                                                     RV_GALLERY_PORT=str(port),
                                                     XDG_DATA_HOME=str(profile or work)))
            for _ in range(60):
                try:
                    conn, _ = listener.accept()
                    break
                except socket.timeout:
                    if proc and proc.poll() is not None:
                        raise RuntimeError(f"Godot stopped before connecting, see {folder}/godot.log")
            else:
                raise TimeoutError("Gallery did not connect")
            with conn:
                params = (conn, folder, trial, args.film, trials, frames, timeout)
                report = receive(*params) if receiver is None else receiver(*params, args.device)
                if interrupt:
                    require(report.get("staged") is True, "save did not reach the interruption point")
                    if proc:
                        proc.kill()
                        require(proc.wait(timeout=10) == -9, "process exited before SIGKILL")
                        report["stop"] = "SIGKILL"
                    else:
                        subprocess.run([*adb, "force-stop", package], check=True, timeout=15)
                        stopped = subprocess.run(["adb", "-s", args.device, "shell", "pidof", package],
                                                 capture_output=True, timeout=10)
                        require(stopped.returncode == 1 and not stopped.stdout, "app still running")
                        report["stop"] = "force-stop"
            report["film"] = args.film
            (folder/"trace.json").write_text(json.dumps(report, allow_nan=False)+"\n")
            if proc:
                code = proc.wait(timeout=20)
                log = (folder/"godot.log").read_text()
                errors = ("ERROR:", "panicked at", "leaked at exit")
                require(code == (-9 if interrupt else 0) and not any(tag in log for tag in errors),
                        f"Godot failure in {folder}")
            require(report["trial"] == trial and report["platform"] == ("Android" if args.device else "macOS"),
                    "wrong trial")
            print(trial, check(report), flush=True)
        finally:
            if proc and proc.poll() is None:
                proc.terminate()
                proc.wait(timeout=10)


def suite(description, trials, frames, installer, package, options, title, check, *, timeout=100,
          configurable_port=False, gpu_trial=None, render_all=False, quit_after=650, receiver=None):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("output", type=Path)
    parser.add_argument("--godot", default=os.environ.get("GODOT", "godot"))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--device")
    mode.add_argument("--export", action="store_true")
    parser.add_argument("--film", action="store_true")
    if configurable_port:
        parser.add_argument("--listen-port", type=int, default=42910,
                            help="Local port for this probe or the target of adb reverse")
    parser.add_argument("--trial", choices=(*trials, gpu_trial) if gpu_trial else trials)
    args = parser.parse_args()
    if args.export:
        if args.output.exists():
            parser.error("Choose a fresh APK path")
        rockfall.export(args.godot, args.output, installer, package, title, options)
    else:
        for name in [args.trial] if args.trial else trials:
            rendered = name == gpu_trial
            if rendered and args.film:
                parser.error("GPU measurements exclude capture")
            trial_frames = frames[name] if isinstance(frames, dict) else frames
            run(args, name, (*trials, gpu_trial) if rendered else trials, trial_frames, installer, package,
                options, check, timeout=timeout, rendered=rendered or render_all, quit_after=4000 if rendered else quit_after,
                receiver=receiver)


if __name__ == "__main__":
    suite(__doc__, TRIALS, 360, install, PACKAGE, OPTIONS, "Rivenfjord 9.2", validate)
