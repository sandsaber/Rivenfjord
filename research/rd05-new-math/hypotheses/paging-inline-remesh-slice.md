# paging-inline-remesh-slice — a ready mesh task runs on the owner thread inside the frame, not at the end of the pool's queue one frame later

Hypothesis note, R&D 5. Lens: paging and memory (what limits the voxels a
frame holds on a weak machine). Area: paging. Branch `poc_new_math_formula`
at `97a074e5`, written 2026-12-25. Read-only on the repository: nothing was
built or run from it, no `cargo`, no Godot, no script of the repository.
Every number is one of:

- **ask** — the criterion median or the PROBE line the ask gave (K = one CPU
  on two cores, `low`, one pool thread, `--max-fps 60`);
- **stored** — `rust/target/criterion/<id>/new/estimates.json`, written
  2026-12-25 01:33–01:40, read in this session;
- **doc** — a committed document at the build it names;
- **counted** — read from the code at the lines given;
- **derived** — arithmetic on the above by `python3 -I`, the inputs named.

Paths are from the root of the repository. `K` is the release gate's scope
(`rust/docs/RELEASE_GATE.md:10-17`).

## Claim

When an update makes the `MeshBlockTask` of a mesh block whose data became
resident, and the pool cannot run that task before the next frame, the owner
thread runs the task itself inside a time slice the frame leaves, applies its
output at once through the direct-upload path, and the gate publishes it in
the same frame. Today such a task is staged behind every load already queued
and its result is applied by a later update: on a one-thread pool every mesh
of an arrival is built after every load and shows one frame later still.

## Derivation

