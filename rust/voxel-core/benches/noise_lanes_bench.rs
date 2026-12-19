//! The four-lane kernels of the 2D and the 3D OpenSimplex2 noise against the
//! scalar API of the crate they are the kernels of, in one binary, on the
//! coordinates a block gives.
//!
//! Sibling benchmarks (deliberately split, keep in sync):
//! - `generator_bench` — the noise of a block through the generators that
//!   call the crate (`generators/parts`).
//! - this bench — the kernels alone: `open_simplex_2d_4` and `open_simplex_3d_4`
//!   four positions at a time against `FastNoiseLite::get_noise_2d` and
//!   `get_noise_3d` one at a time, on the same positions, with the frequency
//!   multiplied in as each of them takes it.
//!
//! One group, `noise_lanes`, a pair of benchmarks per set of positions, and
//! the pair is to be read as a ratio — the crate's time over the lanes':
//!
//! - `2d_block` — the columns of 16 blocks of 16×16, at whole world
//!   coordinates and the crate's default frequency of 0.01: what a terrain
//!   asks a 2D noise most of the time. The lanes are to be at least 1.5 times
//!   as fast as the crate on this set, and this is the pair to read.
//! - `2d_fjord` — the same columns as the fjord of the demo gives them its
//!   first noise: the coordinate over 83, one call at a frequency of 1.
//! - `2d_random_signs` — the same count of positions with either sign and
//!   every size from a 4096th to 2^19, with no order from one to the next.
//! - `3d_block` — the voxels of one block of 16³, at whole world coordinates
//!   and the same frequency: what a terrain asks a 3D noise most of the time.
//!   The lanes are to be at least 1.5 times as fast as the crate on this set
//!   too.
//! - `3d_block_at_origin` — a block across the origin, at a frequency of 1.
//! - `3d_random_signs` — as `2d_random_signs`, in 3D.
//! - `2d_fbm_block` — the columns of `2d_block` under an FBm of the library's
//!   own three octaves, through the crate's `get_noise_2d` of the lanes.
//! - `3d_fbm_block` — the voxels of `3d_block` under that FBm, and
//!   `3d_fbm_5_block` under five weighted octaves;
//!   `3d_ridged_block` and `3d_pingpong_block` under the other two fractals.
//! - `3d_block_improve_xy`, `3d_block_improve_xz` — the voxels of `3d_block`
//!   under the two other rotations of the 3D coordinates, no fractal.
//!
//! ```sh
//! cargo bench -p voxel-core --bench noise_lanes_bench -- 2d --warm-up-time 1 --measurement-time 3
//! cargo bench -p voxel-core --bench noise_lanes_bench -- 3d --warm-up-time 1 --measurement-time 3
//! ```

use criterion::{black_box, criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType, RotationType3D};
use voxel_core::generators::noise_lanes::{
    get_noise_2d_4, get_noise_3d_4, open_simplex_2d_4, open_simplex_3d_4,
};

/// The side of the blocks: the size a terrain gives its data blocks.
const SIZE: usize = 16;
/// A group of 4×4 blocks of columns: 4096 positions an iteration.
const BLOCKS: usize = 4;
/// The seed of the fjord resource of the demo.
const SEED: i32 = 731;

/// A set of positions to time on: its name, the frequency the crate is given,
/// and the positions.
type Set = (&'static str, f32, Vec<(f32, f32)>);

/// The crate with the settings the lanes are the kernel of.
fn crate_noise(frequency: f32) -> FastNoiseLite {
    let mut noise = FastNoiseLite::with_seed(SEED);
    noise.set_noise_type(Some(NoiseType::OpenSimplex2));
    noise.set_fractal_type(Some(FractalType::None));
    noise.set_rotation_type_3d(Some(RotationType3D::None));
    noise.set_frequency(Some(frequency));
    noise
}

/// The columns of `BLOCKS × BLOCKS` blocks of 16×16 from `origin`, each
/// through `scale`.
fn columns(origin: [i32; 2], scale: f32) -> Vec<(f32, f32)> {
    let side = (BLOCKS * SIZE) as i32;
    (0..side)
        .flat_map(|z| {
            (0..side).map(move |x| {
                (
                    (origin[0] + x) as f32 / scale,
                    (origin[1] + z) as f32 / scale,
                )
            })
        })
        .collect()
}

/// A small generator, seeded: xorshift64, so that a run samples the same
/// positions as the last.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// Positions with either sign and every size from a 4096th to 2^19.
fn random_signs(count: usize) -> Vec<(f32, f32)> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    (0..count)
        .map(|_| (coordinate(&mut rng), coordinate(&mut rng)))
        .collect()
}

