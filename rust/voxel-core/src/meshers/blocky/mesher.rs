//! Blocky meshing core: `BlockyArrays`, face-visibility helpers, and the
//! `generate_mesh` template instantiated over voxel-type.
//!
//! Ported from `meshers/blocky/voxel_mesher_blocky.{h,cpp}` — the visibility
//! helpers (lines ~133–166 of the header) and the `generate_mesh` template
//! (lines ~41–480 of the .cpp). The Godot binding configures this code through
//! `VoxelMesherBlocky`.
//!
//! ## Indexing convention
//! ZXY with Y innermost: `index = y + sy*(x + sx*z)`, where `s*` are the block
//! dimensions. This matches the cubes mesher and the C++ `generate_mesh`.
//!
//! ## Data layout
//! The block must be padded by 1 voxel on every side (`PADDING = 1`); the mesher
//! iterates the interior `[1, size-PADDING)`, with every neighbor within that
//! one-voxel padding.
#![allow(clippy::needless_range_loop, clippy::collapsible_if)]

use crate::constants::cube_tables::{
    Corner, Edge, Side, CORNER_POSITION, EDGE_CORNERS, OPPOSITE_SIDE, SIDE_CORNERS, SIDE_EDGES,
    SIDE_NORMALS,
};
use crate::math::conv::vec3i_to_vec3f;
use crate::math::vector3::math::length_squared;
use crate::math::{Color, Vector2f, Vector3f, Vector3i};
use crate::meshers::blocky::baked_library::{BakedLibrary, BakedModel, AIR_ID, NULL_FLUID_INDEX};
use crate::meshers::blocky::fluid::{self, FluidTop, LATERAL_TOP_CORNERS};
use crate::meshers::blocky::{BakedFluid, TintSampler};

/// Padding (in voxels) the mesher requires on every side of the block.
pub const PADDING: i32 = 1;

/// Default AO darkness used by the C++ `Parameters` struct (`0.8`).
pub const DEFAULT_BAKED_OCCLUSION_DARKNESS: f32 = 0.8;

/// Per-material mesh output of the blocky mesher. Parallel `Vec`s of vertex
/// attributes + an index buffer (mirrors `CubesArrays`, plus tangents to match
/// the C++ `VoxelMesherBlocky::Arrays`).
#[derive(Debug, Default, Clone)]
pub struct BlockyArrays {
    pub positions: Vec<Vector3f>,
    pub normals: Vec<Vector3f>,
    pub uvs: Vec<Vector2f>,
    pub colors: Vec<Color>,
    pub indices: Vec<i32>,
    pub tangents: Vec<f32>,
}

impl BlockyArrays {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.positions.clear();
        self.normals.clear();
        self.uvs.clear();
        self.colors.clear();
        self.indices.clear();
        self.tangents.clear();
    }

    /// Vertex count (from the positions buffer).
    pub fn vertex_count(&self) -> usize {
        self.positions.len()
    }
}

// ---------------------------------------------------------------------------
// Visibility helpers (header `voxel_mesher_blocky.h`, lines ~133–166)
// ---------------------------------------------------------------------------

/// `contributes_to_ao` — whether voxel `voxel_id`'s neighbors count it as an
/// AO occluder. Out-of-range ids are treated as AO contributors (matches C++).
#[inline]
pub fn contributes_to_ao(lib: &BakedLibrary, voxel_id: u32) -> bool {
    if (voxel_id as usize) < lib.models.len() {
        lib.models[voxel_id as usize].contributes_to_ao
    } else {
        true
    }
}

/// `is_face_visible_regardless_of_shape` — visibility that depends only on the
/// neighbor's metadata, not its baked shape.
#[inline]
pub fn is_face_visible_regardless_of_shape(vt: &BakedModel, other_vt: &BakedModel) -> bool {
    // TODO Maybe we could get rid of `empty` here and instead set
    // `culls_neighbors` to false during baking.
    other_vt.empty
        || (other_vt.transparency_index > vt.transparency_index)
        || !other_vt.culls_neighbors
}

/// `is_face_visible_according_to_shape` — shape-based visibility using the
/// side-pattern occlusion matrix. Does not account for the "regardless of
/// shape" factors.
#[inline]
pub fn is_face_visible_according_to_shape(
    lib: &BakedLibrary,
    vt: &BakedModel,
    other_vt: &BakedModel,
    side: i32,
) -> bool {
    let ai = vt.model.side_pattern_indices[side as usize];
    let bi = other_vt.model.side_pattern_indices[OPPOSITE_SIDE[side as usize] as usize];
    // Patterns are not the same, and B does not occlude A.
    (ai != bi) && !lib.get_side_pattern_occlusion(bi, ai)
}

