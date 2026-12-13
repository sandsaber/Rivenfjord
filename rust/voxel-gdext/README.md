# Rivenfjord · `voxel-gdext`

Godot 4.7 bindings for the [Rivenfjord voxel engine](../../README.md).
This crate builds the native library Godot loads. It converts values,
registers classes and connects scene updates to [`voxel-core`](../voxel-core/).
The core owns the engine-independent algorithms.

For a game project, start with the [desktop add-on](../docs/INTEGRATION.md#desktop-quick-start)
and [terrain quickstart](../../doc/source/terrain_setup.md).
For a binding change, build the library and run the relevant scenes below.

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
| Buffer conversions, brushes and movement | [voxel_buffer.rs](src/voxel_buffer.rs), [voxel_tool.rs](src/voxel_tool.rs), [queries.rs](src/queries.rs) |
| Generator resources and noise | [generators.rs](src/generators.rs), [noise.rs](src/noise.rs), [multipass.rs](src/multipass.rs) |
| Graph functions and editor data | [graph_function.rs](src/graph_function.rs), [editor_data.rs](src/editor_data.rs), [editor.rs](src/editor.rs) |
| Meshers, palette and block models | [meshers.rs](src/meshers.rs), [blocky_model.rs](src/blocky_model.rs), [blocky_types.rs](src/blocky_types.rs) |
| Scene and mesh instance items and colliders | [instance_library.rs](src/instance_library.rs), [instancer_body.rs](src/instancer_body.rs) |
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
| `script_classes.tscn` | Worker callbacks for generation, loading and saving, including reading an edit in a second terrain |
| `replication.tscn` | Peer areas, edited revisions, malformed frames, headless server demand and delayed client application |
| `persistence.tscn` | Save and reload of stored properties on registered resources and nodes |

For public API changes, follow the [contribution guide](../../doc/source/contributing.md)
to compare the Godot dumps and regenerate the class reference.