/// As `random_signs`, in 3D.
fn random_signs_3d(count: usize) -> Vec<[f32; 3]> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    (0..count)
        .map(|_| {
            [
                coordinate(&mut rng),
                coordinate(&mut rng),
                coordinate(&mut rng),
            ]
        })
        .collect()
}

/// A coordinate of either sign and a power-of-two size from a 4096th to 2^19.
fn coordinate(rng: &mut Rng) -> f32 {
    let bits = rng.next();
    let exponent = ((bits >> 57) % 32) as i32 - 12;
    let sign = if bits & (1 << 62) == 0 { 1.0 } else { -1.0 };
    ((bits >> 33) as i32 - (1 << 30)) as f32 / (1i64 << 30) as f32 * 2f32.powi(exponent) * sign
}

/// The lanes on `positions`, four at a time, the frequency multiplied in:
/// what the kernel costs a sample, apart from how a caller gathers four.
fn lanes(seed: i32, frequency: f32, positions: &[(f32, f32)]) -> [f32; 4] {
    let mut sum = [0.0; 4];
    for positions in positions.chunks_exact(4) {
        let xs = std::array::from_fn(|k| positions[k].0 * frequency);
        let ys = std::array::from_fn(|k| positions[k].1 * frequency);
        let values = open_simplex_2d_4(seed, xs, ys);
        for (slot, value) in sum.iter_mut().zip(values) {
            *slot += value;
        }
    }
    sum
}

fn bench_2d(c: &mut Criterion) {
    let count = BLOCKS * BLOCKS * SIZE * SIZE;
    let sets: [Set; 3] = [
        ("2d_block", 0.01, columns([1000, 1000], 1.0)),
        ("2d_fjord", 1.0, columns([0, 0], 83.0)),
        ("2d_random_signs", 1.0, random_signs(count)),
    ];
    let mut group = c.benchmark_group("noise_lanes");
    group.throughput(Throughput::Elements(
        u64::try_from(count).expect("a block's samples"),
    ));
    for (name, frequency, positions) in &sets {
        let noise = crate_noise(*frequency);
        // The setup has to be the same noise: a pair that sampled two
        // different ones would time two things.
        let crate_first: [f32; 4] =
            std::array::from_fn(|k| noise.get_noise_2d(positions[k].0, positions[k].1));
        let lanes_first = lanes(SEED, *frequency, &positions[..4]);
        for (crate_value, lane_value) in crate_first.iter().zip(lanes_first) {
            assert_eq!(
                crate_value.to_bits(),
                lane_value.to_bits(),
                "{name}: the crate gives {crate_first:?}, the lanes {lanes_first:?}: not the same noise"
            );
        }
        assert_ne!(
            noise.get_noise_2d(positions[0].0, positions[0].1),
            noise.get_noise_2d(positions[1].0, positions[1].1),
            "{name}: two positions give the same value: nothing is sampled"
        );
        let positions = positions.as_slice();
        group.bench_function(BenchmarkId::new("crate_api", *name), |b| {
            b.iter(|| {
                let mut sum = 0.0;
                for &(x, y) in black_box(positions) {
                    sum += black_box(noise.get_noise_2d(x, y));
                }
                black_box(sum)
            });
        });
        group.bench_function(BenchmarkId::new("lanes_4", *name), |b| {
            b.iter(|| black_box(lanes(SEED, *frequency, black_box(positions))));
        });
    }
    group.finish();
}

/// The voxels of one block of 16³ from `origin`.
fn block(origin: [i32; 3]) -> Vec<[f32; 3]> {
    let mut positions = Vec::with_capacity(SIZE * SIZE * SIZE);
    for y in 0..SIZE {
        for z in 0..SIZE {
            for x in 0..SIZE {
                positions.push([
                    (origin[0] + x as i32) as f32,
                    (origin[1] + y as i32) as f32,
                    (origin[2] + z as i32) as f32,
                ]);
            }
        }
    }
    positions
}

