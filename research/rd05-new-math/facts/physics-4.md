# Physics 4 · The file of facts

_Opened on 2026-12-26 by the engineer who built the probe of the physics for
the stand, on the tree at `6733bc12`, with the probe and the change of the
scene not yet committed. The introduction is the engineer's, written from
the code it wrote and from the runs it made; what a run printed is below as
it printed it, and what was not run is said to be so. Every entry after the
introduction is the scenario's: a heading, the line `_Recorded <time> from
the output of the commands._`, and the text as the commands printed it._

## What this file holds

The rule of the strand is in the
[README](../README.md#the-rule-of-the-physics-strand-written-before-its-first-measurement),
under *Method*: what is measured, the stands K1 and K4, the cells, the
thresholds of 10 % and 20 %, and that every number a decision rests on
lies here. After this introduction the scenario writes the baseline it
measures on the stands: one section to a cell, with the lines that begin
with `PROBE` of each of its three runs ("Physics on the stand — the baseline
matrix, raw lines"), and then the medians of the cells and the arithmetic
on them ("… the baseline by cell, medians of three runs, and the
arithmetic"). The traces of the runs are files in `physics-4/` beside this
file, `trace-<cell>-<n>.txt`. That is the scenario's design, read in its
draft (`.zcode/workflow-drafts/poc-new-math-seed.dwf.ts:5849-5863`,
`:5004-5017`; the draft is ignored by git and is on this machine alone).

A run passes, by the same draft (`:5006-5010`), on its exit status 0, no
`SCRIPT ERROR` and no line beginning with `ERROR` in its output, a
`PROBE cut` line, and `pass=1` on it. **The exit status is the process's,
not the scenario's verdict.**

Before the scenario's entries, the introduction holds what the engineer saw
without the stand: how the lines are to be read, the threads as they are
named in the process, what the readings of `/proc` took, and two runs of the
probe as it printed them.

## The probe and its flags

`rust/demo/tools/physics_probe.gd` is the probe. It extends the scene
`rust/demo/tools/castle_motion_check.gd`, so that the fixture it gathers is
the scene's own code — the controls, a fresh terrain, the real district, the
viewer at the scene's `EYE` under the medium profile, the stroke of the six
supports (`_cut_supports`) and the scene's checks, which alone decide
`pass`. The scene prints its lines through `_line`, which the probe
overrides to silence them; a run that fails prints the checks that failed to
stderr as `physics_probe failure: <check>`, and a run that passes prints
lines that begin with `PROBE` and nothing else of its own (Godot itself
prints two lines as it starts: the extension's and its banner).

From the root of the repository, on a stand or without one:

```
godot --headless --max-fps 60 --path rust/demo --script tools/physics_probe.gd -- --pool=N --trace=FILE
```

- `--pool=N`, N from 1 to 4, goes through `VoxelEngine.set_thread_count`
  before anything is made, so that both pools of the port take it: the pool
  of a terrain as the terrain is made, and the pool of objects at its first
  job. Without the flag the pools take the automatic count, and the first
  line says `pool=0`.
- `--trace=FILE` writes the frames to a file when the run ends.
- Anything else is refused with an error and exit status 1, as
  `stream_probe.gd` refuses its; so are a display server that is not
  headless, and a start without `--max-fps 60`.

**The `override.cfg` of the demo.** The project sets Godot's pool for
Android only (`rust/demo/project.godot:22-25`) and has no setting of the
thread of the physics. The stand writes `rust/demo/override.cfg` before a
run and deletes it after it, whatever its end (the draft, `:4968-4970`,
`:5022-5023`). A cell with the thread of the physics on gets:

```
[threading]
worker_pool/max_threads=3

