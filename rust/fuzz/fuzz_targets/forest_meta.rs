#![no_main]

use libfuzzer_sys::fuzz_target;
use voxel_core::streams::region::RegionForestMeta;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        if let Ok(meta) = RegionForestMeta::from_json(text) {
            assert_eq!(RegionForestMeta::from_json(&meta.to_json()).unwrap(), meta);
        }
    }
});
