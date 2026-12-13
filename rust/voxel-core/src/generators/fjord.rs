//! Seeded mountain coast for the fjord demo. World units are metres, sea level is zero.

use super::base::{GenResult, VoxelGenerator, VoxelQueryData, VoxelSingleValue};
use crate::math::Vector3i;
use crate::storage::voxel_buffer::{
    real_to_raw_voxel, MIXEL4_DEFAULT_INDICES, MIXEL4_DEFAULT_WEIGHTS,
};
use crate::storage::ChannelId;
use fastnoise_lite::FastNoiseLite;

const BED: f32 = -35.0;
const PEAK: f32 = 108.0;
const BAND: f32 = 24.0;
const SDF: usize = ChannelId::Sdf.index();

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn length(x: f32, z: f32) -> f32 {
    (x * x + z * z).sqrt()
}

/// A column intersects an arched passage between floor and ceiling.
/// Positive wall clearance is measured at the widest part of the arch.
#[derive(Default)]
struct Column {
    height: f32,
    floor: f32,
    ceiling: f32,
    wall: f32,
}

impl Column {
    fn sdf(&self, y: f32) -> f32 {
        let rise = y - self.floor;
        let edge = self.wall - 0.18 * (rise - 3.0).abs();
        let tunnel = rise.min(self.ceiling - y).min(edge);
        (y - self.height).max(tunnel).clamp(-BAND, BAND)
    }
}

/// A continuous coastline with a sheltered starting cove around the origin.
pub struct Fjord {
    noise: FastNoiseLite,
}

impl Fjord {
    pub fn new(seed: i32) -> Self {
        let mut noise = FastNoiseLite::with_seed(seed);
        noise.set_frequency(Some(1.0));
        Self { noise }
    }

    fn sample(&self, x: f32, z: f32, scale: f32) -> f32 {
        self.noise.get_noise_2d(x / scale, z / scale)
    }

    /// Ground elevation before cave subtraction, suitable for vegetation queries.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let hills = self.sample(x, z, 83.0);
        let rock = self.sample(x + 154.0, z, 32.0);
        let grit = self.sample(x, z + 64.0, 12.0);
        let u = x + 7.0 * hills + 2.0 * rock;
        let v = z + 8.0 * self.sample(x - 64.0, z, 106.0) + 1.5 * grit;
        let coast = self.sample(u, v, 330.0);
        let fold = self.sample(u - 235.0, v, 157.0).abs();
        let upland = smooth(0.07, 0.95, coast);
        let mut h = 7.0 + coast * 34.0 + 10.0 * hills + upland * (61.0 - 48.0 * fold);
        let mut relief = 1.0;

        // Taper the inlet into the surrounding coast. Its two sides are offset
        // so the view from the house looks between them into the next valley.
        let basin = length(x * 1.25, z + 102.0);
        if basin < 220.0 {
            let outer = smooth(137.0, 220.0, basin);
            let peak = |cx, cz, top: f32, sx, sz| top - length((u - cx) * sx, (v - cz) * sz);
            let ridge = peak(-91.0, -213.0, 106.0, 0.93, 1.39)
                .max(peak(-30.0, -232.0, 84.0, 1.12, 1.05))
                .max(peak(41.0, -189.0, 73.0, 0.88, 1.02))
                - 17.0 * fold;
            let west = peak(-68.0, -28.0, 42.0, 0.89, 0.71)
                .max(peak(-114.0, -98.0, 56.0, 1.17, 0.83))
                .min((-u - 37.0) * 1.72 + 42.0 * smooth(-53.0, -23.0, z));
            let east = peak(66.0, -69.0, 45.0, 1.18, 0.83).max(peak(87.0, 8.0, 32.0, 0.74, 0.75));
            let isles = peak(1.0, -83.0, 8.5, 0.48, 0.77).max(peak(-68.0, -127.0, 7.5, 0.49, 0.62));
            let point = 14.0 - 0.45 * length(u * 0.84, v - 4.0);
            let bay = ridge.max(west).max(east).max(isles).max(point).max(-22.0);
            h = mix(bay, h, outer);
            relief = mix(0.36, 1.0, smooth(10.0, 45.0, h).max(outer));
        }

        // Tilt the strata with the large folds. The ledges fade into beaches.
        let strata = (h + 3.0 * hills + rock) / 9.0;
        let phase = strata - strata.floor();
        h += 6.0 * (smooth(0.25, 0.75, phase) - phase) * smooth(3.0, 19.0, h);
        h += relief * (4.5 * rock + 1.2 * grit);

