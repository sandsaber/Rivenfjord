#![no_main]

use libfuzzer_sys::fuzz_target;
use voxel_core::terrain::replication::BlockSnapshot;

fuzz_target!(|data: &[u8]| {
    if let Some(snapshot) = BlockSnapshot::decode(data) {
        let mut frame = Vec::new();
        snapshot.encode(&mut frame);
        assert_eq!(frame, data);
    }
});
