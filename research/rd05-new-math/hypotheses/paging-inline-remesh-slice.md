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
