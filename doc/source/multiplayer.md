# Multiplayer

`VoxelTerrainReplicator` produces and consumes snapshots of edited blocks
on a fixed-resolution [`VoxelTerrain`](terrain_setup.md). The game manages
connections, player input and delivery. A client with the same generator,
seed, format and block library can generate untouched terrain locally.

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
the area. At most 65,536 blocks are kept at once; past that, a block is
compressed again for each peer.

## `VoxelTerrainReplicator`

| Member | Role | Behavior |
|---|---|---|
| `role`, `get_role()`, `set_role(role)` | Both | `ROLE_SERVER` (0, default) or `ROLE_CLIENT` (1). Saved with the scene. |
| `set_peer_area(peer_id, center, radius_blocks)` | Server | Create or move a peer's viewer. The terrain must be in the scene tree. |
| `remove_peer(peer_id)` | Server | Forget the peer's revisions and release its viewer. |
| `poll_outbound(peer_id)` | Server | Return up to 128 `PackedByteArray` frames per call. Poll each peer every network tick to drain backlogs. |
| `receive_frame(frame)` | Client | Return `true` for an accepted snapshot, including one cached for later. |
| `reset_client()` | Client | Forget cached snapshots and server revisions. |

Calling a method for the wrong role reports an error.

## What a client does with a frame

A version 1 frame has a 28-byte little-endian header. Fields in order are
kind (`u8`), version (`u16`), block XYZ (`3 × i32`), LOD (`u8`), revision
(`u64`) and payload length (`u32`). The payload uses the v4 block serializer
and LZ4 compression.

| Client state | Result |
|---|---|
| Block loaded | Apply the snapshot like a local edit and remesh. A configured stream can save the result. |
| Block absent | Cache the snapshot and serve it when the terrain requests the block. |
| Load already running | Keep the snapshot and apply it once the block is available. |
| Duplicate, older revision or malformed frame | Return `false` without changing the block. |

The cache holds up to 16,384 blocks and 64 MiB of compressed data. It
evicts least recently used entries first. An evicted snapshot can arrive
again when its block changes or the peer returns to the area.

Voxel and metadata changes advance the block revision. Viewer counts and
save completion can cause gaps in the sequence. Revisions restart with the
server process. On reconnection, call `reset_client()` and use a fresh
client terrain and stream to avoid reusing blocks from the previous world.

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
movement, delayed loading, invalid frames, role checks and cleanup.
The [core tests](https://github.com/sandsaber/Rivenfjord/blob/master/rust/voxel-core/src/terrain/replication.rs)
also exercise polling limits, cache eviction, snapshots racing with loads,
and that a block is compressed once for all its peers and kept only while one
of them has yet to be sent it.

Test delivery separately with your transport. Move a client across a block
boundary, edit both blocks on the server, then leave and reenter the area.
Verify that both edits remain and the server releases the peer's viewer
on disconnect.
