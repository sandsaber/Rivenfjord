# Terrain quickstart

[Load Rivenfjord in Godot](setup/loading_in_godot.md) first. This example
builds a small landscape with rolling hills. The camera determines what
you see. A separate `VoxelViewer` tells the terrain where to load blocks.

To see a larger scene first, [run the fjord](demo.md). Its generator,
vegetation, fortress and save system are separate from the minimal
terrain below. Start with the small example when diagnosing a blank
viewport or missing collision.

## Minimal setup in GDScript

Create a **3D Scene** with a single `Node3D` root. Attach the following
script to the root, save the scene and press **F6**.

```gdscript
extends Node3D

func _ready() -> void:
    var waves := VoxelGeneratorWaves.new()
    waves.height_start = -8.0
    waves.height_range = 16.0
    waves.pattern_size = Vector2(24, 24)

    var terrain := VoxelTerrain.new()
    terrain.name = "Terrain"
    terrain.generator = waves
    var viewer := VoxelViewer.new()
    viewer.view_distance = 64
    terrain.add_child(viewer)
    add_child(terrain)

    var sun := DirectionalLight3D.new()
    sun.rotation_degrees = Vector3(-50, -30, 0)
    add_child(sun)

    var camera := Camera3D.new()
    camera.position = Vector3(0, 24, 32)
    add_child(camera)
    camera.look_at(Vector3.ZERO)
    camera.make_current()
```

![The first terrain with smooth grey hills rendered by the example](images/terrain.webp)

The viewer stays at the terrain origin. The camera looks down at the
surface, which ranges from Y = −8 to Y = 8. Workers build the mesh blocks
over several frames. In the **Remote** scene tree, expand `Terrain` to see
the `VoxelViewer` and the generated `MeshInstance3D` children.

The terrain resolves its `generator`, `mesher`, `format` and `stream` in
`_ready()`. Assign them **before adding the terrain to the scene tree**.
The parent node's `_ready()` is too late to configure a terrain already
saved as its child. For that setup, assign resources in the Inspector.

## Choose a terrain

| Node | When to use it | Controls |
|---|---|---|
| `VoxelTerrain` | One resolution across the loaded area | `max_view_distance` defaults to 128 voxels. `set_lod_count()` accepts only 1. |
| `VoxelLodTerrain` | Finer meshes near viewers and coarser meshes in the distance | Set `lod_count` from 1 to 23 before entering the tree. The default is 4. |

Both classes extend `Node3D` directly. Use that type for a shared node
reference or use the concrete class for its methods. `VoxelNode` is abstract.

To try variable detail, replace the `var terrain := VoxelTerrain.new()`
line in the example with the following lines, keeping the indentation.

```gdscript
    var terrain := VoxelLodTerrain.new()
    terrain.lod_count = 3
    terrain.lod_distance = 16.0
```

Both nodes stream by default. They need a `VoxelViewer` **directly under
the terrain**. A viewer added later starts streaming. When the last viewer
leaves, the terrain unloads its streamed blocks. To preview a terrain
configured in the editor, add the viewer in the scene and turn on
`enabled_in_editor`. The example script creates its nodes only at runtime.

## Choose the data and surface

- A [generator](generators.md) provides the initial voxel values. With no
  generator assigned, the built-in waves use a 128 × 128 pattern size and
  a height range of 60. A newly created `VoxelGeneratorWaves` resource
  starts with a 30 × 30 pattern and a height range of 30.
- The [mesher](meshers.md) must read the channel the generator writes.
  The default Transvoxel mesher uses signed distances (SDF). Use
  `VoxelMesherBlocky` with type IDs and a model library, or
  `VoxelMesherCubes` with colors.
- A [stream](streams.md) supplies saved blocks before the terrain asks the
  generator for missing ones. With no stream, edits stay in memory during
  the terrain's lifetime. Use `VoxelStreamRegionFiles` for disk storage.
  `VoxelStreamMemory` lets other terrain instances reuse the same resource
  in one session.

For a noise heightmap, replace the waves setup and generator assignment
inside `_ready()` with the following code. Keep the viewer, light and camera.

```gdscript
    var generator := VoxelGeneratorHeightmap.new()
    generator.seed = 1234
    generator.frequency = 0.01
    generator.height_start = -10.0
    generator.height_range = 20.0

    var terrain := VoxelTerrain.new()
    terrain.name = "Terrain"
    terrain.generator = generator
```

## VoxelTerrain API

