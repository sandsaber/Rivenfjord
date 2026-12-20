//! Graph generator benchmarks: how fast a terrain graph fills blocks, on one
//! thread and on as many as a terrain's pool has.
//!
//! Sibling benchmarks (deliberately split, keep in sync):
//! - `transvoxel_bench` — the meshing kernel alone.
//! - `mesh_block_bench` — paging through the task runner.
//! - `block_task_bench` — gather + mesh, with a generator that costs little.
//! - this bench — the generator alone: [`GraphGenerator::generate_block`] on a
//!   graph of two noises and a plane, the shape of a terrain graph.
//! - `generator_bench` — the generators that are no graph: the simple noise
//!   and the fjord.
//!
//! Three groups:
//! - `graph/single` — one thread filling blocks of one size: the ground with
//!   the detail on it, and without the 3D noise of the detail. The share of
//!   that noise in a block is what the two differ by, over the block with it.
//! - `graph/threads` — N threads, each filling blocks of a region of its own:
//!   how a terrain's pool scales.
//! - `graph/parts` — the parts of a block's generation apart: the 3D noise by
//!   the crate's API on the voxels of the block, which the share of a block is
//!   read against, and the same voxels four at a time on the lane kernels of
//!   the noise; a row; the analysis.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use fastnoise_lite::FractalType;
use std::sync::Arc;
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::graph::{
    CompiledGraph, CompiledScratch, Graph, GraphGenerator, GraphInputs, GraphPort, NodeKind,
};
use voxel_core::generators::noise::set_noise_lanes;
use voxel_core::generators::simple::NoiseConfig;
use voxel_core::math::{Interval, Vector3i};
use voxel_core::storage::{ChannelDepth, ChannelId, VoxelBuffer, VoxelFormat};

/// The frequency of the detail's 3D noise.
const DETAIL_FREQUENCY: f32 = 0.05;

/// The detail [`terrain_graph`] puts on its ground: what its 3D noise gives.
#[derive(Debug, Clone, Copy)]
enum Detail {
    /// None: the graph is the ground alone, the 2D noise and the plane.
    None,
    /// One sample of the noise per voxel.
    Single,
    /// Three octaves of it, fractal Brownian motion.
    Fbm,
}

impl Detail {
    /// The settings of the detail's noise node, if the graph has one.
    fn noise(self) -> Option<NoiseConfig> {
        match self {
            Self::None => None,
            Self::Single => Some(NoiseConfig {
                frequency: Some(DETAIL_FREQUENCY),
                ..NoiseConfig::default()
            }),
            Self::Fbm => Some(NoiseConfig {
                frequency: Some(DETAIL_FREQUENCY),
                fractal_type: Some(FractalType::FBm),
                fractal_octaves: Some(3),
                ..NoiseConfig::default()
            }),
        }
    }
}

/// `sdf = y - 40 * noise2d(x, z) + 2 * noise3d(x, y, z)`: ground with a
/// detail on it. `detail` is what the 3D noise of the detail gives, or none:
/// the ground alone.
fn terrain_graph(detail: Detail) -> Graph {
    let port = |node| Some(GraphPort::new(node));
    let noise = |frequency| NoiseConfig {
        frequency: Some(frequency),
        ..NoiseConfig::default()
    };
    let mut graph = Graph::new();
    let x = graph.push(NodeKind::InputX);
    let y = graph.push(NodeKind::InputY);
    let z = graph.push(NodeKind::InputZ);
    let ground = graph.push(NodeKind::Noise2D {
        x: port(x),
        y: port(z),
        noise: noise(0.01),
    });
    let amplitude = graph.push(NodeKind::Constant(40.0));
    let height = graph.push(NodeKind::Multiply {
        a: port(ground),
        b: port(amplitude),
    });
    let plane = graph.push(NodeKind::SdfPlane {
        y: port(y),
        height: port(height),
    });
    let sdf = match detail.noise() {
        None => plane,
        Some(noise) => {
            let detail_noise = graph.push(NodeKind::Noise3D {
                x: port(x),
                y: port(y),
                z: port(z),
                noise,
            });
            let detail_amplitude = graph.push(NodeKind::Constant(2.0));
            let detail_height = graph.push(NodeKind::Multiply {
                a: port(detail_noise),
                b: port(detail_amplitude),
            });
            graph.push(NodeKind::Add {
                a: port(plane),
                b: port(detail_height),
            })
        }
    };
    graph.push(NodeKind::OutputSdf { a: port(sdf) });
    graph
}

/// A block of `size` with the SDF a terrain gives its data blocks.
fn block(size: i32) -> VoxelBuffer {
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(size));
    let mut format = VoxelFormat::new();
    format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit16;
    format.configure_buffer(&mut buffer);
    buffer
}

/// Fills `count` blocks of `size` at `first` and on from there in X, on
/// `generator`. Returns a voxel of the last one, so that the work is not
/// left out: every block lies where the ground is, so all are sampled.
fn fill_blocks(generator: &GraphGenerator, size: i32, first: Vector3i, count: i32) -> u64 {
    let mut buffer = block(size);
    let channel = ChannelId::Sdf.index();
    let mut last = 0;
    for step in 0..count {
        let origin = first + Vector3i::new(step * size, 0, 0);
        generator.generate_block(VoxelQueryData {
            buffer: &mut buffer,
            origin_in_voxels: origin,
            lod: 0,
        });
        last = buffer.get_voxel(0, 0, 0, channel);
    }
    last
}

