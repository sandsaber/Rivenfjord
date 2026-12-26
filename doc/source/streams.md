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

## Demo saves

Close the scene before copying its files. Use Godot’s project data
directory for the demo. The paths below are relative to its `user://`
root. A terrain stream alone cannot reconstruct a complete game save.

| Scene | Back up together |
| --- | --- |
| [Fjord and fortress](demo.md#saves-and-repeatable-checks) | The entire `fjord-v1/` folder, or `fjord-interiors/` when launched with `--interiors`. This includes regions, save logs and alternating world metadata. |
| [Deep Shift](demos/deep-shift.md) | Both `deep-shift-play.0` and `deep-shift-play.1` when present. Each generation binds the page records and hydraulic header to one tick. |
| [Underflow](demos/underflow.md) | The `underflow` file, including transfers between floors. |
| [Rift](demos/rift.md) | The `cave-water.bin` file. Water regions outlive their visible terrain pages. |

The gold vein, lake expedition and cart run start fresh. The
[server recovery tests](multiplayer.md#mine-contact-recovery) use
their own disposable directories.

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

### Uncertain writes

A panic after entering a storage call can leave its result unknown.
Both terrain nodes expose `get_indeterminate_persistence()`. An empty
dictionary means there is no such call. Otherwise it contains a temporary
`ticket`, an `operation` (`save` or `flush`) and a decimal string
`generation`. A save also reports block `position`, `lod` and `revision`.

Check the backing store before calling
`resolve_indeterminate_persistence(ticket, decision)`. Use `"retry"` if
the operation did not happen or can be safely repeated. Use `"confirm"`
only with independent evidence that this write or checkpoint succeeded.
A missing undo record alone proves neither outcome. A wrong confirmation
can lose data. A stale ticket returns false. After resolution, check for
other uncertain operations and repeat the original `flush_pending_saves()`
or `shutdown_and_flush()`. Keep the terrain alive until that succeeds.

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
open, and a world whose `meta.vxrm` is missing keeps the layout its region
files name. A terrain without a `format` takes the channel depths the world
was saved with. One with a `format` of other depths, or a world of other
than 16³ blocks, stops the terrain from starting. The nested layout check
uses Rust-generated fixtures. It does not certify every external C++ world.

### Learning about a world that does not load

Both terrains print these failures and tell scripts with a signal:

- `stream_refused(reason)`: the terrain did not start, because the world has
  another block size or other channel depths. The signal comes at the end of
  the frame, so a parent can connect to it in its own `_ready`.
- `block_load_failed(position, lod_index, reason)`: a block could not be read.
  The terrain tries a block 11 times before it gives it up, so an error that
  passes tells nothing. The block stays missing, and the others load and
  save. A block whose metadata cannot be read is loaded without it and
  reported too. Each block is reported once, until a load of it succeeds.

```gdscript
terrain.block_load_failed.connect(func(position, lod_index, reason):
    push_warning("Block %s of level %d is damaged: %s" % [position, lod_index, reason]))
```

### Recovering a failed block write

New region files are written in VXR v3, which earlier builds and the C++
module write and read as well, unless `block_checksums` is on (see
[Writing version 4](#writing-version-4)). Adding a block or overwriting one
with the same number of sectors temporarily appends an undo record. If the
write fails, the stream keeps serving the previously committed block.
The next write, explicit flush or close retries the rollback, by a stream
through which its process writes the world; one that only reads writes
nothing. Leave the file intact and reopen it with this version before
using older tools.

Growing or shrinking a block stages the revised region beside the original
and then renames it. Reserve space for a second copy of the largest active
region. A full drive can prevent even a small edit from being saved.
The stream keeps one writer process per world (see
[One writer per world](#one-writer-per-world)). These checks cover rejected
and partial writes. They do not guarantee durability after power loss or a
single atomic transaction spanning terrain and game-specific files.

### One commit with your own save file

A game keeps more than voxels: the player, the inventory, the objects. A
terrain writes a block at a save, and also when the block unloads. A game
that is killed later opens its last save file over ground that is newer.

`open_saves()` holds every block back until the game commits it. The commit
is the rename of the game's own file, so both are from one save or neither.
Number the saves from 1 and keep two files, so that a write cannot damage
the last good one.

```gdscript
# At the start, before terrain.set_stream(stream). Without a file: 0, -1.
var found := stream.open_saves(save.number, save.get("blocks", -1), false)

# At a save.
var tracker := terrain.save_modified_blocks()
var state := collect_game_state()
while not tracker.is_complete():
	await get_tree().process_frame
state.number = save.number + 1
state.blocks = stream.prepare_save()
if state.blocks >= 0 and write_and_rename(state):
	save = state
	stream.commit_save(state.number)
```

| Method | Use |
|---|---|
| `open_saves(number, blocks, keep_uncommitted)` | Starts to hold blocks back. Pass the number of the save file you found and the count in it. Pass -1 as the count for a file without one. |
| `prepare_save()` | Closes the blocks of the next save. Returns their count for your file, or -1. If you could not write the file, call it again for the next try. |
| `commit_save(number)` | Your file is in place. A thread moves the blocks into the region files. |

`open_saves()` returns `OK` when the ground is from the save you asked for.
`ERR_DOES_NOT_EXIST` means that the region files are already past it, for
example because the newest save file is damaged and you fell back to the one
before. `ERR_FILE_CORRUPT` means that blocks of the save are missing. After
`ERR_CANT_OPEN` nothing is held back and the stream saves as it did before.
The same goes for `ERR_ALREADY_IN_USE`: another stream of your game has
this world.

The blocks wait in `save-<number>.log` in the world folder. A game killed
after its rename gets them into the region files at the next
`open_saves()`. The log of a save without a commit is dropped there, and so
is ground dug since the last save. If your newest save file cannot be read,
pass `true` as `keep_uncommitted`: the log may belong to it and stays as
`save-<number>.log.kept`.

The region files keep their format. After a normal exit no log is left, and
a build without this feature reads the world as any other. After a kill it
does not know the log and shows the ground of the save before.

Call `open_saves()` before the terrain takes the stream, and do not
change the properties of the stream after it. Both give the terrain another
stream, and its blocks do not wait.

### One writer per world

A process that saves into a directory holds it until it closes the stream.
At its first save the stream takes an exclusive lock on an empty
`world.lock` file beside the region files (`flock` on Unix, `LockFileEx` on
Windows). A second process that saves into the same directory writes
nothing and gets
`stream I/O error: world locked: another process writes <directory>: its lock <file> is held`,
where before the two allocated the same sectors of one `.vxr` file and no
block of that file could be read again. The lock goes when the stream and
the region files it opened for writing have closed, and with the process
when it ends, so a server that was killed does not keep its world. A file
system that refuses the lock refuses the save the same way, with its own
error: a world is not written without the lock. A target that has neither
`flock` nor `LockFileEx`, such as WebAssembly, takes no lock at all: there
two contexts of one origin write a world unguarded.

A process that takes the world has its region files read again. Those it
had open were opened while another process could write the world, and a
save through one of them cut the file back to where the table the process
had read ended, and with it the blocks the other process had saved after.
From taking the world on, the next save or load through such a file reads
it again, so a process that read a world, lost it to another that wrote,
and then saves keeps every block that other saved.

A process that only loads takes no lock, is not locked out, and writes
nothing, not even when it flushes. It reads each region file by the table
it read when it opened the file: a block another process adds to the file
afterwards is not found by it until the file is opened again, and a block
that process overwrites is read as the file holds it at that moment. A
read that meets a write is guarded by nothing but the checks of the file,
its sums where it is of v4. In one process the terrains over a directory
share the lock, and each region file is opened once for all of them. A
world laid out by the C++ module, with its regions under `regions/`, has
its lock file there, and that directory opened as a world of its own is
the same lock. Do not delete `world.lock` while a world is open. The file
stays after the world is closed; it is empty, and copying it copies
nothing. `flock` is not guaranteed on NFS and other network file systems:
keep a world on a local disk.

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
for other voxels is not loaded. The block table is under no sum, and its
damage is answered by what the table says: an entry that gives a block no
sector, one past the end of the file or over another block keeps the file
from opening, and a block longer than the sectors of its entry is refused.
One entry is a flipped bit from empty: that of a block in the first sector
whose size is a power of two sectors, which would then read as never
saved. Where a slot of v4 has no entry while the table of sums keeps a sum
for it, and a block under that sum lies where no entry points, the block
is refused as corrupt data (`block table entry of (x, y, z) is lost`)
until a block is saved into the slot, where its block is whole before the
first block an entry names (see below). The undo record of an overwrite
names the entry its slot had: where the table holds another, or none, the
entry was damaged after the record was written, and the slot is refused
whatever follows. A file cut inside the table of sums is not opened. A
block saved into such a file is saved under its sum. The sums find damage,
as a failing drive or a broken copy leaves it. They are not a signature:
bytes changed on purpose under recalculated sums are not detected.

While a region has a known lost entry, conversion and saves to other slots
fail to preserve the remaining data. Back up the region before repairing
the affected slot. If several entries are lost, restore a known good copy.

`single_bit_flips_in_a_file_of_version_3_or_4_are_refused_or_change_nothing` in
`voxel-core` flips every bit of every significant byte of such a file
(`cargo test -p voxel-core single_bit_flips`, with or without
`--release`; it prints its counts without `--nocapture`): the version, the
format, the palette and the sum of the header, both tables, the length and
the payload of ten blocks of one to eleven sectors in LZ4 and not, three of
them saved over and two slots empty, and the undo record. It takes the file
as its saves complete and as each of six interrupted saves leaves it: an
overwrite stopped once its record stands, after its new block is written
and inside the sum of that block, and an append stopped once its record
stands, after the sum of its new block and inside the entry of its slot,
and an overwrite stopped inside its record, its backup in the file and its
footer not. Then a file with one block, whole and under the record of its
own overwrite: no entry names a block there once the entry of that block
is lost. And the whole file with the padding of its last sector omitted,
as an older writer leaves it. Every flip is refused with an error or
changes nothing a read answers; none changes a block or the palette
without an error. The zero padding of a sector is left out: damage there
changes nothing a read answers, and neither does a flip in the entry or
the sum of an empty slot.

A file of v3 has the bits of its record flipped too, in the states where a
record of a save stands: v3 protects its undo record alone, by the hash of
its footer over the words of the record and the backup it holds, and every
flip in the record is refused or changes nothing a read answers. The rest
of a file of v3 — its format and palette, its block table and every
payload — is under no sum: the sums of the header and of the blocks exist
only in v4, and a flipped bit in a block of v3 can give another block
without an error.

Two states of an interrupted save are not in that count, and a flipped bit
in their undo record is answered by no error. An overwrite that has written
its new block and its sum, but not yet cut its record away, reads as a
finished save once the record is damaged: the new block is served where
the intact file serves the old one until its rollback. An append that has
written the entry of its slot, with its record still standing, shows its
block once the record is damaged, where the intact file hides it. In both
the block served is one the file keeps under its sum; no damaged byte is
read. A damaged record cannot be told from one a crash left half written,
which must be ignored for the committed blocks to stay readable, so
answering it with an error is a change to how a save commits. In a file of
v3 an overwrite that has written its new block over the old one is left out
for the same reason, and v3 has no sum under which to refuse the new block.

A lost entry is found where its block is whole before the first block an
entry names, whatever follows the last sector. Where no entry names a
block at all, the file must end where the sectors of the block in its
first sector end, or a record must stand behind it: an append that stopped
leaves a block there with a record after it. So a file of one block keeps
a lost entry from being found while bytes that no whole record accounts for
follow its block, as a crash half way through a record leaves, until the
next save into the region cuts them away.

### Writing version 4

`block_checksums` is off by default. A new region file is then of v3, and
a file of v3 stays one. With it on, the stream writes v4: a region file it
creates is of v4 from its start, and a file of v3 becomes one at the first
save into it. The changed file is built beside the original and renamed
into place, so it changes whole or not at all: a save that fails on the way
leaves the file as it was, of v3 and readable. The format, the palette and
every sector are the same bytes; what the file gains is the sum of its
header and a sum per block, each taken over the bytes the file holds. A
block damaged while the file was of v3 therefore passes as saved. To read
a world changes none of it, and only the regions saved into change.

**Earlier builds of this port and the upstream C++ module cannot read a
file of v4**, and turning `block_checksums` off does not change a file
back. Back up a world before turning the switch on.

The undo record of a file of v4 carries the sum its slot was under before
the save began. While the record stands the block is read under that sum,
and the rollback puts the block and its sum back together: a block that was
damaged before it was overwritten stays refused.

The sum of a block is paid when the block is read, on a thread of the
paging. A block of 16³ voxels of the demo's fjord in LZ4, 6771 bytes,
takes 2.95 µs from a file of v4 in memory and 3.28 to 3.29 µs through a
file, where v3 takes 1.09 to 1.10 µs and 1.39 to 1.40 µs (on an AMD Ryzen
AI Max+ 395; `read_time_of_a_block_in_version_3_and_in_version_4` under
`--release` prints them). That is about 1.9 µs more a block, next to the
42.6 µs a block task of generation, assembly and meshing took in
`block_task_bench` (commit ad2c23caf): about 4% of a block's way to a
mesh. Reading v3 is as fast as before the table of sums: 1.11 to 1.13 µs
and 1.40 to 1.43 µs on commit 6b922ba4e. Only a world written under
`block_checksums` pays.

A save pays as well: the sum of the payload is taken before the block is
written, and goes into the table before the save is complete. The same
block saved over its slot through a file takes 12.66 to 12.78 µs in v3 and
14.75 to 14.87 µs in v4 (`save_time_of_a_block_in_version_3_and_in_version_4`
under `--release`): about 2.1 µs more a save, 17%, of which about 1.8 µs is
the sum and the rest the write of it. A region of 4³ blocks, 64 blocks in
146 708 bytes, becomes v4 at its first save, which takes 0.10 to 0.14 ms
for that one save (`time_of_the_change_of_a_region_of_4_to_version_4`).

The format keeps CRC-32C over the whole payload, which a faster hash does
not equal: it finds every flipped bit, every run of up to 32 bits and
every odd number of flipped bits. The sum can be made faster later without
changing the format. Neither a read nor a save of v4 within 5% of v3 is
within reach of any CRC-32C over the whole payload: 0.07 µs for 6771 bytes
is about 100 GB/s for a read, and 0.64 µs about 10.6 GB/s for a save, where
the table-driven sum of this build takes 3.7 GB/s and the `crc32`
instruction of the processor 10.1 GB/s. The instruction needs `unsafe` in
the core or a dependency, which is for the owner of the repository to
decide.

### Converting a world

Close all terrains and other streams using the directory, including in
other processes: the converter takes the world for writing as a save does,
and a process that has it makes the conversion fail with the message of a
locked world. Back up the world before changing its layout. Call
`stream.convert_files({"region_size_po2": 4, "sector_size": 1024})` to
rewrite the region layout. With an unchanged block size, the converter
copies compressed payloads verbatim, including custom metadata. Add
`"block_size_po2": 3` to split 16³ blocks into 8³ blocks, or use `4` to
merge them back. Resizing preserves per-voxel metadata and fills missing
parts of merged blocks with channel defaults. It refuses to redistribute
block-level or undecodable metadata. Terrain paging expects 16³ blocks.

A conversion keeps the sums a world has: a region that takes a block from
a file of v4 is of v4, so no layout change takes them off. With
`block_checksums` on, every region of the converted world is of v4.

The converter stages files in `.voxel-conversion/` and rolls back failed moves.
If interrupted, preserve that directory and the remaining world files for
recovery. The stream refuses to open an unfinished conversion. A process
that only reads takes no lock, so do not read a world while it is
converted: until the last file is moved back such a process finds no
region file, and then a `meta.vxrm` that does not fit the new files.

| Property | Type | Default | Notes |
|---|---|---|---|
| `directory` | string | `""` | Folder where region files are stored. Created on first save. An unset path prevents saves. Use a writable `user://` directory for exported games. |
| `region_size_po2` | int | `5` (32 blocks/axis) | Exponent of the region edge length in blocks. |
| `sector_size` | int | `512` | On-disk sector size in bytes. |
| `block_size_po2` | int | `4` (16³ voxels) | Saved blocks must match this size. Terrain paging uses 16³ blocks. |
| `compression_mode` | int | `COMPRESSION_LZ4` (1) | How blocks are written. Mode 2 requires the optional `zstd` feature. |
| `save_generator_output` | bool | `false` | Also store generator results. |
| `block_checksums` | bool | `false` | Write region files as VXR v4, under a sum of the header and one per block; a file of v3 becomes v4 at its first save. Earlier builds and the C++ module cannot read them, and the change does not undo. |

Files use `lod<N>/r.<x>.<y>.<z>.vxr` with region coordinates, and the empty
`world.lock` beside them. Missing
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

The terrain refuses to acknowledge writes without a `_save_voxel_block`
implementation. Its upstream return type is `void`. A synchronous writer
must finish before it returns. A buffered or fallible writer should also
implement the Rivenfjord callback `func _flush() -> bool`. Return `true`
only after committing the pending writes. On failure retain the pending
data for retry and return `false`. A terrain checkpoint can run on a worker.
Do not access scene nodes or wait for the main thread in either callback.
The public `flush()` wrapper calls `_flush()` when present. Its own return
type remains `void`.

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
and replaces its size and contents. It ignores model transforms. Of the
scene graph it takes the one node no other names as the root, as upstream
does, and refuses a file whose only root node has id −1 as upstream does:
the id is upstream's mark of no root. Where two nodes are named by none,
the file is refused whatever their ids; upstream's answer there depends on
the order of its map. Every scene-graph node, and every layer, keeps the
attributes the file gives it, an `nSHP` node its own next to the per-model
ones, though the loader itself surfaces only the model and the palette, as
upstream does.
Both `res://` and `user://` paths work. With a
palette, the default color channel holds indices for
[VoxelMesherCubes](meshers.md#voxelmeshercubes).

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
