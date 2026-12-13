# Terrain quickstart

This page shows how to get visible voxel terrain into a scene using the two
core nodes of the Rust port:

- **`VoxelTerrain`** — a `Node3D` that pages in voxel data, meshes it and
  uploads the meshes as child `MeshInstance3D` nodes.
- **`VoxelViewer`** — a `Node3D` that marks a position the terrain streams
  blocks around.

Use `VoxelTerrain` for a fixed grid and `VoxelLodTerrain` for a terrain with
1 to 23 levels of detail. Set `lod_count` before adding the node to the tree.
`VoxelNode` is abstract. Scripts that previously created a `VoxelNode`
should create a concrete terrain. Because gdext registers both terrains
directly under `Node3D`, type a shared reference as `Node3D` or use the
specific terrain type.

Both are `tool` classes. A viewer streams in the editor only with
`enabled_in_editor` on, which is off by default, as upstream's is.

!!! note "Status: partially implemented"
    What works today:

    - Paging around `VoxelViewer` children, with one level of detail.
      `VoxelLodTerrain` pages with several.
    - Generators: `VoxelGeneratorWaves`, `VoxelGeneratorFlat`,
      `VoxelGeneratorNoise`, `VoxelGeneratorHeightmap`, `VoxelGeneratorImage`,
      `VoxelGeneratorGraph`, and one written in GDScript with
      `VoxelGeneratorScript` (only in a build with the `script-callbacks`
      feature; see [generators](generators.md)).
    - Mesher selection via the `mesher` property: transvoxel (default),
      cubes, blocky (see [meshers](meshers.md)).
    - Streams: `VoxelStreamMemory`, `VoxelStreamRegionFiles`, and one written
      in GDScript with `VoxelStreamScript` (the same feature; see
      [streams](streams.md)).
    - Per-block trimesh collision, voxel SDF editing, SDF raycasts
      (see [physics & collision](physics_collision.md)).

    To know:

    - `VoxelTerrain` has one level of detail: `set_lod_count` accepts `1` only.
    - The bounds are infinite by default, as upstream's are. `bounds` limits
      the terrain to a box, in voxels.
    - Only **direct children** of `VoxelTerrain` are picked up as viewers.
    - Nothing loads while there is no viewer. A viewer added later starts
      the streaming, and the blocks go when it leaves.
    - The terrain streams: an edit needs blocks the terrain has loaded.
      `get_voxel_tool().is_area_editable(box)` tells whether one will go
      through.

## Minimal setup in GDScript

The terrain builds its paging core in `_ready()`, so the generator, stream and
LOD count must be assigned **before the node enters the tree**:

```gdscript
extends Node3D

func _ready() -> void:
    var terrain := VoxelTerrain.new()
    terrain.name = "Terrain"

    var generator := VoxelGeneratorHeightmap.new()
    var noise := ZN_FastNoiseLite.new()
    noise.seed = 1234
    noise.frequency = 0.01
    generator.noise = noise            # the noise resource owns its settings
    generator.height_range = 80.0
    terrain.set_generator(generator)

    var viewer := VoxelViewer.new()
    viewer.view_distance = 128          # voxels, and the default
    viewer.position = Vector3(0, 100, 0)
    terrain.add_child(viewer)           # must be a direct child

    add_child(terrain)
```

If no generator is assigned, the terrain defaults to a waves generator
(pattern size 128, height range 60). If no stream is assigned, the terrain is
generated on the fly: edits are kept in memory for as long as the terrain
lives, and reach no file.

## VoxelTerrain API

