//! Graph generator benchmarks: how fast a terrain graph fills blocks, on one
//! thread and on as many as a terrain's pool has.
//!
//! Sibling benchmarks (deliberately split, keep in sync):
//! - `transvoxel_bench` — the meshing kernel alone.
//! - `mesh_block_bench` — paging through the task runner.
//! - `block_task_bench` — gather + mesh, with a generator that costs little.
//! - this bench — the generator alone: [`GraphGenerator::generate_block`] on a
//!   graph of two noises and a plane, the shape of a terrain graph.
//!
//! Two groups:
//! - `graph/single` — one thread filling blocks of one size.
//! - `graph/threads` — N threads, each filling blocks of a region of its own:
//!   how a terrain's pool scales.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::sync::Arc;
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::graph::{
    CompiledGraph, CompiledScratch, Graph, GraphGenerator, GraphInputs, GraphPort, NodeKind,
};
use voxel_core::generators::simple::NoiseConfig;
use voxel_core::math::{Interval, Vector3i};
use voxel_core::storage::{ChannelDepth, ChannelId, VoxelBuffer, VoxelFormat};

/// `sdf = y - 40 * noise2d(x, z) + 2 * noise3d(x, y, z)`: ground with a
/// detail on it.
fn terrain_graph() -> Graph {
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
    let detail = graph.push(NodeKind::Noise3D {
        x: port(x),
        y: port(y),
        z: port(z),
        noise: noise(0.05),
    });
    let detail_amplitude = graph.push(NodeKind::Constant(2.0));
    let detail_height = graph.push(NodeKind::Multiply {
        a: port(detail),
        b: port(detail_amplitude),
    });
    let sdf = graph.push(NodeKind::Add {
        a: port(plane),
        b: port(detail_height),
    });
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
/// its analysis costs a section, and the writing of a block as a whole.
fn bench_parts(c: &mut Criterion) {
    let compiled = CompiledGraph::compile(&terrain_graph()).expect("the graph compiles");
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
    group.finish();
}

fn bench_single(c: &mut Criterion) {
    let generator = Arc::new(GraphGenerator::new(terrain_graph()));
    let size = 16;
    // The setup has to sample: a block filled without a sample would time
    // nothing.
    assert_ne!(
        fill_blocks(&generator, size, Vector3i::new(1000, -8, 1000), 1),
        fill_blocks(&generator, size, Vector3i::new(1016, -8, 1000), 1),
        "two blocks of the ground give the same voxel: nothing is sampled"
    );

    let mut group = c.benchmark_group("graph/single");
    group.throughput(Throughput::Elements(1));
    group.bench_function("ground_16", |b| {
        b.iter(|| {
            std::hint::black_box(fill_blocks(
                &generator,
                size,
                Vector3i::new(1000, -8, 1000),
                1,
            ));
        });
    });
    group.finish();
}

/// Every thread fills blocks of its own column of the world, as many as the
/// others at the same time, so that the time of the whole is what a pool of
/// `threads` takes for `threads * blocks` blocks.
fn bench_threads(c: &mut Criterion) {
    let generator = Arc::new(GraphGenerator::new(terrain_graph()));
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
