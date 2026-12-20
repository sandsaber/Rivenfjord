//! End-to-end pipeline test: generator → VoxelData → MeshBlockTask → mesh.
//!
//! Exercises the full Phase 4 storage + meshing pipeline headlessly (no
//! Godot, no threads): a procedural generator fills a `VoxelData`, a
//! `MeshBlockTask` gathers voxels with neighbours and runs a real mesher
//! against them, and we assert the output has the geometry we expect.
//!
//! This is the integration test the audit recommended as the validation
//! milestone for Phase 4's algorithmic core.
//!
//! It also holds the compiled graph generator, the simple generators, the
//! range analysis and the fjord of the demo to the scalar path of their
//! noise: the same blocks and the same ranges on the lane kernels of the
//! noise and off them.

use std::sync::{Arc, Mutex};
use voxel_core::engine::MeshingDependency;
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::graph::{Graph, GraphGenerator, GraphPort, NodeKind};
use voxel_core::generators::noise::set_noise_lanes;
use voxel_core::generators::simple::NoiseConfig;
use voxel_core::math::{Box3i, Vector3i};
use voxel_core::meshers::{
    MeshBlockKey, MeshBlockLocation, MeshBlockTask, MeshBlockTaskOutput, MeshBlockTaskParams,
    MesherOutput, Surface, SurfaceArrays, VoxelMesher,
};
use voxel_core::storage::{
    ChannelDepth, ChannelId, SharedVoxelData, VoxelBuffer, VoxelData, VoxelDataBlock, VoxelFormat,
};

/// A generator that produces a sphere SDF centred at the origin. This is the
/// same generator used by `tests/transvoxel_sphere.rs`, reimplemented here to
/// stay self-contained.
struct SphereGenerator {
    radius: f32,
}

impl VoxelGenerator for SphereGenerator {
    fn generate_block(&self, input: VoxelQueryData<'_>) -> voxel_core::generators::base::GenResult {
        let bs = input.buffer.size().x as f32;
        for z in 0..input.buffer.size().z {
            for x in 0..input.buffer.size().x {
                for y in 0..input.buffer.size().y {
                    let wx = input.origin_in_voxels.x as f32 + x as f32 + 0.5;
                    let wy = input.origin_in_voxels.y as f32 + y as f32 + 0.5;
                    let wz = input.origin_in_voxels.z as f32 + z as f32 + 0.5;
                    let d = ((wx * wx + wy * wy + wz * wz).sqrt()) - self.radius;
                    input.buffer.set_voxel_f(d, x, y, z, ChannelId::Sdf.index());
                }
            }
        }
        let _ = bs;
        voxel_core::generators::base::GenResult::default()
    }

    fn used_channels_mask(&self) -> u32 {
        1 << ChannelId::Sdf.index()
    }
}

/// A real mesher (not a stub) that reads the SDF channel and produces a
/// crude "marching cubes"-style triangle per cell where the SDF crosses
/// zero. This isn't the full transvoxel algorithm — the production mesher
/// lives in `meshers::transvoxel` and has its own parity tests — but it
/// exercises the full gather→build→output pipeline with real geometry.
struct ThresholdMesher;

