# Storage and memory — survey

Branch `poc_new_math_formula` at `97a074e5`, read on 2026-12-25. Nothing
was built or run for this note, as the ask says: no `cargo`, no Godot, no
script of the repository. Every number below is either quoted from a
document at the build that document names, or counted from code; each one
says which. Shares of a frame are this note's arithmetic on a 16.67 ms
frame (60 fps).

Paths are from the root of the repository. `K` is the release gate's
emulation of a weak machine — one CPU on two cores, `MemoryMax=2G`, no
renderer, under `--max-fps 60` (`rust/docs/RELEASE_GATE.md:10-17`) — and
is a quota on a fast desktop: it has no slow memory and no slow drive.
The only record on real weak hardware is a Galaxy A16 5G (Exynos 1330:
2 Cortex-A78 at 2.40 GHz, 6 Cortex-A55 at 2.00 GHz, 3.5 GB of memory,
Mali-G68), build `a3a0e292` (`rust/docs/benchmarks/android-1/README.md:14-18`).

The survey of [paging](paging.md) covers who calls the storage from the
terrain and how often; this note stays with what the storage and the
streams themselves cost.

## Summary

In a steady frame the storage is a small share of the owner thread and is
not what limits the engine today. On K the four owner phases together
took 438–445 ms over 600 frames, 0.73 ms a frame or 4.4 % of a frame, of
which "telling the blocks apart and committing" is 302–305 ms (0.50 ms a
frame) and "taking back what the workers finished" 108–111 ms
(`rust/docs/COAST_BENCH.md:808-815`; the paragraph names neither the
machine nor the build, it follows the rows of K). What limits a frame on
the one real weak device is elsewhere: at `low` the GPU takes 32–34 ms of
a 44.5 ms frame and "the frame at `low` is the work of the main thread
between the frames, which this record does not break down"
(`rust/docs/benchmarks/android-1/README.md:88`, `:179-185`).

Where the storage does bind is in three places, and none is measured on
slow hardware. **I/O on the save path**: a block is saved by one
synchronous journaled sequence — read the old slot, write the undo
record, flush, write the block and its sum, flush, truncate — on the one
serial lane, and the codec is a small part of it: 64.2 µs for a save
through a file against 5.2 µs for the codec on an M5 Pro
(`rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv:65,69`). **The owner
thread on an edit**: each edited block is deep-copied twice on the main
thread and then compared channel by channel
(`rust/voxel-core/src/storage/voxel_data.rs:2083`, `:2121`). **Memory**:
glibc's arenas kept 148.5–166.8 MiB of RSS in the endurance workload
(`rust/docs/COAST_BENCH.md:1306-1307`), the voxel memory pool exists and
is wired into nothing, and on the A16 the native heap is 342–388 MiB of a
3.5 GB device (`rust/docs/benchmarks/android-1/README.md:163-175`).

The research metric — voxels served a frame — is in no measure. The only
figure that can be derived is from a fast flight on the 32-thread
desktop: 751 blocks loaded and 383 meshes built a second
(`rust/docs/benchmarks/README.md:118-119`), which is 3.08 M voxels loaded
a second, 51 k a frame at 60 Hz — with eight workers and a view distance
of 192 (`:143-144`), not a weak machine. The voxels a mesh gathers cannot
be derived from it: a 16³ mesh block gathers 19³ and a 32³ one 35³, and
the record does not say which the flight built.

## Hot spots

More expensive first. "Counted" means read from the code, not measured.
"Derived" is this note's arithmetic and says from what.