[physics]
3d/run_on_separate_thread=true
```

with `1` for `3` on K1, and without the `[physics]` block in a cell with the
thread off.

**The stands and the cells**, by the rule and the draft (`:5786-5798`).
The period of the quota is 1 ms in every cell.

| Cell | `CPUQuota` | `taskset -c` | `MemoryMax` | Godot's pool | `--pool=` | Thread of the physics |
|---|---|---|---|---|---|---|
| `K1-p1-t0` | `100%` | `0-1` | `2G` | 1 | 1 | off |
| `K1-p1-t1` | `100%` | `0-1` | `2G` | 1 | 1 | on |
| `K4-p1-t0` | `400%` | `0-3` | `2G` | 3 | 1 | off |
| `K4-p1-t1` | `400%` | `0-3` | `2G` | 3 | 1 | on |
| `K4-p2-t0` | `400%` | `0-3` | `2G` | 3 | 2 | off |
| `K4-p2-t1` | `400%` | `0-3` | `2G` | 3 | 2 | on |
| `K4-p4-t0` | `400%` | `0-3` | `2G` | 3 | 4 | off |
| `K4-p4-t1` | `400%` | `0-3` | `2G` | 3 | 4 | on |
| `K1-p1-t0-end` | `100%` | `0-1` | `2G` | 1 | 1 | off |

The stand's command (the draft, `:4971-5003`): `env XDG_DATA_HOME=<a private
directory> timeout 420 systemd-run --user --scope --quiet -p CPUQuota=<the
cell's> -p CPUQuotaPeriodSec=1ms -p MemoryMax=2G taskset -c <the cell's
cores>` over the command above. Three runs to a cell, one after another.
**The rule's K1 and K4 name no `MemoryMax`; the draft gives both 2G.**
**Without the stand there is no quota, no `taskset`, no `override.cfg`:
Godot's pool is then the automatic one and the thread of the physics off.
The two runs below were made so.**

## How to read the lines

### `PROBE phys build=<hash> godot=<version> pool=<n> scenario=<name>`

Printed once, as the run begins. `build` is the first eight signs of
`VoxelEngine.get_version_git_hash()` of the library the demo loads; `godot`
is `Engine.get_version_info().string`, which holds a space on this machine
(`4.8-stable (arch_linux)`); `pool` is what `--pool=` gave, `0` without the
flag; `scenario` is `six`: the scene's default mode, its six supports
(`RavenBase`, `BeaconBase`, `NorthFoot0`, `NorthFoot1`, `Pier1`, `Pier2`)
in one stroke.

### `PROBE cut first_motion_ms=<n.n> to_idle_ms=<n.n> frames=<n> over18=<n> over25=<n> over50=<n> worst_ms=<n.n> bodies=<n> pass=<0|1>`

One line to a run. Time is `Time.get_ticks_usec()`, and a frame is from
`process_frame` to `process_frame`.

- **`first_motion_ms`** — from the stroke, the call of the scene's
  `_cut_supports`, to the first motion of any body. A body's first motion
  is the scene's own record of it: the physics tick in which its first step
  over 1e-5 m is seen (`castle_motion_check.gd:369`, `_sample`), read as the
  scene's sampler of that tick ends. The scene's `FIRST_LIMIT` (0.10 m,
  `:20`) and `MIN_FALL` (0.25 m, `:23`) are not tests of motion in the
  scene: the first is the limit its check puts on a body's first step, the
  second what its check calls a body that has fallen; both reach `pass`
  through the scene's own `_errors`.
- **`to_idle_ms`** — from the first motion to rest. **Rest is a reading of
  the engineer's**, taken from the scene's own numbers: the first of 30
  physics ticks in each of which every body the scene tracks is asleep, or
  is under the scene's test of a motionless body
  (`castle_motion_check.gd:279`, `_note_releases`: a speed and an angular
  speed both below 0.001), and the
  district is not busy, so that no release is on its way. Rest is known 30
  ticks after it began; the time printed is the beginning. Twenty seconds
  after the first motion without rest is a timeout: the run fails, and
  `to_idle_ms` is what passed.
- **`frames`, `over18`, `over25`, `over50`, `worst_ms`** — of the frames
  from the stroke to rest, or to the timeout: how many frames, each by its
  whole interval from `process_frame` to `process_frame`, the frame of the
  stroke and the frame of rest among them; how many were over 18, 25 and
  50 ms; and the longest. **The frames carry the scene's own sampler**,
  `_sample` on the main thread every tick, which the checks that decide
  `pass` need. The window of the scene — its 180 ticks without a release
  and without the district busy — closes inside the measurement and does
  not end it: the bodies went on moving for seconds after it in the runs
  below.
- **`bodies`** — how many bodies the scene tracked.
- **`pass`** — 1 when the scene's own checks, its `_errors`, are empty and
  the probe failed none of its own: a timeout of rest, a district or a
  terrain that did not become ready. The probe adds its own failures to
  `_errors`; it weakens none of the scene's.

### `PROBE cpu cut main=<ms> pool=<ms> jobs=<ms> pump=<ms> other=<ms>` and `PROBE cpu collapse …`

The CPU of the threads by groups: `cut` from the stroke to the first motion,
`collapse` from the first motion to rest (or to the timeout). A thread's CPU
is the growth of `utime + stime` of `/proc/self/task/<tid>/stat` between the
two bounds, in milliseconds; the clock tick of `/proc` is 10 ms (`getconf
CLK_TCK` gave 100 on this machine; the probe takes 100 and does not read
it), so every value is a multiple of 10. A thread that was not at both
bounds gives nothing for the window. The groups are by the name a thread
has in the process:

| Group | What is in it |
|---|---|
| `main` | The thread of the process: the tid that is the pid. |
| `pool` | The threads the port made: `RivenBake-<i>`, `RivenGrid`, `RivenTile`, every name beginning with `voxel-`, `deck-lane`, `mine-page`, and the workers of the task runner, which are made without a name and carry the name of the main thread (`godot` here). A thread so named that was there before the first reading is not the port's. |
| `jobs` | A thread named `WorkerThread <i>` — the pool of Godot, where the step of Jolt runs — other than the pump. |
| `pump` | The thread that runs the pump of the physics server; none without the setting. |
| `other` | The rest: `libusb`, `libusb_event`, and the threads of Godot that carry the name of the process. |

**The pump has no name of its own.** In the source of Godot at `4.8-stable`
it is a task of the pool, described `Physics server 3D pump task`
(`servers/physics_3d/physics_server_3d_wrap_mt.cpp`, `init`), on a thread
named as every thread of the pool is, `WorkerThread <i>`
(`core/object/worker_thread_pool.cpp`, `_thread_function`). With
`physics/3d/run_on_separate_thread` on, the probe finds it before the
stroke: it turns the simulation off for 120 ticks and on again, reads the
voluntary switches of context of every thread of the pool before and after
(`voluntary_ctxt_switches` of `/proc/self/task/<tid>/status`), and takes the
one switched out most — the main thread wakes the pump at every tick while
nothing else wakes a thread of the pool — if it was switched out through at
least half the ticks and four times any other; otherwise none is found, the
line says `pump=0.0`, and the pump's CPU is in `jobs`. **The trace of the
run says which thread it took** (`TRACE thread …`, its `group`).

### `PROBE thread tid=<n> comm=<name> cpu_ms=<n.n>`

One to a thread that was there at the end of the run: its tid, its name in
the process — a name can hold a space, `WorkerThread 0` — and its CPU from
the first reading that saw it to the end of the run, in milliseconds, at
the same tenth. The readings of `/proc` are at the bounds only: the start,
the stroke, the first motion, rest and the end of the run.

### `TRACE cut f=<n> dt_us=<n> window_us=<n> awake=<n> moving=<n>`

In the file of `--trace=`, written as the run ends: a line to every frame
from the stroke to the frame of the first motion, and to every fifth frame
from there to rest, the frame of rest among them. `f` is the number of the
frame from the stroke, from 1; `dt_us` the interval of the frame; `window_us`
its physics window, from the first `physics_frame` of the frame to its
`process_frame`, as `tools/coast_bench_metrics.gd` counts
`physics_window_us`; `awake` the bodies tracked and not asleep in the last
tick of the frame; `moving` those of them over the scene's test. After the
frames two kinds of line more, the engineer's: `TRACE thread tid=<n>
comm=<name> group=<group>` for every thread of the `PROBE thread` lines,
and `TRACE proc sweeps=<n> read_us_max=<n> read_us_sum=<n>` — how many
readings of `/proc` the run made, the longest and the sum, in microseconds.

## The threads, as they are named in the process

From the two runs below, made with `--pool=1`, Godot's pool automatic and
the thread of the physics off, on a machine of 32 hardware threads: 41
threads at the end of each. The place each is made at is in the source of
the port or of Godot.

| Name in the process | Number | Group | Made at |
|---|---|---|---|
| `godot` | 1 | `main` | The thread of the process; it keeps the name of the executable. |
| `godot` | 1 | `pool` | The worker of the task runner: `thread::spawn` without a name, `rust/voxel-core/src/tasks/threaded_task_runner.rs:316`; a thread made without a name carries the name of the thread that made it. It was made after the first reading, right before the planner. |
| `godot` | 3 | `other` | Threads of Godot without a name, there before the first reading; which they are the engineer did not find out. |
| `WorkerThread 0` … `WorkerThread 31` | 32 | `jobs` | The pool of Godot, `WorkerThreadPool::init`; 32 is the automatic count on this machine — 1 or 3 on the stands, by the `override.cfg`. |
| `libusb`, `libusb_event` | 2 | `other` | Godot's. |
| `voxel-lod-plan` | 1 | `pool` | The planner of the terrain, `rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:131`. |
| `RivenBake-0` | 1 | `pool` | The pool of objects, `rust/voxel-core/src/destruction/service/workers.rs:120`. `--pool=1` makes one; `--pool=N` makes `RivenBake-<0..N-1>`. |

Named in the code of the port and not seen in these runs: `RivenGrid`
(`rust/voxel-core/src/destruction/source.rs:477`) and `RivenTile`
(`rust/voxel-core/src/destruction/mesh.rs:241`), the helpers a job of the
pool takes; `voxel-full-load`
(`rust/voxel-core/src/terrain/voxel_terrain_core/full_load.rs:36`);
`voxel-mesh-sdf-bake` (`rust/voxel-gdext/src/mesh_sdf.rs:304`); `deck-lane`
(`rust/voxel-core/src/destruction/deck_dispatch.rs:83`) and `mine-page`
(`rust/voxel-core/src/destruction/mine.rs:881`). Should they appear, the
probe counts them in `pool` by their names.

## What the readings of `/proc` cost

The tids are listed by `DirAccess` and the files are read with `FileAccess`.
**`FileAccess.get_file_as_string` gives nothing for a file of `/proc`**: the
files declare no size, and Godot sizes the read by it (`get_file_as_bytes`,
`core/io/file_access.cpp` at `4.8-stable`). The probe tries it on the first
file, gets an empty string, and reads line by line after that, as
`stream_probe.gd` does; a file that is not there is not opened, for
`get_file_as_string` prints an error for a file it cannot read.

The second run below carried `--trace`; the last line of its file is

```
TRACE proc sweeps=5 read_us_max=2095 read_us_sum=8747
```

— five readings in the run, the longest 2095 µs, over the 41 threads of
that run. **That is the most one frame was given: about an eighth of a frame
of 16.7 ms on this machine, with 41 threads. The stands have fewer** (one
to four of Godot's pool instead of thirty-two, and one to four of the
port's), and the trace of each of their runs says its own. The reading at
the stroke is made before the stroke is called, inside the frame of the
stroke; the frame of the first motion and the frame of rest each carry one
reading inside the measurement. No frame carries two.

## The scene, touched

The scene gave the probe two things (`rust/demo/tools/castle_motion_check.gd`):
its lines go through a method `_line`, which the scene keeps as `print`, so
that the probe can silence them; and its stroke of the supports, the four
lines of the loop of `_run`, is the method `_cut_supports`, which the scene
calls where the loop stood. Nothing else in it changed.

Three runs of the scene were made with the command of its head,
`godot --headless --path rust/demo --fixed-fps 60 --script tools/castle_motion_check.gd`:
one before the change (B) and two after it (A1, A2). All three ended with
exit status 0, 92 lines, no line beginning with `ERROR`, and
`CASTLE MOTION PASS (0 failures)`; in all three the `MOTION controls`,
`MOTION fixture`, the six `MOTION terrain` and the six `MOTION support`
lines are the same byte for byte (18 lines, `diff`), the summary says
`bodies=36 gravity=36 falling=22 early_falling=15 first_over_limit=0`, and
the JSON says `"errors":[]` and `"passed":true`. **The lines of the bodies
are not the same between any two of the three**: 148 lines differ between B
and A1, 148 between A1 and A2, and 148 between B and A2 (`diff`). What
differs is the tick at which each piece is released — B: Pier1 at tick 71, RavenBase at tick 79, BeaconBase at tick 85, NorthFoot0 at tick 90, NorthFoot1 at tick 94, WallLanding at tick 94; A1: Pier1 at tick 65, RavenBase at tick 73, BeaconBase at tick 79, NorthFoot0 at tick 84, NorthFoot1 at tick 89, WallLanding at tick 89; A2: Pier1 at tick 93, RavenBase at tick 79, BeaconBase at tick 85, NorthFoot0 at tick 55, NorthFoot1 at tick 89, WallLanding at tick 89 — and
with it the numbers that follow from the landing. The two runs of the
changed scene differ from each other as much as either differs from the run
before the change: the release of a piece waits on a job of the pool by the
clock, not by the tick, and the scene does not print the same body lines
twice. **The scene before the change was run once.**

## Two runs without the stand

The final probe, on the machine of the engineer — 32 hardware threads, a
load average of 0.13 under 1 (`/proc/loadavg`, read after the runs) —, no
quota, no `taskset`, no `override.cfg`. The library is that of
`rust/demo/bin`, built at 14:39:04 on 2026-12-26 and newer than every source
under `rust/` (`find`); it prints `build=1c926044`, and no commit after
`1c926044` touches `rust/` or `scripts/` (`git log`, `git diff --name-only`).
Both runs with `--pool=1`, the second with `--trace`. Both ended with exit
status 0; neither printed a line beginning with `ERROR` or `SCRIPT ERROR`.
**These are not the numbers of the rule: they show the lines.**

### Without the stand, run 1 — `--pool=1`, exit 0

```
PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six
PROBE cut first_motion_ms=232.8 to_idle_ms=8888.5 frames=548 over18=106 over25=2 over50=0 worst_ms=33.1 bodies=36 pass=1
PROBE cpu cut main=120.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0
PROBE cpu collapse main=3730.0 pool=60.0 jobs=6220.0 pump=0.0 other=0.0
PROBE thread tid=2658238 comm=godot cpu_ms=4450.0
PROBE thread tid=2658241 comm=godot cpu_ms=0.0
PROBE thread tid=2658242 comm=WorkerThread 0 cpu_ms=200.0
PROBE thread tid=2658243 comm=WorkerThread 1 cpu_ms=190.0
PROBE thread tid=2658244 comm=WorkerThread 2 cpu_ms=200.0
PROBE thread tid=2658245 comm=WorkerThread 3 cpu_ms=190.0
PROBE thread tid=2658246 comm=WorkerThread 4 cpu_ms=210.0
PROBE thread tid=2658247 comm=WorkerThread 5 cpu_ms=190.0
PROBE thread tid=2658248 comm=WorkerThread 6 cpu_ms=190.0
PROBE thread tid=2658249 comm=WorkerThread 7 cpu_ms=190.0
PROBE thread tid=2658250 comm=WorkerThread 8 cpu_ms=200.0
PROBE thread tid=2658251 comm=WorkerThread 9 cpu_ms=210.0
PROBE thread tid=2658252 comm=WorkerThread 10 cpu_ms=190.0
PROBE thread tid=2658253 comm=WorkerThread 11 cpu_ms=190.0
PROBE thread tid=2658254 comm=WorkerThread 12 cpu_ms=200.0
PROBE thread tid=2658255 comm=WorkerThread 13 cpu_ms=180.0
PROBE thread tid=2658256 comm=WorkerThread 14 cpu_ms=200.0
PROBE thread tid=2658257 comm=WorkerThread 15 cpu_ms=190.0
PROBE thread tid=2658258 comm=WorkerThread 16 cpu_ms=190.0
PROBE thread tid=2658259 comm=WorkerThread 17 cpu_ms=190.0
PROBE thread tid=2658260 comm=WorkerThread 18 cpu_ms=210.0
PROBE thread tid=2658261 comm=WorkerThread 19 cpu_ms=190.0
PROBE thread tid=2658262 comm=WorkerThread 20 cpu_ms=200.0
PROBE thread tid=2658263 comm=WorkerThread 21 cpu_ms=190.0
PROBE thread tid=2658264 comm=WorkerThread 22 cpu_ms=200.0
PROBE thread tid=2658265 comm=WorkerThread 23 cpu_ms=190.0
PROBE thread tid=2658266 comm=WorkerThread 24 cpu_ms=190.0
PROBE thread tid=2658267 comm=WorkerThread 25 cpu_ms=190.0
PROBE thread tid=2658268 comm=WorkerThread 26 cpu_ms=200.0
PROBE thread tid=2658269 comm=WorkerThread 27 cpu_ms=200.0
PROBE thread tid=2658270 comm=WorkerThread 28 cpu_ms=190.0
PROBE thread tid=2658271 comm=WorkerThread 29 cpu_ms=190.0
PROBE thread tid=2658272 comm=WorkerThread 30 cpu_ms=190.0
PROBE thread tid=2658273 comm=WorkerThread 31 cpu_ms=190.0
PROBE thread tid=2658274 comm=libusb_event cpu_ms=0.0
PROBE thread tid=2658275 comm=libusb cpu_ms=0.0
PROBE thread tid=2658276 comm=godot cpu_ms=0.0
PROBE thread tid=2658278 comm=godot cpu_ms=0.0
PROBE thread tid=2658279 comm=godot cpu_ms=30.0
PROBE thread tid=2658280 comm=voxel-lod-plan cpu_ms=20.0
PROBE thread tid=2658283 comm=RivenBake-0 cpu_ms=30.0
```

### Without the stand, run 2 — `--pool=1 --trace=…`, exit 0

```
PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six
PROBE cut first_motion_ms=232.7 to_idle_ms=4471.2 frames=283 over18=61 over25=1 over50=0 worst_ms=32.3 bodies=36 pass=1
PROBE cpu cut main=110.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0
PROBE cpu collapse main=1910.0 pool=60.0 jobs=4650.0 pump=0.0 other=0.0
PROBE thread tid=2658962 comm=godot cpu_ms=2650.0
PROBE thread tid=2658965 comm=godot cpu_ms=0.0
PROBE thread tid=2658966 comm=WorkerThread 0 cpu_ms=150.0
PROBE thread tid=2658967 comm=WorkerThread 1 cpu_ms=150.0
PROBE thread tid=2658968 comm=WorkerThread 2 cpu_ms=160.0
PROBE thread tid=2658969 comm=WorkerThread 3 cpu_ms=140.0
PROBE thread tid=2658970 comm=WorkerThread 4 cpu_ms=160.0
PROBE thread tid=2658971 comm=WorkerThread 5 cpu_ms=140.0
PROBE thread tid=2658972 comm=WorkerThread 6 cpu_ms=150.0
PROBE thread tid=2658973 comm=WorkerThread 7 cpu_ms=150.0
PROBE thread tid=2658974 comm=WorkerThread 8 cpu_ms=140.0
PROBE thread tid=2658975 comm=WorkerThread 9 cpu_ms=140.0
PROBE thread tid=2658976 comm=WorkerThread 10 cpu_ms=130.0
PROBE thread tid=2658977 comm=WorkerThread 11 cpu_ms=150.0
PROBE thread tid=2658978 comm=WorkerThread 12 cpu_ms=140.0
PROBE thread tid=2658979 comm=WorkerThread 13 cpu_ms=140.0
PROBE thread tid=2658980 comm=WorkerThread 14 cpu_ms=150.0
PROBE thread tid=2658981 comm=WorkerThread 15 cpu_ms=140.0
PROBE thread tid=2658982 comm=WorkerThread 16 cpu_ms=140.0
PROBE thread tid=2658983 comm=WorkerThread 17 cpu_ms=150.0
PROBE thread tid=2658984 comm=WorkerThread 18 cpu_ms=150.0
PROBE thread tid=2658985 comm=WorkerThread 19 cpu_ms=140.0
PROBE thread tid=2658986 comm=WorkerThread 20 cpu_ms=140.0
PROBE thread tid=2658987 comm=WorkerThread 21 cpu_ms=140.0
PROBE thread tid=2658988 comm=WorkerThread 22 cpu_ms=160.0
PROBE thread tid=2658989 comm=WorkerThread 23 cpu_ms=140.0
PROBE thread tid=2658990 comm=WorkerThread 24 cpu_ms=150.0
PROBE thread tid=2658991 comm=WorkerThread 25 cpu_ms=150.0
PROBE thread tid=2658992 comm=WorkerThread 26 cpu_ms=140.0
PROBE thread tid=2658993 comm=WorkerThread 27 cpu_ms=150.0
PROBE thread tid=2658994 comm=WorkerThread 28 cpu_ms=150.0
PROBE thread tid=2658995 comm=WorkerThread 29 cpu_ms=140.0
PROBE thread tid=2658996 comm=WorkerThread 30 cpu_ms=140.0
PROBE thread tid=2658997 comm=WorkerThread 31 cpu_ms=140.0
PROBE thread tid=2658998 comm=libusb_event cpu_ms=0.0
PROBE thread tid=2658999 comm=libusb cpu_ms=0.0
PROBE thread tid=2659000 comm=godot cpu_ms=0.0
PROBE thread tid=2659001 comm=godot cpu_ms=0.0
PROBE thread tid=2659003 comm=godot cpu_ms=30.0
PROBE thread tid=2659004 comm=voxel-lod-plan cpu_ms=20.0
PROBE thread tid=2659006 comm=RivenBake-0 cpu_ms=30.0
```

**What the two say, and a third.** `first_motion_ms` stood still: 232.8 and
232.7 here, and 233.0 in a run of the development of the probe (a build
before its diagnostics were taken out and before the reading of `/proc` was
made one call shorter; neither touches a measure). **`to_idle_ms` did not**:
8888.5, 4471.2, and 8902.2 in that third. The bodies of the six supports
come to rest in about four and a half seconds or in about nine, from run to
run, as the scene's own lines vary above: the release of the pieces depends
on the clock, and a landing differs with it. In the run of 4471 ms the last
eight bodies — one assembly — were awake in the frame 280 and asleep in the
283; in the run of 8.9 s of the development five bodies were still awake
from 5.3 s to 8.3 s after the first motion, the fastest of their hosts at
0.07 to 0.43 m/s, and none at 9.3 s (a diagnostic of the development, not in
the final probe). **A cell of three runs can hold both outcomes; the rule's
fifth point says what is then to be done.**

The head of the trace of the second run: every frame to the first motion,
and the fifth after it.

```
TRACE cut f=1 dt_us=32256 window_us=15600 awake=0 moving=0
TRACE cut f=2 dt_us=1066 window_us=39 awake=0 moving=0
TRACE cut f=3 dt_us=16281 window_us=92 awake=0 moving=0
TRACE cut f=4 dt_us=16586 window_us=52 awake=0 moving=0
TRACE cut f=5 dt_us=16661 window_us=50 awake=0 moving=0
TRACE cut f=6 dt_us=16632 window_us=34 awake=0 moving=0
TRACE cut f=7 dt_us=16797 window_us=39 awake=0 moving=0
TRACE cut f=8 dt_us=16590 window_us=68 awake=0 moving=0
TRACE cut f=9 dt_us=17035 window_us=213 awake=0 moving=0
TRACE cut f=10 dt_us=16600 window_us=260 awake=0 moving=0
TRACE cut f=11 dt_us=16857 window_us=188 awake=0 moving=0
TRACE cut f=12 dt_us=17021 window_us=418 awake=0 moving=0
TRACE cut f=13 dt_us=16722 window_us=319 awake=0 moving=0
TRACE cut f=14 dt_us=21417 window_us=5346 awake=0 moving=0
TRACE cut f=15 dt_us=15381 window_us=4286 awake=12 moving=12
TRACE cut f=20 dt_us=17481 window_us=5273 awake=20 moving=20
```

Its end — the last frame is the frame of rest —, the thread lines of the
trace that are not of Godot's pool, and its last line:

```
TRACE cut f=275 dt_us=16670 window_us=6827 awake=8 moving=8
TRACE cut f=280 dt_us=15384 window_us=4608 awake=8 moving=8
TRACE cut f=283 dt_us=19282 window_us=8066 awake=0 moving=0
```

```
TRACE thread tid=2658962 comm=godot group=main
TRACE thread tid=2658965 comm=godot group=other
TRACE thread tid=2658998 comm=libusb_event group=other
TRACE thread tid=2658999 comm=libusb group=other
TRACE thread tid=2659000 comm=godot group=other
TRACE thread tid=2659001 comm=godot group=other
TRACE thread tid=2659003 comm=godot group=pool
TRACE thread tid=2659004 comm=voxel-lod-plan group=pool
TRACE thread tid=2659006 comm=RivenBake-0 group=pool
TRACE proc sweeps=5 read_us_max=2095 read_us_sum=8747
```

## What was not run

- **No stand.** K1 and K4, the quota, the period of 1 ms, the `taskset`, the
  `MemoryMax` and the `override.cfg` were not run by the engineer: the
  matrix is the scenario's.
- **The cells with the thread of the physics on.** The finding of the pump
  was never run with the setting on: in the runs here it was off, and the
  probe does not look for a pump. With the simulation off for 120 ticks in
  a run of the development (the setting off, the search forced), no thread
  of Godot's pool was switched out once.
- **`--pool=2` and `--pool=4`**, and the refusals of a flag that is not
  allowed, of a display server that is not headless and of a start without
  `--max-fps 60`: read in the code, not run.
- **The timeout of rest**: no run reached it.
- **Whether six supports come to rest in 20 s on a stand**: not known. In
  the three runs here they did, in 4.5 s and in 8.9 s.

## Physics on the stand — the baseline matrix, raw lines

_Recorded 2026-12-26 17:02:53 from the output of the commands._

One section to a cell; the lines of each run as the probe printed them. The period of the quota is 1 ms in every cell.

### K1-p1-t0 — CPUQuota=100%, taskset -c 0-1, WorkerThreadPool 1, pool 1, physics thread off
#### K1-p1-t0, прогон 1 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=500.9 to_idle_ms=9020.4 frames=572 over18=53 over25=1 over50=0 worst_ms=29.5 bodies=36 pass=1,PROBE cpu cut main=110.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3770.0 pool=80.0 jobs=40.0 pump=0.0 other=0.0,PROBE thread tid=2684003 comm=godot cpu_ms=4470.0,PROBE thread tid=2684006 comm=godot cpu_ms=0.0,PROBE thread tid=2684007 comm=WorkerThread 0 cpu_ms=40.0,PROBE thread tid=2684008 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684009 comm=libusb cpu_ms=0.0,PROBE thread tid=2684010 comm=godot cpu_ms=0.0,PROBE thread tid=2684011 comm=godot cpu_ms=0.0,PROBE thread tid=2684013 comm=godot cpu_ms=30.0,PROBE thread tid=2684014 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684016 comm=RivenBake-0 cpu_ms=50.0
#### K1-p1-t0, прогон 2 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=369.0 to_idle_ms=7618.6 frames=480 over18=67 over25=3 over50=0 worst_ms=29.0 bodies=36 pass=1,PROBE cpu cut main=70.0 pool=30.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3160.0 pool=100.0 jobs=70.0 pump=0.0 other=0.0,PROBE thread tid=2684031 comm=godot cpu_ms=3780.0,PROBE thread tid=2684034 comm=godot cpu_ms=0.0,PROBE thread tid=2684035 comm=WorkerThread 0 cpu_ms=70.0,PROBE thread tid=2684036 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684037 comm=libusb cpu_ms=0.0,PROBE thread tid=2684038 comm=godot cpu_ms=0.0,PROBE thread tid=2684039 comm=godot cpu_ms=0.0,PROBE thread tid=2684041 comm=godot cpu_ms=30.0,PROBE thread tid=2684042 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684044 comm=RivenBake-0 cpu_ms=80.0
#### K1-p1-t0, прогон 3 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=366.0 to_idle_ms=8907.1 frames=557 over18=63 over25=2 over50=0 worst_ms=29.6 bodies=36 pass=1,PROBE cpu cut main=70.0 pool=10.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3660.0 pool=110.0 jobs=40.0 pump=0.0 other=0.0,PROBE thread tid=2684057 comm=godot cpu_ms=4300.0,PROBE thread tid=2684060 comm=godot cpu_ms=0.0,PROBE thread tid=2684061 comm=WorkerThread 0 cpu_ms=40.0,PROBE thread tid=2684062 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684063 comm=libusb cpu_ms=0.0,PROBE thread tid=2684064 comm=godot cpu_ms=0.0,PROBE thread tid=2684065 comm=godot cpu_ms=0.0,PROBE thread tid=2684067 comm=godot cpu_ms=20.0,PROBE thread tid=2684068 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684070 comm=RivenBake-0 cpu_ms=80.0

### K1-p1-t1 — CPUQuota=100%, taskset -c 0-1, WorkerThreadPool 1, pool 1, physics thread on
#### K1-p1-t1, прогон 1 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=30015.9 to_idle_ms=0.0 frames=1802 over18=11 over25=1 over50=0 worst_ms=29.3 bodies=0 pass=0,PROBE cpu cut main=6320.0 pool=10.0 jobs=0.0 pump=150.0 other=0.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2684089 comm=godot cpu_ms=6780.0,PROBE thread tid=2684092 comm=godot cpu_ms=0.0,PROBE thread tid=2684093 comm=WorkerThread 0 cpu_ms=170.0,PROBE thread tid=2684094 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684096 comm=libusb cpu_ms=0.0,PROBE thread tid=2684097 comm=godot cpu_ms=0.0,PROBE thread tid=2684098 comm=godot cpu_ms=0.0,PROBE thread tid=2684099 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2684100 comm=godot cpu_ms=10.0,PROBE thread tid=2684101 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2684106 comm=RivenBake-0 cpu_ms=0.0
#### K1-p1-t1, прогон 2 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=30014.8 to_idle_ms=0.0 frames=1795 over18=23 over25=7 over50=3 worst_ms=68.3 bodies=0 pass=0,PROBE cpu cut main=6280.0 pool=20.0 jobs=0.0 pump=140.0 other=10.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2684146 comm=godot cpu_ms=6720.0,PROBE thread tid=2684149 comm=godot cpu_ms=0.0,PROBE thread tid=2684150 comm=WorkerThread 0 cpu_ms=160.0,PROBE thread tid=2684151 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684152 comm=libusb cpu_ms=0.0,PROBE thread tid=2684153 comm=godot cpu_ms=10.0,PROBE thread tid=2684154 comm=godot cpu_ms=0.0,PROBE thread tid=2684155 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2684157 comm=godot cpu_ms=20.0,PROBE thread tid=2684158 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2684162 comm=RivenBake-0 cpu_ms=0.0
#### K1-p1-t1, прогон 3 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=30013.6 to_idle_ms=0.0 frames=1800 over18=22 over25=4 over50=1 worst_ms=65.2 bodies=0 pass=0,PROBE cpu cut main=6520.0 pool=20.0 jobs=0.0 pump=150.0 other=0.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2684200 comm=godot cpu_ms=6970.0,PROBE thread tid=2684203 comm=godot cpu_ms=0.0,PROBE thread tid=2684204 comm=WorkerThread 0 cpu_ms=170.0,PROBE thread tid=2684205 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684206 comm=libusb cpu_ms=0.0,PROBE thread tid=2684207 comm=godot cpu_ms=0.0,PROBE thread tid=2684209 comm=godot cpu_ms=0.0,PROBE thread tid=2684210 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2684211 comm=godot cpu_ms=20.0,PROBE thread tid=2684212 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2684217 comm=RivenBake-0 cpu_ms=0.0

### K4-p1-t0 — CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, pool 1, physics thread off
#### K4-p1-t0, прогон 1 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=300.9 to_idle_ms=7537.8 frames=471 over18=60 over25=1 over50=0 worst_ms=30.0 bodies=36 pass=1,PROBE cpu cut main=100.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3270.0 pool=70.0 jobs=540.0 pump=0.0 other=0.0,PROBE thread tid=2684257 comm=godot cpu_ms=3940.0,PROBE thread tid=2684260 comm=godot cpu_ms=0.0,PROBE thread tid=2684261 comm=WorkerThread 0 cpu_ms=190.0,PROBE thread tid=2684262 comm=WorkerThread 1 cpu_ms=180.0,PROBE thread tid=2684263 comm=WorkerThread 2 cpu_ms=170.0,PROBE thread tid=2684264 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684265 comm=libusb cpu_ms=0.0,PROBE thread tid=2684266 comm=godot cpu_ms=0.0,PROBE thread tid=2684267 comm=godot cpu_ms=0.0,PROBE thread tid=2684269 comm=godot cpu_ms=30.0,PROBE thread tid=2684270 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684272 comm=RivenBake-0 cpu_ms=40.0
#### K4-p1-t0, прогон 2 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=301.1 to_idle_ms=7521.7 frames=470 over18=50 over25=2 over50=0 worst_ms=29.7 bodies=36 pass=1,PROBE cpu cut main=100.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3180.0 pool=60.0 jobs=750.0 pump=0.0 other=0.0,PROBE thread tid=2684323 comm=godot cpu_ms=3830.0,PROBE thread tid=2684326 comm=godot cpu_ms=0.0,PROBE thread tid=2684327 comm=WorkerThread 0 cpu_ms=240.0,PROBE thread tid=2684328 comm=WorkerThread 1 cpu_ms=260.0,PROBE thread tid=2684329 comm=WorkerThread 2 cpu_ms=250.0,PROBE thread tid=2684330 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684331 comm=libusb cpu_ms=0.0,PROBE thread tid=2684332 comm=godot cpu_ms=0.0,PROBE thread tid=2684333 comm=godot cpu_ms=0.0,PROBE thread tid=2684335 comm=godot cpu_ms=30.0,PROBE thread tid=2684336 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684338 comm=RivenBake-0 cpu_ms=30.0
#### K4-p1-t0, прогон 3 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=250.4 to_idle_ms=7572.2 frames=470 over18=51 over25=2 over50=0 worst_ms=29.1 bodies=36 pass=1,PROBE cpu cut main=80.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3380.0 pool=90.0 jobs=600.0 pump=0.0 other=0.0,PROBE thread tid=2684386 comm=godot cpu_ms=4030.0,PROBE thread tid=2684389 comm=godot cpu_ms=0.0,PROBE thread tid=2684390 comm=WorkerThread 0 cpu_ms=200.0,PROBE thread tid=2684391 comm=WorkerThread 1 cpu_ms=200.0,PROBE thread tid=2684392 comm=WorkerThread 2 cpu_ms=200.0,PROBE thread tid=2684393 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684394 comm=libusb cpu_ms=0.0,PROBE thread tid=2684395 comm=godot cpu_ms=0.0,PROBE thread tid=2684396 comm=godot cpu_ms=0.0,PROBE thread tid=2684397 comm=godot cpu_ms=30.0,PROBE thread tid=2684398 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684403 comm=RivenBake-0 cpu_ms=60.0

### K4-p1-t1 — CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, pool 1, physics thread on
#### K4-p1-t1, прогон 1 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=30023.1 to_idle_ms=0.0 frames=1802 over18=22 over25=4 over50=0 worst_ms=42.2 bodies=0 pass=0,PROBE cpu cut main=6670.0 pool=20.0 jobs=0.0 pump=150.0 other=10.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2684453 comm=godot cpu_ms=7110.0,PROBE thread tid=2684456 comm=godot cpu_ms=0.0,PROBE thread tid=2684457 comm=WorkerThread 0 cpu_ms=180.0,PROBE thread tid=2684458 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2684459 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2684460 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684461 comm=libusb cpu_ms=0.0,PROBE thread tid=2684462 comm=godot cpu_ms=10.0,PROBE thread tid=2684463 comm=godot cpu_ms=0.0,PROBE thread tid=2684465 comm=godot cpu_ms=20.0,PROBE thread tid=2684466 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2684470 comm=RivenBake-0 cpu_ms=0.0
#### K4-p1-t1, прогон 2 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=30023.0 to_idle_ms=0.0 frames=1802 over18=21 over25=2 over50=0 worst_ms=42.1 bodies=0 pass=0,PROBE cpu cut main=6620.0 pool=20.0 jobs=0.0 pump=140.0 other=10.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2684530 comm=godot cpu_ms=7070.0,PROBE thread tid=2684533 comm=godot cpu_ms=0.0,PROBE thread tid=2684534 comm=WorkerThread 0 cpu_ms=170.0,PROBE thread tid=2684535 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2684536 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2684537 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684538 comm=libusb cpu_ms=0.0,PROBE thread tid=2684539 comm=godot cpu_ms=10.0,PROBE thread tid=2684540 comm=godot cpu_ms=0.0,PROBE thread tid=2684541 comm=godot cpu_ms=20.0,PROBE thread tid=2684542 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2684547 comm=RivenBake-0 cpu_ms=0.0
#### K4-p1-t1, прогон 3 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=30023.4 to_idle_ms=0.0 frames=1802 over18=25 over25=3 over50=0 worst_ms=42.4 bodies=0 pass=0,PROBE cpu cut main=6650.0 pool=30.0 jobs=0.0 pump=150.0 other=0.0,PROBE cpu collapse main=10.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2684611 comm=godot cpu_ms=7110.0,PROBE thread tid=2684614 comm=godot cpu_ms=0.0,PROBE thread tid=2684615 comm=WorkerThread 0 cpu_ms=180.0,PROBE thread tid=2684616 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2684617 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2684618 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684619 comm=libusb cpu_ms=0.0,PROBE thread tid=2684620 comm=godot cpu_ms=0.0,PROBE thread tid=2684621 comm=godot cpu_ms=0.0,PROBE thread tid=2684623 comm=godot cpu_ms=20.0,PROBE thread tid=2684624 comm=voxel-lod-plan cpu_ms=10.0,PROBE thread tid=2684628 comm=RivenBake-0 cpu_ms=0.0

### K4-p2-t0 — CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, pool 2, physics thread off
#### K4-p2-t0, прогон 1 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=2 scenario=six,PROBE cut first_motion_ms=186.9 to_idle_ms=4616.7 frames=289 over18=60 over25=27 over50=0 worst_ms=45.2 bodies=36 pass=1,PROBE cpu cut main=70.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=1850.0 pool=70.0 jobs=390.0 pump=0.0 other=0.0,PROBE thread tid=2684690 comm=godot cpu_ms=2450.0,PROBE thread tid=2684693 comm=godot cpu_ms=0.0,PROBE thread tid=2684694 comm=WorkerThread 0 cpu_ms=130.0,PROBE thread tid=2684695 comm=WorkerThread 1 cpu_ms=130.0,PROBE thread tid=2684696 comm=WorkerThread 2 cpu_ms=130.0,PROBE thread tid=2684697 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684698 comm=libusb cpu_ms=0.0,PROBE thread tid=2684700 comm=godot cpu_ms=0.0,PROBE thread tid=2684701 comm=godot cpu_ms=0.0,PROBE thread tid=2684702 comm=godot cpu_ms=20.0,PROBE thread tid=2684703 comm=godot cpu_ms=10.0,PROBE thread tid=2684704 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684707 comm=RivenBake-0 cpu_ms=20.0,PROBE thread tid=2684708 comm=RivenBake-1 cpu_ms=20.0
#### K4-p2-t0, прогон 2 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=2 scenario=six,PROBE cut first_motion_ms=169.0 to_idle_ms=8034.9 frames=493 over18=42 over25=2 over50=0 worst_ms=29.7 bodies=36 pass=1,PROBE cpu cut main=80.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3370.0 pool=110.0 jobs=740.0 pump=0.0 other=0.0,PROBE thread tid=2684742 comm=godot cpu_ms=4000.0,PROBE thread tid=2684745 comm=godot cpu_ms=0.0,PROBE thread tid=2684746 comm=WorkerThread 0 cpu_ms=260.0,PROBE thread tid=2684747 comm=WorkerThread 1 cpu_ms=250.0,PROBE thread tid=2684748 comm=WorkerThread 2 cpu_ms=260.0,PROBE thread tid=2684749 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684750 comm=libusb cpu_ms=0.0,PROBE thread tid=2684751 comm=godot cpu_ms=0.0,PROBE thread tid=2684752 comm=godot cpu_ms=0.0,PROBE thread tid=2684758 comm=godot cpu_ms=10.0,PROBE thread tid=2684759 comm=godot cpu_ms=20.0,PROBE thread tid=2684760 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684762 comm=RivenBake-0 cpu_ms=40.0,PROBE thread tid=2684763 comm=RivenBake-1 cpu_ms=40.0
#### K4-p2-t0, прогон 3 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=2 scenario=six,PROBE cut first_motion_ms=233.4 to_idle_ms=9322.2 frames=574 over18=65 over25=1 over50=0 worst_ms=30.1 bodies=36 pass=1,PROBE cpu cut main=100.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=4030.0 pool=70.0 jobs=670.0 pump=0.0 other=0.0,PROBE thread tid=2684805 comm=godot cpu_ms=4690.0,PROBE thread tid=2684808 comm=godot cpu_ms=0.0,PROBE thread tid=2684809 comm=WorkerThread 0 cpu_ms=220.0,PROBE thread tid=2684810 comm=WorkerThread 1 cpu_ms=230.0,PROBE thread tid=2684811 comm=WorkerThread 2 cpu_ms=220.0,PROBE thread tid=2684812 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684813 comm=libusb cpu_ms=0.0,PROBE thread tid=2684814 comm=godot cpu_ms=0.0,PROBE thread tid=2684815 comm=godot cpu_ms=0.0,PROBE thread tid=2684817 comm=godot cpu_ms=20.0,PROBE thread tid=2684818 comm=godot cpu_ms=10.0,PROBE thread tid=2684819 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2684821 comm=RivenBake-0 cpu_ms=20.0,PROBE thread tid=2684822 comm=RivenBake-1 cpu_ms=20.0

### K4-p2-t1 — CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, pool 2, physics thread on
#### K4-p2-t1, прогон 1 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=2 scenario=six,PROBE cut first_motion_ms=30014.6 to_idle_ms=0.0 frames=1802 over18=16 over25=1 over50=0 worst_ms=29.9 bodies=0 pass=0,PROBE cpu cut main=6350.0 pool=20.0 jobs=0.0 pump=150.0 other=10.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2684866 comm=godot cpu_ms=6800.0,PROBE thread tid=2684869 comm=godot cpu_ms=0.0,PROBE thread tid=2684870 comm=WorkerThread 0 cpu_ms=180.0,PROBE thread tid=2684871 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2684872 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2684873 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684874 comm=libusb cpu_ms=0.0,PROBE thread tid=2684875 comm=godot cpu_ms=10.0,PROBE thread tid=2684876 comm=godot cpu_ms=0.0,PROBE thread tid=2684878 comm=godot cpu_ms=10.0,PROBE thread tid=2684879 comm=godot cpu_ms=10.0,PROBE thread tid=2684880 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2684884 comm=RivenBake-0 cpu_ms=0.0,PROBE thread tid=2684885 comm=RivenBake-1 cpu_ms=0.0
#### K4-p2-t1, прогон 2 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=2 scenario=six,PROBE cut first_motion_ms=30016.8 to_idle_ms=0.0 frames=1802 over18=20 over25=5 over50=0 worst_ms=36.7 bodies=0 pass=0,PROBE cpu cut main=6240.0 pool=10.0 jobs=0.0 pump=140.0 other=0.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2684937 comm=godot cpu_ms=6670.0,PROBE thread tid=2684940 comm=godot cpu_ms=0.0,PROBE thread tid=2684941 comm=WorkerThread 0 cpu_ms=170.0,PROBE thread tid=2684942 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2684943 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2684944 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2684945 comm=libusb cpu_ms=0.0,PROBE thread tid=2684946 comm=godot cpu_ms=0.0,PROBE thread tid=2684947 comm=godot cpu_ms=0.0,PROBE thread tid=2684949 comm=godot cpu_ms=0.0,PROBE thread tid=2684950 comm=godot cpu_ms=10.0,PROBE thread tid=2684951 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2684961 comm=RivenBake-0 cpu_ms=0.0,PROBE thread tid=2684962 comm=RivenBake-1 cpu_ms=0.0
#### K4-p2-t1, прогон 3 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=2 scenario=six,PROBE cut first_motion_ms=30014.7 to_idle_ms=0.0 frames=1802 over18=23 over25=1 over50=0 worst_ms=29.3 bodies=0 pass=0,PROBE cpu cut main=6100.0 pool=10.0 jobs=0.0 pump=130.0 other=10.0,PROBE cpu collapse main=10.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2685012 comm=godot cpu_ms=6560.0,PROBE thread tid=2685015 comm=godot cpu_ms=0.0,PROBE thread tid=2685016 comm=WorkerThread 0 cpu_ms=160.0,PROBE thread tid=2685017 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2685018 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2685019 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685020 comm=libusb cpu_ms=0.0,PROBE thread tid=2685021 comm=godot cpu_ms=10.0,PROBE thread tid=2685022 comm=godot cpu_ms=0.0,PROBE thread tid=2685024 comm=godot cpu_ms=10.0,PROBE thread tid=2685025 comm=godot cpu_ms=0.0,PROBE thread tid=2685026 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2685031 comm=RivenBake-0 cpu_ms=0.0,PROBE thread tid=2685032 comm=RivenBake-1 cpu_ms=0.0

### K4-p4-t0 — CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, pool 4, physics thread off
#### K4-p4-t0, прогон 1 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=4 scenario=six,PROBE cut first_motion_ms=153.5 to_idle_ms=9483.8 frames=579 over18=71 over25=2 over50=0 worst_ms=30.2 bodies=36 pass=1,PROBE cpu cut main=80.0 pool=30.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3790.0 pool=110.0 jobs=780.0 pump=0.0 other=0.0,PROBE thread tid=2685089 comm=godot cpu_ms=4390.0,PROBE thread tid=2685092 comm=godot cpu_ms=0.0,PROBE thread tid=2685093 comm=WorkerThread 0 cpu_ms=260.0,PROBE thread tid=2685094 comm=WorkerThread 1 cpu_ms=250.0,PROBE thread tid=2685095 comm=WorkerThread 2 cpu_ms=270.0,PROBE thread tid=2685096 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685097 comm=libusb cpu_ms=0.0,PROBE thread tid=2685098 comm=godot cpu_ms=0.0,PROBE thread tid=2685099 comm=godot cpu_ms=0.0,PROBE thread tid=2685100 comm=godot cpu_ms=10.0,PROBE thread tid=2685101 comm=godot cpu_ms=10.0,PROBE thread tid=2685102 comm=godot cpu_ms=10.0,PROBE thread tid=2685103 comm=godot cpu_ms=10.0,PROBE thread tid=2685104 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2685108 comm=RivenBake-0 cpu_ms=10.0,PROBE thread tid=2685109 comm=RivenBake-1 cpu_ms=30.0,PROBE thread tid=2685110 comm=RivenBake-2 cpu_ms=20.0,PROBE thread tid=2685111 comm=RivenBake-3 cpu_ms=20.0
#### K4-p4-t0, прогон 2 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=4 scenario=six,PROBE cut first_motion_ms=153.5 to_idle_ms=7934.6 frames=486 over18=31 over25=4 over50=0 worst_ms=32.1 bodies=36 pass=1,PROBE cpu cut main=70.0 pool=40.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3280.0 pool=80.0 jobs=780.0 pump=0.0 other=0.0,PROBE thread tid=2685145 comm=godot cpu_ms=3910.0,PROBE thread tid=2685148 comm=godot cpu_ms=0.0,PROBE thread tid=2685149 comm=WorkerThread 0 cpu_ms=230.0,PROBE thread tid=2685150 comm=WorkerThread 1 cpu_ms=270.0,PROBE thread tid=2685151 comm=WorkerThread 2 cpu_ms=280.0,PROBE thread tid=2685152 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685153 comm=libusb cpu_ms=0.0,PROBE thread tid=2685154 comm=godot cpu_ms=0.0,PROBE thread tid=2685155 comm=godot cpu_ms=0.0,PROBE thread tid=2685157 comm=godot cpu_ms=10.0,PROBE thread tid=2685158 comm=godot cpu_ms=10.0,PROBE thread tid=2685159 comm=godot cpu_ms=10.0,PROBE thread tid=2685160 comm=godot cpu_ms=10.0,PROBE thread tid=2685161 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2685163 comm=RivenBake-0 cpu_ms=20.0,PROBE thread tid=2685164 comm=RivenBake-1 cpu_ms=10.0,PROBE thread tid=2685165 comm=RivenBake-2 cpu_ms=10.0,PROBE thread tid=2685166 comm=RivenBake-3 cpu_ms=20.0
#### K4-p4-t0, прогон 3 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=4 scenario=six,PROBE cut first_motion_ms=217.0 to_idle_ms=8688.2 frames=535 over18=61 over25=1 over50=0 worst_ms=29.8 bodies=36 pass=1,PROBE cpu cut main=100.0 pool=30.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3690.0 pool=60.0 jobs=650.0 pump=0.0 other=0.0,PROBE thread tid=2685202 comm=godot cpu_ms=4360.0,PROBE thread tid=2685206 comm=godot cpu_ms=0.0,PROBE thread tid=2685207 comm=WorkerThread 0 cpu_ms=220.0,PROBE thread tid=2685208 comm=WorkerThread 1 cpu_ms=200.0,PROBE thread tid=2685209 comm=WorkerThread 2 cpu_ms=230.0,PROBE thread tid=2685210 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685211 comm=libusb cpu_ms=0.0,PROBE thread tid=2685212 comm=godot cpu_ms=0.0,PROBE thread tid=2685213 comm=godot cpu_ms=0.0,PROBE thread tid=2685214 comm=godot cpu_ms=10.0,PROBE thread tid=2685215 comm=godot cpu_ms=10.0,PROBE thread tid=2685216 comm=godot cpu_ms=10.0,PROBE thread tid=2685217 comm=godot cpu_ms=10.0,PROBE thread tid=2685218 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2685221 comm=RivenBake-0 cpu_ms=0.0,PROBE thread tid=2685222 comm=RivenBake-1 cpu_ms=0.0,PROBE thread tid=2685223 comm=RivenBake-2 cpu_ms=20.0,PROBE thread tid=2685224 comm=RivenBake-3 cpu_ms=10.0

### K4-p4-t1 — CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, pool 4, physics thread on
#### K4-p4-t1, прогон 1 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=4 scenario=six,PROBE cut first_motion_ms=30023.8 to_idle_ms=0.0 frames=1802 over18=21 over25=3 over50=0 worst_ms=43.1 bodies=0 pass=0,PROBE cpu cut main=6300.0 pool=0.0 jobs=0.0 pump=140.0 other=10.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2685261 comm=godot cpu_ms=6740.0,PROBE thread tid=2685264 comm=godot cpu_ms=0.0,PROBE thread tid=2685265 comm=WorkerThread 0 cpu_ms=170.0,PROBE thread tid=2685266 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2685267 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2685268 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685269 comm=libusb cpu_ms=0.0,PROBE thread tid=2685270 comm=godot cpu_ms=10.0,PROBE thread tid=2685271 comm=godot cpu_ms=0.0,PROBE thread tid=2685273 comm=godot cpu_ms=0.0,PROBE thread tid=2685274 comm=godot cpu_ms=0.0,PROBE thread tid=2685275 comm=godot cpu_ms=0.0,PROBE thread tid=2685276 comm=godot cpu_ms=0.0,PROBE thread tid=2685277 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2685281 comm=RivenBake-0 cpu_ms=0.0,PROBE thread tid=2685282 comm=RivenBake-1 cpu_ms=0.0,PROBE thread tid=2685283 comm=RivenBake-2 cpu_ms=0.0,PROBE thread tid=2685284 comm=RivenBake-3 cpu_ms=0.0
#### K4-p4-t1, прогон 2 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=4 scenario=six,PROBE cut first_motion_ms=30020.9 to_idle_ms=0.0 frames=1801 over18=31 over25=3 over50=1 worst_ms=56.3 bodies=0 pass=0,PROBE cpu cut main=6450.0 pool=20.0 jobs=0.0 pump=140.0 other=0.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2685332 comm=godot cpu_ms=6890.0,PROBE thread tid=2685335 comm=godot cpu_ms=0.0,PROBE thread tid=2685336 comm=WorkerThread 0 cpu_ms=160.0,PROBE thread tid=2685337 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2685338 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2685340 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685341 comm=libusb cpu_ms=0.0,PROBE thread tid=2685342 comm=godot cpu_ms=0.0,PROBE thread tid=2685343 comm=godot cpu_ms=0.0,PROBE thread tid=2685344 comm=godot cpu_ms=10.0,PROBE thread tid=2685345 comm=godot cpu_ms=10.0,PROBE thread tid=2685346 comm=godot cpu_ms=0.0,PROBE thread tid=2685347 comm=godot cpu_ms=0.0,PROBE thread tid=2685348 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2685353 comm=RivenBake-0 cpu_ms=0.0,PROBE thread tid=2685354 comm=RivenBake-1 cpu_ms=0.0,PROBE thread tid=2685355 comm=RivenBake-2 cpu_ms=0.0,PROBE thread tid=2685356 comm=RivenBake-3 cpu_ms=0.0
#### K4-p4-t1, прогон 3 — exit 1,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=4 scenario=six,PROBE cut first_motion_ms=30015.3 to_idle_ms=0.0 frames=1801 over18=28 over25=4 over50=1 worst_ms=50.7 bodies=0 pass=0,PROBE cpu cut main=6410.0 pool=30.0 jobs=0.0 pump=140.0 other=10.0,PROBE cpu collapse main=0.0 pool=0.0 jobs=0.0 pump=0.0 other=0.0,PROBE thread tid=2685404 comm=godot cpu_ms=6850.0,PROBE thread tid=2685407 comm=godot cpu_ms=0.0,PROBE thread tid=2685408 comm=WorkerThread 0 cpu_ms=160.0,PROBE thread tid=2685409 comm=WorkerThread 1 cpu_ms=0.0,PROBE thread tid=2685410 comm=WorkerThread 2 cpu_ms=0.0,PROBE thread tid=2685411 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685412 comm=libusb cpu_ms=0.0,PROBE thread tid=2685413 comm=godot cpu_ms=10.0,PROBE thread tid=2685414 comm=godot cpu_ms=0.0,PROBE thread tid=2685416 comm=godot cpu_ms=10.0,PROBE thread tid=2685417 comm=godot cpu_ms=10.0,PROBE thread tid=2685418 comm=godot cpu_ms=10.0,PROBE thread tid=2685419 comm=godot cpu_ms=0.0,PROBE thread tid=2685420 comm=voxel-lod-plan cpu_ms=0.0,PROBE thread tid=2685424 comm=RivenBake-0 cpu_ms=0.0,PROBE thread tid=2685425 comm=RivenBake-1 cpu_ms=0.0,PROBE thread tid=2685426 comm=RivenBake-2 cpu_ms=0.0,PROBE thread tid=2685427 comm=RivenBake-3 cpu_ms=0.0

### K1-p1-t0-end — CPUQuota=100%, taskset -c 0-1, WorkerThreadPool 1, pool 1, physics thread off
#### K1-p1-t0-end, прогон 1 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=368.7 to_idle_ms=7702.2 frames=485 over18=51 over25=2 over50=0 worst_ms=29.6 bodies=36 pass=1,PROBE cpu cut main=70.0 pool=10.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3050.0 pool=110.0 jobs=60.0 pump=0.0 other=0.0,PROBE thread tid=2685486 comm=godot cpu_ms=3660.0,PROBE thread tid=2685489 comm=godot cpu_ms=0.0,PROBE thread tid=2685490 comm=WorkerThread 0 cpu_ms=60.0,PROBE thread tid=2685491 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685492 comm=libusb cpu_ms=0.0,PROBE thread tid=2685493 comm=godot cpu_ms=0.0,PROBE thread tid=2685494 comm=godot cpu_ms=0.0,PROBE thread tid=2685496 comm=godot cpu_ms=20.0,PROBE thread tid=2685497 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2685499 comm=RivenBake-0 cpu_ms=80.0
#### K1-p1-t0-end, прогон 2 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=367.2 to_idle_ms=7620.1 frames=480 over18=43 over25=1 over50=0 worst_ms=29.7 bodies=36 pass=1,PROBE cpu cut main=70.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3090.0 pool=110.0 jobs=50.0 pump=0.0 other=0.0,PROBE thread tid=2685511 comm=godot cpu_ms=3720.0,PROBE thread tid=2685514 comm=godot cpu_ms=0.0,PROBE thread tid=2685515 comm=WorkerThread 0 cpu_ms=50.0,PROBE thread tid=2685516 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685517 comm=libusb cpu_ms=0.0,PROBE thread tid=2685518 comm=godot cpu_ms=0.0,PROBE thread tid=2685519 comm=godot cpu_ms=0.0,PROBE thread tid=2685521 comm=godot cpu_ms=30.0,PROBE thread tid=2685522 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2685524 comm=RivenBake-0 cpu_ms=80.0
#### K1-p1-t0-end, прогон 3 — exit 0,,PROBE phys build=1c926044 godot=4.8-stable (arch_linux) pool=1 scenario=six,PROBE cut first_motion_ms=355.0 to_idle_ms=8098.3 frames=508 over18=65 over25=2 over50=0 worst_ms=29.8 bodies=36 pass=1,PROBE cpu cut main=70.0 pool=20.0 jobs=0.0 pump=0.0 other=0.0,PROBE cpu collapse main=3260.0 pool=110.0 jobs=60.0 pump=0.0 other=0.0,PROBE thread tid=2685537 comm=godot cpu_ms=3900.0,PROBE thread tid=2685540 comm=godot cpu_ms=0.0,PROBE thread tid=2685541 comm=WorkerThread 0 cpu_ms=60.0,PROBE thread tid=2685542 comm=libusb_event cpu_ms=0.0,PROBE thread tid=2685543 comm=libusb cpu_ms=0.0,PROBE thread tid=2685544 comm=godot cpu_ms=0.0,PROBE thread tid=2685545 comm=godot cpu_ms=0.0,PROBE thread tid=2685546 comm=godot cpu_ms=30.0,PROBE thread tid=2685547 comm=voxel-lod-plan cpu_ms=20.0,PROBE thread tid=2685549 comm=RivenBake-0 cpu_ms=80.0

## Physics on the stand — the baseline by cell, medians of three runs, and the arithmetic

_Recorded 2026-12-26 17:02:53 from the output of the commands._

- the session does not hold: to_idle_ms: 8907.1 против 7702.2 мс (the first and the last series are the cell K1-p1-t0)
- K1-p1-t0 (CPUQuota=100%, taskset -c 0-1, WorkerThreadPool 1, пул 1, поток физики выкл): прошло 3 из 3; рез — первое движение 369.0 мс; обвал — до покоя 8907 мс; кадров 557, длиннее 18/25/50 мс — 63/2/0; худший 29.5 мс; тел 36; CPU, мс — за рез: main 70, pool 20, jobs 0, pump 0, other 0; за обвал: main 3660, pool 100, jobs 40, pump 0, other 0
- K1-p1-t1: прогонов не прошло (код 1, код 1, код 1)
- K4-p1-t0 (CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, пул 1, поток физики выкл): прошло 3 из 3; рез — первое движение 300.9 мс; обвал — до покоя 7538 мс; кадров 470, длиннее 18/25/50 мс — 51/2/0; худший 29.7 мс; тел 36; CPU, мс — за рез: main 100, pool 20, jobs 0, pump 0, other 0; за обвал: main 3270, pool 70, jobs 600, pump 0, other 0
- K4-p1-t1: прогонов не прошло (код 1, код 1, код 1)
- K4-p2-t0 (CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, пул 2, поток физики выкл): прошло 3 из 3; рез — первое движение 186.9 мс; обвал — до покоя 8035 мс; кадров 493, длиннее 18/25/50 мс — 60/2/0; худший 30.1 мс; тел 36; CPU, мс — за рез: main 80, pool 20, jobs 0, pump 0, other 0; за обвал: main 3370, pool 70, jobs 670, pump 0, other 0
- K4-p2-t1: прогонов не прошло (код 1, код 1, код 1)
- K4-p4-t0 (CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3, пул 4, поток физики выкл): прошло 3 из 3; рез — первое движение 153.5 мс; обвал — до покоя 8688 мс; кадров 535, длиннее 18/25/50 мс — 61/2/0; худший 30.2 мс; тел 36; CPU, мс — за рез: main 80, pool 30, jobs 0, pump 0, other 0; за обвал: main 3690, pool 80, jobs 780, pump 0, other 0
- K4-p4-t1: прогонов не прошло (код 1, код 1, код 1)
- K1-p1-t0-end (CPUQuota=100%, taskset -c 0-1, WorkerThreadPool 1, пул 1, поток физики выкл): прошло 3 из 3; рез — первое движение 367.2 мс; обвал — до покоя 7702 мс; кадров 485, длиннее 18/25/50 мс — 51/2/0; худший 29.7 мс; тел 36; CPU, мс — за рез: main 70, pool 20, jobs 0, pump 0, other 0; за обвал: main 3090, pool 110, jobs 60, pump 0, other 0
Arithmetic on the medians, by the rule of the strand:
- K1-p1-t0 → K4-p1-t0: first_motion_ms 369 → 301 мс (82 %); to_idle_ms 8907 → 7538 мс (85 %); over25 2 → 2 кадров (100 %) длиннее 25 мс; worst_ms 29.5 → 29.7 мс (101 %) худший
- K4-p1-t0 → K4-p2-t0: first_motion_ms 301 → 187 мс (62 %); to_idle_ms 7538 → 8035 мс (107 %); over25 2 → 2 кадров (100 %) длиннее 25 мс; worst_ms 29.7 → 30.1 мс (101 %) худший
- K4-p1-t0 → K4-p4-t0: first_motion_ms 301 → 154 мс (51 %); to_idle_ms 7538 → 8688 мс (115 %); over25 2 → 2 кадров (100 %) длиннее 25 мс; worst_ms 29.7 → 30.2 мс (102 %) худший
- K1-p1-t0 → K1-p1-t1: first_motion_ms 369 → n/a мс; to_idle_ms 8907 → n/a мс; over25 2 → n/a кадров длиннее 25 мс; worst_ms 29.5 → n/a мс худший
- K4-p1-t0 → K4-p1-t1: first_motion_ms 301 → n/a мс; to_idle_ms 7538 → n/a мс; over25 2 → n/a кадров длиннее 25 мс; worst_ms 29.7 → n/a мс худший
- K4-p4-t0 → K4-p4-t1: first_motion_ms 154 → n/a мс; to_idle_ms 8688 → n/a мс; over25 2 → n/a кадров длиннее 25 мс; worst_ms 30.2 → n/a мс худший
The library of the runs: built from ac0f454a2057e770c5ef295ace27bcc8963cc5a2.
The solver step alone — rust/scripts/bench-debris-physics.gd (64 bodies, 480 steps), three runs to a stand:
- K1 (CPUQuota=100%, taskset -c 0-1, WorkerThreadPool 1): JoltPhysicsDirectSpaceState3D, тел 64, форм 1536, шагов 480; шаг p50 386 мкс, p95 785 мкс; длиннее 16,7 мс — 0; всего 168 мс
- K1 (CPUQuota=100%, taskset -c 0-1, WorkerThreadPool 1): JoltPhysicsDirectSpaceState3D, тел 64, форм 1536, шагов 480; шаг p50 388 мкс, p95 820 мкс; длиннее 16,7 мс — 0; всего 172 мс
- K1 (CPUQuota=100%, taskset -c 0-1, WorkerThreadPool 1): JoltPhysicsDirectSpaceState3D, тел 64, форм 1536, шагов 480; шаг p50 389 мкс, p95 812 мкс; длиннее 16,7 мс — 0; всего 174 мс
- K4 (CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3): JoltPhysicsDirectSpaceState3D, тел 64, форм 1536, шагов 480; шаг p50 310 мкс, p95 435 мкс; длиннее 16,7 мс — 0; всего 126 мс
- K4 (CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3): JoltPhysicsDirectSpaceState3D, тел 64, форм 1536, шагов 480; шаг p50 307 мкс, p95 420 мкс; длиннее 16,7 мс — 0; всего 122 мс
- K4 (CPUQuota=400%, taskset -c 0-3, WorkerThreadPool 3): JoltPhysicsDirectSpaceState3D, тел 64, форм 1536, шагов 480; шаг p50 310 мкс, p95 433 мкс; длиннее 16,7 мс — 0; всего 126 мс