/// `is_face_visible` — combine both visibility checks. Returns `true` if the
/// face on `side` of `vt` is visible against neighbor `other_voxel_id`.
#[inline]
pub fn is_face_visible(
    lib: &BakedLibrary,
    vt: &BakedModel,
    other_voxel_id: u32,
    side: i32,
) -> bool {
    if (other_voxel_id as usize) < lib.models.len() {
        let other_vt = &lib.models[other_voxel_id as usize];
        if is_face_visible_regardless_of_shape(vt, other_vt) {
            true
        } else {
            is_face_visible_according_to_shape(lib, vt, other_vt, side)
        }
    } else {
        // Invalid voxels are treated like air.
        true
    }
}

// ---------------------------------------------------------------------------
// AO helpers
// ---------------------------------------------------------------------------

/// Component-wise color multiply (the C++ `Color::operator*`). Used for
/// `Color(gs,gs,gs) * modulate_color` in the AO path.
#[inline]
fn color_mul(a: Color, b: Color) -> Color {
    Color::new(a.r * b.r, a.g * b.g, a.b * b.b, a.a * b.a)
}

/// Compute the 8-entry `shaded_corner` array for one face. Ported verbatim
/// from the `bake_occlusion` block in `generate_mesh`. `read_voxel` returns the
/// voxel id at a linear buffer index (so the helper is generic over `T`).
fn compute_shaded_corner<F>(
    side: usize,
    library: &BakedLibrary,
    edge_neighbor_lut: &[i32; Edge::COUNT],
    corner_neighbor_lut: &[i32; Corner::COUNT],
    read_voxel: F,
) -> [u8; 8]
where
    F: Fn(i32) -> u16,
{
    let mut shaded_corner = [0u8; 8];

    // Edges first: each edge neighbor increments its two corners.
    for j in 0..4usize {
        let edge = SIDE_EDGES[side][j];
        let edge_neighbor_id = read_voxel(edge_neighbor_lut[edge]);
        if contributes_to_ao(library, edge_neighbor_id as u32) {
            let c0 = EDGE_CORNERS[edge][0];
            let c1 = EDGE_CORNERS[edge][1];
            shaded_corner[c0] += 1;
            shaded_corner[c1] += 1;
        }
    }
    // Corners: if two edges already cover this corner, treat as fully shaded
    // (3); otherwise add the corner neighbor.
    for j in 0..4usize {
        let corner = SIDE_CORNERS[side][j];
        if shaded_corner[corner] == 2 {
            shaded_corner[corner] = 3;
        } else {
            let corner_neighbor_id = read_voxel(corner_neighbor_lut[corner]);
            if contributes_to_ao(library, corner_neighbor_id as u32) {
                shaded_corner[corner] += 1;
            }
        }
    }

    shaded_corner
}

// ---------------------------------------------------------------------------
// generate_mesh
// ---------------------------------------------------------------------------