| # | Where | What | Cost | Source |
|---|---|---|---|---|
| 1 | `rust/voxel-core/src/streams/region/region_file.rs:1212` | A block is saved by one synchronous journaled sequence of file operations; the save journal parks an uncompressed copy of every block | 64.2 µs a save through a file against 5.2 µs for the codec on an M5 Pro (12×); 141 µs a block in a 4³ region with its flush; 354 µs a block in the server; on the A16 one breach saves in 0.50–6.49 ms and reloads in 37.46–47.48 ms | `streams/region_block/save_block_lz4`, `streams/region_4/save_all_lz4`, `streams/block_codec/serialize_compress_lz4` in `cpu.csv:65,67,69` (5aadcd97); `rust/docs/RELEASE_GATE.md:414`; `rust/docs/TOWER_STORAGE.md:77-78` (e64b7752) |
| 2 | `rust/voxel-core/src/storage/voxel_memory_pool.rs:41` | Every channel that materialises is a fresh `malloc`, every release a `free`: the pool is used by a test and by nothing else; glibc gives each thread arenas it never hands back | RSS 148.5–166.8 MiB lower with `MALLOC_ARENA_MAX=2`, at p99 +3.2 to +8.9 % in three workloads; Rust heap 65.6–68.5 MiB, about 8,800 live allocations | `rust/docs/COAST_BENCH.md:1184-1189`, `:1211-1213`, `:1306-1307`, `:1338-1367` (f7a59eb3); grep on this checkout for `Allocator::Pool`, `VoxelMemoryPool::new`, `with_pool(` |
| 3 | `rust/voxel-core/src/storage/voxel_data.rs:2083` | An edit deep-copies each edited block twice on the owner thread and compares all channels; the LOD cascade and the smooth brush read and write voxel by voxel | 3.33 µs to write and 2.57 µs to read a 16³ block on an M5 Pro; a stroke shows in 2 frames (33 ms) on K, and where the rest of its time goes is not decided | `packed_array/voxel_access/set_voxel 16³ block`, `…/get_voxel_f 16³ block` in `cpu.csv:62-63`; `rust/docs/RELEASE_GATE.md:46`; `rust/docs/COAST_BENCH.md:905-907` |
| 4 | `rust/voxel-core/src/streams/block_serializer.rs:584` | The codec works through fresh buffers: one for the raw bytes, one for the LZ4 output, one for the payload, one per channel, each zero-filled before it is overwritten; the LZ4 is the pure-Rust `safe` codec, the sum a table CRC-32C | 5.2 µs to compress and 1.21 µs to read a 16³ block on an M5 Pro; version 4 costs 1.9 µs more a block read and 2.1 µs more a save than version 3 on the Ryzen desktop | `streams/block_codec/*`, `streams/region_block/load_block_lz4`, `streams/region_4/load_all_lz4` in `cpu.csv:64,66,68`; `doc/source/streams.md:276-296` (d7a1a057) |
| 5 | `rust/voxel-core/src/storage/voxel_data_map.rs:13` | Two SipHash hash maps keyed by position per LOD; a gather holds the map's read lock for its whole copy; the commit fence holds the write lock across the terrain's publication; every waiting mesh block polls 27 lookups a tick | The owner phases that walk the maps are 0.73 ms a frame on K; the assembly of a block is 2.55 µs, 6.0 % of the 42.68 µs block on the desktop; the lock waits are in no measure | `rust/docs/COAST_BENCH.md:808-815`; `rust/docs/RELEASE_GATE.md:147-158`; `rust/voxel-core/benches/block_task_bench.rs:374-376` |
| 6 | `rust/voxel-core/src/meshers/mesh_block_task.rs:502` | Every mesh task makes a new padded buffer, resets it twice, and materialises each used channel by `malloc`; 27 regions a channel are copied in | `block_task/parts/gather_16` 11.6 µs with the generator in it, 3.3 µs of it the copies; `single/sphere_16_halo` 24.3 µs a block on an M5 Pro, not measured on a quiet host | `cpu.csv:6,8`; `rust/docs/RELEASE_GATE.md:156-158`, `:691-696` |
| 7 | `rust/voxel-core/src/terrain/voxel_terrain_core.rs:117` | Resident mesh arrays are kept by default: 7.8–28.6 MB on K; releasing them is paid back in re-meshing when the viewer returns | 7 785 728 / 10 201 856 / 28 626 944 / 28 626 944 bytes after the arrival, teleport, flight and step back; released: 61 meshes and 20.2–20.5 ms of publication on the step back against 8 and 6.2–6.5 | `rust/docs/RELEASE_GATE.md:55`, `:596-612`; `rust/docs/COAST_BENCH.md:543-546` |
| 8 | `rust/voxel-core/src/destruction/field.rs:12` | Edit pages of 2,048 samples are copied whole on first write and carry a 144-byte block of hash keys; a template read goes through a dictionary of 8-sample blocks | The 22 unique arrays of 55 tower parts take 689,020 bytes against 1,775,044 dense (−61.2 %); PurrHash kept 19,584 bytes of keys for 136 pages that matched nothing and lost the first lookup and the two-round median to XXH3 on all three devices | `rust/docs/TOWER_STORAGE.md:35-40`; `research/PURRHASH.md:25-37` (7e995312) |

### 1. The save path

`RegionFile::save_block` serialises and compresses the block into a new
`Vec` and hands it to `save_block_payload`
(`rust/voxel-core/src/streams/region/region_file.rs:1139-1159`). For a
block that already has a slot, `journal_block` (`:1212-1292`) then:

- reads the whole old slot back into a fresh `backup` (`:1238-1245`);
- extends the file by the slot and a footer, writes the backup as the
  undo record and the footer, and **flushes** (`:1249-1258`);
- seeks to the block, writes the payload and its sum, and **flushes**
  again (`:1265-1274`);
- truncates the undo record away (`:1275`).

A block that changes its sector count is rewritten through
`resize_block`, which replaces the whole file through a 64 KiB scratch
buffer (`:1296-1363`). A load reads the size and the payload into a fresh
`Vec`, zero-filled, sums it with `crc32c` and only then decompresses
(`:1086-1134`).

What that costs, measured:

| Measure | Where | Number |
|---|---|---|
| Codec alone, 16³ block, M5 Pro | `streams/block_codec/serialize_compress_lz4` | 5.22 µs |
| A save through a region file, M5 Pro | `streams/region_block/save_block_lz4` | 64.2 µs |
| 64 blocks into a new region file with its flush, M5 Pro | `streams/region_4/save_all_lz4` | 9.03 ms, 141 µs a block |
| A read through a file, version 3 / version 4, Ryzen AI Max+ 395 | `doc/source/streams.md:276-284` | 1.39–1.40 / 3.28–3.29 µs |
| A save through a file, version 3 / version 4 | `doc/source/streams.md:289-294` | 12.66–12.78 / 14.75–14.87 µs |
| 18 blocks saved in the headless server | `rust/docs/RELEASE_GATE.md:414` | 6,373 µs, 354 µs a block |
| One breach saved and reloaded, A16 | `rust/docs/TOWER_STORAGE.md:77-78` | 0.50–6.49 ms and 37.46–47.48 ms |

The codec is 8 % of a save through a file on the M5 Pro (5.22 of 64.2 µs,
derived); the rest is file operations. The two timings of the region file
come from tests that print under `--release`
(`read_time_of_a_block_in_version_3_and_in_version_4`,
`save_time_of_a_block_in_version_3_and_in_version_4`,
`rust/voxel-core/src/streams/region/region_file.rs:3621`, `:3753`).

