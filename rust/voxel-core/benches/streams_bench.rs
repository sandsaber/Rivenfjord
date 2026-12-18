//! Stream benchmarks: a block and a region saved and loaded through the
//! region files, in LZ4, on the blocks the fjord of the demo fills.
//!
//! Sibling benchmark (deliberately split, keep in sync): `generator_bench`,
//! which fills the blocks this bench saves.
//!
//! Three groups, one per scenario:
//! - `streams/region_block` — one 16³ block of SDF16 through [`RegionFile`]:
//!   `save_block_lz4` writes it over the copy its slot already holds, as an
//!   edited block is saved again, and `load_block_lz4` reads it.
//! - `streams/region_4` — a region of 4³ blocks through
//!   [`RegionFilesStream`], the stream of a terrain: `save_all_lz4` writes its
//!   64 blocks into a region file that holds none of them, and `load_all_lz4`
//!   reads them. The bench checks that the stream made the one file.
//! - `streams/block_codec` — the serializer and LZ4 alone, in memory, on the
//!   block of the first group: the share of the codec in what the two groups
//!   before time.
//!
//! The files go under a directory of the system's temporary ones, removed
//! when the bench ends. On a memory-backed one, the two first groups time the
//! codec and the format of the region, and no disk.
//!
//! Run: `cargo bench -p voxel-core --bench streams_bench`

use criterion::{BatchSize, Criterion, Throughput};
use std::path::{Path, PathBuf};
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::fjord::Fjord;
use voxel_core::math::Vector3i;
use voxel_core::storage::{ChannelId, VoxelBuffer, VoxelFormat};
use voxel_core::streams::block_serializer::{decompress_and_deserialize, serialize_and_compress};
use voxel_core::streams::compressed_data::Compression;
use voxel_core::streams::region::{RegionFile, RegionFilesStream, RegionFormat, FILE_EXTENSION};
use voxel_core::streams::voxel_stream::{LoadResult, VoxelLoadQuery, VoxelSaveQuery, VoxelStream};

/// The side of a block: the size a terrain gives its data blocks.
const SIZE: i32 = 16;

/// The voxels of a block, the throughput unit of a block.
const SIZE_VOXELS: u64 = 4096;

/// The seed the fjord resource of the demo starts with, and the one the tests
/// of `fjord.rs` take.
const FJORD_SEED: i32 = 731;

/// The block the first and the last group take, in blocks: at the coast under
/// the western ridge, where the ground and the caves in it are.
const BLOCK: Vector3i = Vector3i::new(-8, 0, -2);

/// The blocks of a region of 4³, and the sector size a terrain's stream takes.
const REGION: i32 = 4;
const SECTOR_SIZE: u32 = 512;

/// The first of the 64 blocks of the second group, in blocks: a multiple of
/// the region's size on every axis. The stream puts a block in the region its
/// position divided by that size names, so only such a first block keeps the
/// whole 4³ in one region file.
const REGION_BLOCK: Vector3i = Vector3i::new(-8, 0, -4);

/// A directory under the temporary ones of the system, removed when dropped.
struct ScratchDir(PathBuf);

impl ScratchDir {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("voxel-core-streams-bench-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("the directory of the bench");
        Self(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A directory made empty for a stream, and the stream over it.
fn fresh_stream(directory: &Path) -> RegionFilesStream {
    let _ = std::fs::remove_dir_all(directory);
    std::fs::create_dir_all(directory).expect("the directory of a region");
    RegionFilesStream::with_settings(directory.to_path_buf(), REGION, SECTOR_SIZE)
}

/// A block of `SIZE` in the depths a terrain gives its data blocks (the SDF
/// in 16 bits), which the fjord fills at level 0 at `position`.
fn fjord_block(fjord: &Fjord, position: Vector3i) -> VoxelBuffer {
    let mut block = VoxelBuffer::with_size(Vector3i::splat(SIZE));
    fjord.generate_block(VoxelQueryData {
        buffer: &mut block,
        origin_in_voxels: position * SIZE,
        lod: 0,
    });
    block
}

/// The format of a region of `REGION` blocks across, in the depths of the
/// blocks: what a region a terrain's stream makes holds.
fn region_format() -> RegionFormat {
    RegionFormat {
        region_size: Vector3i::splat(REGION),
        channel_depths: VoxelFormat::new().depths,
        ..RegionFormat::default()
    }
}

/// The 64 positions of one region, in blocks.
fn region_positions() -> impl Iterator<Item = Vector3i> {
    (0..REGION * REGION * REGION).map(|i| {
        REGION_BLOCK + Vector3i::new(i % REGION, (i / REGION) % REGION, i / (REGION * REGION))
    })
}

/// The region files under `directory`.
fn region_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            region_files(&path, files);
        } else if path
            .extension()
            .is_some_and(|extension| extension == FILE_EXTENSION)
        {
            files.push(path);
        }
    }
}

