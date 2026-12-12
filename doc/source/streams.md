# Streams

Streams persist voxel data. Assign a stream resource to the `stream` property
of `VoxelTerrain` (exported to the inspector) or via `set_stream()`:

```gdscript
var stream := VoxelStreamRegionFiles.new()
stream.directory = "user://voxel_data"
$Terrain.stream = stream
```

`VoxelTerrain` and `VoxelLodTerrain` accept three stream types:
**`VoxelStreamMemory`**, **`VoxelStreamRegionFiles`** and
**`VoxelStreamScript`**. Assigning anything else is reported with an error and
the terrain runs generator-only.

When a stream is assigned, blocks are loaded from the stream first; blocks the
stream does not have (e.g. never saved) fall back to the terrain's generator,
so streamed and generated terrain blend seamlessly. Without a stream, all
terrain comes from the generator. Edits are then kept in memory for as long as
the terrain lives (they survive their blocks unloading and loading again), but
they reach no file.

Every stream answers the surface of `VoxelStream`:

| Member | Notes |
|---|---|
| `get_block_size()` | The size of the blocks the stream provides, `Vector3`. |
| `get_used_channels_mask()` | Bitmask of the channels the stream stores. |
| `flush()` | Write what is waiting. |
| `save_generator_output` | `false` by default. When on, the blocks a generator fills are saved as the terrain loads them, so they are loaded, not generated again, next time. |
| `compression_mode` | `COMPRESSION_NONE` (0), `COMPRESSION_LZ4` (1) or `COMPRESSION_ZSTD` (2). `1` by default, as upstream. Mode 2 requires the `zstd` Cargo feature. |
| `RESULT_ERROR`, `RESULT_BLOCK_FOUND`, `RESULT_BLOCK_NOT_FOUND` | What `load_voxel_block` returns. |

## Saving edits

Both terrains queue voxel writes on the serial I/O lane. Each call to
`save_modified_blocks()` captures the current revisions and returns a
`VoxelSaveCompletionTracker`. Wait for the tracker before reopening the same
world. A second request with no new revisions may complete immediately even
if the first request is still in flight.

```gdscript
var ticket := $Terrain.save_modified_blocks()
while not ticket.is_complete():
    await get_tree().process_frame
if ticket.is_aborted():
    push_error("The stream refused a save. Correct the stream and retry.")
```

`get_remaining_tasks()` counts outstanding blocks through the checkpoint.
The scene can be paused while writes finish. A subsequent edit of the same
block is a separate generation. Failed payloads stay in the terrain for a
later save. Inspect the result before freeing the node if the world must
survive an I/O failure. `flush_pending_saves()` is the synchronous barrier.
Exiting the tree also attempts to drain queued writes.

## VoxelStreamMemory

An in-memory store. Blocks live only for the lifetime of the resource — no
disk persistence. Blocks are kept compressed with `compression_mode`, as
selected by the resource. The default is LZ4. Persistent instancer layers
are held separately with full-precision transforms. `clear()` removes both.

| Member | Kind | Notes |
|---|---|---|
| `get_block_count()` | method | Number of blocks currently stored. |
| `clear()` | method | Drop all stored blocks. |
| `save_voxel_block(buffer, position_in_blocks, lod_index)` | method | Store a block at a position. |
| `load_voxel_block(out_buffer, position_in_blocks, lod_index)` | method | Load one, answering a `RESULT_*` code. |
| `artificial_save_latency_usec` | property | `0`. Makes every save take that long, to fake a slow drive. |

```gdscript
var mem := VoxelStreamMemory.new()
$Terrain.stream = mem
# ... later
print(mem.get_block_count())
```

### Sparse full-load mode

Set `VoxelLodTerrain.full_load_mode_enabled = true` **before** adding the node
to the scene. The default remains viewer-driven streaming. With a
`VoxelStreamMemory`, a worker snapshots saved blocks at every configured LOD
and publishes the complete world at once. Poll the tool's
`is_area_editable(area)` before editing a valid in-bounds area. A failed
load reports an error, so use a timeout in loading screens. Without a stream
the terrain is ready immediately. Region files and script streams retain
normal paging.

Only stored and edited blocks need to remain resident. Reading an absent
block samples the generator. An edit materializes the block and its LOD
parents. Viewers still determine which meshes are rendered. This mode
ignores `save_generator_output` to avoid retaining every generated block
along a viewer's route. Use matching voxel formats when reusing a stream.

## VoxelStreamRegionFiles

The stream keeps up to 64 recently used region files open. Each file
covers `1 << region_size_po2` blocks along each axis. A new Rust world
uses `lod<N>/`. Existing worlds using `regions/lod<N>/` are detected on
open. Use a matching block size and channel depths. The nested layout check
uses Rust-generated fixtures. It does not certify every external C++ world.

### Converting a world

Close all terrains and other streams using the directory, including in
other processes. Back up the world before changing its layout. Call
`stream.convert_files({"region_size_po2": 4, "sector_size": 1024})` to
rewrite the region layout. With an unchanged block size, the converter
copies compressed payloads verbatim, including custom metadata. Add
`"block_size_po2": 3` to split 16³ blocks into 8³ blocks, or use `4` to
merge them back. Resizing preserves per-voxel metadata and fills missing
parts of merged blocks with channel defaults. It refuses to redistribute
block-level or undecodable metadata. Terrain paging expects 16³ blocks.

The converter stages files in `.voxel-conversion/` and rolls back failed moves.
If interrupted, preserve that directory and the remaining world files for
recovery. The stream refuses to open an unfinished conversion.