| Member | Use |
|---|---|
| `bounds` | Limit the terrain to an `AABB` in voxels. The default bounds are effectively infinite. The equivalent property on `VoxelLodTerrain` is `voxel_bounds`. |
| `material_override` | Set a material for mesh blocks before they upload. |
| `generate_collisions` | Enable per-block [trimesh collision](physics_collision.md), on by default. |
| `get_voxel_tool()` | Obtain a `VoxelToolTerrain` for [editing](editing.md), raycasts and metadata. |
| `set_voxel_sdf(x, y, z, value)`, `get_voxel_sdf(x, y, z)` | Write or read a single SDF sample. A successful write schedules remeshing. Check the returned boolean. |
| `raycast(ox, oy, oz, dx, dy, dz, max_distance)` | Return `[x, y, z, hit]` for valid inputs. Use the voxel tool's raycast for a `VoxelRaycastResult`. |
| `save_modified_blocks()` | Queue edits and return a [save tracker](streams.md#saving-edits). |
| `flush_pending_saves()` | Save pending edits while keeping paging active. Returns `false` if the flush fails. |
| `shutdown_and_flush()` | Stop paging and save pending edits before freeing either terrain type. On `false`, keep the node and retry after fixing the stream. |
| `get_version()` | Read the core version string. |

Before a brush stroke, call `terrain.get_voxel_tool().is_area_editable(box)`
for the entire edit area. Streaming requires the affected blocks to be
loaded. A variable-LOD edit also needs the coarser parent blocks. A visible
surface alone does not guarantee that the area is editable.

## Mesh and storage grids

Both terrain nodes store data in 16³ blocks. Set `mesh_block_size` to
`16` (default) or `32`. You can change it while the terrain is running.
A 32³ mesh spans eight storage blocks. A larger mesh can reduce the number
of draw calls on wide surfaces, but a small edit can require rebuilding more
geometry. For frequent brush edits, start with 16 and measure in your scene.

A rendered block becomes a child `MeshInstance3D` named `mesh_lod0_X_Y_Z`
at its origin. At LOD0, voxel (-24, 7, 24) belongs to data block (-2, 0, 1)
and, with size 32, mesh block (-1, 0, 0). At each coarser LOD, double both
strides.

For finite variable-LOD bounds, align both ends of `voxel_bounds` to
`mesh_block_size * (1 << (lod_count - 1))` voxels on every axis. For example,
three levels and a mesh size of 16 require multiples of 64. Invalid bounds
stop initialization. Fixed terrain rounds the storage area outward to whole
meshes so larger blocks still cover the same ground as the default grid.

A live change keeps the storage keys, dirty voxels and stream format.
The old mesh nodes and colliders retire immediately. Replacements load on
subsequent updates. Pause interactions that require ground contact until
the corresponding colliders are active. A grid incompatible with the
current bounds or a failed instance save prevents the change.

## VoxelViewer API

| Property | Behavior |
|---|---|
| `view_distance` | View radius in voxels, capped by `max_view_distance` on fixed terrain. Default `128`. |
| `view_distance_vertical_ratio` | Vertical reach as a fraction of `view_distance`. Default `1.0`. |
| `requires_visuals` / `requires_collisions` | Request meshes and colliders. Both default to `true`. Disable both for a data-only viewer. |
| `network_peer_id` | Identifies the player represented by a server-side viewer. Default `0` means no peer. |
| `requires_data_block_notifications` | Request data block notifications for this peer on `VoxelTerrain`. Off by default. See [multiplayer](multiplayer.md). |
| `enabled_in_editor` | Enable streaming in the editor. Off by default. |

For a terrain created in the editor, attach this script to a separate
player node and assign the terrain in the Inspector. Remove any stationary
viewer if you want blocks at the starting point to unload.

```gdscript
extends Node3D

@export var terrain: Node3D
var viewer := VoxelViewer.new()

func _ready() -> void:
    viewer.view_distance = 96
    terrain.add_child(viewer)
    viewer.global_position = global_position

func _process(_delta: float) -> void:
    viewer.global_position = global_position

func _exit_tree() -> void:
    if is_instance_valid(viewer):
        viewer.queue_free()
```

## Diagnostics

Add this method to the quickstart script. It prints a single report when
the first mesh arrives. If nothing appears, check the Output panel for
errors, confirm that the viewer is a direct child and check that its
vertical range includes the surface.

```gdscript
func _process(_delta: float) -> void:
    var terrain = $Terrain
    if terrain.get_mesh_block_count() > 0:
        print(terrain.get_statistics())
        set_process(false)
```

`get_statistics()` returns an empty dictionary before initialization.
`blocks_loaded`, `blocks_unloaded`, `meshes_built` and `meshes_dropped`
are cumulative. Use `get_mesh_block_count()` for the current number of
uploaded blocks. The keys listed in `unmeasured` have placeholder zeros.

The five `time_*` keys are the phases of the last update, in microseconds:
telling which blocks the viewers require and committing the difference,
with the batch of tasks reserved and linked to the pool in the commit
(`time_detect_required_blocks`), making the task of each block to load and,
on a terrain of several levels, handing it the saves to write
(`time_request_blocks_to_load`), taking back what the workers finished
(`time_process_load_responses`), making the task of each block to mesh
(`time_request_blocks_to_update`), and taking the meshes of edits back and
publishing meshes and colliders to the scene
(`time_process_update_responses`). `render_ops` is the number of render
operations that update applied and `render_uploads` how many of them gave a
block its mesh; `time_render_uploads` is the time of those, so the price of
a block on the main thread is their sum per upload. A terrain times its
updates only while a script reads the statistics: the first read gives zeroes
for the times and turns the timers on, which stay on for a second after the
last read, so a script that reads every update measures them all and a game
that never reads pays nothing. Read the statistics each frame into a maximum
to judge a phase; one update may have had nothing to do in it.

`stream_starved_updates` is how many updates since the terrain began
published no event of the stream while one waited behind the meshes edits
asked for, and `longest_stream_starved_run` the most that came in a row.
Both are 0 without a budget of time, since an update then publishes all it
reports, and always on `VoxelTerrain`, which has no budget of time. A
number that grows while a player paints says that the world around is not
coming in; "Spread work across frames" below says why and what to change.

### Memory of the resident meshes

`resident_mesh_bytes` is the capacity the meshes of the resident blocks
reserve inside the terrain, next to the meshes and colliders Godot holds,
and `retained_mesh_bytes` what the pool of mesh buffers keeps for reuse, at
most 8 MiB. `retain_mesh_geometry` on `VoxelTerrain` and `VoxelLodTerrain`
says whether a block keeps the arrays of its mesh once Godot took it. It is
on by default: a block that needs its mesh again shows what it holds.

Off, the arrays go with the mesh and the block keeps the rest. From then on
the block is meshed again by a mesh task, as an edit meshes it, whenever it
is asked for a feature it stopped needing: a viewer that walks back over
ground it left, one that turns `requires_visuals` or `requires_collisions`
off and on. The task shows the same mesh, so nothing looks different; what
changes is the work. On one CPU shared by two cores, a step of 64 voxels
back after a flight publishes 61 meshes with the switch off and 8 with it
on, and calms in 82–83 ms against 66. A viewer that walks back and forth
builds a third more meshes. Keep the property off only where viewers rarely
return to what they leave, or where the memory saved is worth that work.

On one CPU shared by two cores, the
[stream probe](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/COAST_BENCH.md#probe-the-paging-without-rendering)
with the `low` profile holds 7.8, 10.2 and 28.6 MB after the arrival, the
teleport and the flight with the arrays retained. With them released the
pool of mesh buffers keeps 6.5–6.6, 6.9–7.3 and 8.4 MB instead: 15–17, 28–32
and 71 per cent less; the arrival, the teleport and the flight calm in the
same time, and no frame goes over 18 ms. The Rivenfjord demo keeps the
default.

## Variable LOD updates

Each terrain owns a paging pool. `VoxelEngine.set_thread_count(n)` sets
the size **per terrain**. Two terrains at eight workers each use sixteen
paging workers. The automatic count is cached for the process. Revisit
the explicit setting if the process moves to a different CPU quota.

`VoxelLodTerrain.cache_generated_blocks` and the `normalmap_*` settings
round-trip with the scene for compatibility. They currently have no
runtime effect. For persistent generator output use the stream's
[`save_generator_output` setting](streams.md#stream-settings).

Region-backed modifier updates check the stream on a worker. Allow later
terrain ticks to apply the result. Edited blocks, saved blocks and blocks
whose storage could not be read keep their current values.

### Choose the streaming system

`VoxelLodTerrain` uses multi-viewer clipboxes by default. Each viewer's
requested distance is limited by the terrain's `view_distance` (default
512) and the core's 192-voxel cap. The planner rounds demand to blocks at
each level, so the resulting surface can extend beyond that distance.

To switch to the single-viewer system, set
`streaming_system = VoxelLodTerrain.STREAMING_SYSTEM_LEGACY_OCTREE`.
Only the last active viewer participates. The planner updates the octrees
as that viewer moves. With no viewer the octrees unload. The subdivision
test uses `lod_distance` at each level. The root region uses the terrain's
`view_distance`, capped at 192 voxels by the core. The legacy planner rejects
a request that exceeds 32,768 nodes or 65,536 data blocks, estimated from
the per-level bounding boxes including meshing neighbors. Reduce the distances
if the terrain reports `OctreeDemandTooLarge`.

`debug_get_octrees_detailed()` returns alternating root positions and nodes
in legacy mode. Each node contains a state (0 missing, 1 pending, 2 ready)
and either eight children or null. Clipbox mode keeps its flat list of
mesh block dictionaries.

### Spread work across frames

Loading, generation and meshing already use workers. Set
`threaded_update_enabled = true` to move demand and coverage planning to
one additional thread per LOD terrain. Only one plan can
be outstanding. The terrain keeps publishing meshes and handling edits on
the main thread. A change can appear one planning pass later. When edits
invalidate a plan, the terrain can recompute it on the main thread to keep
making progress. Turning the option off waits for the current plan to finish.

Use `set_mesh_upload_budget(n)` to limit nonempty worker mesh completions
per LOD terrain update. Zero is unlimited and remains the default. This
spreads uploads and collision builds across frames while preserving FIFO
order, with one exception: the terrain applies the mesh an edit asked for
ahead of what the stream brought, so it takes the first slots of the budget
and the others keep their order behind it. A smaller value can delay new
meshes and collisions. This setting does not cap the time of an individual
mesh or change explicit save and shutdown barriers.

A limit in meshes does not know what a mesh costs. Six an update made one
CPU wait out frames its workers had left empty.
`mesh_upload_time_budget_usec` limits an update by time instead: it publishes
the mesh events the workers finished while that many microseconds last, and
the rest in the updates after, the oldest first. The meshes edits asked for
go ahead of them, in their order, and the stream has what the budget leaves,
as with the budget in meshes. One of them takes the place of the older
meshes of its block that wait before it, which the scene drops when they
come after it, so that a stroke shows though the stream had reported its
block again; it passes nothing else of its block. One event always comes
whatever it costs, so the queue empties on
any machine. Data notifications pass through immediately. A topology change
waits for the preceding mesh uploads and exits so the parent remains active
until its replacements are ready. Zero is no limit. A flush of the saves
(`flush_pending_saves`) does not publish the waiting meshes either: it adds
what it got to the queue, and the updates publish it within the budget, each
mesh told of by `mesh_block_entered` as it comes. The time is the main
thread's, spent where a mesh becomes an `ArrayMesh`, a node and its collider.
The [Rivenfjord demo](demo.md) sets no limit in meshes and a time budget of
8000 µs. On one CPU shared by two cores at 60 frames a second, the arrival
of a viewer then calms in 217 ms and a teleport in 166 ms, with no frame over
18 ms; with six meshes an update they took 667–684 and 499–517 ms, and with no
limit 166–169 and 133–135 ms in frames of up to 36 ms. A stroke of the brush
in flight shows in two frames with any budget, the least there is: the mesh
of an edit is applied and published ahead of what the stream brought. Until
it was, a stroke took three with 8000 µs and five to six with six meshes.

Where the edits fill the budget, the stream waits. An update reports the
meshes of the edits made in it, and when what they cost to publish is as
much as the budget, no event of the stream fits behind them: the stream
then waits for as long as the edits keep coming, and no edit is made to wait
for the stream. Where the budget fits the meshes an update reports, each is
published in that update, and a stroke larger than the budget shows over as
many updates as it has batches of meshes, the oldest first, with nothing of
the stream between.
For a player with a large brush on a slow machine this means that the world
around stops coming in while they paint without a pause, and comes in at
once when they stop; what they paint shows first all along. The statistics
say when it happens: `stream_starved_updates` counts the updates that gave
the stream no event while one waited, and `longest_stream_starved_run` the
most that came in a row. Two settings move the balance: a larger
`mesh_upload_time_budget_usec` lets the stream through where the frame has
room for more than the meshes of the edits, and a smaller brush leaves it
that room.

### Fade between levels

`lod_fade_duration` sets the transition time in seconds, from 0 (off) to 1.
With a current `Camera3D`, blocks in front of it fade as they enter, leave
or change their transition mask. Colliders switch immediately. Standard
materials use Godot instance transparency where supported by the renderer.
A shader override must handle the `u_lod_fade` instance parameter itself.
Its X component runs from 0 to 1 and Y is 1 when appearing and 0 when
disappearing. The `u_transition_mask` bits select the faces in order
−X, +X, −Y, +Y, −Z, +Z.
