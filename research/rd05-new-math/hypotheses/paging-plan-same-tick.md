# paging-plan-same-tick — when the pool is idle, the update waits for the planner it just asked and commits in the same frame

Hypothesis note, R&D 5. Lens: paging and memory. Area: paging. Branch
`poc_new_math_formula` at `97a074e5`, written 2026-12-25. Read-only on the
repository: nothing was built or run from it, no `cargo`, no Godot, no
script of the repository. Numbers are the ask's criterion medians and PROBE
lines (**ask**), a committed document at its build (**doc**), read from the
code (**counted**), or arithmetic by `python3 -I` on those (**derived**).
Paths are from the root of the repository; K is the release gate's scope
(`rust/docs/RELEASE_GATE.md:10-17`).

## Claim

When an update sends a new plan to the planner thread and the pool has
nothing queued or running, the owner thread waits for that plan, for at most
W µs, and commits and dispatches it in the same update. Today the plan is
consumed by the next update, so at a viewer's arrival or a teleport the only
thread that loads blocks idles for one whole frame before its first task.

## Derivation

**Today.**

- `next_variable_plan` (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:359-412`):
  when no plan is pending and the committed viewers differ from the new
  ones, it builds a request (`:390`) and, with a planner thread, sends it
  and returns `Ok(None)` (`:393-403`). The result is taken by a later call
  through `Worker::result`, a non-blocking receive (`:146-158`), and checked
  by `plan_still_current` (`:312-357`).
- The call site commits only a returned plan:
  `Ok(Some(plan)) => self.commit_variable_plan(plan), Ok(None) => Ok(())`
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12919-12924`), then
  `dispatch_variable_work` (`:12928`) stages what the commit queued —
  nothing, when no plan was committed.
- The demo and the probe turn the planner thread on
  (`rust/demo/world.gd:142`, `rust/demo/tools/stream_probe.gd:149`); the
  binding's default is off (`rust/voxel-gdext/src/lod_terrain.rs:543`).

So at an arrival: update 0 asks, update 1 commits and stages the loads. The
pool is idle on the whole first frame, 16.67 ms.

**After.** `try_run_variable_transaction` (`:12864-12929`) calls
`next_variable_plan`; if it returned `None` while the planner is pending and
`task_runner.remaining_task_count()` is 0 (`rust/voxel-core/src/tasks/threaded_task_runner.rs:448-452`:
queued, postponed or running), the owner waits on the planner's channel for
up to W and calls `next_variable_plan` again. The second call goes through
`Worker::result` and `plan_still_current` exactly as the next update would
have; a plan the viewer outran takes today's conflict path (`:369-372`,
`:409-411`).

`Worker::wait` already blocks without a bound (`planner.rs:140-144`, used by
`wait_for_pending_tasks`, `voxel_terrain_core.rs:5626-5629`); the change is
a bounded sibling, and the choice of when to use it.

**How long the plan takes.** `variable_lod/enter_burst_tick/3-LOD first
tick` is one `try_process` of a fresh viewer with the planner inline: plan,
commit and dispatch together (ask: 1.4374 — 1.4504 — 1.4645 ms). The bench's
terrain (`rust/voxel-core/benches/variable_lod_bench.rs:20-50`: three
levels, 48 voxels each way) has 3 × (4³ mesh + 6³ data) = 192 + 648 = 840
positions, counted with a port of `compute_lod_clipboxes`
(`rust/voxel-core/src/terrain/lod_clipbox.rs:221-314`, `:316-423`). The
demo's terrain at its opening pose has 448 mesh positions (doc
`rust/docs/COAST_BENCH.md:653-656`, `:696-699`) and 1104 data blocks
(`rust/docs/benchmarks/android-1/README.md:118-119`). If the time is
proportional to positions, plan and commit together are
1.4504 × 1552 / 840 = **2.68 ms** there (derived; an estimate, and the split
between the planner thread and the owner is not measured). The loads are
staged 2.7 ms after the start of the arrival update instead of 16.67 ms:
**14.0 ms earlier**.

**Frames.** Every stage of the arrival follows the loads, so the whole
timeline moves 14.0 ms left. An event that lands in update *j* lands in
*j*−1 unless it was within the last 2.7 ms of its update:
P(one frame less) = 1 − 2.7 / 16.67 = 84 % (derived, on the proportional
estimate; W decides nothing here as long as it covers the planner).

**W.** `W = min(W_max, F − e − R)`: W_max = 4000 µs, *e* what the update has
spent, *R* the reserve for the frame's rest. The owner holds no lock of the
core while it waits: the request was moved into the channel
(`planner.rs:393-399`) and the planner works on its copy.

**What keeps today's shape.** The plan is still made on the planner thread,
so the test that pins that (`plans_on_worker_and_joins_without_publishing_abandoned_work`,
`rust/voxel-core/src/terrain/voxel_terrain_core/tests/threaded_update.rs:116-139`)
stays true when the wait sits in `try_run_variable_transaction`, not inside
`next_variable_plan`.

## Cost model

PROBE on K (ask), `calm_ms` a phase, and the samples a frame by the
convention of `survey/measures.md` (4096 a block, loaded or meshed;
(1104 + 152) × 4096 = 5.14 M over the arrival's frames):

| Phase | `calm_ms` | frames | M samples a frame | one frame less |
|---|---|---|---|---|
| arrival, run 1 | 100.2 | 6.01 | 0.856 | 83.5 ms, 1.026 (+20.0 %) |
| arrival, run 2 | 117.3 | 7.04 | 0.731 | 100.6 ms, 0.852 (+16.6 %) |
| arrival, run 3 | 100.3 | 6.02 | 0.855 | 83.6 ms, 1.025 (+19.9 %) |
| teleport, run 1 | 82.9 | 4.97 | 1.034 | 66.2 ms, 1.295 (+25.2 %) |
| teleport, run 2 | 99.6 | 5.98 | 0.861 | 82.9 ms, 1.034 (+20.1 %) |
| teleport, run 3 | 99.5 | 5.97 | 0.862 | 82.8 ms, 1.035 (+20.1 %) |

- The row is the prediction in 84 % of phases; in the other 16 % `calm_ms`
  does not move and the loads still start 14 ms earlier.
- CPU is not removed: the plan and the commit are the same work, done 14 ms
  sooner. The owner spends up to W in the arrival update and the commit
  (≈1–1.5 ms by the estimate) moves from the second update to the first.
- A flight: one plan per boundary a viewer crosses. The wait is taken only
  when the pool is idle, costs at most W a crossing on the owner, and gains
  one frame of latency for the column that enters — which `calm_ms` of the
  flight does not show, being 0 today.
- On a slow core: no number exists for the planner. If plan and commit take
  there as long as a frame, W ends the wait first and the update is as
  today's, W poorer; the gain is then nothing, not a loss beyond W.

The same in the frame-quantized model of the core's tests (`tick` =
`try_process` then `wait_for_pending_tasks`, `tests/threaded_update.rs:27-30`):
today a fresh viewer gets its first mesh after 4 updates with the planner
thread and 3 without; with the wait, 3 and 3.