impl VoxelMesher for ThresholdMesher {
    fn build(&self, output: &mut MesherOutput, input: &voxel_core::meshers::MesherInput<'_>) {
        let voxels = input.voxels;
        let channel = ChannelId::Sdf.index();
        let mut arrays = voxel_core::meshers::transvoxel::structures::MeshArrays::default();

        // Walk every cell of the (padded) buffer and emit one triangle when
        // the SDF sign flips between (0,0,0) and (1,1,1) corners. Geometry is
        // intentionally simple — the point is to prove the mesher sees real
        // voxel data the gather step produced.
        let size = voxels.size();
        for z in 0..size.z.saturating_sub(1) {
            for x in 0..size.x.saturating_sub(1) {
                for y in 0..size.y.saturating_sub(1) {
                    let c000 = voxels.get_voxel_f(x, y, z, channel);
                    let c111 = voxels.get_voxel_f(x + 1, y + 1, z + 1, channel);
                    if (c000 < 0.0) != (c111 < 0.0) {
                        let cx = input.origin_in_voxels.x as f32 + x as f32;
                        let cy = input.origin_in_voxels.y as f32 + y as f32;
                        let cz = input.origin_in_voxels.z as f32 + z as f32;
                        let a = arrays.add_vertex(
                            voxel_core::math::Vector3f::new(cx, cy, cz),
                            voxel_core::math::Vector3f::new(0.0, 1.0, 0.0),
                            0,
                            0,
                            0,
                            voxel_core::math::Vector3f::zero(),
                        );
                        let b = arrays.add_vertex(
                            voxel_core::math::Vector3f::new(cx + 1.0, cy, cz),
                            voxel_core::math::Vector3f::new(0.0, 1.0, 0.0),
                            0,
                            0,
                            0,
                            voxel_core::math::Vector3f::zero(),
                        );
                        let c = arrays.add_vertex(
                            voxel_core::math::Vector3f::new(cx, cy, cz + 1.0),
                            voxel_core::math::Vector3f::new(0.0, 1.0, 0.0),
                            0,
                            0,
                            0,
                            voxel_core::math::Vector3f::zero(),
                        );
                        arrays.indices.extend_from_slice(&[a, b, c]);
                    }
                }
            }
        }

        output
            .surfaces
            .push(Surface::new(SurfaceArrays::Transvoxel(arrays), 0));
    }

    fn used_channels_mask(&self) -> u32 {
        1 << ChannelId::Sdf.index()
    }
}

fn sphere_pipeline(radius: f32, mesh_block_pos: Vector3i) -> MeshBlockTaskOutput {
    // 1) Set up VoxelData configured for SDF-only generation. The bounds are
    //    generous so the mesh block and its 3x3x3 neighbours all sit inside.
    let mut data = VoxelData::new();
    let mut format = VoxelFormat::new();
    format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
    data.set_format(format);
    data.set_bounds(Box3i::new(Vector3i::splat(-1024), Vector3i::splat(2048)));
    data.set_streaming_enabled(false);
    data.set_full_load_completed(true);
    // Materialise the central block with the same generator used for missing
    // in-bound neighbours. A single edited negative voxel would create an
    // artificial surface in blocks that are actually far outside the sphere.
    let mut central = VoxelBuffer::with_size(Vector3i::splat(16));
    data.format().configure_buffer(&mut central);
    SphereGenerator { radius }.generate_block(VoxelQueryData {
        buffer: &mut central,
        origin_in_voxels: mesh_block_pos * 16,
        lod: 0,
    });
    assert!(data.try_set_block(mesh_block_pos, VoxelDataBlock::with_voxels(central, 0),));

    let data_handle = Arc::new(SharedVoxelData::new(data));

    // 2) Build the meshing dependency with the sphere generator + threshold
    //    mesher.
    let generator: Arc<dyn VoxelGenerator> = Arc::new(SphereGenerator { radius });
    let mesher: Arc<dyn VoxelMesher> = Arc::new(ThresholdMesher);
    let meshing_dependency = MeshingDependency::new(mesher, Some(generator));

    // 3) Run a MeshBlockTask at the requested position.
    let mut task = MeshBlockTask::new(MeshBlockTaskParams {
        key: MeshBlockKey {
            location: MeshBlockLocation::new(mesh_block_pos, 0),
            revision: 0,
        },
        data: data_handle,
        meshing_dependency,
        collision_hint: false,
        lod_hint: false,
        mesh_arrays_pool: None,
    });
    task.run_meshing();
    task.take_output().expect("task should produce output")
}

