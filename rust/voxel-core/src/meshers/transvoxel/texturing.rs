//! Material selection for regular and transition cells, ported from the
//! Transvoxel Single S4 and Mixel4 processors.

use crate::storage::mixel4::{decode_indices_from_packed_u16, decode_weights_from_packed_u16};
use crate::storage::{ChannelDepth, ChannelId, VoxelBuffer};
use std::cmp::Reverse;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TexturingMode {
    #[default]
    None,
    /// Four packed 4-bit indices and four packed 4-bit weights per voxel.
    Mixel4S4,
    /// One 8-bit texture index per voxel.
    SingleS4,
    /// Reserved for the upstream experimental Single S2 mode.
    SingleS2,
}

impl TexturingMode {
    pub(crate) fn channels_mask(self) -> u32 {
        let indices = 1 << ChannelId::Indices.index();
        let weights = 1 << ChannelId::Weights.index();
        match self {
            Self::None | Self::SingleS2 => 0,
            Self::Mixel4S4 => indices | weights,
            Self::SingleS4 => indices,
        }
    }
}

/// A uniform channel supplies a scalar without expanding a block of samples.
#[derive(Clone, Copy)]
pub(crate) enum MaterialChannel<'a, T> {
    Uniform(T),
    Dense(&'a [T]),
}

impl<'a, T: bytemuck::Pod> MaterialChannel<'a, T> {
    fn new(voxels: &'a VoxelBuffer, id: ChannelId, decode: impl FnOnce(u64) -> T) -> Option<Self> {
        let channel = id.index();
        if voxels.is_uniform(channel) {
            Some(Self::Uniform(decode(voxels.get_voxel(0, 0, 0, channel))))
        } else {
            voxels.channel_typed_slice::<T>(channel).map(Self::Dense)
        }
    }

    #[inline]
    fn sample(self, index: usize) -> T {
        match self {
            Self::Uniform(value) => value,
            Self::Dense(values) => values[index],
        }
    }
}

pub(crate) enum Textures<'a> {
    Single(MaterialChannel<'a, u8>),
    Mixel4 {
        indices: MaterialChannel<'a, u16>,
        weights: MaterialChannel<'a, u16>,
        ignore_air: bool,
    },
}

impl<'a> Textures<'a> {
    pub(crate) fn new(
        voxels: &'a VoxelBuffer,
        mode: TexturingMode,
        ignore_air: bool,
    ) -> Option<Self> {
        if matches!(mode, TexturingMode::None | TexturingMode::SingleS2) {
            return None;
        }
        let indices_depth = voxels.channel_depth(ChannelId::Indices.index());
        // Match upstream's untextured fallback for an incompatible format.
        match mode {
            TexturingMode::SingleS4 if indices_depth == ChannelDepth::Bit8 => Some(Self::Single(
                MaterialChannel::new(voxels, ChannelId::Indices, |value| value as u8)?,
            )),
            TexturingMode::Mixel4S4
                if indices_depth == ChannelDepth::Bit16
                    && voxels.channel_depth(ChannelId::Weights.index()) == ChannelDepth::Bit16 =>
            {
                Some(Self::Mixel4 {
                    indices: MaterialChannel::new(voxels, ChannelId::Indices, |value| {
                        value as u16
                    })?,
                    weights: MaterialChannel::new(voxels, ChannelId::Weights, |value| {
                        value as u16
                    })?,
                    ignore_air,
                })
            }
            _ => None,
        }
    }
}

pub(crate) trait TextureSampler {
    /// A separate monomorphization keeps selection and vertex writes out of
    /// the untextured hot path.
    const ENABLED: bool;

    fn select<const N: usize>(&self, corners: [usize; N], air_mask: u16) -> CellTextures<N>;
}

pub(crate) struct NoTextures;

impl TextureSampler for NoTextures {
    const ENABLED: bool = false;

    fn select<const N: usize>(&self, _: [usize; N], _: u16) -> CellTextures<N> {
        unreachable!("texture selection is disabled")
    }
}

impl TextureSampler for Textures<'_> {
    const ENABLED: bool = true;

    fn select<const N: usize>(&self, corners: [usize; N], air_mask: u16) -> CellTextures<N> {
        match *self {
            Self::Single(MaterialChannel::Uniform(index)) => uniform_single(index),
            Self::Single(indices) => select_single(corners.map(|i| indices.sample(i))),
            Self::Mixel4 {
                indices,
                weights,
                ignore_air,
            } => select_mixel4(
                corners,
                indices,
                weights,
                if ignore_air { air_mask } else { 0 },
            ),
        }
    }
}