        // House pad, grassy lip and a footpath down to the western rock face.
        if x.abs() < 48.0 && z.abs() < 40.0 {
            let lip = length((x.abs() - 7.0).max(0.0), (z.abs() - 6.0).max(0.0));
            let lawn = 12.0 - 0.13 * lip;
            h = mix(lawn, h, smooth(7.0, 23.0, lip));
            let trail = (z + 6.0 + ((-x - 8.0) * 0.79).clamp(0.0, 19.0)).abs();
            let path = smooth(8.0, 14.0, -x)
                * (1.0 - smooth(3.0, 11.0, trail))
                * (1.0 - smooth(38.0, 46.0, -x));
            h = mix(h, 12.0 - 7.0 * smooth(8.0, 32.0, -x), path);
        }
        h.clamp(BED, PEAK)
    }

    fn column(&self, x: f32, z: f32) -> Column {
        let height = self.height(x, z);
        // Two intersecting contour families, with a gently undulating floor.
        let a = self.sample(x + 310.0, z, 125.0).abs();
        let b = self.sample(x, z - 120.0, 98.0).abs();
        let undulation = self.sample(x, z, 52.0);
        let radial = length(x, z);
        let mut wall = (4.0 - (a * 29.0).min(b * 23.0)).min(radial - 86.0);
        let mut floor = 5.0 + 2.7 * undulation;
        let mut roof = 5.0 + 0.9 * wall;

        // A wide, dry gallery from the path into the mountain. It opens
        // into a chamber and joins the contour tunnels beyond the bend.
        if x < -7.0 && x > -146.0 && z.abs() < 76.0 {
            let axis = -25.0 - 15.0 * smooth(47.0, 94.0, -x);
            let chamber = 1.0 - smooth(3.0, 23.0, (x + 75.0).abs());
            let gallery = (6.0 + 5.0 * chamber + undulation - (z - axis).abs())
                .min(-x - 31.0)
                .min(x + 122.0);
            let blend = smooth(-6.0, 0.0, gallery);
            wall = wall.max(gallery);
            floor = mix(
                floor,
                5.0 + 0.65 * undulation * smooth(42.0, 60.0, -x),
                blend,
            );
            roof = mix(roof, 6.0 + wall * 0.65 + undulation, blend);
        }
        Column {
            height,
            floor,
            ceiling: floor + roof,
            wall,
        }
    }

    /// Negative in rock, positive in air. Clipped far from the surface.
    pub fn sdf(&self, x: f32, y: f32, z: f32) -> f32 {
        self.column(x, z).sdf(y)
    }
}

impl VoxelGenerator for Fjord {
    fn generate_single(&self, p: Vector3i, channel: usize) -> VoxelSingleValue {
        if channel == SDF {
            VoxelSingleValue::from_real(self.sdf(p.x as f32, p.y as f32, p.z as f32))
        } else if channel == ChannelId::Indices.index() {
            VoxelSingleValue::from_raw(MIXEL4_DEFAULT_INDICES)
        } else if channel == ChannelId::Weights.index() {
            VoxelSingleValue::from_raw(MIXEL4_DEFAULT_WEIGHTS)
        } else {
            VoxelSingleValue::from_raw(0)
        }
    }

