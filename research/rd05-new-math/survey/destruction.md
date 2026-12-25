# Destruction and edits — survey

Branch `poc_new_math_formula` at `97a074e5`, read on 2026-12-25.
Nothing was built or run for this note, as the ask says: no cargo, Godot
or repository script. Every number is either quoted from a document at
the build that document names, or counted from code, and says which.
A "share of a frame" is this note's arithmetic on a 16.67 ms frame
(60 fps). Every build quoted below is an ancestor of HEAD (checked with
`git merge-base --is-ancestor <build> HEAD`; each answered yes).

Paths are from the root of the repository. `K` is the release gate's
emulation of a weak machine: one CPU on two cores, a Godot that renders
nothing (`rust/docs/RELEASE_GATE.md:10-17`). `A16` is the Galaxy A16 of
the research notes.

**The area's code moved after the builds most numbers come from.** Since
`e51ebf9e` (teardown-4) and `75eb5f78` (release gate), both of 19
December, 61 commits touch the area's paths and 39 of them the actor and
binding publication path; 4 touch the terrain edit path
(`git rev-list --count <build>..HEAD -- <paths>`). The tile rebuild and
the source projection changed in 9 commits after `e51ebf9e`, among them
R&D 1.2 (`3832c133`) and R&D 1.3 (`ba5d020d`). The research notes of
23–25 December are the current figures; the Teardown and gate figures
for the object path are those of the older builds.

## Summary

The area is priced on the desktop reference machine and on one weak
phone, and only the terrain stroke has a figure on K. On the desktop a
wall cut costs 3.8 ms of worker meshing and 3.0–3.1 ms of main-thread
installation and collider cooking (teardown-3, `79fee0ff`); on the A16
one publication step is 11.7 ms, 70 % of a frame, and one mesh
replacement peaks near 20 ms (rd04-rollout `04930e90`; R&D 1.7
`1a797005`).

**The limiter is CPU, on one thread.** 81 % of a tile rebuild is
`emit`: source projection and attribute building
(`rust/docs/benchmarks/destruction-mesh-profile.json`). The tile rebuild
runs on one thread below 12 dirty tiles on any machine, the bake and
the rebuild get no helper at one or two cores, the support flood has no
helper path at all, and on K the object pool is one worker sharing the
single core with the main thread that waits for it.

**Memory traffic is second.** Every stroke allocates a byte-per-sample
occupancy mask of the whole object and floods every solid run; every
edited terrain block is copied whole three times and downscaled into a
parent at each level above; every changed voxel rebuilds the 6,859
samples of its tile.

**The main thread is third, and indivisible.** The brush is applied on
it, each tile is copied from Rust into five Godot arrays and a new
`ArrayMesh`, gets two nodes and a concave shape whose tree is cooked on
the calling thread, and no budget can split one tile.

No measure in the repository counts voxels or samples served per frame:
the stroke latency is timed for a sphere of radius 3 voxels, and the
phase profile of a tile rebuild exists only for a build older than the
two improvements of its dominant phase.

## Hot spots