/// Build neighbor-offset lookup tables (in linear-index units) from the block
/// dimensions. Matches the `*_neighbor_lut` construction at the top of the C++
/// `generate_mesh`.
fn build_neighbor_luts(
    row_size: i32,
    deck_size: i32,
    side_neighbor_lut: &mut [i32; Side::COUNT],
    edge_neighbor_lut: &mut [i32; Edge::COUNT],
    corner_neighbor_lut: &mut [i32; Corner::COUNT],
) {
    // The C++ Side enum used here matches our `Side` discriminants:
    //   Left=0 (+X), Right=1 (-X), Bottom=2 (-Y), Top=3 (+Y), Back=4 (-Z), Front=5 (+Z)
    side_neighbor_lut[Side::Left as usize] = row_size; // +X
    side_neighbor_lut[Side::Right as usize] = -row_size; // -X
    side_neighbor_lut[Side::Back as usize] = -deck_size; // -Z
    side_neighbor_lut[Side::Front as usize] = deck_size; // +Z
    side_neighbor_lut[Side::Bottom as usize] = -1; // -Y
    side_neighbor_lut[Side::Top as usize] = 1; // +Y

    // Edges are sums of the two incident side offsets.
    edge_neighbor_lut[Edge::BottomBack as usize] =
        side_neighbor_lut[Side::Bottom as usize] + side_neighbor_lut[Side::Back as usize];
    edge_neighbor_lut[Edge::BottomFront as usize] =
        side_neighbor_lut[Side::Bottom as usize] + side_neighbor_lut[Side::Front as usize];
    edge_neighbor_lut[Edge::BottomLeft as usize] =
        side_neighbor_lut[Side::Bottom as usize] + side_neighbor_lut[Side::Left as usize];
    edge_neighbor_lut[Edge::BottomRight as usize] =
        side_neighbor_lut[Side::Bottom as usize] + side_neighbor_lut[Side::Right as usize];
    edge_neighbor_lut[Edge::BackLeft as usize] =
        side_neighbor_lut[Side::Back as usize] + side_neighbor_lut[Side::Left as usize];
    edge_neighbor_lut[Edge::BackRight as usize] =
        side_neighbor_lut[Side::Back as usize] + side_neighbor_lut[Side::Right as usize];
    edge_neighbor_lut[Edge::FrontLeft as usize] =
        side_neighbor_lut[Side::Front as usize] + side_neighbor_lut[Side::Left as usize];
    edge_neighbor_lut[Edge::FrontRight as usize] =
        side_neighbor_lut[Side::Front as usize] + side_neighbor_lut[Side::Right as usize];
    edge_neighbor_lut[Edge::TopBack as usize] =
        side_neighbor_lut[Side::Top as usize] + side_neighbor_lut[Side::Back as usize];
    edge_neighbor_lut[Edge::TopFront as usize] =
        side_neighbor_lut[Side::Top as usize] + side_neighbor_lut[Side::Front as usize];
    edge_neighbor_lut[Edge::TopLeft as usize] =
        side_neighbor_lut[Side::Top as usize] + side_neighbor_lut[Side::Left as usize];
    edge_neighbor_lut[Edge::TopRight as usize] =
        side_neighbor_lut[Side::Top as usize] + side_neighbor_lut[Side::Right as usize];

    // Corners are sums of the three incident side offsets.
    corner_neighbor_lut[Corner::BottomBackLeft as usize] = side_neighbor_lut[Side::Bottom as usize]
        + side_neighbor_lut[Side::Back as usize]
        + side_neighbor_lut[Side::Left as usize];
    corner_neighbor_lut[Corner::BottomBackRight as usize] = side_neighbor_lut
        [Side::Bottom as usize]
        + side_neighbor_lut[Side::Back as usize]
        + side_neighbor_lut[Side::Right as usize];
    corner_neighbor_lut[Corner::BottomFrontRight as usize] = side_neighbor_lut
        [Side::Bottom as usize]
        + side_neighbor_lut[Side::Front as usize]
        + side_neighbor_lut[Side::Right as usize];
    corner_neighbor_lut[Corner::BottomFrontLeft as usize] = side_neighbor_lut
        [Side::Bottom as usize]
        + side_neighbor_lut[Side::Front as usize]
        + side_neighbor_lut[Side::Left as usize];
    corner_neighbor_lut[Corner::TopBackLeft as usize] = side_neighbor_lut[Side::Top as usize]
        + side_neighbor_lut[Side::Back as usize]
        + side_neighbor_lut[Side::Left as usize];
    corner_neighbor_lut[Corner::TopBackRight as usize] = side_neighbor_lut[Side::Top as usize]
        + side_neighbor_lut[Side::Back as usize]
        + side_neighbor_lut[Side::Right as usize];
    corner_neighbor_lut[Corner::TopFrontRight as usize] = side_neighbor_lut[Side::Top as usize]
        + side_neighbor_lut[Side::Front as usize]
        + side_neighbor_lut[Side::Right as usize];
    corner_neighbor_lut[Corner::TopFrontLeft as usize] = side_neighbor_lut[Side::Top as usize]
        + side_neighbor_lut[Side::Front as usize]
        + side_neighbor_lut[Side::Left as usize];
}

fn append_collision_geometry(
    out: &mut BlockyArrays,
    positions: &[Vector3f],
    indices: &[i32],
    offset: Vector3f,
) {
    let index_offset = out.positions.len() as i32;
    out.positions
        .extend(positions.iter().map(|position| *position + offset));
    out.indices
        .extend(indices.iter().map(|index| index_offset + *index));
}

#[derive(Clone, Copy)]
struct FaceShading {
    corners: [u8; 8],
    darkness: f32,
}

fn append_face_colors(
    colors: &mut Vec<Color>,
    side: usize,
    positions: &[Vector3f],
    modulate_color: Color,
    shade: Option<FaceShading>,
) {
    let Some(shade) = shade else {
        colors.resize(colors.len() + positions.len(), modulate_color);
        return;
    };
    colors.extend(positions.iter().map(|position| {
        let mut occlusion = 0.0f32;
        for corner in SIDE_CORNERS[side] {
            if shade.corners[corner] != 0 {
                let delta = CORNER_POSITION[corner] - *position;
                let weight = (1.0 - length_squared(delta)).max(0.0);
                occlusion =
                    occlusion.max(shade.darkness * f32::from(shade.corners[corner]) * weight);
            }
        }
        let light = 1.0 - occlusion;
        color_mul(Color::new(light, light, light, 1.0), modulate_color)
    }));
}

