//! libFuzzer target: a region file on disk (audit §9.6 «Инфраструктура»).
//!
//! The body of the input is a block payload. It goes through
//! [`voxel_core::streams::block_serializer::decompress_and_deserialize`] as
//! `RegionFile::load_block` does once it has read a sector, and it is stored
//! as the payload of a block in a region file under the temp directory,
//! which is read back, has a bit flipped, and is opened and read again: the
//! header, the lookup table, the sector layout and the block sums are all
//! the file's own. Nothing may panic on arbitrary input; a damaged file is
//! expected to answer `Err(RegionError)`.
//!
//! Run: `cargo +nightly fuzz run region_file`

#![no_main]

use libfuzzer_sys::fuzz_target;
use voxel_core_fuzz::region::check_region_file;

fuzz_target!(|data: &[u8]| {
    let _ = check_region_file(data);
});
