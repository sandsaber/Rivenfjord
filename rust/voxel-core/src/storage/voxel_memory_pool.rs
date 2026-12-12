//! Thread-safe, power-of-two storage for voxel channels.
//!
//! Each depth has its own buckets so a recycled vector keeps its element
//! type and alignment. The public byte API shares the 8-bit channel buckets.
//! Counters include reserved capacity, even when only part of a block is used.

use super::depth::ChannelDepth;
use super::voxel_buffer::ChannelData;
use std::collections::TryReserveError;
use std::mem::size_of;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;

/// Maximum power-of-two block size the pool handles: 2²⁰ = 1,048,576 bytes.
/// Allocations larger than this bypass the pool (allocated fresh each time).
/// Matches the C++ `FixedArray<Pool, 21>` (indices 0..=20).
pub const MAX_POT_EXPONENT: usize = 20;
/// Highest supported (pooled) allocation size, in bytes.
pub const HIGHEST_SUPPORTED_SIZE: usize = 1 << MAX_POT_EXPONENT;
/// Number of power-of-two buckets (exponents 0..=MAX_POT_EXPONENT inclusive).
const POT_COUNT: usize = MAX_POT_EXPONENT + 1;

/// Returns the power-of-two exponent `i` such that `2^i` is the smallest power
/// of two `>= size`. Used to pick the bucket. Matches `get_pool_index_from_size`.
///
/// Panics (debug) if `size` is 0 or exceeds `HIGHEST_SUPPORTED_SIZE`.
#[inline]
fn pool_index_from_size(size: usize) -> usize {
    debug_assert!(size != 0, "VoxelMemoryPool: zero-size allocation");
    debug_assert!(
        size <= HIGHEST_SUPPORTED_SIZE,
        "VoxelMemoryPool: size {size} exceeds pooled max {HIGHEST_SUPPORTED_SIZE}"
    );
    size.next_power_of_two().trailing_zeros() as usize
}

type Buckets<T> = [Mutex<Vec<Vec<T>>>; POT_COUNT];

/// A caller-owned pool. Share it between buffers with an `Arc`.
#[derive(Default)]
pub struct VoxelMemoryPool {
    u8_blocks: Buckets<u8>,
    u16_blocks: Buckets<u16>,
    u32_blocks: Buckets<u32>,
    u64_blocks: Buckets<u64>,
    used_blocks: AtomicU32,
    used_memory: AtomicU64,
    total_memory: AtomicU64,
}

impl VoxelMemoryPool {
    pub fn new() -> Self {
        Self::default()
    }

    /// Return an empty vector with enough capacity to initialize without
    /// further allocation. Only account a new block after reservation succeeds.
    fn try_take<T>(&self, buckets: &Buckets<T>, len: usize) -> Result<Vec<T>, TryReserveError> {
        if len == 0 {
            return Ok(Vec::new());
        }
        let (reused, capacity) = if len <= HIGHEST_SUPPORTED_SIZE / size_of::<T>() {
            let i = pool_index_from_size(len * size_of::<T>());
            let block = buckets[i].lock().unwrap_or_else(|e| e.into_inner()).pop();
            (block, (1 << i) / size_of::<T>())
        } else {
            (None, len)
        };
        let block = match reused {
            Some(block) => block,
            None => {
                let mut block = Vec::new();
                block.try_reserve_exact(capacity)?;
                self.total_memory.fetch_add(
                    (block.capacity() * size_of::<T>()) as u64,
                    Ordering::Relaxed,
                );
                block
            }
        };
        self.used_blocks.fetch_add(1, Ordering::Relaxed);
        self.used_memory.fetch_add(
            (block.capacity() * size_of::<T>()) as u64,
            Ordering::Relaxed,
        );
        Ok(block)
    }

    fn put<T>(&self, buckets: &Buckets<T>, mut block: Vec<T>) {
        let bytes = block.capacity() * size_of::<T>();
        if bytes == 0 {
            return;
        }
        self.used_blocks.fetch_sub(1, Ordering::Relaxed);
        self.used_memory.fetch_sub(bytes as u64, Ordering::Relaxed);
        if bytes <= HIGHEST_SUPPORTED_SIZE && bytes.is_power_of_two() {
            let mut bucket = buckets[pool_index_from_size(bytes)]
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            // Drop may be unwinding a failed fallible clone. If growing the
            // free list fails as well, release the allocation to the system.
            if bucket.try_reserve(1).is_ok() {
                block.clear();
                bucket.push(block);
                return;
            }
        }
        self.total_memory.fetch_sub(bytes as u64, Ordering::Relaxed);
    }

