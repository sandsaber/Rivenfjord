# Rivenfjord · `voxel-gdext`

Godot 4.7+ bindings for the [Rivenfjord voxel engine](../../README.md).
This crate builds the native library Godot loads. It converts values,
registers classes and connects scene updates to [`voxel-core`](../voxel-core/).
The core owns the engine-independent algorithms.

For a game project, start with the [desktop add-on](../docs/INTEGRATION.md#desktop-quick-start)
and [terrain quickstart](../../doc/source/terrain_setup.md).
For a binding change, build the library and run the relevant scenes below.
The [demo gallery](../../doc/source/demos/index.md) links to the playable
examples. See [CPU timings](../../doc/source/performance.md#tower-cuts-and-mine-ticks)
for the impact of switching from `advance` to `advance_play` in the mine.

## Build

Start at the repository root. Keep the following commands in `rust/` so
rustup uses the [workspace toolchain](../rust-toolchain.toml).

```sh
cd rust
cargo build --locked -p voxel-gdext
cargo test --locked -p voxel-gdext
cargo build --locked -p voxel-gdext --release
```

Cargo outputs a `cdylib` under `target/debug/` or `target/release/`.
The filename is `libvoxel_gdext.so` on Linux, `voxel_gdext.dll` on Windows
and `libvoxel_gdext.dylib` on macOS. For other targets or manual descriptor
setup, see [Integration](../docs/INTEGRATION.md).

| Feature | Effect |
|---|---|
| Default | Built-in generators and streams, LZ4 compression and main-thread calls from GDScript |
| `script-callbacks` | Adds `VoxelGeneratorScript` and `VoxelStreamScript` with callbacks on paging threads. Enables `godot/experimental-threads`, adding synchronization to calls into the extension. |
| `zstd` | Enables the optional Zstandard codec in `voxel-core`. Requires a C compiler. |

To test both optional features together, run
`cargo test --locked -p voxel-gdext --features script-callbacks,zstd`.

## Status

Rivenfjord supports fixed and variable-LOD terrain, editing, region-file
persistence, collision surfaces, instancing and replication. Some public
classes remain partial. For example, `VoxelLodTerrain` supports clipboxes
and legacy octrees, while GPU generation and normal map baking are deferred.

The [compatibility manifest](api/port_status.json) compares the public
surface with [Zylann/godot_voxel at 44ef4bf1](https://github.com/Zylann/godot_voxel/tree/44ef4bf1e9914fed7c02b5577c494ff11342d2d2).
It records evidence and outstanding work per class. The
[manifest tests](tests/port_status.rs) require a resolvable behavioral
test for each complete class. Rivenfjord-specific classes are tracked
separately. See the [class reference](../../doc/source/api/class_reference.md)
for registered members, including opt-in script classes.

## Where to make a change

| Area | Source |
|---|---|
| GDExtension entry point and singleton | [lib.rs](src/lib.rs), [engine.rs](src/engine.rs) |
| Fixed terrain, viewers, mesh uploads and replication | [terrain.rs](src/terrain.rs) |
| Variable-LOD planning integration and fading | [lod_terrain.rs](src/lod_terrain.rs), [lod_fade.rs](src/terrain/lod_fade.rs) |
| Terrain modifiers and mesh SDF baking | [modifiers.rs](src/modifiers.rs), [mesh_sdf.rs](src/mesh_sdf.rs) |
| Editable objects, worker dispatch and result ownership | [destruction.rs](src/destruction.rs), [core destruction modules](../voxel-core/src/destruction/) |
| Mesh extraction and main-thread ArrayMesh upload | [destruction/geometry.rs](src/destruction/geometry.rs) |
| Inspector actor and dynamic debris pool | [fracture.gd](../demo/addons/rivenfjord/fracture.gd), [debris.gd](../demo/addons/rivenfjord/debris.gd) |
| Buffer conversions, brushes and movement | [voxel_buffer.rs](src/voxel_buffer.rs), [voxel_tool.rs](src/voxel_tool.rs), [queries.rs](src/queries.rs) |
| Generator resources and noise | [generators.rs](src/generators.rs), [noise.rs](src/noise.rs), [multipass.rs](src/multipass.rs) |
| Graph generator, interchange and editable graph functions | [graph_generator.rs](src/graph_generator.rs), [graph_function.rs](src/graph_function.rs) |
| Editor data and plugins | [editor_data.rs](src/editor_data.rs), [editor.rs](src/editor.rs) |
| Meshers, palette and block models | [meshers.rs](src/meshers.rs), [blocky_model.rs](src/blocky_model.rs), [blocky_types.rs](src/blocky_types.rs) |
| Instance streaming, scene and mesh items, colliders | [instancer.rs](src/instancer.rs), [instance_library.rs](src/instance_library.rs), [instancer_body.rs](src/instancer_body.rs) |
| Streams, block codecs and MagicaVoxel import | [streams.rs](src/streams.rs), [serialization.rs](src/serialization.rs), [vox_loader.rs](src/vox_loader.rs) |
| Opt-in worker callbacks | [script_callbacks.rs](src/script_callbacks.rs) |

For a specific Godot class, look up its `registered_name` or helper
`name` in the [manifest](api/port_status.json). The entry points to its
Rust file. For a canonical class it also lists the behavioral checks.

### Class names and properties

- Preserve the public Godot class name with `#[class(rename = VoxelBuffer)]`
  when the Rust type has a suffix such as `VoxelBufferGD`. `ZN_FastNoiseLite`
  and `ZN_SpotNoise` follow upstream naming. `ZN_Curve` is a local helper.
- gdext 0.5 registers extension classes as siblings where the original
  classes inherited from one another. Each sibling registers the shared
  methods. Check the concrete class of an incoming `Resource`.
- Use a bare identifier for a method rename, for example
  `#[func(rename = generate_block)]`. Use `#[export]` with `#[var]` for a
  property visible in the Inspector and saved in scenes. Set explicit
  usage flags for storage-only or editor-only properties.
- Release locks and exclusive object borrows before calling a script or
  emitting a signal whose handler can read the emitter. See
  [`VoxelGraphFunction`](src/graph_function.rs) for an example.

## RivenVolume contract

[`RivenVolume`](../../doc/source/api/class_reference.md#rivenvolume) is a
Rivenfjord `RefCounted` class available in the default build. It owns a
CPU field and pending output. For node creation, world-space input,
materials, collision and saves, use the
[Shattered Coast actor](../../doc/source/fracture.md). A custom scene
adapter can follow the same sequence directly.

1. **Prepare.** Call `prepare(mesh, scale, pitch, margin, adaptive, threaded)`
   on the main thread. The binding copies positions, UVs, colours and
   surface IDs. Scale is baked into the positions. Workers receive Rust
   values and never access Godot objects. The resulting field starts in
   smooth mode with no tile uploads. `load_prepared(mesh, scale, bytes)`
   synchronously validates and loads a prepared grid. For optional
   [device baking](../docs/COMPUTE_PROBE.md), `plan_gpu` validates the source and
   returns the dispatch parameters. `finish_gpu` verifies distances before
   installing a template. Failed or oversized jobs use the CPU in the
   supplied `fracture_compute.gd` wrapper.
2. **Poll.** Check the boolean return from each request. For an accepted
   request, call `poll()` once per frame until it returns `1` for success
   or `-1` for failure. A return of `0` means pending. A caller with time
   to spare in its frame calls `poll_wait(timeout_us)` instead, which
   answers the same after waiting up to that many microseconds, at most a
   tenth of a second. Read `error_message()` on failure. `is_ready()`
   describes availability of a field and can still be true after a failed
   job with an older field.
3. **Edit.** Supply all seven arguments to
   `edit(operation, shape, center, extent, end, material, stamp)`. Pass
   `null` for the last argument unless using a mesh stamp. Coordinates
   are local metres in the scaled model frame. The return is the number
   of changed samples or `-1` on error. Use `fork_edit()` for a copy-on-write
   branch when a rejected follow-up operation must leave the published
   state intact.
4. **Rebuild.** For the first complete view call `invalidate_all()`.
   Later edits mark affected tiles. `set_mode(0)` selects Smooth and
   `set_mode(1)` selects Cubes. A mode change invalidates all tiles.
   Call `rebuild(threaded, support_faces, max_fragments, min_samples, anchors)`
   and poll it. Use `-1` to skip support analysis, a face mask from 0
   through 63 with local `AABB` anchors for static objects, or `64` to
   retain the largest island of a moving body.
5. **Consume.** Call `take_tiles(limit)` on the main thread until
   `tiles_left()` reaches zero. Each dictionary contains a `Vector3i`
   coordinate in `coord`, an `ArrayMesh` in `mesh` and a `PackedInt32Array`
   in `slots`. A null mesh removes both the old visual and the collider.
   Use `take_tiles(limit, true)` to also receive a flat `faces` array
   for each nonempty static collider without reading back the render mesh.
   Positions already include the tile offset. Each mesh surface has one
   slot, with nonnegative source material indices, `-1` for cuts and
   `-1 - material_id` for construction. Drain `take_fragments()` too.
   Each child volume has its own output in the parent's model frame.
   Finish consuming both queues before starting another job or restoring
   a delta.

For a physical hit, replace steps 3 and 4 with
`rebuild_impact(center, end, radius, pieces, threaded, support_faces, max_fragments, min_samples, anchors)`.
Call `invalidate_all()` before the first full view. The endpoints are in the
scaled model frame. A point impact uses identical endpoints. Request 1–16
pieces and at least one sample per piece. A hit smaller than this minimum
still releases one piece. The worker splits the struck material first, then
tests the remainder for loss of support. Both sets share the mesh budget.
A miss yields no tiles or fragments. Check `stats().impact_pieces` and
`stats().impact_samples` for direct hits. The first `impact_pieces` entries
in `take_fragments()` contain the displaced material. Additional entries
are unsupported islands. On failure the previous volume remains available.

`mass_boxes(budget, prefer_hull)` supplies collision boxes, the centre of
mass and diagonal inertia per unit mass. The defaults remain 32 and
`false`. Set `prefer_hull` for fresh chips and use the optional `hull` points
to create one convex shape when present. Fall back to the boxes otherwise.

`matches_source()` checks whether a detached piece can still use the
original model. `attachment_distances(points)` returns the nearest solid
sample distance in metres for each model-space point. An infinite distance
means no sample was found within four grid pitches. A batch larger than
4096 points returns an empty array. Compare the same points across the
parent and children to reassign decorations without a query per fastener.

`impact_response(material, mass_kg, closing_m_s, limit_m)` evaluates the
normal impact energy without preparing a volume. The [actor guide](../../doc/source/fracture.md#use-energy-and-material-strength)
lists all six profiles and explains the caps.

`carried_loads(masses, links)` takes mass in kg and directed pairs of
support and dependent indices. The returned array excludes each node's
own weight. Each surviving parent receives an equal share. Cycles or
invalid inputs return an empty array. `load_ratio(material, density, carried_kg)`
returns the peak ratio on a damaged upright volume, or -1 on invalid
input. `rebuild_overload` follows the usual rebuild protocol and rechecks
the load before extracting the weakest layer. Drain both result queues.

`support_waves` schedules collapse
across separate objects from foundation IDs, directed pairs of supporting
and supported IDs, and a set of removed IDs. The caller decides when to
release each wave.

`RivenVolume.worker_stats()` reports cumulative asynchronous jobs, active
and waiting counts, input reservations and geometry awaiting upload.
It can be called before the first bake without creating the pool.
`volume.stats()` adds `prepare_wait_us` and `mesh_wait_us` to the existing
request totals. The wait is included in each total and is zero for
synchronous requests. See the [counter definitions](../docs/COAST_BENCH.md#interpreting-the-worker-counters).

Use `prepared_data()` for a reusable pristine grid and `delta()` for an
instance checkpoint. `restore_delta(bytes)` replaces the current field.
`fork_delta(bytes)` returns a new volume sharing the blueprint, or null on
failure. Rebuild the restored field to obtain its tiles. The
[record implementation](../voxel-core/src/destruction/archive.rs) checks
the format, source identity and grid compatibility. See the
[migration notes](../docs/INTEGRATION.md#destruction-add-on-and-save-migration)
for older projects.

## Godot smoke tests

From `rust/` on Linux or macOS, run the Bash driver with the Godot editor
on `PATH` as `godot`, or set `GODOT` to its path. The driver builds the
extension, copies it into [`smoke_test/`](smoke_test/) and starts a fresh
Godot process for each check.

```sh
./voxel-gdext/smoke_test/run_smoke_test.sh
./voxel-gdext/smoke_test/run_smoke_test.sh --script-callbacks --zstd
./voxel-gdext/smoke_test/run_smoke_test.sh --release --render
```

The [driver](smoke_test/run_smoke_test.sh) checks script class presence
or absence for every build. The callback scene runs only with
`--script-callbacks`. The optional render check requires a display and Vulkan.

After running the driver, repeat a single scene against the library it
installed. For example, this command exercises paging and live SDF edits.

```sh
godot --headless --path voxel-gdext/smoke_test runtime_scene.tscn
```

### Scene guide

All scene names below are relative to [`smoke_test/`](smoke_test/).

| Scene | What to inspect |
|---|---|
| `api_test.tscn`, `smoke_test.tscn` | Class registration, methods, property usage and hints, pre-ready access and serialized scene loading |
| `runtime_scene.tscn`, `runtime_correctness.tscn` | Mesh upload, remeshing, viewer removal, invalid inputs, terrain shutdown, engine stats and region-file persistence |
| `variable_lod_3.tscn`, `lod_terrain_api.tscn` | Split and join, negative coordinates, bounds, live mesh grids, threaded planning, octrees, fading, collision levels and sparse full loading |
| `lod_render.tscn` | Forward+ viewport coverage and fades on flat and wavy ground with both mesh sizes and streaming systems |
| `blocky_terrain.tscn`, `blocky_parity.tscn`, `type_library.tscn` | Baked models, tiles and tint, collision boxes, rays, box motion, rotated types and ID map persistence |
| `voxel_tool.tscn`, `modifiers.tscn` | Brush and paste operations, raycasts, mesh SDF baking, A* and changes to sphere and mesh modifiers |
| `graph_function.tscn` | Typed nodes, wires, parameters, subfunctions, graph persistence, signal callbacks and generated output |
| `instancer_streaming.tscn`, `instancer_library.tscn`, `instancer_collision.tscn` | Placement, removal, mesh detail, scene transforms, persistence, collision shapes and viewer distance |
| `mesher_api.tscn` | Padding, standalone mesh and transition builds, palettes, image conversion and raycast results |
| `reentrancy.tscn`, `shutdown_failure.tscn` | Signal handlers and script overrides re-entering an updating terrain; a terrain leaving its tree while its flush cannot write, and the flush that succeeds once it can |
| `script_classes.tscn` | Worker callbacks for generation, loading and saving, including reading an edit in a second terrain |
| `replication.tscn` | Peer areas, edited revisions, malformed frames, headless server demand and delayed client application |
| `persistence.tscn` | Save and reload of stored properties on registered resources and nodes |

For public API changes, follow the [contribution guide](../../doc/source/contributing.md)
to compare the Godot dumps and regenerate the class reference.
