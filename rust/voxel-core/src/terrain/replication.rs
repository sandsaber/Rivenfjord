//! `terrain::replication` — the edited blocks an authoritative terrain
//! sends to the clients that watch them. The decisions are recorded in
//! [doc/source/multiplayer.md](../../../../doc/source/multiplayer.md).
//!
//! - The **server** is the only one that writes. [`ReplicationServer`] keeps
//!   one interest box per peer and, when polled for a peer, hands out a
//!   snapshot of each edited block in that box whose revision the peer has
//!   not had yet. A block the generator makes is never sent: the client makes
//!   it the same way. The bytes of a block are made once per revision, for
//!   every peer it goes to: they are kept for the peers that have yet to be
//!   shown the block while they are at most 65,536 blocks taking at most
//!   64 MiB, as a client's cache does, and are made again for each peer past
//!   either. The server waits to show a peer the blocks of its area until the
//!   peer is removed ([`ReplicationServer::remove_peer`]), which its
//!   transport must do when it leaves.
//! - The **client** takes a snapshot through [`ReplicationClient`]. A block
//!   its terrain holds is written in place. One it does not hold yet is kept
//!   in a cache that answers the terrain's loads before its own stream, so
//!   the block is edited the first time the client sees it, and again when it
//!   comes back after the client unloaded it. It is kept by the client itself
//!   as well, with its bytes, until the block is there to write it into: the
//!   cache evicts, and the server will not send that revision again.
//! - Every frame names the **session** of the server that made it, which a
//!   server has another of each time it starts. The revision of a block is
//!   counted from 1 at each start, so a client that is shown a block by a
//!   server started again forgets the revisions it kept, and takes the frame.
//!   A frame of version 1 names no server, and is taken by its revision as it
//!   always was.
//!
//! A message is a byte frame, for any transport: the MultiplayerAPI of a
//! game, ENet, WebSocket or UDP. Nothing here opens a connection.
//!
//! What is not here: edit deltas (an edit goes as whole blocks), blocks
//! above LOD0 (the client meshes its own) and anything a client would send
//! but a request.

use crate::math::{Box3i, Vector3i};
use crate::storage::{Allocator, VoxelBuffer};
use crate::streams::block_serializer;
use crate::streams::instance_data::InstanceBlockData;
use crate::streams::{
    FullLoadBlock, LoadResult, StreamResult, VoxelLoadQuery, VoxelSaveQuery, VoxelStream,
    VoxelStreamError,
};
use crate::terrain::area_finder::{box_subtraction, AreaError, AreaId, VoxelAreaFinder};
use crate::terrain::voxel_terrain_core::VoxelTerrainCore;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// The version of the frames a server makes. From it a frame carries the
/// session of its server, and a client that receives another than the one it
/// keeps snapshots of forgets their revisions, which began again.
pub const PROTOCOL_VERSION: u16 = 2;

/// The version of the frames a server made before they carried a session.
/// A client still takes them, and learns no server from them.
pub const PROTOCOL_VERSION_V1: u16 = 1;

const MSG_KIND_SNAPSHOT: u8 = 1;

/// Snapshots one poll hands out for a peer at the most. The rest waits for
/// its next poll: the poll runs on the main thread, and compressing a whole
/// edited area at once would hold a frame.
pub const MAX_SNAPSHOTS_PER_POLL: usize = 128;

/// Blocks a client keeps for the terrain when it does not hold them: those
/// the server sent ahead of its paging, and those it unloads.
pub const DEFAULT_CLIENT_CACHE_BLOCKS: usize = 16384;

/// What those blocks may take in compressed form.
pub const DEFAULT_CLIENT_CACHE_BYTES: usize = 64 * 1024 * 1024;

/// Changes the server keeps for the peers to catch up on. Beyond that, a
/// peer that did not poll in time is shown every edited block instead.
const MAX_RECORDED_CHANGES: usize = 1 << 16;

/// Blocks whose bytes the server keeps for the peers that have yet to be
/// shown them. A block is serialized once per revision, whatever the number
/// of peers; past this many waiting at once, it is once per peer again.
const MAX_KEPT_PAYLOADS: usize = MAX_RECORDED_CHANGES;

/// What those bytes may take together. A compressed block is tens of KiB, so
/// by count alone they would grow past a gigabyte, and a peer that is never
/// removed waits for its blocks for good: as a client's cache takes no more
/// than [`DEFAULT_CLIENT_CACHE_BYTES`], neither do they. Past the bound
/// nothing more is kept, and a block is serialized again for each peer, as
/// past [`MAX_KEPT_PAYLOADS`].
const MAX_KEPT_PAYLOAD_BYTES: usize = DEFAULT_CLIENT_CACHE_BYTES;

/// A serialized block snapshot: one LOD0 block in the v4 serializer bytes
/// (the same envelope region files store), with its server-side revision.
#[derive(Debug, Clone, PartialEq)]
pub struct BlockSnapshot {
    pub position_in_blocks: Vector3i,
    pub lod_index: u8,
    pub block_revision: u64,
    /// The session of the server that made the snapshot ([`ReplicationServer::session`]).
    /// A frame carries it; one made of a snapshot without a session is of
    /// version 1, and names no server.
    pub session: Option<u64>,
    pub payload: Vec<u8>,
}

impl BlockSnapshot {
    /// Serialize as a length-prefixed frame: `u8 kind | u16 version |
    /// i32 x | i32 y | i32 z | u8 lod | u64 revision | u64 session |
    /// u32 payload_len | payload`. A snapshot without a session is made into
    /// a version 1 frame, which is the same without `session`.
    pub fn encode(&self, dst: &mut Vec<u8>) {
        use crate::io::serialization::MemoryWriter;
        let mut w = MemoryWriter::little(dst);
        w.store_8(MSG_KIND_SNAPSHOT);
        w.store_16(if self.session.is_some() {
            PROTOCOL_VERSION
        } else {
            PROTOCOL_VERSION_V1
        });
        w.store_32(self.position_in_blocks.x as u32);
        w.store_32(self.position_in_blocks.y as u32);
        w.store_32(self.position_in_blocks.z as u32);
        w.store_8(self.lod_index);
        w.store_64(self.block_revision);
        if let Some(session) = self.session {
            w.store_64(session);
        }
        w.store_32(self.payload.len() as u32);
        w.store_buffer(&self.payload);
    }

    /// Decode one frame of either version from `src`; returns `None` on any
    /// mismatch (malformed frame, unknown version, truncated payload). A
    /// version 1 frame decodes with no session.
    pub fn decode(src: &[u8]) -> Option<BlockSnapshot> {
        use crate::io::serialization::{Endianness, MemoryReader};
        let mut r = MemoryReader::new(src, Endianness::LittleEndian);
        if r.try_get_8()? != MSG_KIND_SNAPSHOT {
            return None;
        }
        let version = r.try_get_16()?;
        if version != PROTOCOL_VERSION && version != PROTOCOL_VERSION_V1 {
            return None;
        }
        let x = r.try_get_32()? as i32;
        let y = r.try_get_32()? as i32;
        let z = r.try_get_32()? as i32;
        let lod_index = r.try_get_8()?;
        // The boundary is LOD0-only by design (multiplayer.md); a hostile
        // or version-skewed frame must die here, not two layers down in a
        // storage assert.
        if lod_index != 0 {
            return None;
        }
        let block_revision = r.try_get_64()?;
        let session = if version == PROTOCOL_VERSION {
            Some(r.try_get_64()?)
        } else {
            None
        };
        let len = r.try_get_32()? as usize;
        let payload = r.try_take(len)?.to_vec();
        if r.remaining() != 0 {
            return None;
        }
        Some(BlockSnapshot {
            position_in_blocks: Vector3i::new(x, y, z),
            lod_index,
            block_revision,
            session,
            payload,
        })
    }

    /// Decompress + deserialize the payload into `out` (the exact path a
    /// region-file load takes, `DecodeLimits`-guarded).
    pub fn materialize(&self, out: &mut VoxelBuffer) -> bool {
        block_serializer::decompress_and_deserialize(&self.payload, out).is_ok()
    }
}

/// The snapshots a client keeps for blocks its terrain does not hold: those
/// that arrived before the terrain loaded them, and those it unloaded. The
/// load tasks of the terrain read it and its replicator writes it, so both
/// go through the one lock. The least recently used block goes first when
/// the cache is full. What goes that way is the way a load takes: a block
/// the terrain does not hold yet comes as the generator made it and is
/// written from what the client keeps apart from the cache
/// ([`UnwrittenSnapshots`]), and one that was written and unloaded is the
/// generator's again until the server sends it next, where the stream of the
/// client did not save it.
#[derive(Debug)]
pub struct RemoteBlockCache {
    state: Mutex<CacheState>,
    max_blocks: usize,
    max_bytes: usize,
}

#[derive(Debug, Default)]
struct CacheState {
    blocks: HashMap<Vector3i, CachedBlock>,
    bytes: usize,
    /// Counts the uses of the entries. The lowest count is the one used
    /// longest ago.
    clock: u64,
}

#[derive(Debug)]
struct CachedBlock {
    revision: u64,
    payload: Vec<u8>,
    last_used: u64,
}

