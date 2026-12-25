# Meshers

Choose a mesher that reads the channel your [generator](generators.md) or
[editing tool](editing.md) writes. A channel mismatch can leave a populated
terrain invisible.

| Surface | Mesher | Default input | Padding before / after each axis |
|---|---|---|---|
| Smooth ground, tunnels and [fjord cliffs](demo.md) | [Transvoxel](#voxelmeshertransvoxel) | `CHANNEL_SDF` | 1 / 2 |
| Blocks with models and collision boxes | [Blocky](#voxelmesherblocky) | `CHANNEL_TYPE` | 1 / 1 |
| Colored cubes or [imported .vox models](streams.md#import-a-magicavoxel-model) | [Cubes](#voxelmeshercubes) | `CHANNEL_COLOR` | 1 / 1 |

Assign `terrain.mesher` before adding a `VoxelTerrain` or `VoxelLodTerrain`
to the scene. The default is Transvoxel. The terrain gathers neighboring
voxels for padding automatically.

## Build a mesh from a buffer

Use a concrete mesher's `build_mesh(buffer, materials, additional_data)`.
It returns an `ArrayMesh` or `null` if there are no triangles. For each
axis, allocate the desired extent plus `get_minimum_padding()` and
`get_maximum_padding()`. A 16³ interior needs 19³ samples for Transvoxel
or 18³ for the other meshers. Fill the border from neighboring data when
joining blocks. For an isolated block model, leave air around it.

The base `VoxelMesher` resource only provides a compatibility interface.
Each concrete mesher defines its own padding and reports a category with
`get_category()`.

## VoxelMesherTransvoxel

Smooth triangles where the signed distance crosses zero, with transitions
between two levels of detail.

| Property | Default | Notes |
|---|---|---|
| `sdf_channel` | `1` | Channel read as signed distance. |
| `edge_clamp_margin` | `0.02` | How far a vertex may move towards a voxel corner. |
| `transitions_enabled` | `true` | Build the transition cells between levels. |
| `texturing_mode`, `textures_ignore_air_voxels` | `0`, `false` | `TEXTURES_MIXEL4_S4` and `TEXTURES_SINGLE_S4` store packed indices and weights in CUSTOM1 (RG float). Ignore-air applies to Mixel4, including the ninth transition sample. Use 8-bit indices for Single S4. |
| `mesh_optimization_enabled`, `mesh_optimization_error_threshold`, `mesh_optimization_target_ratio` | `false`, `0.005`, `0.0` | Simplifies regular triangles toward the target ratio within the normalized error threshold. Borders and transition geometry are protected. |

| Method | Notes |
|---|---|
| `build_mesh(voxel_buffer, materials, additional_data)` | Meshes a `VoxelBuffer` on its own and returns an `ArrayMesh`, or `null` when nothing is triangulated. The buffer must include the mesher's padding for a seamless terrain, with one voxel before the block and two after it. `materials` is an `Array` with a `Material` per surface, which wins over the mesher's own. `additional_data` may hold `origin_in_voxels`, the block's position in the terrain. |
| `build_transition_mesh(voxel_buffer, direction)` | The transition mesh of one side of a block, or `null` when that face has no transition cell or `direction` is not 0 to 5. Use the same padding as for regular cells. This diagnostic uses `Cube::SideAxis` order (+X, -X, -Y, +Y, -Z, +Z). Its first two directions are reversed relative to the blocky API. |
| `build_vertex_count(buffer, lod_hint)`, `build_triangle_count(buffer, lod_hint)` | Count what the mesher would build over a `VoxelBuffer`. `lod_hint` adds the transition cells of all six faces. |
| `get_minimum_padding()`, `get_maximum_padding()` | 1 before the block and 2 after it. |

```gdscript
var buffer := VoxelBuffer.new()
buffer.create(19, 19, 19)
var tool := buffer.get_voxel_tool()
tool.channel = VoxelBuffer.CHANNEL_SDF
tool.mode = VoxelToolBuffer.MODE_ADD
tool.do_sphere(Vector3(9, 9, 9), 6.0)

var mesher := VoxelMesherTransvoxel.new()
var mesh := mesher.build_mesh(buffer, [], {})
assert(mesh != null and mesh.get_surface_count() > 0)
```

### Smooth mesh edits

![From left to right, the input cylinder, its smooth voxel surface and a cut through the centre](images/smooth-conversion.webp)

The left cylinder is a Godot `CylinderMesh`. The middle cylinder uses
`VoxelMeshSDF` to sample that model into a buffer. The right cylinder
uses the same field after a series of overlapping spherical cuts.
Transvoxel follows the zero crossing of the field around the hole.

The [destructible object component](destructible.md) uses a different path.
It turns occupied cells into palette entries and runs `VoxelMesherCubes`.
The two paths also use different resolutions in these captures.

![The same source shape converted to coloured cubes and cut with a brush](images/mesh-conversion.webp)

The smooth example below returns a visual mesh in voxel units. It uses
32 cells per metre and leaves room around the model for mesher padding.
For a game object, scale the mesh by `1.0 / 32.0` and rebuild collision
separately after an edit.

```gdscript
func smooth_cylinder(cut: bool) -> ArrayMesh:
    var source := CylinderMesh.new()
    source.height = 3.0
    source.top_radius = 1.1
    source.bottom_radius = 1.48
    source.radial_segments = 24
    source.rings = 1
    var stamp := VoxelMeshSDF.new()
    stamp.mesh = source
    stamp.cell_count = 192
    stamp.bake_mode = VoxelMeshSDF.BAKE_MODE_APPROX_FLOODFILL
    stamp.bake()
    if not stamp.is_baked():
        return null

    var field := VoxelBuffer.new()
    field.create(115, 115, 115)
    field.set_channel_depth(VoxelBuffer.CHANNEL_SDF, VoxelBuffer.DEPTH_32_BIT)
    field.fill_f(10.0, VoxelBuffer.CHANNEL_SDF)
    var center := Vector3.ONE * 57.0
    var tool := field.get_voxel_tool()
    tool.channel = VoxelBuffer.CHANNEL_SDF
    tool.mode = VoxelTool.MODE_SET
    tool.do_mesh(stamp, Transform3D(Basis.from_scale(Vector3.ONE * 32.0), center))
    if cut:
        tool.mode = VoxelTool.MODE_REMOVE
        for z in range(-55, 56):
            tool.do_sphere(center + Vector3(z * 0.36, z * 0.09, z), 26.0)
    return VoxelMesherTransvoxel.new().build_mesh(field, [], {})
```

Bake once and keep the field if you plan to apply more brushes.
See [mesh baking](editing.md#baking-a-mesh-into-an-sdf) for the other bake modes.

## VoxelMesherBlocky

Each voxel stores the index of a model in a [library](#blocky-models-and-types).
Assign a `VoxelBlockyLibrary` or `VoxelBlockyTypeLibrary`. A missing or
empty library produces no geometry. Model collision boxes also determine
where [voxel rays and box movers](physics_collision.md) stop.

| Property | Default | Notes |
|---|---|---|
| `library` | none | The library of models or of types. It bakes on first use and again after it changes. |
| `type_channel` | `0` | Channel read as voxel ids in the library. |
| `bake_occlusion`, `occlusion_enabled` | `true` | Whether ambient occlusion is baked in the vertices. |
| `occlusion_darkness` | `0.8` | How dark the darkest corner is. |
| `tint_mode` | `0` | `TINT_RAW_COLOR` multiplies model colors by the color channel. |
| `shadow_occluder_positive_x` and the five other sides | `false` | Select covered sides that emit shadow occluders. `get_shadow_occluder_side(side)` and `set_shadow_occluder_side(side, enabled)` reach them by `SIDE_*`. Use `debug_draw_shadow_occluders` on a terrain to inspect them. |

| Method | Notes |
|---|---|
| `build_mesh(voxel_buffer, materials, additional_data)` | Builds one surface per model material. An entry at the same index in `materials` overrides that material. |
| `build_vertex_count(buffer)` | Vertices the mesher builds over a `VoxelBuffer`. |
| `get_minimum_padding()`, `get_maximum_padding()` | One voxel on each side. |
| `is_baking_occlusion()`, `type_channel_index()` | Report `bake_occlusion` and `type_channel`. |

```gdscript
var library := VoxelBlockyLibrary.new()
library.models = [VoxelBlockyModelEmpty.new(), VoxelBlockyModelCube.new()]
var mesher := VoxelMesherBlocky.new()
mesher.library = library
var gen := VoxelGeneratorFlat.new()
gen.channel = VoxelBuffer.CHANNEL_TYPE
gen.voxel_type = 1
var terrain := VoxelTerrain.new()
terrain.generator = gen
terrain.mesher = mesher
terrain.add_child(VoxelViewer.new())
add_child(terrain)
```

## VoxelMesherCubes

The cubes mesher groups faces by opacity. In raw mode each component uses
2 bits at 8-bit channel depth, 4 bits at 16-bit depth or 8 bits at 32-bit
depth (`0xRRGGBBAA`). For indexed colors, assign a palette.

| Property | Default | Notes |
|---|---|---|
| `color_channel` | `2` | Channel holding packed colors or palette indices. |
| `color_mode` | `COLOR_RAW` | `COLOR_RAW` uses the color directly. `COLOR_MESHER_PALETTE` looks it up in `palette` while meshing. `COLOR_SHADER_PALETTE` writes the palette index for a shader to look up. Both palette modes need a `palette`. |
| `palette` | none | The `VoxelColorPalette` the palette modes read. |
| `greedy`, `greedy_meshing_enabled` | `true` | Merge adjacent matching faces into larger quads. |
| `opaque_material`, `transparent_material` | none | The materials of the opaque and the transparent surface. |

| Method | Notes |
|---|---|
| `build_mesh(voxel_buffer, materials, additional_data)` | Meshes a `VoxelBuffer` with the settings above into up to two surfaces, opaque and transparent. A `Material` in `materials` wins for its surface. A surface without one uses `opaque_material` or `transparent_material`. Leave a one-voxel border around an isolated model. |
| `build_mesh_with_collision(buffer, collision_pitch = 1.0)` | Returns a dictionary containing `mesh` and `shape` from the same triangles. Clear both when the result is empty. |
| `set_material_by_index(id, material)` | Sets the material for `MATERIAL_OPAQUE` (0) or `MATERIAL_TRANSPARENT` (1). |
| `generate_mesh_from_image(image, voxel_size)` | Static method. One cube per pixel of an uncompressed image of at most 65536 pixels, read as 0xRRGGBBAA, forming a slab centered on the X and Y axes, one voxel thick, each `voxel_size` wide (finite, above `0.001`). Another image or size gives `null`. |
| `build_vertex_count(buffer)` | Vertices the mesher builds over a `VoxelBuffer`. |
| `get_minimum_padding()`, `get_maximum_padding()` | One voxel on each side. |
| `is_greedy()`, `color_channel_index()` | Report `greedy` and `color_channel`. |

```gdscript
var image := Image.create(16, 1, false, Image.FORMAT_RGBA8)
image.fill(Color8(200, 60, 40))
var mesh := VoxelMesherCubes.generate_mesh_from_image(image, 1.0)
```

### Keep the collision surface aligned

The combined call leaves render vertices in voxel units. Its second
argument scales the collision vertices. Use the same origin for both
nodes and apply the pitch exactly once.

| Caller | Arguments | Visual scale | Collider scale |
| --- | --- | --- | --- |
| [Gold vein](demos/excavation.md) | `buffer` | `pitch` | `pitch` |
| [Cabin tiles](destructible.md#mesh-and-collision-updates) | `buffer, pitch` | `pitch` | `1.0` |

Scaling the second collider again makes it too small when pitch is
less than one metre. See the [greedy meshing comparison](https://github.com/sandsaber/Rivenfjord/blob/master/research/rd04-2b-packed/README.md)
for packed and scalar traversal on different inputs.

## Supporting resources

The members of each class are in the [class reference](api/class_reference.md).

**`VoxelColorPalette`** — the 256 colors the cubes mesher maps channel
values to. `set_color(index, color)` and `get_color(index)` write and read a `Color`.
`colors` and `data` hold all of them.

## Blocky models and types

`VoxelMesherBlocky.library` takes either kind of library. Both bake, on
first use and again after a change, into the model table the mesher reads.

**`VoxelBlockyLibrary`** holds models, one per voxel value. Put a
`VoxelBlockyModelEmpty` first, so that 0 is air.

```gdscript
var library := VoxelBlockyLibrary.new()
library.models = [VoxelBlockyModelEmpty.new(), VoxelBlockyModelCube.new()]
var mesher := VoxelMesherBlocky.new()
mesher.library = library
```

A `VoxelBlockyModelCube` has one tile per face and a configurable `height`.
For a `VoxelBlockyModelMesh`, build geometry in the voxel's `0..1` box.
Centering the mesh at the origin shifts the model by half a voxel.
Each model carries a color, transparency index, collision boxes, collision
mask and per-surface material and collision settings.

**`VoxelBlockyTypeLibrary`** holds named types with attributes. A combination
of attribute values resolves to a variant model or the base model with any
applicable rotation. Keep the saved ID map with the library so existing voxel
values continue to resolve to the same models.

```gdscript
var library := VoxelBlockyTypeLibrary.new()
var air := VoxelBlockyType.new()
air.unique_name = &"air"
var beam := VoxelBlockyType.new()             # a log that may lie along any axis
beam.unique_name = &"log"
beam.base_model = VoxelBlockyModelCube.new()
beam.attributes = [VoxelBlockyAttributeAxis.new()]
var lamp := VoxelBlockyType.new()            # a lamp that is off or on
lamp.unique_name = &"lamp"
lamp.base_model = VoxelBlockyModelCube.new()
var state := VoxelBlockyAttributeCustom.new()
state.attribute_name = &"on"
lamp.attributes = [state]
library.types = [air, beam, lamp]

print(library._id_map_data)
# ["air", "log[axis=0]", "log[axis=1]", "log[axis=2]", "lamp[on=0]", "lamp[on=1]"]
var standing := library.get_model_index_with_attributes("log", {"axis": "y"})
assert(standing > 0)
```

- Index 0 is reserved for air, even if the library omits the `air` type.
- `VoxelBlockyAttributeAxis` supports X, Y and Z. `VoxelBlockyAttributeRotation`
  bakes 12 variants by default or 24 with `set_horizontal_roll_enabled(true)`.
  `VoxelBlockyAttributeDirection` supports six sides and
  `VoxelBlockyAttributeCustom` supports named values.
- Use `get_model_index_default`, `get_model_index_single_attribute` or
  `get_model_index_with_attributes`. Values can be numbers, booleans or
  names. A failed lookup returns `-1`.
- Load an ID map from a string array or JSON while the map is empty.
  Reading the map refreshes it for serialization.

- Each `VoxelBlockyModelFluid` represents one level of a shared `VoxelBlockyFluid`.
  Neighboring levels shape the surface, and the UVs encode flow. Fluid faces
  do not generate mesh collisions. Direct builds use the baked materials
  unless the caller supplies an override for the surface.

Configure the library before adding the terrain. Later changes apply to new
direct builds and newly created terrains. Existing meshes retain their
previous geometry.
