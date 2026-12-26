# Using Rivenfjord without Godot

Add `voxel-core` to a Rust application, server or offline tool. Its default
dependency tree contains no Godot crates. The library handles voxel data,
terrain generation, meshing, paging, editing, persistence and replication.
It also computes object fractures, support, mass properties and collision
geometry. Your application owns the update loop, rendering, rigid-body
simulation and network transport. The playable demo uses Godot 4.7+ through
the [separate binding](INTEGRATION.md).

The [server example](../voxel-core/examples/headless_server.rs) runs a
finite end-to-end check with two simulated peers in the same process.
It opens no listening socket. Use a fresh world directory because the
example edits the world it opens.

The [standalone Jolt server](CASTLE_RESTART.md) supports damage, terrain
collision updates and cold restart during a collapse. The [Rapier 3D pilot](SERVER_PHYSICS.md)
remains available for pure Rust builds. Both run the
[standalone comparison](NATIVE_PHYSICS.md) without Godot.
Run `cargo run --locked --release -p voxel-rapier --example rigid_server`
from `rust/`. The two-peer terrain example below has no rigid transport.
The playable Godot demo still uses Jolt.

For two real TCP clients use the [live castle server](LIVE_CASTLE.md).
It accepts player requests and publishes authoritative body states,
including a snapshot for a peer joining after a restart.

## Quick check

For a plain Rust application, start with the
[world client](../standalone-world/src/main.rs) and its
[collision sink](../standalone-world/src/view.rs). The example has a
separate manifest and lockfile. It uses only public APIs. From `rust/`

```sh
world="$(mktemp -d)/world"
cargo run --locked --manifest-path standalone-world/Cargo.toml -- "$world"
cargo run --locked --manifest-path standalone-world/Cargo.toml -- "$world" --check
cargo test --locked --manifest-path standalone-world/Cargo.toml
```

Create mode refuses existing directories. Check mode opens the saved
test world and needs the writer lock too. The test verifies lock contention
across processes. See the [API audit](../../research/f1-api/README.md)
for the scope of the comparison.


The [terminal walkthrough](../../doc/source/demos/server.md) explains
each output line, including the final reload. For a graphical client,
see the [Godot demo gallery](../../doc/source/demos/index.md). The
[independent visual host](../riven-host/README.md) uses wgpu to draw a saved
wall or stream an editable mine in its own Cargo workspace.

## The example

```sh
cd rust
cargo run --locked --release -p voxel-core --example headless_server -- ./target/example-world
```

The argument is the world's directory. It is created when missing, and one
that holds a world already is opened, so the example can run again on the
same directory. It prints one `SERVER` line per phase and ends with
`SERVER OK`; a check that fails ends it with `SERVER FAIL` and exit status
`1`, a missing or unknown argument with `2`.

| Line | What it says |
|---|---|
| `paging` | Threads the terrain's pool has, mesh blocks and data blocks it holds, and how long the first paging took. |
| `edit` | Strokes of the brush, the blocks they edited and the meshes rebuilt for them, and how long the terrain took to calm down again. |
| `replication` | Per peer: the frames it was sent and the bytes they took. |
| `save` | Blocks the save while the server ran had to write, and how long that save and the closing one took. |
| `reload` | Blocks the second server holds, how long its paging took, and the length of the whole run. |