impl RemoteBlockCache {
    /// A cache of at most `max_blocks` blocks whose payloads take at most
    /// `max_bytes` together.
    pub fn new(max_blocks: usize, max_bytes: usize) -> Self {
        Self {
            state: Mutex::new(CacheState::default()),
            max_blocks,
            max_bytes,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, CacheState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// The revision of the snapshot kept for a block, when there is one.
    pub fn revision(&self, position: Vector3i) -> Option<u64> {
        let state = self.lock();
        state.blocks.get(&position).map(|block| block.revision)
    }

    /// A copy of the snapshot kept for a block, with its revision. Reading
    /// a block counts as using it.
    pub fn payload(&self, position: Vector3i) -> Option<(u64, Vec<u8>)> {
        let mut state = self.lock();
        state.clock = state.clock.wrapping_add(1);
        let now = state.clock;
        let block = state.blocks.get_mut(&position)?;
        block.last_used = now;
        Some((block.revision, block.payload.clone()))
    }

    /// Keep the snapshot of a block, in place of the one kept for it. Not
    /// kept, and `false`, when the payload alone is half the cache: such a
    /// block would empty the cache around it.
    pub fn insert(&self, position: Vector3i, revision: u64, payload: &[u8]) -> bool {
        if !self.can_keep(payload.len()) {
            return false;
        }
        let mut state = self.lock();
        state.clock = state.clock.wrapping_add(1);
        let now = state.clock;
        if let Some(old) = state.blocks.insert(
            position,
            CachedBlock {
                revision,
                payload: payload.to_vec(),
                last_used: now,
            },
        ) {
            state.bytes -= old.payload.len();
        }
        state.bytes += payload.len();
        if state.blocks.len() > self.max_blocks || state.bytes > self.max_bytes {
            evict_least_recently_used(&mut state, self.max_blocks, self.max_bytes);
        }
        true
    }

    fn can_keep(&self, bytes: usize) -> bool {
        self.max_blocks != 0 && bytes <= self.max_bytes / 2
    }

    /// Forget a superseded snapshot when its replacement cannot be cached.
    fn remove(&self, position: Vector3i) {
        let mut state = self.lock();
        if let Some(block) = state.blocks.remove(&position) {
            state.bytes -= block.payload.len();
        }
    }

    /// Forget every snapshot.
    pub fn clear(&self) {
        let mut state = self.lock();
        state.blocks.clear();
        state.bytes = 0;
    }

    /// How many blocks the cache keeps.
    pub fn len(&self) -> usize {
        self.lock().blocks.len()
    }

    /// Whether the cache keeps no block.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Brings a full cache down to seven eighths, so that the next eviction is
/// that many blocks away and the walk over the entries is paid rarely.
fn evict_least_recently_used(state: &mut CacheState, max_blocks: usize, max_bytes: usize) {
    let keep_blocks = max_blocks - max_blocks / 8;
    let keep_bytes = max_bytes - max_bytes / 8;
    let mut order: Vec<(u64, Vector3i)> = state
        .blocks
        .iter()
        .map(|(position, block)| (block.last_used, *position))
        .collect();
    order.sort_unstable_by_key(|(last_used, _)| *last_used);
    for (_, position) in order {
        if state.blocks.len() <= keep_blocks && state.bytes <= keep_bytes {
            break;
        }
        if let Some(block) = state.blocks.remove(&position) {
            state.bytes -= block.payload.len();
        }
    }
}

/// A snapshot the client is yet to write into its block.
#[derive(Debug)]
struct UnwrittenSnapshot {
    revision: u64,
    payload: Vec<u8>,
    /// When it came, among the snapshots yet to be written.
    received: u64,
}

/// The snapshots a client is yet to write into blocks its terrain did not
/// hold when they came, with their bytes. They are the client's own and not
/// the cache's: the cache evicts, and the server counts a revision as sent
/// once a peer had it, so a snapshot that went with what the cache evicted
/// was lost to the client for good.
///
/// A block is unwritten until the terrain holds it, which for most is a
/// moment. But the area the server sends is not all that the client's viewer
/// loads, and a block of the difference waits until the player goes there.
/// In a world with edits everywhere they add up, so what they take together
/// is bounded: past the bound the snapshot that came first goes, the one
/// that waited longest for a block that did not come.
#[derive(Debug)]
struct UnwrittenSnapshots {
    blocks: HashMap<Vector3i, UnwrittenSnapshot>,
    /// The blocks of `blocks` by when their snapshot came, the first first.
    order: BTreeMap<u64, Vector3i>,
    /// What the payloads take together.
    bytes: usize,
    /// What they may take together at the most.
    max_bytes: usize,
    /// When the next snapshot comes.
    received: u64,
}

impl UnwrittenSnapshots {
    fn new(max_bytes: usize) -> Self {
        Self {
            blocks: HashMap::new(),
            order: BTreeMap::new(),
            bytes: 0,
            max_bytes,
            received: 0,
        }
    }

    fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// The revision of the snapshot kept for a block, when there is one.
    fn revision(&self, position: Vector3i) -> Option<u64> {
        self.blocks.get(&position).map(|block| block.revision)
    }

    /// Keep the snapshot of a block, in place of the one kept for it and,
    /// where that is what makes room, of those that came before it. Not
    /// kept, and `false`, when its payload alone is more than the set may
    /// take: such a one would empty the set for a block.
    fn insert(&mut self, position: Vector3i, revision: u64, payload: &[u8]) -> bool {
        if payload.len() > self.max_bytes {
            return false;
        }
        // The one kept for the block may have come earlier: what replaces
        // it comes now.
        self.remove(position);
        while self.bytes > self.max_bytes - payload.len() {
            self.drop_first();
        }
        let received = self.received;
        self.received += 1;
        self.bytes += payload.len();
        self.order.insert(received, position);
        self.blocks.insert(
            position,
            UnwrittenSnapshot {
                revision,
                payload: payload.to_vec(),
                received,
            },
        );
        true
    }

    /// Forget the snapshot kept for a block, if there is one.
    fn remove(&mut self, position: Vector3i) {
        if let Some(block) = self.blocks.remove(&position) {
            self.order.remove(&block.received);
            self.bytes -= block.payload.len();
        }
    }

    /// Forget the snapshot that came first.
    fn drop_first(&mut self) {
        if let Some(position) = self.order.values().next().copied() {
            self.remove(position);
        }
    }

    /// Forget every snapshot.
    fn clear(&mut self) {
        self.blocks.clear();
        self.order.clear();
        self.bytes = 0;
    }
}

/// The stream of a client terrain: the snapshots the server sent come
/// before what the terrain's own stream holds. A block comes from a snapshot
/// as loaded, which is how a block a stream held is reported: it is an edit
/// that the terrain saves and unloads like any other. Everything else is
/// the terrain's stream.
struct RemoteBlockStream {
    inner: Arc<dyn VoxelStream>,
    cache: Arc<RemoteBlockCache>,
    /// The block size of the terrain, which every snapshot kept for it has.
    block_size: i32,
}

impl RemoteBlockStream {
    /// Puts a kept snapshot into the buffer a load filled, or refuses it.
    fn decode(&self, payload: &[u8], buffer: &mut VoxelBuffer) -> StreamResult<LoadResult> {
        block_serializer::decompress_and_deserialize(payload, buffer).map_err(|error| {
            VoxelStreamError::CorruptData(format!(
                "a snapshot the server sent does not decode: {error}"
            ))
        })?;
        // A snapshot that is not a block of this terrain is a setup the
        // player has to see, not a block to quietly drop or to hand over of
        // another size than the terrain expects.
        if buffer.size() != Vector3i::splat(self.block_size) {
            return Err(VoxelStreamError::BlockFormatMismatch(format!(
                "a snapshot the server sent is a block of {:?}, where the terrain has blocks of {}",
                buffer.size(),
                self.block_size
            )));
        }
        Ok(LoadResult::Found)
    }
}

impl VoxelStream for RemoteBlockStream {
    fn load_voxel_block(&self, query: VoxelLoadQuery<'_>) -> StreamResult<LoadResult> {
        if query.lod_index == 0 {
            if let Some((_, payload)) = self.cache.payload(query.position_in_blocks) {
                return self.decode(&payload, query.voxel_buffer);
            }
        }
        self.inner.load_voxel_block(query)
    }

    fn load_voxel_blocks(
        &self,
        queries: &mut [VoxelLoadQuery<'_>],
    ) -> Vec<StreamResult<LoadResult>> {
        // The cached blocks are answered here. The rest goes to the terrain's
        // stream together, where its own batching still applies.
        let mut answers: Vec<StreamResult<LoadResult>> = Vec::with_capacity(queries.len());
        let mut rest = Vec::new();
        for (index, query) in queries.iter_mut().enumerate() {
            let cached = if query.lod_index == 0 {
                self.cache
                    .payload(query.position_in_blocks)
                    .map(|(_, payload)| self.decode(&payload, query.voxel_buffer))
            } else {
                None
            };
            match cached {
                Some(answer) => answers.push(answer),
                None => {
                    // What the stream answers takes its place below.
                    answers.push(Ok(LoadResult::NotFound));
                    rest.push(index);
                }
            }
        }
        // One mutable pass over the queries again, so that no buffer is
        // borrowed twice while the questions for the stream are gathered.
        let mut rest_queries: Vec<VoxelLoadQuery<'_>> = Vec::with_capacity(rest.len());
        let mut wanted = rest.iter();
        let mut next = wanted.next();
        for (index, query) in queries.iter_mut().enumerate() {
            if next == Some(&index) {
                next = wanted.next();
                rest_queries.push(VoxelLoadQuery {
                    voxel_buffer: query.voxel_buffer,
                    position_in_blocks: query.position_in_blocks,
                    lod_index: query.lod_index,
                });
            }
        }
        let rest_answers = self.inner.load_voxel_blocks(&mut rest_queries);
        for (index, answer) in rest.into_iter().zip(rest_answers) {
            answers[index] = answer;
        }
        // A stream that answers fewer questions than it was asked leaves the
        // rest not found.
        answers
    }

    fn save_voxel_block(&self, query: VoxelSaveQuery<'_>) -> StreamResult<()> {
        self.inner.save_voxel_block(query)
    }

    fn save_voxel_blocks(&self, queries: &[VoxelSaveQuery<'_>]) -> Vec<StreamResult<()>> {
        self.inner.save_voxel_blocks(queries)
    }

    fn supports_loading_all_blocks(&self) -> bool {
        self.inner.supports_loading_all_blocks()
    }

    fn load_all_blocks(&self) -> StreamResult<Vec<FullLoadBlock>> {
        let mut blocks = self.inner.load_all_blocks()?;
        // A server snapshot wins at LOD0 just as for paged loads. Capture
        // the bounded cache once, then decode outside its lock.
        let mut cached: HashMap<_, _> = self
            .cache
            .lock()
            .blocks
            .iter()
            .map(|(&position, block)| (position, block.payload.clone()))
            .collect();
        if cached.is_empty() {
            return Ok(blocks);
        }
        for block in blocks.iter_mut().filter(|block| block.lod == 0) {
            if let Some(payload) = cached.remove(&block.position) {
                let out = block
                    .voxels
                    .get_or_insert_with(|| VoxelBuffer::new(Allocator::Default));
                self.decode(&payload, out)?;
            }
        }
        for (position, payload) in cached {
            let mut out = VoxelBuffer::new(Allocator::Default);
            self.decode(&payload, &mut out)?;
            blocks.push(FullLoadBlock {
                position,
                lod: 0,
                voxels: Some(out),
                instances: None,
            });
        }
        Ok(blocks)
    }

    // Replication overlays voxel loads only. Instance edits remain local.
    fn supports_instance_blocks(&self) -> bool {
        self.inner.supports_instance_blocks()
    }

    fn load_instance_block(
        &self,
        position: Vector3i,
        lod: u8,
    ) -> StreamResult<Option<InstanceBlockData>> {
        self.inner.load_instance_block(position, lod)
    }

    fn update_instance_block(
        &self,
        position: Vector3i,
        lod: u8,
        data: InstanceBlockData,
    ) -> StreamResult<()> {
        self.inner.update_instance_block(position, lod, data)
    }

    fn stored_format(&self) -> StreamResult<Option<crate::streams::StoredFormat>> {
        self.inner.stored_format()
    }

    fn get_used_channels_mask(&self) -> u8 {
        self.inner.get_used_channels_mask()
    }

    fn get_block_size_po2(&self) -> u8 {
        self.inner.get_block_size_po2()
    }

    fn get_lod_count(&self) -> u8 {
        self.inner.get_lod_count()
    }

    fn get_supported_save_mode(&self) -> crate::streams::SaveMode {
        self.inner.get_supported_save_mode()
    }

    fn get_supported_block_range(&self) -> Box3i {
        self.inner.get_supported_block_range()
    }

    fn flush(&self) -> StreamResult<()> {
        self.inner.flush()
    }

    fn get_save_generator_output(&self) -> bool {
        self.inner.get_save_generator_output()
    }
}

/// Server-side replication state: one interest box per peer, the edited
/// blocks the terrain holds, which of them each peer was sent, and the bytes
/// of the blocks a peer was sent that another has yet to be. Those bytes are
/// bounded in blocks and in what they take, for a peer that is never removed
/// waits for its blocks for good.
///
/// A poll does not walk the terrain. The edited blocks are looked for once
/// after each change of the terrain, and what changed since is kept for the
/// peers to catch up on; between changes a poll only looks at that.
pub struct ReplicationServer {
    /// What tells this run of the server from another. Every frame carries
    /// it, and a client that receives one of another server forgets the
    /// revisions it kept: that server began counting again.
    session: u64,
    interests: VoxelAreaFinder,
    peers: HashMap<AreaId, PeerOutbound>,
    /// The edited, resident blocks the last scan found, at the scan that saw
    /// them.
    edited: HashMap<Vector3i, EditedBlock>,
    /// The bytes of the blocks of `edited`, by position and at the revision
    /// they were made for. The first poll that sends a block at a revision
    /// makes them; the polls for the other peers take them, until no peer has
    /// yet to be shown the block at it.
    payloads: KeptPayloads,
    /// The most blocks whose bytes are kept at once: [`MAX_KEPT_PAYLOADS`],
    /// which a test lowers.
    max_kept_payloads: usize,
    /// The most those bytes may take together: [`MAX_KEPT_PAYLOAD_BYTES`],
    /// which a test lowers.
    max_kept_payload_bytes: usize,
    /// The blocks that came or changed at each scan, oldest first, until
    /// every peer has been shown them.
    changes: VecDeque<(u64, Vector3i)>,
    /// The number the next change takes. The first is 1: a peer has seen up
    /// to the number below the first change, which is 0, where there was
    /// none to see.
    next_change: u64,
    /// The stamp of the terrain at the last scan.
    scanned: Option<u64>,
    scans: u32,
    #[cfg(test)]
    scan_count: usize,
    /// How many blocks the polls serialized.
    #[cfg(test)]
    serialize_count: usize,
}

#[derive(Debug)]
struct EditedBlock {
    revision: u64,
    scan: u32,
}

/// The serializer bytes of a block at the revision they were made at. A block
/// is sent at its latest revision only, so those of a revision that is over
/// are kept for no one.
#[derive(Debug)]
struct KeptPayload {
    revision: u64,
    bytes: Vec<u8>,
}

/// The bytes kept for the peers, and what they take together. They go in and
/// out through the methods of this type alone, so that the two agree.
#[derive(Debug, Default)]
struct KeptPayloads {
    blocks: HashMap<Vector3i, KeptPayload>,
    /// The sum of the lengths of the bytes kept.
    bytes: usize,
}

impl KeptPayloads {
    /// The bytes kept for a block, when there are any.
    fn get(&self, position: &Vector3i) -> Option<&KeptPayload> {
        self.blocks.get(position)
    }

    /// How many blocks have their bytes kept.
    fn len(&self) -> usize {
        self.blocks.len()
    }

    /// Whether no block has its bytes kept.
    fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// What the bytes kept take together.
    fn bytes(&self) -> usize {
        self.bytes
    }

    /// Keep the bytes of a block, in place of those kept for it at another
    /// revision.
    fn insert(&mut self, position: Vector3i, kept: KeptPayload) {
        let bytes = kept.bytes.len();
        if let Some(old) = self.blocks.insert(position, kept) {
            self.bytes -= old.bytes.len();
        }
        self.bytes += bytes;
    }

    /// Keep nothing for a block any longer. Whether there was anything.
    fn remove(&mut self, position: &Vector3i) -> bool {
        match self.blocks.remove(position) {
            Some(old) => {
                self.bytes -= old.bytes.len();
                true
            }
            None => false,
        }
    }

    /// Keep nothing for a block that `keep` says no peer has yet to be shown.
    fn retain(&mut self, mut keep: impl FnMut(Vector3i, &KeptPayload) -> bool) {
        let Self { blocks, bytes } = self;
        blocks.retain(|position, kept| {
            if keep(*position, kept) {
                true
            } else {
                *bytes -= kept.bytes.len();
                false
            }
        });
    }
}

/// What a peer was sent, and what it has yet to be shown.
#[derive(Debug, Default)]
struct PeerOutbound {
    /// The peer's interest box, the one the finder holds for it.
    area: Box3i,
    /// The revision each block in the peer's area was last sent at.
    sent: HashMap<(i32, i32, i32), u64>,
    /// The last change the peer was shown.
    examined: u64,
    /// Whether the peer is shown every edited block at its next poll: it is
    /// new, or its area moved.
    rescan: bool,
    /// Blocks to send, as far as they are still edited and unsent.
    pending: VecDeque<Vector3i>,
    /// A position occurs at most once in `pending`. Its latest revision is
    /// fetched when sent, regardless of how often it changed while waiting.
    queued: HashSet<Vector3i>,
}

impl PeerOutbound {
    fn queue(&mut self, position: Vector3i) {
        if self.queued.insert(position) {
            self.pending.push_back(position);
        }
    }

    fn pop(&mut self) -> Option<Vector3i> {
        let position = self.pending.pop_front()?;
        self.queued.remove(&position);
        Some(position)
    }

    fn clear_pending(&mut self) {
        self.pending.clear();
        self.queued.clear();
    }
}

impl ReplicationServer {
    /// `cell_size` is in blocks; see [`VoxelAreaFinder`] for guidance
    /// (choose near the typical snapshot query size, e.g. one block).
    pub fn new(cell_size: i32) -> Self {
        Self {
            session: new_session(),
            interests: VoxelAreaFinder::new(cell_size),
            peers: HashMap::new(),
            edited: HashMap::new(),
            payloads: KeptPayloads::default(),
            max_kept_payloads: MAX_KEPT_PAYLOADS,
            max_kept_payload_bytes: MAX_KEPT_PAYLOAD_BYTES,
            changes: VecDeque::new(),
            next_change: 1,
            scanned: None,
            scans: 0,
            #[cfg(test)]
            scan_count: 0,
            #[cfg(test)]
            serialize_count: 0,
        }
    }

    /// The session every frame of this server carries: another one from
    /// another run of the server, or of another server.
    pub fn session(&self) -> u64 {
        self.session
    }

    /// How many blocks have their bytes kept for the peers that have yet to
    /// be shown them.
    pub fn kept_payload_count(&self) -> usize {
        self.payloads.len()
    }

    /// What the bytes kept for the peers take together, in compressed form.
    pub fn kept_payload_bytes(&self) -> usize {
        self.payloads.bytes()
    }

    /// The most the bytes kept for the peers may take together: 64 MiB, as
    /// much as a client's cache ([`DEFAULT_CLIENT_CACHE_BYTES`]). Past it a
    /// block is serialized again for each peer.
    pub fn max_kept_payload_bytes(&self) -> usize {
        self.max_kept_payload_bytes
    }

    /// Set (or move) a peer's interest box, in LOD0 block coordinates.
    /// Returns entered/exited block boxes so the transport can send
    /// interest updates if it wants to (snapshots are produced by
    /// [`Self::poll_outbound_for_peer`] regardless).
    pub fn set_peer_area(
        &mut self,
        peer: AreaId,
        area: Box3i,
    ) -> Result<(Vec<Box3i>, Vec<Box3i>), AreaError> {
        let previous = self.interests.area(peer);
        // `update` requires an existing peer; a new one inserts instead.
        if previous.is_some() {
            self.interests.update(peer, area)?;
        } else {
            self.interests.insert(peer, area)?;
        }
        let entered = match previous {
            Some(old) => box_subtraction(area, old),
            None => vec![area],
        };
        let exited = match previous {
            Some(old) => box_subtraction(old, area),
            None => Vec::new(),
        };
        if previous != Some(area) {
            let state = self.peers.entry(peer).or_default();
            state.area = area;
            // What was sent is forgotten where the peer left, where nothing
            // more will be sent, and in the parts just entered, which are
            // sent again: the client may have dropped them since.
            state.sent.retain(|key, _| {
                let position = Vector3i::new(key.0, key.1, key.2);
                area.contains_point(position)
                    && !entered.iter().any(|part| part.contains_point(position))
            });
            state.rescan = true;
            state.clear_pending();
        }
        // What was kept for this peer alone in the parts it left is kept for
        // no one now.
        drop_unawaited_in(&exited, &mut self.payloads, &self.peers);
        Ok((entered, exited))
    }

    /// Forget a peer. Its interest box goes with it, and so does what was
    /// kept for that peer alone.
    ///
    /// A transport calls it for every peer that leaves. Nothing else tells
    /// the server that a peer is gone: until then the server goes on waiting
    /// to show it the blocks of its area, and keeps their bytes for it. Once
    /// they take [`Self::max_kept_payload_bytes`] nothing more is kept for
    /// any peer, and each block is serialized again for each.
    pub fn remove_peer(&mut self, peer: AreaId) -> bool {
        self.peers.remove(&peer);
        let removed = self.interests.remove(peer);
        let Self {
            payloads, peers, ..
        } = self;
        payloads.retain(|position, kept| a_peer_awaits(peers, position, kept.revision));
        removed
    }

    /// Produce snapshots for `terrain`: for each peer, every resident LOD0
    /// block that is edited, in the peer's interest box, and at a revision
    /// the peer was not sent yet. Order is deterministic (sorted by peer id,
    /// then by the order the blocks changed). Pure generator blocks
    /// (`!is_edited()`) are never sent.
    pub fn poll_outbound(&mut self, terrain: &VoxelTerrainCore) -> Vec<(AreaId, BlockSnapshot)> {
        let mut peers: Vec<AreaId> = self.peers.keys().copied().collect();
        peers.sort_unstable();
        peers
            .into_iter()
            .flat_map(|peer| {
                self.poll_outbound_for_peer(terrain, peer)
                    .into_iter()
                    .map(move |snapshot| (peer, snapshot))
            })
            .collect()
    }

    /// Like [`Self::poll_outbound`] but for exactly one peer: a server polls
    /// each peer in turn, and must. Marking the frames of every peer sent on
    /// the first call would starve everyone else.
    pub fn poll_outbound_for_peer(
        &mut self,
        terrain: &VoxelTerrainCore,
        peer: AreaId,
    ) -> Vec<BlockSnapshot> {
        self.refresh(terrain);
        // The number of the last change, which is none when there was none.
        let latest = self.next_change - 1;
        let Self {
            session,
            peers,
            edited,
            changes,
            payloads,
            max_kept_payloads,
            max_kept_payload_bytes,
            #[cfg(test)]
            serialize_count,
            ..
        } = self;
        // The peer's own bookkeeping is taken out for the poll: the other
        // peers are asked who has yet to be shown a block while it runs.
        let Some(mut state) = peers.remove(&peer) else {
            return Vec::new();
        };
        let area = state.area;
        if state.rescan {
            for position in edited
                .keys()
                .filter(|position| area.contains_point(**position))
            {
                state.queue(*position);
            }
            state.rescan = false;
        } else {
            let unseen = changes.partition_point(|(number, _)| *number <= state.examined);
            for (_, position) in changes.iter().skip(unseen) {
                if area.contains_point(*position) {
                    state.queue(*position);
                }
            }
        }
        state.examined = latest;

        // A position that left the terrain cannot be sent. Bound the queue
        // by the resident edited set even under a steady churn of blocks.
        if state.pending.len() > edited.len() {
            state
                .pending
                .retain(|position| edited.contains_key(position));
            state
                .queued
                .retain(|position| edited.contains_key(position));
        }

        let mut out = Vec::new();
        while out.len() < MAX_SNAPSHOTS_PER_POLL {
            let Some(position) = state.pop() else {
                break;
            };
            // Left the terrain, or stopped being edited, since it was queued.
            let Some(block) = edited.get(&position) else {
                continue;
            };
            let key = (position.x, position.y, position.z);
            if state
                .sent
                .get(&key)
                .is_some_and(|sent| *sent >= block.revision)
            {
                continue;
            }
            // The bytes of a block are made once at a revision: the first
            // peer to be shown it has them made, and they are kept for the
            // peers that have yet to be. They are not kept past the bound in
            // blocks or in bytes: then they are made again for each peer.
            let payload = match payloads.get(&position) {
                Some(kept) if kept.revision == block.revision => kept.bytes.clone(),
                _ => {
                    let Some(bytes) = serialize_block(terrain, position) else {
                        continue;
                    };
                    #[cfg(test)]
                    {
                        *serialize_count += 1;
                    }
                    if payloads.len() < *max_kept_payloads
                        && payloads.bytes() + bytes.len() <= *max_kept_payload_bytes
                        && a_peer_awaits(peers, position, block.revision)
                    {
                        payloads.insert(
                            position,
                            KeptPayload {
                                revision: block.revision,
                                bytes: bytes.clone(),
                            },
                        );
                    }
                    bytes
                }
            };
            state.sent.insert(key, block.revision);
            out.push(BlockSnapshot {
                position_in_blocks: position,
                lod_index: 0,
                block_revision: block.revision,
                session: Some(*session),
                payload,
            });
        }
        peers.insert(peer, state);
        drop_changes_everyone_saw(changes, peers);
        // What was kept is kept no longer once no peer has yet to be shown it.
        let Self {
            payloads, peers, ..
        } = self;
        if !payloads.is_empty() {
            for snapshot in &out {
                let position = snapshot.position_in_blocks;
                if payloads
                    .get(&position)
                    .is_some_and(|kept| !a_peer_awaits(peers, position, kept.revision))
                {
                    payloads.remove(&position);
                }
            }
        }
        out
    }

    /// Brings the picture of the edited blocks up to date with the terrain,
    /// if anything in it changed since the last poll. One walk of the
    /// terrain's LOD0 blocks per change, for every peer.
    fn refresh(&mut self, terrain: &VoxelTerrainCore) {
        let stamp = terrain.data().edit_change_stamp();
        if self.scanned == Some(stamp) {
            return;
        }
        self.scanned = Some(stamp);
        self.scans = self.scans.wrapping_add(1);
        #[cfg(test)]
        {
            self.scan_count += 1;
        }
        let scan = self.scans;
        let Self {
            edited,
            changes,
            next_change,
            payloads,
            ..
        } = self;
        terrain
            .data()
            .for_each_edited_block(0, |position, revision, _voxels| {
                match edited.entry(position) {
                    std::collections::hash_map::Entry::Occupied(mut entry) => {
                        let block = entry.get_mut();
                        block.scan = scan;
                        if block.revision != revision {
                            block.revision = revision;
                            changes.push_back((*next_change, position));
                            *next_change += 1;
                        }
                    }
                    std::collections::hash_map::Entry::Vacant(entry) => {
                        entry.insert(EditedBlock { revision, scan });
                        changes.push_back((*next_change, position));
                        *next_change += 1;
                    }
                }
            });
        // A block that left, or that is no longer edited, has nothing to
        // send. A peer that queued it finds it gone when it gets to it.
        edited.retain(|position, block| {
            if block.scan == scan {
                return true;
            }
            let key = (position.x, position.y, position.z);
            for peer in self.peers.values_mut() {
                peer.sent.remove(&key);
            }
            false
        });
        // Nor have its bytes at a revision that is over.
        payloads.retain(|position, kept| {
            edited
                .get(&position)
                .is_some_and(|block| block.revision == kept.revision)
        });
        if changes.len() > MAX_RECORDED_CHANGES {
            for peer in self.peers.values_mut() {
                peer.rescan = true;
                peer.clear_pending();
            }
            self.changes.clear();
        }
    }
}

/// The session of a server that starts: the nanoseconds at which it starts,
/// its process, how many servers started before it in that process, and the
/// seed of its process ([`process_seed`]), as one number. Two starts that
/// differ in no term are one session, and two that differ in any term are
/// two. A server started again differs by the time; two of one process that
/// start the same nanosecond differ by the count; two processes that have
/// one pid and start in one nanosecond, as in two containers, or after the
/// clock went back and the pid was taken again, differ by the seed.
fn new_session() -> u64 {
    static STARTED: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| u64::try_from(elapsed.as_nanos()).unwrap_or(0))
        .unwrap_or(0);
    let started = STARTED.fetch_add(1, Ordering::Relaxed);
    mix_session(nanos, std::process::id(), started, process_seed())
}

/// The four terms of a session as one number. Two starts that differ in no
/// term give the same number, and two that differ in any one give two: each
/// term goes in as itself times an odd constant, so a term that differs
/// makes the sum differ, and the mixing that follows turns two sums that
/// differ into two numbers that differ.
fn mix_session(nanos: u64, process: u32, started: u64, seed: u64) -> u64 {
    let mut mixed = nanos
        .wrapping_add(u64::from(process).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(started.wrapping_mul(0xD1B5_4A32_D192_ED03))
        .wrapping_add(seed.wrapping_mul(0x2545_F491_4F6C_DD1D));
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

/// Bits a process has that neither its pid nor the clock knows, read once
/// in a process. Two servers that have one pid and start in one nanosecond,
/// with as many servers started before each, are told apart by these alone.
///
/// On unix the kernel gives them: eight bytes of `/dev/urandom`, which two
/// processes never read alike, whatever their pid, in a container as well,
/// and whatever the clock says. The file is opened through `std::fs` and
/// read once. Where it cannot be read, and on any other system, the seed is
/// where the loader and the kernel put the code and the stack of the
/// process: an address of its own in each process as long as address-space
/// randomization is on. Where it is off, the two can be one address in two
/// processes, and the session then rests on the time, the pid and the count,
/// as it did before the seed.
fn process_seed() -> u64 {
    static SEED: OnceLock<u64> = OnceLock::new();
    *SEED.get_or_init(|| {
        os_random_u64().unwrap_or_else(|| {
            // Neither address is read through; each is only taken.
            let code = &SEED as *const OnceLock<u64> as usize as u64;
            let stack = std::hint::black_box(&code) as *const u64 as usize as u64;
            mix_session(code, 0, stack, 0)
        })
    })
}

/// Eight bytes of the kernel's random, on unix; `None` everywhere else and
/// where the file cannot be read.
#[cfg(unix)]
fn os_random_u64() -> Option<u64> {
    use std::io::Read;
    let mut bytes = [0u8; 8];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .ok()?;
    Some(u64::from_ne_bytes(bytes))
}

/// The kernel's file is not on every system; the seed of [`process_seed`]
/// says what stands in.
#[cfg(not(unix))]
fn os_random_u64() -> Option<u64> {
    None
}

/// The serializer bytes of an edited block of the terrain, compressed as
/// region files compress them. `None` when the block is gone, was not
/// edited after all, or cannot be compressed.
fn serialize_block(terrain: &VoxelTerrainCore, position: Vector3i) -> Option<Vec<u8>> {
    let data = terrain.data();
    if !data.block_is_edited(position, 0) {
        return None;
    }
    data.compressed_block(position, 0)
}

/// Drops the changes every peer was shown. A peer that will look at every
/// edited block does not need them.
fn drop_changes_everyone_saw(
    changes: &mut VecDeque<(u64, Vector3i)>,
    peers: &HashMap<AreaId, PeerOutbound>,
) {
    let Some(oldest) = peers
        .values()
        .filter(|peer| !peer.rescan)
        .map(|peer| peer.examined)
        .min()
    else {
        changes.clear();
        return;
    };
    let seen = changes.partition_point(|(number, _)| *number <= oldest);
    changes.drain(..seen);
}

/// Whether a peer has yet to be shown the block at a revision: the block is
/// in the peer's area, and the peer was not sent it at that revision. Such a
/// peer is sent it at one of its polls.
fn a_peer_awaits(peers: &HashMap<AreaId, PeerOutbound>, position: Vector3i, revision: u64) -> bool {
    let key = (position.x, position.y, position.z);
    peers.values().any(|state| {
        state.area.contains_point(position)
            && state.sent.get(&key).is_none_or(|sent| *sent < revision)
    })
}

/// Drops the bytes kept, for the blocks of `left`, that no peer has yet to be
/// shown. The parts are walked no further than one block more than there are
/// kept: past that, every kept block is looked at instead, the shorter way
/// to those among them that lie in `left`.
fn drop_unawaited_in(
    left: &[Box3i],
    payloads: &mut KeptPayloads,
    peers: &HashMap<AreaId, PeerOutbound>,
) {
    let mut unawaited = Vec::new();
    let mut looked = 0;
    for position in left
        .iter()
        .flat_map(|part| part.iter_cells_zxy())
        .take(payloads.len().saturating_add(1))
    {
        looked += 1;
        if payloads
            .get(&position)
            .is_some_and(|kept| !a_peer_awaits(peers, position, kept.revision))
        {
            unawaited.push(position);
        }
    }
    if looked > payloads.len() {
        payloads.retain(|position, kept| a_peer_awaits(peers, position, kept.revision));
    } else {
        for position in unawaited {
            payloads.remove(&position);
        }
    }
}

/// Client-side application of snapshots, and the cache the terrain's stream
/// reads. The revision of a snapshot orders it against what the client keeps
/// for the same block: an older one, or one it already has, changes nothing.
/// The revisions are a server's own: a frame that names another server than
/// the one the snapshots kept are from makes the client forget them first.
pub struct ReplicationClient {
    cache: Arc<RemoteBlockCache>,
    /// The stream this client gave its terrain, when it gave it one.
    stream: Option<Arc<RemoteBlockStream>>,
    /// Blocks whose snapshot the terrain does not hold yet, with the bytes
    /// to write. Their load may have asked the stream before the snapshot
    /// came: they are written when the terrain holds them, by
    /// [`Self::catch_up`].
    unwritten: UnwrittenSnapshots,
    /// The session of the server the snapshots kept are from, once a frame
    /// named one. A frame of another session is the first of another server,
    /// or of one started again: its revisions began again, and none of what
    /// is kept describes its world.
    session: Option<u64>,
}

impl Default for ReplicationClient {
    fn default() -> Self {
        Self::new()
    }
}

impl ReplicationClient {
    /// A client that keeps up to [`DEFAULT_CLIENT_CACHE_BLOCKS`] blocks of up
    /// to [`DEFAULT_CLIENT_CACHE_BYTES`] together.
    pub fn new() -> Self {
        Self::with_cache_capacity(DEFAULT_CLIENT_CACHE_BLOCKS, DEFAULT_CLIENT_CACHE_BYTES)
    }

    /// A client that keeps at most `max_blocks` blocks whose payloads take at
    /// most `max_bytes` together. The snapshots it is yet to write take at
    /// most `max_bytes` together as well, apart from the cache.
    pub fn with_cache_capacity(max_blocks: usize, max_bytes: usize) -> Self {
        Self {
            cache: Arc::new(RemoteBlockCache::new(max_blocks, max_bytes)),
            stream: None,
            unwritten: UnwrittenSnapshots::new(max_bytes),
            session: None,
        }
    }

    /// Apply one frame. Returns `true` when the snapshot was taken: written
    /// into the block the terrain holds, or kept for when it loads one it
    /// does not hold.
    pub fn apply_frame(&mut self, terrain: &mut VoxelTerrainCore, frame: &[u8]) -> bool {
        let Some(snapshot) = BlockSnapshot::decode(frame) else {
            return false;
        };
        self.apply_snapshot(terrain, &snapshot)
    }

    pub fn apply_snapshot(
        &mut self,
        terrain: &mut VoxelTerrainCore,
        snapshot: &BlockSnapshot,
    ) -> bool {
        let position = snapshot.position_in_blocks;
        // The boundary is LOD0-only. The client keeps nothing above it.
        if snapshot.lod_index != 0 {
            return false;
        }
        // A frame that names a server the snapshots kept are not from. What
        // is kept is forgotten before this one is taken, as by [`Self::reset`]:
        // its revisions began again, and the ones kept say nothing of it.
        // That waits until the frame is one to keep, below. A frame of
        // version 1 names no server, and is taken as it always was.
        let another_server = snapshot
            .session
            .is_some_and(|session| self.session != Some(session));
        if !another_server
            && self
                .kept_revision(position)
                .is_some_and(|kept| kept >= snapshot.block_revision)
        {
            // The client has that revision or a newer one: in the block, or
            // kept for when it loads.
            return false;
        }
        let mut voxels = VoxelBuffer::new(Allocator::Default);
        // A payload that does not decode is kept nowhere, nor one that is a
        // block of another size than this terrain's.
        let block_size = i32::try_from(terrain.data().block_size()).unwrap_or(0);
        if !snapshot.materialize(&mut voxels) || voxels.size() != Vector3i::splat(block_size) {
            return false;
        }
        // First establish whether this snapshot can be taken. If the terrain
        // does not hold it and neither store has space for it, even a valid
        // frame from a new session must leave the previous session intact.
        let installed = terrain.try_install_remote_block(position, 0, voxels);
        if !installed
            && !self.cache.can_keep(snapshot.payload.len())
            && snapshot.payload.len() > self.unwritten.max_bytes
        {
            return false;
        }
        if another_server {
            self.reset();
            self.session = snapshot.session;
        }
        self.give_stream(terrain);
        if !self
            .cache
            .insert(position, snapshot.block_revision, &snapshot.payload)
        {
            // An older cached snapshot would otherwise be served when a
            // block whose newer snapshot was accepted unloads and reloads.
            self.cache.remove(position);
        }
        // A block the terrain holds takes its content now. One it does not
        // hold takes it from the stream when it loads: put in the storage
        // ahead of the terrain, it would be one the terrain finds tracked
        // and absent when it comes to load or unload it. What is kept for
        // that block is kept here too, until it is written: the cache may
        // evict it, and the server will not send that revision again.
        if installed {
            self.unwritten.remove(position);
            return true;
        }
        if !self
            .unwritten
            .insert(position, snapshot.block_revision, &snapshot.payload)
        {
            self.unwritten.remove(position);
        }
        true
    }

    /// Whether a snapshot is kept for a block the terrain did not hold yet.
    /// Such a client calls [`Self::catch_up`] every tick.
    pub fn has_unwritten_snapshots(&self) -> bool {
        !self.unwritten.is_empty()
    }

    /// Writes the snapshots the terrain did not hold when they came into the
    /// blocks it holds now. A load that asked for its block before the
    /// snapshot arrived brings the generator's block, and only this writes
    /// the snapshot into it; a load that took the snapshot from the stream
    /// is left alone, so its block is meshed once. Returns how many blocks
    /// were written.
    pub fn catch_up(&mut self, terrain: &mut VoxelTerrainCore) -> usize {
        if self.unwritten.is_empty() {
            return 0;
        }
        let mut written = 0;
        let mut done: Vec<Vector3i> = Vec::new();
        for (position, snapshot) in &self.unwritten.blocks {
            let data = terrain.data();
            // Not loaded yet.
            if !data.block_has_voxels(*position, 0) {
                continue;
            }
            // Compare canonical bytes, independent of the compression envelope.
            // Decode once, outside the terrain lock. A cache hit needs no
            // compression, second install or remesh.
            let mut raw = Vec::new();
            if crate::streams::compressed_data::decompress(&snapshot.payload, &mut raw).is_err()
                || data.with_resident_voxels(*position, 0, |current| {
                    let mut bytes = Vec::new();
                    block_serializer::serialize(current, &mut bytes).is_ok() && bytes == raw
                }) == Some(true)
            {
                done.push(*position);
                continue;
            }
            let mut voxels = VoxelBuffer::new(Allocator::Default);
            if !matches!(
                block_serializer::deserialize(&raw, &mut voxels),
                Ok(()) | Err(block_serializer::Error::MetadataSkipped)
            ) {
                done.push(*position);
                continue;
            }
            // A block the terrain holds but cannot take an edit into now is
            // left for the next tick.
            if !terrain.try_install_remote_block(*position, 0, voxels) {
                continue;
            }
            written += 1;
            done.push(*position);
        }
        for position in done {
            self.unwritten.remove(position);
        }
        written
    }

    /// Forget every snapshot and every revision, and the server they are
    /// from. For a client that joins a server again, or whose server
    /// restarted: the revisions of that server begin again, and none of what
    /// the client kept describes its world. The blocks the terrain's own
    /// stream saved stay that stream's. A client comes to this by itself
    /// when a frame names another server than the one it keeps snapshots of.
    pub fn reset(&mut self) {
        self.cache.clear();
        self.unwritten.clear();
        self.session = None;
    }

    /// The session of the server the snapshots kept are from, once a frame
    /// named one.
    pub fn session(&self) -> Option<u64> {
        self.session
    }

    /// The revision of the snapshot kept for a block, if the client keeps
    /// one: in the cache, or among those it is yet to write.
    pub fn kept_revision(&self, position: Vector3i) -> Option<u64> {
        [
            self.cache.revision(position),
            self.unwritten.revision(position),
        ]
        .into_iter()
        .flatten()
        .max()
    }

    /// How many blocks the client keeps for its terrain.
    pub fn cached_block_count(&self) -> usize {
        self.cache.len()
    }

    /// Makes the stream of the terrain answer from the cache first, once.
    fn give_stream(&mut self, terrain: &mut VoxelTerrainCore) {
        let current = terrain.stream();
        if let Some(mine) = &self.stream {
            let mine: Arc<dyn VoxelStream> = mine.clone();
            if Arc::ptr_eq(current, &mine) {
                return;
            }
        }
        let stream = Arc::new(RemoteBlockStream {
            inner: current.clone(),
            cache: self.cache.clone(),
            block_size: i32::try_from(terrain.data().block_size()).unwrap_or(0),
        });
        terrain.install_load_overlay(stream.clone());
        self.stream = Some(stream);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edition::ops::EditMode;
    use crate::storage::{ChannelId, MetadataValue};
    use crate::terrain::voxel_terrain_core::ViewerUpdate;

    fn viewer_at(id: u32) -> ViewerUpdate {
        ViewerUpdate {
            id,
            world_position_voxels: Vector3i::zero(),
            horizontal_view_distance_voxels: 16,
            vertical_view_distance_voxels: 16,
            demand: crate::terrain::clipbox_coordinator::MeshDemand {
                visuals: true,
                collisions: true,
            },
        }
    }

    fn make_terrain(edited: bool) -> VoxelTerrainCore {
        let mut data = crate::storage::VoxelData::new();
        data.set_bounds(Box3i::new(Vector3i::splat(-1024), Vector3i::splat(2048)));
        data.set_streaming_enabled(false);
        data.set_full_load_completed(true);
        let mut core = VoxelTerrainCore::legacy_variable_lod_for_parity(
            data,
            std::sync::Arc::new(crate::streams::MemoryStream::new()),
            crate::engine::MeshingDependency::new(
                std::sync::Arc::new(crate::meshers::TransvoxelMesher::new()),
                None,
            ),
            1,
        );
        if edited {
            let _ = core.try_process(&[viewer_at(1)]).unwrap();
            let _ = core
                .try_edit_box(
                    Vector3i::new(1, 1, 1),
                    Vector3i::new(4, 4, 4),
                    ChannelId::Sdf.index(),
                    EditMode::Set,
                    0,
                )
                .unwrap();
            let _ = core
                .try_edit_voxel_metadata(
                    Vector3i::new(2, 2, 2),
                    Some(MetadataValue::Text("server".into())),
                )
                .unwrap();
        }
        core
    }

    #[test]
    fn nonzero_block_replicates_to_same_position() {
        // Regression: for_each_edited_block once yielded voxel origins —
        // only block (0,0,0) ever matched its own snapshot lookup.
        let mut server = make_terrain(true);
        // A second viewer covering block (2,2,2) so the edit materializes
        // there; paging needs several ticks (task schedule + install).
        let viewer2 = ViewerUpdate {
            id: 2,
            world_position_voxels: Vector3i::splat(40),
            horizontal_view_distance_voxels: 16,
            vertical_view_distance_voxels: 16,
            demand: crate::terrain::clipbox_coordinator::MeshDemand {
                visuals: true,
                collisions: true,
            },
        };
        for _ in 0..20 {
            let _ = server.try_process(&[viewer2]).unwrap();
            if server
                .data()
                .block_snapshot(Vector3i::new(2, 2, 2), 0)
                .is_some()
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(
            server
                .try_edit_voxel(5, Vector3i::new(33, 34, 35), ChannelId::Sdf.index())
                .unwrap()
                .is_some(),
            "edit must materialize block (2,2,2)"
        );
        let mut client = make_terrain(false);
        let mut protocol = ReplicationServer::new(8);
        protocol
            .set_peer_area(9, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        let frames = protocol.poll_outbound_for_peer(&server, 9);
        assert!(
            frames
                .iter()
                .any(|s| s.position_in_blocks == Vector3i::new(2, 2, 2)),
            "block (2,2,2) must be captured, got {:?}",
            frames
                .iter()
                .map(|f| f.position_in_blocks)
                .collect::<Vec<_>>()
        );
        let mut rx = ReplicationClient::new();
        let mut installed = 0;
        for snapshot in frames {
            if rx.apply_snapshot(&mut client, &snapshot) {
                installed += 1;
            }
        }
        assert!(installed >= 1);
        assert_eq!(
            client
                .data()
                .block_snapshot(Vector3i::new(2, 2, 2), 0)
                .map(|b| b.is_edited()),
            Some(true)
        );
    }

    #[test]
    fn viewer_churn_and_save_bookkeeping_do_not_resend_payloads() {
        let mut server = make_terrain(true);
        let mut protocol = ReplicationServer::new(8);
        let area = Box3i::new(Vector3i::zero(), Vector3i::splat(1));
        protocol.set_peer_area(1, area).unwrap();
        let initial = protocol.poll_outbound_for_peer(&server, 1);
        assert_eq!(initial.len(), 1);
        let mut other = viewer_at(2);
        other.demand = Default::default();
        server.try_process(&[viewer_at(1), other]).unwrap();
        assert!(protocol.poll_outbound_for_peer(&server, 1).is_empty());
        protocol.set_peer_area(2, area).unwrap();
        assert_eq!(protocol.poll_outbound_for_peer(&server, 2), initial);
        server.try_process(&[viewer_at(1)]).unwrap();
        server.flush_pending_saves().unwrap();
        assert!(protocol.poll_outbound(&server).is_empty());
        assert_eq!(
            protocol.scan_count, 1,
            "viewer and save bookkeeping cannot change a payload"
        );
        server
            .try_edit_voxel_metadata(Vector3i::new(2, 2, 2), None)
            .unwrap();
        for peer in [1, 2] {
            let update = protocol.poll_outbound_for_peer(&server, peer);
            assert_eq!(update.len(), 1);
            assert!(update[0].block_revision > initial[0].block_revision);
        }
    }

    #[test]
    fn per_peer_poll_does_not_starve_other_peers() {
        // Regression: the all-peers poll marked every peer's frames sent on
        // the first call, so the second peer's poll came back empty.
        let server = make_terrain(true);
        let mut protocol = ReplicationServer::new(8);
        let area = Box3i::new(Vector3i::splat(-4), Vector3i::splat(8));
        protocol.set_peer_area(1, area).unwrap();
        protocol.set_peer_area(2, area).unwrap();
        assert!(!protocol.poll_outbound_for_peer(&server, 1).is_empty());
        assert!(
            !protocol.poll_outbound_for_peer(&server, 2).is_empty(),
            "peer 2 must not be starved by peer 1's poll"
        );
        // And both are quiet now.
        assert!(protocol.poll_outbound_for_peer(&server, 1).is_empty());
        assert!(protocol.poll_outbound_for_peer(&server, 2).is_empty());
    }

    #[test]
    fn frame_round_trips() {
        let snapshot = BlockSnapshot {
            position_in_blocks: Vector3i::new(-1, 2, 3),
            lod_index: 0,
            block_revision: 9,
            session: Some(0x0123_4567_89AB_CDEF),
            payload: vec![1, 2, 3, 4, 5],
        };
        let mut frame = Vec::new();
        snapshot.encode(&mut frame);
        assert_eq!(BlockSnapshot::decode(&frame), Some(snapshot.clone()));
        // Truncated / junk frames are rejected, and so is one with bytes
        // after its payload.
        assert_eq!(BlockSnapshot::decode(&frame[..frame.len() - 1]), None);
        assert_eq!(BlockSnapshot::decode(&[9, 1, 0]), None);
        let mut longer = frame.clone();
        longer.push(0);
        assert_eq!(BlockSnapshot::decode(&longer), None);
        // A frame is 36 bytes and its payload: fixed head, little endian.
        assert_eq!(frame.len(), 36 + 5);
        assert_eq!(frame[0], 1);
        assert_eq!(
            (u16::from(frame[2]) << 8) | u16::from(frame[1]),
            PROTOCOL_VERSION
        );
        let position_bytes: [u8; 4] = frame[3..7].try_into().unwrap();
        assert_eq!(i32::from_le_bytes(position_bytes), -1);
        // The session follows the revision.
        let session_bytes: [u8; 8] = frame[24..32].try_into().unwrap();
        assert_eq!(u64::from_le_bytes(session_bytes), 0x0123_4567_89AB_CDEF);
        let len_bytes: [u8; 4] = frame[32..36].try_into().unwrap();
        assert_eq!(u32::from_le_bytes(len_bytes), 5);
        // A frame of version 1 is the same without the session, and decodes
        // as it did: as naming no server.
        let without_session = BlockSnapshot {
            session: None,
            ..snapshot.clone()
        };
        let mut old_frame = Vec::new();
        without_session.encode(&mut old_frame);
        assert_eq!(old_frame.len(), 28 + 5);
        assert_eq!(
            (u16::from(old_frame[2]) << 8) | u16::from(old_frame[1]),
            PROTOCOL_VERSION_V1
        );
        // The kind and what follows the version are the same; only the
        // version differs, and the session is not there.
        assert_eq!(&old_frame[..1], &frame[..1]);
        assert_eq!(&old_frame[3..24], &frame[3..24]);
        assert_eq!(&old_frame[24..], &frame[32..]);
        assert_eq!(
            BlockSnapshot::decode(&old_frame),
            Some(without_session.clone())
        );
        assert_eq!(
            BlockSnapshot::decode(&old_frame[..old_frame.len() - 1]),
            None
        );
        // A version that never was is refused.
        let mut never = old_frame.clone();
        never[1] = 3;
        assert_eq!(BlockSnapshot::decode(&never), None);
    }

    #[test]
    fn edited_blocks_reach_interested_peer_with_metadata() {
        let server = make_terrain(true);
        let mut client = make_terrain(false);
        let mut protocol = ReplicationServer::new(8);
        protocol
            .set_peer_area(7, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();

        let outbound = protocol.poll_outbound(&server);
        assert!(!outbound.is_empty(), "edited block must be sent");

        let (peer, snapshot) = &outbound[0];
        assert_eq!(*peer, 7);
        assert_eq!(snapshot.position_in_blocks, Vector3i::zero());
        assert!(snapshot.block_revision >= 1);

        let mut frame = Vec::new();
        snapshot.encode(&mut frame);
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_frame(&mut client, &frame));

        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Text("server".into()))
        );

        // Second poll without edits sends nothing new.
        assert!(protocol.poll_outbound(&server).is_empty());
        // Re-delivering the same frame is dropped by revision ordering.
        assert!(!rx.apply_frame(&mut client, &frame));
    }

    /// A client that pages the blocks in around its viewer, as the Godot
    /// terrain does.
    fn streaming_client() -> VoxelTerrainCore {
        streaming_terrain_with(Arc::new(crate::meshers::TransvoxelMesher::new()))
    }

    /// [`streaming_client`], meshed by `mesher`.
    fn streaming_terrain_with(mesher: Arc<dyn crate::meshers::VoxelMesher>) -> VoxelTerrainCore {
        use std::sync::Arc;
        let mut data = crate::storage::VoxelData::new();
        data.set_bounds(Box3i::new(Vector3i::splat(-1024), Vector3i::splat(2048)));
        let generator: Arc<dyn crate::generators::base::VoxelGenerator> =
            Arc::new(crate::generators::simple::Flat::default());
        data.set_generator(Some(generator.clone()));
        let block_size = i32::try_from(data.block_size()).unwrap();
        let meshing = crate::engine::MeshingDependency::new(mesher, Some(generator));
        let settings = crate::terrain::lod_clipbox::LodClipboxSettings {
            data_block_size: block_size,
            mesh_block_size: block_size,
            lod_count: 1,
            lod0_distance_voxels: 48,
            secondary_distance_voxels: 96,
            unload_hysteresis_blocks: 2,
        };
        VoxelTerrainCore::new_variable_lod(
            data,
            Arc::new(crate::streams::MemoryStream::new()),
            meshing,
            settings,
        )
        .expect("a streaming client")
    }

    fn first_snapshot(server: &VoxelTerrainCore) -> BlockSnapshot {
        let mut protocol = ReplicationServer::new(8);
        protocol
            .set_peer_area(7, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        let snapshot = protocol.poll_outbound_for_peer(server, 7).remove(0);
        assert_eq!(snapshot.position_in_blocks, Vector3i::zero());
        snapshot
    }

    #[test]
    fn a_snapshot_of_a_held_block_edits_it_in_place() {
        // Regression: the snapshot replaced the entry of a block the client
        // held, which lost the view its viewer had on it, and the terrain
        // failed to shut down over a block tracked and absent.
        let server = make_terrain(true);
        let mut client = streaming_client();
        for _ in 0..400 {
            let _ = client.try_process(&[viewer_at(1)]).unwrap();
            client.wait_for_pending_tasks();
            if client.data().block_snapshot(Vector3i::zero(), 0).is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(
            client.data().block_snapshot(Vector3i::zero(), 0).is_some(),
            "the client must hold the block around its viewer"
        );
        let snapshot = first_snapshot(&server);
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_snapshot(&mut client, &snapshot));
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Text("server".into())),
            "the snapshot's voxels are in the held block"
        );
        // The viewer still holds it: the terrain lets go of it as usual.
        let far = ViewerUpdate {
            world_position_voxels: Vector3i::splat(800),
            ..viewer_at(1)
        };
        let mut left = false;
        for _ in 0..400 {
            let _ = client.try_process(&[far]).unwrap();
            client.wait_for_pending_tasks();
            if client.data().block_snapshot(Vector3i::zero(), 0).is_none() {
                left = true;
                break;
            }
        }
        assert!(left, "the block unloads when the viewer leaves");
        assert!(
            client.shutdown_and_flush().is_ok(),
            "the terrain shuts down with nothing tracked and absent"
        );
    }

    #[test]
    fn a_snapshot_of_a_block_the_client_does_not_hold_is_edited_when_it_can_be() {
        // A terrain whose blocks can be made up for an edit takes the
        // snapshot the same way: the block comes in edited, not as a stranger
        // in storage.
        let server = make_terrain(true);
        let mut client = make_terrain(false);
        assert!(client.data().block_snapshot(Vector3i::zero(), 0).is_none());
        let snapshot = first_snapshot(&server);
        assert!(ReplicationClient::new().apply_snapshot(&mut client, &snapshot));
        assert_eq!(
            client
                .data()
                .block_snapshot(Vector3i::zero(), 0)
                .map(|block| block.is_edited()),
            Some(true)
        );
        assert!(client.shutdown_and_flush().is_ok());
    }

    /// Pages a terrain with `viewers` until `done` holds of it, as the frames
    /// of a game would.
    fn page_until(
        terrain: &mut VoxelTerrainCore,
        viewers: &[ViewerUpdate],
        done: impl Fn(&VoxelTerrainCore) -> bool,
    ) {
        for _ in 0..600 {
            let _ = terrain.try_process(viewers).unwrap();
            terrain.wait_for_pending_tasks();
            if done(terrain) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(
            done(terrain),
            "the terrain never reached the expected state"
        );
    }

    fn holds_block_zero(terrain: &VoxelTerrainCore) -> bool {
        terrain.data().block_snapshot(Vector3i::zero(), 0).is_some()
    }

    #[test]
    fn a_snapshot_of_a_block_the_client_does_not_hold_waits_for_it_to_load() {
        // Regression: the snapshot used to be put in the storage ahead of
        // the terrain, as a block it did not track. When its viewer came to
        // load it, the terrain failed over a block tracked and absent.
        let server = make_terrain(true);
        let mut client = streaming_client();
        let far = ViewerUpdate {
            world_position_voxels: Vector3i::splat(800),
            ..viewer_at(1)
        };
        page_until(&mut client, &[far], |terrain| !holds_block_zero(terrain));
        let snapshot = first_snapshot(&server);
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_snapshot(&mut client, &snapshot));
        assert!(
            !holds_block_zero(&client),
            "the block is kept out of the storage until the terrain loads it"
        );
        assert_eq!(rx.cached_block_count(), 1);
        page_until(&mut client, &[viewer_at(1)], holds_block_zero);
        assert!(client.data().block_is_edited(Vector3i::zero(), 0));
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Text("server".into())),
            "the block loads with the snapshot in it, the first time"
        );
        page_until(&mut client, &[viewer_at(1)], |terrain| {
            !terrain.mesh_blocks().is_empty()
        });
        // It leaves with the viewer like any other block, and comes back
        // with the edit, as a block the stream saved.
        page_until(&mut client, &[far], |terrain| !holds_block_zero(terrain));
        assert!(
            client
                .data()
                .block_positions(0)
                .iter()
                .all(|position| position.x >= 16),
            "nothing stays in the storage behind the viewer: {:?}",
            client.data().block_positions(0)
        );
        page_until(&mut client, &[viewer_at(1)], holds_block_zero);
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Text("server".into()))
        );
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn a_snapshot_that_arrives_while_the_block_loads_is_not_lost() {
        // The viewer asks for the block, and the server's answer comes while
        // the load is on its way: whichever of the two is first, the block
        // ends up edited.
        let server = make_terrain(true);
        let snapshot = first_snapshot(&server);
        for settle in [false, true] {
            let mut client = streaming_client();
            let far = ViewerUpdate {
                world_position_voxels: Vector3i::splat(800),
                ..viewer_at(1)
            };
            page_until(&mut client, &[far], |terrain| !holds_block_zero(terrain));
            let mut rx = ReplicationClient::new();
            let _ = client.try_process(&[viewer_at(1)]).unwrap();
            // Let the load task run and finish before the snapshot comes, so
            // that the block is loaded but not yet in the terrain.
            if settle {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert!(!holds_block_zero(&client));
            assert!(rx.apply_snapshot(&mut client, &snapshot));
            assert!(rx.has_unwritten_snapshots());
            page_until(&mut client, &[viewer_at(1)], holds_block_zero);
            // The block is there, but its load may have brought the
            // generator's block. The client writes what it kept.
            assert_eq!(rx.catch_up(&mut client), 1, "settled: {settle}");
            assert!(!rx.has_unwritten_snapshots());
            // Again writes nothing.
            assert_eq!(rx.catch_up(&mut client), 0);
            assert_eq!(
                client.voxel_metadata(Vector3i::new(2, 2, 2)),
                Some(MetadataValue::Text("server".into())),
                "settled before the snapshot: {settle}"
            );
            assert!(client.shutdown_and_flush().is_ok());
        }
    }

    #[test]
    fn a_block_a_load_took_from_the_cache_is_not_written_again() {
        // The snapshot is kept before the block is asked for. The load takes
        // it from the stream, and the client's catch-up leaves the block be:
        // no second write, and no second mesh.
        let server = make_terrain(true);
        let mut snapshot = first_snapshot(&server);
        // A different wire encoding of the same block is still a cache hit.
        use crate::streams::compressed_data::{compress, decompress, Compression};
        let mut raw = Vec::new();
        decompress(&snapshot.payload, &mut raw).unwrap();
        compress(&raw, &mut snapshot.payload, Compression::None).unwrap();
        let mut client = streaming_client();
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_snapshot(&mut client, &snapshot));
        assert!(rx.has_unwritten_snapshots());
        page_until(&mut client, &[viewer_at(1)], holds_block_zero);
        assert_eq!(rx.catch_up(&mut client), 0);
        assert!(!rx.has_unwritten_snapshots());
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Text("server".into()))
        );
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn an_edit_survives_the_client_unloading_and_loading_the_block_again() {
        // A client pages the blocks in and out around its viewer. The server
        // sends an edited block once, so the edit must be there again when the
        // block comes back, with nothing more from the network.
        let server = make_terrain(true);
        let mut client = streaming_client();
        page_until(&mut client, &[viewer_at(1)], holds_block_zero);
        let mut protocol = ReplicationServer::new(8);
        protocol
            .set_peer_area(7, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        let mut rx = ReplicationClient::new();
        for snapshot in protocol.poll_outbound_for_peer(&server, 7) {
            assert!(rx.apply_snapshot(&mut client, &snapshot));
        }
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Text("server".into()))
        );
        let far = ViewerUpdate {
            world_position_voxels: Vector3i::splat(800),
            ..viewer_at(1)
        };
        page_until(&mut client, &[far], |terrain| !holds_block_zero(terrain));
        page_until(&mut client, &[viewer_at(1)], holds_block_zero);
        assert!(
            protocol.poll_outbound_for_peer(&server, 7).is_empty(),
            "the server already sent that revision"
        );
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Text("server".into())),
            "the edit is back with the block"
        );
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn a_block_the_peer_left_is_sent_again_when_it_comes_back() {
        // The client may have dropped the block. So it is sent again at the
        // same revision, which a client that still keeps it ignores.
        let server = make_terrain(true);
        let here = Box3i::new(Vector3i::splat(-4), Vector3i::splat(8));
        let away = Box3i::new(Vector3i::splat(5000), Vector3i::splat(8));
        let mut protocol = ReplicationServer::new(8);
        protocol.set_peer_area(2, here).unwrap();
        let first = protocol.poll_outbound_for_peer(&server, 2).remove(0);
        assert!(protocol.poll_outbound_for_peer(&server, 2).is_empty());

        let mut client = make_terrain(false);
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_snapshot(&mut client, &first));
        assert_eq!(
            rx.kept_revision(Vector3i::zero()),
            Some(first.block_revision)
        );

