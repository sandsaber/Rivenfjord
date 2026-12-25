//! End-to-end mesh-block-task benchmarks.
//!
//! Measures the realistic per-chunk cost at the level the terrain pipeline
//! actually drives: [`MeshBlockTask::run_meshing`] = generator gap-fill +
//! gather of a 3×3×3 data neighbourhood + mesher build, with the shared
//! [`MeshArraysPool`] the terrain core uses for steady-state buffer reuse.
//!
//! Sibling benchmarks (deliberate split, keep in sync):
//! - `transvoxel_bench` — the kernel only (`build_regular_mesh` on a raw
//!   slice): no gather, pool, or task layers.
//! - `mesh_block_bench` — all-resident data dispatched through the real
//!   `ThreadedTaskRunner`: paging throughput including task scheduling.
//! - this bench — raw worker scaling with generator gap-fill in the loop.
//! - `graph_bench` — the generator alone, on a graph that costs what one of
//!   a terrain's does. The generator of this bench is a sphere with no noise
//!   in it, and is still a third of the block (`block_task/parts`).
//!
//! Three groups:
//! - `block_task/single` — single-threaded gather+mesh of one block, on two
//!   sets of resident data. `sphere_16`: the centre block alone is resident,
//!   so the gather generates the rest of the padding. `sphere_16_halo`: the
//!   3×3×3 data blocks around it are resident, so the gather copies the whole
//!   padding. That is the block a terrain gives a task: it asks for the mesh
//!   of a block only once the data blocks around it are there. The rest of
//!   the group is of that kind, and a name ending in `_lod_hint` sets the
//!   hint a terrain of several levels gives the task of every one of its
//!   levels: `sphere_16_halo_lod_hint`; `sphere_r12_halo[_lod_hint]`, a
//!   sphere of radius 12 that crosses all six faces of its block;
//!   `fjord_16_halo[_lod_hint]`, a block of level 0 of the demo's fjord that
//!   its ground crosses; `fjord_16_dense_halo[_lod_hint]`, the block under
//!   it, all rock and no surface; and `padding_only[_lod_hint]`, a block of
//!   rock whose surface is half a voxel outside it, in the padding only. The
//!   names are those the record gives the last one, in
//!   `research/rd05-new-math/hypotheses/meshing-transition-raw-sign-typed.md`.
//! - `block_task/mt` — N worker threads meshing blocks round-robin from the
//!   in-bounds block range (asserting every task does real work), to show
//!   multi-threaded throughput scaling (the retired `rust/pilot` Wave-1 DoD:
//!   "time ~1/N, >1 core utilized").
//! - `block_task/parts` — one block of the `single` group taken apart on the
//!   centre block alone: the generator's share of it, and the whole gather it
//!   is part of.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use voxel_core::engine::MeshingDependency;
use voxel_core::generators::base::{GenResult, VoxelGenerator, VoxelQueryData};
use voxel_core::generators::fjord::Fjord;
use voxel_core::math::{Box3i, Vector3i};
use voxel_core::meshers::mesh_block_task::try_gather_voxels_cpu;
use voxel_core::meshers::{
    MeshArraysPool, MeshBlockKey, MeshBlockLocation, MeshBlockTask, MeshBlockTaskParams,
    TransvoxelMesher, VoxelMesher,
};
use voxel_core::storage::{
    ChannelDepth, ChannelId, SharedVoxelData, VoxelBuffer, VoxelData, VoxelDataBlock, VoxelFormat,
};
use voxel_core::tasks::Generating;
use voxel_core::terrain::lod_clipbox::bounds_in_lod_blocks;

/// Volume (in voxels) the bench data covers. Block range is derived from it
/// via the same helper the terrain uses, so bench positions can never drift
/// out of bounds (out-of-bounds tasks are silently dropped before gather and
/// would pollute the scaling numbers with no-op work).
fn volume_bounds(block_size: i32) -> Box3i {
    Box3i::new(
        Vector3i::splat(-block_size * 4),
        Vector3i::splat(block_size * 8),
    )
}

/// A generator that carves a sphere SDF out of an otherwise-solid block.
/// Cheap (no noise), deterministic, and exercises the transvoxel mesher with
/// real surface-crossing cells. The sphere is periodic: one per block-grid
/// cell, confined to each block's interior, so every in-bounds mesh block
/// contains the same surface and does identical meshing work.
struct SphereSdfGenerator {
    block_size: i32,
    radius: f32,
}

