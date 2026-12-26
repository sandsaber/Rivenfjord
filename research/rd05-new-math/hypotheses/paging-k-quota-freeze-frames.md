# paging-k-quota-freeze-frames — the 44 frames over 25 ms of the ladder are freezes of K's CPU quota, not work of the engine

Hypothesis note, R&D 5, round 4. Lens: frames to calm. Area: paging (the
closest of the six; the subject is the machine K and how the ladder reads
it). Branch `poc_new_math_formula` at `d85f647`, written 2026-12-26. Read-only
on the repository: nothing was built or run from it, no `cargo`, no Godot, no
script of the repository. Every number is **trace** (summed on one of the
three traces of [`facts/round-4/`](../facts/round-4/) by `python3 -I`, the
script at the end), **facts** (a line of
[`facts/round-4.md`](../facts/round-4.md)), **doc** (a committed document at
the lines given), **code** (read at the lines given), **manual** (read on
this machine with `man`) or **derived** (arithmetic on those by `python3 -I`).
Paths are from the root of the repository. K is the release gate's scope
(`rust/docs/RELEASE_GATE.md:10-17`): one CPU on two cores, a pool of one
thread, a Godot that renders nothing, under `--max-fps 60`.

## Claim

The 44 frames longer than 25 ms of the ladder of round 4 — all at steps 6 to
12 — are not work the engine did in those frames. They are freezes of the
cgroup's CPU quota: K gives the process 100 ms of CPU in every period of
100 ms (`CPUQuota=100%`), at steps 8 to 12 the pool thread and the owner
together ask 64–85 % of that on average and more than all of it in bursts,
and when a period's quota is spent the kernel stops every thread of the
process until the period ends. The freeze lands inside whatever the owner was
timing. That is why single updates show 24.7–46.1 ms in one part of their
publication under a gate that admits 8 ms plus one operation of work, and a
read of the statistics took 31.9 ms. No line of the engine changes; what
changes is the reading of the ladder: by the rule's second point a step holds
only with no frame over 25 ms, and on K as emulated that half of the rule
measures the quota's period above speed 6.

## Derivation

**What a step shows** (facts; the ladder lines of the three runs with the
instruments, `rust/demo/tools/stream_probe.gd:518`):

| Step | Frames over 25 ms, runs 1 / 2 / 3 | Worst frame, ms | Worst update, ms | Colliders of the worst update, ms | Arrays of the worst update, ms | `probe_us` |
|---|---|---|---|---|---|---|
| 1 to 5 | 0 / 0 / 0 | 17.4–18.0 | 8.7–9.6 | 8.0–8.8 | 2.3–3.0 | 276–415 |
| 6 | 1 / 0 / 0 | 26.4 / 18.0 / 17.8 | 14.4 / 10.1 / 12.2 | 13.8 / 9.5 / 10.6 | 2.3 / 2.5 / 6.1 | 354–390 |
| 8 | 3 / 3 / 2 | 33.1 / 40.5 / 34.5 | 30.9 / 37.9 / 32.6 | 30.8 / 36.0 / 32.1 | 9.8 / 3.2 / 11.6 | 284 / 449 / 470 |
| 10 | 4 / 2 / 4 | 50.2 / 49.0 / 52.5 | 46.7 / 31.8 / 46.4 | 46.1 / 31.4 / 44.0 | 5.3 / 5.5 / 8.8 | **31923** / 294 / 455 |
| 12 | 10 / 10 / 5 | 49.6 / 41.7 / 54.5 | 36.5 / 39.8 / 27.3 | 36.2 / 39.5 / 27.1 | 25.9 / 24.7 / 17.9 | 270–524 |

**Four of the long updates are on the traces** (trace; a sweep is traced every
tenth frame, the other forty are on no line):

| Run, step, frame | Interval | Publication of the update | Of it colliders | Of it arrays |
|---|---|---|---|---|
| 3, step 8, f30 | 34468 µs | 32575 | 32105 | 407 |
| 1, step 10, f20 | 50236 | 46689 | 46111 | 500 |
| 2, step 12, f180 | 41558 | 39835 | 39476 | 318 |
| 2, step 12, f240 | 33185 | 31013 | 6143 | 24681 |

The publication is 92.9–95.9 % of its frame.