        protocol.set_peer_area(2, away).unwrap();
        assert!(protocol.poll_outbound_for_peer(&server, 2).is_empty());
        protocol.set_peer_area(2, here).unwrap();
        let again = protocol.poll_outbound_for_peer(&server, 2);
        assert_eq!(again, vec![first.clone()]);
        assert!(
            !rx.apply_snapshot(&mut client, &again[0]),
            "a client that keeps the revision takes nothing from it again"
        );
        // One that forgot everything it kept takes it, as after `reset`.
        rx.reset();
        assert_eq!(rx.cached_block_count(), 0);
        assert!(rx.apply_snapshot(&mut client, &again[0]));
    }

    #[test]
    fn a_snapshot_dropped_for_room_is_edited_again_when_it_is_resent() {
        let mut server = make_terrain(true);
        // A second edited block, far enough for another block. The terrain
        // of the fixture makes a block up for an edit.
        assert!(server
            .try_edit_voxel(5, Vector3i::new(33, 34, 35), ChannelId::Sdf.index())
            .unwrap()
            .is_some());
        let area = Box3i::new(Vector3i::splat(-4), Vector3i::splat(16));
        let away = Box3i::new(Vector3i::splat(5000), Vector3i::splat(8));
        let mut protocol = ReplicationServer::new(8);
        protocol.set_peer_area(7, area).unwrap();
        let frames = protocol.poll_outbound_for_peer(&server, 7);
        assert_eq!(frames.len(), 2, "{frames:?}");

        // A cache of one block, and room for one snapshot among those the
        // client is yet to write: the second pushes the first out of both.
        // The first came before, so it is the one that goes.
        let mut client = streaming_client();
        let mut rx = ReplicationClient::with_cache_capacity(1, 1 << 20);
        rx.unwritten.max_bytes = frames[0].payload.len().max(frames[1].payload.len());
        assert!(rx.apply_snapshot(&mut client, &frames[0]));
        assert!(rx.apply_snapshot(&mut client, &frames[1]));
        assert_eq!(rx.cached_block_count(), 1);
        assert_eq!(rx.kept_revision(frames[0].position_in_blocks), None);
        assert_eq!(
            rx.kept_revision(frames[1].position_in_blocks),
            Some(frames[1].block_revision)
        );

        // So that block loads as the generator made it, until the server
        // sends it again: the peer left it and came back. The other loads
        // from the cache, as its snapshot has it.
        let viewer2 = ViewerUpdate {
            id: 2,
            world_position_voxels: Vector3i::splat(40),
            ..viewer_at(1)
        };
        let viewers = [viewer_at(1), viewer2];
        page_until(&mut client, &viewers, |terrain| {
            holds_block_zero(terrain)
                && terrain
                    .data()
                    .block_snapshot(frames[1].position_in_blocks, 0)
                    .is_some()
        });
        assert!(!client
            .data()
            .block_is_edited(frames[0].position_in_blocks, 0));
        assert!(client
            .data()
            .block_is_edited(frames[1].position_in_blocks, 0));
        assert_eq!(rx.catch_up(&mut client), 0);
        assert!(!rx.has_unwritten_snapshots());
        protocol.set_peer_area(7, away).unwrap();
        protocol.set_peer_area(7, area).unwrap();
        let again = protocol.poll_outbound_for_peer(&server, 7);
        let resent = again
            .iter()
            .find(|snapshot| snapshot.position_in_blocks == frames[0].position_in_blocks)
            .expect("the block the client dropped is sent again");
        assert!(
            rx.apply_snapshot(&mut client, resent),
            "the client keeps that revision no longer"
        );
        assert!(client
            .data()
            .block_is_edited(frames[0].position_in_blocks, 0));
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn a_snapshot_evicted_from_the_cache_is_written_when_its_block_loads() {
        // Regression: the bytes of a snapshot that waited for its block
        // lived in the cache alone. Evicted from there before the block
        // loaded, the catch-up had nothing to write and dropped the block,
        // and the server, which had sent that revision, sent it no more:
        // the block stayed as the generator made it.
        use crate::streams::compressed_data::Compression;
        let mut server = make_terrain(true);
        // A second edited block, which the client will not hold yet.
        assert!(server
            .try_edit_voxel(5, Vector3i::new(33, 34, 35), ChannelId::Sdf.index())
            .unwrap()
            .is_some());
        let mut protocol = ReplicationServer::new(8);
        protocol
            .set_peer_area(1, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        let frames = protocol.poll_outbound_for_peer(&server, 1);
        let far = Vector3i::new(2, 2, 2);
        let of_far = frames
            .iter()
            .find(|snapshot| snapshot.position_in_blocks == far)
            .expect("the far block is sent")
            .clone();

        let mut client = streaming_client();
        page_until(&mut client, &[viewer_at(1)], holds_block_zero);
        // A cache of one block.
        let mut rx = ReplicationClient::with_cache_capacity(1, 1 << 20);
        assert!(rx.apply_snapshot(&mut client, &of_far));
        assert!(
            rx.has_unwritten_snapshots(),
            "kept for when its block loads"
        );

        // One more block the terrain does not hold pushes it out of the
        // cache: a block as large as the first, where no viewer comes.
        let mut buffer = VoxelBuffer::with_size(Vector3i::splat(16));
        buffer.set_voxel(1, 0, 0, 0, ChannelId::Sdf.index());
        let mut payload = Vec::new();
        block_serializer::serialize_and_compress(&buffer, &mut payload, Compression::Lz4).unwrap();
        let other = BlockSnapshot {
            position_in_blocks: Vector3i::new(9, 9, 9),
            lod_index: 0,
            block_revision: 1,
            session: of_far.session,
            payload,
        };
        assert!(rx.apply_snapshot(&mut client, &other));
        assert_eq!(rx.cached_block_count(), 1);
        assert_eq!(rx.cache.revision(far), None, "the cache pushed it out");
        assert_eq!(
            rx.unwritten.revision(far),
            Some(of_far.block_revision),
            "the client keeps it to write all the same"
        );

        // The terrain loads the block: the cache has nothing of it, so the
        // stream gives the generator's block.
        let nearby = ViewerUpdate {
            id: 2,
            world_position_voxels: Vector3i::splat(40),
            ..viewer_at(1)
        };
        page_until(&mut client, &[viewer_at(1), nearby], |terrain| {
            terrain.data().block_snapshot(far, 0).is_some()
        });
        assert_eq!(
            rx.catch_up(&mut client),
            1,
            "written from what the client kept itself"
        );
        assert_eq!(
            rx.unwritten.revision(far),
            None,
            "written, so no longer kept to be written"
        );
        assert_eq!(
            rx.unwritten.blocks.len(),
            1,
            "the other block is waited for still"
        );
        assert!(client.data().block_is_edited(far, 0));
        assert_eq!(
            client.data().compressed_block(far, 0).as_deref(),
            Some(of_far.payload.as_slice()),
            "the block is the server's, byte for byte"
        );
        // And the server offers nothing more at that revision.
        assert!(protocol.poll_outbound_for_peer(&server, 1).is_empty());
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn the_snapshots_yet_to_be_written_take_so_many_bytes_only() {
        // They hold their bytes now, so what they take is bounded: past the
        // bound the snapshot that came first goes, and one that alone is
        // over the bound is kept nowhere.
        use crate::streams::compressed_data::Compression;
        // A snapshot of a block with one voxel set to `value`.
        let snapshot = |position: Vector3i, revision: u64, value: u64| {
            let mut buffer = VoxelBuffer::with_size(Vector3i::splat(16));
            buffer.set_voxel(value, 0, 0, 0, ChannelId::Sdf.index());
            let mut payload = Vec::new();
            block_serializer::serialize_and_compress(&buffer, &mut payload, Compression::Lz4)
                .unwrap();
            BlockSnapshot {
                position_in_blocks: position,
                lod_index: 0,
                block_revision: revision,
                session: Some(7),
                payload,
            }
        };
        let at = |z: i32| Vector3i::new(2, 2, z);
        let first = snapshot(at(2), 1, 1);
        let second = snapshot(at(3), 1, 2);
        let third = snapshot(at(4), 1, 3);
        // Room for any two of them, and a cache of one block.
        let sizes = [
            first.payload.len(),
            second.payload.len(),
            third.payload.len(),
        ];
        let room = 2 * sizes.iter().max().unwrap() + sizes.iter().min().unwrap() / 2;
        let mut client = streaming_client();
        let mut rx = ReplicationClient::with_cache_capacity(1, room);
        assert!(rx.apply_snapshot(&mut client, &first));
        assert!(rx.apply_snapshot(&mut client, &second));
        // A newer revision of the first takes the place of the one before it,
        // as one that comes now.
        let first_again = snapshot(at(2), 2, 4);
        assert!(rx.apply_snapshot(&mut client, &first_again));
        // The third takes the room of the one that came before the others.
        assert!(rx.apply_snapshot(&mut client, &third));
        assert_eq!(rx.unwritten.blocks.len(), 2);
        assert_eq!(
            rx.unwritten.bytes,
            first_again.payload.len() + third.payload.len()
        );
        assert_eq!(
            rx.kept_revision(second.position_in_blocks),
            None,
            "it came first"
        );
        assert_eq!(
            rx.kept_revision(first.position_in_blocks),
            Some(first_again.block_revision)
        );
        assert_eq!(
            rx.kept_revision(third.position_in_blocks),
            Some(third.block_revision)
        );

        // One that alone is more than the room.
        let mut noise = VoxelBuffer::with_size(Vector3i::splat(16));
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        for x in 0..16 {
            for y in 0..16 {
                for z in 0..16 {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    noise.set_voxel(state & 0xFFFF, x, y, z, ChannelId::Sdf.index());
                }
            }
        }
        let mut payload = Vec::new();
        block_serializer::serialize_and_compress(&noise, &mut payload, Compression::Lz4).unwrap();
        assert!(
            payload.len() > room,
            "{} bytes for a room of {room}",
            payload.len()
        );
        let fourth = BlockSnapshot {
            position_in_blocks: at(5),
            lod_index: 0,
            block_revision: 1,
            session: Some(7),
            payload,
        };
        assert!(!rx.apply_snapshot(&mut client, &fourth));
        assert_eq!(rx.kept_revision(fourth.position_in_blocks), None);

        // A valid but unkeepable snapshot from another server must not
        // discard the session and snapshots that are still waiting here.
        let unkeepable_restart = BlockSnapshot {
            session: Some(8),
            ..fourth
        };
        assert!(!rx.apply_snapshot(&mut client, &unkeepable_restart));
        assert_eq!(rx.session(), Some(7));
        assert_eq!(rx.unwritten.blocks.len(), 2);
        assert_eq!(rx.cached_block_count(), 1);

        // The blocks load. The third comes from the cache, as its snapshot
        // has it; the first, whose snapshot the cache pushed out, as the
        // generator made it, and is written; the second has nothing left to
        // be written from.
        let viewer = ViewerUpdate {
            id: 1,
            world_position_voxels: Vector3i::new(40, 40, 56),
            horizontal_view_distance_voxels: 32,
            vertical_view_distance_voxels: 32,
            demand: crate::terrain::clipbox_coordinator::MeshDemand {
                visuals: true,
                collisions: true,
            },
        };
        let held = |terrain: &VoxelTerrainCore| {
            (2..=4).all(|z| terrain.data().block_snapshot(at(z), 0).is_some())
        };
        page_until(&mut client, &[viewer], held);
        assert_eq!(rx.catch_up(&mut client), 1);
        assert!(!rx.has_unwritten_snapshots());
        assert_eq!(rx.unwritten.bytes, 0);
        assert!(client.data().block_is_edited(at(2), 0));
        assert_eq!(
            client.data().compressed_block(at(2), 0).as_deref(),
            Some(first_again.payload.as_slice()),
            "the newest revision of the first is what was written"
        );
        assert!(!client.data().block_is_edited(at(3), 0), "it went for room");
        assert!(client.data().block_is_edited(at(4), 0));
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn a_newer_snapshot_that_cannot_be_cached_removes_the_older_cached_payload() {
        let mut server = make_terrain(true);
        let first = first_snapshot(&server);
        edit_blocks_with_noise(&mut server, &[first.position_in_blocks]);
        let newer = BlockSnapshot {
            block_revision: first.block_revision + 1,
            payload: server
                .data()
                .compressed_block(first.position_in_blocks, 0)
                .unwrap(),
            ..first.clone()
        };
        assert!(first.payload.len() <= newer.payload.len() / 2);

        let mut client = streaming_client();
        let mut rx = ReplicationClient::with_cache_capacity(1, newer.payload.len());
        assert!(rx.apply_snapshot(&mut client, &first));
        assert_eq!(
            rx.cache.revision(first.position_in_blocks),
            Some(first.block_revision)
        );

        // The large snapshot fits among unwritten snapshots, but the cache
        // refuses it because it takes more than half of its capacity.
        assert!(rx.apply_snapshot(&mut client, &newer));
        assert_eq!(rx.cache.revision(first.position_in_blocks), None);
        assert_eq!(
            rx.kept_revision(first.position_in_blocks),
            Some(newer.block_revision)
        );
        page_until(&mut client, &[viewer_at(1)], holds_block_zero);
        assert_eq!(rx.catch_up(&mut client), 1);
        assert_eq!(
            client
                .data()
                .compressed_block(first.position_in_blocks, 0)
                .as_deref(),
            Some(newer.payload.as_slice())
        );
        // A later load of the block must never overlay its current stream
        // with the outdated payload that was cached before this revision.
        assert!(rx.cache.payload(first.position_in_blocks).is_none());
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn a_frame_that_does_not_decode_is_kept_nowhere() {
        let mut client = streaming_client();
        let mut rx = ReplicationClient::new();
        let garbage = BlockSnapshot {
            position_in_blocks: Vector3i::zero(),
            lod_index: 0,
            block_revision: 5,
            session: Some(1),
            payload: vec![1, 2, 3],
        };
        assert!(!rx.apply_snapshot(&mut client, &garbage));
        assert_eq!(rx.cached_block_count(), 0);
        let above_lod0 = BlockSnapshot {
            lod_index: 1,
            ..garbage
        };
        assert!(!rx.apply_snapshot(&mut client, &above_lod0));
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn the_first_edit_after_a_poll_that_sent_nothing_is_sent() {
        // Regression: the first change ever was numbered like the "seen up
        // to here" mark of a peer that had been polled before any change,
        // and was taken for one it had seen.
        let mut server = make_terrain(false);
        let area = Box3i::new(Vector3i::splat(-4), Vector3i::splat(8));
        let mut protocol = ReplicationServer::new(8);
        protocol.set_peer_area(6, area).unwrap();
        assert!(protocol.poll_outbound_for_peer(&server, 6).is_empty());
        assert!(server
            .try_edit_voxel(9, Vector3i::new(2, 2, 2), ChannelId::Sdf.index())
            .unwrap()
            .is_some());
        let frames = protocol.poll_outbound_for_peer(&server, 6);
        assert_eq!(frames.len(), 1, "{frames:?}");
        assert_eq!(frames[0].position_in_blocks, Vector3i::zero());
        // And the one after that, to another block.
        assert!(server
            .try_edit_voxel(9, Vector3i::new(33, 34, 35), ChannelId::Sdf.index())
            .unwrap()
            .is_some());
        let frames = protocol.poll_outbound_for_peer(&server, 6);
        assert_eq!(frames.len(), 1, "{frames:?}");
        assert_eq!(frames[0].position_in_blocks, Vector3i::new(2, 2, 2));
    }

    #[test]
    fn a_poll_walks_the_terrain_once_per_change_however_many_peers_poll() {
        // Regression: every poll of every peer walked every resident block of
        // the terrain. A server with many peers spent most of its frame on it.
        let mut server = make_terrain(true);
        let area = Box3i::new(Vector3i::splat(-4), Vector3i::splat(8));
        let mut protocol = ReplicationServer::new(8);
        let peers = [1, 2, 3, 4];
        for peer in peers {
            protocol.set_peer_area(peer, area).unwrap();
        }
        for _ in 0..10 {
            for peer in peers {
                let _ = protocol.poll_outbound_for_peer(&server, peer);
            }
        }
        assert_eq!(protocol.scan_count, 1, "one walk while nothing changed");
        let _ = server
            .try_edit_voxel(9, Vector3i::new(6, 6, 6), ChannelId::Sdf.index())
            .unwrap();
        for peer in peers {
            assert_eq!(protocol.poll_outbound_for_peer(&server, peer).len(), 1);
        }
        assert_eq!(protocol.scan_count, 2, "one more walk for the edit");
    }

    #[test]
    fn a_poll_hands_out_a_bounded_number_of_snapshots() {
        let mut server = make_terrain(false);
        for i in 0..300 {
            // One voxel in each of 300 different blocks.
            let position = Vector3i::new(
                (i % 20) * 32 + 3,
                ((i / 20) % 4) * 32 + 3,
                (i / 80) * 32 + 3,
            );
            assert!(server
                .try_edit_voxel(9, position, ChannelId::Sdf.index())
                .unwrap()
                .is_some());
        }
        let mut protocol = ReplicationServer::new(64);
        protocol
            .set_peer_area(5, Box3i::new(Vector3i::splat(-2), Vector3i::splat(600)))
            .unwrap();
        let first = protocol.poll_outbound_for_peer(&server, 5);
        assert_eq!(first.len(), MAX_SNAPSHOTS_PER_POLL);
        let mut all: Vec<BlockSnapshot> = first;
        loop {
            let more = protocol.poll_outbound_for_peer(&server, 5);
            if more.is_empty() {
                break;
            }
            all.extend(more);
        }
        assert_eq!(all.len(), 300);
        let mut positions: Vec<Vector3i> = all
            .iter()
            .map(|snapshot| snapshot.position_in_blocks)
            .collect();
        positions.sort_unstable_by_key(|position| (position.x, position.y, position.z));
        positions.dedup();
        assert_eq!(positions.len(), 300, "each edited block once");
        for snapshot in &all {
            assert_eq!(
                BlockSnapshot::decode(&{
                    let mut frame = Vec::new();
                    snapshot.encode(&mut frame);
                    frame
                }),
                Some(snapshot.clone())
            );
        }
    }

    #[test]
    fn a_slow_peer_queues_a_changed_block_only_once() {
        let mut server = make_terrain(false);
        let positions: Vec<_> = (0..260)
            .map(|i| {
                Vector3i::new(
                    (i % 20) * 32 + 3,
                    ((i / 20) % 4) * 32 + 3,
                    (i / 80) * 32 + 3,
                )
            })
            .collect();
        let mut protocol = ReplicationServer::new(64);
        protocol
            .set_peer_area(5, Box3i::new(Vector3i::splat(-2), Vector3i::splat(600)))
            .unwrap();
        let mut sent = HashMap::new();
        for value in 1..=4 {
            for position in &positions {
                assert!(server
                    .try_edit_voxel(value, *position, ChannelId::Sdf.index())
                    .unwrap()
                    .is_some());
            }
            for snapshot in protocol.poll_outbound_for_peer(&server, 5) {
                sent.insert(snapshot.position_in_blocks, snapshot.block_revision);
            }
            let state = &protocol.peers[&5];
            assert!(state.pending.len() <= positions.len());
            assert_eq!(
                state.pending.len(),
                state.pending.iter().collect::<HashSet<_>>().len()
            );
        }
        // All queued blocks are eventually sent at their latest revision,
        // including those edited while the peer was still catching up.
        loop {
            let snapshots = protocol.poll_outbound_for_peer(&server, 5);
            if snapshots.is_empty() {
                break;
            }
            for snapshot in snapshots {
                sent.insert(snapshot.position_in_blocks, snapshot.block_revision);
            }
        }
        assert_eq!(sent.len(), positions.len());
        for (position, block) in &protocol.edited {
            assert_eq!(sent.get(position), Some(&block.revision));
        }
    }

    /// Edits one voxel of each block, which gives each a new revision.
    fn edit_blocks(server: &mut VoxelTerrainCore, blocks: &[Vector3i]) {
        for position in blocks {
            assert!(server
                .try_edit_voxel(9, *position, ChannelId::Sdf.index())
                .unwrap()
                .is_some());
        }
    }

    /// 64 blocks apart from each other.
    fn apart_blocks() -> Vec<Vector3i> {
        (0..64)
            .map(|i| Vector3i::new((i % 8) * 32 + 3, (i / 8) * 32 + 3, 3))
            .collect()
    }

    /// Edits each block, given in block coordinates, into the same noise in
    /// its SDF channel: what LZ4 barely makes smaller, where a block with one
    /// voxel set is a few hundred bytes.
    fn edit_blocks_with_noise(server: &mut VoxelTerrainCore, blocks: &[Vector3i]) {
        let block_size = server.data().block_size() as i32;
        for position in blocks {
            let mut state = 0x2545_F491_4F6C_DD1Du64;
            let mut noise = |voxels: &mut VoxelBuffer, _origin: Vector3i| -> bool {
                let size = voxels.size();
                for x in 0..size.x {
                    for y in 0..size.y {
                        for z in 0..size.z {
                            state ^= state << 13;
                            state ^= state >> 7;
                            state ^= state << 17;
                            voxels.set_voxel(state & 0xFFFF, x, y, z, ChannelId::Sdf.index());
                        }
                    }
                }
                true
            };
            assert!(server
                .try_edit_voxels(
                    &Box3i::new(*position * block_size, Vector3i::splat(block_size)),
                    &mut noise,
                )
                .unwrap()
                .is_some());
        }
    }

    #[test]
    fn block_is_serialized_once_for_every_peer() {
        // Regression: a poll serialized a block again for each peer it was
        // sent to, so a server spent on that as many times as it has players.
        let mut server = make_terrain(false);
        let mut protocol = ReplicationServer::new(64);
        let peers = [1, 2, 3, 4, 5, 6, 7, 8];
        let area = Box3i::new(Vector3i::splat(-2), Vector3i::splat(600));
        for peer in peers {
            protocol.set_peer_area(peer, area).unwrap();
        }
        let blocks = apart_blocks();
        for round in 1..=3 {
            edit_blocks(&mut server, &blocks);
            let frames: Vec<Vec<BlockSnapshot>> = peers
                .iter()
                .map(|peer| protocol.poll_outbound_for_peer(&server, *peer))
                .collect();
            for peer_frames in &frames {
                assert_eq!(
                    peer_frames.len(),
                    blocks.len(),
                    "every peer gets every block"
                );
            }
            for peer_frames in &frames[1..] {
                assert_eq!(
                    peer_frames, &frames[0],
                    "every peer gets the frames of the first"
                );
            }
            for snapshot in &frames[0] {
                assert_eq!(
                    serialize_block(&server, snapshot.position_in_blocks).as_deref(),
                    Some(snapshot.payload.as_slice()),
                    "the bytes sent are those of the block"
                );
            }
            // Once per revision for all the peers, and kept for no one after.
            // A round edits the same blocks again: their new bytes are made,
            // not taken from the round before.
            assert_eq!(protocol.serialize_count, 64 * round);
            assert!(protocol.payloads.is_empty(), "kept for no peer any longer");
        }
    }

    #[test]
    fn bytes_kept_for_a_peer_go_once_it_has_them_or_is_gone() {
        // The bytes made for a peer are kept while another has yet to be
        // shown the block, and for no longer: not for a peer that was sent
        // them, that left the block, or that is gone.
        let server = make_terrain(true);
        let mut protocol = ReplicationServer::new(8);
        let block = Vector3i::zero();
        let at = |position: Vector3i| Box3i::new(position, Vector3i::splat(1));
        for peer in [1, 2, 3] {
            protocol.set_peer_area(peer, at(block)).unwrap();
        }
        assert_eq!(protocol.poll_outbound_for_peer(&server, 1).len(), 1);
        assert_eq!(protocol.serialize_count, 1);
        assert_eq!(
            protocol.payloads.len(),
            1,
            "kept for the peers that have yet to be shown it"
        );
        let size = serialize_block(&server, block).unwrap().len();
        assert_eq!(protocol.kept_payload_count(), 1);
        assert_eq!(protocol.kept_payload_bytes(), size, "what the block takes");
        assert_eq!(protocol.poll_outbound_for_peer(&server, 2).len(), 1);
        assert_eq!(protocol.serialize_count, 1, "taken, not made again");
        assert_eq!(
            protocol.payloads.len(),
            1,
            "still kept for the peer that is left"
        );
        // That peer leaves the block: one block left, found where it is.
        protocol
            .set_peer_area(3, at(block + Vector3i::new(40, 0, 0)))
            .unwrap();
        assert!(protocol.payloads.is_empty(), "kept for no peer any longer");
        assert_eq!(protocol.kept_payload_bytes(), 0);

        // A peer that is gone is kept nothing for.
        protocol.set_peer_area(4, at(block)).unwrap();
        protocol.set_peer_area(5, at(block)).unwrap();
        assert_eq!(protocol.poll_outbound_for_peer(&server, 4).len(), 1);
        assert_eq!(protocol.payloads.len(), 1);
        assert_eq!(protocol.kept_payload_bytes(), size);
        assert!(protocol.remove_peer(5));
        assert!(protocol.payloads.is_empty(), "kept for no peer any longer");
        assert_eq!(protocol.kept_payload_bytes(), 0);
    }

    #[test]
    fn bytes_kept_for_a_peer_go_once_it_leaves_a_wider_area() {
        // As above, for an area that leaves more blocks than there are kept:
        // the kept are looked at, not every block left.
        let server = make_terrain(true);
        let mut protocol = ReplicationServer::new(8);
        let near = Box3i::new(Vector3i::splat(-4), Vector3i::splat(8));
        let far = Box3i::new(Vector3i::splat(40), Vector3i::splat(8));
        protocol.set_peer_area(1, near).unwrap();
        protocol.set_peer_area(2, near).unwrap();
        assert_eq!(protocol.poll_outbound_for_peer(&server, 1).len(), 1);
        assert_eq!(protocol.payloads.len(), 1);
        protocol.set_peer_area(2, far).unwrap();
        assert!(protocol.payloads.is_empty(), "kept for no peer any longer");
        assert_eq!(protocol.kept_payload_bytes(), 0);
    }

    #[test]
    fn bytes_are_kept_at_the_revision_they_were_made_at() {
        // The block changes while a peer has yet to be shown it: the peer
        // gets the new revision, in bytes made for it, not the ones kept before.
        let mut server = make_terrain(true);
        let mut protocol = ReplicationServer::new(8);
        let area = Box3i::new(Vector3i::splat(-4), Vector3i::splat(8));
        protocol.set_peer_area(1, area).unwrap();
        protocol.set_peer_area(2, area).unwrap();
        let first = protocol.poll_outbound_for_peer(&server, 1);
        assert_eq!(first.len(), 1);
        assert_eq!(protocol.payloads.len(), 1);
        assert!(server
            .try_edit_voxel(9, Vector3i::new(6, 6, 6), ChannelId::Sdf.index())
            .unwrap()
            .is_some());
        protocol.refresh(&server);
        assert!(
            protocol.payloads.is_empty(),
            "the bytes of a revision that is over are kept no longer"
        );
        assert_eq!(protocol.kept_payload_bytes(), 0);
        let second = protocol.poll_outbound_for_peer(&server, 2);
        assert_eq!(second.len(), 1);
        assert!(second[0].block_revision > first[0].block_revision);
        assert_eq!(
            serialize_block(&server, Vector3i::zero()).as_deref(),
            Some(second[0].payload.as_slice())
        );
        assert_eq!(protocol.serialize_count, 2);
        // The first peer has yet to be shown the new revision, and takes the
        // same bytes.
        assert_eq!(protocol.payloads.len(), 1);
        assert_eq!(protocol.poll_outbound_for_peer(&server, 1), second);
        assert_eq!(protocol.serialize_count, 2);
        assert!(protocol.payloads.is_empty(), "kept for no peer any longer");
    }

    #[test]
    fn bytes_are_kept_for_so_many_blocks_only() {
        // Past the limit a block is serialized again for each peer, as before
        // anything was kept, and the frames are the same.
        let mut server = make_terrain(false);
        let mut protocol = ReplicationServer::new(64);
        protocol.max_kept_payloads = 1;
        let area = Box3i::new(Vector3i::splat(-2), Vector3i::splat(600));
        protocol.set_peer_area(1, area).unwrap();
        protocol.set_peer_area(2, area).unwrap();
        let blocks = apart_blocks()[..3].to_vec();
        edit_blocks(&mut server, &blocks);
        let first = protocol.poll_outbound_for_peer(&server, 1);
        assert_eq!(first.len(), 3);
        assert_eq!(protocol.serialize_count, 3);
        assert_eq!(protocol.payloads.len(), 1, "no more than the limit");
        let second = protocol.poll_outbound_for_peer(&server, 2);
        assert_eq!(second, first);
        assert_eq!(protocol.serialize_count, 5, "two made again, one taken");
        assert!(protocol.payloads.is_empty(), "kept for no peer any longer");
        assert_eq!(protocol.kept_payload_bytes(), 0);
    }

    #[test]
    fn bytes_are_kept_for_so_many_bytes_only() {
        // A compressed block is tens of KiB, and 65,536 of them are more than
        // a gigabyte: a peer that is never removed had the server keep them
        // all. What the bytes take is bounded as well, by what a client's
        // cache takes at the most. Past the bound in bytes, as past the one
        // in blocks, a block is serialized again for each peer, and the
        // frames are the same.
        let mut server = make_terrain(false);
        let mut protocol = ReplicationServer::new(64);
        assert_eq!(protocol.max_kept_payload_bytes(), 64 * 1024 * 1024);
        let area = Box3i::new(Vector3i::splat(-2), Vector3i::splat(600));
        // A peer its transport lost without saying so: it is never polled
        // and never removed, and has yet to be shown every block.
        protocol.set_peer_area(3, area).unwrap();
        protocol.set_peer_area(1, area).unwrap();
        protocol.set_peer_area(2, area).unwrap();
        let blocks: Vec<Vector3i> = (0..4).map(|i| Vector3i::new(2 * i, 0, 0)).collect();
        edit_blocks_with_noise(&mut server, &blocks);
        let sizes: Vec<usize> = blocks
            .iter()
            .map(|position| serialize_block(&server, *position).unwrap().len())
            .collect();
        assert!(sizes[0] > 4096, "noise does not compress: {}", sizes[0]);
        assert!(
            sizes.windows(2).all(|pair| pair[0] == pair[1]),
            "the same noise in each: {sizes:?}"
        );
        // Room for the first two of the four, and for no third.
        let room = sizes[0] + sizes[1];
        protocol.max_kept_payload_bytes = room;
        assert_eq!(protocol.kept_payload_bytes(), 0);
        let first = protocol.poll_outbound_for_peer(&server, 1);
        assert_eq!(first.len(), 4);
        assert_eq!(protocol.serialize_count, 4);
        assert_eq!(protocol.payloads.len(), 2, "no more than the room holds");
        assert_eq!(protocol.kept_payload_bytes(), room);
        assert_eq!(protocol.kept_payload_count(), 2);
        assert!(
            first[..2].iter().all(|snapshot| protocol
                .payloads
                .get(&snapshot.position_in_blocks)
                .is_some()),
            "the two the poll came to first are the two kept"
        );
        assert!(
            first[2..].iter().all(|snapshot| protocol
                .payloads
                .get(&snapshot.position_in_blocks)
                .is_none()),
            "and the rest is not"
        );
        let second = protocol.poll_outbound_for_peer(&server, 2);
        assert_eq!(second, first);
        assert_eq!(
            protocol.serialize_count, 6,
            "two made again for want of room, two taken"
        );
        // The peer that is gone for its transport is not gone for the
        // server: the two are kept for it, and no more is.
        assert_eq!(protocol.payloads.len(), 2);
        assert_eq!(protocol.kept_payload_bytes(), room);
        assert!(protocol.remove_peer(3));
        assert!(protocol.payloads.is_empty(), "kept for no peer any longer");
        assert_eq!(protocol.kept_payload_bytes(), 0);

        // Room for less than one block: none is kept, and each peer has every
        // block serialized for it.
        protocol.max_kept_payload_bytes = sizes[0] - 1;
        protocol.set_peer_area(4, area).unwrap();
        protocol.set_peer_area(5, area).unwrap();
        let fourth = protocol.poll_outbound_for_peer(&server, 4);
        assert_eq!(fourth, first);
        assert!(protocol.payloads.is_empty());
        assert_eq!(protocol.kept_payload_bytes(), 0);
        assert_eq!(protocol.poll_outbound_for_peer(&server, 5), first);
        assert_eq!(protocol.serialize_count, 6 + 2 * blocks.len());
    }

    #[test]
    fn kept_payloads_count_what_they_hold() {
        // The sum the server tells is the sum of the lengths of what it keeps,
        // through a block kept in place of another and through each way one
        // goes.
        let at = |x: i32| Vector3i::new(x, 0, 0);
        let kept = |bytes: &[u8]| KeptPayload {
            revision: 1,
            bytes: bytes.to_vec(),
        };
        let mut payloads = KeptPayloads::default();
        assert!(payloads.is_empty());
        assert_eq!(payloads.bytes(), 0);
        payloads.insert(at(0), kept(&[1, 2, 3]));
        payloads.insert(at(1), kept(&[4, 5]));
        assert_eq!(payloads.len(), 2);
        assert_eq!(payloads.bytes(), 5);
        // In place of the one kept for the block.
        payloads.insert(at(0), kept(&[6]));
        assert_eq!(payloads.len(), 2);
        assert_eq!(payloads.bytes(), 3);
        assert!(payloads.remove(&at(1)));
        assert!(!payloads.remove(&at(1)), "kept nothing any longer");
        assert_eq!(payloads.bytes(), 1);
        payloads.insert(at(2), kept(&[7, 8, 9, 10]));
        payloads.retain(|position, _| position.x == 2);
        assert!(payloads.get(&at(0)).is_none());
        assert_eq!(payloads.len(), 1);
        assert_eq!(payloads.bytes(), 4);
        payloads.retain(|_, kept| kept.revision == 2);
        assert!(payloads.is_empty());
        assert_eq!(payloads.bytes(), 0);
    }

    #[test]
    fn the_client_cache_keeps_the_least_recently_used_blocks_out() {
        let at = |x: i32| Vector3i::new(x, 0, 0);
        let cache = RemoteBlockCache::new(2, 1024);
        assert!(cache.is_empty());
        assert!(cache.insert(at(0), 1, &[1]));
        assert!(cache.insert(at(1), 1, &[2]));
        assert!(cache.payload(at(0)).is_some(), "used again");
        assert!(cache.insert(at(2), 1, &[3]));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.revision(at(1)), None, "used longest ago");
        assert_eq!(cache.revision(at(0)), Some(1));
        assert_eq!(cache.payload(at(2)), Some((1, vec![3])));
        // A snapshot that replaces the one kept for its block is counted once.
        assert!(cache.insert(at(2), 2, &[3, 3]));
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.payload(at(2)), Some((2, vec![3, 3])));

        // The bytes limit.
        let cache = RemoteBlockCache::new(10, 100);
        assert!(
            !cache.insert(at(0), 1, &[0; 51]),
            "half the cache is too much"
        );
        assert_eq!(cache.len(), 0);
        for x in 0..4 {
            assert!(cache.insert(at(x), 1, &[0; 30]));
        }
        // 120 bytes over 100: down to 88, which drops the two oldest.
        assert_eq!(cache.len(), 2);
        assert_eq!(cache.revision(at(0)), None);
        assert_eq!(cache.revision(at(1)), None);
        assert_eq!(cache.revision(at(3)), Some(1));
        cache.clear();
        assert!(cache.is_empty());

        // Nothing kept.
        let cache = RemoteBlockCache::new(0, 1024);
        assert!(!cache.insert(at(0), 1, &[1]));
    }

    #[test]
    fn the_client_stream_answers_from_the_cache_and_else_from_the_terrain_stream() {
        use crate::streams::compressed_data::Compression;
        use crate::streams::{MemoryStream, SaveMode, VoxelSaveQuery};
        let block = |value: u64| {
            let mut buffer = VoxelBuffer::with_size(Vector3i::splat(16));
            buffer.set_voxel(value, 1, 2, 3, ChannelId::Sdf.index());
            buffer
        };
        let payload = |buffer: &VoxelBuffer| {
            let mut bytes = Vec::new();
            block_serializer::serialize_and_compress(buffer, &mut bytes, Compression::Lz4).unwrap();
            bytes
        };
        let stored = block(7);
        let inner = Arc::new(MemoryStream::new());
        inner
            .save_voxel_block(VoxelSaveQuery::new(&stored, Vector3i::new(3, 0, 0), 0))
            .unwrap();
        let cache = Arc::new(RemoteBlockCache::new(16, 1 << 20));
        assert!(cache.insert(Vector3i::new(5, 0, 0), 4, &payload(&block(9))));
        let stream = RemoteBlockStream {
            inner: inner.clone(),
            cache: cache.clone(),
            block_size: 16,
        };
        let mut buffer = VoxelBuffer::new(Allocator::Default);
        let cached = Vector3i::new(5, 0, 0);
        assert_eq!(
            stream
                .load_voxel_block(VoxelLoadQuery::new(&mut buffer, cached, 0))
                .unwrap(),
            LoadResult::Found
        );
        assert_eq!(buffer.get_voxel(1, 2, 3, ChannelId::Sdf.index()), 9);
        // Reading it counts as using it: it is the most recently used now.
        assert_eq!(
            stream
                .load_voxel_block(VoxelLoadQuery::new(&mut buffer, Vector3i::new(3, 0, 0), 0))
                .unwrap(),
            LoadResult::Found
        );
        assert_eq!(buffer.get_voxel(1, 2, 3, ChannelId::Sdf.index()), 7);
        assert_eq!(
            stream
                .load_voxel_block(VoxelLoadQuery::new(&mut buffer, Vector3i::new(9, 0, 0), 0))
                .unwrap(),
            LoadResult::NotFound
        );
        // Above LOD0 the cache is not asked.
        assert_eq!(
            stream
                .load_voxel_block(VoxelLoadQuery::new(&mut buffer, cached, 1))
                .unwrap(),
            LoadResult::NotFound
        );

        // A batch: the cached block, a missing one and a stored one.
        let mut a = VoxelBuffer::new(Allocator::Default);
        let mut b = VoxelBuffer::new(Allocator::Default);
        let mut c = VoxelBuffer::new(Allocator::Default);
        let results = stream.load_voxel_blocks(&mut [
            VoxelLoadQuery::new(&mut a, cached, 0),
            VoxelLoadQuery::new(&mut b, Vector3i::new(9, 0, 0), 0),
            VoxelLoadQuery::new(&mut c, Vector3i::new(3, 0, 0), 0),
        ]);
        assert_eq!(results.len(), 3);
        assert_eq!(results[0].as_ref().unwrap(), &LoadResult::Found);
        assert_eq!(results[1].as_ref().unwrap(), &LoadResult::NotFound);
        assert_eq!(results[2].as_ref().unwrap(), &LoadResult::Found);
        drop(results);
        assert_eq!(a.get_voxel(1, 2, 3, ChannelId::Sdf.index()), 9);
        assert_eq!(c.get_voxel(1, 2, 3, ChannelId::Sdf.index()), 7);
        // Nothing cached: the batch is the stream's own.
        let mut d = VoxelBuffer::new(Allocator::Default);
        let results =
            stream.load_voxel_blocks(&mut [VoxelLoadQuery::new(&mut d, Vector3i::new(3, 0, 0), 0)]);
        assert_eq!(results[0].as_ref().unwrap(), &LoadResult::Found);
        drop(results);
        assert_eq!(d.get_voxel(1, 2, 3, ChannelId::Sdf.index()), 7);

        // Saves, and what the stream says of itself, are the stream's.
        let saved = block(11);
        stream
            .save_voxel_block(VoxelSaveQuery::new(&saved, Vector3i::new(4, 0, 0), 0))
            .unwrap();
        let mut e = VoxelBuffer::new(Allocator::Default);
        inner
            .load_voxel_block(VoxelLoadQuery::new(&mut e, Vector3i::new(4, 0, 0), 0))
            .unwrap();
        assert_eq!(e.get_voxel(1, 2, 3, ChannelId::Sdf.index()), 11);
        assert_eq!(
            stream.get_supported_save_mode(),
            inner.get_supported_save_mode()
        );
        assert_eq!(stream.get_supported_save_mode(), SaveMode::Memory);
        assert_eq!(stream.get_lod_count(), inner.get_lod_count());
        assert_eq!(stream.get_block_size_po2(), inner.get_block_size_po2());
        assert_eq!(
            stream.get_used_channels_mask(),
            inner.get_used_channels_mask()
        );
        assert_eq!(
            stream.get_supported_block_range(),
            inner.get_supported_block_range()
        );
        assert_eq!(
            stream.get_save_generator_output(),
            inner.get_save_generator_output()
        );
        stream.flush().unwrap();

        // A full load also includes cache-only blocks, preserves local
        // instance layers, and leaves higher levels at the same address alone.
        assert!(stream.supports_loading_all_blocks());
        let overlap = Vector3i::new(3, 0, 0);
        inner.save_block(overlap, 1, &block(13));
        let instances = InstanceBlockData {
            position_range: 16.0,
            layers: vec![crate::streams::instance_data::LayerData::default()],
        };
        inner
            .update_instance_block(overlap, 0, instances.clone())
            .unwrap();
        assert!(cache.insert(overlap, 5, &payload(&block(17))));
        let all = stream.load_all_blocks().unwrap();
        assert_eq!(all.len(), 4);
        let at = |position, lod| {
            all.iter()
                .find(|b| b.position == position && b.lod == lod)
                .unwrap()
        };
        let value = |b: &FullLoadBlock| {
            b.voxels
                .as_ref()
                .unwrap()
                .get_voxel(1, 2, 3, ChannelId::Sdf.index())
        };
        assert_eq!(value(at(overlap, 0)), 17);
        assert_eq!(at(overlap, 0).instances.as_ref(), Some(&instances));
        assert_eq!(value(at(overlap, 1)), 13);
        assert_eq!(value(at(cached, 0)), 9);
        assert_eq!(value(at(Vector3i::new(4, 0, 0), 0)), 11);

        // A kept snapshot that does not decode is an error, not a block
        // quietly missing. So is one of another block size than the terrain's.
        assert!(cache.insert(Vector3i::new(6, 0, 0), 1, &[1, 2, 3]));
        assert!(matches!(
            stream.load_all_blocks(),
            Err(VoxelStreamError::CorruptData(_))
        ));
        let mut buffer = VoxelBuffer::with_size(Vector3i::splat(16));
        assert!(matches!(
            stream.load_voxel_block(VoxelLoadQuery::new(&mut buffer, Vector3i::new(6, 0, 0), 0)),
            Err(VoxelStreamError::CorruptData(_))
        ));
        let mut small_block = VoxelBuffer::with_size(Vector3i::splat(8));
        small_block.set_voxel(1, 1, 1, 1, ChannelId::Sdf.index());
        assert!(cache.insert(Vector3i::new(7, 0, 0), 1, &payload(&small_block)));
        assert!(matches!(
            stream.load_voxel_block(VoxelLoadQuery::new(&mut buffer, Vector3i::new(7, 0, 0), 0)),
            Err(VoxelStreamError::BlockFormatMismatch(_))
        ));
    }

    #[test]
    fn unedited_blocks_are_never_sent() {
        let server = make_terrain(false);
        let mut protocol = ReplicationServer::new(8);
        protocol
            .set_peer_area(1, Box3i::new(Vector3i::splat(-8), Vector3i::splat(16)))
            .unwrap();
        assert!(
            protocol.poll_outbound(&server).is_empty(),
            "pure generator blocks replicate as nothing"
        );
    }

    #[test]
    fn peer_area_exit_stops_sending() {
        let server = make_terrain(true);
        let mut protocol = ReplicationServer::new(8);
        protocol
            .set_peer_area(2, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        assert!(!protocol.poll_outbound(&server).is_empty());
        // Edit again -> revision advances; move the peer away first.
        let mut server = server;
        protocol
            .set_peer_area(
                2,
                Box3i::new(Vector3i::new(5000, 5000, 5000), Vector3i::splat(8)),
            )
            .unwrap();
        let _ = server
            .try_edit_voxel(9, Vector3i::new(6, 6, 6), ChannelId::Sdf.index())
            .unwrap();
        assert!(
            protocol.poll_outbound(&server).is_empty(),
            "blocks outside the interest box are not sent"
        );
    }

    #[test]
    fn later_revision_wins_on_reordered_delivery() {
        let mut server = make_terrain(true);
        let mut client = make_terrain(false);
        let mut protocol = ReplicationServer::new(8);
        protocol
            .set_peer_area(3, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        let first = protocol.poll_outbound(&server).remove(0).1;

        // Server edits again; second snapshot carries a higher revision.
        let _ = server
            .try_edit_voxel_metadata(Vector3i::new(3, 3, 3), Some(MetadataValue::Int(42)))
            .unwrap();
        let second = protocol.poll_outbound(&server).remove(0).1;
        assert!(second.block_revision > first.block_revision);

        // Deliver out of order: newer first, stale second must be dropped.
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_snapshot(&mut client, &second));
        assert!(!rx.apply_snapshot(&mut client, &first));
        assert_eq!(
            client.voxel_metadata(Vector3i::new(3, 3, 3)),
            Some(MetadataValue::Int(42))
        );
    }

    /// The snapshot a poll of `protocol` for its peer 1 gives for `position`.
    fn polled(
        protocol: &mut ReplicationServer,
        server: &VoxelTerrainCore,
        position: Vector3i,
    ) -> BlockSnapshot {
        protocol
            .poll_outbound_for_peer(server, 1)
            .into_iter()
            .find(|snapshot| snapshot.position_in_blocks == position)
            .unwrap_or_else(|| panic!("no snapshot of block {position:?}"))
    }

    /// Brings the block of `server` at `position` to `revision` or past it,
    /// an edit at a time, and returns the snapshot of its last one.
    fn edited_to_revision(
        protocol: &mut ReplicationServer,
        server: &mut VoxelTerrainCore,
        position: Vector3i,
        revision: u64,
    ) -> BlockSnapshot {
        let mut snapshot = polled(protocol, server, position);
        while snapshot.block_revision < revision {
            server
                .try_edit_voxel_metadata(
                    Vector3i::new(2, 2, 2),
                    Some(MetadataValue::Int(
                        i64::try_from(snapshot.block_revision).unwrap_or(0),
                    )),
                )
                .unwrap();
            snapshot = polled(protocol, server, position);
        }
        snapshot
    }

    #[test]
    fn new_session_is_applied_after_server_restart() {
        // A server started again counts its revisions from 1 again. A client
        // that kept block X at revision 7 from the server before was shown X
        // at revision 1 from the one after, and refused it: it had that
        // revision or a newer one. A frame now names the server that made
        // it, and one of another server than the snapshots kept are from
        // makes the client forget them: their revisions, and the blocks it
        // did not hold yet.
        let x = Vector3i::zero();
        let here = Box3i::new(Vector3i::splat(-4), Vector3i::splat(8));
        // The server before the restart: block X at revision 7, and block
        // (2,2,2) edited, which the client will not hold.
        let mut before = make_terrain(true);
        let mut polls_before = ReplicationServer::new(8);
        polls_before.set_peer_area(1, here).unwrap();
        let of_before = edited_to_revision(&mut polls_before, &mut before, x, 7);
        assert_eq!(of_before.block_revision, 7);
        assert_eq!(of_before.session, Some(polls_before.session()));
        assert!(before
            .try_edit_voxel(5, Vector3i::new(33, 34, 35), ChannelId::Sdf.index())
            .unwrap()
            .is_some());
        let other = polled(&mut polls_before, &before, Vector3i::new(2, 2, 2));

        // A client that pages its blocks in: it holds X around its viewer,
        // and keeps the other for when it loads.
        let mut client = streaming_client();
        page_until(&mut client, &[viewer_at(1)], holds_block_zero);
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_snapshot(&mut client, &of_before));
        assert!(rx.apply_snapshot(&mut client, &other));
        assert_eq!(rx.session(), Some(polls_before.session()));
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Int(6)),
            "block X is as the server before the restart left it"
        );
        assert!(
            rx.has_unwritten_snapshots(),
            "the other block is kept, not held"
        );
        assert_eq!(rx.cached_block_count(), 2);

        // The server after the restart: a world as it began, and its first
        // edit, of block X, at revision 1.
        let mut after = make_terrain(false);
        after
            .try_edit_voxel_metadata(
                Vector3i::new(2, 2, 2),
                Some(MetadataValue::Text("restarted".into())),
            )
            .unwrap();
        let mut polls_after = ReplicationServer::new(8);
        polls_after.set_peer_area(1, here).unwrap();
        let of_after = polled(&mut polls_after, &after, x);
        assert_ne!(polls_after.session(), polls_before.session());
        assert_eq!(of_after.session, Some(polls_after.session()));
        assert_eq!(of_after.block_revision, 1);

        // Taken, where the revision alone refused it. What was kept of the
        // server before went with it.
        assert!(rx.apply_snapshot(&mut client, &of_after));
        assert_eq!(rx.session(), Some(polls_after.session()));
        assert_eq!(rx.kept_revision(x), Some(1));
        assert_eq!(rx.cached_block_count(), 1, "the other block is forgotten");
        assert!(!rx.has_unwritten_snapshots());
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Text("restarted".into())),
            "block X is as the server after the restart made it"
        );
        // The revision 7 of the server before is no longer one the client
        // has: by the revisions of the server after, it has 1.
        assert!(rx.apply_snapshot(
            &mut client,
            &BlockSnapshot {
                block_revision: 2,
                ..of_after.clone()
            }
        ));
        // A frame of the server before, still in flight, names that server
        // again: it is taken the same way, and the client follows it back.
        assert!(rx.apply_snapshot(&mut client, &of_before));
        assert_eq!(rx.session(), Some(polls_before.session()));
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Int(6))
        );
        assert!(client.shutdown_and_flush().is_ok());
    }

    #[test]
    fn two_servers_of_one_process_differ_in_their_sessions() {
        let first = ReplicationServer::new(8);
        let second = ReplicationServer::new(8);
        assert_ne!(first.session(), second.session());
    }

    #[test]
    fn a_session_differs_by_the_seed_of_its_process_alone() {
        // Two containers have one pid and start in one nanosecond, and each
        // runs its first server: the time, the pid and the count are the
        // same, and the seed of the process is all that tells them apart.
        let nanosecond = 1_700_000_000_123_456_789;
        let sessions: std::collections::HashSet<u64> = (0..65_536u64)
            .map(|seed| mix_session(nanosecond, 1, 0, seed))
            .collect();
        assert_eq!(
            sessions.len(),
            65_536,
            "seeds of one time, pid and count gave one session"
        );
        // A start that differs in another term alone differs as well.
        assert_ne!(
            mix_session(nanosecond, 1, 0, 7),
            mix_session(nanosecond, 1, 1, 7)
        );
        assert_ne!(
            mix_session(nanosecond, 1, 0, 7),
            mix_session(nanosecond, 2, 0, 7)
        );
        assert_ne!(
            mix_session(nanosecond, 1, 0, 7),
            mix_session(nanosecond + 1, 1, 0, 7)
        );
        assert_eq!(
            mix_session(nanosecond, 1, 0, 7),
            mix_session(nanosecond, 1, 0, 7)
        );
    }

    /// Run as the child of `two_processes_differ_in_their_seed`: prints the
    /// seed of its process and does nothing else.
    #[test]
    fn child_prints_its_process_seed() {
        if std::env::var_os("VOXEL_REPLICATION_SEED_CHILD").is_none() {
            return;
        }
        println!("{:016x}", process_seed());
    }

    #[test]
    fn two_processes_differ_in_their_seed() {
        // The seed is read once in a process. Another run of this binary is
        // another process, and reads its own.
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "terrain::replication::tests::child_prints_its_process_seed",
                "--nocapture",
            ])
            .env("VOXEL_REPLICATION_SEED_CHILD", "1")
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "the child did not run: {}",
            String::from_utf8_lossy(&child.stderr)
        );
        let printed = String::from_utf8_lossy(&child.stdout);
        let seed = printed
            .lines()
            .rev()
            .find_map(|line| u64::from_str_radix(line.trim(), 16).ok())
            .unwrap_or_else(|| panic!("no seed in what the child printed: {printed}"));
        assert_ne!(seed, process_seed(), "two processes read one seed");
    }

    #[cfg(unix)]
    #[test]
    fn the_kernel_gives_each_reading_its_own_bits() {
        // Where `/dev/urandom` cannot be read, the fallback is the source,
        // and it gives a process the one seed.
        let (Some(first), Some(second)) = (os_random_u64(), os_random_u64()) else {
            return;
        };
        assert_ne!(first, second);
    }

    #[test]
    fn a_version_1_frame_is_taken_as_it_was() {
        // A server of the version before frames named their server sends
        // version 1 frames. A client takes them by their revision alone, as
        // it always did, and learns no server from them.
        let mut server = make_terrain(true);
        let mut polls = ReplicationServer::new(8);
        polls
            .set_peer_area(1, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        let x = Vector3i::zero();
        let of_before = edited_to_revision(&mut polls, &mut server, x, 7);
        let old = BlockSnapshot {
            session: None,
            ..of_before.clone()
        };
        let mut frame = Vec::new();
        old.encode(&mut frame);
        assert_eq!(&frame[1..3], &PROTOCOL_VERSION_V1.to_le_bytes());

        let mut client = make_terrain(false);
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_frame(&mut client, &frame));
        assert_eq!(rx.session(), None, "a version 1 frame names no server");
        assert_eq!(rx.kept_revision(x), Some(7));
        // Again, or older: refused by the revision, as before.
        assert!(!rx.apply_frame(&mut client, &frame));
        assert!(!rx.apply_snapshot(
            &mut client,
            &BlockSnapshot {
                block_revision: 6,
                ..old.clone()
            }
        ));
        assert_eq!(
            client.voxel_metadata(Vector3i::new(2, 2, 2)),
            Some(MetadataValue::Int(6)),
            "and the frame is in the block"
        );

        // A client that knows its server from a version 2 frame takes a
        // version 1 frame by the revision as it did, and keeps its server.
        let mut other_server = make_terrain(true);
        let mut other_polls = ReplicationServer::new(8);
        other_polls
            .set_peer_area(1, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        let of_other = edited_to_revision(&mut other_polls, &mut other_server, x, 7);
        let mut other_client = make_terrain(false);
        let mut other_rx = ReplicationClient::new();
        assert!(other_rx.apply_snapshot(&mut other_client, &of_other));
        let known = other_rx.session();
        assert!(!other_rx.apply_snapshot(
            &mut other_client,
            &BlockSnapshot {
                session: None,
                block_revision: 7,
                ..of_other.clone()
            }
        ));
        let newer = BlockSnapshot {
            session: None,
            block_revision: 8,
            ..of_other.clone()
        };
        assert!(other_rx.apply_snapshot(&mut other_client, &newer));
        assert_eq!(other_rx.session(), known);
        assert_eq!(other_rx.kept_revision(x), Some(8));
    }

    #[test]
    fn a_frame_that_names_another_server_and_is_kept_nowhere_forgets_nothing() {
        // The forgetfulness waits until the frame is one to keep: a frame of
        // another server that does not decode is kept nowhere, and takes
        // nothing of what the client has with it.
        let mut server = make_terrain(true);
        let mut polls = ReplicationServer::new(8);
        polls
            .set_peer_area(1, Box3i::new(Vector3i::splat(-4), Vector3i::splat(8)))
            .unwrap();
        let snapshot = edited_to_revision(&mut polls, &mut server, Vector3i::zero(), 3);
        let mut client = make_terrain(false);
        let mut rx = ReplicationClient::new();
        assert!(rx.apply_snapshot(&mut client, &snapshot));
        let of_another = BlockSnapshot {
            session: snapshot.session.map(|session| session ^ 1),
            payload: vec![1, 2, 3],
            ..snapshot.clone()
        };
        assert!(!rx.apply_snapshot(&mut client, &of_another));
        assert_eq!(rx.session(), snapshot.session);
        assert_eq!(
            rx.kept_revision(Vector3i::zero()),
            Some(snapshot.block_revision)
        );
    }

    /// A mesher that counts its builds and makes nothing.
    struct CountingMesher(std::sync::Arc<std::sync::atomic::AtomicUsize>);

    impl crate::meshers::VoxelMesher for CountingMesher {
        fn build(
            &self,
            _output: &mut crate::meshers::MesherOutput,
            _input: &crate::meshers::MesherInput<'_>,
        ) {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }

        fn supports_lod(&self) -> bool {
            true
        }
    }

    fn builds_for_a_viewer(demand: crate::terrain::clipbox_coordinator::MeshDemand) -> usize {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let builds = std::sync::Arc::new(AtomicUsize::new(0));
        let mut terrain = streaming_terrain_with(Arc::new(CountingMesher(builds.clone())));
        let viewer = ViewerUpdate {
            id: 3,
            demand,
            ..viewer_at(1)
        };
        let expected = if demand.any() { 64 } else { 8 };
        page_until(&mut terrain, &[viewer], |terrain| {
            terrain.data().block_positions(0).len() == expected
        });
        for _ in 0..40 {
            let _ = terrain.try_process(&[viewer]).unwrap();
            terrain.wait_for_pending_tasks();
        }
        assert!(terrain.shutdown_and_flush().is_ok());
        builds.load(Ordering::SeqCst)
    }

    #[test]
    fn a_viewer_that_asks_for_no_mesh_gets_none() {
        // Regression: a block was meshed when its data arrived although no
        // viewer had asked a mesh of it. A server keeps such a viewer over
        // each of its players only to load the blocks of their areas, and
        // meshing them is the largest expense there is, for meshes nobody
        // sees.
        use crate::terrain::clipbox_coordinator::MeshDemand;
        assert_eq!(
            builds_for_a_viewer(MeshDemand {
                visuals: false,
                collisions: false
            }),
            0
        );
        assert!(
            builds_for_a_viewer(MeshDemand {
                visuals: true,
                collisions: true
            }) > 0
        );
    }

    #[test]
    fn a_mesh_is_built_once_a_viewer_asks_for_it() {
        // The same terrain, with a viewer that starts asking for meshes
        // after the blocks are loaded: they are meshed then.
        use std::sync::atomic::{AtomicUsize, Ordering};
        let builds = std::sync::Arc::new(AtomicUsize::new(0));
        let mut terrain = streaming_terrain_with(Arc::new(CountingMesher(builds.clone())));
        use crate::terrain::clipbox_coordinator::MeshDemand;
        let asking = ViewerUpdate {
            id: 3,
            ..viewer_at(1)
        };
        let silent = ViewerUpdate {
            id: 3,
            demand: MeshDemand {
                visuals: false,
                collisions: false,
            },
            ..viewer_at(1)
        };
        page_until(&mut terrain, &[silent], |terrain| {
            terrain.data().block_positions(0).len() == 8
        });
        assert!(terrain.mesh_blocks().is_empty());
        for _ in 0..10 {
            let _ = terrain.try_process(&[silent]).unwrap();
            terrain.wait_for_pending_tasks();
        }
        assert_eq!(builds.load(Ordering::SeqCst), 0);
        for _ in 0..10 {
            let _ = terrain.try_process(&[asking]).unwrap();
            terrain.wait_for_pending_tasks();
        }
        assert!(builds.load(Ordering::SeqCst) > 0, "meshed once asked");
        // And left alone again when the viewer stops asking.
        let built = builds.load(Ordering::SeqCst);
        for _ in 0..10 {
            let _ = terrain.try_process(&[silent]).unwrap();
            terrain.wait_for_pending_tasks();
        }
        assert_eq!(builds.load(Ordering::SeqCst), built);
        // An edit under a viewer that asks for no mesh does not mesh either.
        assert!(terrain
            .try_edit_voxel(9, Vector3i::new(2, 2, 2), ChannelId::Sdf.index())
            .unwrap()
            .is_some());
        for _ in 0..10 {
            let _ = terrain.try_process(&[silent]).unwrap();
            terrain.wait_for_pending_tasks();
        }
        assert_eq!(builds.load(Ordering::SeqCst), built);
        assert!(terrain.shutdown_and_flush().is_ok());
    }
}
