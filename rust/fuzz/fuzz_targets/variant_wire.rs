#![no_main]

use libfuzzer_sys::fuzz_target;
use voxel_core::io::serialization::{Endianness, MemoryReader};
use voxel_core::streams::variant_wire::{decode_variant, encode_variant};

// What a value is written as reads back and is written as the same bytes.
// Bytes are compared and not values, for a number in them may be NaN.
fuzz_target!(|data: &[u8]| {
    let mut reader = MemoryReader::new(data, Endianness::LittleEndian);
    let Ok(value) = decode_variant(&mut reader, 16) else {
        return;
    };
    let mut written = Vec::new();
    encode_variant(&value, &mut written);
    let mut reader = MemoryReader::new(&written, Endianness::LittleEndian);
    let again = decode_variant(&mut reader, 16).expect("a written value reads back");
    let mut rewritten = Vec::new();
    encode_variant(&again, &mut rewritten);
    assert_eq!(written, rewritten);
});
