# Paging and threads — survey

Branch `poc_new_math_formula` at `97a074e5`, read on 2026-12-25.
Nothing was built or run for this note, as the ask says. Every number below
is either quoted from a document at the build that document names, or
counted from code; each one says which. Shares of a frame are this note's
arithmetic on a 16.67 ms frame (60 fps).

Paths are from the root of the repository. `K` is the release gate's
emulation of a weak machine: one CPU on two cores (`CPUQuota=100%`,
`MemoryMax=2G`, `taskset -c 0-1`), a Godot that renders nothing, under
`--max-fps 60` (`rust/docs/RELEASE_GATE.md:10-17`).

## Summary

On K, in the demo's `low` profile with one pool thread, the **owner thread
is what limits a burst**. The worst update of the arrival, the teleport or
the flight spends 7.9–8.4 ms publishing meshes and colliders, which is
47–50 % of a frame under the demo's budget of 8000 µs and 9.1–10.6 ms
(55–64 %) without one (`rust/docs/RELEASE_GATE.md:244-247`). In a steady
flight of 4 voxels a frame the single pool thread keeps up — the time to
calm after the flight is 0 ms — and the owner thread publishes 1.24 ms a
frame on average (`rust/docs/COAST_BENCH.md:614`, frames from
`rust/demo/tools/stream_probe.gd:48`).

The worker's work at an arrival is mostly **data generation**. The opening
pose of `low` demands about 1272 data blocks against 152 meshes: 5.2 M
voxels generated for 1.0 M gathered and meshed, five to one, counted from
the documented boxes (`rust/docs/COAST_BENCH.md:653-656`,
`rust/docs/HEADLESS.md:222-225`). That is a count, not a measurement; no
measure in the repository counts voxels.

A stroke of the brush shows in 2 frames (33 ms), the floor of the pipeline,
and where that time goes besides publication is a question the benchmark
protocol leaves open (`rust/docs/COAST_BENCH.md:905-907`).

Nothing measured says what slow memory, a slow drive or a weak GPU cost:
K has none of the three, and the release gate says so
(`rust/docs/RELEASE_GATE.md:10-17`, `650-652`).

## Hot spots

More expensive first. "Counted" means read from the code, not measured.

