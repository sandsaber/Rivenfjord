# Generators

A generator fills the gaps in a [saved world](streams.md). Pick the shape
you want, then match the output channel to a [mesher](meshers.md).

| Goal | Start with | Output |
|---|---|---|
| Check scale, collision or a brush | [Flat](#voxelgeneratorflat) | SDF or block types |
| Explore the [demo](demo.md) landscape | [Fjord](#voxelgeneratorfjord) | SDF with caves |
| Generate hills | [Waves](#voxelgeneratorwaves), [Heightmap](#voxelgeneratorheightmap) or [Noise2D](#voxelgeneratornoise2d) | A height per XZ column |
| Import an elevation map | [Image](#voxelgeneratorimage) | Heights from red pixels |
| Make overhangs | [Noise](#voxelgeneratornoise) | 3D noise in a vertical band |
| Combine shapes, materials and noise | [Graph](#voxelgeneratorgraph) | SDF, types and texture data |
| Implement a custom rule | [Script](#voxelgeneratorscript) | Channels chosen by your script |

Set `generator` on `VoxelTerrain` or `VoxelLodTerrain` before adding the
terrain to the scene. The fallback is a Waves generator with pattern size
128 and height range 60. See [terrain setup](terrain_setup.md) for viewers.

## Sample a block without a scene

Use a standalone buffer to check the surface height before paging a world.
The origin is in terrain-local voxels. At level `lod`, adjacent samples are
`1 << lod` voxels apart on each axis. A negative signed distance means solid.

```gdscript
var gen := VoxelGeneratorFlat.new()
var block := VoxelBuffer.new()
block.create(16, 16, 16)
gen.generate_block(block, Vector3(0, -8, 0), 0)
assert(block.get_voxel_f(0, 7, 0, VoxelBuffer.CHANNEL_SDF) < 0.0)
assert(block.get_voxel_f(0, 9, 0, VoxelBuffer.CHANNEL_SDF) > 0.0)
```

For smooth surfaces, use `CHANNEL_SDF` with `VoxelMesherTransvoxel`.
For block models, write `CHANNEL_TYPE` and assign a `VoxelMesherBlocky`
with a library. `VoxelMesherCubes` reads color values by default.

## VoxelGeneratorFlat

A horizontal plane at a fixed height.

| Property | Type | Default | Notes |
|---|---|---|---|
| `height` | float | `0.0` | Height of the flat surface, in voxels. |
| `height_int` | int | `0` | Integer alias of `height`. |
| `channel` | int | `1` | `0` for Type or `1` for SDF. |
| `voxel_type` | int | `1` | Block type written into the Type channel. |

## VoxelGeneratorFjord

The [Rivenfjord demo](demo.md) uses this signed distance field. The default `seed`
is 731. Sea level is Y = 0. A sheltered bay and walkable gallery frame the
starting area. Away from the bay, domain-warped noise creates islands,
ridges and caves. Choose a seed before assigning the generator to a terrain.

- `height_at(x, z)` returns the elevation before cave subtraction.
- `sdf_at(x, y, z)` includes caves and is negative inside solid material.

These queries describe the procedural source. To read changes made by a
player, use the terrain's [voxel tool](editing.md). The demo checks the field
beneath candidate plant roots and remembers which roots an edit removed.

For a visual check, [carve the island arch](demo.md#carve-a-passage-through-the-island).
The pass exposes the existing water plane. A connected water volume
requires a separate simulation, as in [Rift](demos/rift.md).

## VoxelGeneratorWaves

Rolling wave terrain. The height at `(x, z)` is a wave over a pattern of
`pattern_size` voxels.

| Property | Type | Default | Notes |
|---|---|---|---|
| `height_start` | float | `-50.0` | Local Y the waves start from. |
| `height_range` | float | `30.0` | Amplitude, in voxels. |
| `channel` | int | `1` | Output channel. |
| `iso_scale` | float | `1.0` | Multiplier for the signed distance. |
| `offset` | `Vector2i` | `Vector2i(0, 0)` | XZ offset in voxels. |
| `pattern_size` | `Vector2` | `Vector2(30, 30)` | Size of the wave pattern, in voxels. |
| `pattern_offset` | `Vector2` | `Vector2(0, 0)` | Where the pattern starts. |
| `amplitude` | float | `30.0` | Deprecated alias of `height_range`. |
| `period` | float | `30.0` | Deprecated alias of `pattern_size`, both components. |
| `frequency` | float | `0.02` | Legacy setting. Must be positive and finite. Has no effect on generation. |

## VoxelGeneratorNoise

3D noise terrain (caves and overhangs) over a vertical slab.

| Property | Type | Default | Notes |
|---|---|---|---|
| `seed` | int | `0` | Noise seed. |
| `frequency` | float | `0.05` | Higher = more detail. |
| `height_start` | float | `-100.0` | Bottom of the noise slab (local Y). |
| `height_range` | float | `200.0` | Vertical extent of the slab. |
| `channel` | int | `1` | Output channel. |
| `noise` | `Resource` | `null` | A noise resource, such as `ZN_FastNoiseLite`. When assigned, its settings drive the noise instead of `seed` and `frequency`. |

## VoxelGeneratorHeightmap

Use this for rolling hills when a seed and frequency are enough. Set both
directly on the generator.

```gdscript
var gen := VoxelGeneratorHeightmap.new()
gen.seed = 42
gen.frequency = 0.008
gen.height_range = 120.0
var elevation := gen.height_start + gen.sample_height(0.0, 0.0)
print(elevation)
```

`sample_height(x, z)` returns the noise contribution scaled by
`height_range`. For a nonzero `offset`, subtract it from the XZ coordinates
before sampling. Add `height_start` to get the surface elevation.

## VoxelGeneratorNoise2D

Use this variant to select the noise algorithm, tune fractals or reshape
the height distribution with a curve. Assign the required `noise` resource
before use. The two generators share these height controls.

| Property | Heightmap default | Noise2D default | Meaning |
|---|---|---|---|
| `height_start` | `-50.0` | `-50.0` | Base elevation in local voxels. |
| `height_range` | `30.0` | `200.0` | Vertical extent in voxels. |
| `channel` | `1` | `1` | Output channel. |
| `iso_scale` | `1.0` | `1.0` | Multiplier for signed distance. |
| `offset` | `Vector2i.ZERO` | `Vector2i.ZERO` | XZ offset in voxels. |
| `seed` | `0` | On `noise` | Seed for repeatable output. |
| `frequency` | `0.02` | On `noise` | Noise frequency. |
| `curve` | Unavailable | `null` | A `Curve` or `ZN_Curve` remapping values in `[0, 1]`. |

```gdscript
var gen := VoxelGeneratorNoise2D.new()
var noise := FastNoiseLite.new()
noise.seed = 42
noise.frequency = 0.008
gen.noise = noise
gen.height_range = 120.0
```

## VoxelGeneratorGraph

Use `get_main_function()` to build the graph. The input nodes provide
terrain-local voxel coordinates. Math, SDF and noise nodes transform them,
and output nodes select the channels to write. Compile the graph before
assigning it to a terrain. Workers then evaluate the compiled graph per block.

### The main function

This graph produces a sphere of radius 8 at the origin. Its `radius` is a
socket, so set the default input value while that socket is unconnected.

```gdscript
var graph := VoxelGeneratorGraph.new()
var function := graph.get_main_function()
var sphere: int = function.create_node(function.NODE_SDF_SPHERE, Vector2.ZERO, 0)
function.set_node_default_input_by_name(sphere, "radius", 8.0)
var output: int = function.create_node(function.NODE_OUTPUT_SDF, Vector2.ZERO, 0)
function.add_connection(sphere, 0, output, 0)
var result := graph.compile()
if result["success"]:
    terrain.generator = graph
else:
    push_error(str(result))
```

- Pass `0` as the last argument to `create_node(type_id, position, id)` to
  allocate an ID. IDs start at 1. Zero indicates a missing node.
- Use `can_connect` to check a wire. Each input takes one connection. Cycles
  and connections from output nodes are invalid.
- Unconnected inputs use defaults. Some nodes automatically read coordinates
  from `x`, `y` and `z`. Disable that behavior with
  `set_node_default_inputs_autoconnect(node, false)`.
- Inspect `get_node_type_info(type_id)` for `inputs`, `outputs` and `params`.
  Parameters have a name, type, class name and default value. Enumerate
  node types with `get_node_type_count()` or use the `NODE_*` constants.
- Set parameters with `set_node_param(node, index, value)` or
  `set_node_param_by_name(node, "value", 2.0)` for a constant.
  Numeric parameters accept floats, integers and booleans. A missing numeric
  value reads as zero. Noise and curve nodes start with a resource. Supply
  an `Image` for image nodes before compiling.
- For an `Expression`, use `set_expression_node_inputs(node,
  PackedStringArray(["a", "b"]))` before setting its `expression` parameter.
  Disconnect wires before renaming its inputs.
- To reuse a calculation, make another `VoxelGraphFunction`. This fragment
  adds a call to a function that doubles `height`. Connect the call's
  output to a downstream input to use the result.

  ```gdscript
  var twice := VoxelGraphFunction.new()
  twice.input_definitions = [["height", "CustomInput"]]
  var input: int = twice.create_node(twice.NODE_CUSTOM_INPUT, Vector2.ZERO, 0)
  var add: int = twice.create_node(twice.NODE_ADD, Vector2.ZERO, 0)
  twice.add_connection(input, 0, add, 0)
  twice.add_connection(input, 0, add, 1)
  var out: int = twice.create_node(twice.NODE_OUTPUT_SDF, Vector2.ZERO, 0)
  twice.add_connection(add, 0, out, 0)

  var call: int = function.create_function_node(twice, Vector2.ZERO, 0)
  function.set_node_default_input_by_name(call, "height", 3.0)
  ```

  Functions expose the ports in `input_definitions` and `output_definitions`
  as `[[name, type_name, sub_index], ...]`. Empty definitions are inferred
  from the graph. Unassigned call inputs default to zero. Recursive calls
  are rejected.
- Saving a resource preserves `graph_data` (version 2), port definitions
  and nested functions. Renaming a node emits `node_name_changed` on the
  function and its owning generator. Signal handlers can read both.
- An empty graph generates a sphere of radius 32 at the origin. For an
  invalid graph, inspect the node ID and message returned by `compile()`.

<a id="every-node-type-is-computed"></a>

### Shape a planet from an image

`SdfSphereHeightmap` projects an equirectangular `Image` over a sphere.
Set `radius` (default 10) and `factor` (default 1) to control the base
surface and the displacement. Far from the surface, generation can skip
image reads. Range analysis can also fill a flat part of the map in bulk.
See [baking maps](#bakes-over-a-sphere) for distant views.

### The other outputs

- `OutputType` writes its input, rounded, into the Type channel. A graph
  with a type output and no SDF output is valid, and with
  `VoxelMesherBlocky` it makes a blocky terrain from a graph.
- `OutputSingleTexture` writes the index of the voxel's only texture.
- Up to sixteen `OutputWeight` nodes write the weight of their `layer`.

`texture_mode` says how the texture outputs are stored.
`TEXTURE_MODE_MIXEL4`, the default, keeps four indices and four weights of 4
bits in the Indices and Weights channels. `TEXTURE_MODE_SINGLE` keeps the
layer of the highest weight. Air blocks skip texture writes.
A graph needs an SDF or type output, with at most one of each. Choose
either a single texture or weights on distinct layers.

Start a new graph for this blocky planet. Use a library with solid models
at indices 1 and 2.

```gdscript
var graph := VoxelGeneratorGraph.new()
var function := graph.get_main_function()
# Select the core inside radius 6, the shell out to 16, then air.
var small: int = function.create_node(function.NODE_SDF_SPHERE, Vector2.ZERO, 0)
function.set_node_default_input_by_name(small, "radius", 6.0)
var big: int = function.create_node(function.NODE_SDF_SPHERE, Vector2.ZERO, 0)
function.set_node_default_input_by_name(big, "radius", 16.0)
var shell: int = function.create_node(function.NODE_SELECT, Vector2.ZERO, 0)
function.set_node_default_input(shell, 0, 2.0)
function.set_node_default_input(shell, 1, 0.0)
function.add_connection(big, 0, shell, 2)
var core: int = function.create_node(function.NODE_SELECT, Vector2.ZERO, 0)
function.set_node_default_input(core, 0, 1.0)
function.add_connection(small, 0, core, 2)
function.add_connection(shell, 0, core, 1)
var output: int = function.create_node(function.NODE_OUTPUT_TYPE, Vector2.ZERO, 0)
function.add_connection(core, 0, output, 0)
assert(graph.compile()["success"])
```

### Performance tuning

Changing these settings affects subsequent blocks. Test changes with
`debug_measure_microseconds_per_voxel` and inspect the resulting surface.

| Setting | Default | Effect |
|---|---|---|
| `sdf_clip_threshold` | `1.5` | Sections entirely beyond this distance times the LOD stride receive ±100. Raise the threshold when a tool needs continuous distances far from the surface. |
| `use_subdivision`, `subdivision_size` | `true`, `16` | Analyze smaller sections when the block size is divisible by the section size. |
| `use_xz_caching` | `true` | Reuse calculations that only depend on X and Z across Y slices. |
| `debug_block_clipping` | `false` | Reverse the fill sign to reveal clipped regions. |
| `use_optimized_execution_map` | `true` | Skip unused nodes and texture weights in air. Reuse section constants after the first row. |
| `texture_mode` | `TEXTURE_MODE_MIXEL4` | Select how to store texture outputs. |

### The noise nodes

| Nodes | Resource | Result |
|---|---|---|
| `Noise2D`, `Noise3D`, `FastNoise2D`, `FastNoise3D` | Godot `FastNoiseLite` or `ZN_FastNoiseLite` | Noise at the input position with the resource's fractal and warp settings. |
| `FastNoise2_2D`, `FastNoise2_3D` | `FastNoise2` | Scalar noise including terrace and remap. See [compatibility](#fastnoise2-compatibility). |
| `FastNoiseGradient2D`, `FastNoiseGradient3D` | `ZN_FastNoiseLiteGradient` | Warped coordinates, one output per axis. |
| `Spots2D`, `Spots3D` | `ZN_SpotNoise` | Spot pattern. |

When matching a domain warp, set the octaves, lacunarity and gain explicitly.
A gradient starts at 3 octaves, lacunarity 2 and gain 0.5. Godot's warp
starts at 5 octaves and lacunarity 6. Run `cargo test -p voxel-core --test
fastnoise_parity` from `rust/` to compare the vendored FastNoiseLite
implementation with the reference samples.

Compiled graphs, noise and heightmap generators and the demo fjord process
four positions at a time. OpenSimplex2 can use four SIMD lanes for plain
noise, fractals and coordinate rotations. Release builds on Apple Silicon
macOS use scalar noise within each batch. On an M5 Pro, scalar sampling
was faster in all 13 paired kernel benchmarks and in the complete generator
blocks. Other platforms keep the four-lane default. Domain warps, other
noise kinds and `FastNoise2` stay scalar.

From `rust/`, run `cargo test -p voxel-core --test noise_lanes_parity` to
check the SIMD kernels against the vendored crate and C++ reference samples.
Use `cargo bench -p voxel-core --bench noise_lanes_bench` to compare both
paths on your hardware.

<a id="the-ports-first-model"></a>

### Compact graph API and visual editor

`add_node` appends nodes by input ID to the same graph you get from
`get_main_function()`. Pass `-1` for unused connections. For a visual editor,
enable `addons/voxel_graph_editor` in the smoke project and select a
`VoxelGeneratorGraph`. In the **Voxel Graph** bottom panel, **Apply** writes
the canvas through `add_node` and **Compile** samples a point. Compact JSON
expands function calls. Save the resource to preserve the original functions.

| Method | Notes |
|---|---|
| `get_main_function()` | The `VoxelGraphFunction` that is the graph. |
| `clear_graph()` | Remove all nodes. |
| `add_node(kind, a, b, c, d, value)` | Append a node and return its ID (pass ids as ports of later nodes, `-1` = unconnected). Supported kinds include `InputX`, `InputY`, `InputZ`, `Constant` (uses `value`), `Add`/`Subtract`/`Multiply`/`Divide`/`Min`/`Max`, `Sin`/`Cos`/`Abs`/`Sqrt`/`Floor`/`Fract`, `SdfPlane`, `SdfSphere` (`a`=x, `b`=y, `c`=z, `d`=radius), `SdfBox` (`value` = cube half-extent), `SdfUnion`/`SdfSubtract`, `SdfSmoothUnion`/`SdfSmoothSubtract` (`value` = smoothness), `Noise2D`/`Noise3D`, `OutputSdf`. Returns `-1` for unknown kinds. |
| `add_expression_node(expr, x, y, z)` | Expression node. Variables `x`/`y`/`z` bind to the given port ids. |
| `add_image2d_node(width, height, fill, x, y)` | Image2D node filled with `fill`, sampled at ports `x`/`y`. |
| `get_graph_node_count()` | Nodes in the graph under construction. |
| `compile_graph()` | `true` if the graph compiles (no cycles / dangling ports). |
| `get_graph_json()` / `set_graph_json(json)` | Compact interchange. `set_graph_json` parses `{"nodes":[{"kind":...,"a":...,"value":...}]}`. |
| `sample_sphere_sdf(cx, cy, cz, r, px, py, pz)` | Builds a sphere-SDF graph and samples it. Negative inside. Returns `NaN` on compile failure. |
| `compile()` | Compiles and returns `{success, node_id, message}`. |
| `generate_block(out_buffer, origin_in_voxels, lod)` | Runs the graph into a `VoxelBuffer`. |
| `debug_analyze_range(min_pos, max_pos)` | Interval estimate of the SDF over a box, as `Vector2(min, max)`. |
| `raycast_sdf_approx(ray_origin, ray_end, stride)` | Distance along the ray where the SDF first turns negative, within `stride`. Returns `-1.0` when it never does. |
| `generate_image_from_sdf(im, transform, size)` | Writes the SDF over a plane into a float image. |
| `bake_sphere_bumpmap(im, ref_radius, sdf_min, sdf_max)` | Height map of the SDF over a sphere, in panorama projection. |
| `bake_sphere_normalmap(im, ref_radius, strength)` | Normal map of the same surface. |
| `debug_load_waves_preset()` | Replaces the graph with a built-in sin-waves terrain. |
| `debug_measure_microseconds_per_voxel(use_singular_queries)` | Indicative timing of the graph. |

```gdscript
# Smooth-union of a plane at y=0 and a sphere of radius 10 at the origin.
var graph := VoxelGeneratorGraph.new()
var iy := graph.add_node("InputY", -1, -1, -1, -1, 0.0)
var plane := graph.add_node("SdfPlane", iy, -1, -1, -1, 0.0)   # y - 0
var ix := graph.add_node("InputX", -1, -1, -1, -1, 0.0)
var iz := graph.add_node("InputZ", -1, -1, -1, -1, 0.0)
var ten := graph.add_node("Constant", -1, -1, -1, -1, 10.0)
var sphere := graph.add_node("SdfSphere", ix, iy, iz, ten, 0.0)
var uni := graph.add_node("SdfSmoothUnion", plane, sphere, -1, -1, 4.0)
graph.add_node("OutputSdf", uni, -1, -1, -1, 0.0)
assert(graph.compile_graph())

terrain.set_generator(graph)   # drives VoxelTerrain
```

### Bakes over a sphere

Both bakes sample signed distance on a sphere of `ref_radius` around the
origin. The panorama wraps once along its width, with south at the top and
north at the bottom.

- `bake_sphere_bumpmap` maps `sdf_min..sdf_max` to `1..0`.
- `bake_sphere_normalmap` compares each sample with offsets half a pixel east
  and north. A radial normal maps to `(0.5, 0.5, 1)`. Increase `strength` to
  emphasize slopes or use a negative value to invert them.

```gdscript
# Use a compiled SDF graph with a planet of radius 500.
var bump := Image.create(256, 256, false, Image.FORMAT_RF)
graph.bake_sphere_bumpmap(bump, 500.0, -30.0, 30.0)
var normals := Image.create(256, 256, false, Image.FORMAT_RGBAF)
graph.bake_sphere_normalmap(normals, 500.0, 1.0)
```

Use uncompressed images of at most 65,536 pixels, as for
`generate_image_from_sdf`. A graph that does not compile or has no SDF
output writes nothing.

## VoxelGeneratorImage

Each red component sets a column height using
`height_start + red * height_range`. Choose `CHANNEL_SDF` for smooth
terrain or `CHANNEL_TYPE` for a [block library](meshers.md#voxelmesherblocky).

| Property | Type | Default | Notes |
|---|---|---|---|
| `image` | `Image` | `null` | The heightmap. Assigned through the property, or `set_image`. |
| `height_range` | float | `200.0` | Vertical extent. Pixel values `0..1` scale by this. |
| `height_start` | float | `-50.0` | Local Y that a black pixel maps to. |
| `channel` | int | `1` | `0` for Type or `1` for SDF. |
| `iso_scale` | float | `1.0` | Multiplier for the signed distance. |
| `offset` | `Vector2i` | `Vector2i(0, 0)` | XZ offset in voxels. |
| `repeat` | bool | `true` | Tile the image beyond its edges instead of clamping to the last pixel. |
| `blur_enabled` | bool | `false` | Smooth the heights with a 5-tap plus-shaped kernel before generating. |

| Method | Notes |
|---|---|
| `set_image(image)` | Use red values from an uncompressed Godot `Image`. Pass `null` to clear it. |
| `set_image_checked(image)` | Returns `false` for an empty or compressed image. |
| `set_heights(data, width, height)` | Load heights from raw bytes (`0..255`), row-major. Returns `false` if `data.size() != width * height`. |
| `has_image()` | Whether an image/heightmap is loaded. |

## VoxelGeneratorScript

Build from `rust/` with `cargo build -p voxel-gdext --features script-callbacks`
and [install that library](setup/loading_in_godot.md). Paging workers can
call the same resource concurrently. Guard shared state with a `Mutex` and
keep scene-tree operations on the main thread.

Use the actual buffer dimensions and the LOD stride. This keeps the ground at
Y = 4 across levels of detail.

```gdscript
extends VoxelGeneratorScript

# A flat ground at y = 4.
func _generate_block(out_buffer: VoxelBuffer, origin_in_voxels: Vector3i, lod: int) -> void:
    var size := out_buffer.get_size()
    var stride := 1 << lod
    for z in size.z:
        for x in size.x:
            for y in size.y:
                var sdf := float(origin_in_voxels.y + y * stride) - 4.0
                out_buffer.set_voxel_f(sdf, x, y, z, VoxelBuffer.CHANNEL_SDF)

func _get_used_channels_mask() -> int:
    return 1 << VoxelBuffer.CHANNEL_SDF
```

| Member | Kind | Notes |
|---|---|---|
| `_generate_block(out_buffer, origin_in_voxels, lod)` | virtual | Fills `out_buffer`, a fresh buffer whose origin in voxels is `origin_in_voxels`. Without it the generator makes nothing, and says so once. |
| `_get_used_channels_mask()` | virtual | The channels the generator writes. |

Game code can call `generate_block(buffer, origin, lod)` on this resource.
The wrapper calls `_generate_block` with a fresh buffer in the requested
format and transfers its contents back to the caller.

For large view distances, measure block generation time. Per-voxel GDScript
calls cross the extension boundary. Native generators and compiled graphs
keep that loop in Rust.

## FastNoise2 compatibility

The default scalar implementation computes OpenSimplex2, Simplex, Perlin,
Value, Cellular and Cellular Value directly. The graph and the resource use
the same kernels. Switching from an earlier build that substituted
FastNoiseLite can change generated terrain even with the same seed. Back up
worlds that mix saved and regenerated blocks before upgrading.

`generate_image(image, true)` uses the tileable sampling domain.
The built-in sources have pinned scalar reference tests for 2D, 3D and
tileable output. The backend reports `SIMD_SCALAR`.

The R8, RG8, RGB8 and RGBA8 upload path follows the running engine's
`Image.set_pixel` conversion. Half intensity produces 127 in Godot 4.7.2
and 128 in 4.8. Use `Image.FORMAT_RF` to retain the sampled float or
compare HDR values across these versions.

`TYPE_ENCODED_NODE_TREE` accepts serialized FastNoise2 graphs, including
hybrids and references to completed nodes. The 42 node kinds from the pinned
source have C++ scalar fixtures. The resource decodes on change and shares
the immutable result with the terrain workers. Encoded graphs define their
own scale and transforms. Invalid data clears the previous result. Limits
are 24 KiB of base64, 256 nodes, depth 24, 32 octaves and 4096 estimated
evaluation units per sample after accounting for repeated references. A tree
that upstream decodes and this one refuses: a `Remap` or `ConvertRGBA8` with
an empty input range, which upstream evaluates as a division by zero.

Graph range analysis keeps the full interval for these sources to avoid
discarding valid samples.

## Base classes

Rivenfjord registers `VoxelGenerator`, `VoxelStream` and `VoxelMesher` for
API compatibility. Concrete generators are independent `Resource` classes.
Type a variable that holds different generators as `Resource`, or use the
specific class for its methods. The terrain validates resources on assignment.
