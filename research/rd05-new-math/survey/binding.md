# The Godot boundary and rendering: where the frame goes today

Read-only survey of `poc_new_math_formula` at `97a074e5` (area: the Godot
boundary and rendering). Method: the binding (`rust/voxel-gdext/src/`), the
demo scripts (`world.gd`, `quality.gd`, `addons/rivenfjord/`) and the
documents that carry numbers, plus `git log` / `git diff` to tie each number
to its build. Nothing was built, run or measured in this session: no cargo,
Godot or repository script was started. Every number below is one of:

- **quoted** — from a committed document, with its build and `path:line`;
- **count** — from reading code (bytes copied, budgets in constants);
- **derived** — arithmetic on quoted numbers, with the arithmetic shown.

What was not read or could not be verified is listed under [Not verified](#not-verified).

Paths are relative to the repository root unless they start with `rust/`.
"K" is the emulation of the release gate: one CPU on two cores
(`CPUQuota=100%`, `MemoryMax=2G`, `taskset -c 0-1`), Godot rendering nothing,
under `--max-fps 60` (`rust/docs/RELEASE_GATE.md:10-17`). A frame at 60 FPS
is 16,667 µs.

## Summary

Today every voxel the engine serves reaches Godot through one main-thread
path: the mesher's arrays are copied into `PendingRenderSurface`, copied
again into Godot packed arrays, built into an `ArrayMesh`, and — on the
levels with collision — copied a third time into a triangle list from which a
`ConcavePolygonShape3D` is made per block. The collider is the dear part
(`rust/demo/quality.gd:37`): on K a mesh with its collider costs up to
1.86 ms, 14–30 times the average upload of 62–70 µs (`rust/docs/RELEASE_GATE.md:253`,
`:281-289`, build `75eb5f78`). The publication runs under an absolute
budget of 8000 µs (`rust/demo/world.gd:148`), 48% of a frame, and the worst
update in a flight spends 50–55% of a frame on it.

The binding is not what limits the arrival on K at the `low` profile: the
152 meshes of the arrival publish in 10.7–11.1 ms of a 100.2 ms calm, 11%,
and the same line says `pool_threads=1` — the rest is waiting on the pool,
by inference: the probe does not time the pool itself
(`rust/docs/COAST_BENCH.md:968-974`, `rust/docs/RELEASE_GATE.md:253`).
It becomes the limit in three places: at `high`, where colliders on two
levels make the same arrival cost 29.4–30.8 ms, 22–23% of a 133.6 ms calm;
in a flight, where publication takes 1.24–1.89 ms of every frame, 7.5–11.3%
(`rust/docs/COAST_BENCH.md:612-616`, build `b688c09b`); and when nothing
paces it — without a budget one update published 200 meshes and 592 other
operations in 39.9 ms, in a frame of 40.6 ms, on a 32-thread desktop
(`rust/docs/COAST_BENCH.md:761-769`, build `746cc7c4`).

On the real weak device, a Galaxy A16 with a Mali-G68, the limit today is
the renderer, not the voxel pipeline: collapse routes run at 28–31 FPS with
a median GPU time near 29 ms (`rust/docs/SURFACE.md:79-83`, `:102-103`),
turning shadows off takes p95 from 34.14 to 22.71 ms, and cutting 3D scale
from 0.75 to 0.5 — 2.25 times fewer pixels — saves 0.66 ms
(`rust/docs/FRAMES_AND_SAVES.md:56-60`). That is the signature of draw and
shadow-pass cost, which grows with one `MeshInstance3D` per 16³ block.

The binding is measured only headless and only as a total: no number splits
an upload into its copies, its node, its mesh and its collider, and the
rendered benchmark records no publication time at all.

## Hot spots

| # | Where | What it does to memory | Calls per frame | Cost | Source |
| --- | --- | --- | --- | --- | --- |
| 1 | `rust/voxel-gdext/src/terrain.rs:5408-5473` (`set_block_collision`), `:392-403` (`write_faces`) | Copies the regular prefix into a triangle-corner list (12 B per corner), hands it to `ConcavePolygonShape3D::set_faces`, which stores it again and builds its tree on the calling thread | Once per uploaded block at a level below `collision_lod_count` whose collider is due; `collision_update_delay` is 0 in the demo, so always at once (`rust/demo/world.gd:144`) | Costliest upload on K 970–1859 µs; `high` (colliders on LOD 0–1) pays 147–154 µs per upload where `low` pays 70–73 | quoted: `rust/docs/RELEASE_GATE.md:281-289`, `rust/docs/COAST_BENCH.md:621-623`, `:972-974` |
| 2 | `rust/demo/world.gd:148`; `rust/demo/addons/rivenfjord/fracture.gd:75`; `rust/demo/fortress/district.gd:116` | Three independent main-thread budgets: terrain 8000 µs, fracture 6000 µs, debris activation 2600 µs; the terrain's and the debris' do not look at what the frame already spent | Every frame while a stream, a publication or an activation is pending | 48% + 36% + 16% = 99.6% of a frame by design (count); worst terrain update in a flight 50–55% (quoted) | count: the three constants; quoted: `rust/docs/RELEASE_GATE.md:244-247`, `rust/docs/COAST_BENCH.md:925-926` |
| 3 | `rust/voxel-gdext/src/terrain.rs:260-288` (`from_surface`), `:426-436` (`from_output`), `:5291-5361` (`array_mesh_from_surfaces`) | Three full copies in the binding plus two inside Godot per uploaded block: about 252 kB written in the binding per 1000-vertex block with a collider | Once per surface of every uploaded block | The rest of the average upload: 62 µs of `time_render_uploads` per upload on K at `low`; split unmeasured | count from code; quoted average `rust/docs/RELEASE_GATE.md:253` |
| 4 | `rust/voxel-gdext/src/terrain.rs:4885-4911`, `:5467-5470`; `rust/voxel-gdext/src/lod_terrain.rs:868-875`; `rust/voxel-gdext/src/terrain.rs:4816`, `:5415`, `:5480` | One `MeshInstance3D` + `StaticBody3D` + `CollisionShape3D` per block, two formatted names per new block; every frame `get_children()` and a `try_cast` per child; each upload walks the children twice more | Node cluster once per block; children walk once per frame per terrain and twice per upload | 152–282 blocks at the three poses (quoted) → 456–846 nodes (derived); walk unmeasured; A16: 614 shadow draws for two cascades at 100 m (quoted) | quoted: `rust/docs/COAST_BENCH.md:663-667`, `rust/docs/FRAMES_AND_SAVES.md:56-57`; count for the rest |
| 5 | `rust/voxel-gdext/src/destruction/geometry.rs:108-187`; `rust/voxel-gdext/src/destruction.rs:1716-1753`; `rust/demo/addons/rivenfjord/fracture_tiles.gd:184-243` | Per tile: five packed arrays built element by element, one `ArrayMesh` surface per slot, the corners expanded again for collision, one more `ConcavePolygonShape3D` per tile, a node pair per tile | Up to `tiles_per_frame` (8 default, 12 in the district) per actor per frame, each tile indivisible | Up to 6000 µs shared + 650–1400 µs per actor, one tile at least even in a full frame; A16 main thread took 14.97 MB of mesh payload in one wave | count: budgets; quoted: `rust/docs/GOAL_2_1.md:109-112` |
| 6 | `rust/demo/world.gd:504-508` → `rust/voxel-gdext/src/lod_terrain.rs:967-1040` | A stroke edits on the main thread, remeshes on the pool, publishes on the main thread behind the gate; each of the touched LOD 0 blocks then gets its collider (spot 1) | Once per stroke; up to 27 mesh blocks around it are watched (`rust/demo/tools/stream_probe.gd:289-299`) | 2 frames, 33.0–33.3 ms, at rest and in flight on K — the pipeline minimum; with a 1 µs budget 24–164 frames in flight | quoted: `rust/docs/RELEASE_GATE.md:299-311`, `rust/docs/COAST_BENCH.md:898-911` |
| 7 | `rust/demo/quality.gd:39-63`; `rust/docs/FRAMES_AND_SAVES.md:54-69` | The profiles scale levels, collider levels, flora and 3D scale; nothing batches terrain draws or shadow passes | Every rendered frame | A16 misses 60 FPS everywhere: 44.9–51.2 FPS in the castle, 28–31 in collapses; GPU ≈ 29 ms median; shadows −11.4 ms p95; 3D scale −0.66 ms | quoted: `rust/docs/LIVE_GRAPHICS.md:44-61`, `rust/docs/SURFACE.md:79-83`, `:102-103`, `rust/docs/FRAMES_AND_SAVES.md:56-60` |
| 8 | `rust/voxel-gdext/src/wet_deck.rs:58-63`, `:179-208`; `rust/voxel-gdext/src/edit_journal.rs` | Lab adapters of this branch: a synchronous `step` and whole-field copies into packed arrays per call, on the main thread | Per lab tick; not in the playable demo | Not measured; count from code only | count |

### 1. The collider of a block

`set_block_collision` resizes a `PackedVector3Array` to the index count of
the regular prefix and expands every index into a 12-byte corner
(`rust/voxel-gdext/src/terrain.rs:392-403`, `:5430-5438`), then calls
`set_faces`. The repository states where the tree is built: "The tree of a
concave shape is built on the calling thread: the physics server queues
what other threads ask of it, and runs it here"
(`rust/demo/addons/rivenfjord/fracture_tiles.gd:66-70`, `:179-183`). The
engine source was not read here (see Not verified).

- An upload "is the mesh of a block with its collider when one is due; on K
  one costs up to 1.86 ms" (`rust/docs/RELEASE_GATE.md:288-289`,
  `75eb5f78`). The costliest upload per phase: arrival 970–1422 µs,
  teleport 1411–1859, flight 1441–1479 (`:281-286`).