| # | Where | What | Cost | Source |
|---|---|---|---|---|
| 1 | Publication on the owner thread: `rust/voxel-gdext/src/terrain.rs:1198-1261`, `:260-288`, `:5291-5361`, `:5408-5473`; `rust/voxel-gdext/src/lod_terrain.rs:967-1040`, `:2766-2823`, `:547`, `:2252-2256` | Every mesh is copied twice more on the owner thread before Godot's own copy, and its concave collider is built there too. The time budget that bounds all of it is opt-in: the extension's default is none. | Worst update on K, `low`, build `75eb5f78`: 7897–7938 µs at the arrival, 8045–8396 at the teleport, 8358–8382 in the flight = **47–50 % of a frame** with the demo's budget, 9112–10 607 µs = **55–64 %** without. The costliest single operation 807–1859 µs = 4.8–11.2 %. Arrival: 152 uploads and 573 operations in 10.7 ms, 62 µs an upload. Flight: 373–374 ms of publication over 300 frames = 1.24 ms a frame = 7.5 % (`high`: 557–567 ms = 11.1–11.3 %). | `rust/docs/RELEASE_GATE.md:244-247`, `:253`, `:281-286`, `:949-954`; `rust/docs/COAST_BENCH.md:614-616`, `:621-625`, `:769`; shares are this note's arithmetic. |
| 2 | Worker block work: `rust/voxel-core/src/terrain/voxel_terrain_core.rs:18402-18490`; `rust/voxel-core/src/generators/fjord.rs:481-491`; `rust/voxel-core/src/meshers/mesh_block_task.rs:464-562`, `:948-1035`; `rust/voxel-core/src/meshers/transvoxel/regular.rs:23-24` | Every data block of every level is generated as its own 16³ sample at that level's stride; each mesh task copies a 19³ buffer (6859 voxels, 40 % padding) out of up to 27 blocks before the kernel runs. | Per block, on the bench machine's core (not K): `generators/fjord_16` 29.87 µs; the block a terrain gives a mesh task about 29.45 µs, with no figure of its own. At the `low` opening pose 1272 data blocks = 5.21 M voxels generated against 152 × 6859 = 1.04 M gathered — **1272 × 29.87 = 38.0 ms of generation against 152 × 29.45 = 4.5 ms of meshing** on one core, inside the 100.2 ms the arrival takes on K. | `rust/docs/RELEASE_GATE.md:87-92`, `:147-158`, `:210-220`, `:691-696`; `rust/docs/COAST_BENCH.md:653-656`, `:663-667`; `rust/docs/HEADLESS.md:222-225`; the sums are this note's. |
| 3 | Owner tick outside publication: `rust/voxel-core/src/terrain/voxel_terrain_core.rs:12864-12929`, `:12931-13133`, `:11251-12785`, `:16830-16852`, `:5357-5365`, `:16060-16269`; `rust/voxel-core/src/storage/voxel_data.rs:1840-1847` | Commit of the planner's plan; every tick a 3×3×3 residency scan for every mesh block waiting for data; two classification passes with `Any` downcasts per completion; two clock reads on every tick. | Over 600 frames: telling blocks apart and committing 302–305 ms = **0.50 ms a frame = 3.0 %**; taking back what the workers finished 108–111 ms = 0.18 ms = 1.1 %; making the tasks 10.1–10.3 and 17.7–18.7 ms = 0.05 ms = 0.3 %. Idle tick 417 ns. The planner thread's own time is in no key. | `rust/docs/COAST_BENCH.md:808-815`, `:770-772` (the 600-frame paragraph follows the one on one CPU and does not name its own scope). |
| 4 | Task runner: `rust/voxel-core/src/tasks/threaded_task_runner.rs:732-809`, `:886-950`, `:994-1074`, `:435-446`; `rust/voxel-core/src/thread/mod.rs:226-272` | Per task: a semaphore wait, three acquisitions of the state mutex, one of the staged-batch mutex, three `catch_unwind` panic guards around virtual calls, a clock read, a condvar signal. Per new batch: `priority()` and `is_cancelled()` under panic guards for **every** queued task, then a sort of the whole queue. | **Not measured** — no bench isolates it. Documented around it: eight pool threads on one CPU lose to the quota, a frame of the arrival ran to 66.4 ms; one thread is the automatic count on K. | `rust/docs/COAST_BENCH.md:567-569`, `:578-579`; `rust/docs/RELEASE_GATE.md:323-343`; counted from the lines named. |
| 5 | Stream miss before generation: `rust/voxel-core/src/terrain/voxel_terrain_core.rs:18416-18419`; `rust/voxel-core/src/streams/region/region_files_stream.rs:1298-1333`, `:1133-1171`, `:1042-1098`, `:1397-1432`, `:25`; `rust/voxel-core/src/streams/region/forest_meta.rs:171-191` | On a world not yet saved every data block load costs, on the pool thread before any voxel is made: a re-read of `meta.vxrm` (while no meta exists), and one or two path resolutions for a region that was never written; a miss is not cached. | **Not measured**, and inside every documented arrival: the probe runs in a fresh data folder each time. K's disk is fast; no number speaks for a drive that seeks. | `rust/docs/COAST_BENCH.md:459-466`; `rust/docs/RELEASE_GATE.md:10-17`; counted from the lines named. |
| 6 | Constant task priority: `rust/voxel-core/src/terrain/voxel_terrain_core.rs:18500-18510`; `rust/voxel-core/src/meshers/mesh_block_task.rs:601-612`; `rust/voxel-core/src/engine/priority_dependency.rs:123-138` | Load and mesh tasks both return `TaskPriority::new(0, 0, 10, 0)`: no distance, no level. The queue is first in, first out; the distance and level bands exist and neither task uses them. | **No number, and no measure would show it**: the probe reports the time to calm of the whole box, not the time until the ground in front of the viewer is there. A change of order moves latency, not throughput. | `rust/demo/tools/stream_probe.gd:330-347`; counted from the lines named. |
| 7 | Owner-thread work that grows with the mesh count: `rust/voxel-gdext/src/lod_terrain.rs:868-875`; `rust/voxel-gdext/src/terrain.rs:4812-4816`, `:4885-4902`, `:5414-5420`, `:5480-5496`; `rust/voxel-gdext/src/engine.rs:273-275` | Every frame the terrain takes the array of all its children and casts each to `VoxelViewer` to find a handful of viewers; every mesh block is a child node. `VoxelEngine.get_pending_count()` locks every runner's state and staged-batch mutex, and the probe calls it every frame. | **Not measured.** 152 to 282 children. The probe's own cost is `probe_us` = 63 on K. | `rust/docs/COAST_BENCH.md:663-667`; `rust/docs/RELEASE_GATE.md:253`; `rust/demo/tools/stream_probe.gd:248-258`. |