impl SphereSdfGenerator {
    /// A sphere of 35% of the block, which keeps it inside the block.
    fn new(block_size: i32) -> Self {
        Self {
            block_size,
            radius: block_size as f32 * 0.35,
        }
    }
}

impl VoxelGenerator for SphereSdfGenerator {
    fn generate_block(&self, input: VoxelQueryData<'_>) -> GenResult {
        let bs = self.block_size;
        let centre = bs as f32 * 0.5;
        let origin = input.origin_in_voxels;
        let channel = ChannelId::Sdf.index();
        let size = input.buffer.size();
        for z in 0..size.z {
            for x in 0..size.x {
                for y in 0..size.y {
                    // Block-local coordinates: the same sphere for every
                    // block of the grid, centred in each block.
                    let lx = (origin.x + x).rem_euclid(bs) as f32;
                    let ly = (origin.y + y).rem_euclid(bs) as f32;
                    let lz = (origin.z + z).rem_euclid(bs) as f32;
                    let dx = lx - centre;
                    let dy = ly - centre;
                    let dz = lz - centre;
                    let d = (dx * dx + dy * dy + dz * dz).sqrt() - self.radius;
                    input.buffer.set_voxel_f(d, x, y, z, channel);
                }
            }
        }
        GenResult::default()
    }
}

/// The SDF of the padding-only source at world `x`: the distance to a plane
/// half a voxel outside the −X side of the block at the origin, with the rock
/// on the negative side of it. The block is rock throughout and, its values
/// falling away from the plane, not of one value; the padding on that side is
/// air, so the surface of the block is in its padding only.
fn padding_plane_sdf(world_x: i32) -> f32 {
    -(world_x as f32 + 0.5)
}

/// The generator of the padding-only source: the same plane at the world
/// position of every voxel, for what no resident block holds.
struct PaddingPlaneGenerator;

impl VoxelGenerator for PaddingPlaneGenerator {
    fn generate_block(&self, input: VoxelQueryData<'_>) -> GenResult {
        let channel = ChannelId::Sdf.index();
        let origin_x = input.origin_in_voxels.x;
        let size = input.buffer.size();
        for z in 0..size.z {
            for x in 0..size.x {
                let d = padding_plane_sdf(origin_x + x);
                for y in 0..size.y {
                    input.buffer.set_voxel_f(d, x, y, z, channel);
                }
            }
        }
        GenResult::default()
    }
}

/// Which data blocks are resident before a task gathers a block.
#[derive(Clone, Copy)]
enum Resident {
    /// The centre block alone: every part of the padding that no block holds
    /// is left to the generator.
    Centre,
    /// The 3×3×3 data blocks around the centre: the gather copies the whole
    /// padding, as it does for a block of a terrain.
    Halo,
}

/// The radius, in voxels of the block, of the sphere that crosses all six
/// faces of a block of 16: its centre is 8 from each face and 13.9 from each
/// corner, so every face cuts the ball and the corners are left outside it.
/// The test `transvoxel_lod_hint_produces_transition_geometry` of
/// `meshers/builtin.rs` meshes it (`sphere_buffer(16, 12.0)`).
const CROSSING_SPHERE_RADIUS: f32 = 12.0;

/// The seed the fjord resource of the demo starts with, and the one the other
/// benches and the tests of `fjord.rs` take.
const FJORD_SEED: i32 = 731;

/// The block of level 0 the fjord benches mesh: the house pad at the origin
/// of the demo, whose ground is the lawn `Fjord::height` puts 12 above sea
/// level. The ground crosses the block and its four side faces, neither its
/// bottom nor its top: 1 088 of the 4 096 voxels are air and the other 2 688
/// are rock.
const FJORD_SURFACE_BLOCK: Vector3i = Vector3i::new(0, 0, 0);

/// The block under [`FJORD_SURFACE_BLOCK`]: all of it rock, and no surface in
/// the padding the task gathers with it either. Its values are not one — from
/// -24, where the fjord clips its field, up to -10 under the lawn — so it is
/// not a buffer of one value, only one without a surface.
const FJORD_DENSE_BLOCK: Vector3i = Vector3i::new(0, -1, 0);

