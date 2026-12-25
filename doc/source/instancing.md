# Instancing

Use `VoxelInstancer` to scatter objects over a [terrain](terrain_setup.md).
It follows the finest mesh blocks of its parent `VoxelTerrain` or
`VoxelLodTerrain` and updates surface points after [edits](editing.md).

| Need | Library item | Cost |
|---|---|---|
| Many trees, stones or grass clumps | [MultiMesh item](#voxelinstancelibrarymultimeshitem) | One `MultiMeshInstance3D` per item per block, plus optional [colliders](#colliders). |
| Scripts and independent node state | [Scene item](#voxelinstancelibrarysceneitem) | A new scene tree per instance. |
| Check placement before importing art | [Basic item](#voxelinstancelibraryitem) | Boxes batched in a MultiMesh. |

For persistent objects, decide who owns removal. The
[fjord demo](demo.md#saves-and-repeatable-checks) records vegetation
changes in its world metadata. Games using an instance library can
keep [persistent layers](#persistence) in a shared memory stream.
A region file on its own stores voxel blocks only.

## Scatter your first item

This example uses only built-in resources. Add it to the `_ready()` method
of a `Node3D`. The viewer loads the floor and the instancer scatters small
stones. The scene still needs a camera and lighting to display them.

```gdscript
var terrain := VoxelTerrain.new()
terrain.generator = VoxelGeneratorFlat.new()
var viewer := VoxelViewer.new()
viewer.view_distance = 32
terrain.add_child(viewer)

var stone := VoxelInstanceLibraryMultiMeshItem.new()
var mesh := SphereMesh.new()
mesh.radius = 0.3
mesh.height = 0.4
stone.mesh = mesh
stone.density = 0.1
var library := VoxelInstanceLibrary.new()
library.add_item(1, stone)

var instancer := VoxelInstancer.new()
instancer.library = library
instancer.set_seed(731)
terrain.add_child(instancer)
add_child(terrain)
```

After paging, inspect `get_streamed_block_count()` and
`debug_get_instance_counts()`. If no blocks arrive, check the parent and
viewer. If blocks arrive empty, check `density`, `lod_index` and the
[surface channel](#surface-points).

## Persistence

Assign a [`VoxelStreamMemory`](streams.md#voxelstreammemory) to the terrain and enable `persistent` on the
library item. Edited LOD0 layers survive unloading and recreation while
the same stream resource lives. Keep library IDs stable across loads.
An empty saved layer suppresses respawn. Saved layers use the same 16³ data
blocks for either mesh size. You can reopen them with a different mesh
size. Region files and script streams store voxel data only.

For scene items, the stream records the local position, rotation and uniform
scale of the scene root, including changes made by scripts. The instance
remains in its original block for streaming. A skewed or nonuniform transform
produces a warning and leaves the previous saved transform intact. Removing
the root or its component, or reparenting the root, removes the instance
from the layer.

## VoxelInstancer

Configure this `Node3D` with a library or use `add_item` directly when
no library is assigned.

| Member | Kind | Notes |
|---|---|---|
| `library` | property | The `VoxelInstanceLibrary` the items come from. With none, the items are those `add_item` made. A change in the library or in one of its items is picked up by the next update. |
| `up_mode` | property | Choose `UP_MODE_POSITIVE_Y` (default) towards +Y, as on a plane, or `UP_MODE_SPHERE` away from the origin, as on a planet. It turns the instances that do not snap to the normal of their surface. See [where up is](#where-up-is). |
| `density_multiplier` | property | Multiplier of every item's density. Default `1.0`. A change scatters again. |
| `mesh_lod_update_budget_microseconds` | property | How long one update of the mesh levels may take. Default `500`. |
| `collision_update_budget_microseconds` | property | How long one update of the colliders limited to a distance may take. Default `500`. |
| `fading_enabled`, `fading_duration` | property | Whether a MultiMesh fades in when its block loads and out when it unloads, and how long a fade takes. Default `false` and `0.3` seconds, from `0` to `5`. See [fading](#fading). |
| `add_item(name, density, min_scale, max_scale)` | method | Makes an item of the node itself and returns its index. Refused, with an error, while the node has a library. |
| `get_item_count()` | method | Number of items. |
| `set_seed(seed)` | method | Seed of the scatter. A change scatters again. |
| `set_item_mesh(index, mesh)` | method | Assign a mesh to an item made with `add_item`. Clears its scene. |
| `set_item_scene(index, scene)` | method | Assign a `PackedScene` to an item made with `add_item`. Its root must be a `Node3D`. Clears its mesh. |
| `get_item_scene(index)` | method | The scene of an item, or `null`. |
| `scatter_from_buffer(buffer)` | method | Scatters every item over the surface of a `VoxelBuffer` and replaces the node's children with the result. Returns the instance count. |
| `scatter_test(count)` | method | Scatters item 0 over `count` dummy points. |
| `sync_stream()` | method | Brings the instance blocks in step with the parent terrain's mesh blocks. Also runs from `_process`. |
| `get_streamed_block_count()` | method | Number of instance blocks the node holds. |
| `get_streamed_instance_count()` | method | Instances over all the blocks. |
| `debug_get_block_count()` | method | Same as `get_streamed_block_count`. |
| `debug_get_instance_counts()` | method | `{item id: count}` over the blocks. The id is the item's index, or its id in the library. |
| `debug_get_block_infos(world_position, item_id)` | method | Read `lod_index`, `aabb`, `grid_position` and `allocated` at a world position. Loaded blocks also report `mesh_lod`, instance transforms in `instances`, `bodies` and `scenes`. |
| `remove_instances_in_sphere(center, radius)` | method | Removes every instance whose origin is in the sphere. `center` is in the node's own coordinates. |
| `debug_set_draw_enabled(enabled)` | method | Toggle a `MeshInstance3D` child that draws lines through terrain. Off by default. |
| `debug_is_draw_enabled()` | method | Whether the debug draw shows. |
| `debug_set_draw_flag(flag, enabled)` | method | `DEBUG_DRAW_ALL_BLOCKS` draws a box around every block the node holds, orange-red when it holds no instance. `DEBUG_DRAW_EDITED_BLOCKS` draws a box around each block an edit built again (green) and each block holding a removal nothing saved (yellow). An unknown flag is refused with an error. |
| `debug_get_draw_flag(flag)` | method | Whether a draw flag is set. |
| `debug_dump_as_scene(fpath)` | method | Save the MultiMesh blocks under a root named `VoxelInstancerRoot`, one child per MultiMesh item with a `MultiMeshInstance3D` per block, with the item's mesh, look and instances. Scene items are left out. |

### Surface points

`VoxelMesherBlocky` supplies exposed top faces with +Y normals. A point
belongs to the block holding the solid voxel. The scan checks the bottom
row of the next block above to handle a surface on a block boundary.

Other meshers use vertical SDF zero crossings. The scan includes the last
row of the block below, interpolates the crossing and uses the field slope
for the normal. A color-only `VoxelMesherCubes` world therefore needs SDF
data for this scan. Vertical walls do not produce points in either mode.

The seed and point position determine selection, scale and yaw. A nearby
edit leaves the random choices at unchanged points stable.

### Mesh levels of detail

A MultiMesh item can supply up to four meshes. Distances are fractions of
the finest terrain view distance. The default thresholds are 0.2, 0.35,
0.6 and 1.0. A small overlap prevents flicker near a threshold.
Enable `hide_beyond_max_lod` to hide blocks beyond the last mesh.

Set `material_override`, `render_layer`, `cast_shadow` and `gi_mode` on the
item. To extract meshes from a template, assign `scene` or call
`setup_from_template` with a node. Name mesh parts with `LOD` followed
by the level. An unmarked part supplies the finest mesh. The last part
supplies the rendering settings.

### Where up is

With `snap_to_normal` enabled, each instance follows the surface normal.
Disable it for upright trees. `UP_MODE_POSITIVE_Y` uses +Y, while
`UP_MODE_SPHERE` points away from the terrain origin. Changing `up_mode`
rescatters instances and preserves removals. The up mode controls orientation.
It does not add slope or elevation filters.

### Colliders

Set `collision_shapes` to alternating `Shape3D` and `Transform3D` entries.
Each instance receives a frozen `VoxelInstancerRigidBody` with a
`CollisionShape3D` child per shape. It uses the item's `collision_layer`,
`collision_mask` and collider groups. A template with a physics body root
can supply these settings, its shapes and persistent groups in one step.

Control the active range with `collision_distance`.

| Value | Colliders |
|---|---|
| Negative | At every distance, made when the block loads. |
| `0` | None. |
| Positive | While the box of the instance's block is within that distance of a viewer, in the node's coordinates. A block keeps them until it is 5% further out, so one at the threshold does not flip them. |

For a dense forest, keep collisions near the player and draw trees further
out. The instancer updates distance-limited [physics bodies](physics_collision.md)
over multiple frames using `collision_update_budget_microseconds`.

Freeing a body removes its instance and triggers the item's
`removal_behavior`. `queue_free()` acts at frame end.
`queue_free_and_notify_instancer()` notifies the instancer immediately.

### Fading

Enable `fading_enabled` and give the material an `instance uniform vec2
u_lod_fade`. Its X component advances from zero to one over
`fading_duration`. Y equals one for arrival and zero for departure. Use
`u_lod_fade.y > 0.5 ? u_lod_fade.x : 1.0 - u_lod_fade.x` as the visible
fraction in the shader. The old block stays in the tree until its fade
finishes. Rescattering after an edit skips the fade.

### Removed instances

An edit can remove the ground beneath an instance. You can also call
`remove_instances_in_sphere` explicitly. Set `removal_behavior` on the
MultiMesh item to choose the effect.

| Value | What happens |
|---|---|
| `REMOVAL_BEHAVIOR_NONE` | The instance goes, nothing else. |
| `REMOVAL_BEHAVIOR_INSTANTIATE` | `removal_scene` is instantiated in its place, as a child of the instancer. |
| `REMOVAL_BEHAVIOR_CALLBACK` | The item's `_on_instance_removed(instancer, transform)` is called. A script on the item overrides it. |

The game owns any scenes created on removal. Paging a block out skips
removal effects. A deliberate removal persists while the block stays
loaded. To keep it across reloads, enable [persistence](#persistence).

An instance can stay supported even if the surface point moves. For SDF
terrain, `floating_sdf_offset_along_normal` (default `-0.1`) sets the
sampling offset along the instance's up axis. `floating_sdf_threshold`
(default `0`) determines when the sampled point counts as air.

## VoxelInstanceLibrary

A `Resource` that holds the items, by id. It survives scene save/reload.

| Member | Kind | Notes |
|---|---|---|
| `add_item(id, item)` | method | Puts an item at `id`, from 0 to `MAX_ID`. The item must be a `VoxelInstanceLibraryItem`, `VoxelInstanceLibraryMultiMeshItem` or `VoxelInstanceLibrarySceneItem`. |
| `add_named_item(name, density, min_scale, max_scale, snap_to_normal)` | method | Makes an item at the lowest free id and returns the id. |
| `remove_item(id)` | method | Takes the item at `id` out. |
| `get_item(id)` | method | The item at `id`, or `null`. |
| `find_item_by_name(name)` | method | The id of the first item with that name, in id order, or `-1`. |
| `get_all_item_ids()` | method | Every id in use, from the lowest. |
| `get_item_count()` | method | Number of items. |
| `is_empty()` | method | Whether there is none. |
| `clear()` | method | Takes every item out. |

The three item types are independent `Resource` classes. The library
validates them in `add_item` and returns them as `Resource`.

## VoxelInstanceLibraryItem

This item draws boxes. All three item classes expose these settings.

| Property | Default | Notes |
|---|---|---|
| `name` | `""` | What `find_item_by_name` looks for. |
| `density` | `0.1` | Probability that a surface point gets an instance, in `0..=1`. |
| `min_scale`, `max_scale` | `0.8`, `1.2` | Range of the random scale. |
| `snap_to_normal` | `true` | Lean instances on the slope they stand on. |
| `lod_index` | `0` | The level of terrain blocks the item spawns in. The instancer spawns in the finest ones only, so an item of another level gets none. |
| `floating_sdf_offset_along_normal`, `floating_sdf_threshold` | `-0.1`, `0` | See [removed instances](#removed-instances). |
| `generator` | | Custom instance generators are unavailable. Assigning one prints a warning and keeps random scattering. |
| `persistent` | `false` | Save edited LOD0 layers to the assigned memory stream. |

`get_average_scale()` is the midpoint of the scale range,
`get_scale_range()` its width, and `is_disabled()` is `true` when the density
is not above zero.

## VoxelInstanceLibraryMultiMeshItem

These settings extend the common properties for `MultiMeshInstance3D` nodes.

| Member | Kind | Notes |
|---|---|---|
| `mesh`, `mesh_lod1`, `mesh_lod2`, `mesh_lod3` | property | The meshes, the finest first. `get_mesh(level)` and `set_mesh(mesh, level)` reach them by level. |
| `mesh_lod0_distance_ratio` … `mesh_lod3_distance_ratio` | property | How far each level reaches, as a ratio of the view distance. Defaults `0.2`, `0.35`, `0.6`, `1`. |
| `material_override`, `render_layer`, `cast_shadow`, `gi_mode` | property | The look of the nodes. |
| `hide_beyond_max_lod` | property | Show nothing past the last mesh. Default `false`. |
| `removal_behavior`, `removal_scene` | property | What takes the place of a removed instance. |
| `scene` | property | A scene the item takes its meshes and look from when it is assigned. `setup_from_template(node)` does the same with a node. |
| `_on_instance_removed(instancer, transform)` | method | Called for each removed instance while the behavior is `REMOVAL_BEHAVIOR_CALLBACK`. |
| `collision_shapes` | property | A list alternating a `Shape3D` and its `Transform3D` on an instance. `get_collision_shapes()` and `set_collision_shapes(shape_infos)` reach it too. A list of odd length, or with an entry of another type, is refused as a whole. |
| `collision_layer`, `collision_mask` | property | The physics layers of the colliders, both default `1`. |
| `get_collider_group_names()`, `set_collider_group_names(names)` | method | The groups the collider nodes join. An empty name is left out. |
| `collision_distance` | property | Where the colliders exist. Defaults to `-1` for every distance. See [colliders](#colliders). |

See [colliders](#colliders) for what these make.

## VoxelInstancerRigidBody

The instancer creates a frozen `RigidBody3D` child with one
`CollisionShape3D` per configured shape.

| Member | Kind | Notes |
|---|---|---|
| `get_library_item_id()` | method | Library item ID, or `-1` when no instancer owns this body. |
| `queue_free_and_notify_instancer()` | method | Frees the body at the end of the frame and tells the instancer at once, so the instance goes with it. For a script that frees bodies from within a callback of the instancer. |

Taking the body out of the tree in any other way, `queue_free()` included,
also removes its instance.

## VoxelInstanceLibrarySceneItem

Assign a `PackedScene` with a `Node3D` root to `scene`. Each instance has
its own nodes and scripts. The common density and scaling settings still
apply.

## Related classes

`VoxelInstanceComponent` links the scene root to the instancer. Put this
`Node` directly under the root or let the instancer add it automatically.
When migrating an earlier scene, replace the standalone resource with a
child node.

The editor plugin `VoxelInstancerEditorPlugin` provides
`count_surface_points(buffer)` for checking standalone scatter input.
The **Voxel Instancer** bottom panel is currently empty.