### 1. Publication on the owner thread

`reduce_render_events` makes a `Vec<PendingRenderSurface>` per mesh event
(`rust/voxel-gdext/src/terrain.rs:1226-1230`) and a `PendingCollisionGeometry`
(`:1231-1235`). `PendingRenderSurface::from_surface` builds vertices,
normals, `custom0` and `custom1` with a per-vertex `map().collect()`
(`:260-288`). `array_mesh_from_surfaces` then makes a fresh
`PackedVector3Array`, `PackedFloat32Array` and `PackedInt32Array` per
attribute per surface and hands them to `add_surface_from_arrays`
(`:5297-5353`), which is Godot's copy. So each upload materialises the
vertex data three times on the owner thread before the renderer's own
upload; with `retain_mesh_geometry` on, the first copy stays resident —
7.8–28.6 MB on K in `low` (`rust/docs/RELEASE_GATE.md:590-613`).

The collider is the dear part: `set_block_collision` fills a
`PackedVector3Array` of triangle corners and calls
`ConcavePolygonShape3D::set_faces` on the owner thread
(`rust/voxel-gdext/src/terrain.rs:5430-5439`). The documents agree: "What a
profile saves is the colliders" (`rust/docs/COAST_BENCH.md:621-625`), an
upload took 490–580 µs in the flight, "whose uploads are mostly the two
levels with a collider", against 190–260 µs standing still
(`rust/docs/COAST_BENCH.md:765-767`).

The gate gives one event at a time, and each is reduced on its own
(`rust/voxel-gdext/src/lod_terrain.rs:1014`), with a `Node3D` upcast and a
`RenderBlockStyle` — a material clone — per operation (`:2770-2800`). That
is the 19 µs of an average operation (`rust/docs/RELEASE_GATE.md:253`).

The budget that holds all this is a property the extension leaves at zero
(`rust/voxel-gdext/src/lod_terrain.rs:547`); only the demo sets 8000 µs
(`rust/demo/world.gd:148`). Without it, on the five-level terrain of
`high`, one update published 200 meshes in 39.9 ms inside a frame of
40.6 ms (`rust/docs/COAST_BENCH.md:769`). A count budget of six meshes
instead of time makes the arrival take 500.2–500.3 ms for 100.2
(`rust/docs/RELEASE_GATE.md:265-267`).

### 2. Worker block work

`LoadBlockForTerrainTask::run` makes a fresh `VoxelBuffer`, asks the
stream, and on a miss calls `generate_block` with the block's own level and
a stride of `1 << lod` (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18413-18441`);
the Fjord generator samples each level on its own
(`rust/voxel-core/src/generators/fjord.rs:481-491`). A level's data is not
derived from the level below; an edit is the only thing that downscales
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:4034-4035`).

