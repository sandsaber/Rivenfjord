//! libFuzzer target: voxel block serializer (audit §9.6 «Инфраструктура»).
//!
//! The input is read two ways. Its body goes through
//! [`voxel_core::streams::block_serializer::decompress_and_deserialize`], the
//! realistic on-disk entry point (LZ4 envelope → block format); a malformed
//! payload is expected to return `Err`. Its start describes a block, which
//! [`voxel_core::streams::block_serializer::serialize`] writes and the
//! deserializer reads back: what the serializer wrote must come back with the
//! same voxels and metadata. Nothing may panic on arbitrary input.
//!
//! Run: `cargo +nightly fuzz run block_serializer`

#![no_main]

use libfuzzer_sys::fuzz_target;
use voxel_core::math::Vector3i;
use voxel_core::storage::VoxelBuffer;
use voxel_core::streams::block_serializer;
use voxel_core_fuzz::structured::{block_from_input, check_round_trip, CONTROL_SIZE};

fuzz_target!(|data: &[u8]| {
    // The decoder, on the payload of the input as a stream hands it to a load.
    // A throwaway buffer; the deserializer re-creates it to match the
    // payload's declared size and depths.
    let payload = data.get(CONTROL_SIZE..).unwrap_or(data);
    let mut buffer = VoxelBuffer::with_size(Vector3i::zero());
    let _ = block_serializer::decompress_and_deserialize(payload, &mut buffer);
    // The block the input describes, written and read back.
    if let Some(block) = block_from_input(data) {
        let _ = check_round_trip(&block);
    }
});
