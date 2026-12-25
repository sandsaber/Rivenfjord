# Measures and open leads: how many samples a frame holds

R&D 5 survey, area "measures and open leads". Branch `poc_new_math_formula`,
HEAD `97a074e5`. Read-only: nothing was built, run or measured in this
session — no cargo, Godot or repository script was started. Every number
below is either quoted from a committed document with its build and its
machine, or recomputed from quoted numbers by a command listed under
*Checks*. A cost counted from the code alone is marked *counted*; a number
scaled from another machine is marked *estimate*.

Machines the numbers come from:

- **Linux desktop** — AMD Ryzen AI Max+ 395, 32 threads
  (`rust/docs/benchmarks/README.md:134`).
- **K** — the emulation of a weak machine: `CPUQuota=100%`, `MemoryMax=2G`,
  `taskset -c 0-1`, headless, `--max-fps 60`; the pool has one thread and
  `auto` picks the `low` profile (`rust/docs/RELEASE_GATE.md:10-17`,
  `:242-247`). One frame there holds 16.67 CPU-ms for the whole process.
- **M5 Pro** — Apple M5 Pro, 18 threads, build `fe8dc618`, all 75 Criterion
  cases in two series
  (`rust/docs/benchmarks/m5-pro-2026-12-20/README.md`, `cpu.csv`).
- **Galaxy A16 5G** — Exynos 1330 (2 Cortex-A78, 6 Cortex-A55), Mali-G68,
  build `a3a0e292` (`rust/docs/benchmarks/android-1/README.md`).

Paths are from the root of the repository unless they start with `rust/`.
"Sample" is one stored value of a block: a 16³ block holds 4 096 of them at
every level, whatever the world volume it covers.

## Summary

The area is measured in time, not in voxels: no probe, benchmark or workload
prints how many samples a frame loads, meshes or re-meshes, so "voxels per
frame" can only be derived by joining two records. On K the terrain fits its
frame at the demo's loads: the arrival calms in 6 frames (100.2 ms), the
teleport in 5, an edit shows in 2, no frame goes over 18 ms, and a flight of
4 voxels a frame leaves the pool nothing to finish. The arrival moves about
0.86 million samples a frame — 752 thousand loaded and 104 thousand meshed —
which is 33 per cent of what one thread of the same desktop generates in a
frame at the bench rate. What has a price on the frame is the main thread
(1.78 ms a frame of publication on average, 7.9 ms in the worst update, up
to 1.86 ms for one block with its collider) and the structure of the update
(at least 5–6 frames to calm and 2 per edit, which a 32-thread machine pays
as well); the worker's single thread has room at `low` and becomes the limit
at `high` or on a little core, where the lanes run 5.4–7.4 times slower. On
the only real weak device measured, a Galaxy A16, the frame is bound by the
GPU (32–48 ms against a 16.7 ms budget, with a node and a mesh a block and
660–1 040 draw calls a frame), not by the voxel pipeline, and slow
memory is modelled by nothing. All numbers are of builds `75eb5f78` and
`fe8dc618`; HEAD is 144 commits later and changed the generators, the
terrain core and the binding.

## Hot spots

Most expensive first, on K's frame of 16.67 CPU-ms; the eighth is outside
that budget, because K renders nothing, and first on the real device.