A mesh task builds a `(16 + 1 + 2)³` buffer — transvoxel's padding is 1 and
2 (`rust/voxel-core/src/meshers/transvoxel/regular.rs:23-24`) — by
`copy_channel_from_area` per channel for up to 27 regions
(`rust/voxel-core/src/meshers/mesh_block_task.rs:994-1018`), under a
spatial read lock and the level map's read lock (`:909-923`;
`rust/voxel-core/src/storage/voxel_data.rs:2898-2907`, `:1779-1786`).

The count: the boxes of the five-level terrain at the opening pose are
4×4×4, 4×6×6, 4×6×6 and 4×4×6 chunks for levels 0 to 3, 64, 144, 144 and
96 positions (`rust/docs/COAST_BENCH.md:653-656`); a terrain keeps one
block of data around every mesh box (`rust/docs/HEADLESS.md:222-225`), so
216 + 384 + 384 + 288 = 1272 data blocks. `low` has four levels and its
last box may be smaller than the fourth of five
(`rust/docs/COAST_BENCH.md:696-699`), so 1272 is an upper estimate for
`low`. The figure of 29.45 µs for a terrain's block is the bench's 42.68
less the 13.22 µs of generation that only the bench's configuration pays
(`rust/docs/RELEASE_GATE.md:210-220`); the bench that measures it as a
terrain gives it, `single/sphere_16_halo`, has not run on a quiet host
(`rust/docs/RELEASE_GATE.md:691-696`).

### 3. Owner tick outside publication

`try_run_variable_transaction` drains the pool, normalises the
completions, applies a prefix of them, takes the planner's plan and
commits it, then dispatches (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12864-12929`).
The commit goes through `prepare_variable_physical_slice`, about 1500
lines (`:11251-12785`) that this note did not read line by line.

`enqueue_ready_mesh_block_tasks` runs on every tick and, for every mesh
block still waiting for data, calls `meshing_data_is_ready`, which scans a
3×3×3 box of `has_block` under the level map's read lock; a block not
ready goes back on the list (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:16847-16872`,
`:5357-5365`; `rust/voxel-core/src/storage/voxel_data.rs:1840-1847`). The
cost is the number of waiting blocks times 27 lookups, every frame.

`try_normalize_raw_completions` classifies every completion twice, each
time through `Any` downcasts (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:16073-16087`,
`:18535-18584`).

Two `Instant::now()` run on every tick whatever the queues hold
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:13419`, `:4018`),
although the documentation of the timings says an untimed update reads no
clock (`:400-402`; `rust/voxel-core/benches/variable_lod_bench.rs:64-66`).

### 4. Task runner

The worker loop (`rust/voxel-core/src/tasks/threaded_task_runner.rs:732-809`)
waits on a semaphore that is a `Mutex<usize>` and a `Condvar`
(`rust/voxel-core/src/thread/mod.rs:226-272`), reads two sequentially
consistent atomics to learn whether it is spare (`:735`, `:814-836`), takes
the state lock (`:740`), the staged-batch lock (`:840`) and the clock
(`:750`). `run_task_item` then calls `is_cancelled` and `debug_name` under
`catch_unwind` (`:1000-1008`), takes the state lock again to record the
name (`:1016`), runs the task under `catch_unwind` (`:1017`), takes the
state lock a third time (`:1035`), searches `running_names` linearly
(`:1045`) and signals the condvar (`:1068`). On the owner side
`try_drain_completed_into` takes the state lock twice a tick (`:439`,
`:442`).

