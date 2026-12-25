# Editing voxels

Pick the target before choosing a brush. `get_voxel_tool()` returns the
tool for a [standalone buffer](#voxeltoolbuffer), a `VoxelTerrain` or a
`VoxelLodTerrain`. For a shape that should move with a node, use an
[SDF modifier](#sdf-modifier-nodes) under `VoxelLodTerrain`.

## Choose the edit target

| Goal | Use |
| --- | --- |
| [Cut a shoreline](demo.md#carve-a-passage-through-the-island) | The terrain tool on loaded signed distances. |
| [Open a cabin wall](demo.md#open-a-wall) | The object’s local colour grid and paired mesh and collider. |
| [Release part of a tower](shattered-coast.md#watch-a-structure-lose-support) | A [fracture actor](fracture.md) with its own anchors and fragment ownership. |
| [Connect two water regions](demos/rift.md) | A [cavity edit](mine.md#custom-cavities) in the water model. |

## Editing the live terrain

Start with a smooth [terrain and viewer](terrain_setup.md). Call this
function after the terrain is ready. It returns `false` if the required
blocks have yet to load. Retry on a later frame while the viewer is nearby.

```gdscript
func carve(terrain: VoxelTerrain, world_point: Vector3) -> bool:
    var tool := terrain.get_voxel_tool()
    if tool == null:
        return false
    var center := terrain.to_local(world_point)
    var radius := 4.0
    var extent := Vector3.ONE * (radius + 2.0)
    var low := (center - extent).floor()
    var high := (center + extent).ceil()
    if not tool.is_area_editable(AABB(low, high - low)):
        return false
    tool.channel = VoxelBuffer.CHANNEL_SDF
    tool.mode = VoxelToolTerrain.MODE_REMOVE
    tool.do_sphere(center, radius)
    return true
```

Brush coordinates are local to the terrain. Use a world-space point from
a physics query or the camera ray at the [tool hit distance](physics_collision.md#raycasting-against-terrain).
A sphere needs two extra voxels on every side for blending. For a single
sample on `VoxelTerrain`, use `set_voxel_sdf(x, y, z, value)` and
`get_voxel_sdf(x, y, z)`. Negative values are solid and positive values are
air. The setter returns `false` if the core or block is unavailable.

Edits trigger remeshing. Visible meshes and [collision shapes](physics_collision.md)
can update later. Use a [save tracker](streams.md#saving-edits) when the
edit must survive a restart.

## What a tool is

Each tool keeps its own channel, blend mode and brush settings. Set the
channel explicitly before painting. For block models, set `value` to a
valid [library index](meshers.md#blocky-models-and-types).

| Property | Default | Notes |
|---|---|---|
| `channel` | `0` | The active channel. Use `VoxelBuffer.CHANNEL_TYPE` (0) or `CHANNEL_SDF` (1) for terrain edits. |
| `mode` | `0` | Select `MODE_ADD` (0), `MODE_REMOVE` (1), `MODE_SET` (2) or `MODE_TEXTURE_PAINT` (3). |
| `value` / `eraser_value` | `0` | Values written by add/set and remove on non-SDF channels. |
| `sdf_scale` / `sdf_strength` | `1.0` | Scale the brush distance and control how much it affects the existing field. |

| Method | Notes |
|---|---|
| `do_sphere(center, radius)` / `do_box(begin, end)` / `do_point(pos)` | Paint a sphere, an inclusive box or a single voxel. |
| `do_path(points, radii)` | Paint a tube along a polyline. Supply one radius per point. |
| `grow_sphere(sphere_center, sphere_radius, strength)` / `smooth_sphere(sphere_center, sphere_radius, blur_radius)` | Grow the surface or blur the SDF across block boundaries. |
| `do_mesh(mesh_sdf, transform, isolevel = 0.0)` | Paints a mesh baked with `VoxelMeshSDF` (see below). |
| `paste(dst_pos, src_buffer, channels_mask)` / `paste_masked(...)` / `copy(src_pos, dst_buffer, channels_mask, with_metadata)` | Move blocks of voxels between buffers and the target. |
| `get_voxel(pos)` / `get_voxel_f(pos)` / `set_voxel(pos, v)` / `set_voxel_f(pos, value)` | Single voxels on the tool's channel. |
| `set_voxel_metadata(pos, value)` / `get_voxel_metadata(pos)` / `for_each_voxel_metadata_in_area(voxel_area, callback)` | Read or write metadata. Use `null` to clear it. |
| `is_area_editable(box)` | Whether the required area is available for editing. |
| `raycast(origin, direction, max_distance, collision_mask)` | A `VoxelRaycastResult` — see [physics & collision](physics_collision.md). |

## VoxelToolBuffer

Use a buffer to prepare shapes or test a brush without a scene. Buffer
tools clip edits at the edges. Transfer the result to loaded terrain with
`paste`.

```gdscript
var buffer := VoxelBuffer.new()
buffer.create(32, 32, 32)
var tool := buffer.get_voxel_tool()
tool.channel = VoxelBuffer.CHANNEL_SDF
tool.do_sphere(Vector3(16, 16, 16), 8.0)        # Add a solid sphere
tool.mode = tool.MODE_REMOVE
tool.do_sphere(Vector3(16, 20, 16), 4.0)        # take part of it away
tool.mode = tool.MODE_ADD
tool.do_box(Vector3i(0, 0, 0), Vector3i(31, 2, 31))   # a slab
print(tool.get_voxel_f(Vector3i(16, 16, 16)))
```

## Cut and repair a coloured object

For an object built from a palette, call the Rivenfjord method
`VoxelBuffer.edit_color_sphere(center, radius, color, padding = 0)`.
The brush works directly on `CHANNEL_COLOR`. Zero removes solid cells.
A palette index from 1 through 255 fills only empty cells, preserving
existing colours. The result is a `PackedVector3Array` of changed cell
coordinates in Z-X-Y order. Repeating the same edit returns an empty array.

```gdscript
var wall := VoxelBuffer.new()
wall.create(18, 18, 6)
var center := Vector3(8, 8, 2)
wall.edit_color_sphere(center, 20.0, 3, 1)
var opening := wall.edit_color_sphere(center, 3.5, 0, 1)
for cell in opening:
    print(Vector3i(cell))
```

Here the one-cell border stays empty for the cubes mesher. Both the
centre and the returned positions are relative to the **interior**.
Add `Vector3i.ONE` to a returned position to address this padded buffer.
Distances are in cells and measured to cell centres. The brush clips to
the interior before checking the script limit of 2,097,152 candidate
cells. Invalid arguments report a Godot error and leave the buffer intact.

In the [cabin example](demo.md#open-a-wall), one brush call supplies the
positions to record in the save. The game rebuilds nearby mesh sections
and their collision shapes. A standalone buffer owns only voxel data.

## VoxelToolTerrain and VoxelToolLodTerrain

A live terrain batches writes by data block. In streaming mode, every block
in the brush bounds must be loaded. A `VoxelLodTerrain` also needs the
parent blocks that receive downscaled edits. Check `is_area_editable` on
the full area, including padding. A terrain rejects a brush outside its
editable area. For editing a world away from the viewer, see
[sparse full-load mode](streams.md#sparse-full-load-mode).

Without a stream, edits survive paging out and back in while the terrain
lives.

| Method | Notes |
|---|---|
| `do_hemisphere(center, radius, flat_direction, smoothness = 0.0)` | A sphere cut by the plane through `center` normal to `flat_direction`. |
| `set_voxel_metadata(position, value)` / `get_voxel_metadata(position)` | Examples include int, float, String and PackedByteArray. Use `null` to clear. |
| `for_each_voxel_metadata_in_area(aabb, callback)` | Visit metadata in a `[min, max)` box (inverted boxes are empty). |
| `run_blocky_random_tick(aabb, count, callback, batch, tags_mask)` | Tick random-tickable blocky voxels matching `tags_mask` within a scan budget. |

Smoothing also reads a `blur_radius` border. Load the whole area first.
The source snapshot can contain at most 16,777,216 voxels. Only voxels
inside the brush sphere change. Remeshing follows the changed voxels at
each level. Repeating an edit that leaves values unchanged queues no meshes.

<a id="brushes-that-do-not-stall-do_sphere_async-and-do_graph"></a>

## Large spheres and graph brushes

`VoxelToolLodTerrain` offers two additional operations.

- `do_sphere_async(center, radius)` applies an initial portion immediately.
  Later updates process rows of up to eight blocks within a time budget.
  Each portion reads the values present when it runs. The whole area must
  be editable before the operation starts.
- `do_graph(graph, transform, area_size)` runs a graph as a brush. Its
  `InputSdf` node receives the current distance at each voxel. The tool
  blends `OutputSdf` with that distance using `sdf_strength`. Use `Min` for
  union. The transform places, rotates and scales the area in local voxels.

With a ready `lod_terrain` and loaded blocks around the origin, this graph
adds a sphere eight voxels wide.

```gdscript
var graph := VoxelGeneratorGraph.new()
var sdf := graph.add_node("InputSdf", -1, -1, -1, -1, 0.0)
var x := graph.add_node("InputX", -1, -1, -1, -1, 0.0)
var y := graph.add_node("InputY", -1, -1, -1, -1, 0.0)
var z := graph.add_node("InputZ", -1, -1, -1, -1, 0.0)
var one := graph.add_node("Constant", -1, -1, -1, -1, 1.0)
var sphere := graph.add_node("SdfSphere", x, y, z, one, 0.0)
var union := graph.add_node("Min", sdf, sphere, -1, -1, 0.0)
graph.add_node("OutputSdf", union, -1, -1, -1, 0.0)

var tool := lod_terrain.get_voxel_tool()
tool.channel = VoxelBuffer.CHANNEL_SDF
var placement := Transform3D(Basis.IDENTITY.scaled(Vector3.ONE * 4.0), Vector3.ZERO)
tool.do_graph(graph, placement, Vector3.ONE * 2.0)
```

You can also build a brush through [`get_main_function()`](generators.md#voxelgeneratorgraph).
A standalone generator reads zero from `InputSdf`.

<a id="floating-chunks-separate_floating_chunks"></a>

## Floating chunks

`VoxelToolLodTerrain.separate_floating_chunks` turns detached groups of
solid voxels into `RigidBody3D` children of the supplied parent.

```gdscript
var tool := lod_terrain.get_voxel_tool()
var box := AABB(Vector3(-6, -6, -6), Vector3(12, 12, 12))
var bodies := tool.separate_floating_chunks(box, self)
```

Choose a loaded box in terrain-local coordinates. A group touching the
border stays attached because it could connect to terrain outside the box.
Each extracted island receives a mesh, the terrain material and a convex
collision shape. Bodies stay frozen for 0.2 seconds while terrain colliders
update.

The operation reads and edits SDF regardless of `channel` and rejects
boxes larger than 64³ voxels. A rejected box or a box without detached
groups returns an empty array.

When the terrain's material is a `ShaderMaterial` whose shader declares
`u_block_local_transform`, each chunk gets its own copy of it, with the
parameter set to the position of the chunk in the terrain.

## SDF modifier nodes

Add a modifier as a child of a smooth `VoxelLodTerrain`. It adds or removes
a shape during generation. Changing or moving it regenerates affected
procedural blocks at every level. Edited blocks and blocks loaded from a
stream keep their contents. Large updates span multiple frames.
`VoxelTerrain` ignores modifier nodes.

**`VoxelModifierSphere`** centers the sphere on the node.

| Member | Kind | Notes |
|---|---|---|
| `radius` | property | Sphere radius in voxels. Default `10.0`. Negative and non-finite values are refused. |
| `operation` | property | `OPERATION_ADD` (0) = union, `OPERATION_REMOVE` (1) = subtract. |
| `smoothness` | property | Use `0` for a hard edge. |
| `apply_to_buffer(buffer, origin_x, origin_y, origin_z)` | method | Blend the sphere into the SDF channel at the supplied buffer origin. Returns the number of voxels changed, or `-1` when `buffer` is not a `VoxelBuffer`. |

**`VoxelModifierMesh`** — a mesh baked with `VoxelMeshSDF` (see below), placed
by the node's transform, including scale.

| Member | Kind | Notes |
|---|---|---|
| `mesh_sdf` | property | The baked `VoxelMeshSDF`. The terrain only changes inside its bake area. |
| `isolevel` | property | Positive offsets thicken the shape. Negative offsets thin it. Default `0.0`. |
| `operation`, `smoothness` | properties | Same as the sphere. |
| `apply_to_buffer(...)` | method | Returns `-1` for an unbaked resource. |

A resource assigned before it is baked is picked up once its bake exists.

Both nodes expose `operation` and `smoothness` directly. Use their concrete
types in GDScript.

```gdscript
var terrain := VoxelLodTerrain.new()

# A hole in the ground, carved where the node stands.
var hole := VoxelModifierSphere.new()
hole.radius = 8.0
hole.operation = VoxelModifierSphere.OPERATION_REMOVE
terrain.generator = VoxelGeneratorFlat.new()
terrain.add_child(hole)
terrain.add_child(VoxelViewer.new())
add_child(terrain)
```

```gdscript
# Apply the same shape to a standalone buffer.
var buffer := VoxelBuffer.new()
buffer.create(32, 16, 32)
buffer.set_channel_depth(VoxelBuffer.CHANNEL_SDF, VoxelBuffer.DEPTH_32_BIT)

var sphere := VoxelModifierSphere.new()
sphere.radius = 8.0
sphere.position = Vector3(16, 8, 16)
print(sphere.apply_to_buffer(buffer, 0.0, 0.0, 0.0))
sphere.free()
```

## Baking a mesh into an SDF

Assign a closed `Mesh` to `VoxelMeshSDF.mesh`. Call `bake()` synchronously
or `bake_async(get_tree())` to bake on a worker and receive the `baked`
signal. Check `is_baking()` and `is_baked()` for progress, `get_aabb()` for
the bake bounds and `get_voxel_buffer()` for the resulting SDF.

| Member | Default | Notes |
|---|---|---|
| `mesh` | | The mesh to bake. Only its first surface is used. Clearing it keeps the baked result. |
| `cell_count` | `64` | Resolution along the longest axis. Clamped to 2..256. |
| `margin_ratio` | `0.25` | Extra space around the mesh, as a ratio of each axis extent. Clamped to 0..1. |
| `bake_mode` | `BAKE_MODE_ACCURATE_PARTITIONED` | One of `BAKE_MODE_ACCURATE_NAIVE`, `BAKE_MODE_ACCURATE_PARTITIONED`, `BAKE_MODE_APPROX_INTERP`, `BAKE_MODE_APPROX_FLOODFILL`. |
| `partition_subdiv` | `32` | Partitions across the bake area, for the partitioned and floodfill modes. Clamped to 2..255. |
| `boundary_sign_fix_enabled` | `true` | Assumes the border of the bake area is outside, and keeps wrong inside signs from leaking out. |

`debug_check_sdf(mesh)` returns up to two cells whose distance disagrees with
the mesh, as a flat array of positions and triangles, or an empty array.

Use `do_mesh(mesh_sdf, transform, isolevel)` to apply the baked brush in
the current mode. This example starts with an empty buffer. You can also
assign the same resource to `VoxelModifierMesh`.

```gdscript
var mesh_sdf := VoxelMeshSDF.new()
var box := BoxMesh.new()
box.size = Vector3.ONE * 8.0
mesh_sdf.mesh = box
mesh_sdf.cell_count = 32
mesh_sdf.bake()
assert(mesh_sdf.is_baked())

var buffer := VoxelBuffer.new()
buffer.create(32, 32, 32)
var tool := buffer.get_voxel_tool()
tool.channel = VoxelBuffer.CHANNEL_SDF
tool.do_mesh(mesh_sdf, Transform3D(Basis.IDENTITY, Vector3(16, 16, 16)))
assert(tool.get_voxel_f(Vector3i(16, 16, 16)) < 0.0)
```
