# Meshing — survey

Branch `poc_new_math_formula` at `97a074e5`, read on 2026-12-25.
Nothing was built or run for this note, as the ask says: no cargo, no
Godot, no script of the repository. Every number below is quoted from a
document at the build that document names, or counted from the code with
the command or lines that give it; each one says which. Shares of a frame
are this note's arithmetic on a 16.67 ms frame (60 fps).

Paths are from the root of the repository. `K` is the release gate's
emulation of a weak machine: one CPU on two cores (`CPUQuota=100%`,
`MemoryMax=2G`, `taskset -c 0-1`), a Godot that renders nothing, under
`--max-fps 60` (`rust/docs/RELEASE_GATE.md:10-17`). On K the pool of a
terrain has one thread (`rust/docs/RELEASE_GATE.md:329-334`), as it has on
any machine of one or two cores: the automatic count is half the threads,
at least one (`rust/voxel-core/src/engine/thread_count.rs:10-35`).

The sources this note is about did not change between the build the gate
measured, `75eb5f78`, and HEAD: `git diff --stat 75eb5f78 HEAD --
rust/voxel-core/src/meshers/transvoxel
rust/voxel-core/src/meshers/mesh_block_task.rs
rust/voxel-core/src/meshers/voxel_mesher.rs
rust/voxel-core/src/storage/voxel_buffer.rs
rust/voxel-core/src/meshers/blocky` prints nothing. The cubes path changed
on 24 December (`3d42b570`, `04930e90`: packed face masks and their
selection) after every figure quoted here was taken.

## Summary

Per mesh block the dearest article is not in `meshers/`: it is the
publication on the main thread, 62 µs on average on K and up to 1.86 ms
with a collider, against a block of 42.68 µs on the worker, of which the
regular kernel is 26.58 µs (`rust/docs/RELEASE_GATE.md:147-158`,
`rust/docs/COAST_BENCH.md:949-956`).

On the worker the kernel is the block: 62 % of the bench's block on the
Linux desktop, and 88.5–88.8 % of the 24.3–24.4 µs block a terrain gives a
task on an M5 Pro, the one machine where that block has a figure
(`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:8-9`, `:70`).

Around the kernel the engine spends calls that no bench times: every
non-uniform block of a `VoxelLodTerrain` also scans six transition faces
through a virtual call per sample, every task builds and drops a 19³ gather
buffer, and 64 % of the mesh positions at the opening pose carry no mesh.

A stroke rebuilds whole blocks at every level and shows in 2 frames, the
floor of the pipeline; on a Galaxy A16 the mesh, the apply and the collider
of one cut take 36.5 ms of a 44 ms frame.

What limits the number today is CPU on the one pool thread for the kernel
and CPU and copies on the main thread for the collider and the `ArrayMesh`;
memory is not binding by the documented numbers (7.8–28.6 MB of resident
meshes on `low` under a 2 GB cap), and nothing measured says what slow
memory costs.

## Hot spots

More expensive first: by the documented cost of one block on the path the
demo's terrain takes, then the two other meshers by their bench figures.
"Counted" means read from the code, not measured.