#[test]
fn pipeline_produces_non_empty_mesh_for_origin_centred_sphere() {
    let output = sphere_pipeline(8.0, Vector3i::zero());

    assert!(!output.dropped(), "dependency should still be valid");
    assert_eq!(output.upload().key().location.lod_index, 0);
    assert!(
        output.upload().output().total_triangle_count() > 0,
        "expected non-empty mesh for an 8-voxel-radius sphere at the origin"
    );
    assert!(
        output.upload().output().total_vertex_count() > 0,
        "expected vertices in the mesh"
    );
}

#[test]
fn pipeline_empty_mesh_for_block_far_outside_sphere() {
    // A mesh block centred far away from the sphere should produce no
    // geometry (the SDF never crosses zero there).
    let output = sphere_pipeline(8.0, Vector3i::new(50, 0, 0));

    assert!(!output.dropped());
    assert_eq!(
        output.upload().output().total_triangle_count(),
        0,
        "expected empty mesh for a block well outside the sphere"
    );
}

#[test]
fn pipeline_dropped_output_when_dependency_invalidated() {
    // Re-run the setup but invalidate the dependency before the task runs.
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::new(Vector3i::splat(-64), Vector3i::splat(128)));
    data.set_streaming_enabled(false);
    data.set_full_load_completed(true);
    data.try_set_voxel(1, Vector3i::new(1, 1, 1), ChannelId::Type.index());

    let data_handle = Arc::new(SharedVoxelData::new(data));
    let mesher: Arc<dyn VoxelMesher> = Arc::new(ThresholdMesher);
    let meshing_dependency = MeshingDependency::new(mesher, None);

    let mut task = MeshBlockTask::new(MeshBlockTaskParams {
        key: MeshBlockKey {
            location: MeshBlockLocation::new(Vector3i::zero(), 0),
            revision: 0,
        },
        data: data_handle,
        meshing_dependency: meshing_dependency.clone(),
        collision_hint: false,
        lod_hint: false,
        mesh_arrays_pool: None,
    });
    meshing_dependency.invalidate();
    task.run_meshing();

    let output = task.take_output().unwrap();
    assert!(output.dropped());
    assert!(output.upload().output().is_empty());
}

#[test]
fn pipeline_surfaces_are_transvoxel_arrays() {
    // Sanity: the output surface variant matches what the mesher emitted.
    let output = sphere_pipeline(8.0, Vector3i::zero());
    assert!(matches!(
        output.upload().output().surfaces[0].arrays,
        SurfaceArrays::Transvoxel(_)
    ));
}

#[test]
fn pipeline_vertex_positions_are_in_world_space() {
    // Vertices the ThresholdMesher emits carry world-space coordinates
    // derived from `origin_in_voxels`. Verify one of them sits inside the
    // mesh block's voxel range (a basic correctness contract for downstream
    // rendering / collision).
    let output = sphere_pipeline(8.0, Vector3i::zero());
    let arrays = match &output.upload().output().surfaces[0].arrays {
        SurfaceArrays::Transvoxel(a) => a,
        _ => unreachable!(),
    };
    let any_in_block = arrays.vertices.iter().any(|p| {
        p.x >= -1.0 && p.x <= 17.0 && p.y >= -1.0 && p.y <= 17.0 && p.z >= -1.0 && p.z <= 17.0
    });
    assert!(
        any_in_block,
        "expected at least one world-space vertex in the mesh block"
    );
}

/// `sdf = y - 40 * noise2d(x, z) + 2 * noise3d(x, y, z)`: the ground of a
/// terrain graph with a detail on it, the graph `benches/graph_bench.rs`
/// times. A test does not reach into a bench, so the two are kept in step
/// by hand.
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
    let detail_noise = graph.push(NodeKind::Noise3D {
        x: port(x),
        y: port(y),
        z: port(z),
        noise: noise(0.05),
    });
    let detail_amplitude = graph.push(NodeKind::Constant(2.0));
    let detail_height = graph.push(NodeKind::Multiply {
        a: port(detail_noise),
        b: port(detail_amplitude),
    });
    let sdf = graph.push(NodeKind::Add {
        a: port(plane),
        b: port(detail_height),
    });
    graph.push(NodeKind::OutputSdf { a: port(sdf) });
    graph
}

