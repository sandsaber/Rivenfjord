# Architecture

Rivenfjord splits the runtime between two Rust crates. The boundary lets
you test a terrain update, including generation and meshing, without
starting Godot.

| Crate | Responsibilities |
|---|---|
| [`voxel-core`](https://github.com/sandsaber/Rivenfjord/tree/master/rust/voxel-core) | Voxel storage, generators, streams, meshers, paging, editing, worker scheduling and the algorithms behind instancing and modifiers |
| [`voxel-gdext`](https://github.com/sandsaber/Rivenfjord/tree/master/rust/voxel-gdext) | Native class registration, Godot resource conversion, scene callbacks, mesh upload, collision bodies, signals and editor integration |

Only the binding depends on the `godot` crate. Keep engine-independent
algorithms in the core. For example, a brush call should cross the extension
boundary once and update the affected voxels in Rust.

## Finding a binding

Godot classes live alongside related resources. For example, terrain
modifiers connect to the variable-LOD node in `modifiers.rs`, while
`mesh_sdf.rs` owns the mesh conversion and bake lifecycle shared with
editing tools. The meshers and their palette live in `meshers.rs`.
Instance library items share their settings and registration code in
`instance_library.rs`.

The [binding map](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/README.md#where-to-make-a-change)
links to each subsystem. The [manifest](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/api/port_status.json)
records the source of each registered class. Moving a binding requires
updating that path and any test references that moved with it.

## The data pipeline

A terrain node is the entry point for each update. It passes viewer
positions to its own `VoxelTerrainCore` and applies the resulting changes
to the scene.

```text
VoxelTerrain or VoxelLodTerrain  +  direct VoxelViewer children
        │
        ▼
VoxelTerrainCore  ── plan which blocks to load, mesh and unload
        │
        ├── stream lookup ── missing block ──► generator
        │         │                                │
        │         └─────────────► VoxelData ◄──────┘
        │                            │
        │                            ▼
        │                     MeshBlockTask
        │                            │
        │                            ▼
        │                      VoxelMesher
        │                            │
        ◄───────────── surfaces and collision data
        │
        ▼
Godot scene updates on the main thread
```

1. **Plan demand.** Each [viewer](../terrain_setup.md#voxelviewer-api)
   requests data, visuals or collisions around a position. Fixed terrain
   uses a single resolution. Variable-LOD terrain normally plans nested
   regions around each viewer and combines their demand.
2. **Resolve data.** The [stream](../streams.md) supplies saved blocks.
   A [generator](../generators.md) fills missing blocks. With no stream,
   generation supplies the initial data. `VoxelData` keeps a sparse map of
   16³ data blocks at each level of detail.
3. **Gather neighbors.** A mesher needs samples on both sides of a block
   boundary. A worker gathers the requested block and its padding. With
   16³ meshes it can read a 3 × 3 × 3 neighborhood. A 32³ mesh spans eight
   data blocks and can read up to 4 × 4 × 4 blocks with padding.
4. **Build surfaces.** The [mesher](../meshers.md) reads selected channels
   from the padded buffer and produces geometry and optional collision data.
   A fully empty block can finish without producing a visible mesh.
5. **Publish changes.** The core checks completed work against current
   demand and revisions. The binding creates or replaces `ArrayMesh`
   resources on child `MeshInstance3D` nodes, updates collision bodies and
   retires blocks that leave view.

The [pipeline test](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-core/tests/end_to_end_pipeline.rs)
exercises the core. The [runtime scene](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/smoke_test/runtime_process.gd)
also waits for mesh upload and verifies a voxel edit in Godot.

## Channels and edits

A `VoxelBuffer` holds eight channels. `VoxelFormat` selects the storage depth
of each channel. Choose a generator and mesher that agree on the data.

| Surface | Typical input | Godot mesher |
|---|---|---|
| Smooth ground or caves | Signed distance, with negative values inside | `VoxelMesherTransvoxel` |
| Model-based blocks | Type IDs in a baked library | `VoxelMesherBlocky` |
| Colored cubes | Raw colors or palette indices | `VoxelMesherCubes` |

An [edit](../editing.md) changes stored samples and invalidates affected
meshes, including neighbors that read the changed padding. Variable-LOD
edits propagate into coarser blocks. A save request captures a revision of
the data. A later edit can leave that block dirty again while the first
save is still in flight. See [Saving edits](../streams.md#saving-edits).

## Concurrency model

Each terrain owns a `ThreadedTaskRunner`. The automatic size is roughly
half the available hardware threads, with at least one worker per terrain.
`VoxelEngine.set_thread_count(n)` controls the size of **each** pool.
Existing terrains pick up the change on their next update.
`VoxelEngine.get_stats()` aggregates live pools. Use the terrain's
`get_statistics()` to inspect just one terrain.

Workers access storage through `SharedVoxelData`. The settings and per-LOD
maps use read/write locks. A `SpatialLock3D` coordinates overlapping
regions so a worker can gather samples while unrelated regions are edited.
Variable-LOD terrain can additionally move coverage planning to a separate
thread. See [Variable LOD updates](../terrain_setup.md#variable-lod-updates).

In a default build, call the extension from GDScript on the main thread.
The [script callbacks feature](../setup/building.md#optional-features)
allows generators and streams implemented in GDScript to run on paging
threads. Keep scene changes on the main thread and synchronize access to
mutable state shared by callbacks.

## Class naming

Rust structs can use an internal suffix such as `VoxelBufferGD`. The
`#[class(rename = VoxelBuffer)]` attribute exposes `VoxelBuffer` in ClassDB
and GDScript. Names such as `ZN_FastNoiseLite` and `ZN_SpotNoise` follow the
pinned upstream API. Rivenfjord also supplies helpers such as `ZN_Curve`
and [`VoxelTerrainReplicator`](../multiplayer.md).

The binding exposes some related classes as siblings under a Godot base.
For example, both terrain classes extend `Node3D`. Check the
[class reference](../api/class_reference.md) for the actual base and
[implementation status](../status.md) for compatibility limits.
