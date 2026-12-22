"""Replay a fixed ten-support release. Check every sampled native Jolt state."""
import argparse
import hashlib
import json
import math
from pathlib import Path
import struct
import subprocess

from native import JOLT, phone, sha
from rockfall_report import require


def encode(body):
    floats = body["position"] + body["rotation"] + body["linear"] + body["angular"]
    require(all(map(math.isfinite, floats)), "invalid pose")
    return struct.pack("<QQQ13f?", body["tick"], body["key"]["id"], body["key"]["generation"],
                       *floats, body["sleeping"])


def read(path, threads, steps, bodies):
    trace = json.loads(path.read_bytes())
    require(trace["threads"] == threads and trace["hz"] == 60 and not trace["dropped_triangles"],
            "unexpected replay settings")
    frames = trace["frames"]
    require(len(frames) == steps + 1 and len(frames[0]) == bodies, "incomplete replay")
    keys = [b["key"] for b in frames[0]]
    require(len({b["id"] for b in keys}) == bodies, "duplicate body")
    for tick, frame in enumerate(frames):
        require([b["key"] for b in frame] == keys and all(b["tick"] == tick for b in frame),
                "body order or clock changed")
    return frames


def rotate(q, vector):
    """Rotate a vector by an xyzw quaternion, allowing for f32 rounding."""
    x, y, z, w = q
    a, b, c = vector
    scale = 2 / (x*x + y*y + z*z + w*w)
    u, v, t = scale*(y*c-z*b), scale*(z*a-x*c), scale*(x*b-y*a)
    return (a+w*u+y*t-z*v, b+w*v+z*u-x*t, c+w*t+x*v-y*u)


def mechanical(body, state):
    q = state["rotation"]
    # position is the pose origin, linear velocity is at the centre of mass.
    height = state["position"][1] + rotate(q, body["center"])[1]
    omega = rotate([-q[0], -q[1], -q[2], q[3]], state["angular"])
    spin = .5 * sum(i*w*w for i, w in zip(body["inertia"], omega))
    linear = .5 * body["mass"] * sum(v*v for v in state["linear"])
    return linear + spin + body["mass"]*9.8*height


def passive_castle(scene, frames):
    """All dynamic bodies in the fixed scene. No terrain changes, kicks or splits."""
    require(all(g["tick"] == 0 for g in scene["terrain"]), "moving terrain invalidates the energy audit")
    bodies = {b["key"]["id"]: b for b in scene["bodies"]}
    mass = sum(b["mass"] for b in bodies.values())
    energies = [sum(mechanical(bodies[s["key"]["id"]], s) for s in frame) for frame in frames]
    require(all(map(math.isfinite, energies)), "non-finite energy")
    low = energies[0]
    gains = []
    for value in energies:
        low = min(value, low)
        gains.append((value-low)/mass)
    return dict(mass_kg=mass, final_delta_j=energies[-1]-energies[0],
                worst_gain_j_per_kg=max(gains), worst_tick=gains.index(max(gains)))


def compare(reference, frames):
    require(len(reference) == len(frames), "tick count changed")
    first = first_cm = None
    worst = 0.0
    digest = hashlib.sha256()
    for tick, (a, b) in enumerate(zip(reference, frames)):
        require(len(a) == len(b), "body count changed")
        for x, y in zip(a, b):
            require(x["key"] == y["key"], "body identity changed")
            row = encode(y)
            digest.update(row)
            error = math.dist(x["position"], y["position"])
            worst = max(worst, error)
            if first is None and encode(x) != row:
                first = [tick, x["key"]["id"]]
            if first_cm is None and error >= .01:
                first_cm = [tick, x["key"]["id"]]
    return dict(sha256=digest.hexdigest(), first_difference=first, first_cm_difference=first_cm, max_m=worst)


def run(inputs, out, device):
    out.mkdir()
    fixture = inputs/"ten.json"
    scene = json.loads(fixture.read_bytes())
    steps, bodies = scene["steps"], len(scene["bodies"])
    results = dict(scene_sha256=sha(fixture), steps=steps, bodies=bodies, runs={}, comparisons={})
    baseline = None

    def trials(name, launch):
        nonlocal baseline
        local = None
        for n, threads in enumerate((1, 4, 4, 1), 1):
            tag = f"{name}-{n}-t{threads}"
            path = out/(tag+".json")
            launch(path, threads)
            frames = read(path, threads, steps, bodies)
            if local is None:
                local = frames
            if baseline is None:
                baseline = frames
            results["runs"][tag] = {**compare(local, frames), "energy": passive_castle(scene, frames)}
            if local is not baseline and local is frames:
                results["comparisons"]["desktop_to_device"] = compare(baseline, frames)

    trials("desktop", lambda path, t: subprocess.run([JOLT, fixture, path, str(t)], check=True))
    if device:
        with phone(device, {"jolt": Path("target/aarch64-linux-android/release/jolt_server")}, inputs) as measure:
            trials("device", lambda path, t: measure("jolt", fixture, path, t))
    (out/"repeat.json").write_text(json.dumps(results, indent=2)+"\n")
    print(json.dumps(results, indent=2))
    return all(r["first_difference"] is None for r in results["runs"].values())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("inputs", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--device")
    args = parser.parse_args()
    raise SystemExit(0 if run(args.inputs, args.out, args.device) else 1)
