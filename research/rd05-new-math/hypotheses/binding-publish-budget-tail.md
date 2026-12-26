# binding-publish-budget-tail — the fourth frame of the tail at steps 1, 2.5 and 4 is the publication gate's spill of the last batch; the budget and the price of an upload are one lever

Hypothesis note, R&D 5, round 4. Lens: the main thread. Area: binding. Branch
`poc_new_math_formula` at `d85f647`, written 2026-12-26 after the first half of
round 4. Read-only on the repository: nothing was built or run from it — no
`cargo`, no Godot, no script of it. Run here: reading the code at the lines
given; the file of facts [`facts/round-4.md`](../facts/round-4.md) and the
three traces under [`facts/round-4/`](../facts/round-4/) that
[5.6](../5.6-capacity.md) records; `python3 -I` over both, the recount at the
end of this note; `gh api` for files of Godot at `4.8-stable` and of upstream
at `44ef4bf1` (`$GODOT_VOXEL` is empty on this machine, so no local excerpt
was read). Every number is **facts** (a `PROBE sweep` line of the file of
facts), **trace** (a `TRACE` line), **code** (read at the lines given), **doc**
(a committed document at the lines given) or **derived** (arithmetic on those
by `python3 -I`). Paths are from the root of the repository. K is the scope of
the release gate (`rust/docs/RELEASE_GATE.md:10-17`).

## Claim

A step's tail after the last frame of motion is the chain's hand-overs plus
the updates the gate needs for the last batch of uploads. At steps 1, 2.5 and
4 that batch is 29–40 uploads, 9.1–10.7 ms at today's price, and the gate's
8 ms carries its remainder to a second update: the fourth frame. A budget of
12 ms takes those three tails to three frames with no frame over 25 ms. The
budget and the price of an upload are one lever — the batch fits one update
iff *N*·*c* ≤ *B* — so the same tail follows from an upload whose collider is
16–31 % cheaper at 8 ms.

## Derivation

**What one update does, and when.** `VoxelLodTerrainGD` advances once a frame:
in `process` when the callback is idle, in `physics_process` when it is
physics, never both (`rust/voxel-gdext/src/lod_terrain.rs:753-765`; the
default is the idle one, `:551`). `advance` (`:855-921`) runs the core once
(`core.try_process_timed(&viewers)`, `:888`), delivers the data events
(`:903`), then publishes what the gate gives under the budget
(`publish_waiting(budget, …)`, `:907`) and the colliders that waited
(`:914-919`). The budget is a property in microseconds; zero is no limit and
"one event comes in an update whatever it costs" (`:2228-2245`, `:2265-2270`).
The demo sets 8000 (`rust/demo/world.gd:145-148`); the probe takes
`--budget-msec=N`, eight without it (`rust/demo/tools/stream_probe.gd:156`,
`:196-197`, `:262`).