/// The block the padding-only source meshes: the block at the origin, which
/// its plane leaves half a voxel outside on the −X side. Of one sign from its
/// first sample on, and not of one value; with air in the padding on that
/// side, so that the task gathers a buffer that is not uniform and has no
/// regular cell crossing.
const PADDING_ONLY_BLOCK: Vector3i = Vector3i::new(0, 0, 0);

/// One buffer of a block of the bench: the periodic generator's sphere of
/// `radius` for that block, in the format the bench began with.
fn sphere_block_buffer(block_size: i32, radius: f32) -> VoxelBuffer {
    let mut block_buf = VoxelBuffer::with_size(Vector3i::splat(block_size));
    let mut format = VoxelFormat::new();
    format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit16;
    format.configure_buffer(&mut block_buf);
    let centre = block_size as f32 * 0.5;
    for z in 0..block_size {
        for x in 0..block_size {
            for y in 0..block_size {
                let d = ((x as f32 - centre).powi(2)
                    + (y as f32 - centre).powi(2)
                    + (z as f32 - centre).powi(2))
                .sqrt()
                    - radius;
                block_buf.set_voxel_f(d, x, y, z, ChannelId::Sdf.index());
            }
        }
    }
    block_buf
}

/// What fills the data blocks of the bench, and the generator that fills what
/// no resident block holds.
enum Source {
    /// The periodic sphere of `radius` about the centre of every block, in
    /// 16-bit SDF.
    Sphere { block_size: i32, radius: f32 },
    /// A plane half a voxel outside the −X side of the block at the origin,
    /// in 16-bit SDF ([`padding_plane_sdf`]): the block is rock throughout,
    /// and the padding on that side is air.
    PaddingPlane { block_size: i32 },
    /// The fjord of the demo at level 0, in 32-bit SDF: the depth a terrain
    /// starts from when it is given no format (`resolve_core_format` in
    /// `voxel-gdext/src/terrain.rs`), which is the demo's. (`meshers_bench`
    /// takes the fjord in 16 bits.) No two blocks of it are alike, so a block
    /// is told by its position.
    Fjord { block_size: i32, fjord: Arc<Fjord> },
}

impl Source {
    /// The sphere of 35% of the block, which stays inside it: what the group
    /// began with.
    fn sphere(block_size: i32) -> Self {
        Self::Sphere {
            block_size,
            radius: SphereSdfGenerator::new(block_size).radius,
        }
    }

    /// The block at the origin with its surface half a voxel outside its −X
    /// side: the padding-only block of the group.
    fn padding_plane(block_size: i32) -> Self {
        Self::PaddingPlane { block_size }
    }

    fn block_size(&self) -> i32 {
        match self {
            Self::Sphere { block_size, .. } => *block_size,
            Self::PaddingPlane { block_size } => *block_size,
            Self::Fjord { block_size, .. } => *block_size,
        }
    }

    /// The format of the data of the bench.
    fn format(&self) -> VoxelFormat {
        let mut format = VoxelFormat::new();
        if let Self::Fjord { .. } = self {
            format.depths[ChannelId::Sdf.index()] = ChannelDepth::Bit32;
        }
        format
    }

    /// The generator a task is given, which fills what no resident block
    /// holds: a terrain gives its tasks the generator it loads with.
    fn generator(&self) -> Arc<dyn VoxelGenerator> {
        match self {
            Self::Sphere { block_size, radius } => {
                let generator = SphereSdfGenerator {
                    block_size: *block_size,
                    radius: *radius,
                };
                Arc::new(generator)
            }
            Self::PaddingPlane { .. } => Arc::new(PaddingPlaneGenerator),
            Self::Fjord { fjord, .. } => fjord.clone(),
        }
    }

