"""Replay a common early-activation snapshot on Rapier and Godot Jolt.

Run from rust/. Export the castle fixtures with export.gd first (see SERVER_PHYSICS.md).
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
CASTLE = ("single", "bridge", "six", "ten")


def cube(index, position, velocity=(0, 0, 0)):
    key = dict(id=index, generation=1)
    member = dict(key=key, material=1, samples=1, rotation=[0, 0, 0, 1],
                  offset=[0, 0, 0], shapes=[{"Box": dict(half=[.5]*3, center=[0]*3)}])
    return dict(key=key, activation_tick=0, position=position, rotation=member["rotation"],
                center=[0]*3, angular=[0]*3, linear=velocity, mass=60, inertia=[10]*3,
                layer=8, mask=4294967295, ccd=True, sleeping=False, members=[member])


def controls(folder):
    ground = dict(id=1, tick=0, revision=1, origin=[0]*3,
                  faces=[[-20, 0, -20], [20, 0, 20], [20, 0, -20],
                         [-20, 0, -20], [-20, 0, 20], [20, 0, 20]])
    scenes = {
        "drop": [cube(1, [0, 5, 0])],
        "pile": [cube(i+1, [0, .6 + i*1.03, 0]) for i in range(8)],
        "strike": [cube(1, [-3, .6, 0], [12, 0, 0]), cube(2, [0, .6, 0])],
        "excavate": [cube(1, [0, 2, 0])],
        "pool": [cube(i+1, [i%8*1.2-4, 2+i%4, i//8*1.2-4]) for i in range(64)],
    }
    for name, bodies in scenes.items():
        terrain = [ground]
        if name == "excavate":
            terrain.append(dict(ground, tick=180, revision=2, origin=[0, -2, 0]))
        spec = dict(name=name, steps=360, bodies=bodies, terrain=terrain)
        (folder/f"{name}.json").write_text(json.dumps(spec))
    return list(scenes)


def run(command, log, workers):
    with log.open("w") as stream:
        env = dict(os.environ, RAYON_NUM_THREADS=str(workers))
        with subprocess.Popen(command, env=env, stdout=stream, stderr=subprocess.STDOUT) as proc:
            _, status, usage = os.wait4(proc.pid, 0)
            proc.returncode = os.waitstatus_to_exitcode(status)
    if proc.returncode or "ERROR:" in log.read_text():
        raise RuntimeError(f"Replay failed, see {log}")
    return usage.ru_maxrss / (1024**2 if sys.platform == "darwin" else 1024)


def center(state, local):
    x, y, z, w = state["rotation"]
    a, b, c = local
    u, v, t = 2*(y*c-z*b), 2*(z*a-x*c), 2*(x*b-y*a)
    return [p+d for p, d in zip(state["position"],
            (a+w*u+y*t-z*v, b+w*v+z*u-x*t, c+w*t+x*v-y*u))]


def metrics(scene, trace):
    steps = scene["steps"]
    times = sorted(trace["times_us"])
    frames = trace["frames"]
    if trace["hz"] != 60 or len(times) != steps or len(frames) != steps+1:
        raise ValueError("Incomplete trace")
    bodies = {b["key"]["id"]: b for b in scene["bodies"]}
    members = [m for b in bodies.values() for m in b["members"]]
    if len({m["key"]["id"] for m in members}) != len(members):
        raise ValueError("Duplicate owner")
    statics = {t["id"]: t["faces"] for t in scene["terrain"]}
    shapes = sum(len(m["shapes"]) for m in members) + sum(bool(f) for f in statics.values())
    if shapes != trace["colliders"]:
        raise ValueError("Unexpected collider count")
    first = rise = fall = 0.
    positions = {}
    for tick, frame in enumerate(frames):
        if len(frame) != len(bodies) or {s["key"]["id"] for s in frame} != bodies.keys():
            raise ValueError("Incomplete ownership")
        for state in frame:
            key = state["key"]["id"]
            body = bodies[key]
            if state["tick"] != tick or state["key"] != body["key"]:
                raise ValueError("Stale body")
            pos = center(state, body["center"])
            origin = center(body, body["center"])
            if not all(map(math.isfinite, pos + state["rotation"] + state["linear"] + state["angular"])):
                raise ValueError("Non-finite pose")
            if tick == 0 and (math.dist(pos, origin) > .0001 or
                              abs(1 - abs(sum(a*b for a, b in zip(state["rotation"], body["rotation"])))) > .0001 or
                              math.dist(state["angular"], body["angular"]) > .0001 or
                              math.dist(state["linear"], body["linear"]) > .0001):
                raise ValueError("Initial pose or momentum mismatch")
            if tick == 1:
                first = max(first, math.dist(pos, origin))
            rise = max(rise, pos[1]-origin[1])
            fall = max(fall, origin[1]-pos[1])
            positions[key] = pos
    name = scene["name"]
    if name in ("drop", "pool", "excavate"):
        target = -1.5 if name == "excavate" else .5
        if any(abs(p[1]-target) > .05 for p in positions.values()):
            raise ValueError(f"{name} missed floor")
    if name == "strike" and positions[2][0] < .25:
        raise ValueError("Missed secondary contact")
    if name == "pile" and any(p[1] < .4 for p in positions.values()):
        raise ValueError("Pile passed through ground")
    return dict(bodies=len(bodies), members=len(members), shapes=shapes,
                samples=sum(m["samples"] for m in members),
                kg=round(sum(b["mass"] for b in bodies.values()), 3),
                momentum=[sum(b["mass"]*b["linear"][i] for b in bodies.values()) for i in range(3)],
                first_m=round(first, 5), rise_m=round(rise, 5), fall_m=round(fall, 5),
                asleep=sum(s["sleeping"] for s in frames[-1]),
                step_ms=[round(times[math.ceil(steps*p)-1]/1000, 4) for p in (.50, .95, .99, 1.)],
                over_budget=sum(t > 1e6/60 for t in times))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--binary", type=Path, default=ROOT/"target/release/examples/rigid_server")
    parser.add_argument("--godot", default="godot")
    args = parser.parse_args()
    folder = args.folder.resolve()
    rows = []
    cases = list(CASTLE) + controls(folder)
    for workers in (1, 4):
        with tempfile.TemporaryDirectory() as tmp:
            settings = (ROOT/"demo/project.godot").read_text().replace(
                "[threading]", f"[threading]\nworker_pool/max_threads={workers}")
            (Path(tmp)/"project.godot").write_text(settings)
            for name in cases:
                fixture = folder/f"{name}.json"
                scene = json.loads(fixture.read_bytes())
                for engine in ("jolt", "rapier"):
                    stem = f"{name}-{engine}-{workers}"
                    path = folder/f"{stem}.json"
                    path.unlink(missing_ok=True)
                    cmd = [args.binary.resolve(), fixture, path] if engine == "rapier" else [
                        args.godot, "--headless", "--path", tmp, "--fixed-fps", "60",
                        "--script", ROOT/"scripts/physics/jolt.gd", "--", fixture, path]
                    rss = run(cmd, folder/f"{stem}.log", workers)
                    trace = json.loads(path.read_bytes())
                    if engine == "jolt" and trace["workers"] != workers:
                        raise ValueError("Worker setting did not apply")
                    row = dict(scene=name, engine=engine, workers=workers, peak_mib=round(rss, 1),
                               input_sha256=hashlib.sha256(fixture.read_bytes()).hexdigest(),
                               **metrics(scene, trace))
                    print(stem, row["step_ms"], row["asleep"], row["rise_m"], flush=True)
                    rows.append(row)
    (folder/"comparison.json").write_text(json.dumps(rows, indent=2)+"\n")


if __name__ == "__main__":
    main()
