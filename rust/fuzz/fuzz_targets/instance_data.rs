#![no_main]

use libfuzzer_sys::fuzz_target;
use voxel_core::streams::instance_data::{deserialize, serialize, InstanceBlockData};

fuzz_target!(|data: &[u8]| {
    let mut block = InstanceBlockData::default();
    if deserialize(&mut block, data).is_ok() {
        let mut encoded = Vec::new();
        if serialize(&block, &mut encoded) {
            let mut reread = InstanceBlockData::default();
            assert!(deserialize(&mut reread, &encoded).is_ok());
            assert_eq!(block.layers.len(), reread.layers.len());
        }
    }
});