`paging-inline-remesh-slice.md` in this directory takes a frame from the
other end of the same arrival; the two do not overlap.

## Experiment

**Change (≈30 lines, the core only).** In `planner.rs`, `Worker::wait_timeout(Duration)
-> bool` beside `wait` (`:140-144`): `recv_timeout`, keep a result that came.
In `try_run_variable_transaction` (`voxel_terrain_core.rs:12919-12924`): keep
the viewer vector, call `next_variable_plan`; on `None` with the planner
pending and `task_runner.remaining_task_count() == 0`, wait W, and on
success call `next_variable_plan` again. A field `inline_plan_wait_usec`
(0 = today) holds W.

1. No Godot, one update. A test in `tests/threaded_update.rs`:
   `a_fresh_viewer_is_planned_in_the_update_it_arrives` — `generated_core()`,
   `set_threaded_update_enabled(true)`, one `try_process(&[viewer()])`, then
   `assert!(core.task_runner.remaining_task_count() > 0)`.
   `cargo test --locked -p voxel-core --release --lib terrain::voxel_terrain_core::tests::threaded_update -- --nocapture`
   - confirms: passes with the field at 4000, fails at 0;
   - refutes: the first update stages nothing with the field at 4000 (the
     planner did not answer in W).
   The module's other tests must stay green unchanged, in particular
   `plans_on_worker_and_joins_without_publishing_abandoned_work` (`:117`).
2. K, the probe (`rust/docs/RELEASE_GATE.md:230-237`, three runs a row).
   - confirms: `PROBE arrival … calm_ms` ≤ 83.5 in every run against today's
     100.2–117.3, and `PROBE teleport … calm_ms` ≤ 83.3 against 82.9–99.6;
     `worst_ms` ≤ 18;
   - refutes: `calm_ms` of the arrival is unchanged in all three runs (the
     timeline's end fell in the last 2.7 ms of its update each time, or the
     pool was not idle at the arrival update), or the arrival's `worst_ms`
     grows past 18.
3. The number the probe does not print and this needs: the update that
   stages the first load. `blocks_loaded` of `get_statistics()` read once an
   update would show it (1 instead of 2).

**Not run here:** all of the above.

## Correctness

- **Bits.** No voxel changes: the plan is the object the next update would
  have committed, made by the same code on the same thread, checked by the
  same `plan_still_current`. A viewer that moved meanwhile is today's
  conflict (`planner.rs:369-372`).
- **Ownership.** The owner waits on an `mpsc` channel and holds nothing of
  the core: the request owns its copies (`planner.rs:8-18`, `:299-309`). The
  planner thread takes immutable inputs (`:1-2`); "No worker holds a core
  lock or can wait on a Godot callback" (`:163-164`).
- **Shutdown, pause, reconfiguration.** `Drop` (`:161-170`) joins the
  thread after closing the channel; `paused_upload_plan` (`:211-229`)
  discards a ready result; a reconfiguration takes today's path
  (`plan_still_current` → `revalidate_for`). A bounded wait delays none of
  them by more than W.
- **Frame.** PROBE `worst_ms` ≤ 18, `over25` = 0 (`rust/docs/RELEASE_GATE.md:256-258`):
  the arrival update gains at most W + the commit, ≈4 ms in the worst case
  on this core.