- What the profile saves is the colliders: "medium publishes the 200 meshes
  of the arrival that high does in 36–68 per cent of the time, and low 152
  of them in 31–36" (`rust/docs/COAST_BENCH.md:621-623`, `b688c09b`). On
  `75eb5f78` "high … publishes the 200 meshes of its arrival in 29.4–30.8 ms,
  where low publishes its 152 in 10.7–11.1" (`:972-974`).
- Derived: 10,703 µs / 152 uploads = 70 µs an upload at `low`
  (`rust/docs/RELEASE_GATE.md:253`); 29,400–30,800 / 200 = 147–154 µs at
  `high`. The costliest upload is 14–30 times the average
  (970 / 70 … 1859 / 62).
- At the opening pose LOD 0 carries 14 meshes and LOD 1 fifty-two, of 64 and
  144 positions (`rust/docs/COAST_BENCH.md:652-656`), so at `low`
  (`collision_lod_count` 1, `rust/demo/quality.gd:40-41`) a handful of
  uploads carry a collider; at `high` sixty-six do.
- Without pacing it is worse: on one CPU without a budget the worst arrival
  frame was 34.8–46.8 ms, with 16–17 frames over 18 ms and 3 over 25
  (`rust/docs/COAST_BENCH.md:567`, `aa870939`).