The stream keeps up to 64 region files open (`doc/source/streams.md:102-103`)
and its locks are a meta mutex under a forest lock, in that order on every
path (`rust/voxel-core/src/streams/region/region_files_stream.rs:604-608`,
`::1134-1138`).

On the terrain side every block to save is a `VoxelBuffer` parked in the
save journal — one in `active` and one more in `queued_newer` for every
edit that arrives before the last is written
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:15386-15410`). The
save task is dispatched on `TaskLane::Serial` (`:15488-15491`), one save
at a time. The server measured "edited=18" blocks for 8 strokes
(`rust/docs/RELEASE_GATE.md:411`): more than two blocks saved a stroke.

### 2. The allocator

`VoxelMemoryPool` recycles power-of-two blocks per depth
(`rust/voxel-core/src/storage/voxel_memory_pool.rs:41-49`, `:58-109`) and
`VoxelBuffer` can take one (`rust/voxel-core/src/storage/voxel_buffer.rs:503-518`).
On this checkout the only callers of `Allocator::Pool`,
`VoxelMemoryPool::new` and `with_pool(` are a test
(`rust/voxel-core/src/storage/voxel_data.rs:7503-7509`; grep over
`rust/voxel-core/src`, `rust/voxel-gdext/src` and `rust/demo`). The binding
makes its buffers with `Allocator::Default`
(`rust/voxel-gdext/src/voxel_buffer.rs:422`). So every materialised
channel of every loaded block, every gather buffer, every codec buffer and
every edit draft is a `malloc` and a `free` on the system allocator.

What is allocated for one 16³ block, counted from the code:

- **Load** (`rust/voxel-core/src/streams/block_serializer.rs:618-625`,
  `rust/voxel-core/src/streams/compressed_data.rs:152-159`,
  `block_serializer.rs:399-417`): the payload (`region_file.rs:1106-1112`),
  the decompressed bytes, and one `Vec` per materialised channel — each
  zero-filled by `resize` or `vec![value; n]` and then overwritten. Two
  allocations and one a materialised channel: three for a block that
  carries one channel, four for one with SDF and type. The fjord block of
  the region tests compresses to 6,771 bytes (`doc/source/streams.md:277`);
  how many channels it materialises this note did not check.
- **Save** (`block_serializer.rs:584-586`, `compressed_data.rs:276-289`):
  the raw bytes, the output of `lz4_flex::block::compress`, then a copy
  into the destination.
- **Gather** (hot spot 6), **edit** (hot spot 3), **a mesh task's padded
  buffer** (hot spot 6).

The bench of the lifecycle does not measure a block: it fills one channel
with one value, which stays uniform, and materialises 8 KiB once — 170 ns
(`rust/voxel-core/benches/variable_lod_bench.rs:206-214`;
`buffer_lifecycle/create + fill + compress + decompress`, `cpu.csv:10`).

Memory, measured:

| Measure | Where | Number |
|---|---|---|
| RSS, third loop, without / with `MALLOC_ARENA_MAX=2` | `rust/docs/COAST_BENCH.md:1277-1287` | 916.7–942.2 / 752.2–772.5 MiB |
| What the limit saves at the third loop | `:1306-1307` | 148.5–166.8 MiB |
| The Rust heap, counted by a diagnostic library | `:1211-1213` | 65.6–68.5 MiB, 8,790–8,818 live allocations |
| What the limit costs | `:1338-1367`, `:1394-1417` | p99 +3.2, +4.8, +8.9 % in `edit`, `debris`, `voxelize`; the mesh job of a cut +16 % |
| A16, one reading of `dumpsys meminfo` | `rust/docs/benchmarks/android-1/README.md:163-175` | PSS 609–855 MiB; native heap 342–388 MiB; graphics 179–369 MiB |

The owner decided on 20 December 2026 that nothing changes: no limit in
the demo, no `mallopt` in the extension (`rust/docs/RELEASE_GATE.md:722-725`).
The limit "is not fit" by the criteria the record set for itself
(`rust/docs/COAST_BENCH.md:1440-1444`), and what it would buy with an
intermediate count of arenas is not measured (`:1477-1480`).

### 3. The edit path on the owner thread

`prepare_box_operation` runs on the thread that calls the terrain
(`rust/voxel-core/src/storage/voxel_data.rs:2020`). For every block the
edit touches at level 0 it:

- takes a draft through `block_draft`, which deep-copies the block —
  `clone_block`, every materialised channel — under the map's read lock
  (`:2083`, `:2760-2800`, `:5809-5819`, `:2715-2720`);
- copies it a second time as `before`, writes the voxels, and finds what
  changed with `difference_bounds`, which walks every channel row by row
  (`:2120-2142`; `rust/voxel-core/src/storage/voxel_buffer.rs:1600-1697`);
- at every level above, drafts the one parent that receives the
  downscaled children once, by another deep copy; an edit selects blocks
  at level 0 only (`:579`, `:2210-2272`).

So a stroke that touches eight blocks on a terrain of four levels makes
16 whole-block copies at level 0 and 3 above, and scans the eight level-0
blocks channel by channel, on the owner thread (counted; the count of
blocks a stroke touches is the brush's). A 16³ block with SDF and type in
16 bits is 16 KiB of channels;
its `VoxelBuffer` is about 520 bytes by a count of its fields — eight
`Channel` slots of 48 bytes, a 64-byte metadata value, a 48-byte
`HashMap` (`voxel_buffer.rs:417-427`, `:455-465`) — which no build printed.

The per-voxel paths that run inside an edit:

- `downscale_to` writes each destination voxel through the closure of
  `read_write_area` and reads each source voxel through `get_voxel`, which
  dispatches on the depth and multiplies the index every time
  (`voxel_buffer.rs:1763-1812`, `:655-662`, `:2204-2207`).
- `copy_channel_converting` loops x outermost and z innermost, a stride of
  `sy·sx` elements a step in the ZXY layout (`voxel_buffer.rs:1976-1984`).
- `paste` reads and writes voxel by voxel and calls `decompress_channel`
  on every write (`voxel_buffer.rs:1393-1432`, `:667-671`).
- `try_edit_smooth` deep-copies every block under the sphere and its blur
  to read one channel, expands it to 32-bit floats, blurs, and writes it
  back voxel by voxel on the owner thread
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:4534-4596`,
  `:4631-4655`).