**The gate admits at most 9.9 ms of work to one update** (code, doc). The
publication of an update is the binding's `publish_waiting`
(`rust/voxel-gdext/src/lod_terrain.rs:968-1001`): it takes events from the
gate's batch until the batch ends. A batch gives its first event whatever the
time and one more for as long as the budget lasts from the one before
(`rust/voxel-core/src/terrain/publication_gate.rs:116-118`, `:299-310`); the
budget is 8000 µs (`rust/demo/tools/stream_probe.gd:156`, `:262`;
`budget_msec=8` on every line of the facts). So an update publishes for at
most the budget plus one event. An event is one mesh block
(`rust/voxel-gdext/src/terrain.rs:1347-1411`); the costliest operation on K
on record is 1.41–1.86 ms (`rust/docs/RELEASE_GATE.md:45`, `:281-284`), and
an upload with its collider 490–580 µs in a flight
(`rust/docs/COAST_BENCH.md:764-766`); on the standing phases of this round a
block's collider is 113–146 µs (trace: 7778–7876 µs for the 64–69 meshes of
the teleport's update 4; 4415–4659 for the 32 of the step back's update 4).
A topology event carries no shape: its `SetActivity` operations set a mesh
instance visible and a body's layer, mask and margin
(`rust/voxel-gdext/src/terrain.rs:1439-1471`, `:5512-5529`, `:5732-5754`).
The one publication the gate does not bound, `apply_due_colliders`
(`rust/voxel-gdext/src/lod_terrain.rs:912-918`,
`rust/voxel-gdext/src/terrain.rs:5335-5364`), has nothing to do in these
runs: it applies what a delay deferred, and with the probe's
`set_collision_update_delay(0)` (`rust/demo/tools/stream_probe.gd:260`)
nothing is (`rust/voxel-gdext/src/terrain.rs:5169-5178`, `:5457-5462`).