### 2. Three budgets that do not know of each other

- Terrain: `set_mesh_upload_time_budget_usec(8000)`
  (`rust/demo/world.gd:145-148`). One event always comes whatever it costs
  (`rust/voxel-gdext/src/lod_terrain.rs:2215-2232`). 8000 / 16,667 = 48.0%.
  The worst update's publication on K: 7897–7938 µs at the arrival,
  8045–8396 at the teleport, 8358–8382 in the flight, none of it over the
  budget by more than the costliest operation
  (`rust/docs/RELEASE_GATE.md:244`, `:256-297`) — 47–55% of a frame. The
  budget is not told what the frame has already spent on physics, the
  fracture or the debris: `publish_waiting` measures from its own start
  (`rust/voxel-gdext/src/lod_terrain.rs:902-918`).
- Fracture: `frame_budget_us := 6000` shared by all actors of a frame
  (`rust/demo/addons/rivenfjord/fracture.gd:69-75`), the district stops
  the pump after it (`rust/demo/fortress/district.gd:507-510`); this one
  is frame-aware: it subtracts what the frame spent and a 2500 µs margin
  (`fracture.gd:79`, `:1091-1120`, `:1144-1150`), but a stroke still
  installs one tile at least (`fracture.gd:1197-1204`) and takes up to
  twice the budget (`:1119`).
- Debris: `activation_budget_us = 2600` (`district.gd:113-116`), measured
  from the start of its own loop (`rust/demo/addons/rivenfjord/debris.gd:1309-1325`)
  — not frame-aware.
- Count: 8000 + 6000 + 2600 = 16,600 µs = 99.6% of a frame, before the
  physics step, the script `_process` (`rust/demo/world.gd:618-716`) and
  the renderer's own submission.
- What the budget buys: a count of six meshes calms the arrival in
  500.2–500.3 ms where 8000 µs takes 100.2, "5 and 4.6 times quicker"
  (`rust/docs/COAST_BENCH.md:960-964`, `75eb5f78`). On an earlier build the
  calm "shrinks with the budget from 4000 µs on" (`:804-806`, `8f5d1030`).
- In a flight of five seconds (300 frames): publication 373–381 ms at
  `low` and 557–567 at `high` on one CPU (`rust/docs/COAST_BENCH.md:612-616`,
  `b688c09b`) → derived 1.24–1.27 and 1.86–1.89 ms a frame, 7.5–7.6% and
  11.1–11.3%.

### 3. The copy chain of an uploaded block

Per uploaded block on the smooth path (V vertices, I indices of the first
surface, Vr / Ir its regular prefix, Tr = Ir / 3 triangles):

| Pass | Bytes written | Where |
| --- | --- | --- |
| Reduce into `PendingRenderSurface` | up to 48·V + 4·I (positions 12, normals 12, CUSTOM0 16, CUSTOM1 8 a vertex) | `rust/voxel-gdext/src/terrain.rs:262-288` |
| Collision prefix copied out of that copy | 12·Vr + 4·Ir | `terrain.rs:426-436` |
| Packed arrays for Godot | up to 48·V + 4·I | `terrain.rs:5298-5335` |
| Godot's surface (inside `add_surface_from_arrays_ex`) | the same again | `terrain.rs:5350-5353`; Godot internals, not read |
| Triangle corners for the shape | 12·Ir = 36·Tr | `terrain.rs:5432-5434` |
| Godot's shape data and tree (inside `set_faces`) | 12·Ir and more | `terrain.rs:5438`; not read |

