# Turn a static mesh into a destructible object

This guide covers the original `destructible.gd` component and its
`cells` saves. For first-hit voxelization, textured surfaces, smooth
or cube rendering and falling pieces, see
[Shattered Coast · Destructible meshes](fracture.md).

Use the colour-grid component for a small wall, a prop or a section of a
building. It converts a closed triangle mesh into an editable colour grid
at runtime. Each cut updates the visible faces and physical collision.
The object has its own resolution and can live in a scene without a
terrain or viewer.

![A smooth tapered cylinder beside its voxel version and a copy with a hole cut through it](images/mesh-conversion.webp)

From left to right, the same Godot cylinder as a triangle mesh, after
voxelization and after three overlapping cuts. The [demo cabin](demo.md#open-a-wall)
uses the same editing component with a procedurally coloured grid.

For a rounded surface and a smooth opening, see the
[Transvoxel example](meshers.md#smooth-mesh-edits). It renders the same
source model using a signed distance field.

## Check a cut in the cabin

[Visit the cabin](demo.md#open-a-wall) and cut an opening large enough
to walk through. Repair one edge and try the same path again. The
visible cut and the space available to the player should change
together. For the same mesh and collision call on an ore face, see
[gold mining](demos/excavation.md).

## Mesh and collision updates

The add-on builds each edited tile and its collider from the same
indexed CPU surfaces. With `mesher.build_mesh_with_collision(buffer, pitch)`,
scale the visual node by `pitch` and leave the collider at unit scale.
The triangles already include the pitch. Omitting the second argument
keeps both outputs in voxel units. An empty tile clears both resources.

The [three-device comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/stage-a/README.md)
replays cuts and repairs across tile seams. This change covers the
colour-grid add-on and cabin. [Mesh fracture](fracture.md) has its own
publication path.

## Build a wall

Install the [desktop ZIP](setup/loading_in_godot.md). It includes
`addons/rivenfjord/destructible.gd` and `mesh_stamp.gd` alongside the native
extension. Attach this script to an empty `Node3D`. Add a camera looking
towards the wall and a light to see the result.

```gdscript
extends Node3D

const Destructible = preload("res://addons/rivenfjord/destructible.gd")
var wall := Destructible.new()

func _ready() -> void:
    var panel := BoxMesh.new()
    panel.size = Vector3(4, 3, 0.5)
    add_child(wall)
    wall.position = Vector3(0, 1.5, 0)
    if not wall.build_from_mesh(panel, 0.125, Color("b65336"), {}, 4):
        wall.queue_free()
        return
    var hit := wall.to_global(Vector3(0, 0, 0.25))
    var normal := wall.global_transform.basis * Vector3.BACK
    wall.sculpt(hit, normal, 0.85, false)
```

The example cuts through the front face. A collision ray on mask `4`
can now pass through the centre. Wait for physics to synchronize before
testing the new shape. To repair the hole, call `sculpt` with the same
point and radius, reverse the normal and set the last argument to
`true`. A cut offsets the brush half a cell inwards and an addition
offsets it half a cell outwards. Reversing the normal for a replay
restores the original brush centre, which matters for small edits.

## Import an existing model

Pass a `MeshInstance3D` node's `mesh` to `build_from_mesh` and give the
new node the source transform. Keep the source visible until the call
returns `true`. Then hide its visual and disable any old collider. Hiding
a mesh alone leaves its original physics body active.

- Use a closed solid with consistent Godot triangle winding. Indexed and
  unindexed surfaces can meet along material seams. The helper combines
  their triangles before baking a single signed distance field. It assumes
  valid geometry and does not repair open, overlapping or inverted shells.
- Apply scale in the source model. Use translation and rotation with unit
  world scale on the component. The component preserves the mesh origin.
- `pitch` is the cell size in metres. The grid extends from the floored
  lower bound to the ceiled upper bound, in cells. Keep each span at or
  below 85 cells. A thinner feature can disappear if it misses cell centres.
- Baking runs synchronously. Build small objects during loading and split
  large structures into independent parts. The example uses one opaque tint.
  Textures, skinning, fracture physics and falling debris are outside its scope.

## Edit and save

| Call | Behaviour |
| --- | --- |
| `build_from_mesh(mesh, pitch, tint, saved = {}, layer = 1)` | Creates the grid, a static body and mesh sections. Returns false for an empty result, unsupported grid size or a second build on the same node. The layer is a bitmask. |
| `sculpt(world_hit, normal, radius, add)` | Takes a world-space hit, unit normal and positive radius in metres. Returns true if any cell changed. The minimum effective radius is 0.9 cells. |
| `snapshot()` | Returns a JSON-compatible dictionary of changed cells. |

For a player tool, pass the position and normal from a physics ray hit.
Aim repairs at an edge that still has collision, or keep the original
hit point. Changes are clipped to the object's original grid. The
[palette brush](editing.md#cut-and-repair-a-coloured-object) preserves
existing solid cells during a repair.

```gdscript
var text := JSON.stringify(wall.snapshot())
var saved: Dictionary = JSON.parse_string(text)
```

Store that data with the object's identity, model revision, transform,
pitch and tint. Recreate a fresh component from the same model and supply
`saved` as the fourth argument. A snapshot contains edits only. It cannot
reconstruct a different source mesh or map edits to a new resolution.

## Verify the component

From the repository root, run the integration test in the demo project.

```sh
bash rust/demo/start.sh --headless --script res://tools/destructible_check.gd
```

The [test](https://github.com/sandsaber/Rivenfjord/blob/master/rust/demo/tools/destructible_check.gd)
splits a box into two surfaces and rotates and translates it. It probes
the centre and a point beside the hole before and after a JSON round trip,
then repairs the opening. A successful run prints `DESTRUCTIBLE PASS`.
Both packagers run the test using the extracted archive.
