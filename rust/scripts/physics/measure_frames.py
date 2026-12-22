"""Measure both Godot clients against a specified castle server binary."""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import re
import subprocess
import sys

from check_world import serve
from measure_link import APK, LAUNCHER, ROOT, SERVER, TOOLS, wait_for
from record_live import receipts


def measure(scene, out, device, server, variant, record):
    out.mkdir()
    flood = variant in ("flood", "breaches")
    package = "org.rivenfjord.castle.flood10" if flood else APK
    launcher = package + "/com.godot.game.GodotAppLauncher" if flood else LAUNCHER
    art = scene/"restart.visual.json"
    with ExitStack() as stack:
        def spawn(name, *cmd):
            log = stack.enter_context((out/f"{name}.log").open("x"))
            child = subprocess.Popen(cmd, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)

            def stop():
                if child.poll() is None:
                    child.terminate()
                    child.wait(timeout=10)
            stack.callback(stop)
            return child

        if record:
            recorder = spawn("film", sys.executable, TOOLS/"record_live.py", out)
            wait_for(out/"film.log", "Waiting for A16", 5)
        with serve(out/"server.log", "serve-"+variant if flood else "serve-world", scene/"ready.json", art, out/"world",
                   port=42821, executable=server) as (proc, _, epoch):
            adb = ["adb", "-s", device]
            subprocess.run(adb+["shell","am","start","-W","-n",launcher], check=True, timeout=30)
            mac = spawn("Mac", "godot", "--path", "demo", "--resolution", "1280x720",
                        "--max-fps", "60", "res://tools/castle_client.tscn", "--", "--visual="+str(art),
                        "--peer=Mac", "--edit", "--auto-cut", "--"+variant if flood else "--frame-probe="+variant,
                        *(["--film-port=42823"] if record else []))
            wait_for(out/"server.log", 'name="A16"', 110)
            pid = subprocess.check_output(adb+["shell","pidof",package], text=True).strip()
            assert pid.isdecimal()
            wait_for(out/"server.log", "COLLAPSE", 45)
            for child in ([proc, mac, recorder] if record else [proc, mac]):
                if child.wait(timeout=30):
                    raise RuntimeError(f"Failed {child.args}")
            log = subprocess.check_output(adb+["logcat","--pid="+pid,"-d","-v","raw","-s","godot:V"],
                                          text=True, errors="replace")
            (out/"A16.log").write_text(log)
    results = dict(record=record, receipts=receipts(out))
    assert results["receipts"]["pairs"] == 261
    for name in ("Mac", "A16"):
        log = (out/f"{name}.log").read_text()
        assert f"epoch={epoch}" in log and "rejected=0" in log
        if flood:
            readings = re.findall(r"CASTLE WATER tick=(\d+) ml=(\d+) opened=(\d+) hash=([0-9a-f]{8})",log)
            assert readings and int(readings[-1][0]) == 780 and int(readings[-1][1]) > 0
            results[name] = readings
            continue
        row = json.loads(re.search(r"CASTLE PERF (.+)", log)[1])
        assert row["variant"] == variant and row["frames"] > 60
        results[name] = row
        print(name, row)
    if flood:
        assert results["Mac"] == results["A16"]
    (out/"frames.json").write_text(json.dumps(results, indent=2)+"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scene", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--device", required=True)
    parser.add_argument("--server", type=Path, default=SERVER)
    parser.add_argument("--variant", choices=["before", "after", "scan", "flood", "breaches"], required=True)
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    measure(args.scene.resolve(), args.out.resolve(), args.device, args.server.resolve(), args.variant, args.record)
