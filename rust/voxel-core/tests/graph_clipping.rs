//! The range analysis of a graph decides which sections are filled without
//! sampling them. A range that misses one sample fills a section with the
//! wrong matter, so the same graph has to give the same signs with the
//! clipping on and off.
use voxel_core::fastnoise_lite::NoiseType;
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::graph::{Graph, GraphGenerator, GraphNodeId, GraphPort, NodeKind};
use voxel_core::generators::simple::NoiseConfig;
use voxel_core::math::Vector3i;
use voxel_core::storage::{Allocator, ChannelId, VoxelBuffer};

const SIZE: i32 = 16;

fn port(node: GraphNodeId) -> Option<GraphPort> {
    Some(GraphPort::new(node))
}

/// How many of 256 blocks have a voxel on the wrong side of the surface.
fn wrong_blocks(graph: impl Fn() -> Graph) -> usize {
    let signs = |threshold: f32| -> Vec<Vec<bool>> {
        let generator = GraphGenerator::new(graph());
        generator.settings().set_sdf_clip_threshold(threshold);
        let mut blocks = Vec::new();
        for bx in 0..64 {
            for by in -2..2 {
                let mut buffer = VoxelBuffer::new(Allocator::Default);
                buffer.create(Vector3i::splat(SIZE));
                generator.generate_block(VoxelQueryData {
                    buffer: &mut buffer,
                    origin_in_voxels: Vector3i::new(bx * SIZE, by * SIZE, 0),
                    lod: 0,
                });
                let mut block = Vec::new();
                for z in 0..SIZE {
                    for x in 0..SIZE {
                        for y in 0..SIZE {
                            block.push(buffer.get_voxel_f(x, y, z, ChannelId::Sdf.index()) < 0.0);
                        }
                    }
                }
                blocks.push(block);
            }
        }
        blocks
    };
    let clipped = signs(1.5);
    let sampled = signs(1.0e9);
    clipped.iter().zip(&sampled).filter(|(a, b)| a != b).count()
}

#[test]
fn noise_with_an_offset_keeps_its_ground() {
    for kind in [NoiseType::Value, NoiseType::Perlin, NoiseType::OpenSimplex2] {
        for offset in [0.0, 1000.0] {
            let wrong = wrong_blocks(|| {
                let noise = NoiseConfig {
                    seed: Some(1337),
                    frequency: Some(0.01),
                    noise_type: Some(kind),
                    offset: [offset, 0.0, 0.0],
                    ..NoiseConfig::default()
                };
                let mut g = Graph::new();
                let x = g.push(NodeKind::InputX);
                let y = g.push(NodeKind::InputY);
                let z = g.push(NodeKind::InputZ);
                let height = g.push(NodeKind::Noise2D {
                    x: port(x),
                    y: port(z),
                    noise,
                });
                let scale = g.push(NodeKind::Constant(20.0));
                let height = g.push(NodeKind::Multiply {
                    a: port(height),
                    b: port(scale),
                });
                let sdf = g.push(NodeKind::Subtract {
                    a: port(y),
                    b: port(height),
                });
                g.push(NodeKind::OutputSdf { a: port(sdf) });
                g
            });
            assert_eq!(wrong, 0, "{kind:?} with offset {offset}");
        }
    }
}

#[test]
fn a_clamp_follows_a_moving_bound() {
    // Clamp(100, -100, y - 8.5): the surface is the upper bound. A range of
    // one value fills a block however the clipping is set, so the block is
    // compared with the formula.
    let mut g = Graph::new();
    let y = g.push(NodeKind::InputY);
    let value = g.push(NodeKind::Constant(100.0));
    let low = g.push(NodeKind::Constant(-100.0));
    let height = g.push(NodeKind::Constant(8.5));
    let high = g.push(NodeKind::Subtract {
        a: port(y),
        b: port(height),
    });
    let sdf = g.push(NodeKind::Clamp {
        a: port(value),
        min_v: port(low),
        max_v: port(high),
    });
    g.push(NodeKind::OutputSdf { a: port(sdf) });
    let generator = GraphGenerator::new(g);
    for by in -2..2 {
        let mut buffer = VoxelBuffer::new(Allocator::Default);
        buffer.create(Vector3i::splat(SIZE));
        generator.generate_block(VoxelQueryData {
            buffer: &mut buffer,
            origin_in_voxels: Vector3i::new(0, by * SIZE, 0),
            lod: 0,
        });
        for y in 0..SIZE {
            let solid = buffer.get_voxel_f(3, y, 5, ChannelId::Sdf.index()) < 0.0;
            let height = by * SIZE + y;
            assert_eq!(solid, (height as f32) < 8.5, "at a height of {height}");
        }
    }
}

#[test]
fn a_mix_with_an_endless_input_is_sampled() {
    // Mix(abs(x²), -10, smoothstep(y)): the range of a power has no end.
    let wrong = wrong_blocks(|| {
        let mut g = Graph::new();
        let x = g.push(NodeKind::InputX);
        let y = g.push(NodeKind::InputY);
        let two = g.push(NodeKind::Constant(2.0));
        let power = g.push(NodeKind::Pow {
            a: port(x),
            b: port(two),
        });
        let a = g.push(NodeKind::Abs { a: port(power) });
        let b = g.push(NodeKind::Constant(-10.0));
        let t = g.push(NodeKind::Smoothstep {
            x: port(y),
            edge0: -64.0,
            edge1: 64.0,
        });
        let sdf = g.push(NodeKind::Mix {
            a: port(a),
            b: port(b),
            t: port(t),
        });
        g.push(NodeKind::OutputSdf { a: port(sdf) });
        g
    });
    assert_eq!(wrong, 0);
}

#[test]
fn a_clamp_without_real_bounds_does_not_panic() {
    // The square root of a negative number is not a number, on both bounds.
    let mut g = Graph::new();
    let x = g.push(NodeKind::InputX);
    let half = g.push(NodeKind::Constant(0.5));
    let bound = g.push(NodeKind::Pow {
        a: port(x),
        b: port(half),
    });
    let sdf = g.push(NodeKind::Clamp {
        a: port(x),
        min_v: port(bound),
        max_v: port(bound),
    });
    g.push(NodeKind::OutputSdf { a: port(sdf) });
    let mut buffer = VoxelBuffer::new(Allocator::Default);
    buffer.create(Vector3i::splat(SIZE));
    GraphGenerator::new(g).generate_block(VoxelQueryData {
        buffer: &mut buffer,
        origin_in_voxels: Vector3i::new(-SIZE, 0, 0),
        lod: 0,
    });
    assert!(buffer.get_voxel_f(0, 0, 0, ChannelId::Sdf.index()) < 0.0);
}