| Member | Kind | Notes |
|---|---|---|
| `stream` | exported property | `VoxelStreamMemory`, `VoxelStreamRegionFiles` or `VoxelStreamScript` (only in a build with the `script-callbacks` feature); also settable via `set_stream()` / `get_stream()`. Any other resource is rejected with an error. |
| `set_generator(res)` / `get_generator()` | method | Generator resource; assign before `_ready`. |
| `set_lod_count(n)` / `get_lod_count()` | method | Always `1`. `VoxelTerrain` has one level of detail; `VoxelLodTerrain` has several. |
| `set_material_override(mat)` / `get_material_override()` | method | Material applied to every mesh block. |
| `set_generate_collision(b)` / `get_generate_collision()` | method | Enables per-block trimesh collision (see [physics](physics_collision.md)). |
| `set_voxel_sdf(x, y, z, value)` / `get_voxel_sdf(x, y, z)` | method | Read/write single SDF voxels. A write returns `false` and does nothing unless the block is loaded; one that goes through re-meshes the block (see [editing](editing.md)). |
| `get_voxel_tool()` | method | A `VoxelToolTerrain` for brushes, paste, smooth, rays and metadata. |
| `raycast(ox, oy, oz, dx, dy, dz, max_distance)` | method | This port's own: returns `[x, y, z, hit]`. |
| `save_modified_blocks()` | method | Queue current edits and return a [save tracker](streams.md#saving-edits). |
| `flush_pending_saves()` | method | Wait for pending saves. Returns false on failure. |
| `get_mesh_block_count()` | method | Number of uploaded mesh blocks. |
| `bounds` / `set_bounds(aabb)` / `get_bounds()` | property, methods | The box the terrain loads in, an `AABB` in voxels. Infinite by default. |
| `get_statistics()` | method | A dictionary (`blocks_loaded`, `blocks_unloaded`, `meshes_built`, `meshes_dropped`, `updated_blocks`...), empty before `_ready`. |
| `get_version()` | method | voxel-core version string. |

## Mesh and storage grids

Both terrain nodes store data in 16³ blocks. Set `mesh_block_size` to
`16` (default) or `32`. You can change it while the terrain is running.
A 32³ mesh spans eight storage blocks. A larger mesh can reduce the number
of draw calls on wide surfaces, but a small edit can require rebuilding more
geometry. For frequent brush edits, start with 16 and measure in your scene.

A rendered block becomes a child `MeshInstance3D` named `mesh_lod0_X_Y_Z`
at its origin. At LOD0, voxel (-24, 7, 24) belongs to data block (-2, 0, 1)
and, with size 32, mesh block (-1, 0, 0). At each coarser LOD, double both
strides. Align the bounds of a variable-LOD terrain to the coarsest mesh
stride. Invalid bounds stop initialization to keep the terrain inside the
specified volume. Fixed terrain rounds the storage area outward to whole
meshes so larger blocks still cover the same ground as the default grid.
A live change keeps the storage keys, dirty voxels and stream format.
The old mesh nodes and colliders retire immediately. Replacements load on
subsequent updates. Pause interactions that require ground contact until
the corresponding colliders are active. An invalid size for the current
bounds or a failed instance save prevents the change.

## VoxelViewer API

| Member | Kind | Notes |
|---|---|---|
| `view_distance` | property | View radius in voxels, within the terrain's `max_view_distance`. Default `128`, as upstream. |
| `view_distance_vertical_ratio` | property | Vertical reach as a fraction of `view_distance`. Default `1.0`. |
| `requires_visuals` / `requires_collisions` | property | What the viewer asks for around it: meshes, colliders. Both `true` by default. A viewer with both off only keeps the data of its box loaded. |
| `network_peer_id` | property | The network peer the viewer stands for, `0` for none. For a server that keeps a viewer per player. |
| `requires_data_block_notifications` | property | Off by default. On, the terrain reports each data block entering the viewer's reach, for a server that sends them (see [multiplayer](multiplayer.md)). |
| `enabled_in_editor` | property | Off by default: a viewer streams in the editor only with it on. |

Add the viewer directly to the terrain. To follow a player elsewhere in
the scene, update the viewer's global position from the player script.

```gdscript
@export var terrain: Node3D
var viewer := VoxelViewer.new()

func _ready() -> void:
    viewer.view_distance = 160
    terrain.add_child(viewer)
    viewer.global_position = global_position

func _process(_delta: float) -> void:
    viewer.global_position = global_position

func _exit_tree() -> void:
    if is_instance_valid(viewer):
        viewer.queue_free()
```

## Diagnostics

```gdscript
func _process(_delta: float) -> void:
    var stats = $Terrain.get_statistics()
    if not stats.is_empty():
        print("blocks: %d loaded, meshes: %d built, visible: %d" % [
            stats.blocks_loaded, stats.meshes_built,
            $Terrain.get_mesh_block_count()])
```


## Variable LOD updates

`VoxelLodTerrain` uses multi-viewer clipboxes by default. To switch to the
single-viewer system, set
`streaming_system = VoxelLodTerrain.STREAMING_SYSTEM_LEGACY_OCTREE`.
Only the last active viewer participates. Moving or removing that viewer
recomputes the forest. With no viewer the forest unloads. The subdivision
test uses `lod_distance` at each level. The root cube uses the terrain's
`view_distance`, capped at 192 voxels by the core. The legacy planner rejects
a request that exceeds 32,768 nodes or 65,536 data blocks, estimated from
the per-level bounding boxes including meshing neighbors. Reduce the distances
if the terrain reports `OctreeDemandTooLarge`.

`debug_get_octrees_detailed()` returns alternating root positions and nodes
in legacy mode. Each node contains a state (0 missing, 1 pending, 2 ready)
and either eight children or null. Clipbox mode keeps its flat list of
mesh block dictionaries.

Loading, generation and meshing already use workers. Set
`threaded_update_enabled = true` to move demand and coverage planning to
one additional thread per LOD terrain. Only one plan can
be outstanding. The terrain keeps publishing meshes and handling edits on
the main thread. A change can appear one planning pass later. When edits
invalidate a plan, the terrain can recompute it on the main thread to keep
making progress. Turning the option off waits for the current plan to finish.

Use `set_mesh_upload_budget(n)` to limit nonempty worker mesh completions
per LOD terrain update. Zero is unlimited and remains the default. The
Rivenfjord demo uses six. This spreads uploads and collision builds across
frames while preserving FIFO order. A smaller value can delay new meshes
and collisions. This setting does not cap the time of an individual mesh
or change explicit save and shutdown barriers.

`lod_fade_duration` sets the transition time in seconds, from 0 (off) to 1.
With a current `Camera3D`, blocks in front of it fade as they enter, leave
or change their transition mask. Colliders switch immediately. Standard
materials use Godot instance transparency where supported by the renderer.
A shader override must handle the `u_lod_fade` instance parameter itself.
Its X component runs from 0 to 1 and Y is 1 when appearing and 0 when
disappearing. The `u_transition_mask` bits select the faces in order
−X, +X, −Y, +Y, −Z, +Z.