fn bench_region_block(c: &mut Criterion, scratch: &ScratchDir) {
    let block = fjord_block(&Fjord::new(FJORD_SEED), BLOCK);
    assert!(
        !block.is_uniform(ChannelId::Sdf.index()),
        "the block is uniform: a uniform block saves next to nothing"
    );
    let mut region =
        RegionFile::open_with_format(&scratch.join("block.vxr"), true, region_format())
            .expect("the region of the block");
    let save = |region: &mut RegionFile| {
        region
            .save_block(Vector3i::zero(), &block, Compression::Lz4)
            .expect("the block saves");
    };
    save(&mut region);
    let mut loaded = VoxelBuffer::with_size(Vector3i::splat(SIZE));
    region
        .load_block(Vector3i::zero(), &mut loaded)
        .expect("the block loads");
    let sdf = ChannelId::Sdf.index();
    assert_eq!(
        loaded.channel_bytes_in_full(sdf),
        block.channel_bytes_in_full(sdf),
        "the block loads as it saved"
    );

    let mut group = c.benchmark_group("streams/region_block");
    group.throughput(Throughput::Elements(SIZE_VOXELS));
    group.bench_function("save_block_lz4", |b| {
        b.iter(|| save(std::hint::black_box(&mut region)));
    });
    group.bench_function("load_block_lz4", |b| {
        b.iter(|| {
            region
                .load_block(Vector3i::zero(), &mut loaded)
                .expect("the block loads");
            std::hint::black_box(&loaded);
        });
    });
    group.finish();
    region.close().expect("the region of the block closes");
}

fn bench_region_4(c: &mut Criterion, scratch: &ScratchDir) {
    let fjord = Fjord::new(FJORD_SEED);
    let positions: Vec<_> = region_positions().collect();
    let blocks: Vec<_> = positions.iter().map(|&p| fjord_block(&fjord, p)).collect();
    let with_surface = blocks
        .iter()
        .filter(|block| !block.is_uniform(ChannelId::Sdf.index()))
        .count();
    assert!(
        with_surface > 32,
        "{with_surface} of the 64 blocks have a surface: too little is timed"
    );
    let queries: Vec<_> = blocks
        .iter()
        .zip(&positions)
        .map(|(block, position)| VoxelSaveQuery::new(block, *position, 0))
        .collect();
    let save_all = |stream: &RegionFilesStream| {
        let results = stream.save_voxel_blocks(&queries);
        assert!(
            results.iter().all(Result::is_ok),
            "a block of the region does not save: {:?}",
            results.iter().find(|r| r.is_err())
        );
        stream.flush().expect("the region flushes");
    };

    let mut group = c.benchmark_group("streams/region_4");
    // The voxels of the region: the same unit as a block's.
    group.throughput(Throughput::Elements(SIZE_VOXELS * blocks.len() as u64));
    // Every iteration writes the region file where it held none of the blocks
    // yet; the directory is made new outside the timed call, and the stream
    // closes after it.
    let fresh = scratch.join("region-4");
    group.bench_function("save_all_lz4", |b| {
        b.iter_batched(
            || fresh_stream(&fresh),
            |stream| {
                save_all(&stream);
                stream
            },
            BatchSize::PerIteration,
        );
    });

    let saved = scratch.join("region-4-saved");
    let stream = fresh_stream(&saved);
    save_all(&stream);
    // One region: the stream must have made one file for the 64 blocks.
    let mut files = Vec::new();
    region_files(&saved, &mut files);
    assert_eq!(
        files.len(),
        1,
        "the 64 blocks went into {} region files, not one: {:?}",
        files.len(),
        files
    );
    let mut loaded: Vec<_> = positions
        .iter()
        .map(|_| VoxelBuffer::with_size(Vector3i::splat(SIZE)))
        .collect();
    let mut queries: Vec<_> = loaded
        .iter_mut()
        .zip(&positions)
        .map(|(buffer, position)| VoxelLoadQuery::new(buffer, *position, 0))
        .collect();
    assert!(
        stream
            .load_voxel_blocks(&mut queries)
            .iter()
            .all(|result| matches!(result, Ok(LoadResult::Found))),
        "the blocks of the region do not load"
    );
    group.bench_function("load_all_lz4", |b| {
        b.iter(|| {
            let results = stream.load_voxel_blocks(&mut queries);
            assert!(
                results
                    .iter()
                    .all(|result| matches!(result, Ok(LoadResult::Found))),
                "the blocks of the region do not load"
            );
            std::hint::black_box(&results);
        });
    });
    group.finish();
}

fn bench_codec(c: &mut Criterion) {
    let block = fjord_block(&Fjord::new(FJORD_SEED), BLOCK);
    let mut payload = Vec::new();
    serialize_and_compress(&block, &mut payload, Compression::Lz4).expect("the block serializes");
    let mut loaded = VoxelBuffer::with_size(Vector3i::splat(SIZE));
    decompress_and_deserialize(&payload, &mut loaded).expect("the block deserializes");
    assert_eq!(
        loaded.channel_bytes_in_full(ChannelId::Sdf.index()),
        block.channel_bytes_in_full(ChannelId::Sdf.index()),
        "the block loads as it saved"
    );

    let mut group = c.benchmark_group("streams/block_codec");
    group.throughput(Throughput::Elements(SIZE_VOXELS));
    group.bench_function("serialize_compress_lz4", |b| {
        b.iter(|| {
            serialize_and_compress(&block, &mut payload, Compression::Lz4)
                .expect("the block serializes");
            std::hint::black_box(&payload);
        });
    });
    group.bench_function("decompress_deserialize_lz4", |b| {
        b.iter(|| {
            decompress_and_deserialize(&payload, &mut loaded).expect("the block deserializes");
            std::hint::black_box(&loaded);
        });
    });
    group.finish();
}

fn main() {
    let scratch = ScratchDir::new();
    let mut criterion = Criterion::default().configure_from_args();
    bench_region_block(&mut criterion, &scratch);
    bench_region_4(&mut criterion, &scratch);
    bench_codec(&mut criterion);
    criterion.final_summary();
}
