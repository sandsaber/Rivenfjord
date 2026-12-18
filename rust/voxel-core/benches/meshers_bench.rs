//! Mesher benchmarks: the three builtin meshers on blocks of the demo's
//! fjord.
//!
//! Sibling benchmarks (deliberately split, keep in sync):
//! - `transvoxel_bench` — the kernel alone on a sphere, `build_regular_mesh`
//!   over a raw `f32` slice, at LOD 0 and without a buffer pool.
//! - `block_task_bench` — gather + mesh of a task, on a sphere.
//! - `generator_bench` — the generators that fill the blocks of this bench.
//! - this bench — [`VoxelMesher::build`], the call a mesh task makes: the
//!   mesher, the output it allocates, and for the transvoxel mesher the
//!   buffer pool a terrain gives it.
//!
//! Three groups, one per scenario:
//! - `meshers/blocky` — a 16³ block on a library of one cube model per color
//!   of the demo's palette. The demo has no model library: its objects are
//!   cubes in the colors `Lodge.palette()` lists (`demo/cabin/lodge.gd`).
//! - `meshers/cubes` — the same block in the color channel, greedy and simple.
//! - `meshers/transvoxel` — SDF16 blocks of levels 1 to 3, each filled by the
//!   fjord where its level's grid holds the coast and the slope above it.
//!
//! The blocks of the two first groups are level 0 at the coast under the
//! western ridge, with the ground in them and broken; matter takes the color
//! of the course of three voxels it lies in, as the walls of the cabin do.

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use std::sync::Arc;
use voxel_core::generators::base::{VoxelGenerator, VoxelQueryData};
use voxel_core::generators::fjord::Fjord;
use voxel_core::math::{Color8, Vector3i};
use voxel_core::meshers::blocky::bake::solid_cube_library;
use voxel_core::meshers::cubes::greedy::PADDING as CUBE_PADDING;
use voxel_core::meshers::cubes::ColorPalette;
use voxel_core::meshers::{
    BlockyMesher, CubesColorMode, CubesMesher, MeshArraysPool, MesherInput, MesherOutput,
    TransvoxelMesher, VoxelMesher,
};
use voxel_core::storage::{ChannelDepth, ChannelId, VoxelBuffer, VoxelFormat};

/// The side of a block: the size a terrain gives its data blocks.
const SIZE: i32 = 16;

/// The voxels of a block, the throughput unit.
const SIZE_VOXELS: u64 = 4096;

/// The seed the fjord resource of the demo starts with, and the one the tests
/// of `fjord.rs` take.
const FJORD_SEED: i32 = 731;

/// The palette of the demo in the order of `Lodge.palette()` (keep in sync):
/// air, then the nineteen colors the cabin is built of. Six of them are the
/// translucent panes of its windows, opaque to the blocky mesher, which has
/// no transparency here.
const LODGE_COLORS: [Color8; 20] = [
    Color8::new(0x00, 0x00, 0x00, 0x00),
    Color8::new(0x88, 0x41, 0x2c, 0xff),
    Color8::new(0xbe, 0x70, 0x41, 0xff),
    Color8::new(0x4b, 0x28, 0x24, 0xff),
    Color8::new(0xff, 0xe3, 0xac, 0xff),
    Color8::new(0xe9, 0x95, 0x37, 0xff),
    Color8::new(0xb7, 0x34, 0x27, 0xff),
    Color8::new(0xde, 0x4d, 0x2e, 0xff),
    Color8::new(0xc5, 0x3c, 0x29, 0xff),
    Color8::new(0x22, 0x32, 0x49, 0xff),
    Color8::new(0x30, 0x46, 0x61, 0xff),
    Color8::new(0x3e, 0x56, 0x71, 0xff),
    Color8::new(0x7c, 0x74, 0x72, 0xff),
    Color8::new(0xa0, 0x91, 0x82, 0xff),
    Color8::new(0x12, 0x62, 0x69, 0xff),
    Color8::new(0x20, 0x84, 0x83, 0xff),
    Color8::new(0xff, 0xca, 0x63, 0xbb),
    Color8::new(0xff, 0xb2, 0x36, 0xff),
    Color8::new(0x47, 0x82, 0x4a, 0xff),
    Color8::new(0xff, 0x82, 0x90, 0xff),
];

/// The height of a course of matter in voxels.
const COURSE: i32 = 3;

/// The block of level 0 the blocky and cubes meshers take.
const CUBE_BLOCK: Vector3i = Vector3i::new(-128, 0, -32);

/// The blocks of levels 1 to 3, each at its level's stride.
const LOD_BLOCKS: [(u8, Vector3i); 3] = [
    (1, Vector3i::new(-128, 0, -32)),
    (2, Vector3i::new(-128, 0, -128)),
    (3, Vector3i::new(-512, 0, -384)),
];

/// The palette of the demo for the cubes mesher.
fn lodge_palette() -> ColorPalette {
    let mut palette = ColorPalette::default();
    for (index, color) in LODGE_COLORS.iter().enumerate() {
        palette.set_color8(index as u8, *color);
    }
    palette
}