`refresh_task_items` runs whenever a batch has just been staged or every
32 ms (`:51`, `:746-754`): it takes the whole queue out, calls `priority()`
and `is_cancelled()` under panic guards for every task (`:896-926`), sorts
it all (`:940-942`) and puts it back. The throttle is there so that "a
worker wake does no per-task `priority()`/`is_cancelled()` virtual
dispatches in the common case" (`:47-50`), but every batch the owner thread
links un-sorts the queue, and the owner thread links one whenever blocks
become ready (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:15925`,
`:16917`).

### 5. Stream miss before generation

`load_voxel_block` begins with `ensure_meta_loaded`
(`rust/voxel-core/src/streams/region/region_files_stream.rs:1299`). That
returns at once only while the world has a saved meta (`:1140`); on a world
that was never saved it reads `meta.vxrm` again on every call (`:1149`),
and the read is `fs::read_to_string`
(`rust/voxel-core/src/streams/region/forest_meta.rs:171-191`). Then
`get_or_open_region` looks in a cache of 64 regions (`:25`, `:1049`) and on
a miss resolves the path by `canonicalize`, once for the current layout and
once more for a legacy one at level 0, without caching the miss (`:1059-1084`,
`:1397-1432`).

### 6. Constant task priority

`LoadBlockForTerrainTask::priority` and `MeshBlockTask::priority` both
return `TaskPriority::new(0, 0, 10, 0)`
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18500-18510`;
`rust/voxel-core/src/meshers/mesh_block_task.rs:601-612`), each with a
comment that the band was raised so mesh does not starve load. Within one
priority the order is the queue's. `PriorityDependency::evaluate` computes
a distance band and a level band
(`rust/voxel-core/src/engine/priority_dependency.rs:123-138`) and
`LoadBlockDataTask` uses it (`rust/voxel-core/src/streams/load_block_data_task.rs:197-215`),
but the two tasks a `VoxelTerrainCore` makes use neither.

### 7. Owner-thread work that grows with the mesh count

`advance` takes `get_children()` every frame and passes it to
`collect_child_viewers`, which casts each child to `VoxelViewer`
(`rust/voxel-gdext/src/lod_terrain.rs:868-875`;
`rust/voxel-gdext/src/terrain.rs:4812-4816`). Each mesh block is a child
`MeshInstance3D` of the terrain (`rust/voxel-gdext/src/terrain.rs:4885-4902`),
so the walk is one cast a mesh block a frame. The collider of a block is
found the same way inside an upload (`:5414-5420`, `:5480-5496`).

`VoxelEngine.get_pending_count()` is `runners_stats()`
(`rust/voxel-gdext/src/engine.rs:273-275`), which locks the global list of
runners and then the state and staged-batch mutex of each
(`rust/voxel-core/src/tasks/threaded_task_runner.rs:547-575`). The stream
probe calls it and `get_statistics()` on every frame
(`rust/demo/tools/stream_probe.gd:248-258`), which is what keeps the
timers on; the demo itself polls `get_stats()` only while loading
(`rust/demo/world.gd:638`).

## Measures

What exists:

- **The stream probe**, `rust/demo/tools/stream_probe.gd`, headless under
  `--max-fps 60`, in the scope of K (`rust/docs/COAST_BENCH.md:459-466`).
  One `PROBE` line each for the arrival, a teleport of 1024 voxels, a flight
  of 4 voxels a frame for 300 frames and a step back of 64
  (`:343-347`): `calm_ms`, `worst_ms`, `over18`, `over25`, `probe_us`,
  `publish_usec_max`, `publish_usec_sum`, `render_ops`, `render_uploads`,
  `publish_usec_op`, `publish_usec_upload`, `resident_mesh_bytes`,
  `retained_mesh_bytes`, `stream_starved_updates`,
  `longest_stream_starved_run`, `hardware_threads`, `pool_threads`. With
  `--edit`, a `PROBE edit` line a stroke: frames and milliseconds until one
  of the 27 blocks around it has another mesh (`:350-357`).
- **`VoxelTerrain.get_statistics()`** (`rust/voxel-gdext/src/terrain.rs:516-579`):
  `blocks_loaded`, `blocks_unloaded`, `meshes_built`, `meshes_dropped`, the
  five `time_*` phases of the last update, `render_ops`, `render_uploads`,
  `time_render_uploads`, the two byte counts, the two starvation counts,
  and one key it names as unmeasured, `remaining_main_thread_blocks`. The
  five times are taken only while a script reads the statistics, for a
  second after each read (`:578`, `:610`).
- **`VoxelEngine`**: `get_stats()`, `get_pending_count()`,
  `get_hardware_threads()`, `get_thread_count()`
  (`rust/voxel-gdext/src/engine.rs:273-320`, `:384`).
