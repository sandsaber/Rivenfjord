#!/usr/bin/env python3
"""Every bench of voxel-core in two builds of the same sources, in turn: the
functions placed as the compiler places them (plain), and aligned to 64 bytes.

Usage, from rust/:
    python3 scripts/bench_align_series.py [--rounds N] [--jobs N] [--bench NAME ...]
        [--output DIR] [--build-only | --run-only] [--resume]
        [--warm-up-time S] [--measurement-time S] [--dry-run]
    python3 scripts/bench_align_series.py --summarize DIR

This is the series the gate asks of its lead of the alignment of the functions
(RELEASE_GATE.md, "Not verified"): `-C llvm-args=-align-all-functions=6` made
the kernel of meshing 4.2 per cent quicker in its own bench, and the question
is what it does to every hot path. The two builds differ in RUSTFLAGS only and
each has a target directory of its own, under --output
(target/bench-align-series by default). A series is rounds of both builds with
the first of a round alternating, so that a drift of the host touches the two
alike; every bench binary runs with --bench, and criterion's output of each
run is kept. A run is written under a temporary name and renamed once the
binary has exited with 0, so --resume keeps the runs that ended and repeats
the others. With --bench only the bench targets named are built and run.

The summary takes, of each id, the typical estimate criterion prints, in
microseconds, aligned against plain. Per bench and for all of them: the ratio
of the sums of the runs ("by time"), the mean of the ratios of the ids
("by id"), the ratio of each round by time, and how many ids are quicker or
slower by more than 2 per cent; then the ids that take 20 µs or more, or are
off by more than 2 per cent. The rule of the decision is the gate's: the flag
is taken only on a measured gain and dropped under 2 per cent.

Run it on a quiet machine: a build or a game beside it is noise of a few per
cent, as much as what is to be read. With --summarize nothing is built or run.
The builds link with LTO, a few gigabytes at a time and more than one at
once; --jobs keeps them few on a machine with little memory.

Exit codes:
    0   the builds and the series ran whole and every id is on both sides;
        or the summary was printed and no id is missing
    1   a build failed, a bench binary failed, an id is missing on one side,
        a bench asked for is not built, or the builds are not there for --run-only
"""
import argparse
from datetime import datetime, timezone
import json
import os
import platform
import re
import statistics
import subprocess
import sys
from pathlib import Path

RUST = Path(__file__).resolve().parents[1]
CRATE = "voxel-core"
# The two builds: what each adds to RUSTFLAGS.
BUILDS = {"plain": "", "aligned": "-C llvm-args=-align-all-functions=6"}
OFF = 0.02  # an id is quicker or slower by more than this
SLOW_US = 20.0  # the ids that take at least this are listed whatever their ratio
ANSI = re.compile(r"\x1b\[[0-9;]*m")
# The line criterion prints for a measurement: `id   time:   [lower typical upper]`. An
# id longer than 23 characters stands on the line before, and the time line is indented.
TIME = re.compile(r"^(.*?)\s*time:\s+\[([0-9.e+-]+) (\S+) ([0-9.e+-]+) (\S+) ([0-9.e+-]+) (\S+)\]")
UNITS = {"ns": 1e-3, "µs": 1.0, "us": 1.0, "ms": 1e3, "s": 1e6}


def read_runs(text):
    """The typical estimate of every id of one run of a bench binary, in microseconds.
    An id measured twice in the run keeps its last measurement."""
    runs, before = {}, ""
    for line in ANSI.sub("", text).splitlines():
        match = TIME.match(line)
        if not match:
            before = line
            continue
        runs[match.group(1).strip() or before.strip()] = float(match.group(4)) * UNITS[match.group(5)]
    return runs


