//! In-memory voxel and instance storage, ported from `VoxelStreamMemory`.
//!
//! The C++ stream keeps separate maps at each level of detail. Here two
//! maps use (block position, LOD) keys. A full load joins them on that key
//! and includes addresses with only one of the two payloads.

use super::compressed_data::Compression;
use super::instance_data::InstanceBlockData;
use super::voxel_stream::{
    FullLoadBlock, LoadResult, SaveMode, StreamResult, VoxelLoadQuery, VoxelSaveQuery, VoxelStream,
    VoxelStreamError,
};
use crate::constants::voxel_constants::MAX_LOD;
use crate::math::Vector3i;
use crate::storage::voxel_buffer::ALL_CHANNELS_MASK;
use crate::storage::{Allocator, VoxelBuffer};
use std::collections::HashMap;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, PoisonError, RwLock as StdRwLock, RwLockReadGuard as StdRwLockReadGuard,
    RwLockWriteGuard as StdRwLockWriteGuard,
};

/// Retain immutable payloads across concurrent overwrites and clears, so
/// copying and decompression can run without holding either map lock.
#[derive(Debug, Clone)]
enum Stored {
    Voxels(Arc<VoxelBuffer>),
    Compressed(Arc<Vec<u8>>),
}

impl Stored {
    fn read_into(&self, out: &mut VoxelBuffer) -> StreamResult<()> {
        match self {
            Self::Voxels(stored) => stored.copy_to(out),
            Self::Compressed(bytes) => {
                super::block_serializer::decompress_and_deserialize(bytes, out)
                    .map_err(|error| VoxelStreamError::CorruptData(error.to_string()))?;
            }
        }
        Ok(())
    }
}

/// In-memory stream with independently saved voxels and instance layers.
/// Reads return owned copies. Operations on both maps lock voxels first.
#[derive(Debug, Default)]
pub struct MemoryStream {
    blocks: StdRwLock<HashMap<(Vector3i, u8), Stored>>,
    instances: StdRwLock<HashMap<(Vector3i, u8), Arc<InstanceBlockData>>>,
    save_generator_output: AtomicBool,
    /// How the blocks saved from now on are kept: `None`, as voxels.
    compression: StdRwLock<Option<Compression>>,
}

impl MemoryStream {
    /// Empty stream. Matches a default-constructed `VoxelStreamMemory`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Make the terrain save into this stream the blocks a generator fills.
    pub fn set_save_generator_output(&self, enabled: bool) {
        self.save_generator_output.store(enabled, Ordering::Relaxed);
    }

    /// Number of voxel blocks, excluding instance-only entries.
    pub fn len(&self) -> usize {
        self.read_blocks().len()
    }

    /// Whether the stream holds no voxel blocks.
    pub fn is_empty(&self) -> bool {
        self.read_blocks().is_empty()
    }

    /// Whether the stream reports the given persistence mode. Always
    /// [`SaveMode::Memory`] for [`MemoryStream`]; provided so a generic test
    /// harness can branch on it the way it would on `VoxelStream::supports_*`.
    pub fn get_supported_save_mode(&self) -> SaveMode {
        SaveMode::Memory
    }

    /// Keep the blocks saved from now on compressed with `compression`.
    /// Blocks saved before keep what they have. Matches the inherited
    /// `compression_mode` of `VoxelStreamMemory`: compressing costs time here,
    /// and saves memory, which suits the tests and small worlds of this stream.
    pub fn set_compression(&self, compression: Option<Compression>) {
        *self.write_compression() = compression;
    }

    /// How many stored blocks are kept compressed.
    pub fn compressed_block_count(&self) -> usize {
        self.read_blocks()
            .values()
            .filter(|stored| matches!(stored, Stored::Compressed(_)))
            .count()
    }

