//! A fuzzer can miss a regression if every input starts returning early.
//! The checked-in seeds must reach what their target checks.
use std::path::Path;
use voxel_core::generators::fast_noise2::Tree;
use voxel_core::math::Vector3i;
use voxel_core::storage::VoxelBuffer;
use voxel_core::streams::block_serializer;
use voxel_core_fuzz::region::check_region_file;
use voxel_core_fuzz::region::Progress as Region;
use voxel_core_fuzz::structured::{block_from_input, check_round_trip, RoundTrip};
use voxel_core_fuzz::vox::check_vox;
use voxel_core_fuzz::vox::Progress as Vox;

fn seeds(target: &str) -> Vec<(String, Vec<u8>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("seed_corpus")
        .join(target);
    let mut seeds: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            (name, std::fs::read(entry.path()).unwrap())
        })
        .collect();
    seeds.sort();
    assert!(seeds.len() >= 16, "{target} has {} seeds", seeds.len());
    seeds
}

#[test]
fn every_target_has_sixteen_seeds() {
    // The other three are read by the tests below.
    for target in ["fastnoise2_tree", "destruction_archive"] {
        seeds(target);
    }
    for (name, bytes) in seeds("fastnoise2_tree") {
        let text = std::str::from_utf8(&bytes).unwrap();
        Tree::decode(text).unwrap_or_else(|error| panic!("{name} does not decode: {error}"));
    }
}

#[test]
fn models_are_written_and_the_file_parsed_again() {
    for (name, bytes) in seeds("vox_parser") {
        // The one seed the parser refuses: its only root node has id -1,
        // which upstream reads as no root.
        let expected = match name.as_str() {
            "root_minus_one.vox" => Vox::Rejected,
            _ => Vox::Written,
        };
        assert_eq!(check_vox(&bytes), expected, "{name}");
    }
}

#[test]
fn blocks_are_written_and_read_back() {
    for (name, bytes) in seeds("block_serializer") {
        let block = block_from_input(&bytes).unwrap_or_else(|| panic!("{name} describes no block"));
        // The one with an empty axis is the block the serializer refuses.
        let expected = match name.as_str() {
            "block_empty_axis.bin" => RoundTrip::Refused,
            _ => RoundTrip::Complete,
        };
        let round_trip = std::panic::catch_unwind(|| check_round_trip(&block))
            .unwrap_or_else(|_| panic!("{name}"));
        assert_eq!(round_trip, expected, "{name}");
        // What follows the control bytes is a payload a stream can load.
        let mut decoded = VoxelBuffer::with_size(Vector3i::zero());
        block_serializer::decompress_and_deserialize(&bytes[8..], &mut decoded)
            .unwrap_or_else(|error| panic!("{name} does not decode: {error}"));
    }
}

#[test]
fn regions_are_stored_read_and_damaged() {
    let mut reopened = 0;
    for (name, bytes) in seeds("region_file") {
        let mut decoded = VoxelBuffer::with_size(Vector3i::zero());
        block_serializer::decompress_and_deserialize(&bytes[8..], &mut decoded)
            .unwrap_or_else(|error| panic!("{name} does not decode: {error}"));
        // The payload of that one goes outside the region, which refuses it.
        let progress = check_region_file(&bytes);
        if name == "region_v3_outside.bin" {
            assert_eq!(progress, Region::NoRegion, "{name}");
            continue;
        }
        assert!(progress >= Region::Read, "{name} stopped at {progress:?}");
        reopened += usize::from(progress == Region::Reopened);
    }
    // A bit flipped must reach the reader more often than it bars the file.
    assert!(reopened >= 8, "{reopened} seeds reached their damaged file");
}
