"""Measure two or three Godot clients against a specified castle server binary."""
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


def measure(scene, out, device, server, variant, record, ultra=None, town=None, fixed_support=False, loose=False):
    if loose and town != "rooms":
        raise ValueError("the loose control needs the rooms route")
    if fixed_support and town not in ("wake","repeat"):
        raise ValueError("the fixed control needs a support route")
    if town and variant != "drift":
        raise ValueError("the town uses the drift server")
    out.mkdir()
    phones = {"A16":device}
    if ultra:
        if variant != "drift" or ultra == device:
            raise ValueError("Use two distinct devices in drift mode")
        phones["S26"] = ultra
    names = ["Mac",*phones]
    flood = variant in ("flood","breaches","drift")
    package = "org.rivenfjord.castle.flood10" if flood else APK
    if variant == "drift":
        package = "org.rivenfjord.castle.drift102"
    launcher = package + "/com.godot.game.GodotAppLauncher" if flood else LAUNCHER
    art = scene/"restart.visual.json"
    memory = {}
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
            recorder = spawn("film", sys.executable, TOOLS/"record_live.py", out, *(["--trio"] if ultra else []))
            for name in names:
                wait_for(out/"film.log", "Waiting for "+name, 5)
        mode = "serve-"+variant if flood else "serve-world"
        if town in ("impact","chain","district","wake","repeat","rooms"):
            mode = "serve-"+town
        if loose:
            mode = "serve-loose"
        if fixed_support:
            mode = "serve-repeat-fixed" if town == "repeat" else "serve-fixed"
        with serve(out/"server.log", mode, scene/"ready.json", art, out/"world",
                   port=42821, executable=server) as (proc, _, epoch):
            pids = {}
            for name,serial in phones.items():
                adb = ["adb","-s",serial]
                subprocess.run(adb+["shell","am","start","-W","-n",launcher], check=True, timeout=30)
                pid = subprocess.check_output(adb+["shell","pidof",package], text=True).strip()
                assert pid.isdecimal()
                pids[name] = pid
            mac = spawn("Mac", "godot", "--path", "demo", "--resolution", "1280x720",
                        "--max-fps", "60", "res://tools/castle_client.tscn", "--", "--visual="+str(art),
                        "--peer=Mac", "--edit", "--auto-cut", "--"+variant if flood else "--frame-probe="+variant,
                        *(["--town="+town] if town else []),
                        *(["--trio"] if ultra else []),
                        *(["--frame-probe=drift"] if variant=="drift" and not record else []),
                        *(["--film-port=42823"] if record else []))
            for name in names:
                wait_for(out/"server.log", f'name="{name}"', 140)
            wait_for(out/"server.log", "COLLAPSE", 45)
            if record and town in ("district","wake","repeat","rooms"):
                # Sample during capture only. dumpsys can stall the renderer.
                wait_for(out/"server.log","TOWN tick=600 ",20)
                for name,pid in (("Mac",mac.pid),("server",proc.pid)):
                    memory[name+"_rss_kib"] = int(subprocess.check_output(
                        ["ps","-o","rss=","-p",str(pid)],text=True))
                for name,serial in phones.items():
                    info = subprocess.check_output(["adb","-s",serial,"shell","dumpsys",
                        "meminfo","-s",pids[name]],text=True,timeout=5)
                    match = re.search(r"TOTAL PSS:\s*(\d+)",info)
                    if match:
                        memory[name+"_pss_kib"] = int(match[1])
            for child in ([proc, mac, recorder] if record else [proc, mac]):
                if child.wait(timeout=30):
                    raise RuntimeError(f"Failed {child.args}")
            for name,serial in phones.items():
                log = subprocess.check_output(["adb","-s",serial,"logcat","--pid="+pids[name],"-d","-v","raw","-s","godot:V"],
                                              text=True, errors="replace")
                (out/f"{name}.log").write_text(log)
    results = dict(record=record, receipts=receipts(out,names))
    if memory:
        results["memory"] = memory
    assert results["receipts"]["pairs"] == 261
    for name in names:
        log = (out/f"{name}.log").read_text()
        assert f"epoch={epoch}" in log and "rejected=0" in log
        if town:
            city = json.loads(re.search(r"CASTLE TOWN (.+)",log)[1])
            assert city["mode"] == town
            results[name+"_town"] = city
        if flood:
            readings = re.findall(r"CASTLE WATER tick=(\d+) ml=(\d+) opened=(\d+) hash=([0-9a-f]{8})",log)
            assert readings and int(readings[-1][0]) == 780 and int(readings[-1][1]) > 0
            results[name] = readings
            if record or variant != "drift":
                continue
        row = json.loads(re.search(r"CASTLE PERF (.+)", log)[1])
        assert row["variant"] == variant and row["frames"] > 60
        results[name+"_perf" if flood else name] = row
        print(name, row)
    if town and town != "bare":
        assert len({results[name+"_town"]["layout"] for name in names}) == 1
    if flood:
        assert all(results["Mac"] == results[name] for name in phones)
    (out/"frames.json").write_text(json.dumps(results, indent=2)+"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scene", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--town",choices=["bare","full","auto","impact","chain","district","wake","repeat","rooms"])
    parser.add_argument("--loose",action="store_true",help="Release the upper floor as separate panels")
    parser.add_argument("--fixed-support",action="store_true",help="Keep sleeping panels fixed after removing the quay")
    parser.add_argument("--ultra")
    parser.add_argument("--device", required=True)
    parser.add_argument("--server", type=Path, default=SERVER)
    parser.add_argument("--variant", choices=["before", "after", "scan", "flood", "breaches", "drift"], required=True)
    parser.add_argument("--record", action="store_true")
    args = parser.parse_args()
    measure(args.scene.resolve(), args.out.resolve(), args.device, args.server.resolve(), args.variant, args.record, args.ultra, args.town, args.fixed_support, args.loose)
