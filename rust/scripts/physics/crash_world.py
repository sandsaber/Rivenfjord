"""Film a real SIGKILL and cold restart with two live Godot clients."""
import argparse
from contextlib import ExitStack
import json
from pathlib import Path
import re
import signal
import subprocess
import sys
import time

from check_world import boundary, crash, serve, wait_log
from measure_link import LAUNCHER, ROOT, TOOLS, wait_for
from record_live import PORTS, compose


def verify(out):
    first, second = [(out/f"{name}.log").read_text() for name in ("first", "second")]
    seam = boundary(first, second)
    assert first.count("SPLIT peer=") == 2 and second.count("SPLIT peer=") == 1
    assert "member=102" in second and "LIVE ticks=780 " in second
    assert "REJECT peer=" not in first+second and "LIVE ticks=" not in first
    epochs = [re.search(r"LISTENING port=\d+ epoch=(\d+)", log)[1] for log in (first, second)]
    assert epochs[0] != epochs[1]
    result = dict(joined={name:0 for name in PORTS}, restore_tick=300, world=seam, epochs=epochs)
    seam_hash = None
    for phase, log, start in (("before", first, 0), ("after", second, 300)):
        streams = {}
        for name in PORTS:
            assert re.search(rf'JOIN peer=\d+ name="{name}" tick={start}\n', log)
            pairs = re.findall(rf'ACK peer=\d+ name="{name}" tick=(\d+) hash=(\w+)', log)
            last = int(pairs[-1][0])
            assert [int(t) for t, _ in pairs] == list(range(start, last+1, 3))
            assert (300 <= last < 330) if start == 0 else (last == 780)
            streams[name] = dict(pairs)
        shared = streams["Mac"].keys() & streams["A16"].keys()
        assert all(streams["Mac"][t] == streams["A16"][t] for t in shared)
        if seam_hash is None:
            seam_hash = streams["Mac"]["300"]
        assert streams["Mac"]["300"] == seam_hash
        result[phase] = dict(shared=len(shared), last={k:int(list(v)[-1]) for k,v in streams.items()})
    result["restored_crc32c"] = seam_hash
    result["final_crc32c"] = streams["Mac"]["780"]
    result["events"] = [s for s in (first+second).splitlines()
                        if s.startswith(("COMMIT ", "RESTORE ", "WORLD ", "JOIN ", "SPLIT ", "LIVE "))]
    processes = json.loads((out/"processes.json").read_text())
    assert processes["exit_code"] == -signal.SIGKILL
    assert f'WORLD pid={processes["killed_pid"]} ' in first
    assert f'WORLD pid={processes["new_pid"]} ' in second
    result["processes"] = processes
    return result


def trial(scene, out, device):
    out.mkdir()
    world = out/"world"
    art = scene/"restart.visual.json"
    first, second = out/"first.log", out/"second.log"
    with ExitStack() as stack:
        def spawn(name, *cmd):
            log = stack.enter_context((out/f"{name}.log").open("x"))
            proc = subprocess.Popen(cmd, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
            def stop():
                if proc.poll() is None:
                    proc.terminate()
                    proc.wait(timeout=10)
            stack.callback(stop)
            return proc

        recorder = spawn("film", sys.executable, TOOLS/"record_live.py", out)
        wait_for(out/"film.log", "Waiting for A16", 5)
        with serve(first, "serve-world", scene/"ready.json", art, world, port=42821) as (proc, port, _):
            subprocess.run(["adb", "-s", device, "shell", "am", "start", "-W", "-n", LAUNCHER],
                           check=True, timeout=30)
            mac = spawn("Mac", "godot", "--path", "demo", "--resolution", "1280x720",
                        "--max-fps", "60", "res://tools/castle_client.tscn", "--", "--visual="+str(art),
                        "--peer=Mac", "--edit", "--auto-cut", "--film-port=42823")
            wait_for(first, "COLLAPSE", 95)
            wait_log(proc, first, r'ACK peer=\d+ name="A16" tick=300 ')
            wait_log(proc, first, r'ACK peer=\d+ name="Mac" tick=312 ')
            crash(proc)
            killed = time.monotonic()
        # A controlled supervisor delay leaves the disconnection visible at real speed.
        time.sleep(.85)
        with serve(second, "recover-world", world, port=port) as (new, _, _):
            event = dict(killed_pid=proc.pid, exit_code=proc.returncode, new_pid=new.pid,
                         listen_after_ms=round((time.monotonic()-killed)*1000, 1))
            (out/"processes.json").write_text(json.dumps(event)+"\n")
            print(event, flush=True)
            for child in (new, mac, recorder):
                if child.wait(timeout=30):
                    raise RuntimeError(f"Failed {child.args}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    parser.add_argument("--scene", type=Path)
    parser.add_argument("--device")
    parser.add_argument("--movie", type=Path)
    args = parser.parse_args()
    if args.device:
        if not args.scene:
            parser.error("--device requires --scene")
        trial(args.scene.resolve(), args.out.resolve(), args.device)
    checked = verify(args.out)
    (args.out/"recovery.json").write_text(json.dumps(checked, indent=2)+"\n")
    print("RECOVERY PASS", checked["before"], checked["after"])
    if args.movie:
        compose(args.out, args.movie, checked)