/// Puts the noise lanes back as they were when it goes out of scope.
struct LanesAsTheyWere(bool);

impl Drop for LanesAsTheyWere {
    fn drop(&mut self) {
        set_noise_lanes(self.0);
    }
}

/// Serialize changes to the process-wide switch. Each comparison restores
/// the platform default even when an assertion fails.
static LANES_SWITCH: Mutex<()> = Mutex::new(());

fn lanes_switch() -> std::sync::MutexGuard<'static, ()> {
    LANES_SWITCH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[test]
fn noise_kernel_default_matches_the_target() {
    let _switch = lanes_switch();
    let initial = LanesAsTheyWere(set_noise_lanes(true));
    let scalar = cfg!(all(
        target_os = "macos",
        target_arch = "aarch64",
        not(debug_assertions)
    ));
    assert_eq!(initial.0, !scalar);
}

#[test]
fn compiled_noise_nodes_give_the_same_bits_with_and_without_lanes() {
    // The compiled path samples a `Noise2D` or `Noise3D` node four voxels at
    // a time, on the lane kernels of the noise. With the lanes off, every
    // sample is one call of the crate's: the blocks come out the same, voxel
    // for voxel.
    const SIZE: i32 = 16;
    // A patch of four blocks by four at each of four heights.
    const PATCH: i32 = 4;
    const HEIGHTS: [i32; 4] = [-24, -8, 8, 24];
    let _switch = lanes_switch();
    let _restore = LanesAsTheyWere(set_noise_lanes(true));
    let generator = GraphGenerator::new(terrain_graph());
    // No section is filled without sampling: every voxel of every block goes
    // through the noise nodes on both paths.
    generator.settings().set_sdf_clip_threshold(f32::INFINITY);
    let mut format = VoxelFormat::new();
    // The SDF at its full width: a voxel compared is the whole `f32` of it.
    format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
    let channel = ChannelId::Sdf.index();
    let fill = |origin: Vector3i| {
        let mut buffer = VoxelBuffer::with_size(Vector3i::splat(SIZE));
        format.configure_buffer(&mut buffer);
        generator.generate_block(VoxelQueryData {
            buffer: &mut buffer,
            origin_in_voxels: origin,
            lod: 0,
        });
        let mut voxels = Vec::new();
        for y in 0..SIZE {
            for z in 0..SIZE {
                for x in 0..SIZE {
                    voxels.push(buffer.get_voxel(x, y, z, channel));
                }
            }
        }
        voxels
    };
    let origins: Vec<Vector3i> = HEIGHTS
        .iter()
        .flat_map(|&height| {
            (0..PATCH).flat_map(move |dz| {
                (0..PATCH).map(move |dx| Vector3i::new(1000 + dx * SIZE, height, 1000 + dz * SIZE))
            })
        })
        .collect();
    assert_eq!(origins.len(), 64);

    let lanes: Vec<Vec<u64>> = origins.iter().map(|&origin| fill(origin)).collect();
    assert!(set_noise_lanes(false));
    let scalar: Vec<Vec<u64>> = origins.iter().map(|&origin| fill(origin)).collect();

    let mut voxels = 0;
    let mut different = 0;
    let mut first = None;
    for (index, (lanes, scalar)) in lanes.iter().zip(&scalar).enumerate() {
        for (at, (lanes, scalar)) in lanes.iter().zip(scalar).enumerate() {
            voxels += 1;
            if lanes != scalar {
                different += 1;
                first = first.or(Some((index, at, *lanes, *scalar)));
            }
        }
    }
    println!(
        "{voxels} voxels of {} blocks, {different} different",
        origins.len()
    );
    assert_eq!(voxels, 64 * 16 * 16 * 16);
    assert_eq!(different, 0, "the first voxel that differs: {first:?}");
}