def build(which, target_dir, jobs, benches=(), dry_run=False):
    """Builds the bench targets of the crate named in `benches`, or every one of them, as the
    build has its flags. Returns {bench: executable}, {} for a dry run, None when the build failed."""
    env = dict(os.environ)
    if BUILDS[which]:
        env["RUSTFLAGS"] = (env.get("RUSTFLAGS", "") + " " + BUILDS[which]).strip()
    env["CARGO_TARGET_DIR"] = str(target_dir)
    command = ["cargo", "bench", "--locked", "-p", CRATE, "--no-run", "--message-format=json-render-diagnostics"]
    for bench in benches:
        command += ["--bench", bench]
    if jobs:
        command += ["-j", str(jobs)]
    if dry_run:
        print(" ".join(filter(None, [f"RUSTFLAGS={env['RUSTFLAGS']!r}" if BUILDS[which] else "",
                                    f"CARGO_TARGET_DIR={target_dir}", *command])))
        return {}
    result = subprocess.run(command, cwd=RUST, env=env, stdout=subprocess.PIPE, text=True)
    executables = {}
    for line in result.stdout.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue  # a line that is not a message of cargo
        target = message.get("target", {})
        if (message.get("reason") == "compiler-artifact" and message.get("executable")
                and "bench" in target.get("kind", [])):
            executables[target["name"]] = message["executable"]
    if result.returncode != 0 or not executables:
        print(f"the {which} build failed with exit {result.returncode}", file=sys.stderr)
        return None
    return executables


def measure(executable, arguments, path, home):
    """Runs one bench binary with criterion's data under `home`; its output goes to
    `path` once the binary has exited with 0. Returns the exit code."""
    path.parent.mkdir(parents=True, exist_ok=True)
    part = path.with_name(path.name + ".part")
    with part.open("w") as stream:
        code = subprocess.run([executable, "--bench", *arguments], cwd=RUST, env=dict(os.environ, CRITERION_HOME=str(home)),
                              stdout=stream, stderr=subprocess.STDOUT).returncode
    if code == 0:
        part.replace(path)
    return code


def load_runs(output):
    """{build: {bench: {round: {id: microseconds}}}} of the runs kept under `output`."""
    runs = {which: {} for which in BUILDS}
    for which in BUILDS:
        for path in sorted((output / which).glob("*.r*.txt")):
            runs[which].setdefault(path.name.rsplit(".r", 1)[0], {})[int(path.stem.rsplit(".r", 1)[1])] = read_runs(path.read_text())
    return runs


def ids(runs):
    """{build: {(bench, id)}} of what each side measured."""
    return {which: {(bench, name) for bench, rounds in by_bench.items() for measured in rounds.values() for name in measured}
            for which, by_bench in runs.items()}


def compared(runs):
    """{bench: {id: (the plain runs, the aligned runs)}} over the rounds in which both sides
    measured the id, in the order of the rounds."""
    out = {}
    for bench, rounds in runs["plain"].items():
        other = runs["aligned"].get(bench, {})
        for number, measured in sorted(rounds.items()):
            for name, value in measured.items():
                if name in other.get(number, {}):
                    plain, aligned = out.setdefault(bench, {}).setdefault(name, ([], []))
                    plain.append(value)
                    aligned.append(other[number][name])
    return out


def ratio(aligned, plain):
    """The change of the sums, as plain is 1; None when a side is empty."""
    if not plain or not aligned:
        return None
    return sum(aligned) / sum(plain) - 1.0


def round_ratio(runs, number, benches):
    """The ratio by time of one round over `benches`, of the ids both sides measured in it."""
    plain, aligned = [], []
    for bench in benches:
        mine = runs["plain"].get(bench, {}).get(number, {})
        other = runs["aligned"].get(bench, {}).get(number, {})
        plain += [value for name, value in mine.items() if name in other]
        aligned += [value for name, value in other.items() if name in mine]
    return ratio(aligned, plain)


def pct(value):
    return "     —" if value is None else f"{value:+6.1%}"