    /// One data block at `position`, in the format of the bench. The fjord
    /// and the padding plane fill one at the origin of the block in voxels, a
    /// voxel a sample.
    fn block_buffer(&self, position: Vector3i) -> VoxelBuffer {
        match self {
            Self::Sphere { block_size, radius } => sphere_block_buffer(*block_size, *radius),
            Self::PaddingPlane { block_size } => {
                let block_size = *block_size;
                let mut block_buf = VoxelBuffer::with_size(Vector3i::splat(block_size));
                self.format().configure_buffer(&mut block_buf);
                let sdf = ChannelId::Sdf.index();
                for z in 0..block_size {
                    for x in 0..block_size {
                        let d = padding_plane_sdf(position.x * block_size + x);
                        for y in 0..block_size {
                            block_buf.set_voxel_f(d, x, y, z, sdf);
                        }
                    }
                }
                block_buf
            }
            Self::Fjord { block_size, fjord } => {
                let mut block_buf = VoxelBuffer::with_size(Vector3i::splat(*block_size));
                self.format().configure_buffer(&mut block_buf);
                fjord.generate_block(VoxelQueryData {
                    buffer: &mut block_buf,
                    origin_in_voxels: position * *block_size,
                    lod: 0,
                });
                block_buf
            }
        }
    }

    /// How many of the voxels of the data blocks at `positions` are air, an
    /// SDF of zero or more, and whether the blocks are all of one value.
    fn air(&self, positions: impl IntoIterator<Item = Vector3i>) -> (usize, bool) {
        let sdf = ChannelId::Sdf.index();
        let (mut air, mut one_value) = (0, true);
        for position in positions {
            let buffer = self.block_buffer(position);
            one_value &= buffer.is_uniform(sdf);
            let size = buffer.size();
            for z in 0..size.z {
                for x in 0..size.x {
                    for y in 0..size.y {
                        air += usize::from(buffer.get_voxel_f(x, y, z, sdf) >= 0.0);
                    }
                }
            }
        }
        (air, one_value)
    }
}

/// Build the data of the bench: the blocks `resident` names around `block`,
/// each holding what `source` fills it with. They are inserted populated and
/// edited, which makes them resident whatever the streaming mode says.
fn voxel_data(source: &Source, block: Vector3i, resident: Resident) -> VoxelData {
    let mut data = VoxelData::new();
    data.set_bounds(volume_bounds(source.block_size()));
    data.set_format(source.format());
    data.set_streaming_enabled(false);
    data.set_full_load_completed(true);
    let halo = Box3i::new(Vector3i::splat(-1), Vector3i::splat(3));
    let positions: Box<dyn Iterator<Item = Vector3i>> = match resident {
        Resident::Centre => Box::new(std::iter::once(block)),
        Resident::Halo => Box::new(halo.iter_cells_zxy().map(move |offset| block + offset)),
    };
    for position in positions {
        let mut data_block = VoxelDataBlock::with_voxels(source.block_buffer(position), 0);
        data_block.set_edited(true);
        assert!(
            data.try_set_block(position, data_block),
            "bench block {position:?} could not be made resident"
        );
    }
    data
}

/// The data of the sphere of 35% around the origin.
fn sphere_voxel_data(block_size: i32, resident: Resident) -> VoxelData {
    voxel_data(&Source::sphere(block_size), Vector3i::zero(), resident)
}

/// Build a `SharedVoxelData` holding that data, and a transvoxel meshing
/// dependency on the generator of the source.
fn setup(
    source: &Source,
    block: Vector3i,
    resident: Resident,
) -> (Arc<SharedVoxelData>, Arc<MeshingDependency>) {
    let shared = Arc::new(SharedVoxelData::new(voxel_data(source, block, resident)));
    let mesher: Arc<dyn VoxelMesher> = Arc::new(TransvoxelMesher::new());
    let meshing_dep = MeshingDependency::new(mesher, Some(source.generator()));
    (shared, meshing_dep)
}

/// The sphere data and dependency of the `mt` group.
fn sphere_setup(
    block_size: i32,
    resident: Resident,
) -> (Arc<SharedVoxelData>, Arc<MeshingDependency>) {
    setup(&Source::sphere(block_size), Vector3i::zero(), resident)
}