Other callers that deep-copy a block to learn little: `try_set_block_data`
copies it to test that it is there (`:4313`), `voxel_metadata` copies it to
read one entry (`:4731`), `for_each_voxel_metadata_in_area` copies every
block of the area (`:4783`). `prepare_resident_dirty_copies` walks every
block of every level twice to count and then copy the modified ones, but
only on an explicit flush or a shutdown
(`rust/voxel-core/src/storage/voxel_data.rs:2992-3138`;
`voxel_terrain_core.rs:13243-13260`, `:13646`, `:13889`).

Measured: `set_voxel` over a 16³ block 3.33 µs and `get_voxel_f` 2.57 µs
on an M5 Pro (`cpu.csv:62-63`), 0.81 and 0.63 ns a voxel (derived). On the
A16 the scalar noise kernel `3d_block` takes 38.5 ns a sample on an A78
and 140 ns on an A55 against 7.36 ns on the M5 Pro
(`rust/docs/benchmarks/android-1/README.md:41`;
`rust/docs/RELEASE_GATE.md:126`): 5.2× and 19× (derived). That kernel is
arithmetic, not memory, so it is an order of magnitude and no more: by it
a 4096-voxel pass is about 17 µs on an A78 and 63 µs on an A55 (derived,
not measured).

A stroke shows in 2 frames on K, 33.0–33.3 ms (`rust/docs/RELEASE_GATE.md:46`),
and "the publication of a stroke takes those few updates, and its latency
does not change with the threads of the pool: most of it is elsewhere, and
where is not decided by this probe" (`rust/docs/COAST_BENCH.md:905-907`).
On the A16 the jobs of a cut are 36 ms together — 17.3 in the pool for the
mesh, 8.3 to apply and 10.9 for the collider — and the cut is on screen
221 ms after its request (`rust/docs/benchmarks/android-1/README.md:132-139`).
None of these splits the storage's share.

### 4. The codec chain

Listed under hot spot 2 for its allocations. The codec itself:
`lz4_flex = "0.11"` with its default features, which are `std`,
`safe-encode`, `safe-decode`, `frame` and `checked-decode`
(`rust/voxel-core/Cargo.toml:17`; the crate's `Cargo.toml` in the local
registry, 0.11.6); the calls are `lz4_flex::block::compress` and
`decompress_into` (`rust/voxel-core/src/streams/compressed_data.rs:183`,
`:283`). The sum of version 4 is a table-driven CRC-32C, sixteen tables of
256 entries, sixteen bytes at a time, with no hardware instruction
(`rust/voxel-core/src/streams/region/checksum.rs:1-14`, `:25`, `:61-116`).

Measured on the Ryzen desktop (`doc/source/streams.md:276-306`,
d7a1a057): a read of version 4 costs 1.9 µs more a block than version 3,
"about 4 % of a block's way to a mesh"; a save 2.1 µs more, 17 %; the
table sum takes 3.7 GB/s where the `crc32` instruction would take about
10.6 on a save. "The sum can be made faster later without changing the
format" (`:300-303`); the owner decided on 20 December 2026 that a
hardware CRC-32C is not done (`rust/docs/RELEASE_GATE.md:726-727`).

### 5. The maps and their locks

`VoxelDataMap` is a `HashMap<Vector3i, VoxelDataBlock>` and a second
`HashMap<Vector3i, u64>` for key revisions, both with the standard hasher
(`rust/voxel-core/src/storage/voxel_data_map.rs:11-21`). `Vector3i::hash`
folds x, y and z with djb2 into one `u32` and hands that to SipHash
(`rust/voxel-core/src/math/vector3.rs:786-794`). Every read of a
revision is a second lookup (`voxel_data_map.rs:265-267`); every
`get_block_mut` counts as a change (`:227-230`), so a viewer count change
and a voxel change move the same stamp. The terrain keeps three more maps
keyed by position — mesh entries, loaded residency and loading state
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:3343-3355`) — and
makes two fresh ones for the deltas of every transaction (`:6071-6072`).

Counted, per operation under the write lock. The terrain drives the maps
through prepared transactions; `view_area` and `unview_area` have no
caller in the terrain on this checkout (a grep over `rust/voxel-core/src`
finds tests and a doc comment):

- `view_area` takes the mutation gate, a spatial write lock and the map's
  write lock, looks each block up twice to prepare and twice to apply, and
  advances every block's revision (`rust/voxel-core/src/storage/voxel_data.rs:4432-4537`).
- The commit of a prepared transaction takes the gate, the spatial write
  batches and the write lock of every level it touches, validates each
  operation with two or three lookups, applies it with two more, and hands
  the guards back alive (`:3444-3862`).
- The terrain publishes its whole draft while those guards are held:
  `publish_committed_terrain_draft` runs between
  `commit_holding_publication_fence` and `finish`
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:9876-9882`,
  `:9904`, `:10575`).