- **Tests by name to keep green** (the files beside `planner.rs`, under
  `rust/voxel-core/src/terrain/voxel_terrain_core/tests/`; a line is the
  test's `fn`): `plans_on_worker_and_joins_without_publishing_abandoned_work`
  (`threaded_update.rs:117`),
  `pause_retires_a_ready_worker_plan_without_replaying_its_uploads` (`:91`),
  `reconfiguration_invalidates_a_ready_job_and_idle_ticks_do_not_queue_work`
  (`:142`), `acceptance_prepared_before_an_edit_cannot_cancel_its_remesh`
  (`:164`), the tests of `mesh_grid.rs`, which turn the planner thread on
  (`:57`, `:146`, `:196`, `:211`, `:405`); `cargo test --workspace`;
  `scripts/verify.sh --with-tsan` (no new shared state); the smoke driver's
  `reentrancy.tscn`, `runtime_correctness.tscn` and `shutdown_failure.tscn`.

## Prior art

- **Upstream at the pinned revision** `44ef4bf1`
  (`rust/voxel-gdext/api/port_status.json`), read through the GitHub API,
  has two static modes and no choice per update
  (`terrain/variable_lod/voxel_lod_terrain.cpp:1275-1285`): with
  `threaded_update_enabled` the update task goes to the engine pool ("Schedule
  task at the end, so it is less likely to have contention with other logic
  than if it was done at the beginnning of `_process`") and its output is
  applied by a later `process`; without it, `task->run(ctx)` and
  `apply_main_thread_update_tasks()` in the same call. The port keeps both
  (the planner thread of its own, `planner.rs:115-134`) and the one-update
  latency of the first. Waiting for the thread's result only when the
  workers are idle is not in upstream.
- **Terrain LOD systems select inside the frame.** CDLOD: "The first step
  of the rendering process is the quadtree node selection. It is performed
  every time the observer moves, which usually means during every frame.",
  and "the same LOD selection algorithm used for rendering is also used to
  select nodes in range, which are then used to mark data blocks as
  potentially visible and to stream them in or out accordingly." (Filip
  Strugar, *Continuous Distance-Dependent Level of Detail for Rendering
  Heightmaps*, [PDF](https://aggrobird.com/files/cdlod_latest.pdf), pp. 3
  and 10). Geometry clipmaps: "We introduce the geometry clipmap, which
  caches the terrain in a set of nested regular grids centered about the
  viewer", "incrementally refilled as the viewpoint moves" (Losasso and
  Hoppe, *Geometry clipmaps: Terrain rendering using nested regular grids*,
  [abstract](https://hhoppe.com/proj/geomclipmap/)). In both the decision
  that starts streaming is taken in the frame that needs it; none has an
  asynchronous round trip between selection and loading. This is a transfer
  of that property, not a new technique.
- **Inlining on wait** is the same family as the other note of this lens:
  .NET's `TryExecuteTaskInline` — "Inline execution is optional, and the
  request may be rejected by returning false." ([Microsoft Learn](https://learn.microsoft.com/en-us/dotnet/api/system.threading.tasks.taskscheduler.tryexecutetaskinline)).
  Here the owner does not run the planner's code; it waits for it, for a
  bound, when it has nothing else to do.
- **In this repository:** `survey/paging.md`, hot spot 3 and the seed "Apply
  a plan in the tick that requested it when the planner thread has finished
  before the commit" (`survey/measures.md`, Seeds 4); `rust/docs/COAST_BENCH.md:808-815`
  has the four owner phases over 600 frames and no time of the planner.
- **Not found:** a published engine whose LOD planner is asynchronous and is
  waited for on idle.

## Checks run for this note

Read-only.

```sh
git rev-parse HEAD; git branch --show-current            # 97a074e5 / poc_new_math_formula
grep -n "threaded_update" rust/voxel-gdext/src/lod_terrain.rs rust/demo/world.gd rust/demo/tools/stream_probe.gd
# read in full: rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs,
#   rust/voxel-core/benches/variable_lod_bench.rs
# read in part: rust/voxel-core/src/terrain/voxel_terrain_core.rs (12850-13180, 5595-5635, 16790-17180),
#   rust/voxel-core/src/tasks/threaded_task_runner.rs (426-470, 720-1090),
#   rust/voxel-core/src/terrain/lod_clipbox.rs (1-465), the terrain tests' threaded_update.rs
python3 -I   # the port of compute_lod_clipboxes and the tables above
gh api "repos/Zylann/godot_voxel/contents/terrain/variable_lod/voxel_lod_terrain.cpp?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
```

The port reproduced the three first boxes of the opening pose that
`rust/docs/COAST_BENCH.md:653-656` lists (4×4×4, 4×6×6, 4×6×6) and not the
last two (4×6×6 and 4×5×5 against the document's 4×4×6 and 4×2×5), for a
reason not read; it was used only for the bench's terrain, where its 4×4×4
at each level follows from the viewer at the origin.

## Not verified

- The planner's time for the demo's terrain on any machine; 2.7 ms is a
  scaling by positions from the bench's terrain.
- Whether the pool is idle at the arrival update in the demo as it starts
  (the probe's terrain has no task before its viewer).
- What a plan costs on a slow core; only the noise kernels have a ratio
  there (`survey/measures.md`, "What one thread holds in a frame").
- How often in a flight the wait is taken and what it costs the owner; the
  PROBE flight rows would show it in `worst_ms`.

## Screening

Skeptic's screening, 2026-12-25, same branch and HEAD. Read-only on the
repository: nothing built or run from it — no `cargo`, no Godot, no script of
the repository, so the proposed test and the probe were **not run**. Run here:
`Read`, `grep` and `sed` on the files named below; `gh api` for the two
upstream files at the pinned revision (`git cat-file -t 44ef4bf1` in this
repository answers `fatal: Not a valid object name`, so those objects are not
local); `python3 -I` for the counts and the arithmetic quoted; two pages
fetched for the prior art. The ask's PROBE rows and criterion medians are
"ask".

### Objections

1. **The decisive measurement is quantized to frames, and the shift is less
   than a frame.** `calm_ms` is the time of the last tick at which the pool had
   unfinished tasks or the mesh count or `meshes_built` had changed
   (`rust/demo/tools/stream_probe.gd:249-250`, `:259`, `:332`). Ticks are a
   frame apart and a tick runs at `process_frame`, which Godot emits before
   the nodes' `_process` of that frame;
   `get_pending_count` reads unfinished pool tasks only
   (`rust/voxel-gdext/src/engine.rs:273-275` →
   `rust/voxel-core/src/tasks/threaded_task_runner.rs:554-558`), not the
   planner's pending flag. `meshes_built` moves when the owner applies a mesh
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:17786-17818`). So the
   calm drops one frame only if the last mesh completes before the boundary
   one frame earlier than it does today. Where it completes today: 8 of the 9
   recorded arrivals (2 of 3 in the ask, 6 of 6 on `75eb5f78`,
   `rust/docs/RELEASE_GATE.md:244-247`) end in the update that starts at
   83.3 ms, so the last mesh completes in (66.7, 83.3] ms — unless the
   publication budget deferred the tail, which the figures cannot show. The
   teleport: 2 of 3 in (66.7, 83.3], 1 in (50, 66.7]. With a shift of
   13.3–15.9 ms (below) the arrival gains a frame only if that completion is
   at ≤ 80.0–82.6 ms (`python3 -I`): 80–95 % of runs if it is uniform in the
   window, 0–75 % if it sits within 3 ms below 83.3 — which the one run in
   nine that crossed 83.3 suggests. The note's 84 % is the uniform case,
   assumed. So its confirmation rule ("≤ 83.5 in every run") passes a working
   change in anywhere from 0 to 87 % of series (g³, g the per-run share;
   59 % on the note's own 84 %), and its refutation rule ("unchanged in all
   three") is an outcome a working change produces in nearly every series in
   the clustered reading ((1 − g)³).
2. **The gain exists only where a plan costs less than W.** The planner's own
   share of the bench's 1.4504 ms, scaled 1.85–2.35 (objection 7), is 0.8–3.4
   ms on this core, under 4 ms. On a little core the only ratio on record is
   the noise kernels', 5.4–7.4 (`research/rd05-new-math/survey/measures.md:263`),
   and it is for other code; applied, it puts a plan at 6–20 ms: the wait ends
   at W, nothing is gained, and the first frame of an arrival is W longer. K is
   a desktop core under a quota (`rust/docs/RELEASE_GATE.md:10-17`), so the
   experiment tries only the favourable case; the weak device is not tried.
3. **The unit test as specified fails where the gate runs it.** The gate's
   `cargo test --locked --workspace` is a debug build
   (`rust/scripts/verify.sh:115`); the note's command adds `--release`. The
   planner's work that takes ≤ 1.45 ms in release
   (`rust/voxel-core/benches/variable_lod_bench.rs:129-147`; the test's core
   has the same boxes by `compute_lod_clipboxes`) is several times dearer in
   debug — an expectation, no debug build was run here — so at W = 4000 µs the
   plan need not be ready in the first update and `remaining_task_count()` is
   0. That count also leaves out completed tasks
   (`rust/voxel-core/src/tasks/threaded_task_runner.rs:448-452`), so on a
   many-core release host the pool can finish the staged loads before the
   assertion reads it.
4. **The "green by name" list does not exercise the change.** At 0 every
   listed test runs today's code. Above 0,
   `pause_retires_a_ready_worker_plan_without_replaying_its_uploads` changes
   meaning: `assert!(core.planner…pending())` after four ticks
   (`rust/voxel-core/src/terrain/voxel_terrain_core/tests/threaded_update.rs:98`)
   holds only because the plan requested in the fourth tick is left
   unconsumed, and with the wait it is consumed in that tick.
5. **Nothing in the experiment lets the probe turn it on.** The field is 0 by
   default, so the run on K needs a setter in the binding: a `#[func]` in
   `voxel-gdext` and `doc/source/api/class_reference.md` rendered again from
   the dump (`AGENTS.md`). The comparison walks upstream's members, so a
   method upstream lacks does not fail it
   (`rust/voxel-gdext/api/compare_upstream.py:567-591`); the change is still
   not "≈ 30 lines, the core only".
6. **W is not what the claim describes.** `min(W_max, F − e − R)` needs the
   start of the frame, which the core does not know: `start_phase` times the
   update alone (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:13479-13481`).
   The experiment is a constant 4 ms. Every update that publishes meshes
   appends acceptances and asks for a plan (`:12884`, then
   `rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:378-380`), and
   in a flight the viewer's new position alone asks for one each frame
   (`:379`, `rust/voxel-core/src/terrain/clipbox_coordinator.rs:446-449`). So
   the wait is taken at many updates at which the pool is idle — most of all
   on the whole machine — where today the plan runs beside the frame. The
   flight's worst frame is 17.3–17.5 ms against the note's own ≤ 18 (ask).
7. **The price model is the calm written another way; its figure is ± 10 %.**
   "+20 % samples a frame" is (1104 + 152) × 4096 over one frame less; no CPU
   is removed (the note says so). A port of `compute_lod_clipboxes`
   (`rust/voxel-core/src/terrain/lod_clipbox.rs:221-314`, `python3 -I`) gives
   the bench's terrain 192 + 648 = 840 positions, as the note, and `low` at
   the opening pose 64 + 144 + 144 + 100 = 452 mesh and 216 + 384 + 384 + 294
   = 1278 data positions, 1730 against the note's 1552 (it takes 1104 data
   blocks from the A16's record). The planner scales with mesh positions,
   452 / 192 = 2.35 (`rust/voxel-core/src/terrain/clipbox_coordinator.rs:435-440`),
   the commit with all, 1.85–2.06; so plan, commit and dispatch are 2.7–3.4 ms
   and the shift 13.3–14.0 ms. The conclusion stands. The same port gives
   4×6×6 and 4×5×5 for the last two levels of `high` where
   `rust/docs/COAST_BENCH.md:653-656` lists 4×4×6 and 4×2×5, as the note
   says; not resolved. The two "minus one frame" columns of this note and of
   `paging-inline-remesh-slice.md` are each below a frame and cannot be added
   in a measure quantized to frames.
8. **What did not break.** The plan is the object the next update would have
   committed, checked by the same `plan_still_current`
   (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:312-357`); the
   owner holds no core lock and makes no Godot call while it waits (`:163-164`);
   the wait is taken only when no pool task is queued or running, so no task
   can be waiting on the main thread while the main thread waits (`AGENTS.md`,
   "a task can be waiting on the main thread"); the paused and the shutting-down
   paths return before a plan is asked for
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12889-12896`). One case
   the note does not name: a request sent by an earlier update whose result
   was not ready at the top of this one also returns `Ok(None)` with the
   planner pending (`planner.rs:364-366`), so the wait applies there; the
   second call can then meet a moved viewer and take the conflict path, which
   prepares on the owner (`:369-372`, `:409-411`) as it does today — the
   update costs W more than today's, and no more.

### Gain estimate

- **Certain, by the code:** the first load is staged in the update the viewer
  arrives in instead of the next one — `16.67 − P` earlier, with P the
  planner's 0.8–3.4 ms on this core: 13.3–15.9 ms (derived). The tick model of
  the tests gives the first mesh after 3 updates instead of 4, as the note.
- **Time to calm on K:** −16.67 ms or 0 in a run, and no record tells which
  (objection 1); the expected change is between 0 and −16 ms, for the arrival
  (100.2–117.3) and the teleport (82.9–99.6) alike. In the note's unit, +0 to
  +20 % (arrival) and +0 to +25 % (teleport) samples a frame, in the runs that
  drop a frame.
- **The whole machine** (8 threads, arrival 150.4 ms, ask): the pool is idle
  at most updates that ask for a plan, so both the gain and the waits are
  largest there; not in the experiment, not estimated.
- **A slow core:** 0, and W lost at the first update of an arrival.
- **CPU:** the same work, and two thread wake-ups a waited plan.

### Prior art

- **Upstream, read at the pinned revision through `gh api`:** as the note says.
  `terrain/variable_lod/voxel_lod_terrain.cpp:1242-1285` starts a
  `VoxelLodTerrainUpdateTask` only when the previous one is complete, pushes
  it to the engine pool when `_threaded_update_enabled`, and otherwise runs
  it and applies it in the same call; `voxel_lod_terrain.h:431` defaults the
  flag to false. Nothing waits for the task inside the frame. The port keeps
  the one-update latency of the first mode (`planner.rs:359-412`).
- **The nearest published family** is completing scheduled work inside the
  frame once the main thread's other work is done. Unity's job system: "It
  returns immediately if the job is already complete", "Sometime later in the
  frame, wait for the job to complete before accessing the results", "It's
  best practice to call Complete as late as possible in your code"
  ([Unity Manual, Create and run a job](https://docs.unity3d.com/6000.4/Documentation/Manual/job-system-creating-jobs.html)).
  oneTBB: a thread out of work will "steal a task from the top of another
  randomly chosen deque" ([How Task Scheduler Works](https://uxlfoundation.github.io/oneTBB/main/tbb_userguide/How_Task_Scheduler_Works.html)).
  A bounded join taken only when the waiter has nothing else to do is the
  same idea with a time bound; nothing in it is new, and the note says so.
- **CDLOD and geometry clipmaps**, which the note cites, select inside the
  frame; not re-read here.
- **Unreal's World Partition:** the one internals article reached
  ([xbloom](https://xbloom.io/2025/10/24/unreals-world-partition-internals))
  says nothing of threads or of a delay; whether its streaming update is
  asynchronous is **not established**.
- **In the repository:** `survey/prior-art.md` has no row for the tick or the
  planner (its section D is T18–T21); the note's upstream reading is the
  only prior art it records for this place.
- **Verdict on the claim:** "no published engine whose LOD planner is
  asynchronous and is waited for when its workers idle" was not refuted by
  the search and cannot be proven by one. It holds as a negative result; it
  is not a novelty worth claiming.

### Decisive experiment

1. **The core, deterministic and debug-safe.** `generated_core()`,
   `set_threaded_update_enabled(true)`, the field at seconds rather than
   4 ms, one `try_process(&[viewer()])`; assert `core.paired_viewers.len() == 1`
   — published by the commit alone
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:13097-13099`, as
   `tests/threaded_update.rs:126` relies on) — and
   `core.task_runner.undrained_task_count() > 0`
   (`rust/voxel-core/src/tasks/threaded_task_runner.rs:456-460`, which counts
   completed tasks). Fails at 0, passes in debug, in release and on a loaded
   host. A second case at 1 µs asserts today's shape: no paired viewer after
   the first update, the plan consumed by the next — the timeout path, which
   no listed test covers. The other planner tests of `threaded_update.rs`
   should also run with the field large, `pause_retires…` rewritten for it.
2. **K, printing what is not quantized.** For the first ten ticks of the
   arrival and the teleport: the per-tick deltas of `blocks_loaded` and
   `meshes_built` and `VoxelEngine.get_pending_count()` (the probe reads the
   statistics every tick already, `rust/demo/tools/stream_probe.gd:248`).
   - confirms: the pool's count first rises, and loads are first staged, at
     tick 2 instead of 3, in every run; the last mesh one update earlier in
     the runs in which it lands before 66.7 ms; `calm_ms` follows or does not
     (objection 1), and is a report, not the test.
   - refutes: the first rise stays at tick 3 in any run with the field on (the
     planner did not answer in W, or the pool was not idle).
   - the cost, read in the same runs: `worst_ms`, `over18`, and the flight's
     `publish_usec_max` and worst frame against today's 17.3–17.5 ms.
3. **The whole machine** (8 threads), where the pool idles at most updates
   that ask: the most gain and the most waits, both to be seen.
4. **The slow core, emulated:** a test-only delay in `Request::prepare` with
   W = 4 ms (or the A16 runner, `rust/docs/COAST_BENCH.md#android`):
   confirms that the timeout costs one W, stages nothing early and leaves the
   next update as today's.

### Verdict

**Rework.** The mechanism is sound and its correctness held up (objection 8),
and the first load moving a frame earlier is certain by the code. As written
the experiment decides nothing — a frame-quantized criterion that a working
change passes in anywhere from 0 to 87 % of series (1), a test that fails in
the gate's debug build (3), a correctness list that never runs the new path
(4), no way for the probe to enable it (5) — and the benefit is confined to
cores where a plan costs less than W (2).

## Round 4

Written 2026-12-26 on `poc_new_math_formula` at `d85f647`, after the first
half of round 4, by the theorist of the lens *frames to calm*. Read-only on
the repository: nothing was built or run from it — no `cargo`, no Godot, no
script of it. Run here: reading the code at the lines given (the tree at
`d85f647`; the lines the sections above cite have moved since `97a074e5`);
the file of facts [`facts/round-4.md`](../facts/round-4.md) and the three
traces under [`facts/round-4/`](../facts/round-4/) that
[5.6](../5.6-capacity.md) records; `python3 -I` over the traces, the script
at the end of this section; `gh api` for one file of upstream at the pinned
revision; two pages of the web for the prior art. Every number below is **trace** (summed on a trace by that script),
**facts** (a line of the file of facts), **code** (read at the lines given) or
**derived** (arithmetic on those by `python3 -I`).

### The claim, as round 4 leaves it

Unchanged: when an update asks the planner thread for a plan and the pool has
nothing queued or running, the owner waits for that plan, for at most W, and
commits and dispatches it in the same update. What round 4 adds is the frame
on the lines of every phase and of every step of the ladder, and a reading of
what the hop alone can give on the ladder: no step, by the rule's letter.

### What the trace showed

1. **The frame this note predicted is on every trace, one frame exactly.**
   In each of the nine standing phases the pool does nothing for the first
   whole frame, and the first batch of the phase reaches the pool in the
   update right after it (trace). `The idle frame` is the read whose
   `dt_us` is a frame and on which every counter of the pool and of the
   blocks is still 0; `no task` is that interval less the growth of
   `task_us` and `dispatch_us`.

   | Run, phase | Reads within 0.2 ms of f1, `dt_us` | The idle frame, `dt_us` | Pool with no task in it | First read with `queue_max > 0` | From f1 to the read before the posting update |
   |---|---|---|---|---|---|
   | 1, arrival | f2 89, f3 80, f4 28 | f5: 17428 | 17428 µs | f6 | 17.6 ms |
   | 2, arrival | f2 111, f3 22 | f4: 17166 | 17166 µs | f5 | 17.3 ms |
   | 3, arrival | f2 139, f3 22 | f4: 17157 | 17157 µs | f5 | 17.3 ms |
   | 1, teleport | none | f2: 16521 | 16521 µs (parked 16605) | f3 | 16.5 ms |
   | 2, teleport | none | f2: 16077 | 16077 µs (parked 16163) | f3 | 16.1 ms |
   | 3, teleport | none | f2: 15926 | 15926 µs (parked 16016) | f3 | 15.9 ms |
   | 1, step back | none | f2: 16520 | 16520 µs (parked 16588) | f3 | 16.5 ms |
   | 2, step back | none | f2: 16300 | 16300 µs (parked 16393) | f3 | 16.3 ms |
   | 3, step back | none | f2: 15838 | 15838 µs (parked 15933) | f3 | 15.8 ms |

   At the arrival `parked_us` stays 0 on those lines: the pool's wait began
   before the terrain's timers were on, and such a wait is not summed
   (`rust/voxel-core/src/tasks/threaded_task_runner.rs:939-992`).

2. **Where the code is** (code). `next_variable_plan` sends the request and
   returns `Ok(None)`
   (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:393-403`); the
   answer is taken by a later call through `Worker::result`, a `try_recv`
   (`:146-158`); the caller commits only a returned plan
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12962-12966`) and
   dispatches after it (`:12970`); the batch is linked and woken at the very
   end of the commit (`:10615-10621`, after `fence.finish()`). The first
   frames of the process come un-paced — three reads within 0.2 ms, four in
   run 1 — which is Godot's start and was not read.

3. **The two arrivals, 84 and 100 ms, differ in this hop alone** (trace).
   Run 1 has one un-paced read more than runs 2 and 3, so the first update a
   frame after the request is update 5 instead of 4, and the calm read f10
   instead of f8. The base of the round shows the same two values, 83.5,
   100.3 and 100.3 (facts). With the plan in the first update all three runs
   take the same frames. [This reading assumes the request is sent in one of
   the un-paced updates and answered within a frame; the planner's time is on
   no line.]

4. **What else the time to calm holds** (trace; the window is from f1 to the
   calm read, the last read on which `meshed` rose).

   | Phase | Window, ms | Pool in tasks | Pool with no task | Of it, before the posting update | Of it, in the posting interval, before the batch reached the pool | Publication of the updates to the calm |
   |---|---|---|---|---|---|---|
   | arrival | 100.3 / 84.2 / 84.0 | 45.0 / 31.9 / 33.0 | 54.2 / 51.5 / 50.2 | 17.6 / 17.3 / 17.3 | 3.02 / 2.85 / 2.27 | 14.20 / 9.70 / 10.53 |
   | teleport | 83.2 / 83.2 / 82.6 | 31.2 / 30.4 / 30.9 | 51.3 / 52.0 / 51.0 | 16.5 / 16.1 / 15.9 | 5.69 / 5.60 / 5.65 | 16.52 / 16.30 / 16.47 |
   | step back | 66.4 / 65.4 / 65.9 | 4.6 / 4.9 / 4.8 | 61.7 / 60.4 / 61.0 | 16.5 / 16.3 / 15.8 | 13.37 / 12.25 / 12.58 | 5.91 / 5.47 / 5.62 |

   Three idles, then, and no more, in every phase: this note's frame; the
   time the owner spends committing before the pool gets its batch — 2.3–3.0
   ms at the arrival, 5.5–5.7 at the teleport (the only lines of the trace
   with tasks pending at the read and the pool waiting: f3, 486–513 pending),
   12.3–13.4 at the step back — which is less than a frame and judges by no
   rule of the round; and the frames in which the pool has finished and its
   work waits for the owner's next update
   ([paging-inline-remesh-slice](paging-inline-remesh-slice.md#round-4), its
   changed form). `main_us` and `physics_us` are 0 on every line to the calm
   of the arrival and the teleport: the time of the owner is on the lines as
   the publication alone.

### What the hop removed gives, by the lines

**Standing phases** (derived). If the plan is committed in the update that
first sees the viewer — by this note's wait, or by the planner thread being
off — every event of the phase happens one update earlier and nothing else
changes: the waves stay the waves, each publication stays in its own update.
Each phase loses exactly the frame between the last un-paced update and the
posting one: the calm read of today less the last interval before it.

| Phase | `calm_ms` today, runs 1 / 2 / 3 | With the plan in the first update | Frames |
|---|---|---|---|
| arrival | 100.3 / 84.2 / 84.0 | 84.0 / 67.3 / 67.5 | 6 → 5, 5 → 4 |
| teleport | 83.2 / 83.2 / 82.6 | 66.0 / 66.3 / 65.9 | 5 → 4 |
| step back | 66.4 / 65.4 / 65.9 | 50.2 / 48.9 / 49.0 | 4 → 3 |

Medians: arrival 84.2 → 67.3, teleport 83.2 → 66.0, step back 66.4 → 49.0;
against the base of the round (100.3, 82.8, 66.4; facts): −33.0, −16.8 and
−17.4 ms. The third point of the rule asks of a change to the paging *a time
to calm at the arrival and at the teleport under the base's by at least a
frame in both phases*: met by this arithmetic. The condition is that the
planner answers within the frame: its time on K, P, plus the 2.3–3.0 ms of
the arrival's commit stay under 16.7 ms. P is not measured.

**The ladder** (derived on the trace). The tail of a step is the chain of the
last crossing of the viewer: today plan (frame n), commit and post (n+1),
accept the loads and post the meshes (n+2), accept and publish (n+3), calm
read at n+4 — four frames; with the plan in update n, three. Three frames is
the rule's 50 ms itself: the traced three-frame windows of the flight are
49.4–51.1 ms (per run 1 / 2 / 3: minimum 49.7 / 49.5 / 49.4, median 50.5 /
50.2 / 49.9, maximum 51.1 / 51.0 / 50.7), and 50.0 ms or less in 4, 10 and 20
of the 30 windows of each run — 34 of 90. So the tails 4 / 2 / 4 / 6 / 4 / 5 /
5 / 5 / 5 / 5 frames of steps 1 to 12 (facts: 66.3, 33.3, 66.8, 100.2, 66.9,
83.5, 82.3–83.4, 82.4–83.2, 67.1–83.9, 83.1–83.9 ms) become 3 / 1 / 3 / 5 /
3 / 4 / 4 / 4 / 4 / 4: steps 1, 2.5 and 4 hold in the runs where their three
frames sum to 50.0 ms or less (about two of five), step 3 does not (five
frames), steps 5 to 12 do not (four). **By the rule's letter the capacity
does not become a number by this hop alone: n/a as today, or 2 where step 1's
three frames pass.** The wait is taken at most crossings — the pool is idle
51–94 % of the flight (trace, f10 to f300: inside tasks 6.1 % at step 1,
25.2 % at 5, 34.5 % at 8, 48.8 % at 12) — so the hop does go.

The fourth frame of the tails at steps 1, 2.5 and 4 is not a hand-over: by
the estimate of the lens of the main thread the last batch of the crossing is
29–40 uploads, 9.1–10.7 ms of publication, two updates of the 8 ms gate
([binding-publish-budget-tail](binding-publish-budget-tail.md), its cost
model; recomputed here by the recount at the end of this section: 9.12 /
9.12 / 10.65 ms, medians). After the read of `f=300` those steps still load
168 blocks and take in 80–112 meshes (trace), so their tail is plan (n+1),
load (n+2), accept and publish (n+3), the gate's spill (n+4): four frames,
and the two levers each take one. This hop alone leaves three frames, the
rule's coin; the gate at 12 ms alone, a flag of the probe, leaves three as
well; the two together leave two, 33 ms, and they hold. It is worth a step
with the completions' hop removed too: with
[paging-inline-remesh-slice](paging-inline-remesh-slice.md#round-4) in its
changed form the crossing closes in the update that sees it, and the tail is
the gate's updates for the last batch, less one: at most two frames at steps
1–6, which hold by the tail, and three at 8–12. The capacity is then read by
the frames over 25 ms — today 0 at steps 1–5 and 1 / 0 / 0 at step 6
(facts): 5 in every run, 6 in two of three, which is 4096 × 33000 ÷ 300 =
450,560 samples a frame.

**The screen, not `meshes_built`.** The objection the skeptic made to the
sibling note holds of this chain too (code): a mesh that enters is born
invisible (`rust/voxel-gdext/src/terrain.rs:74-78`, `:1403`, `:5518-5519`)
and is shown by the `RenderTopologyChanged` of the plan that accepts it
(`:1439-1471`); an acceptance is asked for through the planner thread like
any plan (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:261-298`,
`:378-390`). The trace agrees: after the calm read of every standing phase one
update still publishes 126–783 µs — two updates after the last meshes were
accepted at the arrival and the teleport (lines f10 of runs 2 and 3 and f12 of
run 1; f8 at the teleport), one at the step back (f6) — and `calm_ms` does not
count it. So the ground shows one to two frames later than the probe's calm.
With the wait on idle the pool is empty after the last acceptance, and that
plan is committed in the accepting update; whether the publication two
updates later is that plan's or a second one's is not read.

### Experiment, as round 4 would run it

**The smallest decisive one changes one line and no Rust.** The port already
has the plan made on the owner: with the planner thread off,
`next_variable_plan` prepares the request itself
(`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:404-411`), which
is upstream's other mode and its default (upstream `voxel_lod_terrain.cpp`,
`44ef4bf1`: with the flag off `task->run(ctx)` and
`apply_main_thread_update_tasks()` in the same `_process`, `:1279-1285`; the
header's default is the screening's word). The probe turns the thread on at
`rust/demo/tools/stream_probe.gd:259`.

1. Change `rust/demo/tools/stream_probe.gd:259` to
   `terrain.set_threaded_update_enabled(false)` (or a flag of the probe that
   does it), build the library, and run K's command of the round
   ([`facts/round-4.md`](../facts/round-4.md#the-flags-the-numbers-were-taken-with),
   `:166-172`) three times with `--trace`.
   - confirms: in the three traces the arrival's first `queue_max > 0` is on
     f2, and f2 of the teleport and of the step back has task time;
     `calm_ms` at the arrival ≤ 68 in every run (today 84.0, 84.2, 100.3), at
     the teleport ≤ 67 (today 82.6–83.2), at the step back ≤ 51 (today
     65.4–66.4); the tails of steps 1, 2.5 and 4 at most three frames (today
     66.3–66.9 ms) and of step 3 at most five (today 100.0–100.2).
   - refutes: the first `queue_max > 0` stays on f4 or later, or a standing
     phase's `calm_ms` is not a frame lower in at least two of three runs
     (the planner took longer than a frame on K, or the pool was not idle).
   - the price, read in the same runs: `worst_ms`, `over18` and `over25` of
     every line — the owner now pays the planner's time at every crossing,
     and the worst updates of steps 8–12 are already 27.3–46.7 ms (facts) —
     and `probe_us`.
   The inline run is the upper bound of the wait-on-idle: it pays P at every
   crossing, the wait only where the pool is idle. If the inline run confirms
   and its price in flight is small, K — headless, its owner idle most of
   every frame — may not need the wait at all; a machine whose owner has no
   slack does.
2. The wait form, if it is wanted: the core test of the screening's
   decisive experiment stands as written there (`paired_viewers.len() == 1`
   and `undrained_task_count() > 0` after one `try_process`, the field at
   seconds), and needs the setter in the binding the screening named.

### Correctness

As the screening's objection 8 left it: the plan is the object the next update
would have committed, made by the same code, checked by the same
`plan_still_current` (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:312-357`);
the owner holds no lock of the core while it waits; the paused and the
shutting-down paths return before a plan is asked for
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12929-12938`). For the
one-line experiment nothing changes in the engine: the planner thread off is
a supported mode, and the tests that pin the threaded one
(`plans_on_worker_and_joins_without_publishing_abandoned_work`, `:117` of
`rust/voxel-core/src/terrain/voxel_terrain_core/tests/threaded_update.rs`)
do not run in the probe. Tests by name to keep green with the wait form: as
in the sections above.

### Prior art, added

- Upstream at `44ef4bf1`, read this time in the file itself through `gh api`
  (`terrain/variable_lod/voxel_lod_terrain.cpp`): `_process` applies the
  finished task's outputs, builds the next `VoxelLodTerrainUpdateTask`, and
  with `threaded_update_enabled` pushes it to the engine pool, where on K's
  one pool thread it would queue behind the loads; with the flag off it runs
  it and applies it in the same call (`:1242-1285`). Nothing waits inside a
  frame; the port keeps both modes and the one-update latency of the first.
- Godot's own pool gives the blocking primitive and no bound:
  `WorkerThreadPool.wait_for_task_completion` — "Pauses the thread that calls
  this method until the task with the ID is completed"
  ([Class reference](https://docs.godotengine.org/en/stable/classes/class_workerthreadpool.html)).
- The rest is as above: CDLOD and geometry clipmaps select inside the frame;
  Unity's job system asks to `Complete` "as late as possible in your code"
  ([Create and run a job](https://docs.unity3d.com/6000.4/Documentation/Manual/job-system-creating-jobs.html)).

### Checks run for this section

Read-only. `git rev-parse --short HEAD` → `d85f647`; the tree clean.

```sh
python3 -I <below> research/rd05-new-math/facts/round-4/trace-K-instruments-{1,2,3}.txt arrival   # and teleport, back
python3 -I   # over the same traces: sums of dt_us to the calm read and of three-frame windows; the pool's share of each step, f10 to f300
gh api "repos/Zylann/godot_voxel/contents/terrain/variable_lod/voxel_lod_terrain.cpp?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
```

```python
#!/usr/bin/env python3
# Recount of a trace of round 4, per frame, to the calm read of a standing phase.
# python3 -I <this> <trace> <phase>
import sys
CUM = ("loaded", "meshed", "task_us", "parked_us", "dispatch_us")
rows = []
for line in open(sys.argv[1], encoding="utf-8"):
    p = line.split()
    if p[:2] == ["TRACE", sys.argv[2]]:
        rows.append({k: int(v) for k, v in (w.split("=") for w in p[3:])} | {"f": int(p[2][2:])})
calm = max(i for i in range(1, len(rows)) if rows[i]["meshed"] != rows[i - 1]["meshed"])
print("f dt_us task parked dispatch no_task pending loaded meshed publish collider array queue_max")
prev = None
for r in rows[:calm + 2]:
    d = {k: 0 if prev is None else r[k] - prev[k] for k in CUM}
    print(r["f"], r["dt_us"], d["task_us"], d["parked_us"], d["dispatch_us"], r["dt_us"] - d["task_us"] - d["dispatch_us"],
          r["pending"], d["loaded"], d["meshed"], r["publish_us"], r["collider_us"], r["array_us"], r["queue_max"])
    prev = r
```

```sh
python3 -I <below> research/rd05-new-math/facts/round-4.md research/rd05-new-math/facts/round-4/trace-K-instruments-{1,2,3}.txt   # the last batch of each step, by the model of binding-publish-budget-tail
```

```python
# Last batch of a step's tail, by the estimate of binding-publish-budget-tail (its cost model):
#   price of an upload = publish_usec_sum / render_uploads        (PROBE sweep line of facts/round-4.md, instruments, K)
#   uploads of the last batch = meshes taken in after f=300       (TRACE sweep<S> f=310 `meshed` - f=300 `meshed`)
#                             x render_uploads / meshes_built
# python3 -I <this> <facts.md> <trace 1> <trace 2> <trace 3>
import sys, re, statistics
STEPS = ("1", "2", "2.5", "3", "4", "5", "6", "8", "10", "12")
L = []
for line in open(sys.argv[1], encoding="utf-8"):
    p = line.split()
    if p[:2] == ["PROBE", "sweep"]:
        d = {k: int(v) for k, v in (w.split("=") for w in p[3:] if re.fullmatch(r"[a-z_0-9]+=\d+", w))}
        L.append((p[2][6:], d))
assert len(L) == 30, len(L)
L = [L[i * 10:(i + 1) * 10] for i in range(3)]
TR = []
for path in sys.argv[2:5]:
    d = {}
    for line in open(path, encoding="utf-8"):
        p = line.split()
        if p[0] == "TRACE" and p[1].startswith("sweep"):
            r = {k: int(v) for k, v in (w.split("=") for w in p[3:])}
            d.setdefault(p[1], {})[int(p[2][2:])] = r
    TR.append(d)
print("step  price_us(run1/2/3)  share  taken>300(r1/r2/r3)  loaded>300  last_batch_ms(r1/r2/r3)  median  upd@8  upd@12")
for j, s in enumerate(STEPS):
    ms, tk, pr, sh, ld = [], [], [], [], []
    for i in range(3):
        (name, d), = [x for x in L[i] if x[0] == s]
        t = TR[i]["sweep" + s]
        taken = t[310]["meshed"] - t[300]["meshed"]
        tk.append(taken); ld.append(t[310]["loaded"] - t[300]["loaded"])
        pr.append(d["publish_usec_sum"] / d["render_uploads"]); sh.append(d["render_uploads"] / d["meshes_built"])
        ms.append(taken * sh[-1] * pr[-1] / 1000.0)
    med = statistics.median(ms)
    print("%4s  %s  %s  %s  %s  %s  %6.2f  %d  %d" % (s, "/".join("%.0f" % x for x in pr), "/".join("%.3f" % x for x in sh),
          "/".join(map(str, tk)), "/".join(map(str, ld)), "/".join("%.2f" % x for x in ms), med,
          int(-(-med // 8)), int(-(-med // 12))))
```

### Not verified

- That the fourth frame of the tails at steps 1, 2.5 and 4 is the gate's
  spill: the last batch's 9.1–10.7 ms is the main thread's lens's estimate
  (its note says the spill is certain by the gate's code and the frame is
  the model's reading); the chain by the code — plan, load, accept and
  publish — is three frames where 168 blocks are loaded after `f=300`, so a
  fourth cause is needed and the gate is the one at hand. The experiment of
  that note decides it.

- The planner's time on K, and that the request is sent in an un-paced
  update: inferred from the cadence (the commit is in the first update after
  the first paced read), read on no line.
- Which hop takes which frame of a ladder's tail: the lines of a sweep are
  every tenth frame; the chain is read from the code and the standing phases.
- What the inline plan costs the owner on K in flight, and whether P stays
  under a frame there.
- The publication that follows the calm read: which plan emits it.
- Nothing was built or run; every number is from the traces of the three runs
  with the instruments, which the rule's first point finds to distort
  ([5.6](../5.6-capacity.md#2-the-instrument-against-the-base--by-the-rule)).