fn append_fluid_mesh(
    arrays: &mut BlockyArrays,
    fluid: &BakedFluid,
    visible_sides: u32,
    top: Option<FluidTop>,
    pos: Vector3f,
    modulate_color: Color,
    get_face_shading: impl Fn(usize) -> Option<FaceShading>,
) {
    let top_side = Side::Top as usize;
    let bottom_side = Side::Bottom as usize;
    // Emit the inside top quad after all voxel-boundary faces.
    let mut faces = visible_sides & !(1 << top_side);
    if top.is_some() {
        faces |= 1 << Side::COUNT;
    }

    while faces != 0 {
        let next = faces.trailing_zeros() as usize;
        let side = if next == Side::COUNT { top_side } else { next };
        faces &= faces - 1;
        let face = &fluid.side_surfaces[side];
        let Ok(mut positions) = <[Vector3f; 4]>::try_from(face.positions.as_slice()) else {
            continue;
        };
        let mut indices = face.indices.as_slice();
        let mut uv = fluid::side_uv(side);
        let mut shade = None;
        if side == top_side {
            // The top plays the flow animation and uses the same upward
            // normal everywhere. Like other inside geometry, it skips AO.
            if let Some(top) = &top {
                for (vertex, height) in positions.iter_mut().zip(top.heights) {
                    vertex.y = height;
                }
                uv = top.uv();
                if top.transpose_triangles() {
                    indices = &[0, 3, 1, 1, 3, 2];
                }
            }
        } else {
            if side != bottom_side {
                if let Some(top) = &top {
                    let [first, second] = LATERAL_TOP_CORNERS[side];
                    positions[2].y = top.heights[first];
                    positions[3].y = top.heights[second];
                }
            }
            shade = get_face_shading(side);
        }

        let index_offset = arrays.positions.len() as i32;
        arrays
            .positions
            .extend(positions.map(|vertex| vertex + pos));
        arrays.normals.resize(
            arrays.normals.len() + positions.len(),
            vec3i_to_vec3f(SIDE_NORMALS[side]),
        );
        arrays.uvs.resize(arrays.uvs.len() + positions.len(), uv);
        arrays.tangents.extend_from_slice(&face.tangents);
        append_face_colors(&mut arrays.colors, side, &positions, modulate_color, shade);
        arrays
            .indices
            .extend(indices.iter().map(|i| index_offset + i));
    }
}

/// The core blocky meshing algorithm. Ported from the C++ `generate_mesh<T>`
/// template with baked solid geometry, procedural fluids, face culling and AO.
///
/// * `out` — one [`BlockyArrays`] per material index (sized to
///   `library.indexed_materials_count`, or at least 1).
/// * `type_buffer` — flat voxel-id channel, ZXY layout, padded by [`PADDING`]
///   on every side.
/// * `block_size` — full (padded) block dimensions.
/// * `bake_occlusion` — if true, darkens vertices based on neighbor occupancy
///   (the 0fps-style corner AO).
/// * `baked_occlusion_darkness` — AO strength (C++ default `0.8`).
pub fn generate_mesh<T>(
    out: &mut [BlockyArrays],
    type_buffer: &[T],
    block_size: Vector3i,
    library: &BakedLibrary,
    bake_occlusion: bool,
    baked_occlusion_darkness: f32,
) where
    T: Copy + Into<u16>,
{
    generate_mesh_tinted(
        out,
        None,
        type_buffer,
        block_size,
        library,
        bake_occlusion,
        baked_occlusion_darkness,
        &TintSampler::NONE,
    );
}

pub fn generate_mesh_with_collision<T>(
    out: &mut [BlockyArrays],
    collision_out: &mut BlockyArrays,
    type_buffer: &[T],
    block_size: Vector3i,
    library: &BakedLibrary,
    bake_occlusion: bool,
    baked_occlusion_darkness: f32,
) where
    T: Copy + Into<u16>,
{
    generate_mesh_tinted(
        out,
        Some(collision_out),
        type_buffer,
        block_size,
        library,
        bake_occlusion,
        baked_occlusion_darkness,
        &TintSampler::NONE,
    );
}

