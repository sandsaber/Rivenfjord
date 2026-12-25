"""Compare four rendered paths across a process-independent mid-fall checkpoint."""
import base64
import json
import struct

import gallery
from grouping_lab import validate_trace
from policy_lab import MODES, decisions
from rockfall import configure_scene
from rockfall_report import require

PACKAGE = "org.rivenfjord.combined"
SCENES = ("castle", "mine")
STEPS = 40


def install(demo):
    configure_scene(demo, "res://tools/combined_lab.tscn")


def receive(conn, folder, trial, film, trials, frames, timeout, device):
    packet = bytearray([trials.index(trial), film])
    if trial == "run0":
        packet.extend(bytes(8))
    else:
        first = json.loads((folder.parent/"run0"/"trace.json").read_text())
        for encoded in first["saved"]:
            data = base64.b64decode(encoded, validate=True)
            require(data.startswith(b"RCG1") and len(data) <= 270000, "invalid checkpoint")
            packet.extend(struct.pack("<I", len(data)))
            packet.extend(data)
    conn.settimeout(timeout)
    conn.sendall(packet)
    return gallery.receive(conn, folder, trial, film, trials, frames, timeout, greeted=True)


def validate(data):
    require(not data["failed"] and data["solver"] == "JoltPhysicsDirectSpaceState3D", "combined replay")
    require(len(data["saved"]) == len(data["audit"]) == 2, "missing scene")
    film = data["film"]
    require(len(data["frames"] if film else data["groups"]) == 2, "wrong pass")
    require(len(data["costs"]) == 6 and data["fit_us"] > 0, "missing selector")
    for scene, rows in enumerate(data["audit"]):
        validate_trace(rows[:24], scene)
        require(len(rows) == STEPS, "missing stress steps")
        require(base64.b64decode(data["saved"][scene], validate=True).startswith(b"RCG1"), "wrong snapshot")
        for i in range(24, STEPS):
            r = rows[i]
            require(r[0] == i+1 and r[2] == rows[i-1][3] and 0 <= r[4] <= r[2], "motion drift")
            require(r[8] == rows[i-1][8]+r[7] and 0 <= r[8] <= 33_000_000, "water drift")
            require(r[5] == (i%2 if i < 32 else 1), "passage or repeated repair drift")
        plan = decisions(rows, data["commands"][scene], data["costs"], data["penalty"])
        if film:
            arm = [0, 2, 3][MODES.index(data["trial"])]
            validate_render(data["frames"][scene], arm, plan, rows)
        else:
            groups = data["groups"][scene]
            require(len(groups) == 4, "missing group")
            for j in range(4):
                require(sorted(order[j] for order, _ in groups) == list(range(4)), "unbalanced order")
            for order, runs in groups:
                require(sorted(order) == list(range(4)) and len(runs) == 4, "wrong policies")
                for arm, run in enumerate(runs):
                    validate_render(run, arm, plan, rows)
                require(len({tuple(row[6] for row in r[2]) for r in runs}) == 1, "different uploads")
    return [len(base64.b64decode(v)) for v in data["saved"]]


def validate_render(run, arm, plan, audit):
    cold, total, samples = run
    require(cold > 0 and total > 0 and len(samples) == STEPS, "missing render")
    require(sum(s[4] for s in samples) == total, "missing post-draw interval")
    for i, (chosen, solve, reload_us, owner, interval, latency, upload, memory, clear) in enumerate(samples):
        require(chosen == (plan[i][0] if arm == 3 else arm), "wrong policy")
        require(0 <= reload_us <= solve <= owner <= latency <= interval and memory > 0, "timing")
        require((reload_us > 0) == (i == 6) and clear == audit[i][5], "recovery or contact")
        require((upload > 0) == (audit[i][1] > 0 or i == 6), "wrong publication")


def load(root, device, film):
    runs = []
    for mode in MODES:
        folder = root/(device if film else device+"Timing")
        data = json.loads((folder/mode/"trace.json").read_text())
        require(data["trial"] == mode and data["film"] == film, "wrong pass")
        require(data["platform"] == ("macOS" if device == "Mac" else "Android"), "wrong platform")
        validate(data)
        runs.append(data)
    return runs


if __name__ == "__main__":
    gallery.suite(__doc__, MODES, 480, install, PACKAGE, ["--combined"], "Combined", validate,
                  timeout=420, configurable_port=True, render_all=True, quit_after=30000, receiver=receive)
