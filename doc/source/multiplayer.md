# Multiplayer

`VoxelTerrainReplicator` produces and consumes snapshots of edited blocks
on a fixed-resolution [`VoxelTerrain`](terrain_setup.md). The game manages
connections, player input and delivery. A client with the same generator,
seed, format and block library can generate untouched terrain locally.

A [standalone Rust host](setup/standalone.md) can use `ReplicationServer`
and `ReplicationClient` directly. They handle block snapshots. The example
uses two in-process recipients. A networked game supplies the transport.

## Choose the right test

| Question | Run | Boundary |
| --- | --- | --- |
| Did the right peer receive the terrain change? | [Headless example](demos/server.md) | Two peers in one Rust process. |
| Can another process interpret a changed material? | [Material replay](setup/standalone.md#replay-a-material-change) | A local TCP connection and two matching catalogues. |
| Can clients on different Godot versions follow one fall? | [Bridge recovery](#bridge-recovery) | One native authority and three render clients. |
| Will a scheduled wall cut survive a restart? | [Castle recovery](#castle-recovery) | Two clients, two crashes and a damaged journal. |
| Can clients rejoin after an impact? | [Contact recovery](#mine-contact-recovery) | An authoritative Jolt process and test clients. |
| Can an empty region leave memory during a flood? | [Rift recovery](#rift-recovery-during-eviction) | Eviction and reconstruction with scripted inputs. |

The [playable mine scenes](mine.md) run locally. Their normal launch
commands do not start a multiplayer server.

## Bridge recovery

The [bridge experiment](https://github.com/sandsaber/Rivenfjord/blob/master/research/e5-rejoin/README.md)
runs the load calculation and rigid simulation on a standalone Rust
server. Godot keeps each local replica frozen and applies the received
poses. Clients hold the last confirmed step when the server disconnects.

The bridge, mine, Rift and new castle worlds use
[`Checkpoint::replay_verified`](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-jolt/src/checkpoint.rs).
The caller prepares a private world from a trusted base, validates the
world and input history, and supplies one fixed step at a time. The
helper bounds the number of steps and checks the clock after each one.
Only a complete match with the saved checkpoint returns the live solver.
Keep that solver to retain its contacts.

This path requires reproducible inputs and a compatible server build.
The gallery driver uses trusted loopback sockets and waits for every client at each
step. Its capture times include rendering and an intentional restart delay.

## Castle recovery

New castle worlds keep two independent save slots. Each pairs immutable
terrain, art and initial bodies with a snapshot and the ordered commands
that led to it. A wall cut can arrive hundreds of ticks before it fires.
Replaying it at the acceptance tick restores the pending request as well
as the motion.

The [castle test](https://github.com/sandsaber/Rivenfjord/blob/master/research/f2-castle/README.md)
killed the server before the last wall failed and again while the floor
was falling. The clients received the same 261 decoded frames as in the
uninterrupted run. Removing the future cut from one journal made the
server reject that slot. Worlds created before F2 load directly.

The server now verifies compatible slots in one pass. It checks the
older state and keeps the solver running until it reaches the newer
tick. If the second check fails, the server reconstructs the earlier
state before opening the listener. It refuses to choose between two
valid but conflicting histories. The [Godot reconnect test](https://github.com/sandsaber/Rivenfjord/blob/master/research/f4-rejoin/README.md)
covers a delayed restart, a truncated save and a mismatched revision.

The [long-session test](https://github.com/sandsaber/Rivenfjord/blob/master/research/f3-recovery/README.md)
measures the first frame after a fresh server launch. Allow extra time
for process supervision and client retries. The Godot castle client
starts a four-second timer on connection loss and clears it when a
snapshot arrives. A listening socket alone cannot satisfy that deadline.

## Mine contact recovery

The [mine server experiment](https://github.com/sandsaber/Rivenfjord/blob/master/research/mine-rejoin/README.md)
runs a separate Rust Jolt process with one controller and two observers.
The [interactive Underflow scene](mine.md) uses its own local save.

The test driver stops the server after it saves a stone hitting a beam,
before it acknowledges the cut. Reloading poses alone reproduced the
impact frame but changed the next step. The replacement server instead
replays from a contact-free checkpoint, compares the complete impact
state and keeps the solver that produced the match.

The Mac controller retried its pending cut once without duplicating
debris. It and both Android observers resumed at tick 230 after tick
229. All 481 world payloads per client matched the uninterrupted run.
This test uses two scripted cuts, a resident map, a single-threaded
server and acknowledgements from every client on local TCP.

## Rift recovery during eviction

The separate [Rift pilot](https://github.com/sandsaber/Rivenfjord/blob/master/research/rift-eviction/README.md)
runs the [cave](mine.md#rift) on a native Rust server. The first
checkpoint records a stone hitting a beam as the last viewers leave.
The server releases the Jolt world and the hydraulic graph. While the
region is absent, clients receive a clock and command acknowledgements.
The server reconstructs the missing steps before sending a full view
to returning players and a new observer.

The second checkpoint records the closed shaft before the controller
receives its acknowledgement. On both reconnects, the server validates
the world, previous connection epoch, cursor and pending command.
A retry of an accepted operation returns the saved acknowledgement.
A third operation opens the shaft again.

This experiment assumes three fixed commands, a trusted local transport
and one simulation owner. The single-player Rift save and live castle
protocol remain separate. The test stops the process after a complete
write. It does not cover a damaged disk, free-form inputs, crossing
between two active regions or a wide-area network.

## Live castle

Mac and Galaxy A16 can join before the collapse or after a restart.
A separate Rust server simulates Jolt at 60 Hz and publishes the current
poses of 25 rigid bodies at 20 Hz. Clients request the cut and can request
one push. The server validates both actions and chooses the impulse.

In these two tests the Mac renders in Godot. The A16 uses an offscreen Android viewer
with four fixed backgrounds and live 3D geometry. The tests use
USB port forwarding. The [run guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/LIVE_CASTLE.md)
covers the local TCP protocol, its limits and the verified inputs.

Both Godot clients support full snapshots and lossless deltas. The server sends only
changed bodies between full snapshots one second apart. Each peer checks
the reconstructed state before accepting it. In this fixed scene the
stream fell from 112.7 to 13.9 KiB/s per peer. The [network report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/CASTLE_NETWORK.md)
covers the controlled link, timing and recovery.

The server replaces each compound with two rigid bodies. The Mac hits
the detached spire assembly again and reconnects during the same session.
In this [editable mode](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/CASTLE_EDITS.md)
each full snapshot includes the current assignment of all 60 parts.
The fixed-roster mode above remains available.

The interrupted delivery test uses a Mac, a Galaxy A16 and six additional local clients. One lost delta
makes the client wait for a complete snapshot. After a socket break the
editable client reconnects to the same epoch and restores the current
ownership map. See the [stress report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/CASTLE_STRESS.md)
for the fault schedule, timing limits and continuous runs.

The server process dies at tick 312. Its replacement restores tick 300
and the ownership of all 60 parts. Both clients reconnect and the Mac
knocks the spire off the falling tower. See the [recovery guide](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/CASTLE_RECOVERY.md)
for checkpoint validation, rollback and save pauses.

The server saves the immutable terrain and art once per slot, then a
background thread writes dynamic checkpoints. It waits for the writer
before publishing a split. The [frame report](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/FRAMES_AND_SAVES.md)
separates video capture overhead from measurements on both devices.

In the release rehearsal both
clients resume at tick 300 with background saves enabled. The next hit
splits the recovered tower. In a separate 20-round session each device
reconnected 20 times and finished at tick 15,600 with the same checksum.
See the [release checks](https://github.com/sandsaber/Rivenfjord/blob/master/rust/docs/RELEASE_88.md)
for the simulated link faults and remaining test coverage.

## The rules

1. **Apply edits on the server.** Clients send game actions. The server
   validates them and [edits its own terrain](editing.md).
2. **Track an area per peer.** A server-side viewer loads data around
   each player. Only edited blocks in that area qualify for replication.
   Blocks loaded from a stream also count as edited.
3. **Deliver whole blocks reliably.** Each frame contains a complete LOD 0
   data block. Polling records the revision as sent. Dropping a frame can
   leave the client out of date until the block changes or the peer leaves
   and reenters the area.
4. **Build meshes locally.** Each client needs its own `VoxelViewer`.

## Using it

On each peer, put a `VoxelTerrainReplicator` named `Replicator` directly
under `Terrain`. Attach this script to the parent of `Terrain` at the same
scene path on every peer. It assumes an established Godot multiplayer
session with the server as the node's authority. On the server, call
`update_player` with the player's current world position when they join
and as they move.

```gdscript
extends Node

@onready var replicator: VoxelTerrainReplicator = $Terrain/Replicator
var positions: Dictionary[int, Vector3] = {}

func _ready() -> void:
    if multiplayer.is_server():
        replicator.role = VoxelTerrainReplicator.ROLE_SERVER
        multiplayer.peer_disconnected.connect(_remove_player)
    else:
        replicator.role = VoxelTerrainReplicator.ROLE_CLIENT

func update_player(peer_id: int, world_position: Vector3) -> void:
    positions[peer_id] = world_position

func _remove_player(peer_id: int) -> void:
    positions.erase(peer_id)
    replicator.remove_peer(peer_id)

func _process(_delta: float) -> void:
    if replicator.role != VoxelTerrainReplicator.ROLE_SERVER:
        return
    if not multiplayer.has_multiplayer_peer():
        return
    if multiplayer.multiplayer_peer.get_connection_status() != MultiplayerPeer.CONNECTION_CONNECTED:
        return
    for peer_id in positions:
        replicator.set_peer_area(peer_id, positions[peer_id], 6)
        for frame in replicator.poll_outbound(peer_id):
            take_frame.rpc_id(peer_id, frame)

@rpc("authority", "call_remote", "reliable")
func take_frame(frame: PackedByteArray) -> void:
    replicator.receive_frame(frame)
```

Start polling only once the receiving scene is ready. `set_peer_area` uses
a world-space center and a radius in data blocks. The interest box is
clipped to the terrain bounds and the blocks its viewer can load within
`max_view_distance`. Keep the client's view distance slightly smaller to
give snapshots time to arrive before local paging.

The replicator creates a data-only `VoxelViewer` named `ReplicatorPeer<id>`
under the server terrain. This lets a dedicated server page the requested
blocks without creating meshes. Removing the peer or taking the replicator
out of the tree releases the viewer.

A poll compresses a changed block once, not once per player. From the first
peer a block is sent to, the server keeps its compressed bytes until every peer
whose area holds the block has that revision, and each later peer takes them
as they are. The bytes go once the last of these peers has them, when the
block changes again, or when a peer that still needs them is removed or leaves
the area. At most 65,536 blocks are kept at once, and they take at most
64 MiB together, as much as a client's cache: a compressed block is tens of
KiB, so by count alone they would grow past a gigabyte. Past either bound a
block is compressed again for each peer.

**Call `remove_peer(peer_id)` for every peer that disconnects**, as the script
above does from `peer_disconnected`. Nothing else tells the server that a peer
is gone. Until it is removed, its viewer keeps the blocks of its area loaded
on the server, and the server goes on waiting to show that peer each edited
block of its area: it keeps their bytes for it, and once those reach the
64 MiB, it keeps nothing more for any peer, so every poll compresses each
block again for each of the other players. Removing the peer releases what
was kept for it alone. In Rust, `ReplicationServer::kept_payload_bytes`,
`kept_payload_count` and `max_kept_payload_bytes` tell what is kept and
what it may take.

## `VoxelTerrainReplicator`

| Member | Role | Behavior |
|---|---|---|
| `role`, `get_role()`, `set_role(role)` | Both | `ROLE_SERVER` (0, default) or `ROLE_CLIENT` (1). Saved with the scene. |
| `set_peer_area(peer_id, center, radius_blocks)` | Server | Create or move a peer's viewer. The terrain must be in the scene tree. |
| `remove_peer(peer_id)` | Server | Forget the peer's revisions and release its viewer. Call it for every peer that disconnects. |
| `poll_outbound(peer_id)` | Server | Return up to 128 `PackedByteArray` frames per call. Poll each peer every network tick to drain backlogs. |
| `receive_frame(frame)` | Client | Return `true` for an accepted snapshot, including one kept for later. Takes a frame of version 1 or 2. |
| `reset_client()` | Client | Forget the snapshots kept, cached or yet to be written, their revisions and the server they came from. |

Calling a method for the wrong role reports an error. Changing role or
leaving the scene tree clears the peer viewers and pending snapshots.
A returning server starts a new session. Register the peer areas again.

## What a client does with a frame

A frame has a little-endian header and a payload. Fields in order are kind
(`u8`), version (`u16`), block XYZ (`3 × i32`), LOD (`u8`), revision
(`u64`), session (`u64`, from version 2) and payload length (`u32`). The
header is 36 bytes in version 2, which servers make now, and 28 in version 1,
which a server of the version before made. The payload uses the v4 block
serializer and LZ4 compression in both.

| Client state | Result |
|---|---|
| Block loaded | Apply the snapshot like a local edit and remesh. A configured stream can save the result. |
| Block absent | Keep the snapshot, with its bytes, until the block is there. Serve it if the terrain requests the block before then. |
| Load already running | Keep the snapshot and apply it once the block is available. |
| Frame of another server than the snapshots kept are from | Forget every snapshot and revision kept, then take the frame whatever its revision. |
| Duplicate, older revision or malformed frame | Return `false` without changing the block. |

A kept snapshot is in two places. The **cache** answers the loads of the
terrain before its stream does. It holds up to 16,384 blocks and 64 MiB of
compressed data and evicts least recently used entries first. The snapshots
the client is **yet to write** are kept apart from the cache, with their
bytes, and go only once they are written or the client is reset. Evicting
one from the cache loses nothing: the block then loads as the generator made
it, and the client writes the snapshot into it. The server counts a revision
as sent once a peer had it, so a snapshot that went with an eviction used to
leave its block as the generator made it for good.

The snapshots yet to be written take at most 64 MiB together, as much as the
cache. Most are written as soon as their block loads, but the area the server
sends can hold blocks the client's viewer never asks for, and in a world with
edits everywhere they add up. **Past the limit the snapshot that came first
is dropped**, and nothing asks the server for it again: its block loads as
the generator made it until the server sends it again, at its next revision
or when the peer leaves and reenters the area. Keep each peer's area close to
what its client's viewer loads, so that few snapshots wait. In Rust,
`ReplicationClient::with_cache_capacity` sets this limit together with the
cache's.

A block that was written and unloaded comes back with the edit from the
snapshot while the cache keeps it, and from the client's stream where that
saved it. Where neither has it, the block is the generator's again until the
server sends the snapshot again, when the block changes or the peer returns
to the area. `receive_frame` had said `true` for a snapshot that later goes
for room, and nothing reports the drop.

Voxel and metadata changes advance the block revision. Viewer counts and
save completion can cause gaps in the sequence. Revisions restart with the
server process. The session tells one run of a server from another: a server
takes one when it starts, from the time, its process id, a count of the
servers started before it in that process and a seed its process reads once,
and names it in every frame. Two starts that differ in any one of the four
never give one session. The seed is eight bytes of `/dev/urandom` on unix: it
is what tells two servers apart that have one process id and start in the
same nanosecond, as the first server of two containers does. Where that file
cannot be read, or on another system, the seed is where the system loaded
the code and the stack of the process, which differs from one process to the
next as long as address-space randomization is on; with it off, the session
rests on the time, the pid and the count alone.
A client keeps the session of the server its snapshots are from. The first
frame that names another makes it forget every revision and snapshot it kept,
and blocks it was yet to write, and take that frame: a restarted server
counts from 1 again, and the revisions the client kept would have made it
refuse every block it has an older revision of. A rejected frame leaves the current session intact, including a valid
snapshot too large to keep for a block that has yet to load.

This replaces the blocks the restarted server sends. A block the client
holds that the server before edited and the one after did not stays as it
was until the client unloads it. For a world that is another one than the
one before, give the client a fresh terrain and stream as well. Frames of
two servers must not reach one client at once: a client follows the server
the last frame it took named, whichever is the older one.

A server of the version before 2 sends version 1 frames. A client takes
them by their revision as it always did, and learns no server from them:
after such a server restarts, call `reset_client()`. A client of the version
before 2 refuses a version 2 frame as malformed, so update the clients
before, or together with, the server.

## Writing your own

For deltas, custom delivery budgets or another protocol, use the
`VoxelTerrain` notifications directly. Give each remote player a viewer
with `network_peer_id` set. Turn off `requires_visuals` and
`requires_collisions` to keep only voxel data loaded.

| Member | What it gives |
|---|---|
| `VoxelViewer.network_peer_id` | The peer a viewer stands for. Use `0` when it is not networked. |
| `VoxelViewer.requires_data_block_notifications` | The terrain tells that viewer of each data block entering its reach. |
| `block_enter_notification_enabled`, `set_block_enter_notification_enabled(enabled)` | Report each loaded block to peer `0`. Off by default. |
| `_on_data_block_entered(info: VoxelDataBlockEnterInfo)` | Use `info.get_network_peer_id()`, `are_voxels_edited()`, `get_position()` and `get_lod_index()` to select a block. `get_voxels()` returns a copy or `null` if no data was present. |
| `area_edit_notification_enabled`, `set_area_edit_notification_enabled(enabled)` | Report each committed edit. Off by default. |
| `_on_area_edited(area_origin: Vector3i, area_size: Vector3i)` | Override in a script. The box an edit touched. |
| `get_viewer_network_peer_ids_in_area(area_origin: Vector3i, area_size: Vector3i) -> PackedInt32Array` | The peers of the viewers whose reach meets a box. |

## Limits

- Use an authenticated transport and accept snapshots only from your server.
  The replicator validates frame structure and block size. It provides no
  authentication or encryption.
- Both ends must use the same block size. `VoxelLodTerrain` does not
  support this replicator or the block notifications above.
- Synchronize [instance removals](instancing.md#removed-instances),
  modifiers, generators and stream settings separately.
- `VoxelTerrainMultiplayerSynchronizer` is unavailable.

## What is checked

The [replication scene](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-gdext/smoke_test/replication.gd)
passes frames directly between servers and clients in one Godot process.
It covers edits across block boundaries, revision deduplication, peer
movement, delayed loading, invalid frames, role checks and cleanup, and a
server that starts again: its first edit, at a revision below the one the
client keeps, is refused while the frame is made to name the server before,
and taken as it is.
The [core tests](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-core/src/terrain/replication.rs)
also exercise polling limits, cache eviction, that a snapshot evicted from
the cache is written when its block loads, that the snapshots yet to be
written take so many bytes only and that the one then dropped is taken when
the server sends it again, snapshots racing with loads, that a block is
compressed once for all its peers and kept only while one of them has yet to
be sent it, for no more blocks than 65,536 and no more bytes than 64 MiB, a
frame of a restarted server taken over the revision of the one
before, and a version 1 frame decoded and taken as it was.

Test delivery separately with your transport. Move a client across a block
boundary, edit both blocks on the server, then leave and reenter the area.
Verify that both edits remain and the server releases the peer's viewer
on disconnect.