#[test]
fn simple_generators_give_the_same_bits_with_and_without_lanes() {
    // `Noise` samples four rows of a column at a time, `HeightmapNoise` four
    // columns of a row, and the cell value a range is read at takes the
    // corners of its box four at a time, through the lane kernels of the
    // noise. With the lanes off, every sample is one call of the crate's: the
    // blocks and the ranges come out the same, in the same bits.
    const SIZE: i32 = 16;
    // A patch of four blocks by four at each of four heights.
    const PATCH: i32 = 4;
    const HEIGHTS: [i32; 4] = [-24, -8, 8, 24];
    use fastnoise_lite::{CellularDistanceFunction, CellularReturnType, NoiseType};
    use voxel_core::generators::simple::{Curve, HeightmapNoise, Noise};
    use voxel_core::math::Interval;

    let _switch = lanes_switch();
    let _restore = LanesAsTheyWere(set_noise_lanes(true));
    // The simple noise with the frequency of `benches/generator_bench.rs`,
    // on the SDF and on a blocky channel; the heightmap of a 2D noise without
    // a curve and with one.
    let noise = NoiseConfig {
        frequency: Some(0.01),
        ..NoiseConfig::default()
    };
    let mut smooth = Noise::default();
    smooth.set_noise_config(&noise);
    let mut blocky = Noise::default();
    blocky.set_channel(ChannelId::Type);
    blocky.set_noise_config(&noise);
    let ground = NoiseConfig {
        seed: Some(-9),
        frequency: Some(0.03),
        ..NoiseConfig::default()
    };
    let plain = HeightmapNoise {
        noise_config: ground.clone(),
        ..Default::default()
    };
    let mut curved = HeightmapNoise {
        noise_config: ground,
        ..Default::default()
    };
    curved.set_curve(Some(Curve::from_points(vec![1.0, 0.25, 0.75, 0.0])));
    let sdf = ChannelId::Sdf.index();
    let generators: [(&str, &dyn VoxelGenerator, usize); 4] = [
        ("Noise", &smooth, sdf),
        (
            "Noise on a blocky channel",
            &blocky,
            ChannelId::Type.index(),
        ),
        ("HeightmapNoise", &plain, sdf),
        ("HeightmapNoise with a curve", &curved, sdf),
    ];
    let mut format = VoxelFormat::new();
    // The SDF at its full width: a voxel compared is the whole `f32` of it.
    format.depths[sdf] = ChannelDepth::Bit32;
    let fill = |generator: &dyn VoxelGenerator, origin: Vector3i, channel: usize| {
        let mut buffer = VoxelBuffer::with_size(Vector3i::splat(SIZE));
        format.configure_buffer(&mut buffer);
        generator.generate_block(VoxelQueryData {
            buffer: &mut buffer,
            origin_in_voxels: origin,
            lod: 0,
        });
        let mut voxels = Vec::new();
        for y in 0..SIZE {
            for z in 0..SIZE {
                for x in 0..SIZE {
                    voxels.push(buffer.get_voxel(x, y, z, channel));
                }
            }
        }
        voxels
    };
    let origins: Vec<Vector3i> = HEIGHTS
        .iter()
        .flat_map(|&height| {
            (0..PATCH).flat_map(move |dz| {
                (0..PATCH).map(move |dx| Vector3i::new(1000 + dx * SIZE, height, 1000 + dz * SIZE))
            })
        })
        .collect();
    assert_eq!(origins.len(), 64);

    // The range of the cell value over each block's box and over a small box
    // at the corner of it, which lies in one cell, of both distances whose
    // cells are convex: the corners are what the range looks at.
    let cells = [
        CellularDistanceFunction::Euclidean,
        CellularDistanceFunction::EuclideanSq,
    ]
    .map(|distance| NoiseConfig {
        seed: Some(23),
        frequency: Some(0.07),
        noise_type: Some(NoiseType::Cellular),
        fractal_type: Some(fastnoise_lite::FractalType::None),
        cellular_distance_function: Some(distance),
        cellular_return_type: Some(CellularReturnType::CellValue),
        ..NoiseConfig::default()
    });
    let boxes: Vec<[Interval; 3]> = origins
        .iter()
        .flat_map(|origin| {
            let corner = [origin.x, origin.y, origin.z].map(|from| from as f32 + 0.137);
            [SIZE as f32, 1e-3].map(|side| {
                std::array::from_fn(|axis| Interval::new(corner[axis], corner[axis] + side))
            })
        })
        .collect();
    let ranges = |config: &NoiseConfig| -> Vec<[u32; 4]> {
        boxes
            .iter()
            .map(|[x, y, z]| {
                let two = config.range_2d(*x, *y);
                let three = config.range_3d(*x, *y, *z);
                [
                    two.min.to_bits(),
                    two.max.to_bits(),
                    three.min.to_bits(),
                    three.max.to_bits(),
                ]
            })
            .collect()
    };

    let lanes: Vec<Vec<u64>> = generators
        .iter()
        .flat_map(|&(_, generator, channel)| {
            origins
                .iter()
                .map(move |&origin| fill(generator, origin, channel))
        })
        .collect();
    let lane_ranges: Vec<Vec<[u32; 4]>> = cells.iter().map(ranges).collect();

    assert!(set_noise_lanes(false));
    let scalar: Vec<Vec<u64>> = generators
        .iter()
        .flat_map(|&(_, generator, channel)| {
            origins
                .iter()
                .map(move |&origin| fill(generator, origin, channel))
        })
        .collect();
    let scalar_ranges: Vec<Vec<[u32; 4]>> = cells.iter().map(ranges).collect();

    let mut voxels = 0;
    let mut different = 0;
    let mut first = None;
    for (index, (lanes, scalar)) in lanes.iter().zip(&scalar).enumerate() {
        for (at, (lanes, scalar)) in lanes.iter().zip(scalar).enumerate() {
            voxels += 1;
            if lanes != scalar {
                different += 1;
                first = first.or(Some((index, at, *lanes, *scalar)));
            }
        }
    }
    println!(
        "{voxels} voxels of {} blocks, {different} different",
        origins.len() * generators.len()
    );
    assert_eq!(voxels, 4 * 64 * 16 * 16 * 16);
    assert_eq!(different, 0, "the first voxel that differs: {first:?}");

    // Both ends of it are met: boxes that lie in one cell and boxes that
    // cross cells.
    let mut one_value = 0;
    for (lanes, scalar) in lane_ranges.iter().zip(&scalar_ranges) {
        for (lanes, scalar) in lanes.iter().zip(scalar) {
            assert_eq!(lanes, scalar);
            one_value +=
                usize::from(lanes[0] == lanes[1] && lanes[0] != f32::NEG_INFINITY.to_bits());
        }
    }
    let boxes_checked = lane_ranges.iter().map(Vec::len).sum::<usize>();
    println!("{boxes_checked} boxes, {one_value} in one cell");
    assert!(
        one_value > 0,
        "no box lies in one cell: the corners are never held to one value"
    );
}

