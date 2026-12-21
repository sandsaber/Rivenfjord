"""One recorded Mac and Android trial. Use an already installed test APK."""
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


def trial(out, scene, device, codec, profile):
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

        mode = "serve" if codec == "packed1" else "serve-json"
        server = spawn("server", SERVER, mode, scene/"ready.json", scene/"restart.visual.json", "42824")
        wait_for(out/"server.log", "LISTENING", 20)
        recorder = spawn("film", sys.executable, TOOLS/"record_live.py", out)
        relay = spawn("proxy", sys.executable, TOOLS/"condition_link.py", out, "--profile", profile)
        wait_for(out/"proxy.log", "ready", 5)
        wait_for(out/"film.log", "Waiting for A16", 5)
        adb = ["adb", "-s", device]
        subprocess.run(adb+["shell", "am", "start", "-W", "-n", LAUNCHER], check=True, timeout=30)
        mac = spawn("Mac", "godot", "--path", "demo", "--max-fps", "60", "--resolution", "1280x720",
                    "res://tools/castle_client.tscn", "--", "--visual="+str(scene/"restart.visual.json"),
                    "--peer=Mac", "--film-port=42823")
        wait_for(out/"server.log", "COLLAPSE", 95)
        for process in (server, mac, relay, recorder):
            if process.wait(timeout=30):
                raise RuntimeError(f"Failed {process.args}")
        log = (out/"server.log").read_text()
        if log.count(f"codec={codec} ") != 2 or "acks=522 " not in log:
            raise RuntimeError(f"Check acknowledgements in {out}")
        print(out.name, log.splitlines()[-1], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scene", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--device", required=True, help="ADB serial of an unlocked test device")
    parser.add_argument("--codec", choices=["json", "packed1"], required=True)
    parser.add_argument("--profile", choices=["mobile", "clean"], default="mobile")
    args = parser.parse_args()
    trial(args.out.resolve(), args.scene.resolve(), args.device, args.codec, args.profile)
