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