- **Criterion ids** of this area:
  `variable_lod/steady_state_tick/3-LOD converged` and `… , timings on`,
  `variable_lod/octree_motion_same_frontier`,
  `variable_lod/enter_burst_tick/3-LOD first tick`,
  `packed_array/voxel_access/{set_voxel,fill,get_voxel_f} 16³ block`,
  `buffer_lifecycle/create + fill + compress + decompress`
  (`rust/voxel-core/benches/variable_lod_bench.rs:68-206`);
  `mesh_block/single/sphere_16`, `mesh_block/multi/sphere_16/32`
  (`rust/voxel-core/benches/mesh_block_bench.rs:91-129`);
  `block_task/single/sphere_16[_halo]`, `block_task/mt/{1,2,4,8}_threads`,
  `block_task/parts/{generate_16,gather_16}`
  (`rust/voxel-core/benches/block_task_bench.rs:212-457`);
  `transvoxel/regular/sphere_16`, `generators/fjord_16`,
  `graph/single/ground_16[_fbm]` (`rust/docs/RELEASE_GATE.md:82-153`).
- **Documents with numbers**: `rust/docs/COAST_BENCH.md`, "Probe the paging
  without rendering" (`:383-987`), at builds 2b62ee89, aa870939, b688c09b,
  fae5a5b1, b81a2aec, 746cc7c4, 8f5d1030, 236177ea, 324ccf62 and 75eb5f78;
  `rust/docs/RELEASE_GATE.md`, criteria 5, 6, 7, 8 and 15 (`:45-48`, `:55`,
  `:222-400`, `:590-613`) at 75eb5f78.

What is missing:

1. **No count of voxels.** The statistics count blocks and meshes, never
   the voxels generated, gathered or meshed, and the probe prints none. The
   number the research question asks for cannot be read from any line today.