/// The lanes on `positions` in 3D, four at a time, the frequency multiplied in.
fn lanes_3d(seed: i32, frequency: f32, positions: &[[f32; 3]]) -> [f32; 4] {
    let mut sum = [0.0; 4];
    for positions in positions.chunks_exact(4) {
        let xs = std::array::from_fn(|k| positions[k][0] * frequency);
        let ys = std::array::from_fn(|k| positions[k][1] * frequency);
        let zs = std::array::from_fn(|k| positions[k][2] * frequency);
        let values = open_simplex_3d_4(seed, xs, ys, zs);
        for (slot, value) in sum.iter_mut().zip(values) {
            *slot += value;
        }
    }
    sum
}

fn bench_3d(c: &mut Criterion) {
    let count = SIZE * SIZE * SIZE;
    let sets: [(&'static str, f32, Vec<[f32; 3]>); 3] = [
        ("3d_block", 0.01, block([1000, 1000, 1000])),
        ("3d_block_at_origin", 1.0, block([-8, -8, -8])),
        ("3d_random_signs", 1.0, random_signs_3d(count)),
    ];
    let mut group = c.benchmark_group("noise_lanes");
    group.throughput(Throughput::Elements(
        u64::try_from(count).expect("a block's samples"),
    ));
    for (name, frequency, positions) in &sets {
        let noise = crate_noise(*frequency);
        // The setup has to be the same noise: a pair that sampled two
        // different ones would time two things.
        let crate_first: [f32; 4] = std::array::from_fn(|k| {
            noise.get_noise_3d(positions[k][0], positions[k][1], positions[k][2])
        });
        let lanes_first = lanes_3d(SEED, *frequency, &positions[..4]);
        for (crate_value, lane_value) in crate_first.iter().zip(lanes_first) {
            assert_eq!(
                crate_value.to_bits(),
                lane_value.to_bits(),
                "{name}: the crate gives {crate_first:?}, the lanes {lanes_first:?}: not the same noise"
            );
        }
        assert_ne!(
            noise.get_noise_3d(positions[0][0], positions[0][1], positions[0][2]),
            noise.get_noise_3d(positions[1][0], positions[1][1], positions[1][2]),
            "{name}: two positions give the same value: nothing is sampled"
        );
        let positions = positions.as_slice();
        group.bench_function(BenchmarkId::new("crate_api", *name), |b| {
            b.iter(|| {
                let mut sum = 0.0;
                for &[x, y, z] in black_box(positions) {
                    sum += black_box(noise.get_noise_3d(x, y, z));
                }
                black_box(sum)
            });
        });
        group.bench_function(BenchmarkId::new("lanes_4", *name), |b| {
            b.iter(|| black_box(lanes_3d(SEED, *frequency, black_box(positions))));
        });
    }
    group.finish();
}

/// A noise of the OpenSimplex2 kind with a fractal or a rotation: at the
/// frequency and the seed the other sets have, and set through the crate's
/// setters.
fn fractal_noise(set: fn(&mut FastNoiseLite)) -> FastNoiseLite {
    let mut noise = crate_noise(0.01);
    set(&mut noise);
    noise
}

/// The library's own FBm: three octaves, nothing weighted.
fn fbm(noise: &mut FastNoiseLite) {
    noise.set_fractal_type(Some(FractalType::FBm));
}

/// The C++ golden's second set of fractal settings, on an FBm: five octaves
/// weighted by each octave's value.
fn fbm_weighted(noise: &mut FastNoiseLite) {
    noise.set_fractal_type(Some(FractalType::FBm));
    noise.set_fractal_octaves(Some(5));
    noise.set_fractal_lacunarity(Some(1.7));
    noise.set_fractal_gain(Some(0.6));
    noise.set_fractal_weighted_strength(Some(0.4));
}

/// The lanes on the columns in 2D through the crate's `get_noise_2d` of the
/// lanes, the frequency the noise's own.
fn lanes_of_2d(noise: &FastNoiseLite, positions: &[(f32, f32)]) -> [f32; 4] {
    let mut sum = [0.0; 4];
    for positions in positions.chunks_exact(4) {
        let [x, y] = [
            std::array::from_fn(|k| positions[k].0),
            std::array::from_fn(|k| positions[k].1),
        ];
        let values = get_noise_2d_4(noise, x, y).expect("a noise of the OpenSimplex2 kind");
        for (slot, value) in sum.iter_mut().zip(values) {
            *slot += value;
        }
    }
    sum
}

/// The lanes on the voxels in 3D through the crate's `get_noise_3d` of the
/// lanes, the frequency the noise's own.
fn lanes_of_3d(noise: &FastNoiseLite, positions: &[[f32; 3]]) -> [f32; 4] {
    let mut sum = [0.0; 4];
    for positions in positions.chunks_exact(4) {
        let [x, y, z] = std::array::from_fn(|axis| std::array::from_fn(|k| positions[k][axis]));
        let values = get_noise_3d_4(noise, x, y, z).expect("a noise of the OpenSimplex2 kind");
        for (slot, value) in sum.iter_mut().zip(values) {
            *slot += value;
        }
    }
    sum
}

/// The setup has to be the same noise: a pair that sampled two different ones
/// would time two things.
fn assert_same_noise(name: &str, crate_first: [f32; 4], lanes_first: [f32; 4]) {
    assert_eq!(
        crate_first.map(f32::to_bits),
        lanes_first.map(f32::to_bits),
        "{name}: the crate gives {crate_first:?}, the lanes {lanes_first:?}: not the same noise"
    );
    assert_ne!(
        crate_first[0].to_bits(),
        crate_first[1].to_bits(),
        "{name}: two positions give the same value: nothing is sampled"
    );
}

fn bench_fractals_and_rotations(c: &mut Criterion) {
    let mut group = c.benchmark_group("noise_lanes");
    group.throughput(Throughput::Elements(
        u64::try_from(BLOCKS * BLOCKS * SIZE * SIZE).expect("a block's samples"),
    ));

    // The columns of `2d_block`, under the FBm of the library.
    let noise = fractal_noise(fbm);
    let positions = columns([1000, 1000], 1.0);
    let crate_first: [f32; 4] =
        std::array::from_fn(|k| noise.get_noise_2d(positions[k].0, positions[k].1));
    assert_same_noise(
        "2d_fbm_block",
        crate_first,
        lanes_of_2d(&noise, &positions[..4]),
    );
    let positions = positions.as_slice();
    group.bench_function(BenchmarkId::new("crate_api", "2d_fbm_block"), |b| {
        b.iter(|| {
            let mut sum = 0.0;
            for &(x, y) in black_box(positions) {
                sum += black_box(noise.get_noise_2d(x, y));
            }
            black_box(sum)
        });
    });
    group.bench_function(BenchmarkId::new("lanes_4", "2d_fbm_block"), |b| {
        b.iter(|| black_box(lanes_of_2d(&noise, black_box(positions))));
    });

    // The voxels of `3d_block`, under each fractal and under the two other
    // rotations of the coordinates.
    let positions = block([1000, 1000, 1000]);
    for (name, noise) in [
        ("3d_fbm_block", fractal_noise(fbm)),
        ("3d_fbm_5_block", fractal_noise(fbm_weighted)),
        (
            "3d_ridged_block",
            fractal_noise(|noise| noise.set_fractal_type(Some(FractalType::Ridged))),
        ),
        (
            "3d_pingpong_block",
            fractal_noise(|noise| noise.set_fractal_type(Some(FractalType::PingPong))),
        ),
        (
            "3d_block_improve_xy",
            fractal_noise(|noise| {
                noise.set_rotation_type_3d(Some(RotationType3D::ImproveXYPlanes))
            }),
        ),
        (
            "3d_block_improve_xz",
            fractal_noise(|noise| {
                noise.set_rotation_type_3d(Some(RotationType3D::ImproveXZPlanes))
            }),
        ),
    ] {
        let crate_first: [f32; 4] = std::array::from_fn(|k| {
            let [x, y, z] = positions[k];
            noise.get_noise_3d(x, y, z)
        });
        assert_same_noise(name, crate_first, lanes_of_3d(&noise, &positions[..4]));
        let positions = positions.as_slice();
        group.bench_function(BenchmarkId::new("crate_api", name), |b| {
            b.iter(|| {
                let mut sum = 0.0;
                for &[x, y, z] in black_box(positions) {
                    sum += black_box(noise.get_noise_3d(x, y, z));
                }
                black_box(sum)
            });
        });
        group.bench_function(BenchmarkId::new("lanes_4", name), |b| {
            b.iter(|| black_box(lanes_of_3d(&noise, black_box(positions))));
        });
    }
    group.finish();
}

criterion_group!(benches, bench_2d, bench_3d, bench_fractals_and_rotations);
criterion_main!(benches);