/// One full gather+mesh of one block, with the hint of a variable-LOD context
/// when `lod_hint`. Returns the vertex count so the compiler cannot elide the
/// work. The shared [`MeshArraysPool`] mirrors how the terrain core drives
/// tasks (steady-state buffer reuse). Panics if the task was dropped (out of
/// bounds).
fn mesh_one_block(
    data: &Arc<SharedVoxelData>,
    meshing_dep: &Arc<MeshingDependency>,
    pool: &Arc<MeshArraysPool>,
    pos: Vector3i,
    lod_hint: bool,
) -> usize {
    let mut task = MeshBlockTask::new(MeshBlockTaskParams {
        key: MeshBlockKey {
            location: MeshBlockLocation::new(pos, 0),
            revision: 0,
        },
        data: data.clone(),
        meshing_dependency: meshing_dep.clone(),
        collision_hint: false,
        lod_hint,
        mesh_arrays_pool: Some(pool.clone()),
    });
    task.run_meshing();
    let output = task.take_output().expect("task produced output");
    assert!(!output.dropped(), "bench block {pos:?} was dropped");
    let verts = output.upload().output().total_vertex_count();
    drop(output);
    verts
}

/// [`mesh_one_block`] on a block that must give a mesh: the bench must never
/// count a no-op task as a meshed block.
fn run_one_block(
    data: &Arc<SharedVoxelData>,
    meshing_dep: &Arc<MeshingDependency>,
    pool: &Arc<MeshArraysPool>,
    pos: Vector3i,
) -> usize {
    let verts = mesh_one_block(data, meshing_dep, pool, pos, false);
    assert!(verts > 0, "bench block {pos:?} produced no geometry");
    verts
}