**How the gate ends an update.** `PublicationGate::batch` fixes `until =
now + budget` (`rust/voxel-core/src/terrain/publication_gate.rs:116-139`);
`Batch::next` gives the first event without asking the time and stops before
the next once `now >= until` (`:296-311`). So an update ends with the event
that crossed the budget, and what is left waits for the next update, the
oldest first. The worst update of a step is therefore the budget plus one
event: 9.05–9.54 ms at steps 1–5 against the 8 ms budget (facts, medians of
three runs) — 1.1–1.5 ms over it; at the teleport of round 3 the same
overrun is in [5.4](../5.4-counters.md#2-the-publication-of-the-worst-update).

**What a tail is made of.** The probe counts a frame busy while tasks stand
in the pool or a mesh block count or `meshes_built` moved
(`rust/demo/tools/stream_probe.gd:376-379`, `:428-434`), and `calm_ms` is the
time from the tick of the last frame of motion to the last busy one (`:497`).
A mesh task is made for a block only once the 27 data blocks around it are
resident (`meshing_data_is_ready`,
`rust/voxel-core/src/terrain/voxel_terrain_core.rs:5362-5372`), and it is
asked for at an update (`enqueue_ready_mesh_block_tasks`, `:16879-16990`).
So a block the last motion frame brings in is loaded by the worker in one
frame, its mesh asked by the next update, built in that frame, taken in and
published by the one after: three hand-overs before the gate's own spill.
The traces agree at steps 1, 2.5 and 4: after `f=300` the worker still does
9.1–9.6 ms of tasks, 168 blocks are taken in and 80–112 meshes, and the step
calms at the fourth frame (trace; the table under *Cost model*). At step 2
nothing is loaded after `f=300`, 32 meshes are taken in, and the step calms at
the second frame: the only step that holds.

**What the last batch costs.** The price of an upload is the step's
publication over its uploads (`publish_usec_sum / render_uploads`): 319 µs at
step 1, falling to 177 at step 12, 77.2–80.9 % of it on the colliders (facts,
medians; the first table of the recount). The uploads a step takes in are
33.6–37.6 % of the meshes it builds (facts: `render_uploads / meshes_built`).
Applied to the meshes taken in after `f=300`, the last batch is 9.12 ms at
steps 1 and 2.5, 10.65 at step 4, 18.64 at step 3, 19.76 at step 5 (derived).
At 8 ms the gate needs two updates for the first three, three for the next
two. The tails observed are 4, 4, 4, 6 and 5 frames: the chain's frames plus
one or two of spill.

**Where the model holds and where it does not.** Two chain frames plus the
spill's updates give 4, 3, 4, 5, 4, 5, 4, 6, 6, 6 for the ten steps; the
traces give 4, 2, 4, 6, 4, 5, 5, 5, 5, 5. It fits steps 1, 2.5, 4 and 5; it
is one frame long at steps 2, 8, 10 and 12, and one frame short at steps 3
and 6. The
chain's hand-overs are not the same at every step, and no trace has a sweep's
tail frame by frame (the probe traces every tenth frame of a step,
`stream_probe.gd:405-406`). **The spill is certain by the code of the gate;
that it is the fourth frame at steps 1, 2.5 and 4 is the model's reading**,
and the experiment below is what decides it.

**The rule's 50 ms is inside a three-interval tail.** A frame interval on K
is 16.209–17.323 ms between the fifth and the ninety-fifth percentile, 16.895
at the median (trace: `dt_us` of 927 traced frames of the steps, `f ≥ 30`,
under 25 ms). Three intervals are therefore 48.6, 50.7 and 52.0 ms at those
three points. The rule holds a step whose tail "is no longer than 50 ms"
(`research/rd05-new-math/README.md:1161-1169`), and [5.6](../5.6-capacity.md)
records that a tail of three intervals was seen in no run. By each tail's own
frame length today — `calm_ms` over its frames, 16.46–16.78 ms a frame — a
tail of three frames would read 49.38–50.34 ms: **of the thirty tails of the
ladder, fourteen would pass the rule's 50 ms and sixteen would not** (derived;
the script under *Checks run*). **A fix that brings every tail to three
frames makes each of them read about 50 ms, and whether that is "no longer
than 50" is decided by the frame lengths of the run.** So the experiment can
confirm the mechanism and still leave the capacity `n/a`.

## Cost model

K, the ladder of round 4 (`calm_ms`: facts, medians of three runs; the meshes
taken in after `f=300`: trace, medians of three runs; the rest derived).

| Step | Tail, frames | Meshes taken in after f=300 | Last batch, ms | Updates the gate needs at 8 ms | Budget that takes it in one update |
|---|---|---|---|---|---|
| 1 | 3.98 | 80 | 9.12 | 2 | 9.42 |
| 2 | 2.00 | 32 | 3.72 | 1 | 4.02 |
| 2.5 | 4.00 | 80 | 9.12 | 2 | 9.42 |
| 3 | 6.01 | 176 | 18.64 | 3 | 18.94 |
| 4 | 4.01 | 112 | 10.65 | 2 | 10.95 |
| 5 | 5.01 | 256 | 19.76 | 3 | 20.06 |
| 6 | 4.97 | 208 | 14.70 | 2 | 15.00 |
| 8 | 4.95 | 432 | 30.92 | 4 | 31.22 |
| 10 | 4.99 | 368 | 24.88 | 4 | 25.18 |
| 12 | 5.00 | 480 | 30.83 | 4 | 31.13 |