| # | Where | What | Cost | Source |
|---|---|---|---|---|
| 1 | Publication of a mesh block on the main thread: `rust/voxel-gdext/src/terrain.rs:1225-1235`, `:260-288`, `:392-403`, `:5291-5361`, `:5408-5473`; `rust/voxel-gdext/src/lod_terrain.rs:2766-2823` | Every mesh is copied twice more on the main thread before Godot's own copy, and on a level with collision its regular triangles are de-indexed into a face list from which a `ConcavePolygonShape3D` is built. | One upload on K: 62 µs on average, the costliest 807–1859 µs = **4.8–11.2 % of a frame**; on the 32-thread desktop 190–260 µs standing still and 490–580 µs in flight. That is 1.45–44 times the 42.68 µs the worker spent on the same block. The arrival of `low` publishes 152 meshes in 10.7–11.1 ms over 6 updates; on K the publication of a flight is 373–374 ms over 300 frames = 1.25 ms a frame = 7.5 %. | `rust/docs/RELEASE_GATE.md:244`, `:253`, `:281-289`; `rust/docs/COAST_BENCH.md:753-767`, `:973-974`, `:614`; ratios are this note's arithmetic. |
| 2 | Regular kernel: `rust/voxel-core/src/meshers/transvoxel/regular.rs:172-506`, `:513-531`; output `rust/voxel-core/src/meshers/transvoxel/structures.rs:82-101` | A scalar loop reads 17 408 samples (4.25 for each of 4096 cells) to find the cells that cross the surface, then 12 more samples and a square root for every vertex it creates, and pushes each vertex into three `Vec`s. | `transvoxel/regular/sphere_16` **26.58 µs = 62 % of the 42.68 µs block** on the Linux desktop; 21.70 / 21.50 µs on an M5 Pro, where the block a terrain gives a task is 24.44 / 24.29 µs and the kernel is **88.5–88.8 %** of it. 888 vertices, 3912 indices: 29.9 ns a vertex, 51 168 B of output. 0.16 % of a frame a block; at the sphere's cost the 152 blocks of an arrival are 4.04 ms = 24 % of a frame if one thread meshed them in one frame. | `rust/docs/RELEASE_GATE.md:147-158`; `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:8-9`, `:70`; `REPORT.md:46`; counts from `regular.rs:222-244`, `:393-396`. |
| 3 | An edit rebuilds whole blocks at every level: `rust/voxel-core/src/terrain/voxel_terrain_core.rs:4198-4203`, `:17023-17028`, `:12100-12122`; `rust/voxel-core/src/meshers/mesh_block_task.rs:464-562` | A stroke invalidates every mesh block its changed voxels reach; each is gathered, meshed and uploaded whole, with its collider, at each level the edit is downscaled into. The kernel has no partial path. | 8 strokes remesh 18 blocks and the terrain calms in 3 frames on the desktop; a stroke shows in 2 frames (33 ms) on K, the least there is. On the Galaxy A16 the mesh job of a cut takes 17.3 ms, its apply 8.3 ms and its collider 10.9 ms: **36.5 of a 44 ms frame**, and the cut is on screen 221 ms after its request at the half. | `rust/docs/RELEASE_GATE.md:411`, `:299-311`; `rust/docs/HEADLESS.md:82-85`; `rust/docs/benchmarks/android-1/README.md:130-142` (build `a3a0e292`). |
| 4 | Transition passes of a variable-LOD block: `rust/voxel-core/src/meshers/builtin.rs:437-448`; `rust/voxel-core/src/meshers/transvoxel/transition.rs:240-247`, `:280-284`, `:331-356` | Every non-uniform block scans all six faces for transition cells through `&dyn RegularMesherInput`, a virtual call per sample, and resets a 361 × 52 B reuse cache per face, whether or not a coarser neighbour exists. The last level builds them too, though its mask is always `NONE`. | **Not measured**: no bench sets `lod_hint` (`rust/voxel-core/benches/block_task_bench.rs:198`, `mesh_block_bench.rs:79`, `meshers_bench.rs:216-219`). Counted: 64 cells a face, 384 a block, 1–9 samples each, so 384–3456 virtual samples a block; 18 772 B of cache defaults a face, 112 632 B a block, 8.2 times the 16-bit SDF the block reads (13 718 B). | Counted from the lines named; the flag is `lod_hint: true` for every level at `rust/voxel-core/src/terrain/voxel_terrain_core.rs:12114`, `:16905`; the last level's mask at `rust/voxel-core/src/terrain/variable_lod_coverage/transitions.rs:61-68`. |
| 5 | The gather: `rust/voxel-core/src/meshers/mesh_block_task.rs:502`, `:891-925`, `:948-1035`; copies `rust/voxel-core/src/storage/voxel_buffer.rs:892-909`, `:1701-1753`, `:2131-2191` | Each task makes an empty `VoxelBuffer`, `create`s it at 19³, materialises each used channel on the first copy and fills it with up to 27 regions copied row by row along Y, under a settings lock, a region lock and the level map's read lock; then drops it. | Assembly alone 2.55 µs = **6.0 % of the block** on the Linux desktop, measured with only the centre block resident; 3.24–3.30 µs = 9.9–10.1 % on an M5 Pro. On the M5 Pro the block a terrain gives a task costs 2.74–2.79 µs outside the kernel (11.2–11.5 % of it). Counted: 6859 voxels gathered for 4096 cells, 13 718 B in 16-bit; 42 875 for a 32³ mesh block. | `rust/docs/RELEASE_GATE.md:147-158`, `:210-220`; `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:6-9`, `:70`. |
| 6 | Demand for meshes that carry none: `rust/voxel-core/src/terrain/voxel_terrain_core.rs:12062-12072`; `rust/voxel-core/src/meshers/builtin.rs:480-487`; `rust/voxel-core/src/storage/voxel_buffer.rs:877-888` | A level's mesh box is rounded to whole chunks and merged with the padded box of the finer level, so the terrain asks for the mesh of every position in it; each waits for a 3×3×3 halo of data blocks and pays a gather to conclude it is empty. | At the opening pose the boxes of LOD 0–3 hold 64, 144, 144 and 96 positions, of which 14, 52, 47 and 47 carry a mesh: **448 tasks, 288 without geometry = 64 %**. On `low` the quality check counts 152 meshes at the same pose. | `rust/docs/COAST_BENCH.md:653-656`, `:663-667`, `:696-699`. |
| 7 | Cubes mesher: `rust/voxel-core/src/meshers/builtin.rs:628-661`, `:674`, `:691-718`; `rust/voxel-core/src/meshers/cubes/greedy.rs:72-100`, `:205-211`, `:266-270`; `rust/voxel-core/src/meshers/cubes/arrays.rs:11-18` | Each build widens an 8/16-bit channel into a `Vec<u32>`, copies the palette, allocates a mask per axis and fresh output arrays (nothing pooled), and in the scalar path takes the colour of both voxels of every face pair of the halo. | `meshers/cubes/greedy` **43.82 / 42.02 µs** and `simple` 41.05 / 40.63 µs a 16³ block on an M5 Pro: dearer than the transvoxel kernel, and greedy is not quicker than simple on that block. On devices a 64³ arch builds in 4.478 → 0.358 ms scalar → packed on a Mac and 6.164 → 1.455 ms on a Galaxy A16, with no shorter time to the final draw on the phones; a pick strike on a 28 × 15 × 13 volume cost 29.60 → 17.24 ms of mesh and shape on the A16. | `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:30-31`; `research/rd04-2b-packed/README.md:5`, `:17-18`; `research/ore-updates/README.md:18`, `:39`. |
| 8 | Blocky mesher: `rust/voxel-core/src/meshers/builtin.rs:892-903`, `:917-932`, `:941-943`; `rust/voxel-core/src/meshers/blocky/mesher.rs:476-483` | Each build allocates one `BlockyArrays` per material of the library and reads the type id of every voxel of the padded block; a channel kept in 32 or 64 bits, or as one value, is narrowed voxel by voxel through `get_voxel`. | `meshers/blocky/lodge_library` **57.27 / 57.13 µs** a 16³ block on an M5 Pro, the dearest of the three meshers there; no figure on any other machine, none on a phone. | `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:29`. |