    /// Store `voxels` at `(position, lod)`, overwriting any prior block at
    /// that key. Ported from `save_voxel_blocks` (single-block path).
    ///
    /// Without a compression, the block is copied in, as the C++ does through
    /// `voxel_buffer.copy_to(dst.voxels, true)`, so the caller keeps its own
    /// copy. With one, it is serialized and compressed, the way a file stream
    /// would keep it; a block that cannot be is kept as voxels, so it stays
    /// readable. Saving a block whose size is empty is silently ignored,
    /// matching the "you can't have meaningfully saved nothing" invariant the
    /// cache enforces too.
    pub fn save_block(&self, position: Vector3i, lod: u8, voxels: &VoxelBuffer) {
        if voxels.size().is_empty_size() {
            return;
        }
        let as_voxels = || {
            let mut entry = VoxelBuffer::new(voxels.allocator());
            voxels.copy_to(&mut entry);
            Stored::Voxels(Arc::new(entry))
        };
        let compression = *self.read_compression();
        let stored = match compression {
            Some(compression @ (Compression::Lz4 | Compression::Lz4Be | Compression::Zstd)) => {
                let mut bytes = Vec::new();
                match super::block_serializer::serialize_and_compress(
                    voxels,
                    &mut bytes,
                    compression,
                ) {
                    Ok(_) => Stored::Compressed(Arc::new(bytes)),
                    Err(_) => as_voxels(),
                }
            }
            _ => as_voxels(),
        };
        self.write_blocks().insert((position, lod), stored);
    }

    /// Load the block at `(position, lod)` into `out_voxels`. Ported from
    /// `load_voxel_blocks` (single-block path).
    ///
    /// Returns [`LoadResult::Found`] and copies the stored buffer into
    /// `out_voxels` (resized to match) on a hit; [`LoadResult::NotFound`] on a
    /// miss, leaving `out_voxels` untouched — exactly as the C++ code leaves
    /// `q.voxel_buffer` untouched when setting `RESULT_BLOCK_NOT_FOUND`.
    pub fn load_block(
        &self,
        position: Vector3i,
        lod: u8,
        out_voxels: &mut VoxelBuffer,
    ) -> LoadResult {
        self.try_load_block(position, lod, out_voxels)
            .unwrap_or(LoadResult::NotFound)
    }

    /// [`Self::load_block`], reporting a stored block that cannot be decoded.
    pub fn try_load_block(
        &self,
        position: Vector3i,
        lod: u8,
        out_voxels: &mut VoxelBuffer,
    ) -> StreamResult<LoadResult> {
        let block = self.read_blocks().get(&(position, lod)).cloned();
        let Some(block) = block else {
            return Ok(LoadResult::NotFound);
        };
        block.read_into(out_voxels)?;
        Ok(LoadResult::Found)
    }

    /// Remove a stored block. Useful when a test wants to model a block being
    /// deleted between a save and a subsequent load. No direct C++ counterpart
    /// (the memory stream never erases), but trivially faithful to the
    /// underlying map storage.
    pub fn remove(&self, position: Vector3i, lod: u8) -> bool {
        self.write_blocks().remove(&(position, lod)).is_some()
    }

    /// Drop every stored block.
    pub fn clear(&self) {
        let mut blocks = self.write_blocks();
        let mut instances = self
            .instances
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        blocks.clear();
        instances.clear();
    }

