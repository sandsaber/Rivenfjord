# Rivenfjord status and roadmap

**A standalone Rust voxel engine with Godot integration**

The [standalone Rust library](setup/standalone.md) runs without Godot.
The compatibility figures below describe the Godot 4.7+ extension. The
[terrain quickstart](terrain_setup.md) builds a scene from scratch.
The [playable demo](https://github.com/sandsaber/Rivenfjord/tree/master/rust/demo)
uses four or five levels of detail to stream a seeded coast, with terrain editing,
collision and saves.

The [mine guide](mine.md) lists scene options, engine defaults and
experiments. The [research plan](https://github.com/sandsaber/Rivenfjord/blob/master/research/PLAN.md)
tracks open questions separately from compatibility with upstream Godot classes.

## Engine and hosts

| Path | Available now | Boundary |
| --- | --- | --- |
| [Rust library](setup/standalone.md) | Generate, mesh, edit and save a world. [Trace structural support](setup/standalone.md#trace-structural-support). Run a two-peer [headless example](demos/server.md). | The host supplies display, input and transport. |
| [Godot integration](demos/index.md) | Explore terrain, damage buildings and flood mine scenes using the GDExtension. | Desktop source launcher on macOS and Linux. Android comparisons use separate test exports. |
| [Native Jolt](multiplayer.md#live-castle) | Run bounded server simulations with restart and reconnection tests. | The server owns a defined world and protocol for each test. |
| [Independent Rust host](demos/standalone.md) | Restore a flood during a roof fall or a [timber jam](demos/standalone.md#timber-jam). | [Free Dig](demos/standalone.md#free-dig) adds aimed cuts to the preset routes. Water has one surface per column. Two spans move vertically. The [two gaps](demos/standalone.md#two-gaps) can trap the same beams twice. Clearance uses straight sweeps. [D2](https://github.com/sandsaber/Rivenfjord/blob/master/research/d2-stream/README.md) checks two seams against Godot and Jolt. |

[C6](performance.md#tower-cuts-and-mine-ticks) enabled bounded anchor
repair for repeated edits and a lighter mine step. See the
[adoption register](https://github.com/sandsaber/Rivenfjord/blob/master/research/ADOPTION.md)
for the scope of each default. Public release remains on hold.

## API compatibility

The [compatibility manifest](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/api/port_status.json)
tracks the public API of [Zylann/godot_voxel at `44ef4bf1`](https://github.com/Zylann/godot_voxel/tree/44ef4bf1e9914fed7c02b5577c494ff11342d2d2).
The manifest covers 73 upstream classes.

| Status | Classes | Meaning |
|---|---:|---|
| Complete | 61 | The binding implements the pinned API and cites executable tests for its behavior. This includes two classes that require `script-callbacks`. |
| Partial | 5 | The two terrain nodes lack GPU generation. The three instance library item classes depend on the missing `VoxelInstanceGenerator`. |
| Deferred | 7 | The canonical class or behavior is unavailable. Some names still appear in the editor, including the SQLite placeholder. |

Rivenfjord also provides classes outside that list, including
`VoxelGeneratorFjord`, `RivenVolume` and `VoxelTerrainReplicator`. The
[class reference](api/class_reference.md) shows the registered API with
script callbacks enabled. The [roadmap](https://github.com/sandsaber/Rivenfjord/blob/master/ROADMAP.md)
lists milestones R1–R8. The [compatibility plan](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/API_COMPATIBILITY_PLAN.md)
tracks remaining work under API-A, API-B and API-C.

## Feature matrix

### Terrain and rendering

| Feature | Available behavior | Limits and setup |
|---|---|---|
| [Fixed terrain](terrain_setup.md) | `VoxelTerrain` pages data, renders meshes, creates colliders and emits block notifications. Data-only viewers can load an area without meshing it. | Streaming needs a viewer. Assign terrain resources before adding the node to the scene. |
| [Variable LOD](terrain_setup.md) | `VoxelLodTerrain` supports multiple viewers with clipboxes, optional threaded planning, transition masks, fading, collision by level and live switches to legacy octrees. | Legacy octrees use a single viewer. Configure level count and bounds before initialization. Terrain GPU generation and detail normal maps are unavailable. The optional object template compute baker is independent of terrain generation. |
| Mesh and storage grids | Both nodes can change mesh size between 16³ and 32³ at runtime, retaining dirty voxels, active saves and persistent instance layers. | Storage and saves use 16³ data blocks. Larger meshes can reduce draw calls and raise the cost of remeshing an edit. |
| [Smooth and colored meshes](meshers.md) | Transvoxel supports regular and transition cells, Mixel4, Single S4 and optional simplification. Cubes supports simple and greedy meshing with palette colors. | C++ sphere fixtures exercise untextured regular cells. Atlas mode for cubes remains deferred. |
| [Blocky terrain](meshers.md) | Model and type libraries bake cube, mesh, empty and fluid models. The mesher handles tiles, ambient occlusion, rotations, cutouts, tint and shadow occluders. | Assign the mesher and library before the terrain enters the tree. |
| [Physics and queries](physics_collision.md) | Godot collision shapes, world-space voxel raycasts, a sliding box mover with steps and blocky A* pathfinding are available. | The [standalone Jolt server](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/CASTLE_RESTART.md) restores bounded rigid worlds. The [live castle](multiplayer.md#live-castle) replicates a fixed set of bodies. The demo uses Jolt by default. |

### Generation, editing and persistence

| Feature | Available behavior | Limits and setup |
|---|---|---|
| [Generators](generators.md) | Flat, waves, noise, heightmap, image, graph and seeded fjord generators run on the CPU. Graph functions support typed nodes, sub-functions, SDF, types, texture indices and weights. | The GraphEdit add-on edits graphs. Multipass generation is deferred. |
| [Noise](generators.md) | FastNoiseLite uses a vendored Rust crate checked against C++ samples. FastNoise2 has a scalar backend with fixtures for all 42 pinned encoded node kinds. | FastNoise2 output changed when the scalar backend replaced the earlier FastNoiseLite substitute. Check existing procedural worlds before upgrading. |
| [Shattered Coast](fracture.md) | Textured meshes, first-hit conversion, smooth and cube rendering, anchored islands, [local heat and moisture](shattered-coast.md#heat-a-timber-wall), [off-centre loads](shattered-coast.md#leave-a-bearing-intact), editable rigid debris and versioned deltas. | Open sheets acquire thickness during baking. Heat acts on the brush region. The upright section model estimates bending stress without elastic deformation or fatigue. |
| [Original colour-grid objects](destructible.md) | The desktop add-on converts closed triangle models into editable grids with local collision and JSON snapshots. | Static, unit-scale objects up to 85 cells per axis. The mesh importer uses one colour. |
| [Voxel tools](editing.md) | Tools support brushes, paste, raycasts, metadata and mesh SDF baking. Sphere and baked mesh modifiers affect generated LOD terrain. | In streaming mode, check `is_area_editable` first. The target blocks and any required LOD parents must be loaded. Modifiers preserve hand edits and stream-loaded blocks. |
| [Streams and saves](streams.md) | Memory and region streams support asynchronous saves, generation-specific completion trackers, retries and a synchronous flush. Sparse full-load mode works on LOD terrain with a generator alone or a memory stream. | Region and script streams use normal paging. Keep a single writer per world. `VoxelStreamSQLite` cannot read or write blocks. |
| [World formats](streams.md) | The v4 serializer handles block and voxel metadata, including supported Godot Variants. It upgrades v2/v3 block payloads in memory. Offline conversion can change region, sector and block sizes. | Region containers are written as v3, or as v4 under `block_checksums`, and read as v3 or v4, which is v3 with a checksum of its header and one per block. Engine-only metadata such as objects is skipped. LZ4 is the default. Optional `zstd` adds a native C dependency. |
| [Instancing](instancing.md) | MultiMesh and scene items follow terrain edits, with mesh detail levels, colliders, removal callbacks and fading. Persistent scene layers track local position, rotation, uniform scale and removals. | Reuse the same `VoxelStreamMemory` and stable item IDs to keep LOD0 layers. Region files and script streams save voxel data only. |
| [Multiplayer](multiplayer.md) | `VoxelTerrainReplicator` supplies whole edited LOD0 blocks as revisioned frames by peer area. Clients can hold frames for blocks that have yet to load. | The game supplies transport and reliability. Edit deltas, higher LODs, instance replication and the upstream synchronizer are unavailable. |

### Godot integration

- **Build options.** The default library omits `VoxelGeneratorScript` and
  `VoxelStreamScript`. Enable [script callbacks](setup/building.md) for both.
  Their GDScript callbacks run on paging threads. This build adds
  synchronization to calls into the extension.
- **Types and defaults.** gdext 0.5 cannot express inheritance between
  extension classes. Concrete types expose shared methods directly and
  some properties accept a `Resource` with a runtime class check.
  Rivenfjord defaults to clipboxes and 32 blocks per region axis. Upstream
  defaults to the legacy octree and 16 blocks per region axis.
- **Workers.** Each terrain owns a worker pool. `VoxelEngine.set_thread_count(count)`
  sets the worker count per terrain. `VoxelEngine.get_stats()` aggregates the pools.
- **Editor and import.** The desktop package includes the graph editor.
  The instancer editor plugin provides an empty panel and a surface point counter. `VoxelVoxLoader`
  reads the first model of a MagicaVoxel file through Godot file access.

## Verification and performance

| Evidence | Coverage |
|---|---|
| [Core tests](https://github.com/sandsaber/Rivenfjord/tree/master/rust/voxel-core/tests) | End-to-end terrain pipeline, LOD reference model, allocation checks and concurrent edits. C++ fixtures cover regular Transvoxel meshes, lookup tables and FastNoiseLite samples. |
| [Manifest tests](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/tests/port_status.rs) and [API comparison](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/api/compare_upstream.py) | The tests validate class entries and test references. The comparator checks a Godot dump against the pinned API, including property order, hints and defaults. |
| [Godot smoke driver](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/smoke_test/run_smoke_test.sh) | The driver runs 20 headless scenes by default and 21 with `--script-callbacks`. Running as root skips the shutdown failure test. `--render` adds a Forward+ framebuffer check requiring a display and Vulkan. |
| [Integration guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/INTEGRATION.md) | The same Linux x86-64 add-ons and demo ZIPs passed checks on Godot 4.7.2 and 4.8. Android arm64 and x86-64 have NDK r30 cross-build evidence. |
| [Mine contact recovery](multiplayer.md#mine-contact-recovery) | Godot 4.8 on Mac and 4.7.1 on Galaxy A16 and S26 Ultra rejoined a local Rust server. This run covers those clients only. Windows, iOS and Android x86-64 need separate runtime checks. |
| [Shattered Coast measurements](performance.md#rendering-the-fortress) | On Godot 4.8, exploration and wall editing each completed once in the reserved window. A GPU reset interrupted collapse. The separate shared-load series completed all six trials. Repeatability and long Radeon stability remain open. |
| [Runtime follow-up](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/benchmarks/runtime/README.md) | CPU preparation, material and collision continuity, interrupted writes, repeated district loading and software-rendered streaming checks. |
| [Earlier demo stress report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/RIVENFJORD.md#packaged-destructible-object-check) | The extracted demo sustained 120 FPS at 1920 × 1080 on the Radeon 8060S for 120 seconds through Xwayland. The p99 frame time was 9.164 ms. The process exited normally. Native Wayland exit stalls are documented in the report. |

See the [migration report](https://github.com/sandsaber/Rivenfjord/blob/master/REPORT.md)
for historical CPU benchmarks and their workloads. To check a new build,
follow the [contributor guide](contributing.md) and run the local checks.
The repository keeps the workflow definitions for reference. A push
alone does not verify a revision.
