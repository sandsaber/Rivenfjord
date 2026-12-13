# Physics & collision

Choose how the game interacts with terrain. Mesh colliders participate in
Godot physics. Voxel queries read loaded data directly, so they can reflect
an [edit](editing.md) before the next mesh upload.

| Task | Use | Coordinates |
|---|---|---|
| Walk on smooth surfaces or drop rigid bodies | [Generated collision shapes](#generating-collision-shapes) | Godot physics world |
| Pick a voxel or aim a brush | [Tool raycast](#raycasting-against-terrain) | World ray, terrain-local cell IDs |
| Slide a box along block models | [VoxelBoxMover](#voxelboxmover) | World position and displacement |
| Route a walking agent through blocks | [VoxelAStarGrid3D](#voxelastargrid3d) | Terrain-local voxels |

For scattered trees and rocks, see [instance colliders](instancing.md#colliders).

## Generating collision shapes

Both terrains enable `generate_collisions` by default. A viewer requests
nearby bodies with `requires_collisions`, also enabled by default. A
viewer with both `requires_visuals` and `requires_collisions` disabled only
keeps data loaded.

Eligible blocks use a `StaticBody3D` under the block's `MeshInstance3D`
with a concave triangle shape. A [blocky model](meshers.md#blocky-models-and-types)
can exclude surfaces from mesh collisions. Fluid faces contribute none.

```gdscript
# A distant ridge visible to the camera.
var terrain := VoxelTerrain.new()
terrain.generate_collisions = false
terrain.generator = VoxelGeneratorWaves.new()
var viewer := VoxelViewer.new()
viewer.requires_collisions = false
terrain.add_child(viewer)
add_child(terrain)
```

- Changes to `collision_layer`, `collision_mask` and `collision_margin`
  reach existing colliders. `get_generate_collision()` reads the terrain flag.
- Turning collision off disables existing bodies. Reenabling it reactivates
  existing bodies. Blocks built without a shape may need another mesh update.
- On `VoxelLodTerrain`, `collision_lod_count = 0` includes all levels.
  Set it to `1` for LOD 0 only. `collision_update_delay` controls the delay
  between collider updates in milliseconds, clamped to 0–4000.

## Raycasting against terrain

Use `tool.raycast(origin, direction, max_distance, collision_mask)` on
either terrain. The default distance is 10 and the default mask is
`0xFFFFFFFF`. A miss returns `null`. Use finite values and a nonzero direction.

```gdscript
var terrain: VoxelTerrain = $Terrain
var tool := terrain.get_voxel_tool()
var origin := Vector3(8.5, 30.0, 8.5)
var direction := Vector3.DOWN
var hit := tool.raycast(origin, direction, 100.0)
if hit != null:
    var point := origin + direction.normalized() * hit.distance
    print("World point ", point, " with normal ", hit.normal)
    print("Hit cell ", hit.position, " from ", hit.previous_position)
```

`VoxelRaycastResult.position` and `previous_position` are integer voxel
coordinates in the terrain. Use the first to select a block and the second
to place a neighbor. The normal and distance are in world space.
`VoxelToolBuffer` uses buffer-local coordinates throughout.

- **Transvoxel** follows the signed distance field. On `VoxelToolLodTerrain`,
  `set_raycast_binary_search_iterations` refines the crossing (0–16 steps).
- **Blocky** tests each model's collision boxes. A half-height model can
  be hit halfway up a voxel. A model's `collision_mask` must share a bit
  with the ray mask.
- **Cubes** hits the first nonzero voxel in the mesher's color channel.

`VoxelTerrain.raycast` also accepts a numeric ray in terrain-local voxel
coordinates. This variant returns a `PackedFloat32Array`.

```gdscript
# raycast(origin_x, origin_y, origin_z, dir_x, dir_y, dir_z, max_distance)
var r: PackedFloat32Array = $Terrain.raycast(0.0, 200.0, 0.0, 0.0, -1.0, 0.0, 512.0)
if r.size() == 4 and r[3] > 0.0:
    print("The ground is at ", Vector3(r[0], r[1], r[2]))
```

It returns `[x, y, z, hit]` in the terrain's own space, `hit` being `1.0` on a
hit and `0.0` otherwise, and an empty array for invalid numeric
inputs. A zero direction or unavailable terrain gives a miss. The direction is normalised and `max_distance` is in
voxels.

`VoxelBlockRaycastResult` is a second container for scripts. It holds
`hit_x`, `hit_y`, `hit_z` and `voxel_id`, with `did_hit()` and
`get_hit_position()`. Voxel tools return `VoxelRaycastResult`.

## VoxelBoxMover

Keep one mover per character on blocky or cubes terrain. The mover tests
axis-aligned model collision boxes or full cubes for nonempty colored
voxels. For smooth terrain use generated bodies.

This script moves a `Node3D` with its origin at the character's feet.
Assign `terrain` in the inspector and set `velocity` from your controller.

```gdscript
extends Node3D

@export var terrain: VoxelTerrain
var mover := VoxelBoxMover.new()
var velocity := Vector3.ZERO
var bounds := AABB(Vector3(-0.4, 0, -0.4), Vector3(0.8, 1.8, 0.8))

func _ready() -> void:
    mover.set_step_climbing_enabled(true)

func _physics_process(delta: float) -> void:
    var motion := mover.get_motion(global_position, velocity * delta, bounds, terrain)
    global_position += motion
```

- `get_motion` resolves vertical motion first, then X and Z. It leaves
  a small separation to avoid penetration and returns zero on invalid input.
- `intersects(aabb, terrain)` tests a world-space box. Touching faces
  alone do not count as overlap.
- `set_collision_mask(mask)` selects models with at least one shared bit.
  All bits are set by default.
- Climbing starts disabled. `set_max_step_height(height)` sets the limit
  (default 0.5). `has_stepped_up()` reports whether the last move climbed.

## VoxelAStarGrid3D

Use a ready `VoxelTerrain` with loaded block data. The search treats
every nonzero `CHANNEL_TYPE` value as solid, regardless of the model's
collision boxes. Agents are one voxel wide and two tall. They can climb
one voxel and descend up to three.

For a flat block floor with the first air cell at Y = 0, try a short
route across the origin.

```gdscript
var grid := VoxelAStarGrid3D.new()
grid.set_terrain($Terrain)
grid.set_region(AABB(Vector3(-6, -1, -6), Vector3(13, 5, 13)))
var start := Vector3i(-3, 0, 0)
var goal := Vector3i(3, 0, 0)
var path := grid.find_path(start, goal)
print(path)
```

- The path begins after `start` and ends at `goal`. Both endpoints need
  headroom. A failed search or an endpoint outside the region returns
  an empty array.
- Keep the region small. The default is a 50³ box. `get_region()` returns
  the current bounds. `debug_get_visited_positions()` shows explored cells.
- For longer searches, connect `async_search_completed(path)` before
  calling `find_path_async(start, goal)`. Keep the grid alive until the signal.
  This spreads work over main-thread frames. Wait for `is_running_async()`
  to become false before starting another search.