- **A budget of 12 ms.** The last batch of steps 1, 2.5 and 4 fits one update;
  their tails take three frames (49.4–50.3 ms by their frame lengths today,
  see above) from 66.3–66.9. Step 3
  needs two updates at 12 ms and keeps four frames: by the rule's letter the
  capacity goes from `n/a` to 2.5 in the runs whose three-frame tails read at
  most 50.0 ms — by the tails' frame lengths today, step 1 in two runs of
  three and step 2.5 in one. The worst update grows from 9.1–9.5 to about 12.3 ms of
  publication; the longest process time of a second is 9.4–13.1 ms today at
  steps 1–5 (trace: `main_us`, medians of the traced frames), so the worst
  frame is expected at 18–22 ms, under the rule's 25.
- **A budget of 20 ms** takes the last batch of steps 3, 5 and 6 in one update
  too, and puts the worst update at 20.3 ms of publication: a frame of 24 ms
  or more, at the rule's edge. Not proposed; it is where the lever ends.
- **The same lever from the price.** The batch fits 8 ms when the publication
  of an upload falls by 1 − 8000 / batch: 12 % at steps 1 and 2.5, 25 % at
  step 4, 57 % at step 3, 60 % at step 5, 46 % at step 6. Since the collider
  part is 77–81 % of an upload, that is a collider 16, 31, 72, 76 and 57 %
  cheaper (derived; `1 − 8000 / batch` divided by the step's collider share).
  The two notes beside this one work that side:
  [binding-collider-build-on-need](binding-collider-build-on-need.md) removes
  builds, [binding-collider-physics-pump-thread](binding-collider-physics-pump-thread.md)
  moves them.
- **CPU is not removed.** The same uploads are published, in fewer updates.
- **The record has the trade already**, at the arrival and the teleport on one
  CPU: no budget calms them in 166–169 and 133–135 ms with worst frames of
  29–36 ms; 8000 µs in 217 and 166–167 ms with 17.1–17.9 ms; 2000 µs in
  500–518 and 382–399 ms (doc `rust/docs/COAST_BENCH.md:790-795`). "The time
  budget is thus … 1.2–1.3 times slower than no budget, whose frames ran to
  36 ms" (`:802-803`). With no budget one update of the arrival published 200
  meshes and 592 other operations in 39.9 ms, in a frame of 40.6 ms
  (`:768-770`).

## Experiment

**Smallest and decisive: no code.** The ladder of round 4 with the probe's own
flag at `--budget-msec=12` (`rust/demo/tools/stream_probe.gd:196-197`,
`:262`), the base command of the facts with that argument added, three runs:

- **confirms:** at steps 1, 2.5 and 4 `calm_ms` is 49–51 against 66.3–66.9
  today, `over25` is 0 at every step, and `worst_ms` is at most 22; the
  fourth frame at those steps was the gate's;
- **refutes:** `calm_ms` stays at 66–67 at steps 1, 2.5 or 4 in all three runs
  with `over25` = 0 — then the fourth frame is the chain's, and no cheaper
  publication shortens the tail there; or `over25` is above 0 at steps 1–5, or
  `worst_ms` is above 25 — the budget cannot be widened on K without a
  cheaper upload.
- Read beside them: `publish_usec_max` at steps 1–5 (expected 12.0–12.6 ms)
  and `PROBE edit` lines, which should keep `frames=2`.

**The mechanism, frame by frame (an instrument).** Trace every frame from
`f=298` to `f=308` of a step — today a step is traced every tenth frame
(`stream_probe.gd:405-406`) — with `pending`, the growth of `blocks_loaded`
and `meshes_built`, the mesh block count and `time_process_update_responses`.
Confirms: after the last mesh is taken in, a first update publishes about
8 ms and a second publishes the remainder and is the last busy one. Three runs
at 8 ms and at 12 ms settle both the model and the number of the chain's
hand-overs at each step, which the tenth-frame trace cannot.

**Not this note's own, but in its way: the worst updates at steps 8–12.**
The gate cannot make an update of 27–46 ms: it stops at the budget plus one
event. Three readings are possible — one event that costs that long, a stall
of the process, or a bug of the meter — and none is on a line. Two cheap
readings tell them apart: (i) the scope's `cpu.stat` (`nr_throttled`,
`throttled_usec`) read before and after each step and printed on the sweep
line — the runs are a `systemd-run --scope` under `CPUQuota=100%`
(`facts/round-4.md:161-172`); (ii) in `publish_event`
(`lod_terrain.rs:1007-1045`), a line for every event over 2 ms with its LOD,
its vertices, its triangles and its parts. In the four traced long intervals
the worker's own task time of the same ten frames is above the neighbouring
interval's at two of them — 117.2 ms against 75.2 after it (run 1, step 10,
f=20) and 114.4 against 84.9 before and 75.7 after (run 3, step 8, f=30) — and
within the neighbours' spread at the two of step 12 (92.3 against 91.1 and
70.3; 83.2 against 70.8 and 99.1). A whole process slowed for some tens of
milliseconds — the quota of K — would do that; one slow event would not.