So an update's publication is at most 8 + 1.86 = **9.9 ms by work** (derived).
The four on the traces are 31.0–46.7 ms: 21.1–36.8 ms in which the owner was
running and not working — to read 46.1 ms of colliders as work takes 316–408
of these colliders in one event, and 24.7 ms of arrays 537–726 uploads, where
the array part of an upload is 34–46 µs on these very steps (derived:
`publish_array_usec_sum ÷ render_uploads` of step 12, 332026 ÷ 9736 = 34 µs;
the arrival's 6982 ÷ 152 = 46 µs).

**A second witness on the same step** (facts): `probe_us` is the longest of
the probe's own reads of the statistics in a phase — a dictionary and a
counter (`rust/demo/tools/stream_probe.gd:363`, `:376-377`, `:403`). It is
270–524 µs on twenty-nine of the thirty ladder lines and **31923 µs on step
10 of run 1**, the step whose worst update is 46.7 ms.

**The CPU the two threads ask** (derived on the ladder lines: `runner_task_usec
+ publish_usec_sum` of a step over its 300 frames and its tail): 12 % at
step 1, 24–25 at 2, 29–30 at 2.5, 34 at 3, 42–43 at 4, 45–46 at 5, 48–49 at
6, 64–66 at 8, 72–74 at 10, 83–85 at 12 — before the planner thread, the
owner's commit and Godot's own loop. The pool alone is inside tasks 34.5 % of
the flight at step 8 and 48.8 % at 12 (trace). An average is not a maximum:
both threads are busy in the same frames — the pool right after an update
posts a crossing, the owner right after the pool's meshes come — and a
period of 100 ms holds six frames.

**Frames shorter than the cadence stand next to the long ones** (trace): of
1410 traced intervals 23 are under 15 ms — 16 at steps 8–12, from 5712 µs
(step 12 of run 1) to 13935 µs, and 7 at the un-paced start of the arrival —
and none at steps 1–6.

**The repository has seen it before** (doc): «Eight pool threads on one CPU
lose to the quota: a frame of the arrival ran to 66.4 ms»
(`rust/docs/COAST_BENCH.md:578-579`). One pool thread and an owner asking a
frame's worth of CPU between them meet it above speed 6.

**The mechanism** (manual; the kernel's documentation). `CPUQuota=100%` writes
`cpu.max` as `100000 100000`: «the group may consume up to $MAX in each
$PERIOD duration»
([Control groups version 2](https://docs.kernel.org/admin-guide/cgroup-v2.html)),
and systemd's period «default setting is 100ms» (`man
systemd.resource-control`, `CPUQuotaPeriodSec=`, systemd 263 on this machine;
«Added in version 242»). The same file of the kernel names the counters:
`cpu.stat` «adds nr_periods, nr_throttled, and throttled_usec» when the
controller is on. When the quota is spent every thread of the group waits for
the period: «When an application has used its allotted CPU quota for a given
period, it gets throttled until the next period» (Indeed,
[Unthrottled: Fixing CPU Limits in the Cloud](https://engineering.indeedblog.com/blog/2019/12/unthrottled-fixing-cpu-limits-in-the-cloud/));
«These spikes caused the job to use up its CPU quota and then get throttled,
which caused latency to drastically increase» (Dan Luu,
[The container throttling problem](https://danluu.com/cgroup-throttling/)).

## Cost model — what it gives

- **Frames to calm at the arrival and the teleport: nothing.** The standing
  phases have no frame over 25 ms (worst 16.8–17.7 ms; facts), their two
  threads ask under one CPU's worth in their window (derived: the pool's
  31–45 ms and a publication of 10–17 ms in 83–100 ms at the arrival), and
  the hop this lens is about are in the other two notes
  ([paging-plan-same-tick](paging-plan-same-tick.md#round-4),
  [paging-inline-remesh-slice](paging-inline-remesh-slice.md#round-4)).
- **The ladder: its reading.** Today no step holds above 2 for two reasons,
  the tail and the frames over 25 ms. If the 44 frames are freezes, the
  second reason is K's period and the first is all that is left: today's
  tails are 4, 2, 4, 6, 4, 5, 5, 5, 5, 5 frames (facts), and only step 2's
  is under three. With the two hops of the other notes removed
  ([paging-plan-same-tick](paging-plan-same-tick.md#round-4),
  [paging-inline-remesh-slice](paging-inline-remesh-slice.md#round-4)) the
  tail is the gate's updates for the last batch, less one
  ([binding-publish-budget-tail](binding-publish-budget-tail.md), its cost
  model): at most one frame at steps 1, 2, 2.5, 4 and 6, two at 3 and 5,
  three at 8–12 — and three frames is the rule's 50 ms itself (a three-frame
  window on the traced flights is 49.4–51.1 ms, 50.0 or less in 34 of 90).
  **With the freezes gone and the hops removed the ladder then reads 6 for
  certain — 450,560 samples a frame (derived: 4096 × 33000 ÷ 300) — and 12,
  the top, 899,482 (4096 × 65880 ÷ 300), only where each of the three-frame
  tails at 8, 10 and 12 passes, about one run in twenty**; with the hops as
  today, 2 as today's tails leave it. A longer ladder would find the limit
  of the one pool thread, which is inside tasks 48.8 % of the flight at
  step 12.
- **K's period shortened to 10 ms** (`-p CPUQuotaPeriodSec=10ms`; the manual:
  «clamped to the range supported by the kernel, which is [1ms, 1000ms]»):
  the same 100 % of one CPU, given in slices of 10 ms, so no freeze longer
  than a slice; the bursts K allows today — both threads at full speed for
  up to 50 ms — a real one-core machine does not allow either.
- **If refuted** — `nr_throttled` stays 0 where frames pass 25 ms — the
  publication has a path that takes 20–37 ms in one event, and the next
  instrument is the count of operations and the time of each event on the
  worst update's line.

## Experiment

Nothing in the engine changes; the smallest decisive experiment reads two
kernel files.

1. **The counters.** In `_report` (`rust/demo/tools/stream_probe.gd:495-524`),
   behind a flag of the probe (`--quota`), so that no standing line changes:
   read `/proc/self/cgroup`, take the path of the third field, open
   `<the cgroup v2 mount><that path>/cpu.stat` and print a line of its own,
   `PROBE quota <phase> nr_periods=<n> nr_throttled=<n> throttled_usec=<n>`.
   Run K's command of the round
   ([`facts/round-4.md`](../facts/round-4.md#the-flags-the-numbers-were-taken-with),
   `:166-172`) three times.
   - confirms: on steps 8–12 `nr_throttled` grows by at least the number of
     the step's frames over 25 ms, and `throttled_usec` by their excess —
     for step 12 of run 1, 10 frames of at most 49.6 ms: between 0.08 and
     0.33 s (derived: 10 × (25 − 16.7) to 10 × (49.6 − 16.7)); on steps 1–5
     both stay where they were.
   - refutes: `nr_throttled` does not move over a step that has frames over
     25 ms.
   The file is on this machine's cgroup v2 (`ls` of the shell's cgroup lists
   `cpu.stat`; the throttling lines appear where the controller is enabled,
   as a scope with `CPUQuota=` enables it).
2. **The period.** The same three runs with `-p CPUQuotaPeriodSec=10ms` added
   to `systemd-run` (`facts/round-4.md:167-168`).
   - confirms: `over25` of steps 8–12 is 0 / 0 / 0 and their `worst_ms` at
     most 20, with `blocks_loaded` and `meshes_built` of every step within
     2 % of today's and the tails what they are today;
   - refutes: `over25` stays, or the loads of a step fall — then the long
     frames were work, or the bursts were doing the steps' work.

## Correctness

No engine change, in either half. The instrument is a read of two files once
a phase, behind a flag; without the flag the probe prints what it printed
(`AGENTS.md`: «The instruments are off while their flags are not given» is
the rule of the round, its first point). The standing lines of a run with the
flag must equal those of a run without, field for field, apart from the
run-to-run spread the rule already allows. The quick checks of the round
include the gate's Python tests, which parse the lines of a probe
(`python3 -m unittest discover -s scripts/tests` from `rust/`); a new line
kind is one for them to know.

## Prior art

- **The kernel and systemd:** as quoted under *The mechanism*. The remedy by
  period is systemd's own setting; the kernel's page gives `cpu.max.burst` as
  the other way to smooth a limit.
- **The latency of CFS quota** is a known ailment of containers: the Indeed
  post and Dan Luu's above; a paper the search named, *TickTock: Fixing the
  Debilitating Effects of CFS Bandwidth Throttling in Containerized Clouds*
  (the search's summary says SoCC 2023; not checked), was **not opened** and
  is not relied on.
- **Upstream at the pinned revision** (`44ef4bf1`, `gh api`): it bounds the
  colliders it defers on the owner —
  `process_deferred_collision_updates(VoxelEngine::get_singleton().get_main_thread_time_budget_usec())`
  (`terrain/variable_lod/voxel_lod_terrain.cpp:1234`, the function at
  `:2329`) — a budget the port's `apply_due_colliders` lacks; not the cause
  here, as the probe defers nothing.
- **In this repository:** `rust/docs/RELEASE_GATE.md:10-17` (what K is and is
  not: «an emulation»), `:233`, `:350` (the command);
  `rust/docs/COAST_BENCH.md:567-569`, `:578-579` (the quota taking a frame
  with eight pool threads); `research/rd05-new-math/survey/paging.md`, hot
  spot 4 («eight pool threads on one CPU lose to the quota»).
- **Not found:** a voxel or terrain engine that reports its streaming under a
  cgroup quota; nothing published reads a ladder of speeds as this round
  does.

## Checks run for this note

Read-only.

```sh
git rev-parse --short HEAD                       # d85f647
man systemd.resource-control | grep -n -A14 "CPUQuotaPeriodSec="
cat /proc/self/cgroup; ls /sys/fs/cgroup/<that path>/ | grep cpu   # cpu.pressure cpu.stat cpu.stat.local
gh api "repos/Zylann/godot_voxel/contents/terrain/variable_lod/voxel_lod_terrain.cpp?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
python3 -I   # the script below over the three traces; the ladder lines of facts/round-4.md for the table of the steps
```

Fetched: the kernel's cgroup v2 page, Dan Luu's post, the Indeed post.

```python
#!/usr/bin/env python3
# The traced intervals over 25 ms and under 15 ms, and the publication of the former.
# python3 -I <this> <trace>...
import sys
long, short, n = [], [], 0
for path in sys.argv[1:]:
    for line in open(path, encoding="utf-8"):
        p = line.split()
        if p[:1] != ["TRACE"] or "dt_us=0" in p:
            continue
        r = {k: int(v) for k, v in (w.split("=") for w in p[3:])}
        n += 1
        if r["dt_us"] > 25000:
            long.append((path[-5], p[1], p[2], r["dt_us"], r["publish_us"], r["collider_us"], r["array_us"]))
        elif r["dt_us"] < 15000:
            short.append((path[-5], p[1], p[2], r["dt_us"]))
print("intervals:", n)
for w in long:
    print("over 25 ms: run %s %s %s dt=%d publish=%d colliders=%d arrays=%d" % w)
for w in sorted(short, key=lambda w: w[3]):
    print("under 15 ms: run %s %s %s dt=%d" % w)
```

## Not verified

- That the scope's cgroup is throttled at those steps: not run. The four
  updates on the traces and the `probe_us` of 31.9 ms are the evidence; the
  counters decide.
- What else could stop the owner for 21–37 ms inside a publication on an
  idle machine of 32 threads: memory pressure under `MemoryMax=2G` (the
  process is far from it; `memory.events` of the same cgroup would tell) and
  a lock held by a thread that is itself frozen — the second is the quota
  again.
- The cost of one collider and of one upload at steps 8–12: on no line; the
  prices used are the standing phases' and the documents'.
- That `systemd-run` takes `CPUQuotaPeriodSec=` as a property of a scope: the
  manual documents it as a unit setting; not run.
- Why Godot paces some frames under the cadence: not read.
- Which of the forty untraced long frames are freezes and which, if any, are
  work: the counters of experiment 1 count periods, not frames.
