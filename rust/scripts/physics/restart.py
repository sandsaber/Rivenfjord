"""Stop a castle server mid-fall and verify a cold start from its only save."""
import argparse
import json
import math
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
BIN = ROOT/"voxel-jolt/target/release"


def inventory(scene):
    result = []
    members = set()
    for b in scene["bodies"]:
        group = []
        for m in b["members"]:
            key = m["key"]["id"]
            if key in members:
                raise ValueError(f"duplicate member {key}")
            members.add(key)
            group.append([m["key"], m["material"], m["samples"]])
        result.append(dict(key=b["key"], members=group, mass=b["mass"]))
    return sorted(result, key=lambda x: x["key"]["id"])


def verify(scene, before, after, control, visual):
    expected = inventory(scene)
    seam = before["last"]
    if (before["pid"] == after["pid"] or before["first"] != 0
            or after["first"] != seam or before["hz"] != 60 or after["hz"] != 60):
        raise ValueError("invalid process or tick boundary")
    for field in ("district_crc", "inventory", "colliders", "terrain"):
        if before[field] != after[field]:
            raise ValueError(f"changed {field}")
    if expected != after["inventory"] or before["damage_after"] != after["damage_before"]:
        raise ValueError("lost ownership or damage")
    keys = [b["key"] for b in expected]
    for trace in (before, after):
        if len(trace["frames"]) != trace["last"] - trace["first"] + 1:
            raise ValueError("missing frame")
        for tick, frame in enumerate(trace["frames"], trace["first"]):
            if [s["key"] for s in frame] != keys or any(s["tick"] != tick for s in frame):
                raise ValueError(f"incomplete ownership at tick {tick}")
            for state in frame:
                if not all(map(math.isfinite, state["position"] + state["rotation"]
                               + state["linear"] + state["angular"])):
                    raise ValueError("invalid motion")
                x, y, z = state["position"]
                if not (-128 < x < 64 and -64 < y < 64 and -192 < z < 16):
                    raise ValueError(f"body {state['key']} escaped terrain at tick {tick}")
    a, b = before["frames"][-1], after["frames"][0]
    errors = {}
    for field in ("position", "rotation", "linear", "angular"):
        def error(x, y):
            v, w = x[field], y[field]
            d = math.dist(v, w)
            return min(d, math.dist(v, [-q for q in w])) if field == "rotation" else d
        errors[field] = max(error(x, y) for x, y in zip(a, b))
    if max(errors.values()) > .0001 or any(x["sleeping"] != y["sleeping"] for x, y in zip(a, b)):
        raise ValueError(f"discontinuous restore {errors}")
    # Track the moving tower rather than accepting motion of unrelated furniture.
    def host(name):
        return next(i for i, body in enumerate(expected)
                    if any(visual["sources"][str(m[0]["id"])] == name for m in body["members"]))

    tower = host("Salt")
    if (control["inventory"] != expected or control["frames"][:seam+1] != before["frames"]
            or control["last"] != after["last"]):
        raise ValueError("uninterrupted reference has different initial conditions")
    # The next tick must advance immediately, with the original direction
    # and velocity. Later contacts can diverge after cold reconstruction.
    resumed = after["frames"][1][tower]
    reference = control["frames"][seam+1][tower]
    position_error = math.dist(resumed["position"], reference["position"])
    velocity_error = math.dist(resumed["linear"], reference["linear"])
    if (resumed["position"][1] >= a[tower]["position"][1]
            or position_error > .001 or velocity_error > .05):
        raise ValueError("unexpected first step after restart")
    end_errors = {name: math.dist(after["frames"][-1][host(name)]["position"],
                                  control["frames"][-1][host(name)]["position"])
                  for name in ("Salt", "SaltChest")}
    speed = math.hypot(*a[tower]["linear"])
    fall = a[tower]["position"][1] - after["frames"][-1][tower]["position"][1]
    if speed < 1 or fall < 15 or not before["damage_after"]:
        raise ValueError("expected an active collapse and a post-restart fall")
    return dict(first_pid=before["pid"], second_pid=after["pid"], tick=seam,
                bodies=len(keys), members=sum(len(g["members"]) for g in expected),
                samples=sum(m[2] for g in expected for m in g["members"]),
                damage_records=len(before["damage_after"]), terrain=after["terrain"],
                colliders=after["colliders"], errors=errors,
                first_step_error_m=position_error, first_step_error_m_s=velocity_error,
                final_control_offset_m=end_errors, speed_m_s=speed, fall_m=fall,
                save_ms=before["save_ms"], load_ms=after["load_ms"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    args = parser.parse_args()
    folder = args.folder.resolve()
    scene, art = folder/"ready.json", folder/"restart.visual.json"
    before, after = folder/"before.json", folder/"after.json"
    save = folder/"world.rvj"
    if any((folder/f).exists() for f in ("world.rvj", "proof.json", "before.json", "after.json")):
        parser.error("use a fresh export directory")
    subprocess.run([BIN/"jolt_server", "--prepare-castle", folder/"restart.json", scene], check=True)
    subprocess.run([BIN/"castle_server", "start", scene, art, "300", save, before], check=True)
    # First process has exited. No scene, seed, art or previous trace is
    # supplied to the second process, even in its working directory.
    with tempfile.TemporaryDirectory() as empty:
        subprocess.run([BIN/"castle_server", "resume", save, "780", after], cwd=empty, check=True)
        control = Path(empty)/"control.json"
        subprocess.run([BIN/"castle_server", "start", scene, art, "780",
                        Path(empty)/"control.rvj", control], check=True)
        report = verify(*(json.loads(path.read_bytes())
                          for path in (scene, before, after, control, art)))
    report["bytes"] = save.stat().st_size
    (folder/"proof.json").write_text(json.dumps(report, indent=2)+"\n")
    print("COLD RESTART PASS", report)


if __name__ == "__main__":
    main()