| # | Where | What | Cost | Source |
|---|---|---|---|---|
| 1 | `rust/voxel-core/src/destruction/mesh.rs:339-428` (emit), `source.rs:80-111`, `source.rs:314-398` | Per tile, per triangle: BVH projection onto the source and per-vertex attribute building into 64-byte vertices; every dirty tile is rebuilt whole | **81.0 %** of summed tile time over 11 castle models (gather 4.0, regular cells 12.3, crossings 2.7); emit 38–107 ns per vertex on the M5 Pro. Wall cut: 3.8 ms = 23 % of a frame. A16: 237 ns per vertex for a full rebuild | `destruction-mesh-profile.json` at `12d45279`; `teardown-3/README.md:63-65`; `rust/docs/SURFACE.md:58-61` |
| 2 | `rust/voxel-core/src/destruction/volume.rs:792-800`, `field.rs:150-154`, `support.rs:227-307` | Every rebuild with support allocates a byte-per-sample mask of the whole object and floods every solid run on one thread; twice with ground | A16: 414 µs a pass on a 239,580-sample tower (1.7 ns a sample, 2.5 % of a frame); ≈ 7.2 ms (43 %) at the 4,194,304-sample cap, by linear scaling — not measured | `research/rd01-support/README.md:18-24` at `24c03c36`; cap from `volume.rs:19` |
| 3 | `rust/voxel-gdext/src/destruction/geometry.rs:108-187`, `rust/demo/addons/rivenfjord/fracture_tiles.gd:184-243`, `fracture.gd:1211-1217` | On the main thread, per tile and per slot: five element-by-element array copies, a new `ArrayMesh`, a second copy of the positions for collision, two nodes and one `ConcavePolygonShape3D` cooked on the calling thread | Desktop wall cut: 0.9 ms install + 2.1–2.2 ms colliders = 18–19 % of a frame; a model's colliders 6.8 ms median (41 %). A16: 11.7 ms an installation (70 %), a poll peaking at 19.6 ms (117 %). Budgets: 6 ms shared (36 %), a stroke up to 12 ms (72 %) | `teardown-3/README.md:63-65`; `teardown-4/README.md:103-104` at `e51ebf9e`; `research/rd04-rollout/README.md:23,42` at `04930e90`; `research/rd01-7-budget/README.md:40-52`; `fracture.gd:75,105,1119` |
| 4 | `rust/demo/addons/rivenfjord/fracture.gd:701-703`, `rust/voxel-core/src/destruction/source.rs:443-480`, `volume.rs:182-212` | First hit on an unprepared actor: a nearest-face query per sample, then every tile of the object meshed and installed | Desktop: bake 24.9–25.2 ms median (1.5 frames), first bake seen at 45.6 ms (2.7 frames). A16: 60.9 ms (3.7 frames) for the full rebuild of 11 models. First cut of a process: 41–46 ms of shader compilation without the warm-up | `teardown-4/README.md:83,106-109,146-151`; `rust/docs/SURFACE.md:60`; `teardown/README.md:66-69` at `c347626a` |
| 5 | `rust/voxel-core/src/edition/voxel_tool.rs:992-1019`, `edition/voxel_tool_terrain.rs:202-240,450-471`, `storage/voxel_data.rs:2059-2294` | Terrain brush: two virtual calls per voxel of the brush's box; per edited block three whole-block copies, a difference scan and one whole-block downscale per parent level; the modifier stack gathers a float and a 12-byte position per voxel per modifier | K: a stroke of radius 3 voxels shows in 2 frames (32.8–33.3 ms), the floor of the pipeline; with strokes the worst update publishes 8.0–9.2 ms (48–55 % of a frame). The brush's own cost has no figure | `rust/docs/RELEASE_GATE.md:46,244-247,299-311` at `75eb5f78`; `rust/docs/COAST_BENCH.md:904-907` |
| 6 | `rust/voxel-core/src/destruction/parallel.rs:11-26`, `mesh.rs:193-198`, `rust/voxel-gdext/src/destruction.rs:155-168`, `fracture.gd:1179-1188` | On one or two cores everything above is one thread: no helper for the bake or the tile rebuild, one object worker that shares the core with a main thread blocked in `poll_wait` | No figure of its own. On K the pool is one thread; a stroke's latency "does not change with the threads of the pool" | `rust/docs/RELEASE_GATE.md:47`; `rust/docs/COAST_BENCH.md:904-907`; `research/README.md:67` (R&D 4.5) |
| 7 | `rust/voxel-core/src/destruction/surface.rs:6-38` and the GPU paths of R&D 1.8, 1.9 | Dense face masks on the CPU are a 3.5 ns-a-cell scan on the A16; sending the field to the GPU and reading it back costs more than the scan | A16 at 128³: CPU 7.369 ms (44 %), GPU round trip 24.432 ms (146 %), readback alone 11.173 ms; at 64³ CPU 1.081 ms (6.5 %). Direct GPU surfaces: frame 22.41 ms at 64³, 33.12 ms at 128³ | `research/rd01-8-compute/README.md:26-53` at `b196042b`; `research/rd01-9-direct/README.md:47-57` at `a30efa51` |

### Evidence per hot spot

**1 · Tile rebuild.** `fill_tile` (`rust/voxel-core/src/destruction/mesh.rs:259-367`)
allocates a 19³ block of distances per tile (`:264`), copies every
column (`:274-295`), meshes it (`:299-315`) and calls `emit` for every
triangle (`:340-366`); in Smooth mode it also runs `crossing` per vertex
(`:331-338`, `:157-179`). `emit` (`:369-428`) projects a source finish
through the tile's projector, builds tangents and pushes three 64-byte
`Vertex` values (`:35-42`, `:420-426`) into a `BTreeMap<Slot, Vec<Vertex>>`.
`TileProjector` (`rust/voxel-core/src/destruction/source.rs:80-111`) is
a `HashMap<[u32; 3], Hit>` made per tile (`mesh.rs:339`) with the standard
hasher, cleared at 1,024 entries (`:85`, `:105-107`). `project_with`
(`source.rs:314-398`) does one bounded BVH search for the face centre
(`:329-340`), a second when the face does not face outward
(`:344-361`) and a `locate_corner` per corner unless the source has one
colour (`:373-388`).