A gather takes a spatial read lock and the level map's read lock and holds
both for the copy of up to 27 regions (`rust/voxel-core/src/meshers/mesh_block_task.rs:909-923`;
`voxel_data.rs:1779-1786`, `:2898-2907`). The locks are `std`'s
(`voxel_data.rs:30-33`), so a writer that waits stops new readers from
starting: on one or two cores the owner thread's commit and the worker's
gathers take turns.

`enqueue_ready_mesh_block_tasks` asks `meshing_data_is_ready` for every
mesh block still waiting, every tick, which is up to 27 `has_block`
lookups under the read lock for each (`voxel_terrain_core.rs:16830-16852`,
`:5357-5365`; `voxel_data.rs:1840-1847`).

Measured: the four owner phases are 0.73–0.74 ms a frame on K
(`rust/docs/COAST_BENCH.md:808-815`); the idle tick of a converged
three-level terrain is 273 ns and its first tick with a new viewer 705 µs
on an M5 Pro (`variable_lod/steady_state_tick/3-LOD converged`,
`variable_lod/enter_burst_tick/3-LOD first tick`, `cpu.csv:74-75`). The
assembly of a block is 2.55 µs, 6.0 % of the block
(`rust/docs/RELEASE_GATE.md:156-158`). The waits are in no measure: the
bench of the gather "takes a `VoxelData`: the read locks the task takes on
the shared handle around that work are not in the part"
(`rust/voxel-core/benches/block_task_bench.rs:374-376`).

### 6. The gather buffer

`run_meshing` makes an empty `VoxelBuffer` for every task
(`rust/voxel-core/src/meshers/mesh_block_task.rs:502`). The gather
resizes it to the padded size, calls `configure_buffer`, which resizes it
again and releases every channel (`:983-984`;
`rust/voxel-core/src/storage/voxel_format.rs:193-207`), makes a `Vec` of
channel indices (`:985-988`), and copies each used channel of each of up
to 27 regions with `copy_channel_from_area` (`:994-1018`), which
materialises the destination channel on the first touch
(`voxel_buffer.rs:1728-1731`, `:892-909`). A transvoxel buffer of a 16³
mesh block is 19³ = 6,859 voxels, 13.7 KiB in 16 bits; of a 32³ mesh block
35³ = 42,875 voxels, 83.8 KiB (derived from `:964-968`;
`rust/docs/ARCHITECTURE_AUDIT.md:34-35`). The buffer is dropped with the
task; `MeshArraysPool` pools the output arrays, not this buffer.

Measured: `block_task/parts/gather_16` 11.58 µs, of which `generate_16`
8.34 µs, so 3.3 µs is the assembly with the generator in the loop
(`cpu.csv:6-7`); `block_task/single/sphere_16_halo`, the block a terrain
gives a task, 24.3 µs (`cpu.csv:8`), "not yet measured on a quiet host"
(`rust/docs/RELEASE_GATE.md:691-696`).

### 7. The memory of resident meshes

Criterion 15 (`rust/docs/RELEASE_GATE.md:55`, `:590-612`), on K with the
demo's budget: `resident_mesh_bytes` is 7 785 728, 10 201 856, 28 626 944
and 28 626 944 after the arrival, the teleport, the flight and the step
back, with nothing retained in the pool; with
`--retain-geometry=0` nothing is resident and 6.5–8.4 MB is retained in
the pool, which keeps at most 128 buffers and 8 MiB
(`rust/docs/COAST_BENCH.md:412`). The price of releasing is the step
back: 61 meshes published against 8 and 20.2–20.5 ms of publication
against 6.2–6.5 (`:543-546`). The switch stays on by the decision of X10.

The count is of the core's mesh arrays. It does not count the voxel data
of the resident blocks, the maps, the save journal or the gather buffers,
and no measure does.

### 8. The pages of the destruction fields

An editable field is a template of `i16` distances — dense, or a
dictionary of 8-sample blocks behind `u16` ids (`rust/voxel-core/src/destruction/samples.rs:7-18`,
`:107-116`) — and a table of pages of 2,048 samples, 4 KiB, plus 2 KiB of
paint when a page is painted (`rust/voxel-core/src/destruction/field.rs:11-21`).
A sample is read through the table and then the dictionary, two dependent
loads (`:273-284`). The first write to a page allocates it and copies the
template row in (`:195-219`); the first paint of a page allocates the
paint and discards its hash keys (`:235-243`, `:260-263`). `occupancy`
makes a `Vec<u8>` of the whole field (`:150-154`). `visit_changes`
compares every sample of every edited page with the template (`:123-134`).

PurrHash keeps `Leaves` — sixteen `u64`, a dirty mask and a root, 144
bytes — in each page that has been shared once
(`rust/voxel-core/src/destruction/field/purr.rs:41-45`); the adaptive rule
goes direct up to eight live references and hashes above
(`:197`); a cohort is refused above 256 volumes or 8,192 references
(`:13`, `:268-279`).