    /// Allocate a whole byte block, rounded up to the bucket size. Oversized
    /// requests get their exact length and bypass recycling.
    pub fn allocate(&self, size: usize) -> Vec<u8> {
        let mut block = self
            .try_take(&self.u8_blocks, size)
            .unwrap_or_else(|err| panic!("byte block allocation failed: {err}"));
        block.resize(block.capacity(), 0);
        block
    }

    /// Return a block from this pool's [`Self::allocate`] without changing its capacity.
    pub fn recycle(&self, block: Vec<u8>) {
        self.put(&self.u8_blocks, block);
    }

    fn filled<T: Copy>(&self, buckets: &Buckets<T>, len: usize, value: T) -> Vec<T> {
        let mut block = self
            .try_take(buckets, len)
            .unwrap_or_else(|err| panic!("channel allocation failed: {err}"));
        block.resize(len, value);
        block
    }

    pub(super) fn allocate_channel(
        &self,
        depth: ChannelDepth,
        len: usize,
        value: u64,
    ) -> ChannelData {
        match depth {
            ChannelDepth::Bit8 => ChannelData::U8(self.filled(&self.u8_blocks, len, value as u8)),
            ChannelDepth::Bit16 => {
                ChannelData::U16(self.filled(&self.u16_blocks, len, value as u16))
            }
            ChannelDepth::Bit32 => {
                ChannelData::U32(self.filled(&self.u32_blocks, len, value as u32))
            }
            ChannelDepth::Bit64 => ChannelData::U64(self.filled(&self.u64_blocks, len, value)),
        }
    }

    pub(super) fn try_clone_channel(
        &self,
        source: &ChannelData,
    ) -> Result<ChannelData, TryReserveError> {
        fn copy<T: Copy>(
            pool: &VoxelMemoryPool,
            buckets: &Buckets<T>,
            values: &[T],
        ) -> Result<Vec<T>, TryReserveError> {
            let mut block = pool.try_take(buckets, values.len())?;
            block.extend_from_slice(values);
            Ok(block)
        }
        Ok(match source {
            ChannelData::U8(v) => ChannelData::U8(copy(self, &self.u8_blocks, v)?),
            ChannelData::U16(v) => ChannelData::U16(copy(self, &self.u16_blocks, v)?),
            ChannelData::U32(v) => ChannelData::U32(copy(self, &self.u32_blocks, v)?),
            ChannelData::U64(v) => ChannelData::U64(copy(self, &self.u64_blocks, v)?),
        })
    }

    pub(super) fn recycle_channel(&self, data: ChannelData) {
        match data {
            ChannelData::U8(v) => self.put(&self.u8_blocks, v),
            ChannelData::U16(v) => self.put(&self.u16_blocks, v),
            ChannelData::U32(v) => self.put(&self.u32_blocks, v),
            ChannelData::U64(v) => self.put(&self.u64_blocks, v),
        }
    }

    /// Release idle blocks. Outstanding blocks remain accounted until returned.
    pub fn clear_unused_blocks(&self) {
        fn clear<T>(pool: &VoxelMemoryPool, buckets: &Buckets<T>) {
            for (i, bucket) in buckets.iter().enumerate() {
                let mut blocks = bucket.lock().unwrap_or_else(|e| e.into_inner());
                pool.total_memory
                    .fetch_sub((blocks.len() as u64) << i, Ordering::Relaxed);
                blocks.clear();
            }
        }
        clear(self, &self.u8_blocks);
        clear(self, &self.u16_blocks);
        clear(self, &self.u32_blocks);
        clear(self, &self.u64_blocks);
    }

    /// Clear the pool at shutdown. Safe even if buffers still hold live blocks.
    pub fn clear(&self) {
        self.clear_unused_blocks();
    }

    /// Live (allocated, not recycled) block count. Matches `debug_get_used_blocks`.
    #[inline]
    pub fn used_blocks(&self) -> u32 {
        self.used_blocks.load(Ordering::Relaxed)
    }

    /// Bytes currently handed out. Matches `debug_get_used_memory`.
    #[inline]
    pub fn used_memory(&self) -> u64 {
        self.used_memory.load(Ordering::Relaxed)
    }