2. **No time from the workers.** `TickTimings` times the owner thread's
   five phases (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:404-422`).
  How long a load or a mesh task ran, how long it waited in the queue, and
  what the planner thread took are in no key. The owner thread only polls
  the planner without waiting (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:359-412`),
  and the commit's phase is the owner thread's own time, less the time of
  making tasks (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12916-12926`).
3. **The paging benches have no recorded number.** `octree_motion_same_frontier`,
   `enter_burst_tick` and `mesh_block/multi` appear in no document of
   `rust/docs`, `doc/source` or `research`; only `3-LOD converged` is quoted,
   417 and 645 ns (`rust/docs/COAST_BENCH.md:770-772`). Their terrain is
   three levels at 48 voxels with a `Flat` generator
   (`rust/voxel-core/benches/variable_lod_bench.rs:20-50`), not the demo's
   four or five levels with Fjord. `mesh_block/multi` makes a runner with
   four threads inside every iteration
   (`rust/voxel-core/benches/mesh_block_bench.rs:119`), so it does not
   isolate the cost of a task either.
4. **K is not a weak machine.** It is a quota on a fast desktop with no
   renderer: no GPU, no slow memory, no drive that seeks, no heat
   (`rust/docs/RELEASE_GATE.md:10-17`, `650-652`). The one record on a real
   weak device is a castle scene on a Galaxy A16 — 45.7 FPS, 12.2 % of the
   frames over 25 ms — which "does not control thermal drift or measure
   first motion after a local voxel edit" (`rust/docs/FRAMES_AND_SAVES.md:26-33`,
   `51-52`).
5. **One viewer, one speed.** The probe has a single viewer, one teleport,
   a flight of 4 voxels a frame and a step back. Nothing measures two
   viewers, a turn, a fall, or a distance above `high`.
6. **Averages where the tail matters.** `publish_usec_op` and
   `publish_usec_upload` are sums over counts
   (`rust/demo/tools/stream_probe.gd:336-337`); the costliest operation was
   read by a copy of the probe kept outside the repository
   (`rust/docs/RELEASE_GATE.md:269-279`).

## Open leads

Moves the documentation already names as open:

- A real weak machine and a weak video card: only the owner measures the
  gate on the hardware — `rust/docs/RELEASE_GATE.md:650-652`.
- `single/sphere_16_halo`, the block a terrain gives a task, "was not yet
  measured on a quiet host" — `rust/docs/RELEASE_GATE.md:691-696`.
- Where the latency of a stroke goes besides publication: "most of it is
  elsewhere, and where is not decided by this probe" —
  `rust/docs/COAST_BENCH.md:905-907`.
- "Worker scheduling and upload batching: measure terrain runners, optional
  LOD planner, object queue wait, mesh upload and collision installation
  separately… Track edit-to-visible latency as well as throughput" —
  `rust/docs/ARCHITECTURE_AUDIT.md:253`.
- Isolate the save journal of `voxel_terrain_core.rs` "before changing the
  scheduler" — `rust/docs/ARCHITECTURE_AUDIT.md:215-221`.
- "A separate GPU-driven terrain renderer remains outside the measured
  changes" — `rust/docs/ARCHITECTURE_AUDIT.md:284-287`; terrain GPU
  generation is deferred, and the binding's switch stays off —
  `rust/voxel-gdext/src/lod_terrain.rs:2259-2262`.
- `low` keeps four levels at 77.4 % of `high` in vertices, by the owner's
  decision of 18 December 2026; three levels would end the world 131–189
  voxels from the viewer and go only with a fog by profile, "which nobody
  has asked for" — `rust/docs/RELEASE_GATE.md:48`, `:382-388`, `:716-718`;
  `rust/docs/COAST_BENCH.md:707-713`.
- The demo's own start without arguments "was read in `world.gd:90`, not
  run" (now `rust/demo/world.gd:100-107`) —
  `rust/docs/RELEASE_GATE.md:47`.
- The alignment of functions: the flag "was neither built into it nor
  measured in the demo", and goes in "only on a gain that the series of
  every bench shows" — `rust/docs/RELEASE_GATE.md:679-690`, `:734-737`.
- The glibc arenas: no limit in the demo and no `mallopt` in the extension;
  "a run of days with the limit was not measured" —
  `rust/docs/COAST_BENCH.md:1456-1480`; `rust/docs/RELEASE_GATE.md:722-725`;
  `rust/docs/HEADLESS.md:206-212`.
- "Applying the output of a pool that finished a thousand meshes takes what
  it takes" — `rust/docs/HEADLESS.md:200-204`.
- `retain_mesh_geometry = 0` "is for a terrain whose viewers do not come
  back to what they leave, or where the memory is worth the meshes" —
  `rust/docs/COAST_BENCH.md:540-558`.
- Before trusting a build, run the probe with `--edit` and eight threads
  without the scope: a deadlock of the first save showed only there —
  `rust/docs/COAST_BENCH.md:715-745`.
- The shared journal of edits: "Keep it optional until asynchronous
  publication saves time" — `research/PLAN.md:18`; "Measure longer queues
  before changing the default" — `research/PLAN.md:20`; "measure publication
  on A16" — `research/PLAN.md:27`.
- 4.7b: "measure how much time goes into emitting, copying and publishing"
  — `research/PLAN.md:41-45`.
- A mine across streamed blocks: "Record the time until a player and a
  loaded cart can use the opening" — `research/PLAN.md:55-66`.
- Mobile cost: "Measure cache state, temperature and power mode" —
  `research/PLAN.md:91-93`.
- The final city stress test, which records "which subsystem hits its
  budget first": "This is a future benchmark. It has no measurements yet" —
  `research/PLAN.md:115-120`.

## Seeds

One line an idea, at most three a hot spot. None is developed here.

**1. Publication on the owner thread**
- Make the packed arrays (or one byte buffer a surface) on the worker, so
  the owner thread hands Godot a pointer instead of two copies.
- Build the collision shape off the owner thread and only set it there;
  give colliders a budget of their own, apart from the meshes.
- Publish by level rather than by block — one merged mesh a level as the
  unit of an upload — to cut the count of operations (573 for 152 meshes).

**2. Worker block work**
- Mesh from the centre block and let the generator fill the padding, the
  path the bench's `sphere_16` takes
  (`rust/voxel-core/src/meshers/mesh_block_task.rs:1037-1070`), instead of
  waiting for 27 resident blocks.
- Derive the data of the levels above 0 by downsampling their parents, as
  an edit already does, instead of sampling every level on its own.
- A budget of time or voxels a worker may spend an update, as the owner
  thread already has for refreshes and deferred edits
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:13415-13427`,
  `:4015-4026`).