Count, worked example V = 1000, I = 6000, the whole surface regular:
72 + 36 + 72 + 72 + 72 + 72 = 396 kB (thousands of bytes; 387 KiB) touched,
252 kB (246 KiB) of it in the binding's own code, for one block. Without a
collider: 216 kB (211 KiB).

- The second copy is a duplicate made on purpose: the transvoxel mesher
  reports its collision as a prefix of the first surface
  (`rust/voxel-core/src/meshers/mesh_block_task.rs:546-548`,
  `rust/voxel-core/src/meshers/transvoxel/simplify.rs:385-398`), and the
  binding copies that prefix again out of the copy it just made.
- The element-wise conversion changes no bits: `Vector3T<f32>` is
  `#[repr(C)]` of three `f32` (`rust/voxel-core/src/math/vector3.rs:17-25`),
  gdext's `Vector3` is the same (`godot-core-0.5.6/src/builtin/vectors/vector3.rs:55-58`),
  and `LodAttrib` is 16 bytes in the CUSTOM0 layout
  (`rust/voxel-core/src/meshers/transvoxel/structures.rs:11-25`, `:55-62`).
- Each `Packed*Array::from(slice)` allocates and copies once
  (`godot-core-0.5.6/src/builtin/collections/packed_array.rs:604-616`).
- The core keeps its own arrays as well: `resident_mesh_bytes` 7.8, 10.2,
  28.6 and 28.6 MB after the four phases with `retain_mesh_geometry` on
  (`rust/docs/RELEASE_GATE.md:596-601`, `75eb5f78`), so the same geometry
  sits in the terrain, in the mesh resource, on the GPU and in the shape.
- Average, not split: `publish_usec_upload=62`, `publish_usec_op=19`,
  `render_ops=573`, `render_uploads=152` at the arrival on K at `low`
  (`rust/docs/RELEASE_GATE.md:253`). On a 32-thread desktop with colliders
  on two levels an upload took 190–260 µs standing and 490–580 in the
  flight, "whose uploads are mostly the two levels with a collider"
  (`rust/docs/COAST_BENCH.md:765-767`, `746cc7c4`).

### 4. A node cluster per block, walked every frame

- A new block makes a `MeshInstance3D` with a formatted name and four
  setters before `add_child` (`rust/voxel-gdext/src/terrain.rs:4885-4911`);
  its collider makes a `StaticBody3D` and a `CollisionShape3D`
  (`:5440-5466`) and renames the body on every upload (`:5467-5470`).
- Each upload walks the children of the instance in `set_block_collision`
  (`:5414-5420`) and again in `apply_activity` → `apply_collision_settings_to_instance`
  (`:4957`, `:5122-5124`, `:5260-5272`, `:5475-5497`), each walk an
  `Array` of children and a `try_cast` per child.
- Every frame `advance` takes `get_children()` and tries to cast each child
  to `VoxelViewer` (`rust/voxel-gdext/src/lod_terrain.rs:868-875`,
  `rust/voxel-gdext/src/terrain.rs:4812-4817`). The blocks are direct
  children of the terrain: 152, 165 and 210 at `low`, 200, 213 and 282 at
  `high` for the three poses (`rust/docs/COAST_BENCH.md:663-667`) → derived
  456–846 nodes under the terrain with the collider pair. Unmeasured.
- The renderer pays one draw per surface per pass: on the A16 "the original
  two cascades at 100 m took 614 shadow draw calls"; one 1024² map out to
  42 m brought "median shadow draw calls … from 603 to 86"
  (`rust/docs/FRAMES_AND_SAVES.md:56-67`). The audit already says why one
  draw is awkward: "Independent tile lifetimes and per-surface bindings make
  a single combined draw awkward" (`rust/docs/ARCHITECTURE_AUDIT.md:281-287`).

### 5. Fracture tiles

- `geometry::upload` builds positions, normals, tangents, colors, UVs and
  the index list with `collect()` over iterators, one element at a time,
  adds a surface per slot, and expands the indices once more into `faces`
  for collision (`rust/voxel-gdext/src/destruction/geometry.rs:121-173`).
- `take_tiles` is called one tile at a time (`rust/demo/addons/rivenfjord/fracture.gd:1212`);
  `Tiles.apply` makes a `MeshInstance3D` and a `CollisionShape3D` per tile
  (`fracture_tiles.gd:202-217`), sets a material per surface (`:220-221`)
  and builds a new `ConcavePolygonShape3D` per tile (`:223-225`, `:240-243`).
  "Upload is indivisible. Always allow one tile for progress"
  (`rust/voxel-gdext/src/destruction.rs:1810-1811`).
- The mesh data the main thread took in the A16 simultaneous wave "fell
  from 33.58 MB to 14.97 MB", counters that exclude "driver allocation and
  other working memory" (`rust/docs/GOAL_2_1.md:104-112`, `d41f0220`).

### 6. From a stroke to a visible mesh