/// A block of `SIZE` with the padding a cube mesher needs, which the fjord
/// fills at level 0 and in which matter has its course's color in `channel`.
/// Returns the buffer and the origin of its first voxel.
fn colored_block(fjord: &Fjord, channel: usize) -> (VoxelBuffer, Vector3i) {
    let side = SIZE + 2 * CUBE_PADDING;
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(side));
    let origin = CUBE_BLOCK - Vector3i::splat(CUBE_PADDING);
    fjord.generate_block(VoxelQueryData {
        buffer: &mut buffer,
        origin_in_voxels: origin,
        lod: 0,
    });
    let sdf = ChannelId::Sdf.index();
    let courses = (LODGE_COLORS.len() as i32 - 1) as u64;
    for z in 0..side {
        for x in 0..side {
            for y in 0..side {
                let matter = buffer.get_voxel_f(x, y, z, sdf) < 0.0;
                let course = (origin.y + y).div_euclid(COURSE).rem_euclid(courses as i32);
                let id = if matter { 1 + course as u64 } else { 0 };
                buffer.set_voxel(id, x, y, z, channel);
            }
        }
    }
    (buffer, origin)
}

/// One build, as a mesh task makes it. Returns the vertex count, so that the
/// work is not left out.
fn build(mesher: &dyn VoxelMesher, input: &MesherInput<'_>) -> usize {
    let mut output = MesherOutput::default();
    mesher.build(&mut output, input);
    output.total_vertex_count()
}

/// The same with the buffer a terrain pools, which goes back to the pool once
/// the mesh is read: what a block costs a terrain at steady state.
fn build_pooled(
    mesher: &TransvoxelMesher,
    input: &MesherInput<'_>,
    pool: &MeshArraysPool,
) -> usize {
    let mut output = MesherOutput::default();
    mesher.build(&mut output, input);
    let vertices = output.total_vertex_count();
    if let Some(arrays) = output.take_first_transvoxel_arrays() {
        pool.release(arrays);
    }
    vertices
}

fn bench_blocky(c: &mut Criterion) {
    let colors: Vec<_> = LODGE_COLORS[1..]
        .iter()
        .map(|color| color.to_color())
        .collect();
    let mesher = BlockyMesher::new(Arc::new(solid_cube_library(&colors)));
    let (voxels, origin) = colored_block(&Fjord::new(FJORD_SEED), ChannelId::Type.index());
    let input = MesherInput::new(&voxels, origin, 0);
    let vertices = build(&mesher, &input);
    assert!(
        vertices > 1000,
        "the block gives the blocky mesher {vertices} vertices: too little is timed"
    );

    let mut group = c.benchmark_group("meshers/blocky");
    group.throughput(Throughput::Elements(SIZE_VOXELS));
    group.bench_function("lodge_library", |b| {
        b.iter(|| build(std::hint::black_box(&mesher), &input));
    });
    group.finish();
}

fn bench_cubes(c: &mut Criterion) {
    let (voxels, origin) = colored_block(&Fjord::new(FJORD_SEED), ChannelId::Color.index());
    let input = MesherInput::new(&voxels, origin, 0);

    let mut group = c.benchmark_group("meshers/cubes");
    group.throughput(Throughput::Elements(SIZE_VOXELS));
    for (name, greedy) in [("greedy", true), ("simple", false)] {
        let mesher = CubesMesher::new()
            .with_color_mode(CubesColorMode::Palette)
            .with_palette(lodge_palette())
            .with_greedy(greedy);
        let vertices = build(&mesher, &input);
        assert!(
            vertices > 1000,
            "the block gives the {name} cubes mesher {vertices} vertices: too little is timed"
        );
        group.bench_function(name, |b| {
            b.iter(|| build(std::hint::black_box(&mesher), &input));
        });
    }
    group.finish();
}

fn bench_transvoxel(c: &mut Criterion) {
    let fjord = Fjord::new(FJORD_SEED);
    let mesher = TransvoxelMesher::new();
    let pool = MeshArraysPool::new();
    let side = SIZE + (mesher.minimum_padding() + mesher.maximum_padding()) as i32;
    let sdf = ChannelId::Sdf.index();

    let mut group = c.benchmark_group("meshers/transvoxel");
    group.throughput(Throughput::Elements(SIZE_VOXELS));
    for &(lod, block) in &LOD_BLOCKS {
        // The stride of the level carries the padding into the same samples
        // the neighbours of the block give a mesh task.
        let origin = block - Vector3i::splat((1 << lod) * mesher.minimum_padding() as i32);
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(side));
        let mut format = VoxelFormat::new();
        format.depths[sdf] = ChannelDepth::Bit16;
        format.configure_buffer(&mut voxels);
        let result = fjord.generate_block(VoxelQueryData {
            buffer: &mut voxels,
            origin_in_voxels: origin,
            lod: lod.into(),
        });
        let input = MesherInput {
            mesh_arrays_pool: Some(&pool),
            ..MesherInput::new(&voxels, origin, lod)
        };
        let vertices = build_pooled(&mesher, &input, &pool);
        assert!(
            !result.max_lod_hint && !voxels.is_uniform(sdf) && vertices > 500,
            "the block of level {lod} gives {vertices} vertices: it has too little surface to time"
        );
        group.bench_with_input(
            BenchmarkId::from_parameter(format!("fjord_lod{lod}")),
            &input,
            |b, input| b.iter(|| build_pooled(&mesher, input, &pool)),
        );
    }
    group.finish();
}

criterion_group!(benches, bench_blocky, bench_cubes, bench_transvoxel);
criterion_main!(benches);