/// The parts of a block's generation apart: what the graph costs a row, what
/// its analysis costs a section, the 3D noise of a block by the crate's API,
/// and the writing of a block as a whole.
fn bench_parts(c: &mut Criterion) {
    let compiled =
        CompiledGraph::compile(&terrain_graph(Detail::Single)).expect("the graph compiles");
    let size = 16;
    let side = size as usize;
    let xs: Vec<f32> = (0..side * side)
        .map(|i| 1000.0 + (i % side) as f32)
        .collect();
    let zs: Vec<f32> = (0..side * side)
        .map(|i| 1000.0 + (i / side) as f32)
        .collect();
    let inputs = GraphInputs {
        x: &xs,
        y: -8.0,
        z: &zs,
    };
    let mut scratch = CompiledScratch::new();
    let mut outputs = Vec::new();

    let mut group = c.benchmark_group("graph/parts");
    group.bench_function("row_16", |b| {
        b.iter(|| {
            // Two rows of a section: the first runs the whole graph, the next
            // keeps what reads only X and Z.
            for cached in [false, true] {
                compiled.generate_slice(&inputs, side * side, &mut scratch, &mut outputs, cached);
                std::hint::black_box(&outputs);
            }
        });
    });
    group.bench_function("analysis_16", |b| {
        let (x, y, z) = (
            Interval::new(1000.0, 1016.0),
            Interval::new(-8.0, 8.0),
            Interval::new(1000.0, 1016.0),
        );
        b.iter(|| {
            std::hint::black_box(compiled.analyze_outputs(x, y, z));
        });
    });

    // The sampler of the detail's node, by the crate's own API: one call per
    // voxel of the block `graph/single` fills, on the same positions, a row
    // at a time as the graph writes it. It is the base a block is read
    // against: the detail node costs a block what `ground_16` differs from
    // `ground_16_no_noise3d`, and of that, this is the noise alone.
    let settings = Detail::Single
        .noise()
        .expect("the single detail has a noise node");
    let noise = settings.build();
    // The sampler the detail node takes, of the same settings: it samples
    // four positions at a time.
    let sampler = settings.sampler();
    let mut values = vec![0.0; side * side];
    group.throughput(Throughput::Elements(
        u64::try_from(side * side * side).expect("a block"),
    ));
    group.bench_function("noise3d_16", |b| {
        b.iter(|| {
            for row in 0..side {
                let y = inputs.y + row as f32;
                for (i, value) in values.iter_mut().enumerate() {
                    *value = noise.get_noise_3d(xs[i], y, zs[i]);
                }
            }
            std::hint::black_box(&values);
        });
    });
    // The same voxels four at a time, on the lane kernels of the noise, as
    // the node samples them: `noise3d_16` over this is what the lanes make
    // of a noise node's share of a block.
    let previous = set_noise_lanes(true);
    group.bench_function("noise3d_16_lanes", |b| {
        b.iter(|| {
            for row in 0..side {
                let y = [inputs.y + row as f32; 4];
                for (values, (x, z)) in values
                    .chunks_exact_mut(4)
                    .zip(xs.chunks_exact(4).zip(zs.chunks_exact(4)))
                {
                    values.copy_from_slice(&sampler.get_noise_3d_4(
                        [x[0], x[1], x[2], x[3]],
                        y,
                        [z[0], z[1], z[2], z[3]],
                    ));
                }
            }
            std::hint::black_box(&values);
        });
    });
    set_noise_lanes(previous);
    group.finish();
}

fn bench_single(c: &mut Criterion) {
    let size = 16;
    let first = Vector3i::new(1000, -8, 1000);
    let next = first + Vector3i::new(size, 0, 0);
    let mut group = c.benchmark_group("graph/single");
    group.throughput(Throughput::Elements(1));
    // The ground with each detail, and the ground alone next to it: the share
    // of the detail's 3D noise in a block is what the two differ by, over the
    // block with the detail. The ground alone is one graph; it is timed next
    // to each, so that a share is read off two blocks timed together.
    for (name, detail) in [
        ("ground_16", Detail::Single),
        ("ground_16_no_noise3d", Detail::None),
        ("ground_16_fbm", Detail::Fbm),
        ("ground_16_fbm_no_noise3d", Detail::None),
    ] {
        let generator = Arc::new(GraphGenerator::new(terrain_graph(detail)));
        // The setup has to sample: a block filled without a sample would time
        // nothing.
        assert_ne!(
            fill_blocks(&generator, size, first, 1),
            fill_blocks(&generator, size, next, 1),
            "two blocks of the ground give the same voxel: nothing is sampled"
        );
        group.bench_function(name, |b| {
            b.iter(|| std::hint::black_box(fill_blocks(&generator, size, first, 1)));
        });
    }
    group.finish();
}

/// Every thread fills blocks of its own column of the world, as many as the
/// others at the same time, so that the time of the whole is what a pool of
/// `threads` takes for `threads * blocks` blocks.
fn bench_threads(c: &mut Criterion) {
    let generator = Arc::new(GraphGenerator::new(terrain_graph(Detail::Single)));
    let (size, blocks) = (16, 64);
    let mut group = c.benchmark_group("graph/threads");
    for threads in [1, 2, 4, 8, 16] {
        group.throughput(Throughput::Elements(
            u64::try_from(threads * blocks).expect("a number of blocks"),
        ));
        group.bench_with_input(
            BenchmarkId::from_parameter(threads),
            &threads,
            |b, &threads| {
                b.iter(|| {
                    std::thread::scope(|scope| {
                        for thread in 0..threads {
                            let generator = &generator;
                            scope.spawn(move || {
                                std::hint::black_box(fill_blocks(
                                    generator,
                                    size,
                                    Vector3i::new(1000 + thread * 4096, -8, 1000),
                                    blocks,
                                ));
                            });
                        }
                    });
                });
            },
        );
    }
    group.finish();
}

criterion_group!(benches, bench_single, bench_threads, bench_parts);
criterion_main!(benches);