| # | Where | What it does | Cost: share of the budget | Source |
|---|---|---|---|---|
| 1 | `rust/voxel-core/src/terrain/voxel_terrain_core.rs:18401` (`LoadBlockForTerrainTask::run`); generator `rust/voxel-core/src/generators/fjord.rs:481` | One worker task per data block at every level: a 16³ buffer, a stream query that misses on a fresh world, the generator over 256 columns × 9 noises, a compression scan | Up to 89 per cent of the arrival's CPU on K: 100.2 CPU-ms of quota less 10.7 of publication, for 1 104 data blocks and 152 mesh blocks — at most 71 µs a task (89.5 ms over 1 256), by elimination. The generator alone is 29.87 µs a block: 33 ms, 33 per cent of the arrival. | Calm and publication: `rust/docs/RELEASE_GATE.md:242-247`, `:253`. Blocks: `rust/docs/benchmarks/android-1/README.md:118-119` — the A16's count for the same 152 meshes; the K probe prints none. Bench: `RELEASE_GATE.md:92` (`75eb5f78`) |
| 2 | `rust/voxel-gdext/src/lod_terrain.rs:855` (`advance`); upload `rust/voxel-gdext/src/terrain.rs:4859`; collider `:5408` | Each mesh event builds an `ArrayMesh`, on a new block a `MeshInstance3D`, and where due a `ConcavePolygonShape3D` with a vertex per index; every frame walks the node's children | Arrival on K: 10.703 ms over 6 frames = 1.78 ms a frame = 10.7 per cent; the worst update 7.90–7.94 ms = 47 per cent (9.1–9.4 ms = 55–56 without the budget); the costliest one upload 0.97–1.86 ms = 6–11 per cent of a frame; 62 µs an upload on average | `rust/docs/RELEASE_GATE.md:253`, `:281-289`, `:242-247` |
| 3 | `rust/voxel-core/src/meshers/mesh_block_task.rs:464` (`run_meshing`); gather `:948`; kernel `rust/voxel-core/src/meshers/transvoxel/regular.rs:163` | One task per mesh block and revision: a fresh 19³ padded buffer a channel, up to 27 region copies a channel, then 4 096 cells visited, skipped only when empty or full | 42.68 µs a block (Linux, padding generated) or 24.29 µs (M5 Pro, padding resident) = 1.5–2.6 per cent of a K frame; 152 blocks = 3.7–6.5 ms = 3.7–6.5 per cent of the arrival. The kernel is 26.58 of the 42.68 µs | `rust/docs/RELEASE_GATE.md:147-158`; `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv`, rows `block_task/single/sphere_16` and `sphere_16_halo` |
| 4 | `rust/voxel-core/src/terrain/voxel_terrain_core.rs:13437` (`try_process`); transaction `:12864`; plan `rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:359` | One update a frame; on the threaded planner a plan is consumed a frame after it was requested; each dependency round costs a frame | Idle tick 0.27–0.42 µs = 0.002 per cent; the first tick of a fresh terrain 0.71 ms = 4.2 per cent (M5 Pro); over 600 frames on one CPU: detect and commit 0.50 ms a frame (3.0 per cent), taking completions back 0.18 ms (1.1). Floor: 5–6 frames to calm with 16 pool threads on 32 | `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv`; `rust/docs/COAST_BENCH.md:808-815`, `:612-619`, `:771-772`; `rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:314` |
| 5 | `rust/voxel-core/src/generators/noise_lanes.rs:209` (2D), `:348` (3D); switch `rust/voxel-core/src/generators/noise.rs:30-38` | The noise kernel inside generation: 9 samples of 2D a column in the fjord, one of 3D a voxel per noise node of a graph | 40 per cent of a fjord block (14.49 of 35.98 µs, M5 Pro); 86 per cent of a graph block (`ground_16` 70.91 µs against 10.19 without the node), 94 with FBm. A value: 4.09 ns (2D) and 7.36 (3D) on the Linux desktop, 9.6 and 20.7 on the A78, 22.1 and 54.4 on the A55; on the M5 Pro the lanes lose to the scalar call in 13 sets of 13 | `cpu.csv`; `rust/docs/RELEASE_GATE.md:121-135`; `rust/docs/benchmarks/android-1/README.md:36-50`; `rust/docs/benchmarks/m5-pro-2026-12-20/README.md` (Performance investigation) |
| 6 | `rust/voxel-core/src/storage/voxel_data.rs:2417` (`update_lods_from_lod0_blocks_checked`) | An edited LOD 0 block is copied twice over, each parent of every level is cloned whole, the whole block is downscaled into an 8³ corner; then the touched blocks are meshed | Latency, not CPU: 2 frames (33 ms) on K, the least the loop allows; the worst update with strokes in flight 8.44–9.16 ms = 51–55 per cent. On the A16 a cut shows in 221 ms at the half, 36.5 ms of it jobs (17 per cent), the rest waits for updates. *Counted* per edited block in a 4-level terrain: 7 copies of a 16³ buffer (56 KiB for SDF16) and 3 whole-block downscales | `rust/docs/RELEASE_GATE.md:299-321`, `:290-293`; `rust/docs/benchmarks/android-1/README.md:128-142`; copies at `voxel_data.rs:2445`, `:2467`, `:2476`, `:2524` |
| 7 | `rust/voxel-core/src/streams/region/region_files_stream.rs:1298` (`load_voxel_block`); save `:1347` | Every load asks the stream first — on a fresh world 1 104 misses, each a region lookup; an edit's blocks return through LZ4 and the region file | M5 Pro: a block compressed and serialized 52.2 µs, read back 12.1; saved through a region file 64.2 µs, a hit loaded in 21.8; a 4³ region written in 9.03 ms (141 µs a block), read in 189 µs (2.9 a block). The miss has no bench, and a seeking drive is measured by nothing | `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv`, rows `streams/*`; `rust/docs/RELEASE_GATE.md:14-17` |
| 8 | `rust/voxel-gdext/src/terrain.rs:4889` (a `MeshInstance3D` a mesh block, `:4902`) | One node and one `ArrayMesh` a block: on the A16 660–1 040 draw calls a frame at `low` and 177–311 thousand primitives | Not on K's budget — K renders nothing. On the A16 the GPU takes 32–34 ms of a 44 ms frame at `low` (73–77 per cent, 1.9–2.0 times a 16.7 ms budget) and 43–48 of 44–50 at `medium`: the first limit on real weak hardware | `rust/docs/benchmarks/android-1/README.md:86-93`, `:161-170`, `:179-185` |

### Callers and memory, counted from the code