    fn read_blocks(&self) -> StdRwLockReadGuard<'_, HashMap<(Vector3i, u8), Stored>> {
        self.blocks.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn write_blocks(&self) -> StdRwLockWriteGuard<'_, HashMap<(Vector3i, u8), Stored>> {
        self.blocks.write().unwrap_or_else(PoisonError::into_inner)
    }

    fn read_compression(&self) -> StdRwLockReadGuard<'_, Option<Compression>> {
        self.compression
            .read()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn write_compression(&self) -> StdRwLockWriteGuard<'_, Option<Compression>> {
        self.compression
            .write()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl VoxelStream for MemoryStream {
    fn load_voxel_block(&self, query: VoxelLoadQuery<'_>) -> StreamResult<LoadResult> {
        self.try_load_block(
            query.position_in_blocks,
            query.lod_index,
            query.voxel_buffer,
        )
    }

    fn save_voxel_block(&self, query: VoxelSaveQuery<'_>) -> StreamResult<()> {
        self.save_block(
            query.position_in_blocks,
            query.lod_index,
            query.voxel_buffer,
        );
        Ok(())
    }

    fn supports_loading_all_blocks(&self) -> bool {
        true
    }

    fn load_all_blocks(&self) -> StreamResult<Vec<FullLoadBlock>> {
        // Hold both read locks for a consistent view, retaining only handles
        // until after the locks are released. Include instance-only addresses.
        let mut snapshot = {
            let blocks = self.read_blocks();
            let instances = self
                .instances
                .read()
                .unwrap_or_else(PoisonError::into_inner);
            let mut rows = Vec::with_capacity(blocks.len().max(instances.len()));
            for (key, block) in blocks.iter() {
                rows.push((*key, Some(block.clone()), instances.get(key).cloned()));
            }
            for (key, data) in instances.iter() {
                if !blocks.contains_key(key) {
                    rows.push((*key, None, Some(data.clone())));
                }
            }
            rows
        };
        // As in the upstream per-LOD walk, visit finer levels first.
        snapshot.sort_unstable_by_key(|&((_, lod), _, _)| lod);
        let mut result = Vec::with_capacity(snapshot.len());
        for ((position, lod), stored, instances) in snapshot {
            let voxels = if let Some(stored) = stored {
                let mut out = VoxelBuffer::new(Allocator::Default);
                stored.read_into(&mut out)?;
                Some(out)
            } else {
                None
            };
            result.push(FullLoadBlock {
                position,
                lod,
                voxels,
                instances: instances.map(Arc::unwrap_or_clone),
            });
        }
        Ok(result)
    }

    fn supports_instance_blocks(&self) -> bool {
        true
    }

    fn load_instance_block(
        &self,
        position: Vector3i,
        lod: u8,
    ) -> StreamResult<Option<InstanceBlockData>> {
        let block = self
            .instances
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&(position, lod))
            .cloned();
        Ok(block.map(Arc::unwrap_or_clone))
    }

    fn update_instance_block(
        &self,
        position: Vector3i,
        lod: u8,
        data: InstanceBlockData,
    ) -> StreamResult<()> {
        if data.layers.is_empty() {
            return Ok(());
        }
        let mut blocks = self
            .instances
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        let block = Arc::make_mut(blocks.entry((position, lod)).or_default());
        block.position_range = data.position_range;
        for layer in data.layers {
            match block.layers.iter_mut().find(|old| old.id == layer.id) {
                Some(old) => *old = layer,
                None => block.layers.push(layer),
            }
        }
        Ok(())
    }

    fn get_used_channels_mask(&self) -> u8 {
        ALL_CHANNELS_MASK
    }

    fn get_lod_count(&self) -> u8 {
        MAX_LOD as u8
    }

    fn get_supported_save_mode(&self) -> SaveMode {
        SaveMode::Memory
    }

    fn get_save_generator_output(&self) -> bool {
        self.save_generator_output.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vector3i;
    use crate::storage::{Allocator, ChannelDepth, ChannelId, VoxelBuffer};
    use crate::streams::{VoxelLoadQuery, VoxelSaveQuery, VoxelStream};

    /// Build a small non-uniform block: a 2³ buffer with `value` written to one
    /// voxel in the Type channel, so a copy is observably different from a
    /// freshly-created uniform-default buffer.
    fn sample_block(value: u64) -> VoxelBuffer {
        let mut b = VoxelBuffer::with_size(Vector3i::new(2, 2, 2));
        b.set_voxel(value, 1, 0, 1, ChannelId::Type.index());
        b
    }

    /// Read the Type-channel voxel back, exercising the (de)compress path so
    /// stored copies stay byte-identical with the original.
    fn type_voxel(buf: &VoxelBuffer, x: i32, y: i32, z: i32) -> u64 {
        buf.get_voxel(x, y, z, ChannelId::Type.index())
    }

    #[test]
    fn concurrent_instance_layers_survive_removals_and_voxel_writes() {
        use crate::streams::instance_data::{InstanceData, LayerData};
        use crate::streams::SaveLatencyStream;
        use std::sync::Arc;
        let memory = Arc::new(MemoryStream::new());
        let stream = SaveLatencyStream::new(memory.clone());
        let pos = Vector3i::new(-2, 1, 0);
        let layer = |id, count| InstanceBlockData {
            position_range: 16.0,
            layers: vec![LayerData {
                id,
                instances: vec![InstanceData::default(); count],
                ..LayerData::default()
            }],
        };
        assert!(stream.supports_instance_blocks());
        std::thread::scope(|scope| {
            for id in 1..=4 {
                let stream = &stream;
                scope.spawn(move || stream.update_instance_block(pos, 0, layer(id, 2)).unwrap());
            }
        });
        stream.update_instance_block(pos, 0, layer(2, 0)).unwrap();
        memory.save_block(pos, 0, &sample_block(77));
        assert_eq!(stream.load_instance_block(pos, 1).unwrap(), None);
        let mut data = stream.load_instance_block(pos, 0).unwrap().unwrap();
        assert_eq!(data.layers.len(), 4);
        for layer in &data.layers {
            assert_eq!(layer.instances.len(), if layer.id == 2 { 0 } else { 2 });
        }
        data.layers.clear();
        assert_eq!(
            stream
                .load_instance_block(pos, 0)
                .unwrap()
                .unwrap()
                .layers
                .len(),
            4
        );
        memory.clear();
        assert_eq!(stream.load_instance_block(pos, 0).unwrap(), None);
    }

    #[test]
    fn full_load_joins_by_address_and_returns_owned_voxels_and_instances() {
        use crate::storage::MetadataValue;
        use crate::streams::instance_data::{InstanceData, LayerData};

        let stream = MemoryStream::new();
        assert!(stream.supports_loading_all_blocks());
        assert!(stream.load_all_blocks().unwrap().is_empty());
        let pos = Vector3i::new(-3, 5, 1);
        let other = Vector3i::new(-2, 5, 1);
        let local = Vector3i::new(1, 0, 1);
        let ci = ChannelId::Type.index();
        let mut source = sample_block(0);
        source.set_channel_depth(ci, ChannelDepth::Bit32);
        source.clear_channel(ChannelId::Color.index(), 17);
        source.set_block_metadata(MetadataValue::Text("world".into()));
        source.set_voxel_metadata(local, MetadataValue::Int(123));
        source.set_voxel(0x1234_5678, 1, 0, 1, ci);
        stream.save_block(pos, 0, &source);
        stream.set_compression(Some(Compression::Lz4));
        source.set_voxel(0x8765_4321, 1, 0, 1, ci);
        stream.save_block(pos, 2, &source);
        assert_eq!(stream.compressed_block_count(), 1);
        let mut instances = InstanceBlockData {
            position_range: 16.0,
            layers: vec![LayerData {
                id: 8,
                instances: vec![InstanceData::default()],
                ..LayerData::default()
            }],
        };
        stream
            .update_instance_block(pos, 0, instances.clone())
            .unwrap();
        instances.layers[0].instances.clear();
        stream
            .update_instance_block(pos, 1, instances.clone())
            .unwrap();
        stream
            .update_instance_block(other, 0, instances.clone())
            .unwrap();

        let mut snapshot = stream.load_all_blocks().unwrap();
        assert_eq!(snapshot.len(), 4);
        assert!(snapshot.is_sorted_by_key(|b| b.lod));
        for (position, lod) in [(other, 0), (pos, 1)] {
            let block = snapshot
                .iter()
                .find(|b| (b.position, b.lod) == (position, lod))
                .unwrap();
            assert!(block.voxels.is_none());
            assert_eq!(block.instances.as_ref(), Some(&instances));
        }
        for (lod, value) in [(0, 0x1234_5678), (2, 0x8765_4321)] {
            let block = snapshot
                .iter_mut()
                .find(|b| (b.position, b.lod) == (pos, lod))
                .unwrap();
            let voxels = block.voxels.as_mut().unwrap();
            assert_eq!(voxels.size(), Vector3i::splat(2));
            assert_eq!(voxels.channel_depth(ci), ChannelDepth::Bit32);
            assert_eq!(type_voxel(voxels, 1, 0, 1), value);
            assert_eq!(voxels.channel_default(ChannelId::Color.index()), 17);
            assert_eq!(voxels.block_metadata(), source.block_metadata());
            assert_eq!(voxels.voxel_metadata(local), source.voxel_metadata(local));
            if lod == 0 {
                let layers = &mut block.instances.as_mut().unwrap().layers;
                assert_eq!(layers[0].instances.len(), 1);
                layers.clear();
            } else {
                assert!(block.instances.is_none());
            }
            voxels.clear();
            let mut reread = VoxelBuffer::new(Allocator::Default);
            assert_eq!(stream.load_block(pos, lod, &mut reread), LoadResult::Found);
            assert_eq!(type_voxel(&reread, 1, 0, 1), value);
        }
        assert_eq!(
            stream
                .load_instance_block(pos, 0)
                .unwrap()
                .unwrap()
                .layers
                .len(),
            1
        );
        stream.clear();
        assert!(stream.load_all_blocks().unwrap().is_empty());
    }

    #[test]
    fn full_load_reports_a_corrupt_block_and_keeps_the_stream_intact() {
        let stream = MemoryStream::new();
        let position = Vector3i::zero();
        stream.save_block(position, 0, &sample_block(7));
        stream
            .write_blocks()
            .insert((position, 1), Stored::Compressed(Arc::new(vec![1])));
        assert!(matches!(
            stream.load_all_blocks(),
            Err(VoxelStreamError::CorruptData(_))
        ));
        assert_eq!(stream.len(), 2);
        assert!(stream.remove(position, 1));
        let snapshot = stream.load_all_blocks().unwrap();
        assert_eq!(type_voxel(snapshot[0].voxels.as_ref().unwrap(), 1, 0, 1), 7);
    }

    #[test]
    fn supported_save_mode_is_memory() {
        let stream = MemoryStream::new();
        assert_eq!(stream.get_supported_save_mode(), SaveMode::Memory);
    }

    #[test]
    fn save_then_load_round_trips_block_data() {
        let stream = MemoryStream::new();
        let pos = Vector3i::new(5, -3, 1);
        let stored = sample_block(123);

        stream.save_block(pos, 0, &stored);
        assert_eq!(stream.len(), 1);

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        assert_eq!(stream.load_block(pos, 0, &mut loaded), LoadResult::Found);
        assert_eq!(loaded.size(), Vector3i::new(2, 2, 2));
        assert_eq!(type_voxel(&loaded, 1, 0, 1), 123);
        // Untouched voxels keep the (now-materialized) default of 0.
        assert_eq!(type_voxel(&loaded, 0, 0, 0), 0);
    }

    #[test]
    fn save_then_load_preserves_block_and_voxel_metadata() {
        let stream = MemoryStream::new();
        let pos = Vector3i::new(1, 2, 3);
        let mut stored = sample_block(9);
        stored.set_block_metadata(crate::storage::MetadataValue::Text("meta".into()));
        stored.set_voxel_metadata(
            Vector3i::new(1, 0, 1),
            crate::storage::MetadataValue::Int(4),
        );

        stream.save_block(pos, 0, &stored);

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        assert_eq!(stream.load_block(pos, 0, &mut loaded), LoadResult::Found);
        assert_eq!(
            *loaded.block_metadata(),
            crate::storage::MetadataValue::Text("meta".into())
        );
        assert_eq!(
            loaded.voxel_metadata(Vector3i::new(1, 0, 1)),
            Some(&crate::storage::MetadataValue::Int(4))
        );
    }

    #[test]
    fn compressed_blocks_round_trip_and_count_as_compressed() {
        let stream = MemoryStream::new();
        let pos = Vector3i::new(5, -3, 1);
        let stored = sample_block(77);
        stream.save_block(pos, 0, &stored);
        assert_eq!(stream.compressed_block_count(), 0);

        stream.set_compression(Some(Compression::Lz4));
        let mut stored = sample_block(123);
        stored.set_block_metadata(crate::storage::MetadataValue::Text("meta".into()));
        stream.save_block(pos, 0, &stored);
        assert_eq!(stream.len(), 1);
        assert_eq!(stream.compressed_block_count(), 1);

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        assert_eq!(stream.load_block(pos, 0, &mut loaded), LoadResult::Found);
        assert_eq!(loaded.size(), Vector3i::new(2, 2, 2));
        assert_eq!(type_voxel(&loaded, 1, 0, 1), 123);
        assert_eq!(
            *loaded.block_metadata(),
            crate::storage::MetadataValue::Text("meta".into())
        );

        // Back to voxels for the blocks saved from now on.
        stream.set_compression(None);
        stream.save_block(pos, 1, &sample_block(5));
        assert_eq!(stream.len(), 2);
        assert_eq!(stream.compressed_block_count(), 1);
    }

    #[test]
    fn try_load_block_answers_through_the_stream_result() {
        let stream = MemoryStream::new();
        stream.set_compression(Some(Compression::Lz4));
        stream.save_block(Vector3i::zero(), 0, &sample_block(3));
        assert!(matches!(
            stream.try_load_block(
                Vector3i::zero(),
                0,
                &mut VoxelBuffer::new(Allocator::Default)
            ),
            Ok(LoadResult::Found)
        ));
        assert_eq!(
            stream.try_load_block(
                Vector3i::zero(),
                1,
                &mut VoxelBuffer::new(Allocator::Default)
            ),
            Ok(LoadResult::NotFound)
        );
    }

    #[test]
    fn load_returns_not_found_on_miss_and_leaves_buffer_untouched() {
        let stream = MemoryStream::new();
        let mut out = VoxelBuffer::with_size(Vector3i::new(2, 2, 2));
        out.set_voxel(7, 0, 0, 0, ChannelId::Type.index());

        assert_eq!(
            stream.load_block(Vector3i::new(0, 0, 0), 0, &mut out),
            LoadResult::NotFound
        );
        // Miss must not touch the caller's buffer.
        assert_eq!(type_voxel(&out, 0, 0, 0), 7);
    }

    #[test]
    fn save_overwrites_existing_block_at_same_key() {
        let stream = MemoryStream::new();
        let pos = Vector3i::new(2, 2, 2);

        stream.save_block(pos, 0, &sample_block(1));
        stream.save_block(pos, 0, &sample_block(2));
        assert_eq!(stream.len(), 1, "overwrite must not grow the entry count");

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        assert_eq!(stream.load_block(pos, 0, &mut loaded), LoadResult::Found);
        assert_eq!(type_voxel(&loaded, 1, 0, 1), 2);
    }

    #[test]
    fn save_ignores_empty_size_buffer() {
        let stream = MemoryStream::new();
        let empty = VoxelBuffer::new(Allocator::Default); // size (0,0,0)
        stream.save_block(Vector3i::new(0, 0, 0), 0, &empty);
        assert!(stream.is_empty(), "empty-size buffer must not be stored");
    }

    #[test]
    fn keys_distinct_on_position_and_lod() {
        let stream = MemoryStream::new();
        let pos = Vector3i::new(1, 1, 1);

        stream.save_block(pos, 0, &sample_block(10));
        stream.save_block(pos, 2, &sample_block(20));
        assert_eq!(stream.len(), 2);

        let mut a = VoxelBuffer::new(Allocator::Default);
        let mut b = VoxelBuffer::new(Allocator::Default);
        assert_eq!(stream.load_block(pos, 0, &mut a), LoadResult::Found);
        assert_eq!(stream.load_block(pos, 2, &mut b), LoadResult::Found);
        assert_eq!(type_voxel(&a, 1, 0, 1), 10);
        assert_eq!(type_voxel(&b, 1, 0, 1), 20);
    }

    #[test]
    fn round_trips_custom_channel_depths() {
        let stream = MemoryStream::new();
        let pos = Vector3i::new(-4, 5, 6);
        let mut stored = sample_block(0x1234_5678);
        stored.set_channel_depth(ChannelId::Type.index(), ChannelDepth::Bit32);
        stored.set_voxel(0x1234_5678, 1, 0, 1, ChannelId::Type.index());

        stream.save_block(pos, 0, &stored);

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        assert_eq!(stream.load_block(pos, 0, &mut loaded), LoadResult::Found);
        assert_eq!(
            loaded.channel_depth(ChannelId::Type.index()),
            ChannelDepth::Bit32
        );
        assert_eq!(type_voxel(&loaded, 1, 0, 1), 0x1234_5678);
    }

    #[test]
    fn implements_voxel_stream_contract() {
        let stream = MemoryStream::new();
        let pos = Vector3i::new(8, 0, -2);
        let stored = sample_block(77);
        stream
            .save_voxel_block(VoxelSaveQuery::new(&stored, pos, 0))
            .unwrap();

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        let result = stream
            .load_voxel_block(VoxelLoadQuery::new(&mut loaded, pos, 0))
            .unwrap();

        assert_eq!(result, LoadResult::Found);
        assert_eq!(type_voxel(&loaded, 1, 0, 1), 77);
        assert_eq!(stream.get_supported_save_mode(), SaveMode::Memory);
        assert_eq!(stream.get_used_channels_mask(), ALL_CHANNELS_MASK);
        assert_eq!(stream.get_lod_count(), MAX_LOD as u8);
    }
}