def summary(runs):
    """The summary of a series, as lines: a row per bench, the whole, and the ids to look at."""
    per = compared(runs)
    lines = [f"{'bench':26} {'ids':>3}  {'by time':>7}  {'by id':>7}  {'quicker':>7}  {'slower':>7}  by round"]
    rounds = sorted({number for by_bench in runs["plain"].values() for number in by_bench}
                    | {number for by_bench in runs["aligned"].values() for number in by_bench})

    def row(label, benches):
        plain = [value for bench in benches for pair in per.get(bench, {}).values() for value in pair[0]]
        aligned = [value for bench in benches for pair in per.get(bench, {}).values() for value in pair[1]]
        per_id = [ratio(pair[1], pair[0]) for bench in benches for pair in per.get(bench, {}).values()]
        known = [value for value in per_id if value is not None]
        by_round = [round_ratio(runs, number, benches) for number in rounds]
        quicker = sum(1 for value in known if value < -OFF)
        slower = sum(1 for value in known if value > OFF)
        return (f"{label:26} {len(known):3d}  {pct(ratio(aligned, plain))}  "
                f"{pct(statistics.mean(known)) if known else '     —'}  {quicker:7d}  {slower:7d}  "
                + " ".join(f"{number}:{pct(value).strip()}" for number, value in zip(rounds, by_round)))

    for bench in sorted(per):
        lines.append(row(bench, [bench]))
    lines.append(row("all", sorted(per)))
    lines.append("\nids that take 20 µs or more, or are off by more than 2 per cent (the means of the runs, µs):")
    listed = []
    for bench, measured in per.items():
        for name, (plain, aligned) in measured.items():
            value = ratio(aligned, plain)
            if value is not None and (statistics.mean(plain) >= SLOW_US or abs(value) > OFF):
                listed.append((statistics.mean(plain), f"{bench}/{name}", statistics.mean(aligned), value))
    for plain, name, aligned, value in sorted(listed, reverse=True):
        lines.append(f"  {name:60s} plain {plain:10.3f} aligned {aligned:10.3f}  {pct(value)}")
    return lines


def host():
    """What the series is to be read by: the system, the processor, the threads, the memory."""
    info = {"system": platform.platform(), "threads": os.cpu_count()}
    try:
        for line in Path("/proc/cpuinfo").read_text().splitlines():
            if line.startswith("model name"):
                info["cpu"] = line.split(":", 1)[1].strip()
                break
        for line in Path("/proc/meminfo").read_text().splitlines():
            if line.startswith("MemTotal"):
                info["memory_gib"] = round(int(line.split()[1]) / 2 ** 20, 1)
                break
    except OSError:
        pass  # not a Linux host: the processor is left out
    return info


def git(*arguments):
    result = subprocess.run(["git", *arguments], cwd=RUST, stdout=subprocess.PIPE, text=True)
    return result.stdout.strip() if result.returncode == 0 else None


def now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def start_record():
    """What a series is to be read by: when it began, of which commit, with which compiler, on which host."""
    return {"started": now(), "commit": git("rev-parse", "HEAD"), "host": host(), "loadavg_at_start": loadavg(),
            "rustc": subprocess.run(["rustc", "--version"], stdout=subprocess.PIPE, text=True).stdout.strip()}