fn bench_block_task_single(c: &mut Criterion) {
    let block_size = 16; // matches the default VoxelData block size
    let sphere = Source::sphere(block_size);
    let crossing = Source::Sphere {
        block_size,
        radius: CROSSING_SPHERE_RADIUS,
    };
    let fjord = Source::Fjord {
        block_size,
        fjord: Arc::new(Fjord::new(FJORD_SEED)),
    };
    // Confirm the fjord blocks are what they are named by: the surface block
    // has rock and air in it, and the dense block is all rock, and yet not of
    // one value.
    let voxels = (block_size as usize).pow(3);
    let (air, _) = fjord.air([FJORD_SURFACE_BLOCK]);
    assert!(
        (1..voxels).contains(&air),
        "the surface block of the fjord has {air} voxels of air in its {voxels}"
    );
    let (air, one_value) = fjord.air([FJORD_DENSE_BLOCK]);
    assert_eq!(air, 0, "the dense block of the fjord has air");
    assert!(!one_value, "the dense block of the fjord is of one value");

    let mut group = c.benchmark_group("block_task/single");
    // Throughput unit = voxels in one data block (the work one task does).
    group.throughput(Throughput::Elements((block_size as u64).pow(3)));
    let mut vertex_count = None;
    for (id, resident) in [
        ("sphere_16", Resident::Centre),
        ("sphere_16_halo", Resident::Halo),
    ] {
        let (data, meshing_dep) = sphere_setup(block_size, resident);
        let pool = Arc::new(MeshArraysPool::new());
        // Confirm the setup actually produces geometry before timing it
        // (also guards against future regressions that would drop the task),
        // and that the two sets of resident data give the same mesh: the
        // copied padding is what the generator gives.
        let verts = run_one_block(&data, &meshing_dep, &pool, Vector3i::zero());
        assert!(verts > 0, "bench setup produced no geometry");
        if let Some(first) = vertex_count {
            assert_eq!(verts, first, "{id} meshes another block than sphere_16");
        }
        vertex_count = Some(verts);

        group.bench_function(id, |b| {
            b.iter(|| {
                let n = run_one_block(&data, &meshing_dep, &pool, Vector3i::zero());
                std::hint::black_box(n);
            });
        });
    }

    // The block a terrain gives a task on the 3×3×3 resident data, with the
    // hint where the name says so. The sphere of 35% stays inside its block,
    // so its faces are of one sign: the hint costs its passes and adds no
    // vertex. A surface that crosses the faces of its block, as the ground of
    // a terrain's does, gives the transition cells their vertices.
    for (id, source, block, lod_hint, crosses) in [
        (
            "sphere_16_halo_lod_hint",
            &sphere,
            Vector3i::zero(),
            true,
            false,
        ),
        ("sphere_r12_halo", &crossing, Vector3i::zero(), false, true),
        (
            "sphere_r12_halo_lod_hint",
            &crossing,
            Vector3i::zero(),
            true,
            true,
        ),
        ("fjord_16_halo", &fjord, FJORD_SURFACE_BLOCK, false, true),
        (
            "fjord_16_halo_lod_hint",
            &fjord,
            FJORD_SURFACE_BLOCK,
            true,
            true,
        ),
    ] {
        let (data, meshing_dep) = setup(source, block, Resident::Halo);
        let pool = Arc::new(MeshArraysPool::new());
        // Confirm the block gives a mesh to time, and what the hint makes of
        // it.
        let plain = mesh_one_block(&data, &meshing_dep, &pool, block, false);
        let hinted = mesh_one_block(&data, &meshing_dep, &pool, block, true);
        assert!(
            plain > 0 && hinted > 0,
            "{id}: the block gives too little to time"
        );
        if crosses {
            assert!(
                hinted > plain,
                "{id}: the surface crosses the faces of the block, so the hint adds \
                 vertices: {hinted} against {plain}"
            );
        } else {
            assert_eq!(
                hinted, plain,
                "{id}: no face is crossed, so the hint adds no vertex"
            );
        }

        group.bench_function(id, |b| {
            b.iter(|| {
                let n = mesh_one_block(&data, &meshing_dep, &pool, block, lod_hint);
                std::hint::black_box(n);
            });
        });
    }

    // The dense block gives no mesh, and neither does the padding the task
    // gathers with it: what is timed is the task finding that out. A terrain
    // of several levels gives the task of such a block the hint too, so the
    // pair tells what the hint costs a block without a surface.
    let (data, meshing_dep) = setup(&fjord, FJORD_DENSE_BLOCK, Resident::Halo);
    let pool = Arc::new(MeshArraysPool::new());
    for lod_hint in [false, true] {
        let verts = mesh_one_block(&data, &meshing_dep, &pool, FJORD_DENSE_BLOCK, lod_hint);
        assert_eq!(
            verts, 0,
            "the dense block of the fjord gives {verts} vertices with the hint set to {lod_hint}"
        );
    }
    for (id, lod_hint) in [
        ("fjord_16_dense_halo", false),
        ("fjord_16_dense_halo_lod_hint", true),
    ] {
        group.bench_function(id, |b| {
            b.iter(|| {
                let n = mesh_one_block(&data, &meshing_dep, &pool, FJORD_DENSE_BLOCK, lod_hint);
                std::hint::black_box(n);
            });
        });
    }

    // The padding-only block: rock throughout, with its surface half a voxel
    // outside its −X side, in the padding the task gathers with it. Its
    // regular mesh is empty and none of its transition cells crosses, so the
    // hint adds no vertex: the pair tells what the hint costs a block whose
    // surface is in the padding only.
    let padding_only = Source::padding_plane(block_size);
    let (air, one_value) = padding_only.air([PADDING_ONLY_BLOCK]);
    assert_eq!(air, 0, "the padding-only block has air in it");
    assert!(!one_value, "the padding-only block is of one value");
    let (air, _) = padding_only.air([PADDING_ONLY_BLOCK + Vector3i::new(-1, 0, 0)]);
    assert_eq!(
        air, voxels,
        "the block past the plane of the padding-only block is not all air"
    );
    let (data, meshing_dep) = setup(&padding_only, PADDING_ONLY_BLOCK, Resident::Halo);
    let pool = Arc::new(MeshArraysPool::new());
    for lod_hint in [false, true] {
        let verts = mesh_one_block(&data, &meshing_dep, &pool, PADDING_ONLY_BLOCK, lod_hint);
        assert_eq!(
            verts, 0,
            "the padding-only block gives {verts} vertices with the hint set to {lod_hint}"
        );
    }
    for (id, lod_hint) in [("padding_only", false), ("padding_only_lod_hint", true)] {
        group.bench_function(id, |b| {
            b.iter(|| {
                let n = mesh_one_block(&data, &meshing_dep, &pool, PADDING_ONLY_BLOCK, lod_hint);
                std::hint::black_box(n);
            });
        });
    }
    group.finish();
}