**Not run here:** all of the above.

## Correctness

- **Nothing of the engine changes.** The budget is a property the demo and
  the probe already set; the gate is its code of today
  (`publication_gate.rs:116-139`, `:296-311`), and its tests stay as they are
  (`rust/voxel-core/src/terrain/publication_gate.rs:564-1855`).
- **The order of events is the gate's:** the oldest first, the meshes of edits
  ahead of the stream (`publication_gate.rs:1-31`, `:193-253`); a wider budget
  publishes more of them in one update and reorders nothing.
- **What the player sees:** the same meshes, earlier by up to one frame at the
  end of a flight; a worst update 4 ms longer at the steps that hit the budget.
- **The rule's own checks on K:** `over25` = 0 at every step and `worst_ms`
  under 25 in all three runs — the condition (c) of the round for a change to
  the publication (`research/rd05-new-math/README.md:1176-1183`), and the
  four standing phases not longer than the base's by a frame.

## Prior art

- **Upstream at the pinned revision** `44ef4bf1`
  (`rust/voxel-gdext/api/port_status.json:5`), read through `gh api`: the mesh
  results are applied as time-spread tasks of the engine —
  `ApplyMeshUpdateTask::run(TimeSpreadTaskContext &ctx)` calls
  `apply_mesh_update` (`terrain/variable_lod/voxel_lod_terrain.cpp:99-120`) —
  under `VoxelEngine::get_main_thread_time_budget_usec()`
  (`engine/voxel_engine.h:206-207`); and `process_deferred_collision_updates`
  is given that budget (`voxel_lod_terrain.cpp:1233-1234`) with the comment
  that one is always processed before the timeout is checked (`:2366-2368`).
  First always, then the budget: the shape this port's gate has. Upstream
  applies its mesh results through the engine's time-spread tasks
  (`_time_spread_task_runner`, `voxel_engine.h:341`); how that runner spends
  its budget this note did not read. The port's gate sits between the report
  and the scene and is measured on the ladder.
- **The repository's own record:** the budget table of
  `rust/docs/COAST_BENCH.md:788-795` and the text under it (`:797-803`) —
  the trade between the time to calm and the worst frame at the arrival and
  the teleport, which this note reads onto the tail of a flight.