1. **Data-block task.** One task per data block the viewers demand, at every
   level, each generated at its own stride
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18433-18441`): a
   load never derives a parent from its children; downsampling exists only
   on the edit path. Per task: a 16³ buffer (`:18413`), the stream query
   (`:18417`), and on a miss the generator (`:18437`). The fjord allocates a
   `Vec` of the passages that cross the block even when there are none
   (`rust/voxel-core/src/generators/fjord.rs:502-507`), computes four
   columns through `column_4` at a time (`:523-526`, `:421-427`), writes the
   whole buffer (`:514-536`) and scans it for uniformity (`:538`). A block
   wholly above 132 m or below −59 m is cleared in one call (`:485-492`).
   On a miss the stream canonicalizes the region's path before it answers,
   and nothing remembers a region that is not there
   (`rust/voxel-core/src/streams/region/region_files_stream.rs:1042-1084`,
   `:1331`, `:1406-1416`): at least one filesystem call a block of a fresh
   world, repeated for every block of the same missing region.
2. **Publication.** One `advance` a frame for a terrain
   (`rust/voxel-gdext/src/lod_terrain.rs:753-758`). It takes the children of
   the node (`rust/voxel-gdext/src/lod_terrain.rs:868`) — every mesh block
   is one (`rust/voxel-gdext/src/terrain.rs:4902`) — to find the viewers
   (`rust/voxel-gdext/src/lod_terrain.rs:869-875`), then runs the core's
   update (`rust/voxel-gdext/src/lod_terrain.rs:888`), then for each event
   the gate releases: reduced on its own
   (`rust/voxel-gdext/src/lod_terrain.rs:1014`, a `Vec` an event), applied
   (`rust/voxel-gdext/src/terrain.rs:4859-4976`): an `ArrayMesh` from
   packed arrays (`rust/voxel-gdext/src/terrain.rs:4913`), on a new block a
   `MeshInstance3D` (`rust/voxel-gdext/src/terrain.rs:4889-4902`), and
   where a collider is due a `ConcavePolygonShape3D` with one `Vector3` an
   index, 12 bytes each (`rust/voxel-gdext/src/terrain.rs:5430-5438`).
   Arrival on K: 573 operations, 152 uploads
   (`rust/docs/RELEASE_GATE.md:253`). The children walk and the viewer
   collection run before the first timer
   (`rust/voxel-gdext/src/lod_terrain.rs:867-875` against `:888`), so no
   statistic holds them; inside an upload only the upload is timed, not the
   collider's share of it (`rust/voxel-gdext/src/terrain.rs:657-665`).
3. **Mesh task.** One task per mesh block and revision
   (`rust/voxel-core/src/meshers/mesh_block_task.rs:594-599`): a fresh
   buffer (`:502`) of 19³ = 6 859 samples a used channel (`:983`),
   decompressed at the first non-uniform copy
   (`rust/voxel-core/src/storage/voxel_buffer.rs:1728-1731`; 13.4 KiB for
   SDF16), 27 map lookups and up to 27 region copies a channel
   (`rust/voxel-core/src/meshers/mesh_block_task.rs:994-1018`), two `Vec`s (`:985-989`). The mesher
   visits 4 096 cells and skips only the empty and the full ones
   (`rust/voxel-core/src/meshers/transvoxel/regular.rs:224-244`). The
   output arrays are pooled (`MeshArraysPool`); the gather buffer is not.
4. **Tick.** One `try_process` a frame
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:13437`):
   completions drained and the admitted prefix applied (`:12876-12885`), a
   plan taken from the planner thread or requested
   (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:359-412`),
   committed (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12931`), loads and meshes dispatched
   (`:13135-13171`). A plan requested now is consumed in a later tick
   (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:364-376`, `:314`). Each request builds a `Vec` of
   acceptances (`rust/voxel-core/src/terrain/voxel_terrain_core/planner.rs:262-298`) and sorts and dedups the inputs
   (`:68-77`); the hold resolution clones the ledger twice
   (`rust/voxel-core/src/terrain/coverage_hold_ledger.rs:410`, `:432`) —
   `imbl` maps, so a clone shares its nodes. One clock read a tick precedes
   the check of the refresh queue (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:13415-13427`).
5. **Noise kernel.** The fjord samples through `sample_4`, four columns at a
   time, nine noises a column (`rust/voxel-core/src/generators/fjord.rs:322-338`,
   `:344-350`, `:425-427`); a graph takes one 3D sample a voxel per
   `Noise3D` node (`rust/voxel-core/benches/graph_bench.rs:99-104`). The
   lanes are on by default everywhere but macOS arm64 in release
   (`rust/voxel-core/src/generators/noise.rs:30-38`), and the fjord reads
   the switch at every call (`rust/voxel-core/src/generators/fjord.rs:324`).
6. **Edit.** A stroke reaches the core through `try_edit_overlapping_blocks`
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:4846`); every
   touched LOD 0 block walks up the levels in
   `update_lods_from_lod0_blocks_checked`
   (`rust/voxel-core/src/storage/voxel_data.rs:2417-2560`): the block is
   cloned (`:2445`), copied again as the source at each level (`:2467`),
   each parent is cloned whole once (`:2476`; `clone_block` at `:5809-5817`
   is a deep copy), and the whole 16³ source is downscaled into an 8³
   corner per level (`:2524`; kernel `rust/voxel-core/src/storage/voxel_buffer.rs:1763-1812`,
   a closure a destination voxel). The probe watches the 27 mesh blocks
   around a stroke to see one change
   (`rust/demo/tools/stream_probe.gd:36-37`, `:289-299`); that is its
   detection, not the count remeshed — the headless server remeshed 18
   blocks for 8 strokes (`rust/docs/RELEASE_GATE.md:411`).
7. **Streams.** One query a load
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18416-18419` →
   `rust/voxel-core/src/streams/region/region_files_stream.rs:1298-1345`):
   the meta (`:1299`), then the region, opened if its file exists (`:1331`,
   `:1397-1417`).