enum CellWeights<const N: usize> {
    Single([u8; N]),
    Mixel4([[u8; 4]; N]),
}

pub(crate) struct CellTextures<const N: usize> {
    pub(crate) packed_indices: u32,
    weights: CellWeights<N>,
}

impl<const N: usize> CellTextures<N> {
    #[inline]
    pub(crate) fn vertex(&self, a: usize, b: usize, alpha: f32) -> [u32; 2] {
        let weights = match &self.weights {
            CellWeights::Single(components) => {
                let mut weights = [0.0; 4];
                weights[components[a] as usize] += 1.0 - alpha;
                weights[components[b] as usize] += alpha;
                weights.map(|w| (w * 255.0).clamp(0.0, 255.0) as u8)
            }
            CellWeights::Mixel4(corners) => std::array::from_fn(|i| {
                let before = f32::from(corners[a][i]);
                let after = f32::from(corners[b][i]);
                (before + (after - before) * alpha).clamp(0.0, 255.0) as u8
            }),
        };
        [self.packed_indices, pack_bytes(weights)]
    }
}

/// The coarse face of a transition cell repeats the four corner samples of
/// its fine face. Map its vertex endpoints back to the original nine samples.
#[inline]
pub(crate) fn transition_sample_index(index: usize) -> usize {
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 0, 2, 6, 8][index]
}

fn uniform_single<const N: usize>(index: u8) -> CellTextures<N> {
    CellTextures {
        packed_indices: pack_bytes(std::array::from_fn(|i| index.wrapping_add(i as u8))),
        weights: CellWeights::Single([0; N]),
    }
}

fn select_single<const N: usize>(corners: [u8; N]) -> CellTextures<N> {
    // Count at most N distinct indices in order of their first occurrence.
    let mut items = [(0u8, 0u16); N];
    let mut count = 0;
    for index in corners {
        if let Some(item) = items[..count].iter_mut().find(|item| item.0 == index) {
            item.1 += 1;
        } else {
            items[count] = (index, 1);
            count += 1;
        }
    }

    if count == 1 {
        return uniform_single(items[0].0);
    }

    let mut selected = [0; 4];
    if count <= 4 {
        let items = &mut items[..count];
        items.sort_unstable_by_key(|&(index, weight)| (Reverse(weight), index));
        for (slot, (index, _)) in selected.iter_mut().zip(items.iter()) {
            *slot = *index;
        }
        let last = selected[count - 1];
        // These are the pinned placeholders for two and three materials.
        for (i, slot) in selected.iter_mut().enumerate().skip(count) {
            let offset = if count == 3 { 1 } else { i as u8 };
            *slot = last.wrapping_add(offset);
        }
    } else {
        selected = select_four(items.into_iter());
    }
    let components = corners.map(|index| {
        selected[..count.min(4)]
            .iter()
            .position(|&i| i == index)
            .unwrap_or(0) as u8
    });

    CellTextures {
        packed_indices: pack_bytes(selected),
        weights: CellWeights::Single(components),
    }
}

/// Keep four candidates ordered by descending weight, preserving encounter
/// order for equal weights. The caller supplies the order appropriate to its
/// storage (ascending index for Mixel4, first occurrence for Single S4).
fn select_four(candidates: impl Iterator<Item = (u8, u16)>) -> [u8; 4] {
    let mut selected = [(0, 0); 4];
    let mut count = 0;
    for candidate in candidates {
        let position = selected[..count]
            .iter()
            .position(|&(_, weight)| candidate.1 > weight)
            .unwrap_or(count);
        if position < 4 {
            selected.copy_within(position..3, position + 1);
            selected[position] = candidate;
            count = (count + 1).min(4);
        }
    }
    selected.map(|(index, _)| index)
}