/// The fjord of the demo takes four columns of a row at a time: its nine
/// noises through the 2D lane kernel of the noise, and its arithmetic on
/// four lanes. The height and the SDF of one position are scalar there and
/// are not what a block goes through; the unit tests of `fjord.rs` hold the
/// columns four at a time to them. With the lanes off, every noise of a
/// block is one call of the crate's: the blocks come out the same, voxel for
/// voxel.
#[test]
fn fjord_gives_the_same_bits_with_and_without_lanes() {
    use voxel_core::generators::fjord::Fjord;
    const SIZE: i32 = 16;
    // A patch of four blocks by four.
    const PATCH: i32 = 4;
    // The shores, the tunnels and the slopes: the heights a block of sixteen
    // has the surface of the cove in.
    const HEIGHTS: [i32; 3] = [-16, 0, 16];
    let _switch = lanes_switch();
    let _restore = LanesAsTheyWere(set_noise_lanes(true));
    let generator = Fjord::new(731);
    let mut format = VoxelFormat::new();
    // The SDF at its full width: a voxel compared is the whole `f32` of it.
    format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
    let channel = ChannelId::Sdf.index();
    let fill = |origin: Vector3i| {
        let mut buffer = VoxelBuffer::with_size(Vector3i::splat(SIZE));
        format.configure_buffer(&mut buffer);
        let result = generator.generate_block(VoxelQueryData {
            buffer: &mut buffer,
            origin_in_voxels: origin,
            lod: 0,
        });
        let mut voxels = Vec::new();
        for y in 0..SIZE {
            for z in 0..SIZE {
                for x in 0..SIZE {
                    voxels.push(buffer.get_voxel(x, y, z, channel));
                }
            }
        }
        (
            voxels,
            result.max_lod_hint,
            buffer.channel_compression(channel),
        )
    };
    let patch = |from: Vector3i| -> Vec<Vector3i> {
        (0..PATCH)
            .flat_map(move |dz| {
                (0..PATCH).map(move |dx| from + Vector3i::new(dx * SIZE, 0, dz * SIZE))
            })
            .collect()
    };
    // Around the starting cove — the house pad, the inlet and the mouth of
    // the gallery — at three heights, and in the gallery and the contour
    // tunnels behind the house.
    let origins: Vec<Vector3i> = HEIGHTS
        .iter()
        .flat_map(|&height| patch(Vector3i::new(-32, height, -32)))
        .chain(patch(Vector3i::new(-144, 8, -80)))
        .collect();
    assert_eq!(origins.len(), 64);
    // A block wholly below the floor of the land less the band and one
    // wholly above the peak plus the band: each is filled without a sample.
    let outside = [Vector3i::new(-32, -96, -32), Vector3i::new(-32, 144, -32)];
    let all: Vec<Vector3i> = origins.iter().copied().chain(outside).collect();

    let lanes: Vec<_> = all.iter().map(|&origin| fill(origin)).collect();
    assert!(set_noise_lanes(false));
    let scalar: Vec<_> = all.iter().map(|&origin| fill(origin)).collect();

    let mut voxels = 0;
    let mut different = 0;
    let mut first = None;
    let mut sampled = 0;
    let mut varied = 0;
    let mut unsampled = 0;
    for (index, (lanes, scalar)) in lanes.iter().zip(&scalar).enumerate() {
        assert_eq!(
            lanes.1, scalar.1,
            "block {:?} is sampled on one path only",
            all[index]
        );
        assert_eq!(
            lanes.2, scalar.2,
            "block {:?} compresses on one path only",
            all[index]
        );
        if lanes.1 {
            // The band's value its whole height through, the sign of its own.
            let band: f32 = if all[index].y < 0 { -24.0 } else { 24.0 };
            assert!(
                lanes.0.iter().all(|&voxel| voxel == band.to_bits() as u64),
                "block {:?} is filled without a sample and with another value",
                all[index]
            );
            unsampled += 1;
        } else {
            sampled += 1;
            varied += usize::from(lanes.2 != voxel_core::storage::Compression::Uniform);
        }
        for (at, (lanes, scalar)) in lanes.0.iter().zip(&scalar.0).enumerate() {
            voxels += 1;
            if lanes != scalar {
                different += 1;
                first = first.or(Some((index, at, *lanes, *scalar)));
            }
        }
    }
    println!(
        "{voxels} voxels of {} blocks, {different} different; {sampled} sampled and {varied} of them not uniform, {unsampled} filled without a sample",
        all.len()
    );
    assert_eq!(voxels, 66 * 16 * 16 * 16);
    assert_eq!(different, 0, "the first voxel that differs: {first:?}");
    // The sixty-four went through the noise and none of them is one value
    // all through — a block of air or of rock as a whole would compare
    // nothing — and the two past the range are the blocks filled without one.
    assert_eq!((sampled, varied, unsampled), (64, 64, 2));
}