### 1. Publication of a mesh block on the main thread

This is where the mesher's output goes; it is outside `meshers/`, and
`paging.md` in this folder has it as its first hot spot. Kept here for what
the output's shape costs.

`MeshArrays` is a struct of arrays: 12 B position, 12 B normal and a
16-byte `LodAttrib` a vertex, 4 B an index (`rust/voxel-core/src/meshers/transvoxel/structures.rs:11-26`,
`:68-76`). `reduce_render_events` makes a `Vec<PendingRenderSurface>` and a
`PendingCollisionGeometry` per mesh event, each by a per-vertex
`map().collect()` (`rust/voxel-gdext/src/terrain.rs:1225-1235`,
`:260-288`); `array_mesh_from_surfaces` then makes a `PackedVector3Array`,
a `PackedFloat32Array` and a `PackedInt32Array` per attribute and hands
them to `add_surface_from_arrays`, Godot's copy (`:5297-5353`). For the
bench's sphere that is 51 168 B touched three times, plus 1304 × 36 B of
collision faces before the shape's own build (`:5430-5439`).

How many a frame: none while a viewer stands still and the terrain is
calm. An arrival on K in `low`: 152 uploads among 573 operations, 62 µs an
upload (`rust/docs/RELEASE_GATE.md:253`), inside a worst update of
7897–7938 µs (`:244`). A flight of 4 voxels a frame for 300 frames on the
desktop, with a budget of six meshes: 1063 uploads, 3.5 a frame
(`rust/docs/COAST_BENCH.md:757`); on K in `low` with the demo's budget the
flight's publication is 373–374 ms, 1.25 ms a frame (`:614`). The demo's
budget is 8000 µs an update (`rust/demo/world.gd:148`); at 1.86 ms a mesh
with its collider it fits 4.3 of them.

The collider is the dear part: "What a profile saves is the colliders"
(`rust/docs/COAST_BENCH.md:621-625`), and "A collider is the dear part of
publishing a block" (`rust/demo/quality.gd:37-38`).

### 2. Regular kernel

`build_regular_mesh_with_textures` walks 16 × 16 × 16 cells; each cell
reads a column of 4 samples at its far side and shares the near one, and
skips the cell when all 8 signs agree (`rust/voxel-core/src/meshers/transvoxel/regular.rs:222-244`).
A created vertex costs two central-difference gradients, 6 samples each,
and a square root (`:393-396`, `:513-531`), then three `Vec` pushes
(`rust/voxel-core/src/meshers/transvoxel/structures.rs:82-101`). The input
is a flat typed slice: the 16-bit path is monomorphized and decodes a
sample with one multiply (`rust/voxel-core/src/meshers/builtin.rs:202-225`,
`:460-477`). A block of 19³ in 16 bits is 13 718 B, a first-level cache
and less; the kernel is compute, not memory, on the machines measured.

Two resets precede the cells on every build: the two regular decks of 361
cells × 20 B = 14 440 B (`rust/voxel-core/src/meshers/transvoxel/structures.rs:175-182`).

Before the kernel `is_uniform` scans the gathered channel to the first
value that differs, or to the end for a uniform block that a materialised
neighbour forced into a dense buffer
(`rust/voxel-core/src/meshers/builtin.rs:481`;
`rust/voxel-core/src/storage/voxel_buffer.rs:877-888`).

Scaling with the block on the M5 Pro: 21.5, 114.1 and 633.4 µs for the
16³, 32³ and 64³ spheres, 5.25, 3.48 and 2.42 ns a cell
(`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:70-72`).

`block_task/mt`, on scoped threads with generation in the loop and a
shared pool: 42.5 µs a block on one thread, 23.1 on two, 12.4 on four and
8.5 on eight, speedups of 1.84, 3.43 and 4.99
(`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:2-5`). Eight threads
return five. On the machine the question asks about there is one.

### 3. An edit rebuilds whole blocks at every level

"Meshes are invalidated around the voxels that changed: narrower than the
requested area when the editor only wrote part of it, and than their blocks
when it wrote a corner of each" (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:4198-4201`).
In the legacy octree mode the arrival of one data block queues the mesh box
of its voxel box padded by one, up to 8 mesh blocks of 16³ at a corner
(`:17023-17028`, in `try_legacy_variable_apply_load_response` at `:16922`).
Each remeshed block runs the whole task again: the gather, the kernel, the
six transition faces, the upload and the collider.