Measured (`rust/docs/TOWER_STORAGE.md`, e64b7752): 55 tower parts, 22
unique arrays, 444 distinct pages none repeated; the compact templates
take 689,020 bytes against 1,775,044 dense, a saving of 61.2 % intact and
59.6 % after two impacts. Prepare of the 55 parts is 35.80 ms on the Mac
and 420.91 ms on the A16; a median brush edit 0.025 and 0.501 ms dense,
0.129 ms shared on the A16. "Process RSS and peak allocation during
construction were not measured" (`:52-54`); "the spread across runs makes
a speed claim premature" (`:81-82`).

Measured (`research/PURRHASH.md`, `research/rd04-2e-purr/README.md`,
7e995312): with 64 panels at distinct edit positions no page matched,
PurrHash read 89,344 of 557,056 payload bytes and retained 19,584 bytes of
keys; XXH3 won the first lookup and the two-round median on all three
devices. With 64 identical cuts the direct scan won everywhere and "it
chose hashing for 192 references even though only three candidates
mattered" (`research/rd04-2e-purr/README.md:88-95`).

## Measures

What exists:

- **Criterion ids of this area.** `streams/region_block/{save_block_lz4,load_block_lz4}`,
  `streams/region_4/{save_all_lz4,load_all_lz4}`,
  `streams/block_codec/{serialize_compress_lz4,decompress_deserialize_lz4}`
  (`rust/voxel-core/benches/streams_bench.rs:163-296`);
  `packed_array/voxel_access/{set_voxel,fill,get_voxel_f} 16³ block` and
  `buffer_lifecycle/create + fill + compress + decompress`
  (`rust/voxel-core/benches/variable_lod_bench.rs:154-217`);
  `block_task/parts/{gather_16,generate_16}`,
  `block_task/single/sphere_16[_halo]`, `block_task/mt/{1,2,4,8}_threads`
  (`rust/voxel-core/benches/block_task_bench.rs:210-312`).
- **Recorded numbers.** `rust/docs/benchmarks/m5-pro-2026-12-20/cpu.csv`
  (5aadcd97; the test builds embedded `fe8dc618`, its README says): every
  id above, two runs, on an M5 Pro. The release gate quotes the block
  decomposition on the Ryzen desktop at `75eb5f78`
  (`rust/docs/RELEASE_GATE.md:140-158`). The paging benches have their
  numbers in the same file; no storage bench has a number from any other
  machine than these two.
- **Timing tests that print under `--release`**:
  `read_time_of_a_block_in_version_3_and_in_version_4`,
  `save_time_of_a_block_in_version_3_and_in_version_4`,
  `time_of_the_change_of_a_region_of_4_to_version_4`
  (`rust/voxel-core/src/streams/region/region_file.rs:3621`, `:3753`);
  their numbers are in `doc/source/streams.md:276-296`.
- **The headless server** prints `save blocks=… save_us=…` and a reload of
  1,000 blocks (`rust/docs/RELEASE_GATE.md:404-417`).
- **The stream probe** (`rust/demo/tools/stream_probe.gd`) prints
  `resident_mesh_bytes`, `retained_mesh_bytes`, the five phases through
  `get_statistics()`, and with `--edit` a stroke's frames and
  milliseconds (`rust/docs/COAST_BENCH.md:385-428`). It did not run on the
  A16 (`rust/docs/benchmarks/android-1/README.md:198-200`).
- **`FieldStorage::measure`** counts unique templates, dense, index,
  block, table and edit bytes and pages over a set of volumes
  (`rust/voxel-core/src/destruction/field.rs:286-331`);
  `purr::Stats` counts pages, distinct, merged, comparisons, hashed,
  leaf and scratch bytes (`rust/voxel-core/src/destruction/field/purr.rs:28-38`).
- **`VoxelMemoryPool`** reports used blocks, used and total memory
  (`rust/voxel-core/src/storage/voxel_memory_pool.rs:203-219`) — nothing
  feeds it today.
- **Workloads**: `save`, `stream` and `endurance` of
  `rust/docs/COAST_BENCH.md:1062-1075`; `endurance-growth.py` judges RSS;
  the Android runner and the arena-limit record.

What is missing:

1. **No voxels.** No statistic, probe line or bench counts the voxels
   loaded, decompressed, gathered, copied by an edit or hashed a frame.
   The statistics count blocks and meshes; the early instrumentation's
   `voxel_bytes` was never filled (`rust/docs/benchmarks/README.md:409-411`).
2. **No storage bench on weak hardware.** The A16 has the noise kernels,
   three demo workloads, the tower scene and the PurrHash lab. No stream,
   gather, packed-array or buffer-lifecycle bench ran on an A78, an A55 or
   any machine with slow memory. K has fast memory and a fast drive.
3. **No bench of the shared data's own operations.** Nothing times
   `begin_transaction_preview` with N operations, `commit`, `view_area`
   or `unview_area`, a lookup in `VoxelDataMap`, `downscale_to`,
   `difference_bounds`, `paste`, `copy_channel_converting`,
   `VoxelData::copy`, `try_edit_smooth` from stroke to transaction, or
   `prepare_resident_dirty_copies` on a map of N blocks.
4. **The gather is measured without its locks**, and the block a terrain
   gives a task has no figure from a quiet host
   (`rust/voxel-core/benches/block_task_bench.rs:374-376`;
   `rust/docs/RELEASE_GATE.md:691-696`). No measure splits the time a
   worker waits for the map's write lock from the time the owner holds it.
5. **`buffer_lifecycle` is not a block.** One channel, one value, no
   materialised SDF, no type channel (`rust/voxel-core/benches/variable_lod_bench.rs:206-214`).