| Property | Type | Default | Notes |
|---|---|---|---|
| `directory` | string | `""` (upstream's default) | Folder where region files are stored. Created on first save. Assign it before use: a stream without one is reported once and saves nothing. Use `user://` for runtime saves — `res://` is read-only in exported games. |
| `region_size_po2` | int | `5` (32 blocks/axis) | Power-of-two region size in blocks. Upstream defaults to `4`; this port keeps `5`. |
| `sector_size` | int | `512` | On-disk sector size in bytes. |
| `block_size_po2` | int | `4` (16³ voxels) | Saved blocks must match this size. Terrain paging uses 16³ blocks. |
| `compression_mode` | int | `COMPRESSION_LZ4` (1) | How blocks are written. Mode 2 requires the optional `zstd` feature. |
| `save_generator_output` | bool | `false` | Inherited from `VoxelStream`. |

Implementation details:

- Files are named `lod<N>/r.<x>.<y>.<z>.vxr` using the region coordinates.
- Blocks are saved as `compression_mode` says, LZ4 by default, in the block
  format upstream reads.
- A missing file or missing block inside a file is treated as "no saved data"
  (the generator fills it in); corrupt files surface an error.

```gdscript
var stream := VoxelStreamRegionFiles.new()
stream.directory = "user://world1/voxels"

var terrain := VoxelTerrain.new()
terrain.stream = stream
var gen := VoxelGeneratorHeightmap.new()
gen.seed = 7
terrain.set_generator(gen)
add_child(terrain)
```

## VoxelStreamSQLite

!!! warning "Status: stub"
    Only the database path and an extension check exist. There is no schema,
    no reading, no writing, and `VoxelTerrain` does not accept this stream.

| Member | Kind | Notes |
|---|---|---|
| `database_path` | property | Default `""`. |
| `has_valid_extension()` | method | `true` if `database_path` ends with `.db`. |

## VoxelStreamScript

A stream written in GDScript: extend the class and override what it calls.
The engine calls the three callbacks on its paging threads, several at once,
so data they share is guarded with a `Mutex`.

!!! note
    Only in a build with the cargo feature `script-callbacks`:
    `cargo build -p voxel-gdext --features script-callbacks`. Calling a script
    from the paging threads guards every call into the extension, so a plain
    build leaves the class out.

```gdscript
extends VoxelStreamScript

var mutex := Mutex.new()
var blocks := {}

func _load_voxel_block(out_buffer: VoxelBuffer, position_in_blocks: Vector3i, lod_index: int) -> int:
    var stored: VoxelBuffer = blocks.get(position_in_blocks)
    if stored == null:
        return RESULT_BLOCK_NOT_FOUND
    out_buffer.copy_channel_from(stored, VoxelBuffer.CHANNEL_SDF)
    return RESULT_BLOCK_FOUND

func _save_voxel_block(buffer: VoxelBuffer, position_in_blocks: Vector3i, lod_index: int) -> void:
    mutex.lock()
    blocks[position_in_blocks] = buffer
    mutex.unlock()

func _get_used_channels_mask() -> int:
    return 1 << VoxelBuffer.CHANNEL_SDF
```

| Member | Kind | Notes |
|---|---|---|
| `_load_voxel_block(out_buffer, position_in_blocks, lod_index)` | virtual | Fills `out_buffer`, a 16³ buffer, and answers a `RESULT_*` code. Without it nothing is found. |
| `_save_voxel_block(buffer, position_in_blocks, lod_index)` | virtual | Stores the block. The callback receives a copy it can keep. |
| `_get_used_channels_mask()` | virtual | The channels the stream stores. |
| `flush()`, `get_block_size()` | methods | The surface of `VoxelStream`. |
| `save_generator_output`, `compression_mode` | properties | Those of `VoxelStream`. |

Call `load_voxel_block`, `save_voxel_block` and `get_used_channels_mask`
from game code. The wrappers dispatch to the underscore-prefixed virtuals.
A missed load leaves the output buffer unchanged.

## Related: MagicaVoxel `.vox` import

Not a stream, but the supported way to bring external voxel models in:

- `VoxelVoxLoader.load_from_file(path, voxels, palette, dst_channel = 2)` —
    a static method, as upstream's. It reads the first model through Godot's
    file access, so `res://` and `user://` paths work, and gives `voxels` the
    model's size. With a palette, each voxel is its index and the palette
    takes the colors of the file; with `null`, each voxel is its color, in 2
    bits a component where the channel holds 8 bits and 4 where it holds 16.
    A channel of 32 or 64 bits, a channel that is none or a missing buffer
    give `ERR_INVALID_PARAMETER`; a file that cannot be opened or parsed
    gives its error code.

    ```gdscript
    var voxels := VoxelBuffer.new()
    var palette := VoxelColorPalette.new()
    if VoxelVoxLoader.load_from_file("res://models/house.vox", voxels, palette) == OK:
        print(voxels.get_size())  # the size of the first model
    ```
- `VoxelVoxLoader.supports_extension(ext)` — reports `.vox` support. This
    port's own.
- `VoxImporterPlugin` (editor plugin) additionally exposes:
    - `parse_vox_bytes(bytes)` → `PackedFloat32Array` of
      `(x, y, z, r, g, b)` per voxel from the first model.
    - `parse_vox_to_mesh(bytes)` → `ArrayMesh` built from the voxel data.

```gdscript
var plugin := VoxImporterPlugin.new()
var file := FileAccess.open("res://models/house.vox", FileAccess.READ)
var mesh := plugin.parse_vox_to_mesh(file.get_buffer(file.get_length()))
```