8. **Draw.** A block's upload creates its `MeshInstance3D` and adds it to
   the terrain (`rust/voxel-gdext/src/terrain.rs:4885-4902`), so the scene
   holds a node a mesh block: 152 at the opening pose of `low`, 200 at
   `high` (`rust/docs/COAST_BENCH.md:663-667`). The A16 record counts a
   frame's draw calls — 660 to 1 040 at `low` — and reads the GPU at
   32–34 ms a frame (`rust/docs/benchmarks/android-1/README.md:163-170`,
   `:179-185`). No bench in the repository times a draw call or a
   submission.

## Measures

### What exists

- **Criterion, nine targets, 75 cases** (`wc -l rust/voxel-core/benches/*.rs`:
  2 392 lines): `transvoxel_bench` 3, `mesh_block_bench` 2,
  `variable_lod_bench` 8, `block_task_bench` 8, `graph_bench` 13,
  `generator_bench` 3, `meshers_bench` 6, `streams_bench` 6,
  `noise_lanes_bench` 26. The throughput unit is a cell, a sample or a
  voxel of a block in `transvoxel_bench`, `mesh_block_bench`,
  `block_task/single`, `meshers_bench`, `streams_bench` and
  `noise_lanes_bench`; `block_task/mt` and `graph/threads` count blocks;
  the other cases have none or count calls.
- **Numbers on record.** 35 cases on the Linux desktop, at `75eb5f78` or the
  build named beside them (`rust/docs/RELEASE_GATE.md:87-135`;
  `rust/docs/COAST_BENCH.md:771-772`): the kernel
  `transvoxel/regular/sphere_16`, `block_task/single/sphere_16` and its two
  parts, `graph/single/ground_16` and `ground_16_fbm`,
  `generators/fjord_16`, the 26 lane cases and the two idle-tick cases. All
  75 on the M5 Pro at `fe8dc618`, two series
  (`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv`). The 13 lane sets on
  each kind of core of the A16
  (`rust/docs/benchmarks/android-1/README.md:36-50`).
- **The PROBE line** (`rust/demo/tools/stream_probe.gd:343`), one a phase:
  `calm_ms`, `worst_ms`, `over18`, `over25`, `probe_us`,
  `publish_usec_max`, `publish_usec_sum`, `render_ops`, `render_uploads`,
  `publish_usec_op`, `publish_usec_upload`, `resident_mesh_bytes`,
  `retained_mesh_bytes`, `stream_starved_updates`,
  `longest_stream_starved_run`. Phases: arrival, teleport, flight (300
  frames of 4 voxels, `:45-48`), step back (64 voxels, `:47`).
- **The PROBE edit line** (`rust/demo/tools/stream_probe.gd:350-357`): `frames`, `ms`,
  `editable`, `outside`, `left`, for strokes at rest and in flight.
