"""Run a recorded pair or an extended session with an installed Android client."""
import argparse
from contextlib import ExitStack
from pathlib import Path
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[2]
TOOLS = Path(__file__).resolve().parent
SERVER = ROOT/"voxel-jolt/target/release/castle_server"
APK = "org.rivenfjord.castle.live82"
LAUNCHER = APK+"/com.godot.game.GodotAppLauncher"


def wait_for(path, marker, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if path.exists() and marker in path.read_text(errors="replace"):
            return
        time.sleep(.1)
    raise RuntimeError(f"Missing {marker!r} in {path}")


def trial(out, scene, device, codec, profile, rounds):
    out.mkdir()
    with ExitStack() as stack:
        def spawn(name, *cmd):
            log = stack.enter_context((out/f"{name}.log").open("x"))
            p = subprocess.Popen(cmd, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)

            def stop():
                if p.poll() is None:
                    p.terminate()
                    p.wait(timeout=10)
            stack.callback(stop)
            return p

        stress = codec == "packed2"
        mode = {"packed1": "serve", "packed2": "serve-edit", "json": "serve-json"}[codec]
        recording = rounds == 1
        if not recording:
            mode = "serve-soak"
        server = spawn("server", SERVER, mode, scene/"ready.json", scene/"restart.visual.json", "42824",
                       *([] if recording else [str(rounds)]))
        wait_for(out/"server.log", "LISTENING", 20)
        proxy = "stress_link.py" if stress else "condition_link.py"
        relay = spawn("proxy", sys.executable, TOOLS/proxy, out, "--profile", profile,
                      *(["--rounds", str(rounds)] if stress else []))
        processes = [server, relay]
        mac_args = ["--edit"] if stress else []
        if recording:
            processes.append(spawn("film", sys.executable, TOOLS/"record_live.py", out))
            mac_args.append("--film-port=42823")
            wait_for(out/"film.log", "Waiting for A16", 5)
        wait_for(out/"proxy.log", "ready", 5)
        adb = ["adb", "-s", device]
        subprocess.run(adb+["shell", "am", "start", "-W", "-n", LAUNCHER], check=True, timeout=30)
        processes.append(spawn("Mac", "godot", "--path", "demo", "--max-fps", "60", "--resolution", "1280x720",
                    "res://tools/castle_client.tscn", "--", "--visual="+str(scene/"restart.visual.json"),
                    "--peer=Mac", *mac_args))
        wait_for(out/"server.log", "COLLAPSE", 95)
        for process in processes:
            if process.wait(timeout=30+13*rounds):
                raise RuntimeError(f"Failed {process.args}")
        log = (out/"server.log").read_text()
        if stress:
            if log.count("SPLIT peer=") != 3*rounds or f"LIVE ticks={780*rounds} " not in log or any(
                    f'name="{name}" tick={780*rounds} hash=' not in log for name in ("Mac", "A16")):
                raise RuntimeError(f"Incomplete stress run in {out}")
        elif log.count(f"codec={codec} ") != 2 or "acks=522 " not in log:
            raise RuntimeError(f"Check acknowledgements in {out}")
        print(out.name, log.splitlines()[-1], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scene", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--device", required=True, help="ADB serial of an unlocked test device")
    parser.add_argument("--codec", choices=["json", "packed1", "packed2"], required=True)
    parser.add_argument("--profile", choices=["mobile", "clean", "storm"], default="mobile")
    parser.add_argument("--rounds", type=int, default=1, metavar="N", choices=range(1, 301))
    args = parser.parse_args()
    if args.rounds > 1 and args.codec != "packed2":
        parser.error("Repeated rounds require packed2")
    if args.profile != "clean" and (args.profile == "storm") != (args.codec == "packed2"):
        parser.error("Use clean or storm with packed2, clean or mobile otherwise")
    trial(args.out.resolve(), args.scene.resolve(), args.device, args.codec, args.profile, args.rounds)