The amplification is in what counts as dirty: `mark`
(`rust/voxel-core/src/destruction/volume.rs:519-530`) dirties every 16³
tile the edited box, grown by two cells, reaches, and each is rebuilt
whole. One interior tile gathers 19 × 19 × 19 = 6,859 samples in Smooth
mode and 5,832 in Cubes; a one-voxel edit at a tile corner reaches
2 × 2 × 2 tiles, 54,872 samples for one changed voxel (counted from the
code).

The shares are computed here from
`rust/docs/benchmarks/destruction-mesh-profile.json` (M5 Pro, release,
Smooth, 0.25 m; method: "Sum per-tile elapsed times across workers for
each rebuild, median of 25 samples per model"): 257,166 vertices,
19.415 ms summed, emit 61.2 ns per vertex on average and 75.9–91.0 % of
each model. That record predates R&D 1.2 and 1.3, and its timers are no
longer in the code (`grep -rn emit_ns rust/voxel-core/src` finds
nothing), so HEAD has no phase profile of its own.

What changed since: R&D 1.2 (`research/rd01-2-projection/README.md:15-31`,
baseline `d5bf1024`, result `3832c133`) over 17 edits with rebuilds on the
A16: house 7,965 → 3,380 ms, bridge 1,181 → 553 ms, tower 75 → 88 ms,
solid block 31 → 31 ms. R&D 1.3 (`research/rd01-3-surface/README.md:18-34`,
`ba5d020d`) on the A16: all four 4,057 → 2,377 ms; house 3,373 → 1,905 ms.
Neither helps a tower or a solid block.

The weak-device rate: the full synchronous rebuild of the eleven models,
support included, 257,166 vertices, takes 60.929 ms on the A16 and
9.789 ms on the M5 Pro (`rust/docs/SURFACE.md:58-61`, `fab2b7e2`): 237
against 38 ns per vertex. At that rate a frame of one A16 core rebuilds
about 70,000 vertices.

**2 · Support flood.** `detach_with_ground`
(`rust/voxel-core/src/destruction/volume.rs:755-841`) calls
`analyze_occupancy_impl(self.size, self.size.volume_u64() as usize, …,
|| self.field.occupancy())` (`:792-800`) unless one of the opt-in
trackers is on (`:775-791`), and floods a second time when the object
stands on terrain (`:816-826`). `Field::occupancy`
(`rust/voxel-core/src/destruction/field.rs:150-154`) allocates a `Vec<u8>`
of the whole field on every call; `flood`
(`rust/voxel-core/src/destruction/support.rs:227-307`) walks every solid
run on the calling thread, with scratch of "one byte per sample, eight
bytes per solid run" (`:117-121`). The binding runs it on every rebuild
with support (`rust/voxel-gdext/src/destruction.rs:481-497`). Full
support is the default; incremental, adaptive, hierarchical and block
support are opt-in (`rust/voxel-core/src/destruction/volume.rs:685-713`,
`doc/source/fracture.md:1069-1128`,
`research/rd04-rollout/README.md:144`).

Other whole-field passes hide in a rebuild: `impact_hull` allocates the
mask again and `is_compact` copies it again
(`rust/voxel-core/src/destruction/debris.rs:365`, `:417`);
`matches_source` scans a fragment's whole field (`volume.rs:437-443`).

The numbers are for Raven, 239,580 samples of which 37,442 solid
(`research/rd01-support/README.md:44-50`, `24c03c36`): a later full pass
costs 144.92 µs on the M5 Pro and 414.00 µs on the A16 (`:18-24`). The
incremental index pays for itself after five to eight edits, and "a wide
cut through a dense block made repair 8.3 times slower than a full scan
on the Mac" (`:8-11`). Edit and rebuild together on the A16: 67.034 ms
for 17 edits, 3.9 ms each, of which the flood is about a tenth.

**3 · Main-thread publication.** `upload`
(`rust/voxel-gdext/src/destruction/geometry.rs:108-187`) builds five
packed arrays element by element per slot — positions (`:125`), normals
(`:140`), tangents (`:141`), colours (`:142-145`), UVs (`:146-149`) —
hands them to `add_surface_from_arrays` (`:172-173`) and, for collision,
copies every position a second time expanded from the indices
(`:129-139`). `take_tiles` (`rust/voxel-gdext/src/destruction.rs:1715-1753`)
is called one tile at a time from GDScript
(`rust/demo/addons/rivenfjord/fracture.gd:1211-1217`: `take_tiles(1, true)`
per turn, `tiles_per_frame` = 8 at `:108`). `apply`
(`rust/demo/addons/rivenfjord/fracture_tiles.gd:184-237`) makes a
`MeshInstance3D` and a shape node per tile (`:202-217`) and one
`ConcavePolygonShape3D` per tile (`:240-243`); "The tree of a concave
shape is built on the calling thread" (`:179-183`,
`doc/source/fracture.md:1402-1412`).