- **`get_statistics`** (`rust/voxel-gdext/src/terrain.rs:517-575`): the five
  `time_*` phases, `render_ops`, `render_uploads`, `time_render_uploads`,
  `blocks_loaded`, `blocks_unloaded`, `meshes_built`, `meshes_dropped`,
  `resident_mesh_bytes`, `retained_mesh_bytes`, the two starvation counts.
  The core's phases are `TickTimings`
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:404-422`); timed only
  while a script reads the statistics.
- **The coast workloads** (`rust/scripts/benchmark-coast.py:28`, protocol
  `rust/docs/COAST_BENCH.md:1062-1089`): `frame_ms_p50_p95_p99_p999_max`,
  `gpu_ms_*`, `render_cpu_ms_*`, `loads_per_second`, `meshes_per_second`,
  `edit_to_next_frame`, `edit_to_collider`, `mesh_execution`,
  `mean_execution_us`, `mesh_bytes_per_second`
  (`COAST_BENCH.md:1524-1600`). The runner's `validate`
  (`rust/scripts/benchmark-coast.py:170-204`) checks the exit status, the marker, the
  absence of errors, the viewport, the frame-time percentiles, drawn frames
  and GPU samples, the wall time and the frame cap; it rejects a software
  viewport. It measures no voxel, block or sample count.
- **The headless server** (`rust/voxel-core/examples/headless_server.rs:184-208`,
  `:291`): a fixed-LOD core over the waves generator, viewer at 64 voxels,
  collision only; prints `meshes=`, `blocks=` (LOD 0), `calm_us=`,
  `max_process_us=`. `SERVER paging threads=16 meshes=512 blocks=1000
  calm_us=48786 max_process_us=5726` on the desktop
  (`rust/docs/RELEASE_GATE.md:410`).
- **M5 Pro streaming** (`rust/docs/benchmarks/m5-pro-2026-12-20/README.md`,
  Streaming and edits): arrival 68.7 ms, teleport 81.2 ms, `medium`, nine
  workers, headless probes that overlapped compiler activity.
- **Object edits** (the destructible actors, not the terrain):
  `surface_bench.gd`, `reinstall_bench.gd`, `bench-volume-edits.gd`,
  `destruction_allocation_guard` (`COAST_BENCH.md:199-234`, `:989-1039`).
  Not read for numbers here.

### Frame arithmetic on K

Build `75eb5f78`, `low` (4 levels, viewer at 128 voxels, colliders on
LOD 0), pool of one thread, `--max-fps 60`
(`rust/docs/RELEASE_GATE.md:242-247`, `:358`). A frame is 16.67 ms; the
time to calm counts from the arrival, the teleport, the last frame of the
flight or the step (`rust/demo/tools/stream_probe.gd:330-332`). One sample is 4 096th of a
block.

| Phase | Time to calm | Frames | Mesh uploads | A frame | Data blocks | Publication on the main thread |
|---|---|---|---|---|---|---|
| arrival | 100.2 ms | 6.0 | 152 | 25.3 | 1 104 (the A16's count) → 183.6 a frame | 10.703 ms = 1.78 ms a frame (10.7 %); worst update 7.90–7.94 ms (47 %), 9.1–9.4 without the budget |
| teleport | 83.0–83.1 ms | 5.0 | 115 | 23.1 | not printed | worst update 8.05–8.40 ms (48–50 %) |
| flight | 0 | 300 frames of motion | 208 in the 60-frame copy; 1 063 over 300 frames on the desktop at `high` | 3.5 | 751 a second in the desktop's stream workload (2 voxels a frame) = 12.5 a frame | worst update 8.36–8.38 ms |
| step back | 66.3–66.5 ms | 4.0 | 8 with the demo's budget, 15 in the copy, 61 with the geometry released | 2.0–3.8 | not printed | 4.4–4.7 ms; 14.0–14.6 released |
| edit stroke | 2 frames | 2.0 | the meshes of the touched blocks: 18 for 8 strokes in the headless server | — | 18 data blocks for 8 strokes | worst update with strokes in flight 8.44–9.16 ms |

Sources: calm, frames over 18 and 25 ms, publication
(`rust/docs/RELEASE_GATE.md:242-247`); the arrival's uploads and operations
(`:253`); the uploads of the one-microsecond copy (`:281-286`); the step
back (`:609`); strokes (`:299-321`); the headless server (`:411`); the
desktop's flight (`rust/docs/benchmarks/README.md:118-119`,
`COAST_BENCH.md:757`); the data blocks (`android-1/README.md:118-119`).

In samples a frame, the arrival loads 1 104 × 4 096 / 6.01 = 752 thousand and
meshes 152 × 4 096 / 6.01 = 104 thousand: 0.86 million in all, 51.5 million
a second on one thread. Of the 152 meshes 14 are at LOD 0, 52 at LOD 1, 47
at LOD 2 and 39 at LOD 3 (`COAST_BENCH.md:654-656`, `:694-698`): 138 stand
for 8 to 512 world voxels a sample, and it is the sample the frame pays for.

What one thread holds in a frame, from the benches (16.67 ms divided by the
time of a block, times 4 096):

| Core | Generator | Mesh block | Source |
|---|---|---|---|
| Linux desktop | fjord 2.29 M (`generators/fjord_16` 29.87 µs) | 1.60 M (`block_task/single/sphere_16` 42.68 µs, padding generated) | `rust/docs/RELEASE_GATE.md:89-92` |
| M5 Pro | fjord 1.90 M (35.98 µs); graph 0.96 M (70.91 µs); graph with FBm 0.43 M (160.23 µs) | 2.81 M (`sphere_16_halo` 24.29 µs, padding resident); 2.09 M (`sphere_16` 32.72 µs) | `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv` |
| Cortex-A55 | 0.42 M (*estimate*: the lanes' ratio 22.1 / 4.09 = 5.40 applied to the desktop's block) | 0.22 M (*estimate*: 54.4 / 7.36 = 7.39) | `rust/docs/benchmarks/android-1/README.md:38`, `:41` |
| Cortex-A78 | 0.97 M (*estimate*: 9.6 / 4.09 = 2.35) | 0.57 M (*estimate*: 20.7 / 7.36 = 2.81) | same |

No bench but `noise_lanes_bench` ran on the A16
(`android-1/README.md:29-34`): the two last rows scale a desktop block by
the ratio of its noise, which is 32 per cent of the fjord block on the
desktop (*counted*: 2 304 samples × 4.09 ns = 9.4 µs of 29.87) and 40 per
cent on the M5 Pro (`generators/parts/fjord_noise_16` 14.49 of 35.98 µs).

### What the arithmetic says about the limit

1. **At `low` the arrival is 0.86 M samples a frame, a third of one
   desktop thread's ceiling.** The benches explain 33 ms of generation,
   3.7–6.5 ms of meshing and 10.7 ms of publication: 47–50 of the 100
   CPU-ms. The other half is unsplit — the stream misses, the buffers, the
   queue, the planner's ticks, and frames in which the worker waits for the
   next round.
2. **The structure sets the time to calm at this load, not the CPU.** K
   takes 6 and 5 frames; a 32-thread machine without the scope took 5 and 6
   on an earlier build (`COAST_BENCH.md:617`). An edit takes 2 frames, the
   least there is between a stroke and the frame after the one that applies
   it (`RELEASE_GATE.md:313-316`).
3. **The single thread keeps up with the flight.** Four voxels a frame is
   twice the demo's stream workload (`COAST_BENCH.md:1068`), and the calm is
   0: the sustained load of a flight is small next to the arrival's.
4. **The main thread is where one bad frame is made.** One update without
   the budget publishes for 9.1–10.6 ms (55–64 per cent); one block with its
   collider costs up to 1.86 ms, so the 8 ms budget holds 4 such blocks or
   129 average ones. K renders nothing: on a real machine the game's own
   frame adds to this.
5. **Where the worker becomes the limit.** `high` takes 8 and 6 frames on K
   (133.6 and 99.8 ms; `RELEASE_GATE.md:397`). On an A55 the arrival's
   generation alone would be 178 ms and its meshing 27–48 ms (*estimate*):
   205–226 ms, 12–14 frames of one thread.
6. **On the real device the GPU is first.** At `low` the GPU takes 32–34 ms
   of a 44 ms frame and the main thread's other work 10–12 ms, not broken
   down; at `medium` 43–48 of 44–50 (`android-1/README.md:179-185`). That
   is 1.9–2.9 times the 16.7 ms budget before any voxel work. The terrain
   is not what the 15 s of the start waits for: all 152 meshes and 1 104
   data blocks are there (`:112-126`).

### What is missing

1. **A count of samples a frame.** The PROBE line times a phase and counts
   mesh uploads; it does not print `blocks_loaded` or `meshes_built`, though
   `get_statistics` carries both (`rust/voxel-gdext/src/terrain.rs:535-537`)
   and the probe reads the dictionary every frame
   (`rust/demo/tools/stream_probe.gd:248`). The 1 104 data blocks of the
   arrival come from another machine.
2. **A time per kind of task in the running terrain.** No statistic says how
   long a data-block task or a mesh task takes on the worker: what part of a
   load is the stream's miss, the generator, the buffer, the insertion.
3. **Numbers on a slow core.** On K's scope no Criterion case was run; on
   the A16 only the lanes.
4. **Numbers at HEAD.** The records are of `75eb5f78` and `fe8dc618`. From
   `75eb5f78` to `97a074e5` are 144 commits; in the paths of this area 29
   files changed, +1 970 / −454, among them `fjord.rs` (+185), `simple.rs`,
   the greedy mesher, `voxel_terrain_core.rs`, `planner.rs`,
   `publication_gate.rs`, `lod_terrain.rs` and `terrain.rs`.
5. **The main thread outside publication.** The children walk, the viewer
   collection and the instance saves are before the first timer; the
   collider's share of an upload is not separated from the mesh's.
6. **The collider on a weak machine as its own figure.** "A mesh with its
   collider costs up to 1.86 ms" is one number for two jobs.
7. **The stream's miss path**, and a drive that seeks: `streams_bench` times
   hits in the system's temporary directory
   (`rust/voxel-core/benches/streams_bench.rs:19-21`).
8. **Slow memory.** K caps the memory at 2 GiB and does not slow it
   (`RELEASE_GATE.md:14-17`); nothing varies a bandwidth or a cache.
9. **A returning viewer's arrival**, served from region files, in the probe:
   the probe always starts in an empty directory
   (`rust/demo/tools/stream_probe.gd:140`); only the desktop's headless server times a
   reload (`RELEASE_GATE.md:415`).
10. **`block_task/single/sphere_16_halo` on the Linux desktop** — the block
    a terrain gives a task; it has an M5 Pro figure and none on K's
    machine ([Not verified](#open-leads)).

### The missing measure, set the cheapest way

The measure that is missing for "voxels per frame on a weak machine" is a
count and a time per operation, on a slow core. Cheapest first:

1. **Count on the PROBE line** — a dozen lines in `stream_probe.gd` and one
   run under the scope that exists. `_tick` already reads the statistics
   every frame (`rust/demo/tools/stream_probe.gd:248`); take the difference
   of `blocks_loaded` and `meshes_built` over a phase, print them beside
   `render_uploads`, and the phase's samples a frame are their sum × 4 096
   over its frames. The command is that of `rust/docs/RELEASE_GATE.md:230-237`.
2. **Time the two kinds of task on the worker** — about twenty lines: an
   `Instant` at the start and the end of `LoadBlockForTerrainTask::run`
   (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:18402`) and of
   `MeshBlockTask::run` (`rust/voxel-core/src/meshers/mesh_block_task.rs:594`),
   summed into the statistics while `set_timings_enabled` is on. Two clock
   reads against 30–160 µs a task are nothing, and the split of item 2
   above follows: the load's total against the generator's bench figure.
