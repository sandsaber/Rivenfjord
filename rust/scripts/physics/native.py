"""Replay one castle export on the standalone Jolt server. Run from rust/."""
import argparse
import contextlib
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess

from compare import CASTLE, controls, metrics, run

JOLT = Path("voxel-jolt/target/release/jolt_server")


def prepare(source, folder):
    folder.mkdir()
    removed = {}
    for case in CASTLE:
        removed[case] = int(subprocess.check_output([
            JOLT, "--prepare-castle", source/f"{case}.json", folder/f"{case}.json"]))
    (folder/"filtered.json").write_text(json.dumps(removed))
    controls(folder)


def trials():
    for threads in (1, 4):
        for case in (*CASTLE, "drop", "pile", "strike", "excavate", "pool"):
            yield case, threads, 1
        # Repeat the longer runs to expose warmup and throttling.
        for case in ("ten", "six"):
            yield case, threads, 2


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


@contextlib.contextmanager
def phone(serial, binary, inputs):
    def adb(*args):
        return subprocess.check_output(["adb", "-s", serial, *args], text=True,
                                       stderr=subprocess.STDOUT).strip()

    root = adb("shell", "mktemp -d /data/local/tmp/riven7b.XXXXXXXX")
    if not re.fullmatch(r"/data/local/tmp/riven7b\.[a-zA-Z0-9]{8}", root):
        raise RuntimeError(f"Unexpected scratch path {root!r}")
    print("Device scratch", root, flush=True)
    try:
        adb("push", binary, f"{root}/jolt")
        adb("shell", "chmod", "700", f"{root}/jolt")
        for name in sorted({trial[0] for trial in trials()}):
            path = inputs/f"{name}.json"
            adb("push", path, f"{root}/{path.name}")
            if adb("shell", "sha256sum", f"{root}/{path.name}").split()[0] != sha(path):
                raise ValueError(f"Device copy differs for {path.name}")

        def measure(fixture, trace, threads):
            cmd = (f"cd {root} && toybox time -v ./jolt {fixture.name} "
                   f"{trace.name} {threads} > {trace.stem}.log 2>&1")
            try:
                adb("shell", cmd)
            finally:
                adb("pull", f"{root}/{trace.stem}.log", trace.with_suffix(".log"))
            adb("pull", f"{root}/{trace.name}", trace)
            log = trace.with_suffix(".log").read_text()
            return int(re.search(r"Max RSS \(KiB\):\s*(\d+)", log)[1])/1024

        yield measure
    finally:
        adb("shell", f"rm -r {root} && test ! -e {root}")


def summarize(path, fixture, case, threads, repeat, rss):
    trace = json.loads(path.read_bytes())
    if (trace["threads"] != threads or trace["contacts"] is not None
            or trace["dropped_triangles"] or not trace["engine"].lower().startswith("jolt")):
        raise ValueError(f"Invalid native run {path.stem}")
    data = metrics(json.loads(fixture.read_bytes()), trace)
    times = trace["times_us"]
    row = dict(scene=case, engine="jolt", threads=threads, repeat=repeat,
               peak_mib=round(rss, 2), total_ms=round(sum(times)/1000, 3),
               first_second_ms=round(sum(times[:60])/1000, 3),
               **{k: data[k] for k in ("step_ms", "over_budget", "asleep",
                                      "first_m", "rise_m", "fall_m")})
    if case == "ten":
        # Exclude first-step initialization and stop before the first body sleeps.
        if not any(s["sleeping"] for frame in trace["frames"][:35] for s in frame):
            row["active_2_34_ms"] = round(sum(times[1:34])/1000, 3)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path, help="fresh output directory")
    parser.add_argument("--exports", type=Path, help="prepare a shared inputs folder from 7a")
    parser.add_argument("--inputs", type=Path, help="reuse previously prepared files")
    parser.add_argument("--device", help="adb serial, omit for the local machine")
    parser.add_argument("--target", type=Path, default=Path("target"))
    args = parser.parse_args()
    if bool(args.exports) == bool(args.inputs):
        parser.error("specify either --exports or --inputs")
    out = args.folder
    out.mkdir()
    inputs = args.inputs or out/"inputs"
    if args.exports:
        prepare(args.exports, inputs)
        shutil.copyfile(args.exports/"ten.visual.json", out/"ten.visual.json")
    arch = "aarch64-linux-android" if args.device else ""
    binary = args.target/arch/"release/jolt_server" if args.device else JOLT

    def local(fixture, trace, threads):
        return run([binary, fixture, trace, str(threads)], trace.with_suffix(".log"))

    runner = phone(args.device, binary, inputs) if args.device else contextlib.nullcontext(local)
    rows = []
    summary = dict(filtered=json.loads((inputs/"filtered.json").read_bytes()),
                   input_sha256={}, runs=rows)
    with runner as measure:
        for case, threads, repeat in trials():
            stem = f"{case}-jolt-{threads}" + ("-repeat" if repeat == 2 else "")
            path = out/f"{stem}.json"
            fixture = inputs/f"{case}.json"
            rss = measure(fixture, path, threads)
            summary["input_sha256"][case] = sha(fixture)
            row = summarize(path, fixture, case, threads, repeat, rss)
            rows.append(row)
            print(stem, row["total_ms"], row["step_ms"], row["asleep"], flush=True)
            (out/"results.json").write_text(json.dumps(summary, indent=2)+"\n")


if __name__ == "__main__":
    main()