The budgets are constants: `frame_budget_us := 6000`
(`rust/demo/addons/rivenfjord/fracture.gd:75`) shared by the actors
publishing in a frame, `apply_budget_us := 1400` (`:105`), and a stroke
takes up to `frame_budget_us * 2` (`:1119`). The district gives a part
650 µs (`rust/demo/fortress/district.gd:168`) and stops the actors of a
frame after the 6 ms (`:509`). The welding of a coordinated publication
hashes a 72-byte key per vertex with the standard hasher
(`rust/voxel-core/src/destruction/publication.rs:89-144`).

"One upload can exceed the limit" (`doc/source/fracture.md:755-757`): on
the A16 the adaptive poll peaked at 19.565 ms with 24 of 373 polls over
1.5 ms, and "the test cannot separate a rendering stall from scheduling
delays inside a poll" (`research/rd01-7-budget/README.md:44-52`).

**4 · First hit.** The first stroke on an actor whose grid is not yet
shown invalidates the whole object
(`rust/demo/addons/rivenfjord/fracture.gd:701-703`), and `rebuild`
meshes every dirty tile under one vertex budget
(`rust/voxel-core/src/destruction/volume.rs:182-212`). The bake asks the
nearest face for every sample (`rust/voxel-core/src/destruction/source.rs:482-586`)
at "about 150 ns for each, 0.7 ns more per face up to a thousand"
(`:449-452`), and shares the grid between threads only once one thread
would exceed two milliseconds (`:456-460`). The device baker takes 640
triangles and 65,536 samples (`volume.rs:181-187`), so the
9,216-triangle model of the benchmark stays on the CPU
(`rust/docs/COMPUTE_PROBE.md:288-292`). The template cache holds 256
entries or 96 MiB and finds one by a linear scan under a mutex
(`rust/voxel-core/src/destruction/service.rs:65-91`).

Open by the record itself: the first bake "within three frames (50 ms)
and not within two (33.3 ms)" (`rust/docs/benchmarks/teardown-4/README.md:83`).

**5 · Terrain brush.** `rasterize`
(`rust/voxel-core/src/edition/voxel_tool.rs:992-1019`) walks the brush's
box and for each voxel calls `get_voxel_f` and `set_voxel_f` through
`&mut dyn VoxelToolAccess` and evaluates the shape (a square root for a
sphere, `:757-759`). On the terrain side each of the two calls splits
the position and searches the drafts linearly
(`rust/voxel-core/src/edition/voxel_tool_terrain.rs:142-151`,
`:440-448`, `:450-471`), and each write merges two boxes. Per edited
block a whole 16³ copy becomes the draft (`:202-221`); in the
transaction a second whole copy is kept as `before` and compared by
`difference_bounds` (`rust/voxel-core/src/storage/voxel_data.rs:2118-2142`),
and each level above drafts a parent and downscales the whole child
block into it (`:2180-2294`). The `low` profile keeps four levels
(`rust/docs/RELEASE_GATE.md:48`), three parents.