The mesher of the terrain was never timed on a phone. The A16 record
times a cut of the fracture add-on, a path of its own through the
destruction queue (`rust/docs/COAST_BENCH.md:1419`): the mesh job 17.3 ms,
the apply 8.3 ms, the collider 10.9 ms at `low`, in frames of 44.2 ms
(`rust/docs/benchmarks/android-1/README.md:92`, `:130-142`). "The rest of
the latency is the wait for the updates that carry each step from one to
the next, one a frame" (`:138-139`).

On the desktop, uncapped, the endurance trial "loaded 74,234 blocks, built
37,182 meshes" in 180 s (`rust/docs/COAST_BENCH.md:1423-1425`): 207 meshes
a second, 3.4 a frame at 60 fps.

### 4. Transition passes of a variable-LOD block

`build_cells` ends with six calls of `build_transition_mesh_with_textures`
whenever `lod_hint` is set (`rust/voxel-core/src/meshers/builtin.rs:437-448`),
and a `VoxelLodTerrain` sets it for every mesh task
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12114`, `:16905`). The
pass takes `&dyn RegularMesherInput` (`rust/voxel-core/src/meshers/transvoxel/transition.rs:240-241`),
so each of its samples is a virtual call where the regular path has an
index; its header says why: "the `&dyn` remains only where callers pass the
enum-dispatched adapter (transition passes, Bit64 fallback)"
(`rust/voxel-core/src/meshers/transvoxel/regular.rs:7-9`).

Each face resets the 2D reuse cache to 361 cells of `[-1; 12]` and a zero
word, 18 772 B, before it scans its 8 × 8 cells (`transition.rs:280-284`,
`:331-356`; `structures.rs:202-209`, `:227-240`). With the regular reset a
non-uniform block writes 127 072 B of cache defaults, 9.3 times the SDF it
reads. Counted, not measured.

The terrain knows which faces stitch: `TransitionMask::for_block` gives
`NONE` to the last level and a bit to each face whose neighbour of the
same level is not active (`rust/voxel-core/src/terrain/variable_lod_coverage/transitions.rs:61-85`).
The mask reaches the renderer as an instance shader parameter that hides
the triangles of the other faces (`rust/voxel-gdext/src/terrain.rs:5280-5286`),
and a mask change alone is no remesh (`:1196-1197`, `:4970-4974`), which is
why all six are built. What that costs in vertices and bytes is in no
figure.

### 5. The gather

`run_meshing` makes `VoxelBuffer::with_size(Vector3i::zero())`
(`rust/voxel-core/src/meshers/mesh_block_task.rs:502`); the gather
`create`s it at the padded size, takes the settings, a region read lock and
the level map's read lock, and copies each channel of each of up to 27
resident blocks into its sub-region (`:891-925`, `:983-1018`). The first
dense source materialises the channel, 6859 × 2 B in 16-bit
(`rust/voxel-core/src/storage/voxel_buffer.rs:1728-1731`, `:892-909`), and
the rows go one by one along Y: 256 copies of 32 B for the centre block and
at most 256 short ones for each neighbour (`voxel_buffer.rs:2140-2172`).
The task returns the output to the pool but the gather buffer to the
allocator.

The block a terrain gives a task, with the 3×3×3 halo resident, is
`single/sphere_16_halo`: 24.44 / 24.29 µs against 32.79 / 32.72 µs for the
bench's block, 25.5–25.8 % less
(`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:8-9`). The release gate
has no figure for it on its machine (`rust/docs/RELEASE_GATE.md:691-696`).

### 6. Demand for meshes that carry none

A mesh is asked only once the data blocks of its halo are there
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12062-12072`), and it
is asked for every position of the level's box. The boxes are rounded to
even chunks and merged with the padded parent of the finer level, four to
six chunks a side (`rust/docs/COAST_BENCH.md:653-656`). At LOD 0 of the
opening pose 64 positions are meshed and 14 carry a mesh; at LOD 1, 144 and
52. The 288 empty tasks cost a gather each and the generation of the data
their halos waited for; 448 is of the boxes as the guide lists them for
five levels, and a last level's box is smaller (`:696-699`). On `low` the
fourth level is the last and loses the rounding, 47 become 39, and the
quality check counts 152 meshes at the first pose (`:665`).

### 7. Cubes mesher

`voxel_slice` borrows a 32-bit channel and otherwise widens the whole
padded block into a `Vec<u32>`, 5832 × 4 B for 18³
(`rust/voxel-core/src/meshers/builtin.rs:655-661`). `build` clones the
palette, a fixed array, into its colour closure (`:674`;
`rust/voxel-core/src/meshers/cubes/palette.rs:17-20`), takes a 64-cell
sample to choose the packed path (`:693-696`;
`rust/voxel-core/src/meshers/cubes/greedy.rs:72-100`), allocates a mask per
axis (`greedy.rs:205-211`) and starts from default output arrays (`builtin.rs:691-692`).
The scalar deck scan takes the colour of both voxels of every face pair: 3
axes × 16 decks × 256 pairs × 2 = 24 576 lookups a 16³ block
(`greedy.rs:266-270`). A colour is 16 B of floats on the way out
(`rust/voxel-core/src/meshers/cubes/arrays.rs:11-18`) and 4 B in a
`PackedColorArray`.