3. **The per-sample benches on a little core** — no code: the Android
   helper's `--bench` route already builds a Criterion target for the
   device (`android-1/README.md:214-218` shows it for `noise_lanes_bench`);
   the same for `generator_bench`, `block_task_bench`, `meshers_bench` and
   `transvoxel_bench`, pinned with `taskset 01` to an A55 and `taskset 40`
   to an A78, replaces the two *estimate* rows with figures.
4. **The main thread on the device** — about ten lines: time the children
   walk and viewer collection (`rust/voxel-gdext/src/lod_terrain.rs:867-875`)
   with the existing `publication_started` / `published` helpers
   (`rust/voxel-gdext/src/terrain.rs:643-653`), and the collider inside an
   upload (`:4945-4950`) with `applied` (`:657`). The A16 record names this
   breakdown as work to do (`android-1/README.md:200-202`).
5. **Slow memory has no cheap proxy in the repository.** `resctrl` is not
   mounted on the desktop (`/sys/fs/resctrl` is empty, `mount | grep -c
   resctrl` gives 0), so a cache quota would need the owner; otherwise only
   a little core with a smaller cache stands in.

## Open leads

What the repository already names as open for this area.

**Not verified** (`rust/docs/RELEASE_GATE.md:648-696`):

- A real weak machine and a weak video card: K is an emulation with no
  renderer; only the owner measures the gate on the hardware (`:650-652`).
