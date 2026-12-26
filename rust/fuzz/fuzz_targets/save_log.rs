#![no_main]

use libfuzzer_sys::fuzz_target;
use voxel_core::streams::staged_stream::SaveLogIndex;

// Every block an index names lies inside the log, and a log cut to the end of
// the index gives the same index again.
fuzz_target!(|data: &[u8]| {
    let read = |data: &[u8], limit| SaveLogIndex::read(data, data.len() as u64, limit);
    let Some(index) = read(data, u64::MAX).expect("a slice reads to its end") else {
        return;
    };
    let end = usize::try_from(index.end).unwrap();
    for place in index.blocks.values() {
        assert!(place.offset + u64::from(place.bytes) < index.end);
    }
    assert!(index.blocks.len() as u64 <= index.records);
    let cut = read(&data[..end], index.records).unwrap();
    assert_eq!(cut.as_ref(), Some(&index));
    let shorter = read(&data[..end], index.records.saturating_sub(1)).unwrap().unwrap();
    assert!(shorter.end <= index.end);
});