**What one update does** (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12864-12929`):
drain the runner's completions (`:12877-12879`), normalise them (`:12880`),
apply the admitted prefix (`:12884`), take the planner's plan and commit it
(`:12920-12924`), then `dispatch_variable_work` (`:12928`, body `:13135-13171`):
direct uploads (`:13147`), `send_data_load_requests` (`:13160`), and
`enqueue_ready_mesh_block_tasks` (`:13168`). The binding publishes the
events of that update under the time budget in the same frame
(`rust/voxel-gdext/src/lod_terrain.rs:902-907`).

**Why a mesh waits.** Five facts, counted:

1. A load is one task per data block; the batch of an update is staged
   whole, LOD 0 first (`:15881-15927`, the loop at `:15885`).
2. A block is resident only when its completion is applied (`:17103-17125`,
   the insert of `try_legacy_variable_apply_load_response`).
3. A mesh task is made when the 27 blocks around the mesh block are
   resident: `enqueue_ready_mesh_block_tasks` asks `meshing_data_is_ready`
   for every block still waiting, on every update (`:16847-16850`,
   `:5357-5365`, the one-block halo at `:5380`), and stages the ready ones
   (`:16896-16913`).
4. Inside the runner, tasks of one priority band run in staging order
   (`rust/voxel-core/src/tasks/threaded_task_runner.rs:940-942`, popped at
   `:982-984`), and load and mesh are both band 10
   (`voxel_terrain_core.rs:18500-18510`,
   `rust/voxel-core/src/meshers/mesh_block_task.rs:601-612`). A mesh staged
   in update *t* runs after every load staged in *t* or before.
5. A mesh result is applied by the drain of a later update (`:12877-12885`).

On K the pool has one thread (`rust/docs/RELEASE_GATE.md:323-343`). So the
arrival runs as follows, with *k* the update that applies the last load:

| Update | Owner thread | Pool thread |
|---|---|---|
| 0 | requests the plan (threaded planner) | idle |
| 1 | commits, stages 1104 loads | starts |
| 2 … *k*−1 | applies the loads finished so far; stages the meshes that became ready | loads, FIFO |
| *k* | applies the last loads; stages the last meshes | the meshes |
| *k*+1 | applies the meshes: `meshes_built` moves | idle |

The probe's `calm_ms` ends at the last update in which the pool had a task
or a mesh moved (`rust/demo/tools/stream_probe.gd:247-249`, `:332`), so it
ends at *k*+1. Measured: 6.01, 7.04 and 6.02 updates (ask), so *k* = 5, 6, 5.

**After the change**, in updates 2 … *k* the owner runs the ready mesh
tasks itself and applies them in the same update; the pool runs loads only.
The last mesh is applied in update *k* instead of *k*+1. *k* is set by the
loads, the same work on the same thread; it moves only if the owner's inline
time delays the pool, which on K it can: both draw on one quota of 100 ms
of CPU a period.

**The rule.** For each task `enqueue_ready_mesh_block_tasks` is about to
stage, with *q* = `task_runner.remaining_task_count()` after the loads of
this update are staged (`threaded_task_runner.rs:448-452`: queued, postponed
or running), *n* = pool threads, *t̄* = mean task time of the queue:

- inline iff `((q + 1) · t̄) / n > F − e`, i.e. the pool cannot reach it
  before the next update, **and** the slice still has time;
- else stage it to the pool, as today.

On K *n* = 1 and *q* ≥ 1 through the arrival, so every ready mesh task is
inline.

**The slice.** `S = max(0, F − e − B − R)` where `F` = 16 667 µs, *e* = time
the update has already spent, *B* = the publication budget the gate will
still be allowed (8000 µs in the demo, `rust/demo/world.gd:148`), *R* = a
reserve for the rest of the frame (≥ 1000 µs). A task that does not fit the
slice goes to the pool as today. So the update's own time plus its
publication stay inside the frame by construction.

**How the inline task is applied.** `MeshBlockTask::run_meshing` is `pub`
(`mesh_block_task.rs:464`) and `take_output` (`:454`) gives the
`MeshBlockTaskOutput { upload, dropped, request_tag }`. The terrain already
owns a path for a mesh output produced off the runner:
`try_apply_mesh_output` pushes a `DurableCompletion::DirectMesh` and runs
`legacy_variable_apply_direct_fifo`
(`voxel_terrain_core.rs:17683-17721`, `:15982-16012`), whose
`legacy_variable_apply_mesh_upload` emits the event and queues the
acceptance (`:17728-17834`: currency test `:17741-17751`, `meshes_built`
moved `:17818`, event `:17823-17828`, acceptance `:17829-17831`). The inline
task needs no new data path: it is the
same task, run where the update already is, after the commit and its fence
(`:13121`), where direct uploads are already applied (`:13147`).

**An edit.** A stroke queues its mesh blocks at once (`try_edit_box`
`:4388`, `try_edit_smooth` `:4478`, `try_edit_overlapping_blocks` `:4846`)
but their tasks are made at the end of the next update (`:13168`) and their
results applied by the one after: 2 frames (doc, `rust/docs/RELEASE_GATE.md:299-311`).
Inline, the tasks run in the update that makes them and publish in that
frame: 1 frame.

## Cost model

CPU is moved, not removed. The mesh work of an arrival on K, by the block a
terrain gives a task (`block_task/single/sphere_16_halo` 29.109 µs, ask)
and its part outside the kernel (29.109 − `transvoxel/regular/sphere_16`
25.946 = 3.163 µs, plus ≈0.8 µs for the scan of a uniform 19³ buffer, an
estimate):

- 152 meshes with geometry × 29.109 µs + 240 … 296 empty positions
  (392 … 448 positions: the first three boxes of
  `rust/docs/COAST_BENCH.md:653-656` and the fourth's 39 … 96, `:696-699`)
  × 3.96 µs = **5.38 … 5.60 ms** over the arrival, now on the owner thread;
- the largest single batch, if the last two levels become ready in the
  same update: 86 × 29.109 + 158 × 3.96 = **3.13 ms at most**, inside a
  slice of 16.67 − 3 (apply) − 8 (publication) − 1.5 (reserve) = 4.2 ms;
- K's quota is one CPU: the owner's inline time is taken from the same
  quota as the pool's, so the arrival's total CPU is unchanged; what changes
  is that the mesh tail no longer follows the loads serially and no update
  is spent only on applying it.

What the PROBE line does (the convention of `survey/measures.md`: a sample
is 4096th of a block, loaded or meshed; (1104 + 152) × 4096 = 5.14 M):

| Phase, ask | `calm_ms` | frames | M samples a frame | one frame less |
|---|---|---|---|---|
| arrival, run 1 | 100.2 | 6.01 | 0.856 | 83.5, 1.026 (+20.0 %) |
| arrival, run 2 | 117.3 | 7.04 | 0.731 | 100.6, 0.852 (+16.6 %) |
| arrival, run 3 | 100.3 | 6.02 | 0.855 | 83.6, 1.025 (+19.9 %) |
| teleport, run 1 | 82.9 | 4.97 | 1.034 | 66.2, 1.295 (+25.2 %) |
| teleport, run 2 | 99.6 | 5.98 | 0.861 | 82.9, 1.034 (+20.1 %) |
| teleport, run 3 | 99.5 | 5.97 | 0.862 | 82.8, 1.035 (+20.1 %) |

- **One frame less is the prediction**: the update that only applied the
  meshes disappears. A second frame cannot: the loads end where they end.
- **When it is not had**: the owner's inline work that falls before the
  loads end delays the pool if K's quota makes the two threads share one
  CPU. The arrival's CPU is 43–76 ms in the pool (the bracket below),
  17–34 ms in the owner and ≈3 ms in the planner, 63–113 ms against the
  100 ms a period allows (a model: the pool's part is the unknown), so the
  sharing may or may not happen. The delay is then at most the inline time
  before the loads end, ≈2.5–4 ms, and it costs the frame if it carries the
  loads past the end of update *k*: ≈15–25 % by a uniform prior. On a
  machine whose quota does not bind, the owner's second core takes the
  inline work and the delay is nought.
- `PROBE edit … frames=2 ms=33.0–33.3` → `frames=1`, ≈16.7 ms.
- `publish_usec_sum`, `render_uploads` and `render_ops` of the arrival do
  not change: the same 152 meshes are published.

The same in the frame-quantized model of the core's own tests (`tick` =
`try_process` then `wait_for_pending_tasks`,
`rust/voxel-core/src/terrain/voxel_terrain_core/tests/threaded_update.rs:27-30`):

| Planner | Today | Inline |
|---|---|---|
| thread of its own (the demo, `rust/demo/world.gd:142`) | request; loads; apply + stage; apply = 4 updates to the first mesh | request; loads; apply + mesh inline = 3 |
| inline (the binding's default, `rust/voxel-gdext/src/lod_terrain.rs:543`) | plan + loads; apply + stage; apply = 3 | plan + loads; apply + mesh = 2 |

What this does **not** claim: a sustained flight. Its calm is 0 today (ask),
the pool keeps up, and there `q` is small, so few or no tasks are inline.
Nor does it claim the first visible ground comes sooner: a mesh that enters
is made invisible (`rust/voxel-gdext/src/terrain.rs:4900`) and shown by the
topology update (`:5177`, `:5266`), whose acceptance goes through the planner
and is not read here.

## Experiment

**Step 1, decisive, the core only (≈30 lines).** A field
`inline_mesh_slice_usec` on `VoxelTerrainCore` (0 = today's behaviour). In
`enqueue_ready_mesh_block_tasks` (`voxel_terrain_core.rs:16896-16913`), when
the field is non-zero and `remaining_task_count()` is non-zero: build the
task as today, call `task.run_meshing()`, `task.take_output()`, push
`DurableCompletion::DirectMesh { upload, dropped }` and call
`legacy_variable_apply_direct_fifo()`; otherwise `all_tasks.push` as today.
For the first measurement give the slice the whole frame. The upload the
task built already says whether an edit asked for it (`snapshot_output`,
`mesh_block_task.rs:569-590`); the inline output goes through
`MeshBlockTaskOutput` as written above, not through
`BlockMeshOutput::into_upload`, which passes `false` (`:126-142`) and would
put a stroke's mesh behind the stream's in the gate.

1. Tick count, no Godot. A test in `tests/threaded_update.rs` next to
   `waved_core` (`:335-348`, a generator with a surface, so that its meshes
   are not empty): `a_ready_mesh_is_applied_in_the_update_its_data_landed`,
   which counts the `tick`s to the first `MeshBlockEntered`, for
   `set_threaded_update_enabled` false and true.
   `cargo test --locked -p voxel-core --release --lib terrain::voxel_terrain_core::tests::threaded_update -- --nocapture`
   - confirms: 3 → 2 and 4 → 3 (slice 0 against the whole frame);
   - refutes: the counts do not move, or move by two.
2. K, the probe (`rust/docs/RELEASE_GATE.md:230-237`, three runs a row,
   with and without `--edit`, slice = the whole frame):
   - confirms: `PROBE arrival … calm_ms` ≤ 83.5 where today's is
     100.2–100.3 and ≤ 100.6 where today's is 117.3; `PROBE teleport … calm_ms`
     one frame less in each run; `PROBE edit … frames=1`;
   - refutes: `calm_ms` unchanged in every run (then the tail is not what
     holds the arrival), or `frames=2` for the strokes.

**Step 2, the frame.** The slice from the frame's remaining time and
`remaining_task_count()`. The same three runs on K must keep `worst_ms` ≤ 18
and `over25` = 0 (the gate's rule, `rust/docs/RELEASE_GATE.md:256-258`); a
frame over 18 refutes the slice as written, not the rule.

**Not run here:** both steps. The tick model is read from the code; no
trace says when the pool finishes on K beyond the bracket the calm gives
(loads and mesh tail end inside (66.7, 83.3] ms in runs 1 and 3 and inside
(83.3, 100] in run 2, by the model), nor how much of a load is not the
generator.

## Correctness

- **Bits.** The same `MeshBlockTask`, built from the same key and the same
  `SharedVoxelData`, gives the same `MeshUploadSnapshot` whatever thread
  runs it. Test to add: `inline_and_pooled_arrivals_publish_the_same_meshes`
  — two cores of `waved_core`, slice 0 and slice = the frame, driven to
  calm; for every mesh block `accepted_upload().output()` (positions,
  normals, indices) and `applied_revision` are equal, and the multiset of
  `(position, lod, event variant)` is equal.
- **Currency and order** are kept by the apply that exists: an upload is
  published only for `requested_revision == key.revision &&
  applied_revision != key.revision` (`voxel_terrain_core.rs:17741-17748`),
  the superseded request is cancelled (`:17805-17817`), and an inline task is
  never staged, since its entry left `blocks_pending_update` either way
  (`:16862`).
- **Locks.** The task takes the read locks it takes on the pool
  (`mesh_block_task.rs:909-923`); the owner holds no map write lock after
  `commit_terrain_draft_no_fail` (`:13121`). No new thread and no new shared
  state: `scripts/verify.sh --with-tsan` covers it as it covers two pool
  threads today.
- **Scripts.** In a build with the `script-callbacks` feature a script
  generator or mesher must not be called from inside the terrain's own
  update ("Release all object borrows before calling into a script",
  `AGENTS.md`): the slice stays 0 when the generator, the mesher or the
  stream is a script class.
- **Frame.** PROBE `worst_ms` ≤ 18, `over25` = 0.
- **Tests by name to keep green:** `limited_ticks_keep_fifo_ownership_and_finish_the_same_frontier`
  (`tests/threaded_update.rs:213`),
  `an_upload_an_edit_superseded_takes_no_slot_of_the_upload_budget` (`:257`),
  `acceptance_prepared_before_an_edit_cannot_cancel_its_remesh` (`:164`),
  `plans_on_worker_and_joins_without_publishing_abandoned_work` (`:117`),
  the tests of `variable_lod_edit_first.rs` and `mesh_grid.rs` (beside
  `threaded_update.rs`, under
  `rust/voxel-core/src/terrain/voxel_terrain_core/tests/`; the second turns
  the planner thread on at its lines 57, 146, 196, 211 and 405);
  `cargo test --workspace`; the smoke driver's `runtime_correctness.tscn`
  (remesh, unload, re-entrancy, shutdown).

## Prior art

- **A waiting thread helps.** .NET's task scheduler has the hook:
  `TaskScheduler.TryExecuteTaskInline` — "Determines whether the provided
  Task can be executed synchronously in this call, and if it can, executes
  it." ([Microsoft Learn](https://learn.microsoft.com/en-us/dotnet/api/system.threading.tasks.taskscheduler.tryexecutetaskinline)).
  Stephen Toub: "Wait prefers to execute useful work rather than blocking,
  and it has useful work at its finger tips: the Task being waited on."
  ([.NET Blog](https://devblogs.microsoft.com/dotnet/task-wait-and-inlining/)).
  Here the waiting party is the frame: without it the owner idles until the
  next update while the mesh sits in a queue.
- **The calling thread joins the workers.** oneTBB: `task_arena::execute` —
  "The calling thread joins the task_arena if possible, and executes the
  functor." ([oneAPI Specification](https://oneapi-spec.uxlfoundation.org/specifications/oneapi/latest/elements/onetbb/source/task_scheduler/task_arena/task_arena_cls)).
- **Upstream**, at the pinned revision `44ef4bf1`
  (`rust/voxel-gdext/api/port_status.json`), read through the GitHub API:
  its mesh tasks go to the pool with a distance and LOD priority
  (`meshers/mesh_block_task.cpp:604-610`); it budgets one class of
  main-thread work from the engine's budget,
  `process_deferred_collision_updates(VoxelEngine::get_singleton().get_main_thread_time_budget_usec())`
  (`terrain/variable_lod/voxel_lod_terrain.cpp:1233-1234`); its update
  task is either always threaded or always inline (`:1275-1285`). A mesh
  task moved to the caller inside a frame's slack is not there.
- **In this repository:** the owner thread already generates inside a time
  budget (`refresh_generated_blocks_within_budget`, 3 ms, 8 blocks a slice,
  `voxel_terrain_core.rs:13415-13427`) and the direct-upload path exists for
  tools (`try_apply_mesh_output`, `:17683`). What is new is using both for
  the stream's own mesh tasks, to take a frame out of the pipeline where the
  pool has one thread. `survey/paging.md` names the idea as a seed under
  "Task runner" and "Owner tick outside publication"; none of its numbers
  is a measurement of it.
- **Not found:** a published measurement of main-thread inlining of voxel
  remeshing. A search for Minecraft's section rebuild (`SectionRenderDispatcher`)
  found javadoc of a worker executor and no statement about inlining; it is
  not cited.

## Checks run for this note

Read-only; nothing of the repository was executed.

```sh
git rev-parse HEAD; git branch --show-current          # 97a074e5 / poc_new_math_formula
# from rust/: grep -n "threaded_update" voxel-gdext/src/lod_terrain.rs demo/world.gd demo/tools/stream_probe.gd
# read with the file reader, in part or whole:
#   rust/voxel-core/src/terrain/voxel_terrain_core.rs (12850-13180, 15840-16015, 16790-17180, 17660-17840, 18380-18590, 5290-5440, 5595-5640)
#   rust/voxel-core/src/tasks/threaded_task_runner.rs (426-470, 720-1090)
#   rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs, the terrain tests' threaded_update.rs
#   rust/voxel-core/src/meshers/mesh_block_task.rs (56-300, 355-630, 780-1100)
#   rust/voxel-gdext/src/lod_terrain.rs (896-920, 1008-1020), rust/demo/tools/stream_probe.gd (28-52, 136-152, 236-300, 326-350)
python3 -I   # the tables above, from the ask's medians and PROBE lines
gh api "repos/Zylann/godot_voxel/git/trees/44ef4bf1e9914fed7c02b5577c494ff11342d2d2?recursive=1"
gh api -H "Accept: application/vnd.github.raw" "repos/Zylann/godot_voxel/contents/<path>?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
```

The upstream files were read in a scratch directory outside the repository
and are not part of it.

## Not verified

- Every number of the tick model on K: when inside its update the pool
  finishes the loads, and whether anything else is queued after the last
  mesh (the whole-machine row of the ask calms in 9.02 frames and this note
  does not explain it).
- The cost of the owner-side apply of ≈400 completions in one update
  (*e* in the slice is a guess of 3 ms).
- Whether a mesh published before its root level's mesh is accepted is shown
  sooner or waits for the topology update; the acceptance rule
  (`planner.rs:270-289`) was read, its effect on visibility was not.
- What the slice does on the Galaxy A16, where the main thread's other work
  is 10–12 ms (`rust/docs/benchmarks/android-1/README.md:179-185`): by the
  rule it runs fewer tasks inline and a stroke still fits.

## Screening

Skeptic's review of this note, 2026-12-25, the same branch and head
(`poc_new_math_formula` at `97a074e5`). Read-only on the repository: no
`cargo`, no Godot and no script of it was run. The arithmetic was redone with
`python3 -I` on the ask's numbers and on the criterion estimates stored under
`rust/target/criterion/`; upstream was read with `gh api` at `44ef4bf1`; the
web was searched for the prior art. Paths are from `rust/` unless they start
with `research/`.

### Objections

1. **The rule refuses the one update the gain lives in.** By the note's own
   definition update *k* is the one that applies the last loads. When its
   `dispatch_variable_work` reaches the mesh tasks the pool holds no load
   any more: `remaining_task_count` counts the queued, postponed and running
   tasks and not the finished ones nobody drained
   (`voxel-core/src/tasks/threaded_task_runner.rs:448-469`). So q = 0 there
   unless an unrelated task is queued, and both forms of the rule answer
   *pool*: `remaining_task_count() > 0` in the experiment, `(q + 1)·t̄/n >
   F − e` in the claim. The last wave is staged as today and applied by
   update *k* + 1, and no frame is taken out. The note's «q ≥ 1 through the
   arrival» holds of updates 1 … *k* − 1 only. The same gate refuses a
   stroke at rest, where the pool is empty (`demo/tools/stream_probe.gd:169-173`
   settles before each one), and the proposed tick test: `tick` waits for the
   pool between updates
   (`voxel-core/src/terrain/voxel_terrain_core/tests/threaded_update.rs:27-30`),
   so q = 0 where the test would inline, and «3 → 2, 4 → 3» cannot happen
   under the experiment's own gate. In the first measurement on K a stroke
   at rest is inlined only by accident, when its saves were staged first:
   `dispatch_queued_saves_except` (`voxel-core/src/terrain/voxel_terrain_core.rs:13141`)
   runs before `enqueue_ready_mesh_block_tasks` (`:13168`).
2. **The frame moves in `meshes_built`, not on screen.** A mesh that enters
   is born invisible (`voxel-gdext/src/terrain.rs:4900`, with the default
   activity, `:73-77`, `:1258`) and is shown by the `RenderTopologyChanged`
   of the plan that accepts it (`:1286-1299`; emitted at the commit,
   `voxel-core/src/terrain/voxel_terrain_core.rs:11710`). The plan request
   is built at `:12920`, before `dispatch_variable_work` (`:12928`) reaches
   the inline point (`:13168`): the acceptance of an inline mesh
   (`:17829-17831`) is pushed after the request of its update and can be
   asked for in the next one. Today's pooled tail is applied at `:12884` and
   requested at `:12920` of the same update *k* + 1. So both schemes ask in
   *k* + 1 and commit, and show, in *k* + 2: the arrival, the teleport and
   the step back show their ground in the same frame before and after.
   `calm_ms` counts `meshes_built` and the mesh block count
   (`demo/tools/stream_probe.gd:263-269`, `:249`), so it drops a frame that
   the player does not see drop. The note says it does not claim the first
   visible ground; the + 16.6 … + 25.2 % «samples a frame» is then a change
   in the measure, not in the wait. A stroke on a block that is already
   active is the exception: its upload replaces a visible mesh (`:4955-4957`),
   and there the frame is real.
3. **The cost is that of a sphere, not of the demo.** `block_task/single/sphere_16_halo`
   (29.1 µs) meshes a sphere SDF, whose kernel is 25.94 µs. The terrain of
   the demo is Fjord, whose kernel on a 16³ block is 45.3, 41.4 and 40.9 µs
   at LOD 1, 2 and 3 (`meshers/transvoxel/fjord_lod1..3`,
   `target/criterion/meshers_transvoxel/*/new/estimates.json`, written 01:39
   today; the bench at `voxel-core/benches/meshers_bench.rs:40`, `:83-86`,
   `:194-232`). With the 3.16 µs the task spends outside the kernel a block
   with geometry costs ≈ 44–48 µs, not 29.1: 152 × 46 + 240 … 296 × 3.96 =
   **7.9 … 8.2 ms** on the owner over an arrival, against the note's
   5.38–5.60. By wave (14, 52, 47 and 39 with geometry of 64, 144, 144 and
   40 … 96 positions, `research/rd05-new-math/survey/measures.md:252-253`):
   LOD 0 ≈ 0.84 ms, LOD 1 ≈ 2.72, LOD 2 ≈ 2.35, LOD 3 ≈ 1.8; LOD 2 and LOD 3
   in one update ≈ **4.16 ms**, which is the whole slice of 16.667 − 3 − 8 −
   1.5 = 4.17, where the note has 3.13 inside it. The 14 blocks of LOD 0 also
   build their collision surface in `low`, which no bench times. The medians
   are a hot loop on one thread; the owner's first task of a burst pays cold
   tables and data another core wrote.
4. **The tail update is in no trace, and the data orders the machines the
   other way round.** The model has one pool thread serialise the loads and
   a mesh-only update follow, so a pool of eight threads should calm no later
   than K. The ask's whole-machine row calms in 150.4 ms at the arrival (9.0
   frames) and 116.4 at the teleport, against 100.2 and 82.9–99.6 on K; on
   the build of `docs/COAST_BENCH.md:612-619` eight threads without the scope
   took 84 and 100 against 150 and 133 in the scope. The note lists that row
   as unexplained. The baseline itself flips between six and seven frames
   (100.2, 117.3, 100.3), so three runs a side cannot tell a frame less from
   the flip.
5. **The quota can take the frame back.** On K the owner, the pool and the
   planner draw on one CPU of 100 ms a period. The arrival spends 33 ms of
   generation, by objection 3 ≈ 8 ms of meshing and 10.7 ms of publication,
   with the rest unsplit (`research/rd05-new-math/survey/measures.md:274-279`).
   Once the gate is removed every wave is inline, and the ≈ 5.9 ms of the
   LOD 0 … 2 waves runs before the last load lands; where the quota binds it
   carries the loads that much later, which costs a frame whenever that
   crosses an update: ≈ 5.9 / 16.67 = 35 %. The note's 15–25 % has no
   derivation.
6. **The direct path is not the pooled one.** `legacy_variable_apply_direct_fifo`
   applies with no tag and no physical request
   (`voxel-core/src/terrain/voxel_terrain_core.rs:16004`: `None, false`) and
   outside the count budget, which the pooled prefix keeps (`:16316-16334`,
   `:16446`: `request_tag, true`). `limited_ticks_keep_fifo_ownership_and_finish_the_same_frontier`
   (`tests/threaded_update.rs:213-254`, a budget of 2) is on the note's list
   of tests to keep green, but with the field at 0 it never enters the new
   path, and with inline on by default it fails at `:228`. Nor is
   `try_apply_mesh_output` a tool's path in production: its three callers in
   the binding are in `#[cfg(test)]` modules (`voxel-gdext/src/terrain.rs:2691`
   and `:2767` under `:2420`, `:6113` under `:6067`). The inline would be
   the first production use of the direct FIFO with a payload.
7. **A panic is no longer contained.** On the pool a mesher that panics
   becomes `TaskCompletionStatus::Panicked` under `catch_unwind`
   (`voxel-core/src/tasks/threaded_task_runner.rs:1017-1032`); inline it
   unwinds through `try_process` into the binding, and `voxel_terrain_core.rs`
   has no `catch_unwind` (`grep -n "catch_unwind"` on it: 0 lines). The
   note's Correctness does not mention it.
8. **What AGENTS.md asks of a streaming change is not in the list.** «Run
   [checkpoint recovery], [viewer reentry] and the [quality check] when
   changing publication, streaming or the quality profiles»: none of the
   three is named. The TSan tests cover the inline path only if
   `tsan/tests/concurrent_edit_load_mesh.rs` and `variable_lod_try_process_and_persist.rs`
   turn the field on. The core cannot tell a script generator or mesher, so
   «the slice stays 0 for script classes» needs a mechanism in the binding
   that the note does not name. The rule's inputs do not exist: no statistic
   times a task (`research/rd05-new-math/survey/measures.md:312-314`) and
   `try_process_timed` takes no frame deadline
   (`voxel-core/src/terrain/voxel_terrain_core.rs:13445-13448`), so `t̄` and
   `F − e` have no source.
9. **Where it does not apply.** A pool of several threads never inlines
   under the rule, which is as it should be. On the Galaxy A16 at 60 fps the
   note's own slice is negative, with 10–12 ms of the main thread's other
   work and 8 of publication
   (`research/rd05-new-math/survey/measures.md:297-299`). K is a quota on a
   fast desktop that renders nothing (`docs/RELEASE_GATE.md:10-17`): a frame
   saved there says nothing of a phone or of a weak GPU.

### Gain estimate

- The arithmetic of the note's table reproduces (`python3 -I`: 6.01, 7.04 and
  6.02 frames; + 20.0, + 16.6 and + 19.9 %; + 25.2, + 20.1 and + 20.1 %).
  Its inputs are what is wrong, by objections 1–3.
- **As written.** `calm_ms` of the arrival, the teleport and the step back:
  no change by construction. The first visible ground: no change under
  either form of the rule.
- **Gate removed, inline where the note puts it.** `calm_ms` − 16.7 ms with
  ≈ 0.55–0.65 and + 16.7 ms with ≈ 0.2–0.35 (objection 5), by my estimate
  − 5 … − 8 ms of 100.2 (− 5 … − 8 %) and 0.856 → ≈ 0.90–0.93 M samples a
  frame, not + 20 %. Visible: nothing.
- **A stroke, if a mesh an edit asked for is inlined whenever the slice
  allows.** 33.0–33.3 → 16.7 ms (− 49 %) on a pool of one thread, without
  jitter, for ≈ 2–8 blocks × 45 µs = 0.1–0.4 ms on the owner a stroke (18
  meshes for 8 strokes, `docs/RELEASE_GATE.md:410`). This is the one gain
  that is both real and cheap.

### Prior art

- The claim, «a transfer of a known technique» with «no published measurement
  of main-thread inlining of a voxel remesh», holds; nothing found
  contradicts it. The waiting or calling thread that helps, besides the
  note's .NET and oneTBB: Unity's `JobHandle.Complete`, «The job system
  automatically prioritizes the job and any of its dependencies to run first
  in the queue, then attempts to execute the job on the thread which calls
  the Complete method»
  ([Unity](https://docs.unity.com/en-us/engine/current/script-reference/unity/jobs/jobhandle/complete));
  Unreal's `WaitUntilTaskCompletes`, «Requests that a named thread, which
  must be this thread, run until a task is complete»
  ([Epic](https://dev.epicgames.com/documentation/unreal-engine/API/Runtime/Core/FTaskGraphInterface/WaitUntilTaskCompletes)).
- In voxel engines the published practice runs the other way: jeromem.dev,
  «From Brush Stroke to Mesh — Real-Time Voxel Terrain Editing in C», meshes
  on workers, installs a result «only if the revision is still current»,
  tells its reader to «deliberately show the one-frame latency» and names
  «brush-to-visible-mesh latency» as the thing to measure
  ([jeromem.dev](https://jeromem.dev/Notes/From+Brush+Stroke+to+Mesh+-+Real-Time+Voxel+Terrain+Editing+in+C)).
  A thread on r/VoxelGameDev describes an immediate remesh as the exception
  «where a block must update immediately» (a snippet of the search; the page
  was not opened).
- Upstream at `44ef4bf1`, read again with `gh api`:
  `process_deferred_collision_updates(… get_main_thread_time_budget_usec())`
  (`terrain/variable_lod/voxel_lod_terrain.cpp:1233-1234`), the update task
  pushed to the pool or run inline (`:1275-1285`), the mesh task to the pool
  with the distance and level priority (`meshers/mesh_block_task.cpp:604-610`).
  The note's reading is right.
- `research/rd05-new-math/survey/prior-art.md`, § D (T18–T21), has no entry
  on inlining on the main thread; there is nothing to reconcile.

### Decisive experiment

0. **Trace before changing anything.** A throwaway copy of
   `demo/tools/stream_probe.gd` outside the repository, printing for each
   update `VoxelEngine.get_pending_count()`, the differences of
   `blocks_loaded` and `meshes_built`, the count of visible mesh instances
   and `time_process_update_responses`; one run on K
   (`docs/RELEASE_GATE.md:230-237`). The premise holds only if the last busy
   update starts with no task pending and moves `meshes_built` and no
   `blocks_loaded`. The same line tells in which update the first block
   turns visible; by objection 2 that is two updates after the tail is
   applied, today and inline alike. If the tail is not mesh-only, or the
   pool still holds loads there, drop the arrival half.
1. **The stroke alone.** Inline only the meshes that `edit_is_requested()`
   asks for (`voxel-core/src/terrain/voxel_terrain_core.rs:16909`), with no
   gate on the queue, inside the count budget and under `catch_unwind`. The
   tick test with that field on, and on K at least three A/B pairs
   interleaved, 30 strokes a side. Confirmed if every `PROBE edit` line reads
   `frames=1`, at rest and in flight, with `worst_ms` ≤ 18 and `over25` = 0.
2. **The arrival, only if 0 held and the inline sits before
   `next_variable_plan`** (`:12920`), so that its acceptances join the
   request of their update. At least six A/B runs interleaved, judged on the
   update counts (`Engine.get_process_frames()`) to `calm` and to the first
   visible block, not on milliseconds.

### Verdict

**Rework.** The observation is right, that the owner idles a frame while a
mesh it could build waits in the queue, and the stroke is worth having. As
written the rule keeps that frame (1), the frame it takes out of `calm_ms`
is not one the player sees (2), and its cost is a sphere's (3). Keep the
stroke and drop the gate; keep the arrival only with the inline before the
plan request, and only after the trace.

### Checks of this screening

```sh
git branch --show-current; git rev-parse HEAD   # poc_new_math_formula / 97a074e5
python3 -I   # the cost by wave with both kernels; the frames and the samples a frame
grep -rn "try_apply_mesh_output" --include="*.rs" .   # 3 in the core, 3 in the binding's tests
gh api -H "Accept: application/vnd.github.raw" "repos/Zylann/godot_voxel/contents/<path>?ref=44ef4bf1e9914fed7c02b5577c494ff11342d2d2"
# fetched: Unity JobHandle.Complete, Unreal WaitUntilTaskCompletes, jeromem.dev
```

Not run: `cargo`, Godot and the scripts of the repository; no trace of an
arrival on K exists. `android-1/README.md` was not opened; its figure is
quoted from `survey/measures.md`. The r/VoxelGameDev page was not opened.

## Round 4

Written 2026-12-26 on `poc_new_math_formula` at `d85f647`, after the first
half of round 4, by the theorist of the lens *frames to calm*. Read-only on
the repository: nothing was built or run from it — no `cargo`, no Godot, no
script of it. Run here: reading the code at the lines given (the tree at
`d85f647`; the lines the sections above cite have moved since `97a074e5`);
the file of facts [`facts/round-4.md`](../facts/round-4.md) and the three
traces under [`facts/round-4/`](../facts/round-4/) that
[5.6](../5.6-capacity.md) records; `python3 -I` over the traces (the script
is at the end of the Round 4 section of
[paging-plan-same-tick](paging-plan-same-tick.md#round-4)); `gh api` for one
file of upstream at the pinned revision; two pages of the web. Every number
below is **trace** (summed on a trace by that script), **facts** (a line of
the file of facts), **code** (read at the lines given) or **derived**
(arithmetic on those).

### The trace the screening asked for first

Step 0 of the screening's decisive experiment: *«The premise holds only if
the last busy update starts with no task pending and moves `meshes_built` and
no `blocks_loaded`.»* The traces of round 4 are that trace, and the premise
holds in all nine standing phases (trace). The last busy update is the one
before the calm read.

| Run, phase | Last busy update | Starts with | Moves | Publishes |
|---|---|---|---|---|
| 1, arrival | update 9 | `pending` 0; `task_us` final since f9 | `meshes_built` +79, `blocks_loaded` +0 | 6253 µs (5576 arrays) |
| 2, arrival | update 7 | `pending` 0; `task_us` final since f7 | +272, +0 | 3937 µs (3523 arrays) |
| 3, arrival | update 7 | `pending` 0; `task_us` final since f7 | +254, +0 | 4474 µs (3962 arrays) |
| 1 / 2 / 3, teleport | update 5 | `pending` 0; `task_us` final since f5 | +192 / +187 / +192, +0 | 7468 / 7406 / 7480 µs (3682 / 3703 / 3729 arrays) |
| 1 / 2 / 3, step back | update 4 | `pending` 0; `task_us` final since f4 | +32, +0 | 5365 / 4924 / 5070 µs (4659 / 4415 / 4517 colliders) |

The screening's second reading holds too: a publication follows the calm
read — 126–783 µs, two updates after the last acceptance at the arrival and
the teleport, one at the step back — and `calm_ms` does not count it.

### The claim, as changed: the owner waits for the last wave, it does not run it

When an update has applied loads and posted the meshes they made ready, or
committed a plan and posted its loads, and the pool's remaining work is short
enough to end inside the update's time budget, the owner waits for the pool —
for a bound — and applies what came through the same `try_process_timed`
path and publishes it under the same gate, in the same frame; and again,
while the bound lasts and something keeps coming. No task runs on the owner.
The pooled path applies, the direct path is not used, and a mesher still
runs on the pool under the runner's `catch_unwind`.

Why the form changed: objections 1, 6 and 7 of the screening are objections
to the running. (1) The gate could refuse update *k* because the pool holds
no load there: here the condition is the pool's unfinished work itself, and
at the point of the wait it holds the wave just posted. (6) The direct path
is not the pooled one: nothing goes through it. (7) A panic is no longer
contained: no task code runs on the owner. Objections 2, 5, 8 and 9 stand
and are kept below.

### Where the frames are, on the lines

In every standing phase the pool finishes its last wave 1.3–6.8 ms into an
interval and then has no task for the rest of it; the update at the end of
that interval applies and publishes the wave in 3.9–7.5 ms; the read after
it is the calm (trace).

| Run, phase, interval | Pool in tasks | Pool with no task | What the owner's update of that interval did |
|---|---|---|---|
| 2, arrival, f6→f7 | 5866 µs | 11168 µs | accepted 583 loads and 160 meshes, published 5762 µs, posted 272 meshes |
| 3, arrival, f6→f7 | 6787 | 10263 | accepted 542 loads and 178 meshes, published 6058, posted 254 |
| 2, arrival, f7→f8 | 0 | 16898 | accepted 272 meshes, published 3937 — the calm |
| 3, arrival, f7→f8 | 0 | 16569 | accepted 254, published 4474 — the calm |
| 1, arrival, f8→f9 | 3488 | 13529 | accepted 102 loads and 353 meshes, published 7945, posted 79 |
| 1, arrival, f9→f10 | 0 | 16297 | accepted 79, published 6253 — the calm |
| 1 / 2 / 3, teleport, f4→f5 | 6835 / 5823 / 6034 | 9695 / 11286 / 11097 | accepted 498 / 483 / 510 loads and 64 / 69 / 64 meshes, published 8563 / 8411 / 8511 |
| 1 / 2 / 3, teleport, f5→f6 | 0 | 17162 / 16865 / 16724 | accepted 192 / 187 / 192, published 7468 / 7406 / 7480 — the calm |
| 1 / 2 / 3, step back, f3→f4 | 1653 / 1387 / 1277 | 15566 / 15350 / 15605 | accepted 72 loads, posted 32 meshes |
| 1 / 2 / 3, step back, f4→f5 | 0 | 16244 / 16463 / 16964 | accepted 32, published 5365 / 4924 / 5070 — the calm |

The last wave, then, costs the frame it is published in on top of the frame
it is built in: one frame of the time to calm in every standing phase. The
code (code): a completion stays in the runner's queue until the owner drains it
(`rust/voxel-core/src/tasks/threaded_task_runner.rs:1461-1465`,
`:487-498`), which happens at the start of the next update
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12918-12926`); the
meshes are posted by the update that accepted the loads
(`:16879-16970`; readiness is every block of the halo resident,
`:5362-5370`); the publication is the binding's
(`rust/voxel-gdext/src/lod_terrain.rs:903-907`, the gate
`rust/voxel-core/src/terrain/publication_gate.rs:116-118`, `:299-310`). The
pool, meanwhile, is parked on its semaphore
(`rust/voxel-core/src/tasks/threaded_task_runner.rs:1129-1130`).

### After the change

In `advance` (`rust/voxel-gdext/src/lod_terrain.rs:855-921`) the update
becomes a loop: `try_process_timed`, `take_reported`, `publish_waiting`,
`apply_due_colliders`, as today, once; then, while a field of the terrain —
`tail_wait_usec`, 0 as today — leaves time and the pool has unfinished tasks,
wait for the pool's next completion until `start + tail_wait_usec`, and on a
completion run the same four steps again. Each pass is a whole
`try_process_timed`: it drains the runner's completions and applies their
prefix — a load becomes resident, a mesh becomes its block's upload and an
event for the binding, which uploads its arrays and collider
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12918-12926`, `:16353`;
`rust/voxel-gdext/src/lod_terrain.rs:903-907`) — then asks the planner for a
plan, the showing of the accepted meshes included
(`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:253-310`), and
dispatches (`voxel_terrain_core.rs:12906-12971`). So a mesh built by the
wave is uploaded in the second pass, and asked for in it: the order the
screening asked for in objection 2. With the planner thread on that plan is
committed an update later at the earliest; with the plan's hop removed
([paging-plan-same-tick](paging-plan-same-tick.md#round-4)) it is committed
in the pass, and the wave is shown in the update that posted it. New in the
core: `wait_pool_completed_until(deadline) -> bool` on the runner — the
condvar the worker signals at each completion
(`rust/voxel-core/src/tasks/threaded_task_runner.rs:1475`), with
`wait_timeout`; unbounded waits exist (`:1017-1027`,
`voxel_terrain_core.rs:5664-5672`), a bounded one does not. The wait is taken
only when the pool's remaining work is estimated to end inside the bound —
unfinished tasks times the mean task time of the statistics
(`task_us ÷ (blocks_loaded + meshes_built)`) — so a long wave, the arrival's
1104 loads, is not waited for.

### Arithmetic on K

All derived on the traces and the facts. F is the wait's bound, a deadline
at `start + F` of the update: 14 ms on K, at rest and in flight alike, by
the arithmetic under *What it costs*.

1. **Step back: one frame.** Update 3 accepts 72 loads and posts 32 meshes;
   the pool builds them in 1277–1653 µs, beside the owner's publication of
   543–555 µs. With the wait the second pass drains them and publishes them
   in update 3 for 4924–5365 µs; the update is about 7 ms; the calm read is
   f4, 50.2 / 48.9 / 49.0 ms, instead of f5, 66.4 / 65.4 / 65.9.
2. **Arrival: one frame in every run.** Runs 2 and 3, update 6: accepts the
   last 542–583 loads and 160–178 meshes and publishes 5762–6058 µs while the
   pool builds the 254–272 meshes it posts (5866–6787 µs) — both end at about
   8 ms; the second pass drains and publishes them for 3937–4474 µs, the
   update is 12–13 ms, and the calm read is f7, 67.3 / 67.5 ms, instead of
   f8, 84.2 / 84.0. Run 1, update 8: 102 loads and 353 meshes (7945 µs
   published), 79 posted (3488 µs on the pool, done before the publication
   is); the second pass publishes 6253 µs; the update is 16.5 ms, the frame
   at most about 17.5; the calm read is f9, 84.0 ms, instead of f10, 100.3.
   `over18` is not expected to move, `over25` nothing. The earlier updates
   wait for nothing: 1104 loads are 23–32 ms, the remainder at update 5 of
   runs 2 and 3 is 12–16 ms, past the deadline. Medians: 84.2 → 67.3.
3. **Teleport: one frame in every run.** Update 4 accepts 498–510 loads and
   64–69 meshes, posts 187–192 meshes (5823–6835 µs on the pool) and
   publishes 8411–8563 µs — the gate's budget — while the pool builds, done
   before the publication is; at about 10.5 ms the second pass drains and
   publishes them for 7406–7480 µs. The update is 18.3–18.6 ms, the frame
   about 19: `over18` gains one, `over25` nothing. The calm read is f5,
   66.0 / 66.3 / 65.9 ms, instead of f6, 83.2 / 83.2 / 82.6. The loads that
   update 2 posts (792; 10.1 and 14.1–14.7 ms of tasks in the two intervals
   after they are posted; trace) are not waited for. The screen: the prefix of the
   second pass uploads the wave, and its acceptance is a plan, asked for
   through the planner in that pass
   (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:378-390`,
   `:393-403`) and committed an update later at the earliest. Today the last
   wave is shown two updates after the calm read (the commit of the batch
   before, then the wave's request, then its commit — one plan to an
   update); with the wait the second pass either commits that batch's plan
   or finds the planner busy, so the wave is shown one or two updates
   earlier at the arrival and the step back, none or one at the teleport —
   never later.
4. **The ladder, this change alone.** The chain of a crossing with the
   planner thread as today: request (n), then one update that commits, posts,
   waits, accepts the loads, posts the meshes, waits again, accepts and
   publishes (n+1). What remains of the tail is the gate's: the last batch
   of the crossing takes as many updates as its publication needs at 8 ms. By
   the estimate of the lens of the main thread — the step's publication per
   upload times the uploads of the meshes taken in after f=300
   ([binding-publish-budget-tail](binding-publish-budget-tail.md), its cost
   model) — that batch is 9.12 ms at steps 1 and 2.5, 10.65 at 4, 18.64 at
   3, 19.76 at 5, 14.70 at 6, 24.9–30.9 at 8–12: two updates at 8 ms for the
   first three, three for 3 and 5, two for 6, four for 8–12. The tail is
   then those updates, where the chain closes inside the deadline: **two
   frames at steps 1, 2, 2.5 and 4 — 33 ms, they hold (the pool's time after
   `f=300` is 5.3–9.8 ms, inside it); three at 3 and 5, the rule's coin (a
   three-frame window on the traced flights is 49.4–51.1 ms, 50.0 or less in
   34 of 90); two or three at 6 (two updates of the gate, but 12.5–17.1 ms
   of pool time, at the deadline's edge); four at 8–12 (19.0–35.8 ms of pool
   time, mostly past it).** The capacity becomes a number where today's is
   n/a: 4 or 5–6 where step 3's three frames pass — 4096 × 21996 ÷ 300 =
   300,319 samples a frame at step 4, 377,324 at 5, 450,560 at 6 — and 2
   where they do not. The frames over 25 ms are not touched: 0 at steps 1–5
   today.
5. **With the plan's hop removed too**
   ([paging-plan-same-tick](paging-plan-same-tick.md#round-4)): the crossing
   closes in the update that sees it; the tail is the gate's updates for the
   last batch, less one: one frame or none at steps 1, 2, 2.5 and 4, one or
   two at 5 and 6 (the deadline), two at 3, three at 8–12. Steps 1–6 hold in
   every run by the tail; step 6's `over25` is 1 / 0 / 0 today (facts): the
   capacity reads 5 in every run and 6 as the median — 450,560 samples a
   frame at step 6. At 8–12 the tail is three frames, the coin again, and the
   frames over 25 ms besides. The standing phases, calm read two updates
   earlier: arrival 84.2 → 50.2 (three frames less than the base's 100.3),
   teleport 83.2 → 49.1 (49.4 / 49.1 / 48.6), step back 66.4 → 32–33.

### What it costs

The update grows by the second pass — its publication, 3.9–7.5 ms at the
standing phases — more than by the wave, which the pool builds beside the
first pass's publication: the waited updates of items 1–3 are 7, 12–13, 16.5
and 18.3–18.6 ms. In flight every crossing's update would wait its
crossing — the pool's 1.0–3.8 ms a frame at steps 1–4, 5.7–8.2 at 8–12 — so
the owner would spend that and its own publication (5–6 ms a frame at 8–12,
facts) in one frame: 11–14 ms and more, frames of 17–20 ms, and worse
wherever the quota freezes the process
([paging-k-quota-freeze-frames](paging-k-quota-freeze-frames.md)). The
experiment reads `over18` and `over25` at every step for that; if they grow
at 8–12, the wait needs a smaller bound in flight than at rest. The bound
has an arithmetic of its own: a waited update is at most F, then a pass of
about a millisecond, the gate's 8 ms and its one event past the budget (1.86
ms; `rust/docs/RELEASE_GATE.md:45`) — 28.9 ms at F = 18, over the rule's
25; 24.86 at F = 14 (derived: 14 + 1 + 8 + 1.86). So F is 14 on K, at rest
as in flight: at rest the wave ends beside the first pass's publication, the
waited updates of items 1–3 are 7–18.6 ms, and nothing more is asked of the
bound. Where the
frame leaves the terrain no slack — a phone at 60 fps with 10–12 ms of other
work on the owner, the screening's objection 9 — the bound is 0, the update
is today's, and nothing is gained. The quota can give back what the wait
takes (objection 5): the same CPU is spent, sooner.

### Experiment

1. **The core, no Godot.** A test in
   `rust/voxel-core/src/terrain/voxel_terrain_core/tests/threaded_update.rs`,
   `the_last_wave_is_applied_in_the_update_that_posted_it`: the planner
   thread off; `try_process(&[viewer()])`;
   `wait_pool_completed_until(a second ahead)`; `try_process(&[])`; the wait
   again; `try_process(&[])`; then `stats().meshes_built` equals what the
   module's convergence gives (`wait_for_pending_tasks` and `try_process`
   until `pending_task_count() == 0`). Without the two waits the same three
   `try_process` leave it short. A clock is not asserted on: the deadline is
   a second, so it holds in the gate's debug build.
   `cargo test --locked -p voxel-core --lib terrain::voxel_terrain_core::tests::threaded_update -- --nocapture`
   - confirms: passes with the waits; the same three calls without them
     leave `meshes_built` short;
   - refutes: with the waits the third pass still leaves meshes unbuilt —
     the second pass posted none.
2. **K, the prototype behind its flag.** `tail_wait_usec` on the binding (a
   setter, and the class reference rendered again), `--tail=<usec>` on the
   probe; the library built; K's command of the round
   ([`facts/round-4.md`](../facts/round-4.md#the-flags-the-numbers-were-taken-with),
   `:166-172`) three times with `--tail=14000 --trace` — the flight's bound,
   14 ms, since the ladder is in the same runs; at rest the wait ends with
   the wave, at most 6.8 ms after it was posted and 12.3 ms after the start
   of its update (derived: the teleport's commit 5.5 + 6.8), so the smaller
   bound takes nothing from the standing phases.
   - confirms: at the step back `calm_ms` ≤ 51 in every run (today 65.4–66.4)
     and on the trace the last rise of `meshed` is on the read right after
     the last rise of `task_us`; at the arrival ≤ 68 in every run (today
     84.0–100.3); at the teleport ≤ 67 in every run (today 82.6–83.2); the
     tails of steps 1, 2, 2.5 and 4 ≤ 34 ms and of step 3 ≤ 51 (today
     33.3–100.2; item 4 above says why step 3 keeps three frames);
   - refutes: the step back's calm read stays two reads after the last task,
     or the arrival's or the teleport's is a frame lower in fewer than two
     of three runs;
   - the price, read in the same runs: `worst_ms`, `over18`, `over25` of
     every line and every step.
3. **Both hops.** The same with `rust/demo/tools/stream_probe.gd:259` set to
   `false` (the other note's one-line experiment): arrival ≤ 51, teleport
   ≤ 50, step back ≤ 35, tails of steps 1–4 ≤ 34 ms, and the capacity a
   number from 5.

### Correctness

- **Bits and order.** Every pass is today's `try_process_timed`: the same
  commits on the owner, through the same prepared transactions and fences;
  events keep their FIFO; the gate sees each pass's events as a batch of its
  own, so the budget's semantics are unchanged. No voxel changes; the meshes
  are the pool's.
- **The wait.** It holds no lock of the core; the condvar wait releases the
  runner's state mutex (`rust/voxel-core/src/tasks/threaded_task_runner.rs:1054-1058`);
  it ends at the deadline whatever the pool does, so a task waiting on the
  main thread (`AGENTS.md`, *a task can be waiting on the main thread*) costs
  the owner at most the bound. A paused or shutting-down terrain returns
  before any of it (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:13566-13599`).
- **The instrument.** `try_process_timed` resets the update's timings and the
  queue peak on every call (`:13491-13499`): with passes in one update the
  binding must add the passes' timings, or `publish_us` and `queue_max` on a
  line stop meaning the update.
- **Tests by name to keep green** (`rust/voxel-core/src/terrain/voxel_terrain_core/tests/threaded_update.rs`
  and the module of the gate): `plans_on_worker_and_joins_without_publishing_abandoned_work`,
  `pause_retires_a_ready_worker_plan_without_replaying_its_uploads`,
  `reconfiguration_invalidates_a_ready_job_and_idle_ticks_do_not_queue_work`,
  `limited_ticks_keep_fifo_ownership_and_finish_the_same_frontier`,
  `follow_up_tasks_are_enqueued_when_completed_tasks_are_drained`
  (`rust/voxel-core/src/tasks/threaded_task_runner.rs`),
  `a_batch_goes_on_while_the_budget_lasts`, `what_the_budget_leaves_waits_and_comes_first`
  (`rust/voxel-core/src/terrain/publication_gate.rs`); `cargo test --workspace`;
  `scripts/verify.sh --with-tsan` — a second waiter on the runner's condvar;
  the smoke driver's `runtime_correctness.tscn`, `reentrancy.tscn` and
  `shutdown_failure.tscn` with the flag on; and what `AGENTS.md` asks of a
  change to publication or streaming: `checkpoint_check.gd`,
  `coverage_check.gd`, `quality_check.gd`.

### Prior art, added

- Waiting on a pool inside the frame is the engines' own primitive: Godot's
  `WorkerThreadPool.wait_for_task_completion` — "Pauses the thread that calls
  this method until the task with the ID is completed"
  ([Class reference](https://docs.godotengine.org/en/stable/classes/class_workerthreadpool.html));
  Unity's job system — "It's best practice to call Complete as late as
  possible in your code"
  ([Create and run a job](https://docs.unity3d.com/6000.4/Documentation/Manual/job-system-creating-jobs.html)).
  A wait bounded by the frame's budget and taken only when the remainder is
  short is the detail neither names.
- Upstream at `44ef4bf1` budgets what it defers on the owner —
  `process_deferred_collision_updates(VoxelEngine::get_singleton().get_main_thread_time_budget_usec())`
  (`terrain/variable_lod/voxel_lod_terrain.cpp:1234`, the function at
  `:2329`) — and applies its update task only when a later `_process` finds
  it complete (`:1242-1245`); it never waits.
- In this repository: the seed of the task runner, «a mode that runs load and
  mesh inline on the owner thread inside a time slice»
  (`research/rd05-new-math/survey/paging.md`, Seeds 4) is the running form;
  the seed of the tick, «Give a mesh task to a block whose last data block
  landed in the same tick, not in the next» (`survey/measures.md`, Seeds 4),
  is the frame this section takes from the other end.
- The screening's list stands for the rest.

### Not verified

- The bound F and the estimate that gates the wait: 14 ms is the
  arithmetic's value for K, headless (the rule's 25 ms less the gate's 8 and
  its one event); no frame of a real machine was measured, and the estimate —
  unfinished tasks times the mean task time of the statistics — was not read
  against a trace's remainder.
- Whether the publication two updates after the last acceptance is one plan's
  or two: with the planner thread the acceptance costs a round trip; with the
  other note's wait the first moves into the accepting update.
- Which frames of a ladder's tail the hops take: the lines of a sweep are
  every tenth frame.
- The price in flight at steps 8–12, where the worst updates are already
  27.3–46.7 ms (facts).
- Nothing was built or run.