    /// Total bytes managed (used + idle). Matches `debug_get_total_memory`.
    #[inline]
    pub fn total_memory(&self) -> u64 {
        self.total_memory.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_index_from_size_boundaries() {
        assert_eq!(pool_index_from_size(1), 0);
        assert_eq!(pool_index_from_size(2), 1);
        assert_eq!(pool_index_from_size(3), 2); // next pot of 3 is 4 = 2^2
        assert_eq!(pool_index_from_size(4), 2);
        assert_eq!(pool_index_from_size(5), 3); // next pot of 5 is 8
        assert_eq!(pool_index_from_size(1024), 10);
        assert_eq!(
            pool_index_from_size(HIGHEST_SUPPORTED_SIZE),
            MAX_POT_EXPONENT
        );
    }

    #[test]
    fn allocate_returns_at_least_size() {
        let pool = VoxelMemoryPool::new();
        for &size in &[1usize, 3, 7, 100, 1024, 100_000] {
            let b = pool.allocate(size);
            assert!(b.len() >= size, "len {} < requested {size}", b.len());
        }
    }

    #[test]
    fn allocate_zero_is_empty() {
        let pool = VoxelMemoryPool::new();
        assert!(pool.allocate(0).is_empty());
        assert_eq!(pool.used_blocks(), 0);
    }

    #[test]
    fn recycle_then_allocate_reuses() {
        let pool = VoxelMemoryPool::new();
        let b = pool.allocate(100);
        assert_eq!(pool.used_blocks(), 1);
        pool.recycle(b);
        assert_eq!(pool.used_blocks(), 0);
        // Re-allocating the same size should reuse the recycled block, not grow
        // total_memory (which only increases on fresh allocations).
        let total_before = pool.total_memory();
        let b2 = pool.allocate(100);
        let total_after = pool.total_memory();
        assert_eq!(
            total_after, total_before,
            "reuse should not increase total_memory"
        );
        assert_eq!(pool.used_blocks(), 1);
        pool.recycle(b2);
    }

    #[test]
    fn oversized_bypasses_pool() {
        let pool = VoxelMemoryPool::new();
        let huge = HIGHEST_SUPPORTED_SIZE * 2;
        let b = pool.allocate(huge);
        assert_eq!(b.len(), huge);
        assert_eq!(pool.used_memory(), huge as u64);
        // Recycling an oversized block just frees it (no bucket holds it).
        pool.recycle(b);
        assert_eq!(pool.used_blocks(), 0);
        assert_eq!(pool.used_memory(), 0);
    }

    #[test]
    fn clear_unused_drops_idle_blocks() {
        let pool = VoxelMemoryPool::new();
        let b1 = pool.allocate(64);
        let b2 = pool.allocate(64);
        pool.recycle(b1);
        pool.recycle(b2);
        // Two blocks idle in the bucket.
        assert!(pool.total_memory() > 0);
        pool.clear_unused_blocks();
        // After clearing, total_memory reflects only live blocks (none here).
        assert_eq!(pool.used_blocks(), 0);
    }

    #[test]
    fn byte_api_shares_u8_capacity_without_exposing_old_values() {
        let pool = VoxelMemoryPool::new();
        let data = pool.allocate_channel(ChannelDepth::Bit8, 5, 23);
        let ptr = data.as_bytes().as_ptr();
        pool.recycle_channel(data);
        let mut block = pool.allocate(7);
        assert_eq!(block.as_ptr(), ptr);
        assert_eq!(block, [0; 8]);
        block.clear();
        pool.recycle(block);
        let data = pool.allocate_channel(ChannelDepth::Bit8, 6, 55);
        assert_eq!(data.as_bytes(), [55; 6]);
        assert_eq!(pool.used_memory(), 8);
        assert_eq!(pool.total_memory(), 8);
        pool.recycle_channel(data);
        assert_eq!(pool.used_memory(), 0);
    }

    #[test]
    fn typed_limit_and_reservation_failure_preserve_counters() {
        let pool = VoxelMemoryPool::new();
        let n = HIGHEST_SUPPORTED_SIZE / size_of::<u64>();
        let max = pool.allocate_channel(ChannelDepth::Bit64, n, 5);
        let oversized = pool.allocate_channel(ChannelDepth::Bit64, n + 1, 6);
        assert_eq!(oversized.len(), n + 1);
        assert_eq!(pool.used_memory(), (2 * HIGHEST_SUPPORTED_SIZE + 8) as u64);
        pool.recycle_channel(oversized);
        assert!(pool.try_take(&pool.u64_blocks, usize::MAX).is_err());
        assert_eq!(pool.used_blocks(), 1);
        assert_eq!(pool.used_memory(), HIGHEST_SUPPORTED_SIZE as u64);
        assert_eq!(pool.total_memory(), HIGHEST_SUPPORTED_SIZE as u64);
        pool.recycle_channel(max);
        assert_eq!(pool.used_blocks(), 0);
        assert_eq!(pool.total_memory(), HIGHEST_SUPPORTED_SIZE as u64);
        pool.clear();
        assert_eq!(pool.total_memory(), 0);
    }

    #[test]
    fn used_memory_tracks_live_only() {
        let pool = VoxelMemoryPool::new();
        // Memory is accounted by occupied capacity (the bucket size), which is
        // the next power of two >= the request. Use an exact power of two so
        // len == request == accounted.
        let b = pool.allocate(1024);
        assert_eq!(pool.used_memory(), 1024);
        pool.recycle(b);
        assert_eq!(pool.used_memory(), 0);
    }
}