- The edit is thin in the binding (`rust/voxel-gdext/src/voxel_tool.rs:628-636`
  delegate to the core); the mesh comes back through the same gate as the
  stream, edits first (`rust/voxel-gdext/src/lod_terrain.rs:967-1040`).
- "Two frames is the least there is between a stroke made before the update
  of its frame and the frame after the one that applies it": 33.0–33.3 ms
  in flight and 32.8–33.3 at rest on K, fifteen strokes each way
  (`rust/docs/RELEASE_GATE.md:299-321`, `75eb5f78`).
- Where the rest of the latency goes is open: with a budget of one
  microsecond strokes in flight took 24, 54, 92, 129 and 164 frames, and
  "its latency does not change with the threads of the pool: most of it is
  elsewhere, and where is not decided by this probe"
  (`rust/docs/COAST_BENCH.md:898-913`).

### 7. The renderer on an integrated GPU

- A16, castle sequence: 44.9 → 51.2 FPS, p95 33.30 → 23.13 ms; "The A16
  still misses 60 FPS" (`rust/docs/LIVE_GRAPHICS.md:44-58`).
- A16, collapses with debris: 28.19–31.03 FPS, p99 58.64–74.92 ms; "Median
  GPU time stayed close to 29 ms … Faster surface generation alone cannot
  meet the frame target" (`rust/docs/SURFACE.md:79-83`, `:98-104`).
- Fill rate is not the limit: 3D scale 0.75 → 0.5 moved the median interval
  22.87 → 22.21 ms (derived −0.66 ms, −2.9%, for 2.25 times fewer pixels);
  shadows off moved p95 34.14 → 22.71 ms (derived −11.43 ms, −33%)
  (`rust/docs/FRAMES_AND_SAVES.md:56-60`). Diagnostic windows of 1.7 s.
- The profile table scales terrain levels, collider levels, flora and the
  viewport (`rust/demo/quality.gd:39-63`); the thresholds between profiles
  are "starting numbers, to be set by measurements on machines"
  (`rust/demo/quality.gd:12`).

### 8. Lab adapters of this branch

`RivenWetDeck::step` runs the deck synchronously and returns a packed copy;
`surface`, `bed`, `particles` and `forces` copy whole fields per call
(`rust/voxel-gdext/src/wet_deck.rs:58-63`, `:179-208`), and
`dispatch_step` packs and copies per compute call (`:103-115`).
`RivenEditJournal` does the same per query (`rust/voxel-gdext/src/edit_journal.rs:34-47`,
`:227-250`). They serve the labs (`rust/demo/tools/dispatch_lab.gd:43-55`,
`recovery_lab.gd:221-236`), not the playable demo. No number exists.

## Measures

What exists today:

- `PROBE` lines of `rust/demo/tools/stream_probe.gd` — the only place the
  publication of a terrain is timed. Fields: `calm_ms`, `worst_ms`,
  `over18`, `over25`, `probe_us`, `publish_usec_max`, `publish_usec_sum`,
  `render_ops`, `render_uploads`, `publish_usec_op`, `publish_usec_upload`,
  `resident_mesh_bytes`, `retained_mesh_bytes`, `stream_starved_updates`,
  `longest_stream_starved_run` (`stream_probe.gd:330-347`); `PROBE edit`
  with `frames=` and `ms=` per stroke (`:350-357`); `PROBE stalled`
  (`:217-218`). Headless, `--max-fps 60`, on K by scope
  (`rust/docs/COAST_BENCH.md:383-439`, `:459-466`).
- `get_statistics()` of a terrain: `time_detect_required_blocks`,
  `time_request_blocks_to_load`, `time_process_load_responses`,
  `time_request_blocks_to_update`, `time_process_update_responses`,
  `render_ops`, `render_uploads`, `time_render_uploads`,
  `resident_mesh_bytes`, `retained_mesh_bytes`, `stream_starved_updates`,
  `longest_stream_starved_run`, `unmeasured`
  (`rust/voxel-gdext/src/terrain.rs:517-575`; `doc/source/terrain_setup.md:206-231`).
  Timed only while a script reads them, for one second after the last read
  (`terrain.rs:577-623`).
- `QUALITY` lines of `rust/demo/tools/quality_check.gd`: meshes and vertices
  of a terrain arriving fresh at three poses, per profile
  (`rust/docs/RELEASE_GATE.md:357-369`).
- `castle_frames.gd`: intervals between `frame_post_draw`, visible and
  shadow draws, primitives (`rust/demo/tools/castle_frames.gd:44-46`;
  `rust/docs/LIVE_GRAPHICS.md:63-69`).
- `coast_bench_metrics.gd` `_row`: `draw_calls`, `draw_objects`,
  `visible_primitives`, `shadow_primitives`, `physics_active`,
  `physics_pairs`, `mesh_blocks`, pool `tasks` and `workers`,
  `RivenVolume.worker_stats()` (`rust/demo/tools/coast_bench_metrics.gd:191-213`).
