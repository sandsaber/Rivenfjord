# The arena limit of glibc: its price in the frame

The [guide](../../COAST_BENCH.md#where-the-rise-of-the-third-measurement-is)
attributes the rise of resident memory in the `endurance` workload to the
storage of the measurement and to the arenas of glibc, and shows that
`MALLOC_ARENA_MAX=2` makes RSS flat. That was single trials. This record
measures the limit by the protocol of the goals, two trials to a side,
to answer what the flat RSS costs, in the frame and in the jobs on the
workers. The numbers and the verdict are in the guide:
[the arena limit by the protocol of the goals](../../COAST_BENCH.md#the-arena-limit-by-the-protocol-of-the-goals).

## Protocol

Ryzen AI Max+ 395, Radeon 8060S, Mesa 26.3.2 RADV, Linux 7.3.9, Godot
4.8 stable `6b1d9928d`, Vulkan Mobile, Godot Physics, CPU governor
`powersave`. Every trial ran in a new process on a private headless
gamescope with a private data folder, 1920 × 1080 in Smooth mode, two
seconds of warm-up, through `scripts/benchmark-coast.py --watch-amdgpu`.
The build is `2afef62dd`: demo SHA-256
`f6d5c8f1f821eec61a3b5e36d11ba8b89d9a9b6f678b01af791e6808c87b04f6`,
native library SHA-256
`983255eff1d16989d37d17b134b9b1c82f18d2c44908cf5fb539ed92104616a1`, in
every trial. The day is 19 December 2026, from 14:39 to 16:02 EET.

The five endurance trials that the reset left ran on 20 December 2026,
from 01:21 to 02:25 EET, on the tree of `0e5dfbffc`: demo SHA-256
`f8ff16975582159e8ab927080336ad124adb75e1cecabee1fad57c834681997a`,
which is the demo of `b1c6f6ef9`, and native library SHA-256
`153b7264e45d2267eae66a3eae7cb2854879802c6a88bc210717ebf7d649e900`,
built on 19 December at 22:46. The core and the binding of that library
are those of `70a05dada`; `b1c6f6ef9` differs from them by the refusal of a
`.vox` file whose root has id −1, which the workload does not reach. Each
of the five was launched with the desktop locked and a one-minute load
average of 1.5 or less.

The limit is one variable of the launch environment,
`--env MALLOC_ARENA_MAX=2`; each report names it under `run.env`, and
so does the first record of its trace.

- **Uncapped.** `edit`, `collapse`, `debris`, `save` and `voxelize` for
  16 seconds. The sides alternated for each workload in turn: without
  the limit, with it, without, with.
- **Capped.** The same five at `--frame-cap 60`, 16 seconds, two rounds
  of without-then-with. The report of the checkout's meter counts the
  frames over 16.67 ms only, which at a cap of 60 is half of the frames;
  this lane ran on a copy of the demo whose meter counts the frames over
  18 and 25 ms as well. The copy is the checkout of `2afef62dd` with
  `capped/meter.patch` applied, five lines of `tools/coast_bench_metrics.gd`
  that add the two counters and nothing else; applied to the checkout,
  the patch gives the demo hash of these reports,
  `e4b49b6700ab35ebe8af33bf39f0936775dd7dc33407a19119875b33aba060db`.
  The library is the same as in the other lanes. The recipe is under
  Reproduce.
- **Endurance.** Uncapped, in steps: 180 seconds, and 600 only when the
  verdict of the 180 s trial passed. Planned twice to a side, eight
  trials; eight ran: three on 19 December, before
  [the GPU reset](#the-gpu-reset), and the five that it left on 20
  December. Every verdict passed, and the eight are in the guide's table
  of [nothing accumulates](../../COAST_BENCH.md#nothing-accumulates).

**On 19 December the host was not reserved, and the rule of the quiet
host was not met.** The desktop was in use: a browser's media decoder and the window
of the session that ran the measurement were the largest of its
programs. They took 0.9 to 1.3 cores in 37 of the 45 trials, 1.4 to
1.6 in six and 2.5 to 2.6 in the first two, and their worst five
seconds reached 2.0 to 3.6 cores in five trials: no trial of the
record ran without them. The one-minute load average before the
launches was 1.07 to 2.56: above 1.5 in 16 trials (5 of 22 uncapped,
9 of 20 capped, 2 of 3 endurance), after a wait for a lull that the
desktop's own load did not give. The rule of the measurement asks that
such a trial be repeated, and none of the 16 was: a repetition would
have run under the same desktop, which kept its load all through the
record. The rule is unmet in this record, and closing it takes the
sixteen again on a host whose load average stays at 1.5 or less. So no
pair of trials ran on a quiet host, and the differences between the
sides rest on the alternation, which gives both much the same
background, not on a reserved machine.
The other half of the rule holds: no recorded trial ran while a Godot
of another session existed, since the runner stops a trial at one, and
it stopped two trials of `save` with the limit, 2 and 12 seconds into
them, neither with a report. One was the second trial with the limit of
that workload's first batch and the other the first of its second; both
batches are in the record. `trials.csv` gives every trial's background:
the load average before its launch, the mean of the other programs'
cores while it ran and their worst five seconds. `host.csv` has the
per-second readings inside the trials. Whether that background changes
the cost is not established: of the ten pairs without a cap one ran
under 2.5 cores of other programs, the first of `edit`, and shows
+2.3% of p99, inside the -0.5% to +11.2% of the nine that ran under
1.0 to 1.6 cores; the next section has the ten. The levels of this
record are this day's on that desktop and are not compared with the
third measurement's; the two sides of a workload are.

**On 20 December the desktop was locked, and the rule was met at the
five launches and in three of the five trials.** The one-minute load
average before them was 1.39, 1.48, 0.24, 1.22 and 1.07. Other programs
took 0.15 to 0.36 cores on average in the three trials after 02:00 and
2.2 in the first two, from 01:21 to 01:40, while the browser was still
open; the sampler of that night names no program, so what took them is
not recorded. The one-minute load average inside the first two trials
averaged 3.4 and 3.0, against 1.2, 1.5 and 1.8 in the three after 02:00,
with the trial's own 1.1 cores in each of the five.
The rule asks the average before the launch, and each of the five is
within it; the background inside each is in `trials.csv`, and the three
after 02:00 are the ones on a quiet desktop. No Godot of another session
existed in the five. Their rows in `host.csv` come from the reports' own
samples, the busy percentage of the machine and of the game, and from
that sampler for the load average; on 19 December a sampler of the
process tree of the trial read 1.48 cores of other programs in the trial
of 180 s without the limit, where the samples of the same report give
1.40.

## The pairs and their background

The ten pairs without a cap, in the order they ran. The cores are what
the other programs of the machine took while each trial ran, on
average, and the time is that of the trial without the limit, in UTC.
A cost is with the limit against without it, and a positive value is
worse in both cost columns.

| Pair | Started, UTC | Other programs, cores, without / with | p99 ms, without > with | Cost of p99 | FPS, without > with | FPS lost |
|---|---|---|---|---:|---|---:|
| `edit`, first | 12:39:27 | 2.58 / 2.48 | 7.238 > 7.405 | +2.3% | 712.2 > 698.7 | +1.9% |
| `edit`, second | 12:53:08 | 1.18 / 1.23 | 7.147 > 7.443 | +4.1% | 692.8 > 692.3 | +0.1% |
| `collapse`, first | 12:55:20 | 1.08 / 1.11 | 5.929 > 6.074 | +2.4% | 548.2 > 543.1 | +0.9% |
| `collapse`, second | 12:57:42 | 1.20 / 1.11 | 5.887 > 5.915 | +0.5% | 553.4 > 543.9 | +1.7% |
| `debris`, first | 13:00:04 | 1.08 / 1.12 | 5.297 > 5.589 | +5.5% | 570.7 > 563.3 | +1.3% |
| `debris`, second | 13:01:46 | 1.11 / 1.12 | 5.330 > 5.545 | +4.0% | 574.4 > 558.7 | +2.7% |
| `save`, first batch | 13:02:57 | 1.25 / 1.21 | 7.568 > 7.960 | +5.2% | 712.7 > 686.4 | +3.7% |
| `voxelize`, first | 13:08:52 | 1.03 / 1.25 | 10.049 > 10.718 | +6.7% | 361.9 > 354.6 | +2.0% |
| `voxelize`, second | 13:11:54 | 1.01 / 1.33 | 9.984 > 11.100 | +11.2% | 376.5 > 332.6 | +11.7% |
| `save`, second batch | 13:37:13 | 1.47 / 1.60 | 7.849 > 7.806 | -0.5% | 680.2 > 687.5 | -1.1% |

`save` has in each batch a trial without the limit that no trial with
the limit answered, the second of the first batch and the first of the
second: the two stopped attempts were to be their partners.

Over the nine pairs under 1.0 to 1.6 cores the cost of p99 is +4.3% on
average, from -0.5% to +11.2%, and the one pair under 2.5 cores lies
inside that range. That is all the record says of the background.
Whether the limit costs more when other programs take more of the
machine was not measured: it takes pairs under a heavy background
throughout, or a reserved host, and this day gave one.

Two trials to a side give a spread of their own, which the costs are
to be read against: in `edit`, `collapse` and `debris` the two trials
of a side differ by at most 2.6% of p99 and 2.7% of FPS, and in
`voxelize` by 3.6% and 6.2% with the limit and by 0.6% and 4.0% without
it.

## The GPU reset

At 16:01:44 EET, 131 seconds into the first trial of 600 seconds with
the limit, `gfx_0.0.0` timed out under the game's process: the first
line of the driver in the journal of that trial. The reset of the ring
failed (`MES failed to respond to msg=RESET`); a MODE2 reset of the
device succeeded at 16:01:50. The compositor of the desktop lost its
pageflip for 4.4 seconds and its OpenGL context with it, and has logged
nothing of the kind since. The GPU was at 60 °C and 67% busy on average,
where the three endurance trials before it had at most 63 °C and 66 to
67%; in its last four seconds of readings the busy percentage of the
device rose from 65 to 99%. No Godot of another session existed. The
runner stopped the trial and the batch, and the record stopped there,
to be completed on 20 December. Its
trace, its console line and the 132 host readings of that trial are in
`endurance/measurements.zip` under `stopped/`; the trial wrote no
report. No reset is in the kernel journal of this boot, which began on
16 December with 7.3.9, before it. The
[incident report](../README.md#interrupted-arena-limit-trial) has the
timeline, what is recorded and what is not, and the earlier ones.

The five trials that remained of the lane, the 600 s with the limit of
the first pair and the second pair of each side, ran on 20 December
2026, from 01:21 to 02:25 EET: the owner decided that they run once, at
an hour the desktop is not in use. No reset is in the kernel journal of
that night, and the compositor logged no pageflip timeout. The GPU was
at 65 °C at most and 64 to 71% busy on average in the five trials; in
the three before the reset it was at 63 °C and 66 to 67%.

## Contents

| File | Contents |
|---|---|
| `trials.csv` | The 50 trials: 45 of 19 December and the five of endurance of 20 December. Lane, side and its variable, the frame percentiles, the longest frame, the worst second, the frames over 16.67, 18 and 25 ms, the settle of a collapse, the hashes and the background of the host. `other_godot_seconds` is 0 in every row: no recorded trial ran while a Godot of another session existed. `stopped_attempt_with_this_name` is 1 where an attempt of that name was stopped by one: those attempts are under `stopped/` of the uncapped archive and have no row here; it is 1 as well on the trial of 600 seconds with the limit of the first pair, whose first attempt the GPU reset stopped, under `stopped/` of the endurance archive. |
| `host.csv` | One row a second inside each trial: the load average, the busy cores of the machine, of the trial and of the rest, and whether a Godot of another session existed. No name of another program is in it. The rows of 20 December come from other readings than those of 19 December, as the protocol says. |
| `uncapped/measurements.zip` | 22 trials: report, console log, trace and GPU readings. The three under `replaced/` are the first batch of `save`, whose second trial with the limit another session's Godot stopped; the batch was run again, and the workload's four trials without the limit and two with it are both batches. The two stopped attempts are under `stopped/`, without a report. |
| `capped/measurements.zip` | 20 trials of the capped lane, on the copy of the demo. |
| `capped/meter.patch` | The whole difference of that copy from the checkout of `2afef62dd`: a unified diff of `tools/coast_bench_metrics.gd` that adds two counters, the frames over 18 and 25 ms. |
| `endurance/measurements.zip` | Eight completed trials with the verdict of `endurance-growth.py` beside each report, and the stopped trial. The verdicts are also beside the archive. |

## What the workers paid

The frame is not what a server sells. The guide's table of
[the jobs on the workers](../../COAST_BENCH.md#the-jobs-on-the-workers)
is read from these reports: with the limit the mesh job of a cut in
`voxelize` takes 16% longer at the median and 3.7% fewer models are cut
in the 16 seconds, the mean job of a collapse 12% longer and of debris
6%, a save 5%; `edit` and `endurance`, which a clock paces, do the same
work in the same time on the workers.

## Reproduce

From `rust/`, after a release build, on a host where no other Godot
runs:

```sh
common=(--library target/release/libvoxel_gdext.so --runner scripts/gamescope-display.sh \
    --adapter-contains 8060S --watch-amdgpu --display-driver x11 --audio-driver Dummy \
    --mode smooth --warmup 2 --resolutions 1920x1080 --repeats 1)
for scenario in edit collapse debris save voxelize; do
    for round in 1 2; do
        for side in plain arena2; do
            limit=(); [ $side = arena2 ] && limit=(--env MALLOC_ARENA_MAX=2)
            python3 scripts/benchmark-coast.py --output target/measure/arena/uncapped \
                --label arena-$side-$round "${common[@]}" --scenarios $scenario --seconds 16 "${limit[@]}"
        done
    done
done
```

The capped lane ran on a copy of the demo with two more counters in its
meter. Make the copy from the checkout, apply the patch and run the same
loop with `--frame-cap 60`, `--demo target/arena/demo` and another
output folder:

```sh
mkdir -p target/arena && rm -rf target/arena/demo && cp -r demo target/arena/demo
rm -rf target/arena/demo/.godot target/arena/demo/bin
patch -p1 -d target/arena/demo < docs/benchmarks/arena-limit/capped/meter.patch
```

The runner hashes a demo as `materialize` of `scripts/benchmark-coast.py`
does and names the hash in every report under `run.demo_sha256`. The same
sum for the copy checks it before the first trial:

```sh
python3 - <<'EOF'
import hashlib, pathlib
demo, digest = pathlib.Path("target/arena/demo"), hashlib.sha256()
for path in sorted(demo.rglob("*")):
    if path.is_file() and path.suffix in {".gd", ".godot", ".tscn", ".gdshader", ".gdextension", ".sh"}:
        digest.update(path.relative_to(demo).as_posix().encode() + b"\0")
        digest.update(hashlib.sha256(path.read_bytes()).digest())
print(digest.hexdigest())
EOF
```

On the checkout of `2afef62dd` the copy sums to
`e4b49b6700ab35ebe8af33bf39f0936775dd7dc33407a19119875b33aba060db`; on
another build the patch may not apply, and a trial says so by its hash.

A trial starts on a quiet host only, without a Godot of another session
and with a one-minute load average of 1.5 or less, and one that ran
with the average above 1.5 is repeated. The sixteen of this record come
from launching without that wait; the five of 20 December were launched
with it.

The endurance lane is one trial to a side and then again, each 600 s
trial only after the verdict of the 180 s trial of its pair:

```sh
for pair in 1 2; do
    for side in plain arena2; do
        limit=(); [ $side = arena2 ] && limit=(--env MALLOC_ARENA_MAX=2)
        python3 scripts/benchmark-coast.py --output target/measure/arena/endurance --label arena-$side-e$pair-180 \
            "${common[@]}" --scenarios endurance --endurance-seconds 180 "${limit[@]}"
        python3 scripts/endurance-growth.py target/measure/arena/endurance/arena-$side-e$pair-180-*.json \
            > target/measure/arena/endurance/verdict-arena-$side-e$pair-180.txt || break
        python3 scripts/benchmark-coast.py --output target/measure/arena/endurance --label arena-$side-e$pair-600 \
            "${common[@]}" --scenarios endurance --endurance-seconds 600 "${limit[@]}"
        python3 scripts/endurance-growth.py target/measure/arena/endurance/arena-$side-e$pair-600-*.json \
            > target/measure/arena/endurance/verdict-arena-$side-e$pair-600.txt
    done
done
```

Read a verdict again without launching Godot:

```sh
unzip docs/benchmarks/arena-limit/endurance/measurements.zip -d target/arena/endurance
python3 scripts/endurance-growth.py target/arena/endurance/arena-arena2-e1-180-*.json
```
