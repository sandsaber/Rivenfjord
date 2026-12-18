# Streams

Choose storage according to how long the world should last. Both terrain
nodes read `stream` when they become ready. Assign it before `add_child`.
An unsupported resource raises an error and leaves the previous assignment
unchanged.

| Storage | Lifetime | What survives |
|---|---|---|
| No stream | Current terrain | Edits survive paging out and back in. |
| [Memory](#voxelstreammemory) | Shared resource | Voxel blocks and [persistent instance layers](instancing.md#persistence) survive terrain recreation. |
| [Region files](#voxelstreamregionfiles) | World directory | Saved voxel blocks survive restarting the game. |
| [Script](#voxelstreamscript) | Your implementation | Your callbacks define storage and retrieval. Requires `script-callbacks`. |

A stream gets the first chance to load each block. A missing block falls
back to the [generator](generators.md). Record the generator settings,
seed, channel depths and block library alongside your save so that newly
generated blocks still meet their saved neighbors.

```gdscript
var stream := VoxelStreamRegionFiles.new()
stream.directory = "user://world1/voxels"
var terrain := VoxelTerrain.new()
terrain.generator = VoxelGeneratorFlat.new()
terrain.stream = stream
var viewer := VoxelViewer.new()
viewer.view_distance = 32
terrain.add_child(viewer)
add_child(terrain)
```

## Stream settings

| Member | Notes |
|---|---|
| `get_block_size()` | Block size in voxels as a `Vector3`. |
| `get_used_channels_mask()` | Bitmask of the channels the stream stores. |
| `flush()` | Flush the stream. Use the terrain tracker to wait for queued saves. |
| `save_generator_output` | `false` by default. Enable to cache generated blocks in the stream. This can increase save size even without edits. |
| `compression_mode` | Use `VoxelBlockSerializer` constants for none (0), LZ4 (1, default) or Zstd (2). Mode 2 requires the `zstd` Cargo feature. |
| `RESULT_ERROR`, `RESULT_BLOCK_FOUND`, `RESULT_BLOCK_NOT_FOUND` | What `load_voxel_block` returns. |

## Saving edits

Both terrains queue voxel writes on the serial I/O lane. Each call to
`save_modified_blocks()` captures the current revisions and returns a
`VoxelSaveCompletionTracker`. Wait for the tracker before reopening the same
world. A second request with no new revisions may complete immediately even
if the first request is still in flight.

```gdscript
var terrain: VoxelTerrain = $Terrain
var ticket := terrain.save_modified_blocks()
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
It returns `false` on failure. Exiting the tree also attempts to drain
queued writes. To test a save, reopen the directory using a new terrain and
read a known [edited voxel](editing.md#editing-the-live-terrain) once loaded.

## VoxelStreamMemory

Keep a reference to the stream when replacing a terrain. The resource
stores compressed voxel blocks in memory. The default is LZ4. Persistent instancer layers
are held separately with full-precision transforms. `clear()` removes both.

| Member | Kind | Notes |
|---|---|---|
| `get_block_count()` | method | Number of blocks currently stored. |
| `clear()` | method | Drop all stored blocks. |
| `save_voxel_block(buffer, position_in_blocks, lod_index)` | method | Store a block at a position. |
| `load_voxel_block(out_buffer, position_in_blocks, lod_index)` | method | Load one, answering a `RESULT_*` code. |
| `artificial_save_latency_usec` | property | `0`. Adds a delay per save to simulate a slow drive. |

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
covers `1 << region_size_po2` blocks along each axis. A new Rivenfjord world
uses `lod<N>/`. Existing worlds using `regions/lod<N>/` are detected on
open. Use a matching block size and channel depths. The nested layout check
uses Rust-generated fixtures. It does not certify every external C++ world.

### Recovering a failed block write

New region files are written in VXR v3, which earlier builds and the C++
module write and read as well. Adding a block or overwriting one with
the same number of sectors temporarily appends an undo record. If the
write fails, the stream keeps serving the previously committed block.
The next write, explicit flush or close retries the rollback. Leave the
file intact and reopen it with this version before using older tools.

Growing or shrinking a block stages the revised region beside the original
and then renames it. Reserve space for a second copy of the largest active
region. A full drive can prevent even a small edit from being saved.
Keep one writer process per world. These checks cover rejected and partial
writes. They do not guarantee durability after power loss or a single atomic
transaction spanning terrain and game-specific files.

### Damaged files

A file of VXR v4 is read as well. It differs from v3 by what follows the
palette of its header, or the byte that says there is none: one `uint32`,
a CRC-32C over the bytes from the version to there, which state the
format of every block, and a table of one `uint32` per block slot before
the block table, each a CRC-32C over the payload bytes of the block in
that slot up to the length it announces. A header that does not match its
sum is refused as corrupt data (`header checksum mismatch`) before any of
its values is used, so a flipped bit in the block size, the region size, a
channel depth or the sector size cannot pass for another valid format. A
block whose payload does not match its sum is refused the same way
(`block (x, y, z) checksum mismatch`, the block within its region) before
a byte of it is decoded, so damage that the decoder would otherwise take
for other voxels is not loaded. The block table is under no sum, and a
file cut inside the table of sums is not opened. This build writes v3 and
keeps v4 when it writes into such a file: a block saved there is saved
under its sum. The sums find damage, as a failing drive or a broken copy
leaves it. They are not a signature: bytes changed on purpose under
recalculated sums are not detected.

The sum of a block is paid when the block is read, on a thread of the
paging. A block of 16³ voxels of the demo's fjord in LZ4, 6771 bytes,
takes 2.95 µs from a file of v4 in memory and 3.28 to 3.29 µs through a
file, where v3 takes 1.09 to 1.10 µs and 1.39 to 1.40 µs (on an AMD Ryzen
AI Max+ 395; `read_time_of_a_block_in_version_3_and_in_version_4` under
`--release` prints them). That is about 1.9 µs more a block, next to the
42.6 µs a block task of generation, assembly and meshing took in
`block_task_bench` (commit 19ced249): about 4% of a block's way to a
mesh. Reading v3 is as fast as before the table of sums: 1.11 to 1.13 µs
and 1.40 to 1.43 µs on commit d7bf96ee. Only a world of v4 pays: this
build writes no file of v4.

The format keeps CRC-32C over the whole payload, which a faster hash does
not equal: it finds every flipped bit, every run of up to 32 bits and
every odd number of flipped bits. The sum can be made faster later without
changing the format. A read of v4 within 5% of v3 is not within reach of
any CRC-32C over the whole payload: 0.07 µs for 6771 bytes is about
100 GB/s, where the table-driven sum of this build takes 3.7 GB/s and the
`crc32` instruction of the processor 10.1 GB/s. The instruction needs
`unsafe` in the core or a dependency, which is for the owner of the
repository to decide.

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
| `directory` | string | `""` | Folder where region files are stored. Created on first save. An unset path prevents saves. Use a writable `user://` directory for exported games. |
| `region_size_po2` | int | `5` (32 blocks/axis) | Exponent of the region edge length in blocks. |
| `sector_size` | int | `512` | On-disk sector size in bytes. |
| `block_size_po2` | int | `4` (16³ voxels) | Saved blocks must match this size. Terrain paging uses 16³ blocks. |
| `compression_mode` | int | `COMPRESSION_LZ4` (1) | How blocks are written. Mode 2 requires the optional `zstd` feature. |
| `save_generator_output` | bool | `false` | Also store generator results. |

Files use `lod<N>/r.<x>.<y>.<z>.vxr` with region coordinates. Missing
files and absent blocks allow generation. A corrupt file raises an error.

## VoxelStreamSQLite

`VoxelStreamSQLite` only stores `database_path` and checks for a `.db`
suffix with `has_valid_extension()`. Neither terrain accepts this resource.
Use region files for built-in disk storage.

## VoxelStreamScript

Build with `cargo build -p voxel-gdext --features script-callbacks` in
`rust/`, then [install the resulting library](setup/loading_in_godot.md).
Paging workers can access the same dictionary concurrently. Lock both reads
and writes, key entries by block coordinates **and LOD**, and treat stored
buffers as immutable.

This in-memory example saves just the SDF channel. Add the other channels
and metadata your game needs before using it for a complete world.

```gdscript
extends VoxelStreamScript

var mutex := Mutex.new()
var blocks := {}

func _load_voxel_block(out_buffer: VoxelBuffer, position_in_blocks: Vector3i, lod_index: int) -> int:
    var key := Vector4i(position_in_blocks.x, position_in_blocks.y, position_in_blocks.z, lod_index)
    mutex.lock()
    var stored: VoxelBuffer = blocks.get(key)
    mutex.unlock()
    if stored == null:
        return RESULT_BLOCK_NOT_FOUND
    if stored.get_size() != out_buffer.get_size():
        return RESULT_ERROR
    out_buffer.copy_channel_from(stored, VoxelBuffer.CHANNEL_SDF)
    return RESULT_BLOCK_FOUND

func _save_voxel_block(buffer: VoxelBuffer, position_in_blocks: Vector3i, lod_index: int) -> void:
    var key := Vector4i(position_in_blocks.x, position_in_blocks.y, position_in_blocks.z, lod_index)
    mutex.lock()
    blocks[key] = buffer
    mutex.unlock()

func _get_used_channels_mask() -> int:
    return 1 << VoxelBuffer.CHANNEL_SDF
```

| Member | Kind | Notes |
|---|---|---|
| `_load_voxel_block(out_buffer, position_in_blocks, lod_index)` | virtual | Fills `out_buffer`, a 16³ buffer, and answers a `RESULT_*` code. Without it nothing is found. |
| `_save_voxel_block(buffer, position_in_blocks, lod_index)` | virtual | Stores the block. The callback receives a copy it can keep. |
| `_get_used_channels_mask()` | virtual | The channels the stream stores. |
| `flush()`, `get_block_size()` | methods | Common stream operations. |
| `save_generator_output`, `compression_mode` | properties | The script controls the actual encoding. |

Call `load_voxel_block`, `save_voxel_block` and `get_used_channels_mask`
from game code. The wrappers dispatch to the underscore-prefixed virtuals.
A missed load leaves the output buffer unchanged.

<a id="related-magicavoxel-vox-import"></a>

## Import a MagicaVoxel model

`VoxelVoxLoader.load_from_file` reads the first model into a `VoxelBuffer`
and replaces its size and contents. It ignores model transforms. Both
`res://` and `user://` paths work. With a palette, the default color
channel holds indices for [VoxelMesherCubes](meshers.md#voxelmeshercubes).

```gdscript
var voxels := VoxelBuffer.new()
var palette := VoxelColorPalette.new()
var error := VoxelVoxLoader.load_from_file("res://models/house.vox", voxels, palette)
if error == OK:
    print(voxels.get_size())
else:
    push_error(error_string(error))
```

Pass `null` for the palette to store raw colors at two bits per component
in an 8-bit channel or four in a 16-bit channel. The optional fourth
argument selects the channel. A missing buffer, invalid channel or
unsupported depth returns `ERR_INVALID_PARAMETER`. To check a suffix, call
`VoxelVoxLoader.new().supports_extension("vox")` without a leading dot.

In editor tools, `VoxImporterPlugin.parse_vox_bytes(bytes)` returns packed
`(x, y, z, r, g, b)` floats per voxel of the first model.
`parse_vox_to_mesh(bytes)` builds an `ArrayMesh`.
