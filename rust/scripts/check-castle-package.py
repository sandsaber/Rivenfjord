"""Run motion and persistence regressions against a trusted Shattered Coast ZIP."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

from coast_process import extract


CASES = ("footing", "single", "bridge", "six", "ten", "cascade")
BACKENDS = {"jolt": "JoltPhysicsDirectSpaceState3D", "godot": "GodotPhysicsDirectSpaceState3D"}


def check(args):
    digest = hashlib.sha256(args.archive.read_bytes()).hexdigest()
    if args.archive.with_suffix(".zip.sha256").read_text().split() != [digest, args.archive.name]:
        raise ValueError("Archive and SHA-256 sidecar disagree")
    args.out.mkdir()
    results = []
    with tempfile.TemporaryDirectory() as work:
        root = Path(work)
        with zipfile.ZipFile(args.archive) as source:
            extract(source, root)
        project = root/"Rivenfjord"
        for run in range(args.repeats):
            for case in CASES:
                name = f"{case}-{run+1}"
                options = ["--long"]
                if case != "six":
                    options.append("--"+case)
                result = invoke(project, args.out, name, "--fixed-fps", "60", "--script",
                                "res://tools/castle_motion_check.gd", "--", *options)
                row = read_report(result, "MOTION_JSON", name, args)
                if row["mode"] != ("six" if case == "cascade" else case) or row["cascade"] != (case == "cascade"):
                    raise ValueError(f"{name} ran the wrong case")
                ok = (passed(result, "CASTLE MOTION PASS") and row["passed"] and
                      not row["errors"] and row["observation_ticks"] == 900)
                results.append(dict(case=name, passed=ok, errors=row["errors"],
                                    bodies=row["summary"].get("bodies")))
                print(name, "PASS" if ok else "FAIL", row["errors"][:2], flush=True)

        for profile in ("low", "medium", "high"):
            result = invoke(project, args.out, profile, "--max-fps", "60", "--script",
                            "res://tools/world_interaction_check.gd", "--", "--profile="+profile, timeout=200)
            row = read_report(result, "WORLD_INTERACTION_JSON", profile, args)
            ok = (passed(result, "WORLD INTERACTION PASS") and row["profile"] == profile
                  and row["passed"] and not row["errors"]
                  and row["saved_bodies"] == row["matched_saved_bodies"] > 0)
            results.append(dict(case=profile, passed=ok, errors=row["errors"],
                                saved=row["saved_bodies"], matched=row["matched_saved_bodies"]))
            print(profile, "PASS" if ok else "FAIL", flush=True)

        result = invoke(project, args.out, "damage", "--max-fps", "60", "--script",
                        "res://tools/world_damage_check.gd", "--", "--profile=high")
        ok = passed(result, "WORLD DAMAGE PASS")
        results.append(dict(case="damage", passed=ok))
        print("damage", "PASS" if ok else "FAIL", flush=True)

        if args.cycles:
            script = Path(__file__).with_name("check-world-soak.gd").resolve()
            result = invoke(project, args.out, "cycles", "--script", str(script), "--",
                            f"--rapid-cycles={args.cycles}", timeout=120+args.cycles*30)
            ok = passed(result, f"SOAK PASS {args.cycles} cycles,")
            results.append(dict(case="cycles", passed=ok, requested=args.cycles))
            print("cycles", "PASS" if ok else "FAIL", flush=True)

    report = dict(archive=args.archive.name, sha256=digest, revision=args.revision,
                  backend=BACKENDS[args.backend], checks=results)
    (args.out/"summary.json").write_text(json.dumps(report, indent=2)+"\n")
    return all(r["passed"] for r in results)


def read_report(result, marker, name, args):
    reports = [json.loads(line.split(" ", 1)[1]) for line in result.stdout.splitlines()
               if line.startswith(marker+" ")]
    if len(reports) != 1:
        raise ValueError(f"{name} produced no unique {marker} report")
    row = reports[0]
    if row["binary_revision"] != args.revision or row["physics_backend"] != BACKENDS[args.backend]:
        raise ValueError(f"{name} ran {row['binary_revision']} on {row['physics_backend']}")
    return row


def invoke(project, out, name, *options, timeout=120):
    home = project.parent/name
    home.mkdir()
    result = subprocess.run(["bash", "start.sh", "--headless", *options], cwd=project,
                            env={**os.environ, "HOME": str(home), "XDG_DATA_HOME": str(home)},
                            text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=timeout)
    (out/f"{name}.log").write_text(result.stdout)
    return result


def passed(result, marker):
    return result.returncode == 0 and marker in result.stdout and not any(
        item in result.stdout for item in ("ERROR:", "panicked at", "leaked at exit", "FAIL "))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--backend", choices=BACKENDS, required=True)
    parser.add_argument("--revision", required=True, help="Full expected Git hash of the native library")
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--cycles", type=int, default=20, help="Rapid district cycles, 0 to skip")
    opts = parser.parse_args()
    if opts.repeats < 1 or not 0 <= opts.cycles <= 1000:
        parser.error("Use positive repeats and 0 to 1000 cycles")
    raise SystemExit(0 if check(opts) else 1)
