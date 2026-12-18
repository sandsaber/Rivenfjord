//! libFuzzer target: MagicaVoxel `.vox` parser, and the first model of the
//! file written into a buffer (audit §9.6 «Инфраструктура»).
//!
//! Feeds the fuzzer-supplied byte slice into [`voxel_core::format::vox::parse`]
//! and, where it parses, into [`voxel_core::format::vox::write_model`] with a
//! buffer of the default channel depths, then parses the file again. Nothing
//! may panic on arbitrary input; a malformed file is expected to return
//! `Err(VoxError)`.
//!
//! Run: `cargo +nightly fuzz run vox_parser`

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = voxel_core_fuzz::vox::check_vox(data);
});
