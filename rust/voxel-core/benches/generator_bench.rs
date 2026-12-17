//! Generator benchmarks: how fast the generators that are no graph fill
//! blocks, on one thread.
//!
//! Sibling benchmarks (deliberately split, keep in sync):
//! - `graph_bench` — the graph generator alone.
//! - `block_task_bench` — gather + mesh, with a generator that costs little.
//! - this bench — [`VoxelGenerator::generate_block`] on the simple `Noise` and
//!   on the fjord of the demo.
//!
//! Two groups:
//! - `generators` — one thread filling a block of 16³ voxels.
//! - `generators/parts` — the noise of a block apart, by the crate's API on
//!   the positions the generator samples: the share of the noise in a block is
//!   this over the block.

use criterion::{criterion_group, criterion_main, Criterion, Throughput};
use fastnoise_lite::FastNoiseLite;
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::fjord::Fjord;
use voxel_core::generators::simple::{Noise, NoiseConfig};
use voxel_core::math::Vector3i;
use voxel_core::storage::{ChannelDepth, ChannelId, VoxelBuffer, VoxelFormat};

/// The side of the blocks: the size a terrain gives its data blocks.
const SIZE: i32 = 16;

/// The seed the fjord resource of the demo starts with, and the one the tests
/// of `fjord.rs` take.
const FJORD_SEED: i32 = 731;

/// A block of `SIZE` with the SDF a terrain gives its data blocks.
fn block() -> VoxelBuffer {
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(SIZE));
    let mut format = VoxelFormat::new();
    format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit16;
    format.configure_buffer(&mut buffer);
    buffer
}

/// Fills the block at `origin` on `generator`. Returns a voxel of it, so that
/// the work is not left out, and whether the generator sampled the block: one
/// it fills without a sample is air or matter as a whole, and the result says
/// so.
fn fill_block(generator: &dyn VoxelGenerator, origin: Vector3i) -> (u64, bool) {
    let mut buffer = block();
    let channel = ChannelId::Sdf.index();
    let result = generator.generate_block(VoxelQueryData {
        buffer: &mut buffer,
        origin_in_voxels: origin,
        lod: 0,
    });
    (buffer.get_voxel(0, 0, 0, channel), !result.max_lod_hint)
}

fn bench_generators(c: &mut Criterion) {
    // The simple noise with the library's defaults, which the C++ generator
    // starts from too: 3D OpenSimplex2, and a slab that starts at -100 and is
    // 200 metres high.
    let mut noise = Noise::default();
    noise.set_noise_config(&NoiseConfig {
        frequency: Some(0.01),
        ..NoiseConfig::default()
    });
    // The fjord of the demo, at the origin its starting cove is around.
    let fjord = Fjord::new(FJORD_SEED);
    let generators: [(&str, Vector3i, &dyn VoxelGenerator); 2] = [
        ("simple_noise_16", Vector3i::new(1000, -8, 1000), &noise),
        ("fjord_16", Vector3i::new(0, -8, 0), &fjord),
    ];

    let mut group = c.benchmark_group("generators");
    group.throughput(Throughput::Elements(1));
    for (name, origin, generator) in generators {
        // The setup has to sample: a block filled without a sample would time
        // nothing.
        let (voxel, sampled) = fill_block(generator, origin);
        assert!(
            sampled,
            "{name}: the block is filled without a sample, nothing is timed"
        );
        assert_ne!(
            voxel,
            fill_block(generator, origin + Vector3i::new(SIZE, 0, 0)).0,
            "{name}: two blocks give the same voxel: nothing is sampled"
        );
        group.bench_function(name, |b| {
            b.iter(|| std::hint::black_box(fill_block(generator, origin).0));
        });
    }
    group.finish();
}

/// The nine calls a column of the fjord makes, on the positions and scales it
/// gives them (`Fjord::height` and `Fjord::column` in `fjord.rs`; keep in sync
/// with them): a call that takes the value of another gets it as the
/// generator computes it.
fn fjord_noises(noise: &FastNoiseLite, x: f32, z: f32) -> [f32; 9] {
    let sample = |x: f32, z: f32, scale: f32| noise.get_noise_2d(x / scale, z / scale);
    let hills = sample(x, z, 83.0);
    let rock = sample(x + 154.0, z, 32.0);
    let grit = sample(x, z + 64.0, 12.0);
    let swell = sample(x - 64.0, z, 106.0);
    let u = x + 7.0 * hills + 2.0 * rock;
    let v = z + 8.0 * swell + 1.5 * grit;
    [
        hills,
        rock,
        grit,
        swell,
        sample(u, v, 330.0),
        sample(u - 235.0, v, 157.0),
        sample(x + 310.0, z, 125.0),
        sample(x, z - 120.0, 98.0),
        sample(x, z, 52.0),
    ]
}

/// The noise of a block apart: what the share of the noise in a block is read
/// against.
fn bench_parts(c: &mut Criterion) {
    // The sampler of the fjord, as `Fjord::new` builds it (keep in sync).
    let mut noise = FastNoiseLite::with_seed(FJORD_SEED);
    noise.set_frequency(Some(1.0));
    let side = SIZE as usize;
    // One row of nine values per column of the block of `generators/fjord_16`.
    let mut values = vec![[0.0; 9]; side * side];

    let mut group = c.benchmark_group("generators/parts");
    group.throughput(Throughput::Elements(
        u64::try_from(side * side * 9).expect("a block's calls"),
    ));
    group.bench_function("fjord_noise_16", |b| {
        b.iter(|| {
            for (z, row) in values.chunks_mut(side).enumerate() {
                for (x, value) in row.iter_mut().enumerate() {
                    *value = fjord_noises(&noise, x as f32, z as f32);
                }
            }
            std::hint::black_box(&values);
        });
    });
    group.finish();
}

criterion_group!(benches, bench_generators, bench_parts);
criterion_main!(benches);
