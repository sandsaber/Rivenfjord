//! Per-voxel color tint of the blocky mesher.
//!
//! Ported from `meshers/blocky/blocky_tint_sampler.{h,cpp}`. A mesher multiplies
//! the color of each model by what its [`TintSampler`] gives at the voxel.

use crate::math::{Color, Color8};
use crate::storage::{ChannelDepth, ChannelId, VoxelBuffer};

/// What a [`TintSampler`] reads. Matches `TintSampler::Mode` and the
/// `TintMode` of `VoxelMesherBlocky`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TintMode {
    /// Only the colors of the library models.
    #[default]
    None,
    /// Multiplies them by the color channel, read as a raw RGBA color: four
    /// components of 4 bits where the channel is 16 bits deep, of 8 where it
    /// is 32.
    Raw,
}

/// The color of the color channel at a voxel, or white where there is none.
#[derive(Clone, Copy)]
pub struct TintSampler<'a> {
    voxels: Option<(&'a VoxelBuffer, ChannelDepth)>,
}

impl<'a> TintSampler<'a> {
    /// The sampler that gives white at every voxel.
    pub const NONE: Self = Self { voxels: None };

    /// The sampler of `mode` over the color channel of `voxels`. [`TintMode::Raw`]
    /// reads a channel of 16 or 32 bits; at another depth it gives white, as
    /// upstream's does after it reports the depth once.
    pub fn create(voxels: &'a VoxelBuffer, mode: TintMode) -> Self {
        match mode {
            TintMode::None => Self::NONE,
            TintMode::Raw => match voxels.channel_depth(ChannelId::Color.index()) {
                depth @ (ChannelDepth::Bit16 | ChannelDepth::Bit32) => Self {
                    voxels: Some((voxels, depth)),
                },
                _ => Self::NONE,
            },
        }
    }

    /// Whether the sampler reads the buffer.
    pub fn is_valid(&self) -> bool {
        self.voxels.is_some()
    }

    /// The color of the voxel at `(x, y, z)`.
    #[inline]
    pub fn evaluate(&self, x: i32, y: i32, z: i32) -> Color {
        let Some((voxels, depth)) = self.voxels else {
            return Color::WHITE;
        };
        let value = voxels.get_voxel(x, y, z, ChannelId::Color.index());
        match depth {
            ChannelDepth::Bit16 => Color8::from_u16(value as u16).to_color(),
            _ => Color8::from_u32(value as u32).to_color(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vector3i;

    fn buffer(depth: ChannelDepth, raw: u64) -> VoxelBuffer {
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(2));
        let color = ChannelId::Color.index();
        voxels.set_channel_depth(color, depth);
        voxels.fill(raw, color);
        voxels
    }

    #[test]
    fn none_gives_white() {
        let voxels = buffer(ChannelDepth::Bit32, 0x1020_3040);
        let sampler = TintSampler::create(&voxels, TintMode::None);
        assert!(!sampler.is_valid());
        assert_eq!(sampler.evaluate(0, 0, 0), Color::WHITE);
    }

    #[test]
    fn raw_reads_four_components_of_eight_bits() {
        let voxels = buffer(ChannelDepth::Bit32, 0x8040_20ff);
        let sampler = TintSampler::create(&voxels, TintMode::Raw);
        assert!(sampler.is_valid());
        let c = sampler.evaluate(1, 1, 1);
        assert!((c.r - 128.0 / 255.0).abs() < 1e-6);
        assert!((c.g - 64.0 / 255.0).abs() < 1e-6);
        assert!((c.b - 32.0 / 255.0).abs() < 1e-6);
        assert!((c.a - 1.0).abs() < 1e-6);
    }

    #[test]
    fn raw_reads_four_components_of_four_bits() {
        // rrrrgggg bbbbaaaa
        let voxels = buffer(ChannelDepth::Bit16, 0xf840);
        let sampler = TintSampler::create(&voxels, TintMode::Raw);
        assert!(sampler.is_valid());
        let c = sampler.evaluate(0, 1, 0);
        assert!((c.r - 1.0).abs() < 1e-6);
        assert!((c.g - 8.0 / 15.0).abs() < 1e-6);
        assert!((c.b - 4.0 / 15.0).abs() < 1e-6);
        assert!((c.a - 0.0).abs() < 1e-6);
    }

    #[test]
    fn another_depth_gives_white() {
        // The color channel is 8 bits deep by default.
        let voxels = VoxelBuffer::with_size(Vector3i::splat(2));
        let sampler = TintSampler::create(&voxels, TintMode::Raw);
        assert!(!sampler.is_valid());
        assert_eq!(sampler.evaluate(0, 0, 0), Color::WHITE);
    }
}