/// [`generate_mesh`], which also fills `collision_out` when it is given, and
/// multiplies the color of each model by what `tint` gives at its voxel.
/// With [`TintSampler::NONE`] the colors are those of the models.
#[allow(clippy::too_many_arguments)] // mirrors the mesher + library config surface
pub fn generate_mesh_tinted<T>(
    out: &mut [BlockyArrays],
    mut collision_out: Option<&mut BlockyArrays>,
    type_buffer: &[T],
    block_size: Vector3i,
    library: &BakedLibrary,
    bake_occlusion: bool,
    baked_occlusion_darkness: f32,
    tint: &TintSampler,
) where
    T: Copy + Into<u16>,
{
    assert!(
        block_size.x >= 2 * PADDING && block_size.y >= 2 * PADDING && block_size.z >= 2 * PADDING,
        "block too small for padding"
    );

    let row_size = block_size.y;
    let deck_size = block_size.x * row_size;

    // Data must be padded, hence the off-by-one.
    let min = Vector3i::new(PADDING, PADDING, PADDING);
    let max = block_size - Vector3i::new(PADDING, PADDING, PADDING);

    let mut side_neighbor_lut = [0i32; Side::COUNT];
    let mut edge_neighbor_lut = [0i32; Edge::COUNT];
    let mut corner_neighbor_lut = [0i32; Corner::COUNT];
    build_neighbor_luts(
        row_size,
        deck_size,
        &mut side_neighbor_lut,
        &mut edge_neighbor_lut,
        &mut corner_neighbor_lut,
    );
    let occlusion_darkness = (baked_occlusion_darkness / 3.0).clamp(0.0, 1.0);

    // ZXY iteration, Y innermost.
    for z in min.z..max.z {
        for x in min.x..max.x {
            for y in min.y..max.y {
                let voxel_index = (y + x * row_size + z * deck_size) as usize;
                let voxel_id: u16 = type_buffer[voxel_index].into();

                // Air / unknown voxels produce nothing.
                if voxel_id == AIR_ID || !library.has_model(voxel_id as u32) {
                    continue;
                }

                let voxel = &library.models[voxel_id as usize];

                let model = &voxel.model;
                let read_voxel =
                    |offset| type_buffer[(voxel_index as i32 + offset) as usize].into();
                let get_face_shading = |side| {
                    bake_occlusion.then(|| FaceShading {
                        corners: compute_shaded_corner(
                            side,
                            library,
                            &edge_neighbor_lut,
                            &corner_neighbor_lut,
                            read_voxel,
                        ),
                        darkness: occlusion_darkness,
                    })
                };

                // ---- Visibility of sides ----
                let mut visible_sides_mask: u32 = 0;
                for (side, &offset) in side_neighbor_lut.iter().enumerate() {
                    if (model.empty_sides_mask & (1 << side)) != 0 {
                        // This side is empty.
                        continue;
                    }

                    let neighbor_voxel_id = read_voxel(offset);
                    if is_face_visible(library, voxel, u32::from(neighbor_voxel_id), side as i32) {
                        visible_sides_mask |= 1 << side;
                    }
                }

                let color = || {
                    if tint.is_valid() {
                        color_mul(voxel.color, tint.evaluate(x, y, z))
                    } else {
                        voxel.color
                    }
                };
                let pos = Vector3f::new(
                    (x - PADDING) as f32,
                    (y - PADDING) as f32,
                    (z - PADDING) as f32,
                );

                if voxel.fluid_index != NULL_FLUID_INDEX {
                    let Some(fluid) = library.fluids.get(voxel.fluid_index as usize) else {
                        continue;
                    };
                    let covered =
                        fluid::model_of_fluid(library, read_voxel(1), voxel.fluid_index).is_some();
                    if visible_sides_mask == 0 && covered {
                        continue;
                    }
                    let Some(arrays) = out.get_mut(fluid.material_id as usize) else {
                        continue;
                    };
                    let top = (!covered).then(|| {
                        fluid::sample_top(voxel, fluid, library, row_size, deck_size, read_voxel)
                    });
                    append_fluid_mesh(
                        arrays,
                        fluid,
                        visible_sides_mask,
                        top,
                        pos,
                        color(),
                        get_face_shading,
                    );
                    continue;
                }

                let model_surfaces = &model.surfaces[..model.surface_count as usize];
                let modulate_color = color();

                // ---- Sides ----
                for side in 0..Side::COUNT {
                    if (visible_sides_mask & (1 << side)) == 0 {
                        // Culled.
                        continue;
                    }

                    let cutout = if voxel.cutout_sides_enabled {
                        library
                            .models
                            .get(read_voxel(side_neighbor_lut[side]) as usize)
                            .and_then(|neighbor| {
                                let pattern = neighbor.model.side_pattern_indices
                                    [OPPOSITE_SIDE[side] as usize];
                                voxel
                                    .cutout_side_surfaces
                                    .get(&(side as u8, pattern))
                                    .map(Vec::as_slice)
                            })
                    } else {
                        None
                    };
                    let side_surfaces = cutout.unwrap_or(&model.sides_surfaces[side]);
                    let shade = get_face_shading(side);
                    let normal = vec3i_to_vec3f(SIDE_NORMALS[side]);

                    for (surface, face) in model_surfaces.iter().zip(side_surfaces) {
                        let Some(arrays) = out.get_mut(surface.material_id as usize) else {
                            continue;
                        };
                        let index_offset = arrays.positions.len() as i32;
                        arrays
                            .positions
                            .extend(face.positions.iter().map(|vertex| *vertex + pos));
                        arrays.uvs.extend_from_slice(&face.uvs);
                        arrays.tangents.extend_from_slice(&face.tangents);
                        arrays.normals.resize(arrays.positions.len(), normal);
                        append_face_colors(
                            &mut arrays.colors,
                            side,
                            &face.positions,
                            modulate_color,
                            shade,
                        );
                        arrays
                            .indices
                            .extend(face.indices.iter().map(|i| index_offset + i));

                        if surface.collision_enabled {
                            if let Some(collision_arrays) = collision_out.as_deref_mut() {
                                append_collision_geometry(
                                    collision_arrays,
                                    &face.positions,
                                    &face.indices,
                                    pos,
                                );
                            }
                        }
                    }
                }

                // ---- Inside (non-side) surfaces ----
                for surface in model_surfaces {
                    if surface.positions.is_empty() {
                        continue;
                    }
                    let Some(arrays) = out.get_mut(surface.material_id as usize) else {
                        continue;
                    };
                    let index_offset = arrays.positions.len() as i32;
                    arrays
                        .positions
                        .extend(surface.positions.iter().map(|vertex| *vertex + pos));
                    arrays.tangents.extend_from_slice(&surface.tangents);
                    arrays.normals.extend_from_slice(&surface.normals);
                    arrays.uvs.extend_from_slice(&surface.uvs);
                    arrays.colors.resize(arrays.positions.len(), modulate_color);
                    arrays
                        .indices
                        .extend(surface.indices.iter().map(|i| index_offset + i));

                    if surface.collision_enabled {
                        if let Some(collision_arrays) = collision_out.as_deref_mut() {
                            append_collision_geometry(
                                collision_arrays,
                                &surface.positions,
                                &surface.indices,
                                pos,
                            );
                        }
                    }
                }
            }
        }
    }
}