    fn generate_block(&self, input: VoxelQueryData<'_>) -> GenResult {
        let origin = input.origin_in_voxels;
        let size = input.buffer.size();
        let step = (1_u32 << input.lod.min(30)) as f32;
        let bottom = origin.y as f32;
        let top = bottom + step * size.y as f32;
        if bottom >= PEAK + BAND || top <= BED - BAND {
            input
                .buffer
                .clear_channel_f(SDF, if bottom > PEAK { BAND } else { -BAND });
            return GenResult::max_lod();
        }
        // VoxelBuffer traverses ZXY rows with contiguous Y values. Evaluate
        // the noise once per column and dispatch storage depth once per block.
        let depth = input.buffer.channel_depth(SDF);
        let mut col = Column::default();
        input
            .buffer
            .read_write_area(Vector3i::zero(), size, SDF, |p, _| {
                if p.y == 0 {
                    col = self.column(
                        origin.x as f32 + step * p.x as f32,
                        origin.z as f32 + step * p.z as f32,
                    );
                }
                real_to_raw_voxel(col.sdf(bottom + step * p.y as f32), depth)
            });
        input.buffer.compress_uniform_channels();
        GenResult::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{ChannelDepth, Compression, VoxelBuffer};

    #[test]
    fn trail_leads_through_a_dry_gallery_to_a_skylight() {
        let map = Fjord::new(731);
        let mut last_ground = 12.0;
        for i in 8..=104 {
            let x = -(i as f32);
            let z = -6.0 - ((-x - 8.0) * 0.79).min(19.0) - 15.0 * smooth(47.0, 94.0, -x);
            // Probe the walking surface from outside, including the entrance
            // where the height map itself rises into the overhanging cliff.
            let ground = (1..=130)
                .rev()
                .map(|n| n as f32 * 0.1)
                .find(|&y| y <= last_ground + 0.8 && map.sdf(x, y, z) <= 0.0)
                .unwrap();
            assert!(
                ground > 4.0 && (ground - last_ground).abs() <= 0.6,
                "step at {x}"
            );
            for offset in [-1.0, 0.0, 1.0] {
                assert!(map.sdf(x, ground + 1.0, z + offset) > 0.0, "wall at {x}");
                assert!(map.sdf(x, ground + 2.5, z + offset) > 0.0, "roof at {x}");
            }
            last_ground = ground;
        }
        assert!(map.sdf(-54.0, 18.0, -26.0) < 0.0);
        assert!(map.sdf(-75.0, 23.0, -35.0) < 0.0);
        assert!(map.sdf(-101.0, 18.0, -40.0) > 0.0);
    }

    #[test]
    fn seeded_coasts_and_passages_continue_beyond_the_bay() {
        let map = Fjord::new(731);
        let repeated = Fjord::new(731);
        let other = Fjord::new(-731);
        let mut sea = false;
        let mut mountain = false;
        let mut passage = false;
        let mut different = false;
        for i in 0..512 {
            let x = i as f32 * 13.0 - 4096.0;
            let z = 2048.0 + i as f32 * 7.0;
            let h = map.height(x, z);
            assert_eq!(h, repeated.height(x, z));
            different |= h != other.height(x, z);
            sea |= h < -5.0;
            mountain |= h > 60.0;
            passage |= h > 25.0 && map.sdf(x, 9.0, z) > 0.0 && map.sdf(x, 19.0, z) < 0.0;
        }
        assert!(sea && mountain && passage && different);
    }

    #[test]
    fn single_samples_match_default_channel_storage() {
        let map = Fjord::new(731);
        let mut block = VoxelBuffer::with_size(Vector3i::splat(1));
        let p = Vector3i::new(-70, 7, -33);
        map.generate_block(VoxelQueryData {
            buffer: &mut block,
            origin_in_voxels: p,
            lod: 0,
        });
        for channel in 0..block.channel_count() {
            let value = map.generate_single(p, channel);
            let raw = if channel == SDF {
                real_to_raw_voxel(value.as_real(), block.channel_depth(channel))
            } else {
                value.as_raw()
            };
            assert_eq!(block.get_voxel(0, 0, 0, channel), raw);
        }
    }

    #[test]
    fn home_pad_overlooks_water_and_a_ridge() {
        for seed in [731, 0, -1808] {
            let map = Fjord::new(seed);
            for z in -6..=6 {
                for x in -7..=7 {
                    assert_eq!(map.height(x as f32, z as f32), 12.0);
                    assert_eq!(map.sdf(x as f32, 12.0, z as f32), 0.0);
                }
            }
            assert!(map.height(0.0, -13.0) > 10.0);
            assert!(map.height(-21.0, -58.0) < 0.0);
            assert!(map.height(-91.0, -213.0) > 55.0);
        }
    }

    #[test]
    fn aligned_samples_match_across_lods_and_block_edges() {
        let map = Fjord::new(731);
        let size = Vector3i::new(9, 17, 7);
        let mut block = VoxelBuffer::with_size(size);
        block.set_channel_depth(SDF, ChannelDepth::Bit32);
        for lod in 0..=5 {
            for origin in [
                Vector3i::new(-48, 0, -32),
                Vector3i::new(-48 + (8 << lod), 0, -32),
            ] {
                map.generate_block(VoxelQueryData {
                    buffer: &mut block,
                    origin_in_voxels: origin,
                    lod,
                });
                for z in 0..size.z {
                    for x in 0..size.x {
                        for y in 0..size.y {
                            let p = origin + Vector3i::new(x << lod, y << lod, z << lod);
                            assert_eq!(
                                block.get_voxel_f(x, y, z, SDF),
                                map.generate_single(p, SDF).as_real()
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn distant_vertical_blocks_are_uniform_even_on_reuse() {
        let map = Fjord::new(731);
        let mut block = VoxelBuffer::with_size(Vector3i::splat(16));
        for y in [-128, 160] {
            block.set_voxel_f(0.0, 0, 0, 0, SDF);
            let result = map.generate_block(VoxelQueryData {
                buffer: &mut block,
                origin_in_voxels: Vector3i::new(0, y, 0),
                lod: 2,
            });
            assert!(result.max_lod_hint);
            assert_eq!(block.channel_compression(SDF), Compression::Uniform);
            assert_eq!(
                block.get_voxel_f(0, 0, 0, SDF).signum(),
                (y as f32).signum()
            );
        }
    }
}
