# Architecture

Two crates form the core and its Godot binding. The boundary lets
you test a terrain update or split a destructible object into fragments
without starting Godot.

| Crate | Responsibilities |
|---|---|
| [`voxel-core`](https://github.com/sandsaber/Rivenfjord/tree/master/rust/voxel-core) | Voxel storage, generators, streams, meshers, paging, editing, worker scheduling, instancing, modifiers, mesh voxelization and structural analysis |
| [`voxel-gdext`](https://github.com/sandsaber/Rivenfjord/tree/master/rust/voxel-gdext) | Native class registration, Godot resource conversion, scene callbacks, mesh upload, collision bodies, signals and editor integration |

Only the binding depends on the `godot` crate. In a
[standalone Rust application](../setup/standalone.md), the host drives
the terrain update loop and consumes its events. The host can supply a
renderer, physics simulation and network transport as needed.

Choose storage by what needs to move. A landscape pages sparse blocks
around viewers. A breakable arch has its own local grid, so part of it can
fall, rotate and take another hit. Both paths use the core meshers.
The [architecture audit](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/ARCHITECTURE_AUDIT.md)
maps the modules, resource budgets and proposed refactors.

## A second renderer

[Haulage 04](../demos/standalone.md) connects `voxel-core` directly
to winit and wgpu. The [host](https://github.com/sandsaber/Rivenfjord/tree/master/rust/riven-host)
reads one block, applies palette edits and consumes the cube mesher’s
indexed triangles. One accepted rebuild replaces the wall geometry and
the rectangles used for a straight cart sweep. On reload, it constructs
both again from saved voxels. Lighting and the surrounding mine belong
to the application. The Rust host has no dependency on the Godot binding.

[Deep Shift in Rust](../demos/standalone.md#deep-shift) keeps the sparse
mine state while dense chunks enter and leave the view. A cut at a
boundary can change a neighbouring chunk’s padding. The host rebuilds
each affected mesh and its collision rectangles before drawing. It drops
the corresponding wgpu buffer when the chunk leaves the active set.
A worker prepares up to two chunks ahead. Each result carries a ticket
that a cut can invalidate even after the host receives the mesh. The
host checks the ticket before activating the mesh, collider and GPU
buffer. Loading a save drops all predictions and reconstructs the
chunks around the rail crossing.

[Free Dig](../demos/standalone.md#free-dig) traces the centre ray
through the loaded grid. The first solid stops the ray. The core
validates the whole brush before removing any material. A page with
natural rock edits uses `RMP2`. Pages containing only gate and support
edits still use `RMP1`. The two modes have separate save directories.

Free Dig copies the mine state after a hit. One worker encodes and writes
the snapshot while the host accepts more edits. A newer full snapshot
can replace the waiting one. The writer rotates slots only after success.
The sight distinguishes the visible tick from the last confirmed save.
Reload and normal shutdown wait for the newest tick.

[Falling roofs](../demos/standalone.md#falling-roofs) use the saved
release tick and world tick. The same lower face drives the shader,
walking checks, clearance sweeps and the picking ray. The mine keeps
advancing the fall at 30 Hz after the supporting chunks leave the
active set. Cuts during motion share the next physics step.

[Flooding](../demos/standalone.md#flood-the-mine) keeps the 32 × 128
hydraulic grid active across chunk boundaries. The host uploads one
64 KiB buffer of elevations, depths and face velocities per changed
rendered tick. The shader draws only the resident bands. On reload,
the core reconstructs all four components from saved volumes and
velocities without advancing the simulation.

[Timber jam](../demos/standalone.md#timber-jam) adds four guided beams.
Drag changes both beam motion and water velocity. A contact chain raises
the local crest. The pins fail when both instantaneous and filtered
loads exceed the limit with at least two beams caught. The checkpoint
stores the filter alongside beam poses, velocities and the release tick.

[Broken supports](../demos/standalone.md#broken-supports) tracks which
cells in each timber frame still connect to a foot. Unsupported runs
leave the voxel mesh and enter the water simulation as rotating bodies.
Their submerged sections restrict flow. The contact counter observes
whether wood spans the gap without forcing it to stay there.

[Two gaps](../demos/standalone.md#two-gaps) tracks which beams touch
both sides of each gap through a connected chain. On an interactive
reload the host validates the newest candidate first. It compares all
18³ cells of each resident page, including its halo, before reusing a
mesh and its collision. Pending uploads survive the swap. The host
discards speculative buffers and refreshes the water surface even if
the restored tick matches the previous one.

## Structural support across hosts

The [Rust support API](../setup/standalone.md#trace-structural-support)
answers a reachability question. Can a surviving foundation reach a
member through active links? The mine builds reciprocal links between
face neighbours. The castle builds directed links from measured contact
patches. A harbour room keeps a separate logical member for the upper
storey even if its physics representation has multiple panels.

For fixed structures with up to 64 members,
[SupportState](../setup/standalone.md#repeat-a-cut) distinguishes a direct
hit from the loss of the last path to a foundation. The host restores
moving bodies separately and scopes delayed commands to the same instance.

The [castle replay](https://github.com/sandsaber/Rivenfjord/blob/master/research/e3-contacts/README.md)
keeps the posts in the graph and cuts away their tops. A changed
interface invalidates earlier work even when the remaining contacts
still carry the entire roof. The district checks the contact revision
before publishing colliders and moving bodies together.

[The portability audit](https://github.com/sandsaber/Rivenfjord/blob/master/research/e1-support/README.md)
identifies which cuts, release rules and recovery checks remain specific
to each host. Force distribution and material failure have their own
solvers.

## Match an edit to its consumers

One edit can affect different things at different distances. A changed
surface needs its mesh neighbours. Removing the last bearing can release
a whole room. Cutting the bed under a reservoir can affect a distant
pool several ticks later.

| Example | What changes immediately | What can continue later |
| --- | --- | --- |
| [Gold vein](../demos/excavation.md) | The brush removes cells and credits the ore it actually removed. | The host installs the new mesh and collision together. |
| [Tower](../shattered-coast.md) | Repeated cuts can reuse paths to anchors. A wide cut can fall back to a scan. | Unsupported islands leave the wall and become independent bodies. |
| [Deep Shift](../demos/deep-shift.md) | A cut invalidates page neighbours, affected posts and opened bed cells. | Roof motion and water continue outside the visible terrain. |
| [Rift](../demos/rift.md) | Opening a shaft changes which cavities can exchange water. | The local scene keeps hydraulic state when terrain pages leave. |

The [C1–C5 comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/c5-combined/findings.md)
distinguishes doing less work locally from sharing the dispatch loop.
A local update can win even when coordination costs more than it saves.

The optional [native Jolt server](../multiplayer.md#live-castle) uses a
separate workspace. [Crowd routing](https://github.com/sandsaber/Rivenfjord/tree/master/rust/riven-crowd)
also lives outside the voxel core. An independent host can use the
terrain pipeline without either component.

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

### Terrain

In Godot, a terrain node is the entry point for each update. It passes viewer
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

### Destructible objects

The [fracture component](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/addons/rivenfjord/fracture.gd)
adopts a static mesh. It can leave the original visible while the native
[`RivenVolume`](../api/class_reference.md#rivenvolume) prepares its replacement.
A volume uses one cell size throughout. Adaptive preparation chooses a
coarser size if the full grid would exceed the object budget.

1. **Prepare the source.** The binding copies triangles, surface IDs, UVs
   and colors and bakes the source scale into local coordinates. The core
   checks closure, builds a spatial index and samples signed distances.
   Instances can share the immutable source and grid through a `Blueprint`.
2. **Edit the field.** Each `Volume` inherits its distances from the source
   and stores changes in copy-on-write pages of up to 2,048 samples.
   Material overrides take space only on painted pages. A brush marks
   affected 16³ tiles and neighbors that read the changed samples. Smooth meshes
   use Transvoxel. Blocky destruction uses Cubes. Both use the same solid
   samples and can switch display mode without another source bake.
3. **Find support.** Face-connected solid samples form islands. Selected
   faces and local anchor boxes hold static islands in place. A moving
   piece keeps its largest island. The native worker checks the combined
   fragment budget before moving any samples out of the parent. A separate directed graph computes
   collapse waves between structural pieces whose support links the game
   supplies.
4. **Publish results.** Poll the native job, then drain the tiles and
   fragments before starting the next rebuild. An empty tile removes its
   previous geometry. The actor installs static triangle collisions with
   their visible tiles. The [debris pool](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/addons/rivenfjord/debris.gd)
   gives moving pieces to Godot as rigid bodies with compound box shapes.
   Fewer boxes can close small gaps. The core computes mass properties
   from the full set of solid samples even when it merges boxes.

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

Object saves have a separate lifetime. Keep a stable source ID and the
matching mesh, scale and grid settings. The native delta records changes
relative to the source, or to empty space within a cropped fragment.
The pool adds each body's transform, velocities, sleep state and remaining
lifetime. Wait for the actor and pool to finish their work before taking
snapshots. A terrain save tracker covers terrain data only. The game owns
the object snapshots, their storage and the decision to unload a scene.

For example, the [fortress district](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/fortress/district.gd)
keeps the original architecture in memory. When the player travels far
enough away, it captures edited objects and active bodies, frees the
actors, returns bodies to the pool and hides the architecture. A closer
return threshold prevents repeated unloading at the boundary. On return,
the district restores source objects before their fragments.

## Concurrency model

Each terrain owns a `ThreadedTaskRunner`. The automatic size is roughly
half the available hardware threads, with at least one worker per terrain.
`VoxelEngine.set_thread_count(n)` controls the size of **each terrain** pool.
Existing terrains pick up the change on their next update.
`VoxelEngine.get_stats()` aggregates live terrain task runners. Use the terrain's
`get_statistics()` to inspect just one terrain.

Workers access storage through `SharedVoxelData`. The settings and per-LOD
maps use read/write locks. A `SpatialLock3D` coordinates overlapping
regions so a worker can gather samples while unrelated regions are edited.
Variable-LOD terrain can additionally move coverage planning to a separate
thread. See [Variable LOD updates](../terrain_setup.md#variable-lod-updates).

Asynchronous object preparation and rebuilding use a separate shared
worker pool. It takes the engine thread setting on first use, clamped to
one through four workers. A CPU bake above 65,536 samples can divide
independent columns among spare threads. A process-wide counter limits
additional grid helpers to seven, even with multiple concurrent bakes.
Mesh extraction, scene updates and physics
changes stay on the main thread. The extension joins its object workers
when the scene stage shuts down.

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