The demo's destructible add-on and its mine use this mesher
(`rust/demo/addons/rivenfjord/destructible.gd:10`,
`rust/demo/mine/vein.gd:10`), synchronously on the main thread for the
small volumes (`research/ore-updates/README.md:16-18`).

### 8. Blocky mesher

`TypeIds::of` borrows a channel of 8 or 16 bits and narrows any other one
voxel by voxel (`rust/voxel-core/src/meshers/builtin.rs:917-932`,
`:892-903`); `build` makes one `BlockyArrays` per indexed material of the
library on every call (`:941-943`) and the loop visits every voxel of the
padded block (`rust/voxel-core/src/meshers/blocky/mesher.rs:476-483`).
The transvoxel mesher's pool of arrays serves it not at all.

## Measures

### What exists

- **Criterion ids** of this area, all registered in
  `rust/voxel-core/Cargo.toml:78-129`:
  - `transvoxel/regular/sphere_{16,32,64}` — the kernel alone on a raw
    `f32` slice, LOD 0, no pool; throughput in cells
    (`rust/voxel-core/benches/transvoxel_bench.rs:94-124`).
  - `block_task/single/sphere_16` (centre resident, padding generated) and
    `sphere_16_halo` (3×3×3 resident, padding copied); throughput in
    voxels of a block (`rust/voxel-core/benches/block_task_bench.rs:184-241`).
  - `block_task/mt/{1,2,4,8}_threads` — 16 blocks a thread on scoped
    threads, a shared pool (`:253-312`).
  - `block_task/parts/{generate_16,gather_16}` — the block taken apart
    (`:377-475`); its gather is timed without the locks a task takes
    (`:374-376`).
  - `mesh_block/single/sphere_16`, `mesh_block/multi/sphere_16/32` —
    through the real `ThreadedTaskRunner`, four threads
    (`rust/voxel-core/benches/mesh_block_bench.rs:89-131`).
  - `meshers/blocky/lodge_library`, `meshers/cubes/{greedy,simple}`,
    `meshers/transvoxel/fjord_lod{1,2,3}` — `VoxelMesher::build` on blocks
    of the demo's fjord; throughput 4096 voxels a block
    (`rust/voxel-core/benches/meshers_bench.rs:149-232`).
- **The PROBE line** of the stream probe
  (`rust/demo/tools/stream_probe.gd:343`): `calm_ms`, `worst_ms`,
  `over18`, `over25`, `publish_usec_max`, `publish_usec_sum`, `render_ops`,
  `render_uploads`, `publish_usec_op`, `publish_usec_upload`,
  `resident_mesh_bytes`, `retained_mesh_bytes`, `stream_starved_updates`,
  `longest_stream_starved_run`; the edit line `frames` and `ms` (`:353`).
- **Statistics**: `meshes_per_second` and `loads_per_second` by changes in
  completed counts (`rust/docs/COAST_BENCH.md:1569-1572`); the destruction
  queue's `mesh_execution` and `mesh_bytes_per_second` (`:1587-1588`,
  `:1419-1421`).
- **Headless server**: `SERVER paging … meshes= blocks= calm_us=
  max_process_us=` and `SERVER edit strokes= edited= remeshed=`
  (`rust/docs/RELEASE_GATE.md:410-416`).
- **Quality check**: meshes and vertices of a terrain at three poses
  (`rust/docs/RELEASE_GATE.md:361-367`).

### Numbers and the builds they belong to

Linux desktop of 32 threads, the release gate at `75eb5f78` (19 December
2026), `rust/docs/RELEASE_GATE.md:147-158`, `:185-190`:

| id | µs |
|---|---:|
| `transvoxel/regular/sphere_16` | 26.58 (base `074095f0` 26.87–27.08; `1990e2f9` 27.88–28.10; functions aligned to 64 B: 26.89 against 26.91) |
| `block_task/single/sphere_16` | 42.68 (base 42.45; `1990e2f9` 43.33 against 43.40) |
| `block_task/parts/generate_16` | 13.22 |
| `block_task/parts/gather_16` | 15.77 |

Apple M5 Pro of 18 threads, two runs, 300 ms of warm-up, one second and 15
samples a case, test builds that embed `fe8dc618` (20 December 2026) —
"not a reference Linux machine or a previous release"
(`rust/docs/benchmarks/m5-pro-2026-12-20/README.md:3-8`, `:87-89`;
`cpu.csv`):