- The actor's `_stats`: `prepare_us`, `mesh_us`, `apply_us`, `collider_us`,
  `tiles`, `effects_us` (`rust/demo/addons/rivenfjord/fracture.gd:167-169`,
  `:1211-1224`); the district's `max_track_us`, `max_commit_us`,
  `max_swap_us` (`rust/demo/fortress/district.gd:97-101`).
- Criterion benches exist only in `rust/voxel-core/benches/` — none in
  `voxel-gdext`. The ones the gate quotes for this path:
  `block_task/single/sphere_16` 42.68 µs, `single/sphere_16_halo` (not yet
  measured on a quiet host), `variable_lod_bench` `3-LOD converged`
  (`rust/docs/RELEASE_GATE.md:41-44`, `:691-696`; `rust/docs/COAST_BENCH.md:771-772`).
- The numbers of this area and their builds: the `75eb5f78` series in
  `rust/docs/RELEASE_GATE.md` (criteria 5, 6, 8 and 15, `:45-48`, `:55`);
  `rust/docs/COAST_BENCH.md` § "Probe the paging without rendering" on
  `aa870939` (`:560-584`), `b688c09b` (`:602-625`), `fae5a5b1` (`:627-640`),
  `746cc7c4` (`:747-776`), `8f5d1030` (`:778-806`), `236177ea` (`:817-855`),
  `324ccf62` (`:857-893`), `2b62ee89` (`:510-531`). All are ancestors of
  HEAD (`git merge-base --is-ancestor <build> HEAD` → exit 0 for each; the
  loop under Checks).
  The per-operation path (`reduce_render_events`, `from_surface`,
  `array_mesh_from_surfaces`, `apply_pending_render_op`, `set_block_collision`)
  has no hunk in `git diff 75eb5f78..HEAD -- rust/voxel-gdext/src/terrain.rs
  rust/voxel-gdext/src/lod_terrain.rs`, so the gate's numbers describe the
  code read here.

What is missing:

- No split of one upload: reduce copy, packed arrays, mesh, node, collider.
  `time_render_uploads` is one total per update
  (`rust/voxel-gdext/src/terrain.rs:657-665`); the collider's share is
  inferred from profiles (`rust/docs/COAST_BENCH.md:621-623`).
- The rendered benchmark records no `time_render_uploads` or
  `render_uploads` (`rust/demo/tools/coast_bench_metrics.gd:191-213`); only
  the headless labs read them: `time_render_uploads` in
  `rust/demo/tools/stream_probe.gd` and `rust/demo/mine/mine.gd`,
  `render_uploads` also in `walk_lab.gd`, `nav_lab.gd` and `repeat_lab.gd`
  (the two greps under Checks). So no publication number exists on a device
  that renders.
- K "shows nothing of a weak GPU, of slow memory, of a phone that throttles
  or of a drive that seeks" (`rust/docs/RELEASE_GATE.md:14-17`).
- No bytes-moved counter for the terrain (the destruction side has one:
  `rust/docs/GOAL_2_1.md:109-112`).
- No time for the per-frame children walk, node creation, the signals, or
  the demo's own `_process` (`rust/demo/world.gd:618-716`).
- `remaining_main_thread_blocks` is listed under `unmeasured`
  (`rust/voxel-gdext/src/terrain.rs:522`).
- A stroke is measured in frames only (2), not in where its 33 ms go
  (`rust/docs/COAST_BENCH.md:905-907`).

## Open leads

Named by the repository as open, deferred or the owner's to decide:

- **A real weak machine and a weak video card.** "K is an emulation … Only
  the owner measures the gate on the hardware itself"
  (`rust/docs/RELEASE_GATE.md:650-652`). The A16 runs "do not control
  thermal drift or measure sustained play" (`rust/docs/LIVE_GRAPHICS.md:74-77`).
- **`low` keeps four levels.** Terrain of `low` is 77.4% of `high` in
  vertices; "three levels for `low` only together with a fog by profile …
  a decision on how `low` looks, and the user's to make"
  (`rust/docs/RELEASE_GATE.md:48`, `:716-718`; `rust/docs/COAST_BENCH.md:707-713`).
- **`retain_mesh_geometry` stays on** by the decision of X10, at the price
  of 61 meshes and 14.0–14.6 ms of publication on a step back against 8 and
  4.4–4.7 (`rust/docs/RELEASE_GATE.md:602-612`).
- **Where a stroke's latency goes.** "Most of it is elsewhere, and where is
  not decided by this probe" (`rust/docs/COAST_BENCH.md:905-907`).
- **Measure the parts separately.** "Worker scheduling and upload batching
  — Measure terrain runners, optional LOD planner, object queue wait, mesh
  upload and collision installation separately"
  (`rust/docs/ARCHITECTURE_AUDIT.md:253`); "GPU sampling and rendering …
  Compare instance batching and culling on repeated geometry separately from
  unique damaged tiles" (`:254`); "A separate GPU-driven terrain renderer
  remains outside the measured changes" (`:286-287`).