The deferred path is the cheaper one and is not the default: it writes
straight into the block (`voxel_tool.rs:617-669`) in rows of at most
eight blocks, at most four shares and 3 ms an update
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:3966-4026`).

The modifier stack runs at generation, at every level
(`rust/voxel-core/src/modifiers/stack.rs:433-446`): per modifier and
block it gathers the SDF into a `Vec<f32>` and builds a `Vec<Vector3f>`
of positions, 12 bytes a voxel, then writes differing values back
(`:227-297`). It has no measurement.

What is measured is the latency of a small stroke: `tool.do_sphere(center,
RADIUS)` with `RADIUS := 3.0` (`rust/demo/tools/stream_probe.gd:55`,
`:305`), two frames on K in every run
(`rust/docs/RELEASE_GATE.md:299-311`). Where the rest of the latency
goes is open: "its latency does not change with the threads of the pool:
most of it is elsewhere, and where is not decided by this probe"
(`rust/docs/COAST_BENCH.md:904-907`). The Teardown `edit` stroke is a
sphere of 1.68 m (`rust/demo/tools/coast_bench.gd:253-259`) and has no
figure on K or on a phone.

**6 · One thread on a weak machine.** `Helpers::reserve`
(`rust/voxel-core/src/destruction/parallel.rs:11-26`) gives
⌈cores / 2⌉ − 1 helpers, so none at one or two cores. `rebuild_with_budget`
asks for helpers only from 12 dirty tiles (`rust/voxel-core/src/destruction/mesh.rs:193-198`).
The object pool is `engine::thread_count()` clamped to 1–4
(`rust/voxel-gdext/src/destruction.rs:155-168`): one thread on K
(`rust/docs/RELEASE_GATE.md:47`). While a stroke waits, the main thread
sleeps in `poll_wait` (`rust/demo/addons/rivenfjord/fracture.gd:1179-1188`,
`rust/voxel-gdext/src/destruction.rs:767-794`) for a worker that shares
its only core.

**7 · GPU detour.** `face_masks` (`rust/voxel-core/src/destruction/surface.rs:6-38`)
is a scalar six-neighbour test with a 32-bit mask out. On the A16 the
CPU pass is 0.092, 1.081 and 7.369 ms at 32³, 64³ and 128³
(`research/rd01-8-compute/README.md:26-36`), 2.8–4.1 ns a cell. The
decision there: "Keep CPU ownership for small grids and gameplay that
needs the answer back on the host" (`:3-8`). Direct GPU surfaces cut the
main thread to 0.14 ms but the frame interval improved only at 64³
(`research/rd01-9-direct/README.md:47-57`). The device bake is 1.9–3.2×
warm and 48.6–66.9 ms for the first call of a process
(`rust/docs/COMPUTE_PROBE.md:224-236`, `:261-267`).

### Costs without a figure

- The staged delta is re-encoded after every edit of a coordinated actor
  and holds every change since the template: 7 bytes a change, LZ4, then
  Base64 (`rust/voxel-core/src/destruction/archive.rs:191-220`,
  `rust/voxel-gdext/src/destruction.rs:137-152`). Quadratic over a long
  session on one object; not measured.
- Element state is a persistent ordered map keyed by sample
  (`rust/voxel-core/src/destruction/volume.rs:364`), read once per cell of
  a heat brush (`:564`) and once per cell of an ordinary brush when any
  element exists (`:665-667`).
- A compact template stores eight distances once and reads them through
  two dependent lookups (`rust/voxel-core/src/destruction/samples.rs:107-116`,
  `field.rs:277-283`); whether the 12.5 % saving (`samples.rs:38-39`)
  costs more than it saves on a slow core is not measured.

## Measures

### What exists

- **The stream probe**, `PROBE edit <phase> n= … frames= ms= editable=
  outside= left= stream_starved_updates= longest_stream_starved_run=`, and
  `publish_usec_max`, `publish_usec_sum`, `render_ops`, `render_uploads`,
  `publish_usec_op`, `publish_usec_upload` on the phase lines
  (`rust/demo/tools/stream_probe.gd:353`,
  `rust/docs/COAST_BENCH.md:383-432`). This is criterion 6
  (`rust/docs/RELEASE_GATE.md:46`, `:299-311`), on K.
- **The benchmark protocol**, `scripts/benchmark-coast.py`, workloads
  `edit`, `collapse`, `debris`, `debris5`, `save`, `voxelize`,
  `endurance`; fields `edit_to_next_frame`, `edit_to_first_draw`,
  `debris_edit_to_next_frame`, `prepare_execution`,
  `timings_ms.first_release`, `fortress.handoff.max_swap_us`,
  `physics_windows.by_steps` (`rust/docs/COAST_BENCH.md:246-274`,
  `:1062-1107`). Records: `rust/docs/benchmarks/teardown/` (`c347626a`),
  `teardown-2/`, `teardown-3/` (`79fee0ff`), `teardown-4/` (`e51ebf9e`).
  Desktop only.
- **`RivenVolume.stats()`** (`rust/voxel-gdext/src/destruction.rs:1117-1160`):
  `prepare_us`, `mesh_us`, `prepare_wait_us`, `mesh_wait_us`, `cache_hit`,
  `support_ns`, `support_cold/flips/affected/checks/detached/bytes`,
  `impact_pieces`, `impact_samples`, `dirty`, `size`, `element_samples`;
  with `Fracture.stats()` (`rust/demo/addons/rivenfjord/fracture.gd:167-171`):
  `apply_us`, `collider_us`, `effects_us`, `tiles`.
- **`RivenVolume.worker_stats()`** and the `destruction` object of a
  report: `jobs_per_second`, `mean_queue_wait_us`, `mean_execution_us`,
  `mesh_bytes_per_second`, `queued`, `running`, `input_bytes`,
  `pending_mesh_bytes` (`rust/voxel-gdext/src/destruction.rs:968`,
  `rust/docs/COAST_BENCH.md:1567-1594`).
- **`SURFACE_BENCH`** (`rust/demo/tools/surface_bench.gd`): the whole
  synchronous rebuild of eleven models with detached pieces, solid
  samples, emitted vertices and five percentiles
  (`rust/docs/COAST_BENCH.md:199-218`).
- **The volume probe**, `VOLUME EDITS PASS`
  (`rust/scripts/bench-volume-edits.gd`): snapshot and brush, synchronous
  remesh, draining of tile meshes and faces, delta encoding and replay
  (`rust/docs/COAST_BENCH.md:989-1039`), and
  `destruction_allocation_guard` for allocation requests.
- **`destruction-mesh-profile.json`** (`12d45279`): `gather_ns`,
  `regular_cells_ns`, `crossings_ns`, `emit_ns` per model.
- **Research probes**: `support_lab.gd`, `projection_lab.py`,
  `surface_queries` (example), `compute_lab.gd`, `surface_lab.gd`,
  `face_probe` (example), `ore_lab.gd`, `rollout_lab.gd`;
  `COMPUTE_PROBE` and `COMPUTE_CHECK` lines (`rust/docs/COMPUTE_PROBE.md:115-133`).
- **Criterion benches**: none for this area. No file in
  `rust/voxel-core/benches/` names `destruction::`, `edition::`,
  `modifiers::`, `VoxelTool` or `try_edit` (grep, no match); the nearest
  is `packed_array/voxel_access` "set_voxel 16³ block"
  (`rust/voxel-core/benches/variable_lod_bench.rs:159`).

### What is missing

- **Voxels served per frame.** Nothing counts the samples a brush
  visits, a flood walks, a tile gathers or a bake asks; the stats give
  microseconds, tiles and vertices, and the one byte-rate,
  `mesh_bytes_per_second`, is of payload handed to Godot.
- **A criterion bench per hot path.** `Volume::edit`,
  `detach_with_ground`, `Volume::rebuild`, `weld_surface`, `upload` and
  the terrain `rasterize` have no `cargo bench` id, so a change in them
  moves no gate.
- **The brush's own cost on a stroke.** `PROBE edit` gives frames and
  milliseconds to a new mesh, and the protocol leaves the split open
  (`rust/docs/COAST_BENCH.md:904-907`); `field_at_us` is a timestamp,
  not a duration (`rust/demo/addons/rivenfjord/fracture.gd:692`).
- **Larger brushes.** The K figure is for a sphere of radius 3 voxels;
  the 1.68 m stroke of the Teardown `edit` workload ran on the desktop
  only, and no multi-block brush has a latency figure.
- **A phase profile at HEAD.** The gather / regular / crossings / emit
  split exists only at `12d45279`, before R&D 1.2 and 1.3, and the
  timers are gone from the code.
- **The main thread split.** `apply_us` lumps `take_tiles` and the
  GDScript apply; `collider_us` covers the cook. The Rust `upload`, the
  node creation and the shape assignment have no separate timers.
- **The object path on K.** The Teardown workloads ran on the desktop;
  K has only the terrain stroke; the A16 figures come from research labs
  with uncontrolled clocks (`research/rd01-3-surface/README.md:127-130`).
- **Bytes touched.** `support_bytes` and `pending_mesh_bytes` are sizes
  held, not memory traffic per edit.

## Open leads

Moves the repository's documents already name as open. Paths are given
with the line that names the move.

- **Dirty support summaries, sparse fields, reusable outputs, paging
  integration, frame scheduling, debris capacity** — the six candidates
  of stage 7 (`rust/docs/DESTRUCTION_PLAN.md:727-734`): cache face
  connectivity per 16³ tile and flood across changed portals; compare
  copy-on-write pages with chunk-local bitsets and run lengths; share
  collision descriptors, mass moments and template hulls made on
  workers; share read-only SDF windows by block revision; budget uploads,
  shapes, fragments and instance updates together.
- **The padding of a mesh block** — "an item for a later plan, if
  wanted"; the figure of `single/sphere_16_halo` is not measured
  (`rust/docs/RELEASE_GATE.md:703-715`, `:691-696`).
- **A real weak machine and a weak video card** — only the owner measures
  the gate there; K shows nothing of slow memory or a weak GPU
  (`rust/docs/RELEASE_GATE.md:10-17`, `:650-652`).
- **`low` keeps four levels** — the owner's decision; three would end the
  terrain where the fog is not closed (`rust/docs/RELEASE_GATE.md:716-718`).
- **Indivisible uploads on the A16** — "A soft upload budget can still
  miss a frame deadline during an indivisible upload. Profile those
  stalls on the A16 before choosing a default"
  (`rust/docs/DESTRUCTION_PLAN.md:363-366`); "A follow-up should trace
  long calls before tightening the limit"
  (`research/rd01-7-budget/README.md:47-52`).
- **Deferred mobile investigations 1–3** — trace the time from the first
  input to the first visible motion on the A16; measure solver jobs,
  rendering and terrain competition over consecutive ticks; a separate
  physics thread "failed picking outside physics ticks and made the
  measured collapse slower. Keep it off"
  (`rust/docs/DESTRUCTION_PLAN.md:425-446`). The A16 frame and
  first-movement targets "remain unmet" (`:220`; targets at `:589-591`).
- **Other open checks** — overlapping cuts against the union of through
  cells; gallery bearings from live contact patches; the remaining A16
  p99 intervals; the open release checks
  (`rust/docs/DESTRUCTION_PLAN.md:409-423`).
- **Live load transfer across a newly cut patch** — "still needs a
  coupled test"; the assembly asset linking the editor bake and authored
  members (`rust/docs/DESTRUCTION_PLAN.md:328-341`).
- **The incremental support index is not saved** — "Saves omit the
  index. Enable it again on a newly loaded volume"
  (`doc/source/fracture.md:1076-1082`); large cuts "can cost more than a
  full scan" (`:1078-1079`). The adaptive policy stays optional
  (`rust/docs/DESTRUCTION_PLAN.md:347-349`).
- **The corner map** — "adds temporary worker memory. Its capacity and
  the cost of clearing it have not been tuned"
  (`research/rd01-2-projection/README.md:80-84`).
- **Many layers in one column** — "can still require many intersection
  tests"; the index falls back to the tree past its 1 MiB budget
  (`research/rd01-3-surface/README.md:97-105`).
- **Packed face masks** — "Masks are rebuilt on every call … Persistent
  masks and incremental maintenance remain open"
  (`research/rd04-2b-packed/README.md:50-53`); block hashing needs
  "candidate counts, early mismatches, hit rates and update costs"
  before a real cache (`:133-136`). The selector stays experimental
  (`research/rd04-plan.md:33-35`).
- **4.7b, proposed** — "measure how much time goes into emitting,
  copying and publishing face instances … Compare full publication,
  changed ranges and a whole-buffer fallback"
  (`research/PLAN.md:41-45`); "Profile face publication next"
  (`research/rd04-plan.md:44-45`).
- **The first bake of a model** — "is not seen within two frames … A
  game prepares its models at load" (`rust/docs/benchmarks/teardown-3/README.md:256-258`).
- **GPU against CPU mesh publication** — "The next experiment should
  compare CPU mesh publication with GPU geometry generation and drawing
  while the scene is active"
  (`research/rd01-8-compute/README.md:113-117`); a production direct path
  "needs chunking or a fallback for overflow", and Smooth surfaces,
  halos, collision and authoritative edits are outside it
  (`research/rd01-9-direct/README.md:36-38`, `:98`); "Rendering
  contention, device-specific shader precision and frame pacing need
  separate gameplay measurements" (`rust/docs/COMPUTE_PROBE.md:317-320`).
- **The mine rebuilds its whole work face after each cut** — "It cannot
  isolate duplicate scans, collider cooking, delayed physics work or GPU
  execution" (`research/rd04-method/README.md:38-46`).
- **A pick stroke across a streamed boundary, a pillar, a save during a
  second collapse** — "Show that a player can dig through a streamed
  boundary, alter an escape route, leave and return"
  (`research/PLAN.md:15`, `:55-68`).
- **The final city stress test** — "a future benchmark. It has no
  measurements yet" (`research/PLAN.md:106-120`).
- **A content cache** — "did not establish a need for one. Consider one
  only if duplicate blocks account for measurable work"
  (`research/rd04-plan.md:109-113`).

## Seeds

One line an idea, at most three a hot spot. Each is what the place
suggests, not a plan.

**1 · Tile rebuild**

- Hash the 12 position bytes of a corner and compare the rest on a hit,
  in a direct-mapped table instead of a `HashMap<[u32; 3], Hit>` made per
  tile (`source.rs:80-111`).
- Keep the corner cache across the tiles of one rebuild: the projector is
  made per tile (`mesh.rs:339`) while corners on a tile border repeat.
- Write attribute arrays of structure per slot in one pass, and index
  once per object rather than by a 72-byte key per vertex
  (`mesh.rs:398-426`, `publication.rs:89-144`).

**2 · Support flood**

- Stamp each 16³ tile with the revision that last changed its
  occupancy and flood only tiles whose own or a neighbour's stamp moved
  (`volume.rs:792-800`; `rust/docs/DESTRUCTION_PLAN.md:729`).
- Hold the mask as one bit a sample so `skip_same` and `collect_runs`
  compare 128 samples a word instead of 16 (`support.rs:355-385`).
- Keep the occupancy buffer between strokes and fill it in the same walk
  that copies tile columns (`field.rs:150-154`, `mesh.rs:274-295`).

**3 · Main-thread publication**

- One array mesh and one static body per object section, surfaces per
  material, updated in place, in place of two nodes and a concave shape
  per 16³ tile (`fracture_tiles.gd:184-243`).
- Cook the collider on the worker from the Rust faces and let the main
  thread only assign it; or give a tile compound boxes
  (`cut_boxes`, `debris.rs:423-439`) where a doorway does not need
  triangles.
- Hand Godot one borrowed slice per attribute instead of five freshly
  built packed arrays and a second copy for collision
  (`geometry.rs:121-149`).

**4 · First hit**

- Build the hidden tile set of an editable object at load, as the demo
  warms its shaders, so the first stroke replaces tiles instead of
  meshing the whole object (`fracture.gd:701-703`).
- Bake the surface band first and fill the far interior from it: a bake
  asks the nearest face of every sample although only cells the surface
  crosses matter to the mesh (`source.rs:482-586`).
- On the first stroke rebuild only the tiles the brush reaches and show
  the original mesh for the rest until their tiles are built.

**5 · Terrain brush**

- Rasterize a brush block by block into a 16³ tile with an inner loop
  over a slice, as `BrushEdit::write` does, in the synchronous path too
  (`voxel_tool.rs:992-1019` against `:617-669`).
- Copy the brush's sub-box of each level instead of the whole block,
  and downscale the 8³ child region that changed (`voxel_data.rs:2118-2142`,
  `:2287-2292`).
- Derive a modifier's positions from the index in the loop instead of
  gathering a 12-byte vector a voxel (`stack.rs:255-268`).

**6 · One thread on a weak machine**

- With no helper, run a small stroke's edit, flood and mesh on the
  calling thread without the worker round trip and the `poll_wait`
  (`fracture.gd:1179-1188`).
- Report a rebuild tile by tile to the owner so a one-core machine can
  spread it over frames instead of one long job
  (`voxel-gdext/src/destruction.rs:330-366`).
- Emit the per-tile solid and empty flags from the support flood and
  skip the tile gather for tiles the flood found unchanged.

**7 · GPU detour**

- Keep face masks on the device and draw by indirect count, in chunks of
  64³ or less where the A16 frame improved
  (`research/rd01-9-direct/README.md:52-54`).
- Leave everything authoritative on the CPU and let the GPU carry only
  the visual copy, so nothing is read back on a phone
  (`research/rd01-8-compute/README.md:6-8`).

## Not verified here

- Nothing was built or measured; every number is quoted from a record or
  counted from code, as marked.
- The shares of a frame assume a 16.67 ms frame; the gate's own budget
  for publication is 8000 µs on K.
- The A16 rates come from research notes that state uncontrolled clocks
  and one or two repeats; the M5 Pro profile is one machine and one day.
- The ≈ 7.2 ms support pass at the sample cap is a linear scaling of the
  tower figure, not a measurement.
- The quadratic growth of the staged delta is read from the code; no
  record times it.
- The commit counts since the measured builds are of path prefixes and
  include documentation under them.