| id | primary / final, µs | line |
|---|---:|---|
| `transvoxel/regular/sphere_16` | 21.70 / 21.50 | `cpu.csv:70` |
| `transvoxel/regular/sphere_32` | 114.5 / 114.1 | `cpu.csv:71` |
| `transvoxel/regular/sphere_64` | 636.9 / 633.4 | `cpu.csv:72` |
| `block_task/single/sphere_16` | 32.79 / 32.72 | `cpu.csv:8` |
| `block_task/single/sphere_16_halo` | 24.44 / 24.29 | `cpu.csv:9` |
| `block_task/parts/gather_16` | 11.60 / 11.58 | `cpu.csv:6` |
| `block_task/parts/generate_16` | 8.30 / 8.34 | `cpu.csv:7` |
| `block_task/mt/{1,2,4,8}_threads` | 681 / 681, 731 / 738, 807 / 793, 1090 / 1091 | `cpu.csv:2-5` |
| `mesh_block/single/sphere_16` | 28.91 / 29.05 | `cpu.csv:28` |
| `mesh_block/multi/sphere_16/32` | 381.8 / 382.6 | `cpu.csv:27` |
| `meshers/blocky/lodge_library` | 57.27 / 57.13 | `cpu.csv:29` |
| `meshers/cubes/greedy` | 43.82 / 42.02 | `cpu.csv:30` |
| `meshers/cubes/simple` | 41.05 / 40.63 | `cpu.csv:31` |
| `meshers/transvoxel/fjord_lod1` | 36.08 / 35.90 | `cpu.csv:32` |
| `meshers/transvoxel/fjord_lod2` | 32.78 / 32.70 | `cpu.csv:33` |
| `meshers/transvoxel/fjord_lod3` | 31.42 / 31.22 | `cpu.csv:34` |

`paging.md:272-281` in this folder says the paging benches and
`mesh_block/multi` are in no document, and `binding.md:299`, `:393` that
the block a terrain gives a task is not yet measured. Each has a figure in
this `csv`, which `measures.md:19-21` lists. On the M5 Pro the parts of
the block are from different harnesses and add up to 33.3 µs against its
32.8.

Older: the pilot's 28.5 µs for the 16³ sphere against the C++ harness's
44.1 (`REPORT.md:61-66`); about 25, 147 and 909 µs for the three spheres on
macOS arm64 and 58 µs for a block with its centre resident before the
padding was gap-filled (`REPORT.md:107-108`); 42.6 µs for a block task at
`19ced249` (`doc/source/streams.md:284-287`); a mesh grid of 32³ shows 16
meshes for 64, and a one-voxel edit's replacement takes 1.87–2.02 ms for
0.52–0.61 (`REPORT.md:106`).

### What is missing

