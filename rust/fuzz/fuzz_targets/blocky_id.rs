#![no_main]

use libfuzzer_sys::fuzz_target;
use voxel_core::meshers::blocky::types::VoxelId;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = VoxelId::parse(text);
    }
});