- NEON of the lane kernel on one device, a Galaxy A16 5G; no other ARM64
  device has run it (`:653-660`).
- The world lock not run on Windows or NFS; its 6.7–7.0 µs are of tmpfs
  (`:661-665`).
- The alignment of the functions, `-C llvm-args=-align-all-functions=6`: the
  kernel 4.2 per cent quicker in its own bench, never built into the
  extension, no whole series run (`:679-690`).
- `block_task/single/sphere_16_halo`, the block a terrain gives a task, not
  measured on a quiet host (`:691-696`).

**Decisions of the owner** (`rust/docs/RELEASE_GATE.md:698-737`):

- The block of meshing: the target of −10 per cent is lifted. The generation
  of the padding that D1 found is the bench's configuration, and "the
  gather is not changed"; what stays is the figure of the terrain's block
  (`:703-715`). X4 was gated on the assembly being a quarter of the block;
  at 6.0 per cent it is not (`:162-164`).
- The `low` profile keeps four levels at 77.4 per cent of `high`'s vertices;
  three levels end the world where the fog is not closed and "go only with a
  fog by profile" (`:716-718`; `rust/docs/COAST_BENCH.md:707-713`).
- A hardware CRC-32C: not done, "with its price on the worlds of version 4"
  (`:726-727`).
- The arenas of glibc: nothing changes in the demo or the extension
  (`:722-725`); not measured: 4 or 8 arenas, longer than 600 s, a reserved
  host (`rust/docs/COAST_BENCH.md:1477-1480`).
- The alignment flag goes into the build only on a gain the series of every
  bench shows (`:734-737`).

**In the protocol and the records:**

- Where the rest of a stroke's latency goes: "most of it is elsewhere, and
  where is not decided by this probe" (`rust/docs/COAST_BENCH.md:905-907`).
- A budget under a millisecond is not taken by the probe; the costliest
  operation was read by a throwaway copy outside the repository
  (`rust/docs/RELEASE_GATE.md:269-279`).
- On the A16: the stream probe did not run on the device; the breakdown of
  the fifteen seconds of the start and of the frame at `low` is work to do;
  `stream`, `voxelize`, `debris`, `save` and `endurance` were not run
  (`rust/docs/benchmarks/android-1/README.md:193-202`).
- The lanes: "Measurements on one M5 Pro do not establish the best choice
  for every Apple Silicon generation"
  (`rust/docs/benchmarks/m5-pro-2026-12-20/README.md`, Performance
  investigation); the switch is `rust/voxel-core/src/generators/noise.rs:30-38`.
- Memory growth in the headless soak "remains open"
  (`rust/docs/benchmarks/README.md:356-372`).
- The A16 frame target: "The A16 frame target remains open"
  (`rust/docs/BURST.md:5`).

**In the plans:**

- Deferred: terrain GPU generation and detail rendering
  (`ROADMAP.md:457-467`); "streaming one large source" and "moving collision
  under a fixed body budget" (`ROADMAP.md:211-216`); "caching repeated direct
  graph calls" (`ROADMAP.md:425-433`).
- "Compare update cost on A16 when a strike crosses a block boundary" for
  the fjord's passages (`ROADMAP.md:342-345`).