/// Multi-threaded scaling: spawn `n_threads` scoped threads meshing
/// `blocks_per_thread` blocks each, round-robin over the in-bounds block
/// positions. We measure wall-clock time for the whole batch and report
/// throughput as blocks/sec — the "does it scale past one core?" check.
///
/// Candidates are inset one block from the volume faces (so no neighbour is
/// clipped by bounds) and exclude the 3×3×3 neighbourhood of the resident
/// origin block. Every task generates the same padded volume, split across
/// the center and 26 neighbouring regions. Only the samples inside that
/// volume are generated, including at the edges and corners.
fn bench_block_task_mt(c: &mut Criterion) {
    let block_size = 16;
    let (data, meshing_dep) = sphere_setup(block_size, Resident::Centre);
    let pool = Arc::new(MeshArraysPool::new());

    let blocks_in_bounds =
        bounds_in_lod_blocks(volume_bounds(block_size), block_size, 0).expect("valid bounds");
    let candidates: Vec<Vector3i> = blocks_in_bounds
        .padded(-1)
        .iter_cells_zxy()
        .filter(|p| p.x.abs() > 1 || p.y.abs() > 1 || p.z.abs() > 1)
        .collect();
    const BLOCKS_PER_THREAD: usize = 16;
    assert!(
        candidates.len() >= 8 * BLOCKS_PER_THREAD,
        "not enough in-bounds block positions for 8 threads (got {})",
        candidates.len()
    );

    let mut group = c.benchmark_group("block_task/mt");
    group.sample_size(10);

    for &n_threads in &[1usize, 2, 4, 8] {
        let total_blocks = (n_threads * BLOCKS_PER_THREAD) as u64;
        group.throughput(Throughput::Elements(total_blocks));
        group.bench_with_input(
            BenchmarkId::from_parameter(format!("{n_threads}_threads")),
            &n_threads,
            |b, &n_threads| {
                b.iter(|| {
                    let counter = Arc::new(AtomicUsize::new(0));
                    let total = n_threads * BLOCKS_PER_THREAD;
                    std::thread::scope(|s| {
                        for t in 0..n_threads {
                            let data = data.clone();
                            let dep = meshing_dep.clone();
                            let pool = pool.clone();
                            let counter = counter.clone();
                            let positions = &candidates;
                            s.spawn(move || {
                                // Round-robin over the shared position list so
                                // neighbouring positions (and any locality)
                                // spread evenly across threads.
                                let mut i = t;
                                while i < total {
                                    let pos = positions[i];
                                    let n = run_one_block(&data, &dep, &pool, pos);
                                    counter.fetch_add(n, Ordering::Relaxed);
                                    i += n_threads;
                                }
                            });
                        }
                    });
                    std::hint::black_box(counter.load(Ordering::Relaxed));
                });
            },
        );
    }
    group.finish();
}

/// Fill one region of the padding the way the task does: in a scratch buffer,
/// reset and configured before every call, from which the task then copies
/// the channels into the padded buffer.
fn generate_region(
    generator: &dyn VoxelGenerator,
    format: &VoxelFormat,
    region: Box3i,
    origin_in_voxels: Vector3i,
    scratch: &mut VoxelBuffer,
) {
    scratch.create(region.size);
    format.configure_buffer(scratch);
    let _generating = Generating::start();
    generator.generate_block(VoxelQueryData {
        buffer: scratch,
        origin_in_voxels,
        lod: 0,
    });
}

/// The regions of a resident block's padded buffer that the gather leaves to
/// the generator, each with the origin it is generated at: one per neighbour
/// of the 3×3×3 data blocks around the block, clipped to the padded buffer and
/// in the order the task visits them. The block is at the origin of LOD 0,
/// where a voxel is a sample. The transvoxel mesher pads a block by one sample
/// below and two above each axis, so the 26 neighbours of a 16³ block fill
/// 19³ − 16³ voxels of its padded buffer.
fn generated_regions(
    block_size: i32,
    min_padding: i32,
    max_padding: i32,
) -> Vec<(Box3i, Vector3i)> {
    let padded = Vector3i::splat(block_size + min_padding + max_padding);
    let padding = Vector3i::splat(min_padding);
    Box3i::new(Vector3i::splat(-1), Vector3i::splat(3))
        .iter_cells_zxy()
        .filter(|offset| *offset != Vector3i::zero())
        .filter_map(|offset| {
            let region = Box3i::new(offset * block_size + padding, Vector3i::splat(block_size))
                .clipped(Box3i::new(Vector3i::zero(), padded));
            (!region.is_empty()).then(|| (region, region.position - padding))
        })
        .collect()
}

