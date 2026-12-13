//! Surface shaping and shader UVs from upstream `blocky_fluids_meshing_impl.h`.

use crate::constants::cube_tables::Side;
use crate::math::{funcs::lerp_f32, Vector2f};
use crate::meshers::blocky::{BakedFluid, BakedLibrary, BakedModel, AIR_ID};
use crate::meshers::blocky::{FLUID_BOTTOM_HEIGHT, FLUID_TOP_HEIGHT};

const FLOW_IDLE: u8 = 8;
const FLOW_POSITIVE_Z: u8 = 6;

// The shader reads the flow angle from UV.y in steps of 45 degrees.
// The mask selects corners at the minimum level, starting with +X/-Z at bit 3.
const FLOW_BY_LOWEST_CORNERS: [u8; 16] = [8, 7, 5, 6, 3, 8, 4, 5, 1, 0, 8, 7, 2, 1, 3, 8];

pub(super) fn model_of_fluid(
    library: &BakedLibrary,
    model_id: u16,
    fluid_index: u8,
) -> Option<&BakedModel> {
    if model_id == AIR_ID {
        return None;
    }
    library
        .models
        .get(model_id as usize)
        .filter(|model| model.fluid_index == fluid_index)
}

pub(super) struct FluidTop {
    /// Ordered like the top quad: +X/-Z, -X/-Z, -X/+Z, +X/+Z.
    pub heights: [f32; 4],
    flow_state: u8,
}

impl FluidTop {
    pub fn uv(&self) -> Vector2f {
        Vector2f::new(1.0, f32::from(self.flow_state))
    }

    pub fn transpose_triangles(&self) -> bool {
        matches!(self.flow_state, 3 | 7)
    }
}

/// Read the horizontal 3×3 neighborhood, including support below flowing
/// cells and fluid above them. All offsets are within one voxel of center.
pub(super) fn sample_top(
    voxel: &BakedModel,
    fluid: &BakedFluid,
    library: &BakedLibrary,
    row_size: i32,
    deck_size: i32,
    read_voxel: impl Fn(i32) -> u16,
) -> FluidTop {
    let fluid_index = voxel.fluid_index;
    let mut levels = [0; 9];
    let mut covered = 0u16;
    let mut index = 0;
    for z in [-deck_size, 0, deck_size] {
        for x in [-row_size, 0, row_size] {
            let offset = x + z;
            let bit = 1 << index;
            let neighbor = if index == 4 {
                Some(voxel)
            } else {
                model_of_fluid(library, read_voxel(offset), fluid_index)
            };
            if let Some(neighbor) = neighbor {
                let mut level = neighbor.fluid_level;
                if index != 4
                    && model_of_fluid(library, read_voxel(offset + 1), fluid_index).is_some()
                {
                    covered |= bit;
                } else if fluid.dip_when_flowing_down && level != 0 && level != fluid.max_level {
                    let below = read_voxel(offset - 1);
                    if below == AIR_ID || model_of_fluid(library, below, fluid_index).is_some() {
                        level = 0;
                    }
                }
                levels[index] = level;
            }
            index += 1;
        }
    }

    // Each corner takes the maximum of the four cells touching it.
    // Wrapped in the same order as the top quad's positions.
    let positive_x = levels[4].max(levels[5]);
    let negative_x = levels[4].max(levels[3]);
    let corners = [
        positive_x.max(levels[1].max(levels[2])),
        negative_x.max(levels[0].max(levels[1])),
        negative_x.max(levels[6].max(levels[7])),
        positive_x.max(levels[7].max(levels[8])),
    ];
    let [a, b, c, d] = corners;
    let lowest = a.min(b).min(c.min(d));
    let lowest_mask = ((a == lowest) as usize) << 3
        | ((b == lowest) as usize) << 2
        | ((c == lowest) as usize) << 1
        | (d == lowest) as usize;

    let inverse_max_level = 1.0 / f32::from(fluid.max_level.max(1));
    let mut heights = [0.0; 4];
    let covered_masks = [0b000_100_110, 0b000_001_011, 0b011_001_000, 0b110_100_000];
    for (index, height) in heights.iter_mut().enumerate() {
        *height = if covered & covered_masks[index] != 0 {
            1.0
        } else {
            lerp_f32(
                FLUID_BOTTOM_HEIGHT,
                FLUID_TOP_HEIGHT,
                f32::from(corners[index]) * inverse_max_level,
            )
        };
    }

    FluidTop {
        heights,
        flow_state: FLOW_BY_LOWEST_CORNERS[lowest_mask],
    }
}

/// The two top vertices of each lateral face follow the top quad.
pub(super) const LATERAL_TOP_CORNERS: [[usize; 2]; Side::COUNT] =
    [[0, 3], [2, 1], [0, 0], [0, 0], [1, 0], [3, 2]];

/// The shader reads the face axis from UV.x. Lateral faces all run the
/// waterfall animation and the underside is idle.
pub(super) fn side_uv(side: usize) -> Vector2f {
    const AXES: [f32; Side::COUNT] = [0.0, 0.0, 1.0, 1.0, 2.0, 2.0];
    let flow = if side == Side::Bottom as usize {
        FLOW_IDLE
    } else {
        FLOW_POSITIVE_Z
    };
    Vector2f::new(AXES[side], f32::from(flow))
}