Two arguments show the one writer a world allows ([below](#one-writer-per-world))
in two terminals:

```sh
cargo run --locked --release -p voxel-core --example headless_server -- ./target/example-world --hold-seconds 20
cargo run --locked --release -p voxel-core --example headless_server -- ./target/example-world --expect-locked
```

`--hold-seconds N` makes the server hold its world for N seconds before it
serves it, and print `SERVER hold seconds=N`. `--expect-locked` makes it end
well, with `SERVER LOCKED`, as soon as it finds the world in the hands of
another process, and serve nothing; given a world nobody holds, it ends
with `SERVER FAIL: the world is not locked`. A server started plainly on a
held world ends the other way, with `SERVER FAIL` and the message of the
locked world.

`calm_us` counts from the first frame after a change to the frame that
found the terrain calm: its pool empty and a frame that changed nothing.
`max_process_us` is the longest `try_process` of those frames, which is
what a tick of the server spends on the terrain.

One run in release on a machine of 32 threads:

```
SERVER paging threads=16 meshes=512 blocks=1000 calm_us=48208 max_process_us=7266
SERVER edit strokes=8 edited=18 remeshed=18 calm_us=32137 max_process_us=113
SERVER replication peer=1 frames=10 bytes=47832
SERVER replication peer=2 frames=2 bytes=9043
SERVER save blocks=18 save_us=7092 shutdown_us=5615
SERVER reload blocks=1000 calm_us=48209 max_process_us=7879 total_us=192154
SERVER OK
```

The time to calm is frames: the example paces itself at 16 ms, and finds
the world calm on the fourth frame and the strokes on the third. The
longest update is a frame that applies the paging of a thousand blocks;
the longest after the strokes, which remesh eighteen of them, is a
little over a hundred microseconds. The second peer wants the blocks
from x = 3 on, so it is sent two of the eighteen.

The example fails unless every one of these holds:

- Each frame a peer receives decodes, and holds the voxels the server holds.
- Each peer receives every edited block inside the area it wants, once.
- The strokes edited blocks and rebuilt meshes.
- After the save no block waits for one.
- The second server holds the same blocks as the first, voxel for voxel.

## What a server does

```rust
let mut terrain = VoxelTerrainCore::new(data, stream, meshing);
loop {
    let events = terrain.try_process(&viewers)?;
    tell_the_peers(&mut terrain); // the game's own network code
    std::thread::sleep(frame_left());
}
```

`try_process` is one update: it takes the viewers, gives the pool the loads
and meshes they need, applies what the pool finished, and returns the
events of that frame, which are the terrain node's signals (a block loaded
or unloaded, a mesh entered, updated or left). It never sleeps and never
waits for the pool. Nothing in the core wakes a sleeping thread either: the
loop decides the frame rate, and a still world costs one short update per
frame.

## Depending on the core

From a sibling checkout, add

```toml
[dependencies]
voxel-core = { path = "../Rivenfjord/rust/voxel-core" }
```

For a Git dependency, pin the checkout you tested. Run this in the
consuming project and replace the sibling path if needed.

```sh
revision="$(git -C ../Rivenfjord rev-parse HEAD)"
cargo add voxel-core --git https://github.com/sandsaber/Rivenfjord.git --rev "$revision"
```

The revision must be available on the remote. Keep the repository
layout intact. The core depends directly on the patched noise kernel
in `rust/vendor/fastnoise-lite`. Cargo reads patches only from the
consumer's root manifest, so relying on the engine's workspace patch
used to change generated terrain in external projects.

For projects that already depend on the registry copy of FastNoiseLite,
use the re-exported types in `voxel_core::generators::noise` when setting
`NoiseConfig` and `WarpConfig`. Cargo treats types from different crate
sources as distinct. Keep any existing patch until all consumers have
migrated. Before opening an old procedural world, check which generator
created it. Unedited blocks regenerate on demand. A change of generator
can create discontinuities beside saved blocks.

The default build is pure Rust, and so is the lock of a world, which goes
through the `fs4` crate. The feature `zstd` adds reading and
writing Zstandard-compressed worlds and needs a C compiler. The crate
declares no minimum Rust version; the repository pins 1.101.0 in
`rust/rust-toolchain.toml`, and that is the toolchain its checks run on.

## The pieces, by the names Godot gives them

| In Godot | In the core |
|---|---|
| `VoxelTerrain` | `terrain::VoxelTerrainCore`: `new(data, stream, meshing)`, then `try_process` each frame |
| `VoxelViewer` | a `terrain::ViewerUpdate` in the list `try_process` takes; left out of it, the viewer is removed and its blocks unload |
| `VoxelGeneratorWaves` | `generators::simple::Waves`, or anything else implementing `generators::base::VoxelGenerator` |
| `VoxelStreamRegionFiles` | `streams::RegionFilesStream` |
| `VoxelMesherTransvoxel` | `meshers::TransvoxelMesher`, given to the terrain in an `engine::MeshingDependency` |
| `VoxelToolTerrain`, the tool of a terrain | `edition::voxel_tool::VoxelToolOps` over an `edition::voxel_tool_terrain::VoxelTerrainToolAccess` |
| `VoxelTerrainReplicator` | `terrain::replication::ReplicationServer` and `ReplicationClient` |
| the threads of `VoxelEngine` | `engine::thread_count` and `engine::set_thread_count` |

The binding is the reference for how a node maps to the core:
[`voxel-gdext/src/terrain.rs`](../voxel-gdext/src/terrain.rs) builds the
same `VoxelData`, `MeshingDependency` and viewer updates.

## Threads

**One thread drives each terrain.** Call `try_process`, apply edits,
flush saves and shut down from the owning loop. The pool runs the
generators and streams you gave the terrain, the meshing and the file
input and output; apart from those it calls nothing of yours, and it
applies nothing. Every result reaches the game through `try_process`, on
the owning thread.

**Generators and streams run on the pool.** `VoxelGenerator` and
`VoxelStream` require `Send + Sync`. Whatever one of them shares with the
game, it locks itself.

**Each terrain has a pool of its own.** Its count is
`engine::thread_count()`: the count that was set, or an automatic one,
half the threads the process may use, rounded, and at least one, leaving
one to the rest of the program on a machine of three or more threads. The
threads the process may use are what the standard library finds with the
CPU affinity mask and the cgroup quota, sampled once at the first use.
A second terrain gets a second pool of the same count.

**Setting the count.** `voxel_core::engine::set_thread_count(n)` sets it
for every pool, before the first terrain is built or while one runs: a
terrain takes a new count at its next `try_process`, without waiting for
the task a leaving thread is running. Zero returns every pool to the
automatic count. A server that shares its host with other servers can
take a count of its own, one or two, when half of what the standard
library finds is more than its share. `set_task_thread_count` on the
terrain resizes the pool immediately, and zero pauses it. The next terrain
process tick follows the engine's thread count again. An explicit flush or
shutdown temporarily starts a worker when it needs to drain a paused pool.

**The frame is the server's.** `try_process` bounds the work it starts,
but applying the output of a pool that finished a thousand meshes takes
what it takes; `max_process_us` of the example is that number for a
frame. When a viewer stands still, paging calms down and the update is
short.

**The allocator's arenas.** On glibc a thread that frees leaves the memory
in the arena it allocated from, and a long run that streams takes more
resident memory than it holds: in the demo's endurance workload a circuit
of 30 seconds left 0.4 to 0.5 MiB that way, with nothing live growing. A
server that runs for days can set `MALLOC_ARENA_MAX=2` in its environment
or choose its own global allocator. The numbers are in the [benchmark
protocol](COAST_BENCH.md#where-the-rise-of-the-third-measurement-is).

## Viewers

A viewer is a position in voxels, a horizontal and a vertical distance,
and a demand: `MeshDemand { visuals, collisions }`. A server with no
renderer asks for `collisions` when its physics needs the shapes, and for
neither when it answers its game with voxel reads: then no mesh is built
at all. The example asks for collisions.

Blocks are 16³ voxels. A viewer's mesh box reaches `ceil(distance / 16)`
blocks in each direction, and the terrain holds one block of padding
around it for meshing: a distance of 64 voxels keeps 8 × 8 × 8 mesh
blocks and 10 × 10 × 10 data blocks resident. The distances are clamped
by `max_view_distance_voxels`, 192 by default.

**An edit needs loaded blocks.** A paging terrain streams: it makes up no
block for a brush, and `VoxelToolOps` refuses an edit with `AreaNotEditable`
where a block of the area is not resident. Page first and wait for calm, as
the example does, or keep a viewer where the game edits. An edit asked
before its blocks arrive can be queued with `try_defer_edit`, which
applies it in shares over the following updates.

## Saving

`RegionFilesStream` writes the world the way `VoxelStreamRegionFiles`
does: a `meta.vxrm` beside `lod0/r.X.Y.Z.vxr` files of 32³ blocks each,
in 512-byte sectors, compressed with LZ4 by default. The binding builds
the same stream ([`voxel-gdext/src/streams.rs`](../voxel-gdext/src/streams.rs)),
so a server and the Godot game read one world with one reader.

**Only edited blocks are saved.** What a generator makes is made again on
load, by the same generator, which is why a client needs the generator of
the server. `stream.set_save_generator_output(true)` saves generator
blocks too.

**Sums.** `stream.set_block_checksums(true)` writes region files as VXR
v4, under a CRC-32C of the header and one per block, so a damaged file is
refused instead of loaded as other voxels. The switch is off by default,
reaches a terrain already paging through the stream, and cannot be undone
by switching it off: a file of v3 becomes v4 at its first save after it, a
new file is v4 from its start, and earlier builds and the C++ module read
no file of v4. Back up a world before turning it on
([the region format](../../doc/source/streams.md#writing-version-4)).

**When.** An edited block is written when its last viewer leaves, and
every edited block is written by:

- `flush_pending_saves()`: waits for the pool, saves what is edited and
  resident, flushes the stream, and leaves the terrain running. It is a
  checkpoint of a live server, and it is synchronous: the loop stands
  still for it.
- `shutdown_and_flush()`: the same, then paging stops and the pool's
  threads end. Call it when the server stops. Nothing else saves for you:
  a terrain has no destructor that writes, and a process that is killed
  loses the edits of its resident blocks.

Both return `Result<(), SaveFlushError>`. A failed save keeps its block in
the terrain's journal, so the next flush tries it again;
`pending_save_block_count()` says how many blocks still wait,
`explicit_flush_block_count()` how many the last flush had to write, and
`last_save_failures()` and `last_save_checkpoint_error()` say what went
wrong.

`set_compression` chooses what new saves use; blocks are read back
whichever compression they were written with. The `zstd` feature adds
Zstandard.

## One writer per world

One process writes a world directory, and the stream sees to it. At its
first save `RegionFilesStream` takes an exclusive lock on an empty
`world.lock` file beside the region files (`flock` on Unix, `LockFileEx` on
Windows) and holds it until it and the region files it opened for writing
have closed. The lock goes with the process when the process ends, so a
server that was killed does not keep its world. A second process that
saves into the directory writes nothing and gets
`VoxelStreamError::Io` with a message that begins `world locked:`. Before,
the two allocated the same sectors of one `.vxr` file, and no block of that
file could be read again.

Take the world before the first save, so a server learns at its start
whether another process has it, and not when its first edited block leaves
its viewer:

```rust
let stream = Arc::new(RegionFilesStream::new(world.to_path_buf()));
stream
    .lock_for_writing()
    .map_err(|error| format!("the world is not this server's to write: {error}"))?;
```

`lock_for_writing` answers `RegionError::Locked` for a world another
process has, and `RegionError::Io` when the file system refuses the lock:
a world is not written without it. A save takes the world the same way,
so a stream that does not call it is refused as well, only later. The
example calls it before it builds its terrain. Taking a world takes 6.7 to
7.0 µs with no file of it open and 7.3 to 7.4 µs with its 64 region files
open, on tmpfs, and releasing it 0.3 µs. On a target with neither `flock`
nor `LockFileEx` nothing takes the lock, and a world there is written
unguarded between processes.

- **A process is one writer.** The streams over a directory in one process,
  and the threads of one, share the lock and are not refused each other:
  each region file is opened once for all of them and is whole behind its
  mutex. A block edited in two terrains is still only as whole as whichever
  of them writes last, so a world has one terrain.
- **Readers take nothing and write nothing.** A process that only loads
  from the directory takes no lock, is locked out of nothing, and writes
  nothing, not even when it flushes. It reads each region file by the
  table it read when it opened it: a block another process adds afterwards
  is not found until the file is opened again, a block that process
  overwrites is read as the file holds it at that moment, and a read that
  meets a write is guarded by nothing but the checks of the file.
- **Taking the world reads its files again.** A process that read a world,
  and then takes it for writing, does not save through the files as it had
  them from reading: their tables are from before the other process wrote.
  From taking the world on, the next save or load through a file reads it
  again, so what the other process saved is all there to save after.
- **A held lock is asked for again for 20 ms** before the stream is answered
  `RegionError::Locked`. A child process started while the world is held
  shares the lock until it runs its program; one that never does, as a
  daemon that forks and stays, keeps it for as long as it lives, so take a
  world after forking such a child.
- **`flock` is not guaranteed on NFS** and other network file systems.
  Keep a world on a local disk, and do not delete `world.lock` while a
  world is open. A world laid out by the C++ module keeps the file in its
  `regions/`, so that directory opened as a world of its own takes the
  same lock.

So the shape of a deployment is one server process per world directory:

- **Peers do not open the directory.** Clients receive the edited blocks
  by replication and generate the rest themselves.
- **More players than one process serves** is more worlds, each in its
  own directory, or a directory per shard a server process owns alone.
- **A backup** is a copy made between a `shutdown_and_flush` and the next
  start, or of a copy the server made of its own files.

## Replication

The transport is the game's; the core gives both ends of it.
`ReplicationServer` keeps one interest area per peer, in LOD 0 blocks, and
`poll_outbound_for_peer` hands out at most 128 frames of the edited blocks
in that area which the peer was not sent yet. Poll every peer in turn,
every network tick. A frame is bytes for any transport, and
`ReplicationClient::apply_frame` takes it into a terrain on the other end.
The decisions and the frame layout are in the
[multiplayer guide](../../doc/source/multiplayer.md).

## Not in the example

- **Variable LOD.** `VoxelTerrainCore::new_variable_lod` with
  `terrain::LodClipboxSettings` is the `VoxelLodTerrain` of Godot. The
  replicator is for fixed-resolution terrain only.
- **Instances, modifiers and destruction** are in the crate and are not
  shown by the example.
- **No socket, no process management, no authorization.** A server brings
  its own.
