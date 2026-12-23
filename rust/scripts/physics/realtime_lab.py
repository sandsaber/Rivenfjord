"""Launch ten independent debris bursts with live timing and thermal feedback."""
from functools import partial

import gallery
from compute_lab import compile_shader
from debris_lab import oracle
from endurance_lab import output, reading, receive
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.realtime21"
PLAN = ("legacy", "paced", "near", "near", "pan", "near", "memory", "saver", "stall", "near")


def install(demo):
    configure_scene(demo,"res://tools/realtime_lab.tscn")
    compile_shader(demo,"debris.comp","debris_gpu.gd","BYTECODE","-O0",defines=("RIVEN_ENERGY",))


def sample(device):
    # Reuse the telemetry carrier. Word five holds available KiB for this study.
    signals = reading(device)[:4]
    available = 0
    if device:
        mem = output("adb", "-s", device, "shell", "grep '^MemAvailable:' /proc/meminfo")
        fields = mem.split()
        if len(fields) == 3 and fields[0] == b"MemAvailable:" and fields[2] == b"kB":
            available = int(fields[1])
    return (*signals, available)


def validate(data):
    require(not data["errors"] and data["trial"]=="realtime" and data["sensors"], "trial failed")
    oracle(data["oracle"])
    require([r["action"] for r in data["runs"]] == list(PLAN), "incomplete sequence")
    return [r["fragments"] for r in data["runs"]]


if __name__ == "__main__":
    gallery.suite(__doc__, ("realtime",), 60*len(PLAN), install, PACKAGE, ["--realtime-lab"],
                  "Real-time debris", validate, timeout=360, configurable_port=True, render_all=True,
                  quit_after=None, receiver=partial(receive, sampler=sample))
