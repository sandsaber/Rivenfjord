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
//! - `generators` — one thread filling a block of 16³ voxels. The fjord has
//!   six ids in the one binary: one for each way it has of writing a block
//!   (`FillArm`, lent to this bench by the `fjord-fill-arms` feature, which
//!   the crate's dev-dependency on itself turns on), at each of two depths:
//!   the core's default for the SDF (`DEFAULT_SDF_CHANNEL_DEPTH` in
//!   `voxel-core/src/storage/voxel_buffer.rs`), 16 bits, and the demo's, 32
//!   bits. Not the only two a terrain's SDF can have: the channel takes 8,
//!   16 or 32 bits (`VoxelFormat::supported_depths`), and a terrain given a
//!   format starts from what it says. The demo gives none, and a terrain
//!   given none starts from 32 bits (`resolve_core_format` in
//!   `voxel-gdext/src/terrain.rs`). `fjord_16` the closure the buffer calls
//!   a voxel, with which the engine filled before; `fjord_16_scalar` the
//!   columns of a row taken before the row is written, a voxel at a time
//!   through the typed slice; `fjord_16_lanes` the same with the SDF of four
//!   voxels on four lanes, with which the engine fills. The three are in 16
//!   bits; `fjord_16_b32`, `fjord_16_b32_scalar` and `fjord_16_b32_lanes` are
//!   the same three in 32 bits: the same generator, block and origin, and
//!   only the depth of the buffer another. At either depth the three give the
//!   same block, which the setup holds them to before it times any of them,
//!   and the arm is what it was when the bench is over.
//! - `generators/parts` — the noise of a block apart, by the crate's API on
//!   the positions the generator samples: the share of the noise in a block is
//!   this over the block.

use criterion::{
    criterion_group, criterion_main, measurement::WallTime, BenchmarkGroup, Criterion, Throughput,
};
use fastnoise_lite::FastNoiseLite;
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::fjord::{set_fill_arm, FillArm, Fjord};
use voxel_core::generators::simple::{Noise, NoiseConfig};
use voxel_core::math::Vector3i;
use voxel_core::storage::{ChannelDepth, ChannelId, VoxelBuffer, VoxelFormat};

/// The side of the blocks: the size a terrain gives its data blocks.
const SIZE: i32 = 16;

/// The seed the fjord resource of the demo starts with, and the one the tests
/// of `fjord.rs` take.
const FJORD_SEED: i32 = 731;

/// A block of `SIZE` with the SDF a terrain gives its data blocks, at `depth`.
fn block(depth: ChannelDepth) -> VoxelBuffer {
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(SIZE));
    let mut format = VoxelFormat::new();
    format.depths[ChannelId::Sdf.index()] = depth;
    format.configure_buffer(&mut buffer);
    buffer
}

/// Fills the block at `origin` on `generator`, its SDF at `depth`. Returns a
/// voxel of it, so that the work is not left out, and whether the generator
/// sampled the block: one it fills without a sample is air or matter as a
/// whole, and the result says so.
fn fill_block(
    generator: &dyn VoxelGenerator,
    origin: Vector3i,
    depth: ChannelDepth,
) -> (u64, bool) {
    let mut buffer = block(depth);
    let channel = ChannelId::Sdf.index();
    let result = generator.generate_block(VoxelQueryData {
        buffer: &mut buffer,
        origin_in_voxels: origin,
        lod: 0,
    });
    (buffer.get_voxel(0, 0, 0, channel), !result.max_lod_hint)
}

/// The SDF channel, at `depth`, of the block the fjord fills at `origin` on
/// `arm`, as the bytes the buffer holds: what the arms are held equal by.
fn sdf_channel(fjord: &Fjord, origin: Vector3i, arm: FillArm, depth: ChannelDepth) -> Vec<u8> {
    set_fill_arm(arm);
    let mut buffer = block(depth);
    fjord.generate_block(VoxelQueryData {
        buffer: &mut buffer,
        origin_in_voxels: origin,
        lod: 0,
    });
    buffer
        .channel_bytes_in_full(ChannelId::Sdf.index())
        .into_owned()
}