/// Material selection returned by the standalone regular-cell helper.
#[derive(Debug, Clone, Copy, Default)]
pub struct CellMaterials {
    pub selected_indices: [u8; 4],
    pub packed_indices: u32,
    pub component_indices: [u8; 8],
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TransitionCellMaterials {
    pub selected_indices: [u8; 4],
    pub packed_indices: u32,
    pub component_indices: [u8; 9],
}

/// Pack four bytes in shader component order.
pub const fn pack_bytes(values: [u8; 4]) -> u32 {
    u32::from_le_bytes(values)
}

/// Select four materials by occurrence count for a regular cell.
/// Unused entries are zero-filled, as in the standalone selector's original
/// format. Single S4 mesh emission uses wraparound placeholder indices.
pub fn get_regular_cell_materials(
    voxel_material_indices: &[u8],
    corners: &[u8; 8],
) -> CellMaterials {
    if voxel_material_indices.len() <= 1 {
        let selected_indices = [corners[0], 0, 0, 0];
        return CellMaterials {
            selected_indices,
            packed_indices: pack_bytes(selected_indices),
            component_indices: [0; 8],
        };
    }
    let (selected_indices, component_indices) = get_cell_materials(corners);
    CellMaterials {
        selected_indices,
        packed_indices: pack_bytes(selected_indices),
        component_indices,
    }
}

/// Select four materials by occurrence count for a transition cell.
pub fn get_transition_cell_materials(corners: &[u8; 9]) -> TransitionCellMaterials {
    let (selected_indices, component_indices) = get_cell_materials(corners);
    TransitionCellMaterials {
        selected_indices,
        packed_indices: pack_bytes(selected_indices),
        component_indices,
    }
}

fn get_cell_materials<const N: usize>(corners: &[u8; N]) -> ([u8; 4], [u8; N]) {
    let mut counts = [0u16; 256];
    for &index in corners {
        counts[index as usize] += 1;
    }
    let selected = select_four(
        counts
            .into_iter()
            .enumerate()
            .filter(|&(_, weight)| weight > 0)
            .map(|(index, weight)| (index as u8, weight)),
    );
    let components =
        corners.map(|index| selected.iter().position(|&i| i == index).unwrap_or(0) as u8);
    (selected, components)
}

fn select_mixel4<const N: usize>(
    corners: [usize; N],
    indices: MaterialChannel<'_, u16>,
    weights: MaterialChannel<'_, u16>,
    air_mask: u16,
) -> CellTextures<N> {
    if let MaterialChannel::Uniform(indices) = indices {
        let indices = decode_indices_from_packed_u16(indices);
        let weights = std::array::from_fn(|i| {
            if air_mask & (1 << i) == 0 {
                decode_weights_from_packed_u16(weights.sample(corners[i]))
            } else {
                [0; 4]
            }
        });
        return CellTextures {
            packed_indices: pack_bytes(indices),
            weights: CellWeights::Mixel4(weights),
        };
    }

    let mut totals = [0u16; 16];
    let mut corner_weights = [[0u8; 16]; N];
    for (i, corner) in corners.into_iter().enumerate() {
        if air_mask & (1 << i) != 0 {
            continue;
        }
        let indices = decode_indices_from_packed_u16(indices.sample(corner));
        let weights = decode_weights_from_packed_u16(weights.sample(corner));
        for (index, weight) in indices.into_iter().zip(weights) {
            totals[index as usize] += u16::from(weight);
            corner_weights[i][index as usize] = weight;
        }
    }

    let mut selected = select_four(
        totals
            .into_iter()
            .enumerate()
            .map(|(index, weight)| (index as u8, weight)),
    );
    // A canonical order lets adjacent cells with the same four textures
    // share vertices even when their channel weight sums differ.
    selected.sort_unstable();
    CellTextures {
        packed_indices: pack_bytes(selected),
        weights: CellWeights::Mixel4(
            corner_weights.map(|corner| selected.map(|index| corner[index as usize])),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::mixel4::make_encoded_indices_for_single_texture;

    #[test]
    fn single_texture_uses_pinned_placeholders_and_interpolation() {
        let cell = select_single([250, 12, 12, 250, 12, 12, 12, 12]);
        assert_eq!(cell.packed_indices.to_le_bytes(), [12, 250, 252, 253]);
        assert_eq!(cell.vertex(0, 1, 0.25)[1].to_le_bytes(), [63, 191, 0, 0]);
        assert_eq!(
            uniform_single::<8>(254).packed_indices.to_le_bytes(),
            [254, 255, 0, 1]
        );
    }

    #[test]
    fn single_texture_falls_back_to_first_selected_material() {
        let cell = select_single([6, 4, 5, 8, 7, 1, 2, 3]);
        assert_eq!(cell.packed_indices.to_le_bytes(), [6, 4, 5, 8]);
        assert_eq!(cell.vertex(0, 7, 0.5)[1].to_le_bytes(), [255, 0, 0, 0]);
    }

    #[test]
    fn mixel4_selects_four_by_weight_in_canonical_order() {
        let indices = [9, 7, 5, 10, 4, 6, 8, 11].map(make_encoded_indices_for_single_texture);
        let weights = [3, 2, 4, 3, 1, 14, 8, 12];
        let cell = select_mixel4(
            [0, 1, 2, 3, 4, 5, 6, 7],
            MaterialChannel::Dense(&indices),
            MaterialChannel::Dense(&weights),
            0,
        );
        assert_eq!(cell.packed_indices.to_le_bytes(), [5, 6, 8, 11]);
        assert_eq!(cell.vertex(5, 6, 0.5)[1].to_le_bytes(), [0, 112, 64, 0]);
    }

    #[test]
    fn mixel4_ignores_air_at_the_center_of_a_transition_face() {
        use crate::math::Vector3i;
        use crate::meshers::transvoxel::SIDE_NEGATIVE_X;
        use crate::meshers::{MesherInput, TransvoxelMesher};

        let mut buffer = VoxelBuffer::with_size(Vector3i::new(5, 5, 13));
        let sdf = ChannelId::Sdf.index();
        let indices = ChannelId::Indices.index();
        buffer.clear_channel_f(sdf, -1.0);
        buffer.fill(
            u64::from(make_encoded_indices_for_single_texture(0)),
            indices,
        );
        buffer.set_voxel_f(1.0, 1, 2, 10, sdf);
        buffer.set_voxel(
            u64::from(make_encoded_indices_for_single_texture(6)),
            1,
            2,
            10,
            indices,
        );

        // Only the center of the last cell in the -X face is air.
        let input = MesherInput::new(&buffer, Vector3i::zero(), 0);
        let mesh = |ignore_air| {
            TransvoxelMesher::new()
                .with_texturing(TexturingMode::Mixel4S4, ignore_air)
                .build_transition_mesh_for_direction(&input, SIDE_NEGATIVE_X)
        };
        let blended = mesh(false);
        let solid_only = mesh(true);
        assert!(!blended.indices.is_empty());
        assert_eq!(blended.vertices, solid_only.vertices);
        assert_eq!(blended.indices, solid_only.indices);
        assert_eq!(blended.texture_data.len(), blended.vertices.len());
        assert_eq!(solid_only.texture_data.len(), solid_only.vertices.len());
        assert!(blended.texture_data.iter().all(|pair| {
            pair[0].to_le_bytes() == [0, 1, 2, 6] && pair[1].to_le_bytes() == [120, 0, 0, 120]
        }));
        assert!(solid_only.texture_data.iter().all(|pair| {
            pair[0].to_le_bytes() == [0, 1, 2, 3] && pair[1].to_le_bytes() == [120, 0, 0, 0]
        }));
    }

    #[test]
    fn textured_lod_triangles_keep_a_consistent_palette_and_pooled_attributes_are_cleared() {
        use crate::math::Vector3i;
        use crate::meshers::{
            MeshArraysPool, MesherInput, MesherOutput, SurfaceArrays, TransvoxelMesher, VoxelMesher,
        };

        let mut buffer = VoxelBuffer::with_size(Vector3i::splat(11));
        let sdf = ChannelId::Sdf.index();
        let indices = ChannelId::Indices.index();
        buffer.set_channel_depth(indices, ChannelDepth::Bit8);
        for z in 0..11 {
            for x in 0..11 {
                for y in 0..11 {
                    buffer.set_voxel_f(y as f32 - 4.0, x, y, z, sdf);
                    buffer.set_voxel((x + 2 * z) as u64, x, y, z, indices);
                }
            }
        }

        let pool = MeshArraysPool::new();
        let mut input = MesherInput::new(&buffer, Vector3i::zero(), 0);
        input.lod_hint = true;
        input.mesh_arrays_pool = Some(&pool);
        let mut output = MesherOutput::default();
        let mesher = TransvoxelMesher::new().with_texturing(TexturingMode::SingleS4, false);
        assert_eq!(mesher.used_channels_mask(), (1 << sdf) | (1 << indices));
        mesher.build(&mut output, &input);
        let SurfaceArrays::Transvoxel(textured) = output.surfaces.remove(0).arrays else {
            panic!("expected transvoxel geometry");
        };
        assert_eq!(textured.texture_data.len(), textured.vertices.len());
        let mut palette = [None; 2];
        let mut varied = [false; 2];
        for triangle in textured.indices.chunks_exact(3) {
            let first = triangle[0] as usize;
            let surface_id = usize::from(textured.lod_data[first].transition != 0);
            let indices = textured.texture_data[first][0];
            assert!(triangle
                .iter()
                .all(|&index| textured.texture_data[index as usize][0] == indices));
            varied[surface_id] |= *palette[surface_id].get_or_insert(indices) != indices;
        }
        assert!(varied[0] && varied[1]);

        pool.release(textured);
        TransvoxelMesher::new().build(&mut output, &input);
        let SurfaceArrays::Transvoxel(plain) = output.surfaces.remove(0).arrays else {
            panic!("expected transvoxel geometry");
        };
        assert!(!plain.vertices.is_empty());
        assert!(plain.texture_data.is_empty());
    }
}