- **Candidates of the plan, not yet measured.** "Reusable outputs — Share
  immutable collision descriptors, mass moments and template hulls. Generate
  expensive derivatives on workers … Lower main-thread p95"; "Frame
  scheduling — Budget mesh uploads, dynamic shapes, fragments and instance
  updates together. Prioritize input while guaranteeing stream progress"
  (`rust/docs/DESTRUCTION_PLAN.md:722-734`, rows `:731`, `:733`).
- **Deferred mobile investigations:** trace the time from first input to
  first visible motion on the A16; "Measure solver jobs, rendering and
  terrain competition over consecutive physics ticks"
  (`rust/docs/DESTRUCTION_PLAN.md:425-441`).
- **Mobile targets.** "Mobile work remains open … The targets are 500 ms,
  50 ms and at least 30 FPS" (`rust/docs/GOAL_2_1.md:5-10`); "The A16 frame
  target remains open" (`rust/docs/BURST.md:5`); "The 30 FPS, 50 ms and 500
  ms targets are still open" (`rust/docs/TEMPLATE_REUSE.md:113`).
- **A large brush on a slow machine.** "The world around stops coming in
  while they paint without a pause, and comes in at once when they stop"
  (`doc/source/terrain_setup.md:340-348`; counters
  `stream_starved_updates`, `longest_stream_starved_run`).
- **The pool and the main thread share the two cores of K:** "one call of it
  measured 6.0 ms" when eight pool threads ran on one CPU
  (`rust/docs/COAST_BENCH.md:582-584`).
- **Deferred by AGENTS.md:** terrain GPU generation and detail normal maps;
  `get_threaded_graphics_resource_building_enabled` reports `false` — "This
  port builds its meshes on the thread that updates the terrain"
  (`rust/voxel-gdext/src/engine.rs:321-327`).
- **Not repeated:** the phone timing of the surface rebuild
  (`rust/docs/MATERIALS.md:156-159`); "No Android measurements in this pass"
  (`rust/docs/PRESENTATION.md:90-93`); "Its effect on traversal and district
  return is unverified … No diagnostic variant ships" (`rust/docs/SURFACE.md:184-187`).
- **`single/sphere_16_halo`**, the block as a terrain gives it to a task, "not
  yet measured on a quiet host" (`rust/docs/RELEASE_GATE.md:691-696`).
- **Profile thresholds** are "starting numbers, to be set by measurements on
  machines" (`rust/demo/quality.gd:7-12`).

## Seeds

One sentence each, at most three a hot spot.

1. Collider of a block
   - Time the collider alone inside an upload (a field next to `time_render_uploads`) so the dear part has a number on K and on a phone.
   - Build the corner list and the shape's data on the pool and install only the finished shape on the main thread.
   - Give LOD 0 a cheaper collider than one concave tree per 16³ block: a per-terrain mesh shape, boxes, or a shape shared by neighbouring blocks.
2. The three budgets
   - One frame scheduler for terrain meshes, colliders, fracture tiles and debris activation that sees what the frame has already spent (the "Frame scheduling" row of `rust/docs/DESTRUCTION_PLAN.md:733`).
   - Scale `mesh_upload_time_budget_usec` with the profile and the hardware instead of a fixed 48% of a frame.
   - Publish the meshes without colliders ahead of those with, so a full frame still moves the visual frontier.
3. The copy chain
   - Hand the mesher's arrays over by a layout cast instead of an element-wise copy: `Vector3T<f32>`, gdext `Vector3` and `LodAttrib`/CUSTOM0 have the same bytes.
   - Slice the regular prefix out of the first pending surface for collision instead of copying it again.
   - Count the bytes the main thread writes per upload in `get_statistics`, as the destruction side counts payload.
4. A node cluster per block
   - Keep the body and the viewers in maps of the terrain instead of `get_children()` and a `try_cast` per child every frame.
   - Merge the levels without colliders into one mesh or a `MultiMesh` per level to cut draws and shadow passes on integrated GPUs.
   - Rename a node once, when it is made, not on every upload.
5. Fracture tiles
   - Build the tile's packed arrays with `from(slice)` on contiguous storage instead of an element-wise `collect()`.
   - Put the tiles of one publication into one `ArrayMesh` per material slot so one actor costs a few draws, not one per tile.
   - Record `collider_us` per tile on the A16 to see whether tiles or terrain colliders are the dearer main-thread item there.
6. From a stroke to a visible mesh
   - Time each stage of a stroke (edit, remesh queued, mesh done, mesh applied, collider applied) in the statistics.
   - Install the collider of the edited block first and those of its neighbours over the frames after.
   - Decide the pool-versus-main-thread balance on a two-core machine by measurement: one thread serves the stream, none serves the publication.