1. **No bench times a block with its transition faces.** Every harness
   builds with `lod_hint: false`
   (`rust/voxel-core/benches/block_task_bench.rs:198`,
   `mesh_block_bench.rs:79`, `meshers_bench.rs:216-219`), which no mesh
   task of a `VoxelLodTerrain` does (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:12114`).
   The demo's terrain is meshed in no bench.
2. **No bench of a mesher on K or on a phone.** In the scope of K ran
   the stream probe and the quality check, no bench; on the A16 the noise
   lanes and the demo's workloads, whose one figure of meshing is the mesh
   job of a cut (hot spot 3)
   (`rust/docs/benchmarks/android-1/README.md:29-58`, `:76-142`, `:198-202`). The
   little core of that phone runs the four-lane noise kernel 2.3–2.6 times
   slower than its big one and the scalar call 3.6–4.2 (`:52-57`); what it
   does to the kernel of meshing is not known.
3. **The M5 Pro figures are one functional run**, a second of measurement
   and 15 samples, on blocks of spheres and single blocks of the fjord.
   No series under the gate's protocol exists for `meshers_bench`,
   `mesh_block_bench`, `block_task/mt` or the 32³ and 64³ spheres.
4. **No split of a terrain's block** into gather, kernel, transition faces
   and lock waits. The gate's decomposition is of the bench's block, which
   generates its padding; the M5 Pro's is a rest of 2.74–2.79 µs.
5. **No split of an upload** into the two copies, the `ArrayMesh` and the
   collider: only the whole (`publish_usec_upload`) and the sentence that
   the collider is the dear part.
6. **Nothing counts voxels.** Benches count blocks of 4096 or cells; the
   probe counts meshes and operations. Padded samples gathered, cells
   visited, tasks that end empty and bytes copied a frame are in no counter.
7. **No share of a level's vertices** that belong to transition faces
   without a seam, built and uploaded to be hidden.
8. **No measure of the memory a task churns**: the gather buffer a task,
   the cubes and blocky arrays a build, the cache resets a block. The
   limit record shows only that allocation matters: with
   `MALLOC_ARENA_MAX=2` "the mesh job of a cut in `voxelize`" takes 16 %
   longer (`rust/docs/COAST_BENCH.md:1430-1431`, `:1469-1470`).

## Open leads

Moves the documentation already names as open:

- `single/sphere_16_halo`, the block a terrain gives a task: "it was not
  yet measured on a quiet host, so the block of a terrain has no figure of
  its own" — `rust/docs/RELEASE_GATE.md:691-696`. The owner: "What stays
  of the item is the figure of the block as a terrain gives it … the gather
  is not changed" — `rust/docs/RELEASE_GATE.md:703-715`. One figure exists,
  on an M5 Pro (`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:9`).
- The alignment of the functions of the release build: with
  `-C llvm-args=-align-all-functions=6` the kernel takes 4.2 % less in its
  bench; "the flag was neither built into it nor measured in the demo",
  "No whole series has run", and it goes in "only on a gain that the series
  of every bench shows" — `rust/docs/RELEASE_GATE.md:679-690`, `:734-737`.
- A real weak machine and a weak video card: "Only the owner measures the
  gate on the hardware itself" — `rust/docs/RELEASE_GATE.md:650-652`.
- `low` keeps four levels at 77.4 % of `high` in vertices; "three levels
  for `low` only together with a fog by profile … That is a decision on how
  `low` looks, and the user's to make" —
  `rust/docs/RELEASE_GATE.md:716-718`; `rust/docs/COAST_BENCH.md:707-713`.
- Where the latency of a stroke goes besides publication: "most of it is
  elsewhere, and where is not decided by this probe" —
  `rust/docs/COAST_BENCH.md:905-907`.
- The mesh grid: "A larger mesh can reduce the number of draw calls on wide
  surfaces, but a small edit can require rebuilding more geometry. For
  frequent brush edits, start with 16 and measure in your scene" —
  `doc/source/terrain_setup.md:131-134`; the one measurement,
  64 → 16 meshes and 0.52–0.61 → 1.87–2.02 ms an edit, in
  `REPORT.md:106`.
- Mesh simplification exists and is off by default
  (`rust/voxel-core/src/meshers/builtin.rs:300-310`;
  `doc/source/meshers.md:41`); no document measures it.
- "Worker scheduling and upload batching: measure terrain runners, optional
  LOD planner, object queue wait, mesh upload and collision installation
  separately … Track edit-to-visible latency as well as throughput" —
  `rust/docs/ARCHITECTURE_AUDIT.md:253`; "A separate GPU-driven terrain
  renderer remains outside the measured changes" — `:286-287`.
- The plan's candidates for measured bottlenecks: "Reusable outputs: share
  immutable collision descriptors … Generate expensive derivatives on
  workers"; "Paging integration: share read-only SDF windows by block
  revision"; "Frame scheduling: budget mesh uploads, dynamic shapes,
  fragments and instance updates together" —
  `rust/docs/DESTRUCTION_PLAN.md:731-733`.
- "Terrain GPU generation and detail rendering … require a separate scope
  decision" — `ROADMAP.md:464-467`; `AGENTS.md:409-412`.
- 4.7b: "measure how much time goes into emitting, copying and publishing
  … Compare full publication, changed ranges and a whole-buffer fallback" —
  `research/PLAN.md:41-45`.
- The packed cube masks: "Persistent masks and incremental maintenance
  remain open" — `research/rd04-2b-packed/README.md:53`.
- The phone: "The stream probe did not run on the device"; "The breakdown
  of the fifteen seconds of the startup and of the frame at `low` is work
  to do" — `rust/docs/benchmarks/android-1/README.md:198-202`.
- "Record the time until a player and a loaded cart can use the opening"
  for a pick stroke inside a block and across a boundary —
  `research/PLAN.md:55-59`.
- The arenas between a limit of 2 and the default: "Not measured" —
  `rust/docs/COAST_BENCH.md:1477-1480`.
- `retain_mesh_geometry = 0` "is for a terrain whose viewers do not come
  back to what they leave, or where the memory is worth the meshes" —
  `rust/docs/COAST_BENCH.md:556-558`.
- The four other times of the statistics were "taken by a probe outside the
  repository" — `rust/docs/COAST_BENCH.md:808-815`.

## Seeds

One line an idea, at most three a hot spot. None is developed here.

**1. Publication**
- Fill Godot-layout buffers on the worker straight from `MeshArrays`, so
  `from_surface` and `array_mesh_from_surfaces` hand Godot a pointer
  instead of two more copies (`rust/voxel-gdext/src/terrain.rs:260-288`,
  `:5297-5335`).
- Build the shape's face list on the pool and only `set_faces` on the main
  thread, or give the finest level boxes instead of one concave shape a
  block (`:5430-5439`; `rust/docs/DESTRUCTION_PLAN.md:731`).
- Store the normal and the secondary position at 16 bits each and the three
  masks in one word: 40 B a vertex become 28 through all three copies and
  the upload (`rust/voxel-core/src/meshers/transvoxel/structures.rs:11-26`).

**2. Regular kernel**
- Take the sign of the 19³ samples once as a bitmap and visit only the
  cells whose neighbourhood holds both signs, with the bitwise test the
  cubes mesher already has (`rust/voxel-core/src/meshers/cubes/packed.rs:1-58`).
- Compute a corner's gradient once and reuse it for the cells and the
  vertices that share the corner, instead of 12 samples a vertex
  (`rust/voxel-core/src/meshers/transvoxel/regular.rs:393-396`, `:513-531`).
- Write a vertex as one record into one buffer, one push and one copy
  (`rust/voxel-core/src/meshers/transvoxel/structures.rs:82-101`).

**3. An edit**
- Remesh only the cells of the changed voxel range padded by two and
  splice their triangles into the arrays the block keeps, instead of the
  whole 16³ block for a stroke
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:4198-4203`).
- Let the visual of an edit go out in one update and its collider in a
  later one, the collider being the dear half: `collision_update_delay`
  exists and the demo sets it to zero (`rust/voxel-gdext/src/terrain.rs:4930-4954`;
  `rust/demo/world.gd:144`).
- Cancel a task whose block took a newer revision before it enters the
  kernel, not only between the gather and the build
  (`rust/voxel-core/src/meshers/mesh_block_task.rs:515-525`).

**4. Transition passes**
- Hand the mesher the block's transition mask, or the least its level, and
  build the faces that stitch; the last level never has one
  (`rust/voxel-core/src/terrain/variable_lod_coverage/transitions.rs:61-68`).