6. **The save path is measured one block at a time** on the desktop's
   temporary directory; nothing times the journal sequence on a phone's
   flash, a queue of edits behind one serial save, or a resize.
7. **No attribution of memory by structure.** The Rust heap is one number,
   65.6–68.5 MiB (`rust/docs/COAST_BENCH.md:1211-1213`). What the resident
   channels, the maps, the save journal, the edit drafts and the mesh
   arrays each hold is counted by no measure; criterion 15 counts the mesh
   arrays alone.
8. **Sizes of the structs** — `VoxelBuffer`, `VoxelDataBlock`,
   `MeshBlockEntry` — are in no test or document; the 520 bytes above is
   this note's count of the fields.

## Open leads

Moves the documentation already names as open:

- **Not verified: a real weak machine and a weak video card.** "K is an
  emulation … Only the owner measures the gate on the hardware itself" —
  `rust/docs/RELEASE_GATE.md:650-652`.
- **Not verified: `single/sphere_16_halo`**, the block a terrain gives a
  task — `rust/docs/RELEASE_GATE.md:691-696`.
- **Not measured: the arenas.** "arena counts between 2 and the default,
  4 or 8 among them …; the limit for longer than the 600 seconds of a
  trial; and any of it on a reserved host" — `rust/docs/COAST_BENCH.md:1477-1480`.
  The sixteen trials of 19 December "were not repeated" on a quiet host —
  `:1243-1251`.
- **Decision of the owner, the arenas of glibc, 20 December 2026.**
  "Nothing changes: no limit in the demo and no `mallopt` in the
  extension" — `rust/docs/RELEASE_GATE.md:722-725`;
  `rust/docs/COAST_BENCH.md:1454-1466`.
- **Decision of the owner, a hardware CRC-32C, 20 December 2026.** "Not
  done: the safe table sum stays, with its price on the worlds of version
  4" — `rust/docs/RELEASE_GATE.md:726-727`; "The sum can be made faster
  later without changing the format" — `doc/source/streams.md:300-303`.
- **Decision of the owner, the block of meshing (4), 20 December 2026.**
  The target of −10 % is lifted; "the generation of the padding is an item
  for a later plan, if wanted" — `rust/docs/RELEASE_GATE.md:703-715`.
- **Decision of the owner, the undo record of an interrupted save (10).**
  "A save keeps its commit point: the two states stay as they are" —
  `rust/docs/RELEASE_GATE.md:719-721`; the two states are described in
  `doc/source/streams.md:234-240`.
- **Where the latency of a stroke goes**: "most of it is elsewhere, and
  where is not decided by this probe" — `rust/docs/COAST_BENCH.md:905-907`.
- **On the A16**: "The stream probe did not run on the device … The
  breakdown of the fifteen seconds of the startup and of the frame at `low`
  is work to do. `stream`, `voxelize`, `debris`, `save` and `endurance`
  were not run" — `rust/docs/benchmarks/android-1/README.md:193-202`.
- **"Memory growth remains open."** RSS rose from 260.9 to 352.4 MiB in a
  603 s headless run; "These short observations cannot rule out a leak or
  predict a steady state" — `rust/docs/benchmarks/README.md:356-372`.
  The jemalloc attempt "aborted at startup … The cause remains
  unconfirmed" — `:397-400`.
- **PurrHash before extraction**: replay long-lived edits from another
  project, compare against the best fixed alternative, require byte-exact
  results on collisions, and only then extract a crate —
  `research/PURRHASH.md:45-62`. "The 4.3 rollout should evaluate when to
  skip sharing altogether" — `research/rd04-2e-purr/README.md:13-14`.
  "Use the adaptive model to test a distinct-count estimate and an option
  to skip indexing" — `:94-95`. The model's page-sharing section:
  `research/adaptive-cost-model.md:132-141`. "A fast warm lookup did not
  repay all cold costs. Test another project before extraction" —
  `research/rd04-rollout/README.md:145`.
- **Storage layout is deferred by the research plan**: "Defer changes to
  storage layout, sparse hierarchies, peridynamics and FEM until a measured
  bottleneck or a failed physical control justifies them"; the outstanding
  cases include "long-lived page reuse" — `research/rd04-plan.md`,
  "Scope and dependencies" (97a074e5).
- **The audit's next steps**: "Expose smaller internal storage interfaces.
  In voxel_data.rs separate transaction previews and prepared mutations
  from the map accessors" — `rust/docs/ARCHITECTURE_AUDIT.md:222-227`;
  "Isolate the save journal" — `:215-221`; "Partial source bakes … Compare
  initial bake time and memory for mostly empty objects" — `:252`
  (c347626a).
- **The tower scene**: "Process RSS and peak allocation during
  construction were not measured. The template cache still charges its
  conservative dense budget" — `rust/docs/TOWER_STORAGE.md:52-54`.
- **`retain_mesh_geometry`**: "for a terrain whose viewers do not come
  back to what they leave, or where the memory is worth the meshes" —
  `rust/docs/COAST_BENCH.md:556-558`.
- **Deferred in `AGENTS.md`**: terrain GPU generation, detail normal maps,
  SQLite, the multipass callbacks and general-purpose rigid replication.
- **Before trusting a build**, run the probe with `--edit` and eight
  threads without the scope: the deadlock of a first save showed only
  there — `rust/docs/COAST_BENCH.md:715-745`.

## Seeds

One line an idea, at most three a hot spot. None is developed here.

**1. The save path**
- Write a stroke's blocks of one region in one journal sequence and one
  flush, instead of one sequence and two flushes a block.