**3. Owner tick outside publication**
- Wake mesh blocks by name: a load completion already computes the mesh box
  it affects (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:17023-17033`);
  queue those blocks instead of rescanning every waiting block every tick.
- Let the pool hand back one batch of completions a tick, typed by a tag
  recorded at enqueue, instead of `Any` downcasts.
- Read the two clocks only when a queue is not empty.

**4. Task runner**
- Take the panic guards and the name lookup off the per-task path for the
  engine's own task types.
- Keep the queue's order incrementally: priority and cancellation for the
  new batch only, no sort of the whole queue.
- On one or two cores, a mode that runs load and mesh inline on the owner
  thread inside a time slice: no context switch and no mutex a task.

**5. Stream miss before generation**
- Generate first where the stream can have nothing — no meta yet, or a
  region never written — and keep a negative cache a region.
- An I/O lane of its own, so a slow read does not hold the only worker;
  loads now go to the parallel lane
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:15921`).
- Ask the stream once for every missing block of a region.

**6. Constant task priority**
- Give load and mesh tasks the distance and level bands of
  `PriorityDependency`.
- Queue the planner's load list nearest first, once, at commit.
- Wire the distance cancellation that `LoadBlockDataTask` has into the
  terrain's own load task.

**7. Owner-thread work that grows with the mesh count**
- A viewer registers with the terrain as it enters the tree; no per-frame
  walk of the mesh blocks.
- Keep the collider body of a block in `RenderedMeshBlock`
  (`rust/voxel-gdext/src/terrain.rs:180-191`) instead of finding it among
  the children.

## Method and what was not verified

- Read: `AGENTS.md`; `rust/docs/COAST_BENCH.md` `:383-987`, `:1431-1482`,
  `:1566-1631`; `rust/docs/RELEASE_GATE.md` whole; `rust/docs/HEADLESS.md`
  `:165-234`; `rust/docs/ARCHITECTURE_AUDIT.md` `:203-290`;
  `rust/docs/FRAMES_AND_SAVES.md` `:1-103`; `research/PLAN.md` whole; the
  files named in the hot spots.
- Not read line by line: `prepare_variable_physical_slice`
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:11251-12785`),
  `commit_terrain_draft_no_fail` (`:9807`), `variable_lod_coverage.rs`,
  `coverage_hold_ledger.rs` and most of `clipbox_coordinator.rs`. That the
  planner's request clones the coordinator, the coverage and the hold
  ledger cheaply was checked only by their types — `Arc` around a
  persistent state (`rust/voxel-core/src/terrain/clipbox_coordinator.rs:273-279`,
  `rust/voxel-core/src/terrain/variable_lod_coverage.rs:663-679`,
  `rust/voxel-core/src/terrain/coverage_hold_ledger.rs:332-337`).
- Not measured, by the rule of the ask: every per-task and per-call cost
  the hot spots mark "not measured" — the runner's overhead, the stream
  miss, the cast a child, the `Any` downcasts. The figures of the documents
  are of the builds they name, the latest `75eb5f78` of 19 December 2026;
  the head of the branch is `97a074e5` and was not measured against them.
- Not established: the axis order of the clipboxes, so no figure here for
  what one step of the flight brings; the cost of one `try_cast` through
  gdext; whether the "four other times" were taken inside the scope of K.
- The planner runs on a thread of its own, `voxel-lod-plan`
  (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:115-134`),
  so a LOD terrain on K has the owner thread, one pool thread and the
  planner on the one CPU; nothing measures what the planner takes.