- Make the transition pass generic over its input as the regular one is, so
  a sample is an index (`rust/voxel-core/src/meshers/transvoxel/transition.rs:240-241`).
- Reset the 2D reuse cache once a block, or only the rows a face touches,
  instead of 18 772 B a face (`transition.rs:280-284`).

**5. The gather**
- Keep a padded buffer per pool thread across tasks, as the pool keeps the
  outputs (`rust/voxel-core/src/meshers/mesh_block_task.rs:502`;
  `rust/voxel-core/src/meshers/voxel_mesher.rs:335-427`).
- Let the kernel read the centre block in place and copy only the rim:
  2763 voxels instead of 6859 (`mesh_block_task.rs:994-1018`).
- Copy a region in one call where source and destination strides agree,
  not in 16-voxel rows (`rust/voxel-core/src/storage/voxel_buffer.rs:2140-2172`).

**6. Demand for empty meshes**
- Let a block say whether its samples can cross zero, as a generator's
  `GenResult` already says whether finer levels may be skipped
  (`rust/voxel-core/src/generators/base.rs:54-60`), and ask no mesh for a
  halo of 27 that cannot.
- Mesh the coarse levels in 32³ blocks: four times fewer positions a level,
  at 3.1–3.9 times the replacement after an edit (`REPORT.md:106`).
- Cut a level's mesh box to the padded box of the finer level before the
  rounding fills it with empty positions (`rust/docs/COAST_BENCH.md:689-699`).

**7. Cubes mesher**
- Keep the widened slice, the masks and the output arrays in a scratch per
  thread, so a build allocates nothing (`rust/voxel-core/src/meshers/builtin.rs:628-647`,
  `:691-692`; `research/rd04-2b-packed/README.md:53`).
- Carry `Color8` to Godot, which keeps 4 B a colour, instead of a 16-byte
  float colour made twice (`rust/voxel-core/src/meshers/cubes/arrays.rs:11-18`;
  `rust/voxel-gdext/src/terrain.rs:301-305`).
- Choose the packed path from the faces the first decks show, not from a
  64-cell sample: packed loses on fragmented blocks
  (`rust/voxel-core/src/meshers/cubes/greedy.rs:72-100`;
  `research/rd04-2b-packed/README.md:29-32`).

**8. Blocky mesher**
- Pool the per-material arrays across builds (`rust/voxel-core/src/meshers/builtin.rs:941-943`).
- Narrow a wide type channel in one pass over the typed slice, as the
  cubes mesher does, instead of `get_voxel` a voxel (`:892-903`; `:637-646`).

## Method and what was not verified

- Read: `AGENTS.md`; `rust/docs/RELEASE_GATE.md` whole;
  `rust/docs/COAST_BENCH.md` `:383-987`, `:1394-1480`, `:1566-1631`;
  `rust/docs/HEADLESS.md` `:56-100`, `:192-206`;
  `rust/docs/ARCHITECTURE_AUDIT.md` `:1-60`, `:188-297`;
  `rust/docs/DESTRUCTION_PLAN.md` `:372-446`, `:718-739`;
  `rust/docs/benchmarks/android-1/README.md` whole;
  `rust/docs/benchmarks/m5-pro-2026-12-20/README.md` and `cpu.csv`;
  `REPORT.md` `:36-112`; `research/PLAN.md`, `research/README.md`,
  `research/ore-updates/README.md`, `research/rd04-2b-packed/README.md`;
  the four benches; `meshers/builtin.rs` `:1-1027`,
  `meshers/voxel_mesher.rs` `:1-471`, `meshers/mesh_block_task.rs` `:1-1070`,
  `meshers/transvoxel/{regular,transition,structures}.rs` (the first 680,
  480 and 280 lines), `meshers/cubes/{greedy,packed,arrays,palette}.rs` at
  the lines cited, `meshers/blocky/mesher.rs` `:455-520`;
  `storage/voxel_buffer.rs` at the
  functions cited; `terrain/voxel_terrain_core.rs` at the lines cited;
  `terrain/variable_lod_coverage/transitions.rs:46-140`;
  `voxel-gdext/src/terrain.rs:190-420`, `:1196-1262`, `:4855-5058`,
  `:5280-5505`; `voxel-gdext/src/lod_terrain.rs:2760-2836`;
  `voxel-gdext/src/destruction/geometry.rs:96-187`.
- Not read line by line: `transition.rs` past its cell scan, `simplify.rs`,
  `texturing.rs` past its head, `blocky/{bake,shadow_occluders,tint}.rs`,
  and the binding's publication beyond the functions named.
- Not measured, by the rule of the ask: everything marked "not measured"
  or "counted". The cache resets of hot spot 4 and the lock waits of hot
  spot 5 are counts of bytes and calls; whether they cost a measurable
  share of a block is unknown.
- The shares and ratios are this note's arithmetic on the quoted numbers,
  made with `python3 -c` on the values in the documents; the voxel, byte
  and sample counts the same, on the sizes in the code.
- The figures of the cubes mesher were taken at `fe8dc618`, before the
  packed masks of 24 December (`3d42b570`, `04930e90`), so they are of the
  scalar path as it stood then; `meshers_bench` itself was last changed on
  18 December.