- Park in the save journal the serialized LZ4 bytes, made once and shared
  with the save task and replication's `compressed_block`
  (`rust/voxel-core/src/terrain/voxel_terrain_core.rs:3310-3328`), instead
  of an uncompressed block per pending save.
- Where a block keeps its sector count, let the undo record hold only the
  bytes the save overwrites, not the whole slot read back from the file.

**2. The allocator**
- Wire `VoxelMemoryPool` into the gather buffer and the load path, where
  the sizes are one class a depth, and measure it on an A55 before
  deciding.
- One recyled set of codec buffers per worker — payload, decompressed
  bytes, LZ4 output — carried with the task instead of three `Vec`s a block.
- On the phone, where nothing was measured: `MALLOC_ARENA_MAX` of 4 or 8
  and a trim threshold, read against RSS and the p99 of the frame.

**3. The edit path**
- Draft an edit on a borrowed block under the fence and copy only the
  touched channel and box as `before`, instead of the whole block twice.
- Take the changed box from the brush, which knows its sphere or box,
  instead of `difference_bounds` over every channel.
- Typed row loops in ZXY order for `downscale_to`, `paste` and
  `copy_channel_converting`, the depth dispatched once a channel.

**4. The codec**
- Decompress straight into the block's channel slices — the v4 header
  names each channel's bytes — with no `raw` buffer and no zero-fill.
- Compress into a reused output buffer (`compress_into`), and compare the
  `safe` codecs with the unchecked ones and with C LZ4 on an A55.
- Sum the payload in the same pass as the read on the I/O lane, and take
  the `crc32` instruction where the target has it.

**5. The maps and their locks**
- One map: the revision inside the block's entry, the standard hasher
  replaced by the djb2/fmix the crate already has
  (`rust/voxel-core/src/hash.rs`) over a power-of-two table.
- Split "changed" from "looked at": `get_block_mut` moves the change
  stamp today, so a readiness memo keyed on the stamp could spare the 27
  lookups a tick.
- A stripe of the map a spatial tile, so a write on one stripe stops no
  gather on another; or hand the mesh task `Arc` handles to the channels
  and hold the read lock for microseconds.

**6. The gather buffer**
- Keep one padded buffer alive per worker between tasks; `create` already
  recycles channels through the pool, which is only unwired.
- Reset the buffer once: `create` followed by `configure_buffer` releases
  every channel twice (`rust/voxel-core/src/meshers/mesh_block_task.rs:983-984`).
- Take the channel mask as a constant of the mesher rather than a `Vec`
  made per gather.

**7. The memory of resident meshes**
- Keep a compressed copy of the arrays a block releases — smaller than
  the geometry, cheaper than meshing again on the way back.
- Release the geometry of the far and coarse blocks first and keep the
  near ones.
- Print the bytes of the resident voxel data, the maps and the save
  journal next to `resident_mesh_bytes`, so the whole resident memory has
  one line.

**8. The pages of the destruction fields**
- Paint as runs or sparse entries on a cut page, instead of 2 KiB of zero
  bytes for every page that carries one painted sample.
- Decide on the count of dirty stripes and distinct candidates before
  hashing: direct up to a higher count, and no index where the cohort is
  mostly single-edit.
- A direct template — no id indirection — for the rows a tile reads, or a
  larger page to halve the table and key overhead per sample.

**Across the area**
- Count voxels: loaded, decompressed, gathered, copied by an edit, hashed,
  per update, in `get_statistics()` and the `PROBE` line.
- One criterion bench of the shared data's own operations — a lookup, a
  view, a commit of N operations, a downscale, a difference — so the
  maps have a number before their layout is changed.

## Method and what was not verified

Read line by line: `rust/voxel-core/src/storage/voxel_buffer.rs` (the
non-test part), `buffer.rs`, `voxel_memory_pool.rs`,
`voxel_data_block.rs`, `voxel_format.rs`, `voxel_data_map.rs` to `:700`,
and of `voxel_data.rs` the struct definitions, `with_lod_map`,
`has_all_blocks_in_area`, `view_area`/`unview_area`, the commit fence,
`block_snapshot` and `block_draft`, `prepare_resident_dirty_copies`,
`prepare_box_operation` to `:2214`, and the owned `VoxelData` to `:5909`;
`rust/voxel-core/src/meshers/mesh_block_task.rs:464-1070`;
`rust/voxel-core/src/streams/block_serializer.rs:130-640`,
`compressed_data.rs:1-313`, `region/checksum.rs:1-139`,
`region/region_file.rs:1018-1392`; `rust/voxel-core/src/destruction/field.rs`,
`samples.rs`, `field/purr.rs:1-300`; the four bench files named in the
ask and `block_task_bench.rs`.

Not read line by line: `region_files_stream.rs` (4,464 lines; grepped for
its locks and caches), `save_block_data_task.rs`, `load_block_data_task.rs`
beyond `run_load`, `stream_memory.rs`, `stream_cache.rs`, `forest_meta.rs`,
`variant_wire.rs` beyond its enum, the tests of `region_file.rs` beyond
their names, and the terrain's `prepare_variable_physical_slice`
(`rust/voxel-core/src/terrain/voxel_terrain_core.rs:11251-12785`), where
the variable-LOD path prepares its operations on the maps. The per-block
cost of that path is therefore counted from the storage side only.

Not run: any command of the ask's checks. The numbers of `cpu.csv` are the
file's, and no bench was reproduced. The sizes of the structs and the
A78/A55 figures are counts and arithmetic, and say so where they appear.