- Candidates for measured bottlenecks: dirty support summaries, sparse
  fields, reusable outputs ("generate expensive derivatives on workers",
  for a lower main-thread p95), paging integration, frame scheduling ("budget
  mesh uploads, dynamic shapes, fragments and instance updates together"),
  debris capacity (`rust/docs/DESTRUCTION_PLAN.md:720-739`).
- Deferred mobile investigations 1 and 2: trace the time from the first
  input on the A16; "separate time spent installing a group, waiting for a
  frame and stepping contacts"; recheck Android thread limits on a second
  class of device (`rust/docs/DESTRUCTION_PLAN.md:425-441`).
- R&D 4.7b: "measure how much time goes into emitting, copying and
  publishing face instances", full publication against changed ranges
  (`research/PLAN.md:41-45`); mobile cost with cache state, temperature and
  power mode (`research/PLAN.md:91-93`); the adaptive rule and its
  `K_limit` (`research/adaptive-cost-model.md:20-64`).
- "Give the A16 a separate visual budget", the fourth of the proposed order
  (`rust/docs/VOXEL_ENGINE_COMPARISON.md:210-229`).
- Object-edit latency on the A16: queue through publication 16.9 ms at the
  half, 40.4 at p99, where "these figures cannot isolate CPU speed"
  (`rust/docs/DEFERRED_CUTS.md:47-55`).

## Seeds

What each place suggests for more voxels at 60 fps on a weak machine. One
sentence an idea, at most three a place.

1. **Data-block task.** Derive a parent of a level from its loaded children
   by downsampling instead of sampling the generator again at each of the
   four strides. Cache a column's noises by (x, z, level) across the blocks
   stacked in y, since a column does not depend on y. Probe a region's file
   once and answer every miss inside it without a path canonicalization a
   block.
2. **Publication.** Build a block's collider lazily — when something can
   reach the block — or on the worker as a prepared shape, so an upload is a
   mesh alone. Pool the `MeshInstance3D` nodes and the packed arrays across
   exits and entries instead of allocating and freeing per block. Publish
   the blocks of one level in one ArrayMesh surface, so a frame uploads once
   where it now makes a node a block.
3. **Mesh task.** Pool the 19³ gather buffer per worker thread, as the
   output arrays are pooled. Hand the kernel a per-4³-cell sign summary so
   that interior runs skip without reading their eight samples. Measure
   `single/sphere_16_halo` on K's machine before changing the gather: it is
   the block a terrain pays and has one figure, from another machine.
4. **Tick.** Apply a plan in the tick that requested it when the planner
   thread has finished before the commit. Give a mesh task to a block whose
   last data block landed in the same tick, not in the next. Publish the
   coarse level of an arrival first, so the first frame after a teleport
   already shows the world.
5. **Noise kernel.** Take a row of eight or sixteen columns through the
   kernel at a time, to keep a little core's pipeline full. Sample the
   height noises once for a parent level's stride and reuse them below,
   where the detail is under a sample. Choose the kernel by a start-up
   measurement on the device, as the M5 Pro already needs the scalar one.
6. **Edit.** Downscale only the touched 8³ corner into the parent and copy
   only that corner of it, instead of seven whole blocks. Remesh a small
   edit directly when the pool is idle, skipping the queue's round trip.
   Let an edit's first mesh go out in the frame that made it when its blocks
   are resident.
7. **Streams.** Batch the loads of one region into one lookup, as
   `streams/region_4/load_all_lz4` already does at 2.9 µs a block against
   21.8 for one. Save a block's compressed form from the worker that
   generated it. Measure the miss and the seeking drive before trusting the
   hit figures for a weak machine.
8. **Draw.** Merge the blocks of one level into one mesh or one instanced
   draw, so a frame costs draws by level and not by block. Draw the far
   levels from a GPU instance buffer with an indirect count, the road R&D 1.9
   opened (`ROADMAP.md:193-195`), where the host's work already fell on every
   device. Give the A16 its own visual budget, as the engine comparison
   proposes (`rust/docs/VOXEL_ENGINE_COMPARISON.md:226-229`).

## Checks

Commands run in this session, all read-only; their outputs are what the
numbers above rest on.

```sh
git rev-parse HEAD; git branch --show-current
# 97a074e5de71b8cde50401aa01c1115fd862be37 / poc_new_math_formula
git log --oneline 75eb5f78..HEAD | wc -l                       # 144
git diff --stat 75eb5f78..HEAD -- rust/voxel-core/src/{meshers,generators,terrain,storage,tasks,streams} \
    rust/voxel-core/benches rust/voxel-gdext/src/{terrain,lod_terrain}.rs \
    rust/demo/tools/stream_probe.gd rust/scripts/benchmark-coast.py \
    rust/voxel-core/examples/headless_server.rs rust/demo/quality.gd   # 29 files, +1970 -454
wc -l rust/voxel-core/benches/*.rs                              # 9 files, 2392 lines
grep -c 'bench_function(\|bench_with_input(' rust/voxel-core/benches/*.rs
grep -rn <bench id> rust/docs                                   # which record quotes it
cat rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv               # 75 rows
git log -1 --format='%h %ad %s' --date=short -- <each record>
ls -A /sys/fs/resctrl | wc -l; mount | grep -c resctrl          # 0; 0
```

Arithmetic, by `python3 -I` on the quoted numbers: frames = calm / 16.667;
samples a frame = blocks × 4 096 / frames; share = time / 16.67 ms;
ceilings = 16 667 µs / the block's µs × 4 096; the A55 and A78 rows = the
desktop's block × (the core's lane ns / the desktop's lane ns); the M5 Pro
derivations (per-block times of the thread series, the noise's share of a
block) from `cpu.csv` by its final-run column.

## Not done

- Nothing was built or run: no bench, probe, workload or example. Every
  figure is from a committed record or recomputed from one.
- `rust/docs/COAST_BENCH.md:105-178` (the AMDGPU monitor) and the result
  records under `rust/docs/benchmarks/` other than the three read
  (`README.md`, `android-1`, `m5-pro-2026-12-20`) were not read for numbers.
- The object-edit fixtures (`surface_bench.gd`, `reinstall_bench.gd`,
  `bench-volume-edits.gd`) were read as protocol only.
- Whether the 1 104 data blocks of the arrival are the same on K as on the
  A16: not established; the two profiles share four levels and the viewer's
  distance of 128 voxels, and the mesh counts agree at 152.
- Why the arrival takes five to six frames on a 32-thread machine: the
  rounds were followed in the code as far as the planner being one tick
  behind and a mesh task needing its 3×3×3 data applied in an earlier tick;
  no trace confirms that these are all of it.
- `resctrl` was checked for presence only.