7. The renderer on an integrated GPU
   - Add a render knob to the profiles that the A16 numbers already justify: shadow distance and cascades by profile.
   - Record `Performance.TIME_PROCESS` and the publication times in the rendered benchmark, next to the draws it records now.
   - Try distance tiers for terrain draws as the flora already has (`rust/docs/ARCHITECTURE_AUDIT.md:281-282`).
8. Lab adapters
   - Return one byte buffer per deck tick instead of four packed arrays, and copy on the worker side.
   - Give `RivenWetDeck` the `poll` / `poll_wait` shape of `RivenVolume` so a lab measures a step without paying a synchronous main-thread copy per call.

## Not verified

- Godot engine internals were not read: what `add_surface_from_arrays` and
  `set_faces` copy, on which thread the tree of a shape is built and what it
  costs. The statement about the calling thread is the repository's own
  (`rust/demo/addons/rivenfjord/fracture_tiles.gd:66-70`, `:179-183`).
- The bytes of the copy chain are counted from the binding's code with a
  worked example of 1000 vertices; which pass dominates the measured
  62 µs or 1.86 ms is not known.
- The cost of the per-frame children walk, of node creation and of the
  formatted names was not measured; it is inside the averages quoted.
- No A16 or other rendered number exists for the terrain publication.
- `rust/voxel-gdext/src/instancer.rs` (3,485 lines) was not read beyond
  establishing that the playable demo scripts do not use `VoxelInstancer`
  (the grep under Checks returns only `MultiMesh` hits; the flora builds its
  own `MultiMesh` batches, `rust/demo/flora/flora.gd:40-42`, `:260-261`).
- `debris.gd` (1,416 lines), `district.gd` (1,124 lines) and
  `fracture.gd` (1,252 lines) were read in their budget and publication
  parts, not line by line.
- The binding modules outside the per-frame path (`editors.rs`,
  `graph_function.rs`, `noise.rs`, `generators.rs`, `blocky_*.rs`) were
  surveyed by a grep of their packed-array uses, not read.
- No probe, benchmark or test was run; no number in this note was produced
  in this session.

## Checks

Commands run in this session, all read-only:

```sh
git rev-parse --abbrev-ref HEAD            # poc_new_math_formula
git rev-parse HEAD                         # 97a074e5de71b8cde50401aa01c1115fd862be37
for c in 75eb5f78 b688c09b aa870939 746cc7c4 8f5d1030 2b62ee89 3ceb317f 12d45279 d41f0220 0adbdc10 \
         fae5a5b1 236177ea 324ccf62 b81a2aec 4a8b718d e97d9909 1ae05598; do
  git merge-base --is-ancestor $c HEAD && echo "$c ancestor-of-HEAD"; done   # all seventeen are
git diff 75eb5f78..HEAD -- rust/voxel-gdext/src/terrain.rs rust/voxel-gdext/src/lod_terrain.rs | grep -n '^@@'
# publication fields read by: mine/mine.gd, tools/repeat_lab.gd, tools/walk_lab.gd, tools/nav_lab.gd, tools/stream_probe.gd
grep -rln "time_render_uploads\|render_uploads\|time_process_update_responses" rust/demo rust/scripts rust/docs doc
grep -rn "time_render_uploads\|render_uploads" rust/demo/tools/*.gd rust/scripts/*.gd rust/scripts/*.py
# MultiMesh hits only (flora.gd, mine/hybrid.gd, mine/parcel_upload.gd); no VoxelInstancer in the demo scripts
grep -rn "VoxelInstancer\|MultiMesh" rust/demo/*.gd rust/demo/flora/*.gd rust/demo/fortress/*.gd \
    rust/demo/addons/rivenfjord/*.gd rust/demo/cabin/*.gd rust/demo/mine/*.gd
grep -n "criterion\|\[\[bench\]\]" rust/voxel-core/Cargo.toml rust/voxel-gdext/Cargo.toml rust/Cargo.toml   # voxel-core only
```

Every number marked *derived* was recomputed with one `python3 -I -c` call
on the quoted values: 8000 / 16,667 = 48.0%; 8000 + 6000 + 2600 = 16,600 µs
= 99.6%; 8358–9158 / 16,667 = 50.1–54.9%; 10.7–11.1 / 100.2 = 10.7–11.1%;
29.4–30.8 / 133.6 = 22.0–23.1%; 10,703 / 152 = 70.4 µs; 29,400–30,800 / 200
= 147–154 µs; 970 / 70.4 … 1859 / 62 = 13.8–30.0; 373–381 / 300 = 1.24–1.27 ms
and 557–567 / 300 = 1.86–1.89 ms a frame, 7.5–7.6% and 11.1–11.3%;
34.14 − 22.71 = 11.43 ms (33.5%); 22.87 − 22.21 = 0.66 ms (2.9%); the copy
chain 72 + 36 + 72 + 72 + 72 + 72 = 396 kB, 252 kB in the binding; nodes
3 × (152…282) = 456…846.