def loadavg():
    try:
        return Path("/proc/loadavg").read_text().split()[0]
    except (OSError, IndexError):
        return None


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n", 1)[0])
    parser.add_argument("--rounds", type=int, default=3, help="rounds of both builds (3)")
    parser.add_argument("--jobs", type=int, default=0, help="passed to cargo as -j; 0 is cargo's own choice")
    parser.add_argument("--bench", action="append", help="only this bench target (repeatable); all by default")
    parser.add_argument("--output", default=str(RUST / "target" / "bench-align-series"),
                        help="where the two target directories, the runs and the summary go")
    parser.add_argument("--build-only", action="store_true", help="build the two and stop")
    parser.add_argument("--run-only", action="store_true", help="run the binaries builds.json names, built earlier")
    parser.add_argument("--resume", action="store_true", help="keep the runs that ended and repeat the others")
    parser.add_argument("--warm-up-time", type=float, default=0.5, help="seconds per id (0.5)")
    parser.add_argument("--measurement-time", type=float, default=1.5, help="seconds per id (1.5)")
    parser.add_argument("--dry-run", action="store_true", help="print the commands and run none")
    parser.add_argument("--summarize", metavar="DIR", help="print the summary of a series under DIR and run nothing")
    options = parser.parse_args()
    output = Path(options.output).resolve()
    if options.summarize:
        runs = load_runs(Path(options.summarize).resolve())
        missing = ids(runs)["plain"] ^ ids(runs)["aligned"]
        print("\n".join(summary(runs)))
        for bench, name in sorted(missing):
            print(f"missing on one side: {bench}/{name}", file=sys.stderr)
        return 1 if missing else 0
    if options.build_only and options.run_only:
        parser.error("--build-only and --run-only together")
    output.mkdir(parents=True, exist_ok=True)
    record = start_record()
    record_path = output / "series.json"
    if record_path.is_file():
        earlier = json.loads(record_path.read_text())
        if earlier.get("commit") != record["commit"]:
            print(f"the series under {output} was made at {earlier.get('commit')}, not at {record['commit']}: "
                  "give another --output or remove the directory", file=sys.stderr)
            return 1
    record_path.write_text(json.dumps(record, indent=1, sort_keys=True))
    builds_path = output / "builds.json"
    asked = sorted(options.bench) if options.bench else None
    if options.run_only:
        if not builds_path.is_file():
            print(f"no {builds_path}: build first, without --run-only", file=sys.stderr)
            return 1
        builds = json.loads(builds_path.read_text())
    else:
        builds = {}
        for which in BUILDS:
            executables = build(which, output / which, options.jobs, asked, options.dry_run)
            if executables is None:
                return 1
            builds[which] = executables
        if options.dry_run:
            print(f"{options.rounds} rounds; the first build of a round alternating; "
                  f"{options.warm_up_time} s of warm-up and {options.measurement_time} s of measurement an id; "
                  f"the runs and the summary under {output}")
            return 0
        builds_path.write_text(json.dumps(builds, indent=1, sort_keys=True))
    if options.build_only:
        for which in BUILDS:
            print(f"{which}: " + ", ".join(sorted(builds[which])))
        return 0
    benches = asked if asked is not None else sorted(builds["plain"])
    if not benches:
        print("no bench target was built", file=sys.stderr)
        return 1
    for bench in benches:
        if bench not in builds["plain"] or bench not in builds["aligned"]:
            print(f"{bench} is not a bench target of {CRATE}, or was not built under {output}, where the builds "
                  f"name: {', '.join(sorted(builds['plain'])) or 'none'}", file=sys.stderr)
            return 1
    arguments = ["--warm-up-time", str(options.warm_up_time), "--measurement-time", str(options.measurement_time), "--noplot"]
    runs = {which: {} for which in BUILDS}
    failed = False
    print(f"{len(benches)} bench{'es' if len(benches) != 1 else ''}, {options.rounds} rounds, of {record['commit']}; "
          f"the load average at the start {record['loadavg_at_start']}", flush=True)
    for number in range(1, options.rounds + 1):
        order = list(BUILDS) if number % 2 else list(BUILDS)[::-1]
        for which in order:
            for bench in benches:
                path = output / which / f"{bench}.r{number}.txt"
                if options.resume and path.is_file():
                    runs[which].setdefault(bench, {})[number] = read_runs(path.read_text())
                    print(f"round {number} {which} {bench}: kept, {len(runs[which][bench][number])} ids", flush=True)
                    continue
                code = measure(builds[which][bench], arguments, path, output / "criterion" / which)
                runs[which].setdefault(bench, {})[number] = read_runs(path.read_text()) if code == 0 else {}
                print(f"round {number} {which} {bench}: "
                      + (f"{len(runs[which][bench][number])} ids" if code == 0 else f"exit {code}"), flush=True)
                failed |= code != 0
    record.update(finished=now(), loadavg_at_end=loadavg(), benches=benches, rounds=options.rounds,
                  arguments=arguments)
    record_path.write_text(json.dumps(record, indent=1, sort_keys=True))
    text = "\n".join(summary(runs))
    missing = ids(runs)["plain"] ^ ids(runs)["aligned"]
    (output / "summary.txt").write_text(text + "".join(f"\nmissing on one side: {bench}/{name}" for bench, name in sorted(missing)) + "\n")
    print(text)
    for bench, name in sorted(missing):
        print(f"missing on one side: {bench}/{name}", file=sys.stderr)
    return 1 if failed or missing else 0


if __name__ == "__main__":
    sys.exit(main())