- **Not searched in this note:** a published engine that budgets the
  *publication* of voxel meshes by time and reports the tail it leaves. The
  two searches of the lens that day were of the collider's build and are in
  [binding-collider-physics-pump-thread](binding-collider-physics-pump-thread.md#prior-art).
- **In this directory:** `paging-plan-same-tick.md` and
  `paging-inline-remesh-slice.md` take frames from the chain's end; this note
  takes one from the gate's. Their frames are each below a frame and cannot be
  added in a measure quantized to frames.

## Checks run for this note

Read-only.

```sh
git rev-parse --short HEAD; git branch --show-current     # d85f647 / poc_new_math_formula
# read: rust/voxel-gdext/src/lod_terrain.rs (712-765, 813-1073, 2205-2275, 2770-2960),
#   rust/voxel-gdext/src/terrain.rs (180-480, 495-790, 1300-1480, 5075-5760),
#   rust/voxel-core/src/terrain/publication_gate.rs (whole), rust/demo/tools/stream_probe.gd (whole),
#   rust/voxel-core/src/terrain/voxel_terrain_core.rs (5355-5400, 7215-7247, 7440-7500, 7762-7800, 12075-12160, 15790-15860, 16879-16990),
#   rust/demo/world.gd (140-150), rust/demo/quality.gd, rust/demo/project.godot, rust/docs/COAST_BENCH.md (756-830)
python3 -I   # the recount below, over facts/round-4.md and facts/round-4/*.txt
gh api "repos/godotengine/godot/git/trees/4.8-stable?recursive=1"
gh api "repos/Zylann/godot_voxel/contents/terrain/variable_lod/voxel_lod_terrain.cpp?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
gh api "repos/Zylann/godot_voxel/contents/engine/voxel_engine.h?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
```

The recount, run from the root of the repository as
`python3 -I <file> research/rd05-new-math/facts/round-4.md research/rd05-new-math/facts/round-4`.
It reproduces the two tables above, the frame interval and the four long
intervals.

```python
#!/usr/bin/env python3
import os, re, statistics, sys
facts, folder = sys.argv[1], sys.argv[2]
runs = re.split(r"^### instruments, K, прогон (\d+) — exit 0\s*$", open(facts, encoding="utf-8").read(), flags=re.M)
L = {}
for i in range(1, len(runs), 2):
    for m in re.finditer(r"^PROBE sweep speed=(\S+) (.*)$", runs[i + 1], flags=re.M):
        d = {k: (float(v) if "." in v else int(v)) for k, _, v in (t.partition("=") for t in m.group(2).split()) if k != "profile"}
        L.setdefault(m.group(1), {})[int(runs[i])] = d
def load(r):
    out = []
    for ln in open(os.path.join(folder, f"trace-K-instruments-{r}.txt"), encoding="utf-8"):
        if ln.startswith("TRACE "):
            p = ln.split(); out.append(dict(phase=p[1], **{k: int(v) for k, _, v in (t.partition("=") for t in p[2:])}))
    return out
T = {r: load(r) for r in (1, 2, 3)}
med = lambda s, f: statistics.median(L[s][r][f] for r in (1, 2, 3))
print("step | collider % | array % | rest % | us a upload | publication a flight frame ms | worst update ms | uploads | meshes built")
for s in ["1", "2", "2.5", "3", "4", "5", "6", "8", "10", "12"]:
    pub, col, arr = med(s, "publish_usec_sum"), med(s, "publish_collider_usec_sum"), med(s, "publish_array_usec_sum")
    print(f"{s:>4} | {100*col/pub:5.1f} | {100*arr/pub:5.1f} | {100*(pub-col-arr-med(s,'publish_free_usec_sum'))/pub:4.1f} | {pub/med(s,'render_uploads'):5.0f} | {pub/3e5:4.2f} | {med(s,'publish_usec_max')/1e3:5.2f} | {med(s,'render_uploads'):5.0f} | {med(s,'meshes_built'):5.0f}")
print("step | tail frames | meshes taken in after f=300 | blocks loaded after f=300 | worker ms after f=300 | last batch ms | budget to take it in one update")
for s in ["1", "2", "2.5", "3", "4", "5", "6", "8", "10", "12"]:
    ph = "sweep" + s
    at = lambda r, f: next(d for d in T[r] if d["phase"] == ph and d["f"] == f)
    dm = statistics.median(at(r, 310)["meshed"] - at(r, 300)["meshed"] for r in (1, 2, 3))
    dl = statistics.median(at(r, 310)["loaded"] - at(r, 300)["loaded"] for r in (1, 2, 3))
    dt = statistics.median(at(r, 310)["task_us"] - at(r, 300)["task_us"] for r in (1, 2, 3))
    n = dm * med(s, "render_uploads") / med(s, "meshes_built")
    print(f"{s:>4} | {med(s,'calm_ms')/(50/3):5.2f} | {dm:4.0f} | {dl:4.0f} | {dt/1e3:5.1f} | {n*med(s,'publish_usec_sum')/med(s,'render_uploads')/1e3:5.2f} | {n*med(s,'publish_usec_sum')/med(s,'render_uploads')/1e3 + 0.3:5.2f}")
dt = sorted(d["dt_us"] for r in (1, 2, 3) for d in T[r] if d["phase"].startswith("sweep") and d["f"] >= 30 and d["dt_us"] < 25000)
q = lambda p: dt[int(p * (len(dt) - 1))]
print(f"frame interval us (n={len(dt)}): p05 {q(.05)} median {q(.5)} p95 {q(.95)}; three intervals: {3*q(.05)/1e3:.1f} / {3*q(.5)/1e3:.1f} / {3*q(.95)/1e3:.1f} ms")
for r, ph, f in [(1, "sweep10", 20), (2, "sweep12", 180), (2, "sweep12", 240), (3, "sweep8", 30)]:
    rows = {d["f"]: d for d in T[r] if d["phase"] == ph}; fs = sorted(rows); i = fs.index(f)
    print(f"run {r} {ph} f={f}: dt {rows[f]['dt_us']} publish {rows[f]['publish_us']} collider {rows[f]['collider_us']} array {rows[f]['array_us']} | worker task time in those ten frames {(rows[f]['task_us']-rows[fs[i-1]]['task_us'])/1e3:.1f} ms, in the next ten {(rows[fs[i+1]]['task_us']-rows[f]['task_us'])/1e3:.1f} ms")
```

It gave: the two tables above; `frame interval us (n=927): p05 16209 median
16895 p95 17323; three intervals: 48.6 / 50.7 / 52.0 ms`; and the four long
intervals with their worker times (quoted under *Experiment*).

What a tail of three frames would read by each tail's own frame length, over
the same file:

```python
#!/usr/bin/env python3
import re, sys
runs = re.split(r"^### instruments, K, прогон (\d+) — exit 0\s*$", open(sys.argv[1], encoding="utf-8").read(), flags=re.M)
for i in range(1, len(runs), 2):
    for m in re.finditer(r"^PROBE sweep speed=(\S+) (.*)$", runs[i + 1], flags=re.M):
        d = {k: (float(v) if "." in v else int(v)) for k, _, v in (t.partition("=") for t in m.group(2).split()) if k != "profile"}
        frames, per = round(d["calm_ms"] / (1000 / 60)), d["calm_ms"] / round(d["calm_ms"] / (1000 / 60))
        print(m.group(1), runs[i], d["calm_ms"], frames, round(per, 3), round(3 * per, 2), 3 * per <= 50)
```

It gave thirty lines: `16.46 ≤ per ≤ 16.78` ms a frame, `49.38 ≤ 3 × per ≤
50.34`, and `True` on fourteen of them.

## Not verified

- **That the fourth frame at steps 1, 2.5 and 4 is the gate's spill.** The
  gate's spill is certain by its code; which frame of a sweep's tail it lands
  in is a model that fits four of the ten steps and misses six by one frame.
  No trace has a sweep's tail frame by frame.
- **How many hand-overs the chain has at each step.** Read from the code for
  a block that the last motion frame brings in; not traced for the blocks a
  split activates or retires afterwards.
- **What the worst updates at steps 8–12 are** — 27–46 ms in one update, 95–99
  % of it on the colliders in three of the four traced ones, 24.7 ms on the
  meshes in the fourth. The gate cannot make them; whether it is one event, a
  stall of the quota or the meter is not on any line.
- **The frame's rest on K.** The worst frame at a budget of 12 ms is expected,
  from the monitor's 9.4–13.1 ms, not measured.
- **The uploader's price per LOD.** 319–177 µs is an average over the uploads
  of a step; which LODs carry colliders and what one of each costs is on no
  line.
- **The base of round 4 has no ladder** ([5.6](../5.6-capacity.md#baseline)):
  the tails above are the instruments' runs.