// ===========================================================================
// Tests
// ===========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::cube_tables::{CORNER_POSITION, SIDE_CORNERS, SIDE_QUAD_TRIANGLES};
    use crate::meshers::blocky::baked_library::{BakedLibrary, BakedModel};
    use crate::meshers::blocky::SideSurface;

    /// Build a full unit-cube side surface for `side`.
    fn full_cube_side_surface(side: usize) -> SideSurface {
        let corners = SIDE_CORNERS[side];
        let positions: Vec<Vector3f> = corners.iter().map(|&c| CORNER_POSITION[c]).collect();
        let indices: Vec<i32> = SIDE_QUAD_TRIANGLES[side].to_vec();
        let uvs: Vec<Vector2f> = vec![
            Vector2f::new(0.0, 0.0),
            Vector2f::new(1.0, 0.0),
            Vector2f::new(1.0, 1.0),
            Vector2f::new(0.0, 1.0),
        ];
        SideSurface {
            positions,
            uvs,
            indices,
            tangents: Vec::new(),
        }
    }

    /// A baked library: index 0 = air, index 1 = full opaque cube (one
    /// surface, material 0). `bake_library` is assumed already run by callers
    /// that need occlusion info.
    fn full_cube_library_baked() -> BakedLibrary {
        let air = BakedModel::default();
        let mut cube = BakedModel {
            empty: false,
            culls_neighbors: true,
            contributes_to_ao: true,
            ..Default::default()
        };
        cube.model.surface_count = 1;
        cube.model.surfaces[0].material_id = 0;
        cube.model.surfaces[0].collision_enabled = true;
        for side in 0..Side::COUNT {
            cube.model.sides_surfaces[side][0] = full_cube_side_surface(side);
        }
        let mut lib = BakedLibrary {
            models: vec![air, cube],
            indexed_materials_count: 1,
            ..Default::default()
        };
        crate::meshers::blocky::bake_library(&mut lib);
        lib
    }

    fn fluid_library() -> BakedLibrary {
        let mut library = full_cube_library_baked();
        library.indexed_materials_count = 2;
        library.fluids.push(BakedFluid {
            material_id: 1,
            ..Default::default()
        });
        for fluid_level in [2, 8] {
            library.models.push(BakedModel {
                empty: false,
                fluid_index: 0,
                fluid_level,
                transparency_index: 1,
                ..Default::default()
            });
        }
        crate::meshers::blocky::bake_library(&mut library);
        library
    }

    #[test]
    fn fluid_quad_keeps_upstream_flow_winding_and_has_no_mesh_collision() {
        let library = fluid_library();
        let size = Vector3i::new(3, 3, 3);
        let mut ids = [0u8; 27];
        ids[13] = 2;
        ids[10] = 3; // -X
        ids[4] = 3; // -Z
        let mut out = [BlockyArrays::new(), BlockyArrays::new()];
        let mut collision = BlockyArrays::new();
        generate_mesh_with_collision(
            &mut out,
            &mut collision,
            &ids,
            size,
            &library,
            false,
            DEFAULT_BAKED_OCCLUSION_DARKNESS,
        );

        assert_eq!(library.fluids[0].max_level, 8);
        assert!(out[0].indices.is_empty());
        let water = &out[1];
        assert_eq!(water.positions.len(), 16);
        assert_eq!(
            &water.positions[12..],
            &[
                Vector3f::new(1.0, 0.9375, 0.0),
                Vector3f::new(0.0, 0.9375, 0.0),
                Vector3f::new(0.0, 0.9375, 1.0),
                Vector3f::new(1.0, 0.28125, 1.0),
            ]
        );
        assert_eq!(&water.normals[12..], &[Vector3f::new(0.0, 1.0, 0.0); 4]);
        assert_eq!(&water.uvs[12..], &[Vector2f::new(1.0, 7.0); 4]);
        assert_eq!(&water.indices[18..], &[12, 15, 13, 13, 15, 14]);
        assert_eq!(water.positions[3], water.positions[15]);
        assert_eq!(water.positions[10], water.positions[15]);
        assert!(collision.indices.is_empty());

        for arrays in &mut out {
            arrays.clear();
        }
        generate_mesh(&mut out, &[2u8; 27], size, &library, false, 0.0);
        assert!(
            out[1].indices.is_empty(),
            "submerged voxels are fully culled"
        );
    }

    #[test]
    fn fluid_surface_agrees_on_both_sides_of_a_block_boundary() {
        let library = fluid_library();
        let size = Vector3i::new(3, 3, 3);
        let mut out = [BlockyArrays::new(), BlockyArrays::new()];
        let mut ids = [0u16; 27];
        ids[13] = 2;
        ids[16] = 3; // High fluid in the next block's first column.
        ids[17] = 2; // The high fluid is covered in that next block.
        generate_mesh(&mut out, &ids, size, &library, false, 0.0);
        let water = &out[1];
        // The lower cell's +X top corners rise to the cube boundary
        // against the covered fluid even though both levels are below 1.
        let top = &water.positions[water.positions.len() - 4..];
        assert_eq!(top[0], Vector3f::new(1.0, 1.0, 0.0));
        assert_eq!(top[3], Vector3f::new(1.0, 1.0, 1.0));
        assert_eq!(water.uvs.last(), Some(&Vector2f::new(1.0, 4.0)));

        // Expose the high cell and sample the shared edge from both blocks.
        out[1].clear();
        ids[17] = 0;
        generate_mesh(&mut out, &ids, size, &library, false, 0.0);
        let water = &out[1];
        let top = &water.positions[water.positions.len() - 4..];
        let shared_edge = [top[0].y, top[3].y];

        out[1].clear();
        ids[10] = 2;
        ids[13] = 3;
        ids[16] = 0;
        generate_mesh(&mut out, &ids, size, &library, false, 0.0);
        let water = &out[1];
        let other_top = &water.positions[water.positions.len() - 4..];
        assert_eq!([other_top[1].y, other_top[2].y], shared_edge);
        assert_eq!(shared_edge, [0.9375; 2]);
    }

    #[test]
    fn visibility_helpers_basic() {
        let lib = full_cube_library_baked();
        let cube = &lib.models[1];
        let air = &lib.models[0];

        // Air is visible regardless of shape.
        assert!(is_face_visible_regardless_of_shape(cube, air));
        // Cube-vs-cube is not visible regardless of shape.
        assert!(!is_face_visible_regardless_of_shape(cube, cube));
        // is_face_visible: cube next to air → visible.
        assert!(is_face_visible(&lib, cube, 0, Side::Front as i32));
    }

    #[test]
    fn contributes_to_ao_respects_flag_and_range() {
        let lib = full_cube_library_baked();
        // Cube contributes (it baked to a full pattern == the full-side pattern,
        // so contributes_to_ao stays true).
        assert!(contributes_to_ao(&lib, 1));
        // Air's pattern is the empty pattern (≠ full pattern), so the bake sets
        // contributes_to_ao = false. Matches C++ `generate_side_culling_matrix`.
        assert!(!contributes_to_ao(&lib, 0));
        // Out-of-range ids are treated as AO contributors.
        assert!(contributes_to_ao(&lib, 9999));
    }

    #[test]
    fn generate_mesh_single_solid_block_emits_all_six_faces() {
        // 3x3x3 block (1 padding on each side, 1 interior voxel).
        // Layout: air everywhere except the center = cube (id 1).
        let size = Vector3i::new(3, 3, 3);
        let mut buf = vec![0u16; (size.x * size.y * size.z) as usize];
        let center = 1 + size.y + size.x * size.y; // (x=1,z=1) → y + x*sy + z*sx*sy
        buf[center as usize] = 1;

        let lib = full_cube_library_baked();
        let mut out = vec![BlockyArrays::new()];

        generate_mesh(
            &mut out,
            &buf,
            size,
            &lib,
            false, // no AO
            DEFAULT_BAKED_OCCLUSION_DARKNESS,
        );

        let m = &out[0];
        // 6 faces × 4 verts = 24 vertices.
        assert_eq!(m.vertex_count(), 24);
        // 6 faces × 6 indices = 36 indices.
        assert_eq!(m.indices.len(), 36);
        // 12 triangles.
        assert_eq!(m.indices.len() / 3, 12);
    }

    #[test]
    fn generate_mesh_two_adjacent_cubes_cull_shared_face() {
        // 4x3x3 block: two cubes side by side along X at the interior.
        let size = Vector3i::new(4, 3, 3);
        let mut buf = vec![0u16; (size.x * size.y * size.z) as usize];
        let row = size.y;
        let deck = size.x * row;
        let idx = |x: i32, y: i32, z: i32| -> usize { (y + x * row + z * deck) as usize };
        buf[idx(1, 1, 1)] = 1;
        buf[idx(2, 1, 1)] = 1;

        let lib = full_cube_library_baked();
        let mut out = vec![BlockyArrays::new()];
        generate_mesh(
            &mut out,
            &buf,
            size,
            &lib,
            false,
            DEFAULT_BAKED_OCCLUSION_DARKNESS,
        );

        // Two isolated cubes = 12 faces. Sharing one pair culls 2 faces → 10.
        let m = &out[0];
        assert_eq!(m.vertex_count(), 10 * 4);
        assert_eq!(m.indices.len(), 10 * 6);
    }

    #[test]
    fn generate_mesh_ao_darkens_occluded_corners() {
        // A 3x3x3 "corner pocket": center cube surrounded so two of its edges
        // on the top face are occluded. We place occluders along +X and +Z of
        // the center on the same Y, and one on top.
        let size = Vector3i::new(5, 5, 5);
        let mut buf = vec![0u16; (size.x * size.y * size.z) as usize];
        let row = size.y;
        let deck = size.x * row;
        let idx = |x: i32, y: i32, z: i32| -> usize { (y + x * row + z * deck) as usize };
        // Center block.
        buf[idx(2, 2, 2)] = 1;
        // Occluders around it (these will darken AO on the center's faces).
        buf[idx(3, 2, 2)] = 1; // +X neighbor
        buf[idx(2, 2, 3)] = 1; // +Z neighbor

        let lib = full_cube_library_baked();

        // With AO off → all colors are white.
        let mut out_no_ao = vec![BlockyArrays::new()];
        generate_mesh(
            &mut out_no_ao,
            &buf,
            size,
            &lib,
            false,
            DEFAULT_BAKED_OCCLUSION_DARKNESS,
        );
        for c in &out_no_ao[0].colors {
            assert_eq!(*c, Color::WHITE, "AO disabled → white");
        }

        // With AO on → at least one color is darker than white.
        let mut out_ao = vec![BlockyArrays::new()];
        generate_mesh(
            &mut out_ao,
            &buf,
            size,
            &lib,
            true,
            DEFAULT_BAKED_OCCLUSION_DARKNESS,
        );
        let any_darker = out_ao[0].colors.iter().any(|c| c.r < 0.999);
        assert!(any_darker, "AO should darken at least one vertex");
    }

    #[test]
    fn generate_mesh_air_only_produces_nothing() {
        let size = Vector3i::new(3, 3, 3);
        let buf = vec![0u16; (size.x * size.y * size.z) as usize];
        let lib = full_cube_library_baked();
        let mut out = vec![BlockyArrays::new()];
        generate_mesh(
            &mut out,
            &buf,
            size,
            &lib,
            false,
            DEFAULT_BAKED_OCCLUSION_DARKNESS,
        );
        assert_eq!(out[0].vertex_count(), 0);
        assert!(out[0].indices.is_empty());
    }

    #[test]
    fn color_mul_is_component_wise() {
        let a = Color::new(0.5, 0.5, 0.5, 1.0);
        let b = Color::new(0.8, 0.8, 0.8, 1.0);
        let c = color_mul(a, b);
        assert!((c.r - 0.4).abs() < 1e-5);
        assert!((c.g - 0.4).abs() < 1e-5);
        assert!((c.b - 0.4).abs() < 1e-5);
    }
}
