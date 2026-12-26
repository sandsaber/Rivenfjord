//! The range analysis of a graph decides which sections are filled without
//! sampling them. A range that misses one sample fills a section with the
//! wrong matter, so the same graph has to give the same signs with the
//! clipping on and off.
use std::sync::Arc;
use voxel_core::fastnoise_lite::NoiseType;
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::graph::expression_node::ExpressionNode;
use voxel_core::generators::graph::{Graph, GraphGenerator, GraphNodeId, GraphPort, NodeKind};
use voxel_core::generators::simple::NoiseConfig;
use voxel_core::generators::spot_noise::SpotNoise;
use voxel_core::math::interval::{Interval, Interval2, Interval3};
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

fn block(graph: Graph) -> VoxelBuffer {
    let mut buffer = VoxelBuffer::new(Allocator::Default);
    buffer.create(Vector3i::splat(SIZE));
    GraphGenerator::new(graph).generate_block(VoxelQueryData {
        buffer: &mut buffer,
        origin_in_voxels: Vector3i::zero(),
        lod: 0,
    });
    buffer
}

/// Compiling a function refuses a seventeenth weight. A graph built node by
/// node does not go that way.
#[test]
fn any_number_of_weights_generates_a_block() {
    let mut g = Graph::new();
    let y = g.push(NodeKind::InputY);
    g.push(NodeKind::OutputSdf { a: port(y) });
    for layer in 0..20 {
        let weight = g.push(NodeKind::Constant(0.01));
        g.push(NodeKind::OutputWeight {
            a: port(weight),
            layer,
        });
    }
    block(g);
}

#[test]
fn an_expression_without_variables_has_its_value() {
    let mut g = Graph::new();
    let y = g.push(NodeKind::InputY);
    let five = g.push(NodeKind::ExpressionInputs {
        inputs: Vec::new(),
        expr: Arc::new(ExpressionNode::new("2+3", &[]).unwrap()),
    });
    let sdf = g.push(NodeKind::Subtract {
        a: port(y),
        b: port(five),
    });
    g.push(NodeKind::OutputSdf { a: port(sdf) });
    let buffer = block(g);
    for y in 0..SIZE {
        let sdf = buffer.get_voxel_f(0, y, 0, ChannelId::Sdf.index());
        assert_eq!(sdf < 0.0, y < 5, "{sdf} at {y}");
    }
}

/// The noise compares squares: a radius of -3 has the spots of 3.
#[test]
fn a_negative_spot_radius_is_in_the_range() {
    let spots = SpotNoise::new(7, 10.0, 1.0).unwrap();
    for block in 0..400 {
        let x = block as f32 * 3.7;
        let area = Interval::new(0.0, 4.0);
        let xs = Interval::new(x, x + 4.0);
        let radius = Interval::single(-3.0);
        let flat = spots.range_2d(Interval2 { x: xs, y: area }, radius);
        let solid = spots.range_3d(
            Interval3 {
                x: xs,
                y: area,
                z: area,
            },
            radius,
        );
        for i in 0..81 {
            let (x, y) = (x + (i % 9) as f32 * 0.5, (i / 9) as f32 * 0.5);
            assert!(flat.contains_value(spots.noise_2d(x, y, -3.0)));
            for z in 0..9 {
                let z = z as f32 * 0.5;
                assert!(solid.contains_value(spots.noise_3d(x, y, z, -3.0)));
            }
        }
    }
}