/// One block of the `single` group taken apart, on its data and generator.
///
/// [`MeshBlockTask::run_meshing`] gathers a padded buffer — the resident
/// centre copied, every part of the padding that no block holds generated —,
/// builds the mesh from it and hands the output out. So:
///
/// - `generate_16` is the generator alone, on the regions the gather leaves
///   to it, each in the scratch buffer the task resets per region.
/// - `gather_16` is the padded buffer assembled: the centre copied, those
///   regions generated and copied in. `generate_16` is the generator's share
///   of it.
///
/// A block is `gather_16` + the mesher's kernel (`transvoxel_bench` times
/// that alone) + the output.
///
/// The gather is timed through [`try_gather_voxels_cpu`], which does what the
/// task's gather does. It takes a `VoxelData`: the read locks the task takes
/// on the shared handle around that work are not in the part.
fn bench_block_task_parts(c: &mut Criterion) {
    let block_size = 16;
    let data = sphere_voxel_data(block_size, Resident::Centre);
    let format = data.format();
    let generator = SphereSdfGenerator::new(block_size);
    let mesher = TransvoxelMesher::new();
    let padding = |value: u32| i32::try_from(value).expect("mesher padding fits an i32");
    let min_padding = padding(mesher.minimum_padding());
    let max_padding = padding(mesher.maximum_padding());
    let channels_mask = mesher.used_channels_mask();
    let regions = generated_regions(block_size, min_padding, max_padding);

    // Confirm the parts are the block's before timing them: the regions are
    // all of the padding outside the centre, and generated one by one they
    // give what the gather does.
    let generated_voxels: i64 = regions
        .iter()
        .map(|(region, _)| {
            i64::from(region.size.x) * i64::from(region.size.y) * i64::from(region.size.z)
        })
        .sum();
    let padded = i64::from(block_size + min_padding + max_padding);
    assert_eq!(
        generated_voxels,
        padded.pow(3) - i64::from(block_size).pow(3),
        "the regions are not exactly the padding of the block"
    );
    let mut gathered = VoxelBuffer::with_size(Vector3i::zero());
    try_gather_voxels_cpu(
        &mut gathered,
        min_padding,
        max_padding,
        channels_mask,
        Some(&generator),
        &data,
        0,
        Vector3i::zero(),
    )
    .expect("bench block is in bounds");
    assert_eq!(
        gathered.size(),
        Vector3i::splat(block_size + min_padding + max_padding),
        "the gather did not pad the block as the mesher asks"
    );
    let mut scratch = VoxelBuffer::with_size(Vector3i::zero());
    for (region, origin_in_voxels) in &regions {
        generate_region(
            &generator,
            &format,
            *region,
            *origin_in_voxels,
            &mut scratch,
        );
        for p in region.iter_cells_zxy() {
            let local = p - region.position;
            assert_eq!(
                scratch.get_voxel(local.x, local.y, local.z, ChannelId::Sdf.index()),
                gathered.get_voxel(p.x, p.y, p.z, ChannelId::Sdf.index()),
                "region {region:?} generated alone differs from the gathered one"
            );
        }
    }

    let mut group = c.benchmark_group("block_task/parts");
    group.bench_function("generate_16", |b| {
        b.iter(|| {
            // One scratch for every region, as the task keeps one.
            let mut scratch = VoxelBuffer::with_size(Vector3i::zero());
            for (region, origin_in_voxels) in &regions {
                generate_region(
                    &generator,
                    &format,
                    *region,
                    *origin_in_voxels,
                    &mut scratch,
                );
            }
            std::hint::black_box(&scratch);
        });
    });
    group.bench_function("gather_16", |b| {
        b.iter(|| {
            let mut voxels = VoxelBuffer::with_size(Vector3i::zero());
            try_gather_voxels_cpu(
                &mut voxels,
                min_padding,
                max_padding,
                channels_mask,
                Some(&generator),
                &data,
                0,
                Vector3i::zero(),
            )
            .expect("bench block is in bounds");
            std::hint::black_box(&voxels);
        });
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_block_task_single,
    bench_block_task_mt,
    bench_block_task_parts
);
criterion_main!(benches);