/// Times `generator` filling the block at `origin`, its SDF at `depth`, under
/// `name`. The setup makes sure the block is sampled; the body fills it and
/// returns a voxel of it, so that the work is not left out.
fn bench_fill(
    group: &mut BenchmarkGroup<'_, WallTime>,
    name: &str,
    generator: &dyn VoxelGenerator,
    origin: Vector3i,
    depth: ChannelDepth,
) {
    // A block filled without a sample would time nothing.
    let (voxel, sampled) = fill_block(generator, origin, depth);
    assert!(
        sampled,
        "{name}: the block is filled without a sample, nothing is timed"
    );
    assert_ne!(
        voxel,
        fill_block(generator, origin + Vector3i::new(SIZE, 0, 0), depth).0,
        "{name}: two blocks give the same voxel: nothing is sampled"
    );
    group.bench_function(name, |b| {
        b.iter(|| std::hint::black_box(fill_block(generator, origin, depth).0));
    });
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
    // The fjord of the demo, at the origin its starting cove is around, on
    // each of its three arms. The lanes are the engine's; the closure and the
    // scalar column pass are there for the benchmarks, to time the lanes
    // against. Each arm is at two depths, with the same generator, block and
    // origin and only the depth of the buffer another: the core's default for
    // the SDF, 16 bits (`DEFAULT_SDF_CHANNEL_DEPTH` in
    // `voxel-core/src/storage/voxel_buffer.rs`), with which the bench began,
    // and the demo's, 32 bits, what a terrain starts from when it is given no
    // format (`resolve_core_format` in `voxel-gdext/src/terrain.rs`), as the
    // demo's is.
    let fjord = Fjord::new(FJORD_SEED);
    let fjord_origin = Vector3i::new(0, -8, 0);
    let arms: [(&str, FillArm, ChannelDepth); 6] = [
        ("fjord_16", FillArm::Closure, ChannelDepth::Bit16),
        ("fjord_16_scalar", FillArm::Scalar, ChannelDepth::Bit16),
        ("fjord_16_lanes", FillArm::Lanes, ChannelDepth::Bit16),
        ("fjord_16_b32", FillArm::Closure, ChannelDepth::Bit32),
        ("fjord_16_b32_scalar", FillArm::Scalar, ChannelDepth::Bit32),
        ("fjord_16_b32_lanes", FillArm::Lanes, ChannelDepth::Bit32),
    ];
    // What the arm was before this bench set one. Taken before anything sets
    // one: the check below leaves the last arm of the array set, so taking it
    // after would hand that arm back as what to return to.
    let previous = set_fill_arm(FillArm::Closure);
    // The arms fill the same block, or their times compare nothing: at each
    // depth, the block the closure fills in it.
    for depth in [ChannelDepth::Bit16, ChannelDepth::Bit32] {
        let closure = sdf_channel(&fjord, fjord_origin, FillArm::Closure, depth);
        for (_, arm, at) in arms {
            if at == depth {
                assert_eq!(
                    sdf_channel(&fjord, fjord_origin, arm, depth),
                    closure,
                    "{arm:?} at {depth:?}: not the block the closure fills"
                );
            }
        }
    }

    let mut group = c.benchmark_group("generators");
    group.throughput(Throughput::Elements(1));
    bench_fill(
        &mut group,
        "simple_noise_16",
        &noise,
        Vector3i::new(1000, -8, 1000),
        ChannelDepth::Bit16,
    );
    for (name, arm, depth) in arms {
        set_fill_arm(arm);
        bench_fill(&mut group, name, &fjord, fjord_origin, depth);
    }
    // The arm a later bench finds is the one the engine fills with, not the
    // last one timed here.
    set_fill_arm(previous);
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
