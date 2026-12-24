//! Seeded mountain coast for the fjord demo. World units are metres, sea level is zero.
//!
//! A block is filled four columns of a row at a time (`column_4`): the nine
//! noises a column takes go through the 2D lane kernel of
//! [`super::noise_lanes`], once for the four where the column on its own
//! makes nine calls of the crate, and the arithmetic between them runs on
//! four lanes. The height and the column of one position are
//! [`Fjord::height`] and `Fjord::column`, a scalar at a time, as the
//! queries of a demo and the tests take them; both give the same bits.

use super::base::{GenResult, VoxelGenerator, VoxelQueryData, VoxelSingleValue};
use super::noise::noise_lanes_enabled;
use super::noise_lanes::open_simplex_2d_4;
use crate::math::Vector3i;
use crate::storage::voxel_buffer::{
    real_to_raw_voxel, MIXEL4_DEFAULT_INDICES, MIXEL4_DEFAULT_WEIGHTS,
};
use crate::storage::ChannelId;
use fastnoise_lite::FastNoiseLite;
use wide::{f32x4, CmpGt, CmpLt};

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

/// [`mix`], [`smooth`] and [`length`] on four lanes: the same operation on
/// each, so a lane gives what the scalar gives on it.
fn mix_4(a: f32x4, b: f32x4, t: f32x4) -> f32x4 {
    a + (b - a) * t
}

fn smooth_4(a: f32, b: f32, x: f32x4) -> f32x4 {
    let t = clamp_4((x - a) / (b - a), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn length_4(x: f32x4, z: f32x4) -> f32x4 {
    (x * x + z * z).sqrt()
}

/// `f32::clamp` on four lanes: below the minimum the minimum, above the
/// maximum the maximum, and what is neither as it is.
fn clamp_4(x: f32x4, min: f32, max: f32) -> f32x4 {
    let below = x.cmp_lt(f32x4::splat(min));
    let above = x.cmp_gt(f32x4::splat(max));
    below.blend(f32x4::splat(min), above.blend(f32x4::splat(max), x))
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

/// A [`Column`] of four columns at once: each of its four numbers four wide.
struct LaneColumn {
    height: f32x4,
    floor: f32x4,
    ceiling: f32x4,
    wall: f32x4,
}

impl Column {
    fn sdf(&self, y: f32) -> f32 {
        let rise = y - self.floor;
        let edge = self.wall - 0.18 * (rise - 3.0).abs();
        let tunnel = rise.min(self.ceiling - y).min(edge);
        (y - self.height).max(tunnel).clamp(-BAND, BAND)
    }
}

/// A rounded excavation above a sloping floor. Bounds include the full
/// displacement and the transition back to the original rock field.
#[derive(Clone, Copy)]
struct Passage {
    start: [f32; 3],
    delta: [f32; 3],
    inv_length_sq: f32,
    profile: [f32; 3],
    low: [f32; 3],
    high: [f32; 3],
}

impl Passage {
    fn new(start: [f32; 3], end: [f32; 3], profile: [f32; 3]) -> Option<Self> {
        let [radius, height, roughness] = profile;
        if !start.iter().chain(&end).all(|c| c.abs() <= 8192.)
            || !(1.5..=64.).contains(&radius)
            || !(2.0..=96.).contains(&height)
            || !(0.0..=2.0).contains(&roughness)
            || start[1].min(end[1]) < BED
            || start[1].max(end[1]) + height + roughness > PEAK
        {
            return None;
        }
        let delta = std::array::from_fn(|i| end[i] - start[i]);
        let length_sq = delta[0] * delta[0] + delta[2] * delta[2];
        if length_sq < 0.0001 && delta[1] != 0. {
            return None;
        }
        let margin = radius + roughness + 2.;
        let low = [
            start[0].min(end[0]) - margin,
            start[1].min(end[1]) - 2.,
            start[2].min(end[2]) - margin,
        ];
        let high = [
            start[0].max(end[0]) + margin,
            start[1].max(end[1]) + height + roughness + 2.,
            start[2].max(end[2]) + margin,
        ];
        Some(Self {
            start,
            delta,
            profile,
            low,
            high,
            inv_length_sq: 1. / length_sq.max(0.0001),
        })
    }

    fn intersects(&self, lo: [f32; 3], hi: [f32; 3]) -> bool {
        (0..3).all(|i| self.low[i] <= hi[i] && self.high[i] >= lo[i])
    }

    fn sample(&self, p: [f32; 3], noise: &FastNoiseLite) -> f32 {
        if !self.intersects(p, p) {
            return -BAND;
        }
        let [x, y, z] = p;
        let [dx, dy, dz] = self.delta;
        let u = x - self.start[0];
        let v = z - self.start[2];
        let t = ((u * dx + v * dz) * self.inv_length_sq).clamp(0., 1.);
        let rise = y - (self.start[1] + dy * t);
        let [radius, height, roughness] = self.profile;
        let r = length(u - t * dx, v - t * dz);
        let arch = (rise / height - 0.48).max(0.) / 0.52;
        let wall = radius * (1. - 0.39 * arch * arch) - r;
        let edge = wall.min(height - rise);
        if edge < -2. - roughness || rise < -2. {
            return -BAND;
        }
        let displacement = if roughness > 0. {
            roughness * noise.get_noise_3d(x * 0.41, y * 0.53, z * 0.41)
        } else {
            0.
        };
        let cut = rise.min(edge + displacement);
        // Keep the zero crossing, and leave the field untouched beyond two metres.
        mix(-BAND, cut, smooth(-2., -0.5, cut))
    }
}

/// A continuous coastline with a sheltered starting cove around the origin.
pub struct Fjord {
    noise: FastNoiseLite,
    passages: Vec<Passage>,
}

impl Fjord {
    pub fn new(seed: i32) -> Self {
        let mut noise = FastNoiseLite::with_seed(seed);
        noise.set_frequency(Some(1.0));
        Self {
            noise,
            passages: Vec::new(),
        }
    }

    /// Build an immutable field from triples of floor endpoints and profile
    /// (radius, clearance, displacement). Equal endpoints describe a chamber.
    pub fn with_passages(seed: i32, triples: &[[f32; 3]]) -> Option<Self> {
        if triples.len() > 3 * 256 || !triples.len().is_multiple_of(3) {
            return None;
        }
        let mut field = Self::new(seed);
        for values in triples.chunks_exact(3) {
            field
                .passages
                .push(Passage::new(values[0], values[1], values[2])?);
        }
        Some(field)
    }

    pub fn reseeded(&self, seed: i32) -> Self {
        let mut field = Self::new(seed);
        field.passages = self.passages.clone();
        field
    }

    fn excavate(&self, base: f32, p: [f32; 3], cuts: &[Passage]) -> f32 {
        cuts.iter()
            .fold(base, |sdf, cut| sdf.max(cut.sample(p, &self.noise)))
            .min(BAND)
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
        self.excavate(self.column(x, z).sdf(y), [x, y, z], &self.passages)
    }

    /// [`sample`](Self::sample) of the four columns `(x[k], z[k])` at one
    /// scale, each in the bits of the crate on it. The noise is one 2D
    /// OpenSimplex2 sample, whose frequency here is 1.0 — a multiplication
    /// the crate makes and that leaves every value it is given — so the four
    /// go through the lane kernel; with the lanes off, each is one call of
    /// the crate.
    #[inline]
    fn sample_4(&self, x: f32x4, z: f32x4, scale: f32) -> f32x4 {
        let (x, z) = (x / scale, z / scale);
        if noise_lanes_enabled() {
            return f32x4::from(open_simplex_2d_4(
                self.noise.seed,
                x.to_array(),
                z.to_array(),
            ));
        }
        let mut value = [0.0; 4];
        for (k, value) in value.iter_mut().enumerate() {
            *value = self
                .noise
                .get_noise_2d(x.as_array_ref()[k], z.as_array_ref()[k]);
        }
        f32x4::from(value)
    }

    /// [`height`](Self::height) of the four columns `(x[k], z[k])`, `k` in
    /// `0..4`, each in the bits of the height on its own: the same operations
    /// on four lanes, and a branch a blend on the condition of it.
    fn height_4(&self, x: f32x4, z: f32x4) -> f32x4 {
        let hills = self.sample_4(x, z, 83.0);
        let rock = self.sample_4(x + 154.0, z, 32.0);
        let grit = self.sample_4(x, z + 64.0, 12.0);
        let u = x + 7.0 * hills + 2.0 * rock;
        let v = z + 8.0 * self.sample_4(x - 64.0, z, 106.0) + 1.5 * grit;
        let coast = self.sample_4(u, v, 330.0);
        let fold = self.sample_4(u - 235.0, v, 157.0).abs();
        let upland = smooth_4(0.07, 0.95, coast);
        let mut h = 7.0 + coast * 34.0 + 10.0 * hills + upland * (61.0 - 48.0 * fold);
        let mut relief = f32x4::ONE;

        // Taper the inlet into the surrounding coast. Its two sides are offset
        // so the view from the house looks between them into the next valley.
        let basin = length_4(x * 1.25, z + 102.0);
        let outer = smooth_4(137.0, 220.0, basin);
        let peak = |cx: f32, cz: f32, top: f32, sx: f32, sz: f32| {
            top - length_4((u - cx) * sx, (v - cz) * sz)
        };
        let ridge = peak(-91.0, -213.0, 106.0, 0.93, 1.39)
            .fast_max(peak(-30.0, -232.0, 84.0, 1.12, 1.05))
            .fast_max(peak(41.0, -189.0, 73.0, 0.88, 1.02))
            - 17.0 * fold;
        let west = peak(-68.0, -28.0, 42.0, 0.89, 0.71)
            .fast_max(peak(-114.0, -98.0, 56.0, 1.17, 0.83))
            .fast_min((-u - 37.0) * 1.72 + 42.0 * smooth_4(-53.0, -23.0, z));
        let east = peak(66.0, -69.0, 45.0, 1.18, 0.83).fast_max(peak(87.0, 8.0, 32.0, 0.74, 0.75));
        let isles =
            peak(1.0, -83.0, 8.5, 0.48, 0.77).fast_max(peak(-68.0, -127.0, 7.5, 0.49, 0.62));
        let point = 14.0 - 0.45 * length_4(u * 0.84, v - 4.0);
        let bay = ridge
            .fast_max(west)
            .fast_max(east)
            .fast_max(isles)
            .fast_max(point)
            .fast_max(f32x4::splat(-22.0));
        let in_basin = basin.cmp_lt(f32x4::splat(220.0));
        h = in_basin.blend(mix_4(bay, h, outer), h);
        relief = in_basin.blend(
            mix_4(
                f32x4::splat(0.36),
                f32x4::ONE,
                smooth_4(10.0, 45.0, h).fast_max(outer),
            ),
            relief,
        );

        // Tilt the strata with the large folds. The ledges fade into beaches.
        let strata = (h + 3.0 * hills + rock) / 9.0;
        let phase = strata - strata.floor();
        h += 6.0 * (smooth_4(0.25, 0.75, phase) - phase) * smooth_4(3.0, 19.0, h);
        h += relief * (4.5 * rock + 1.2 * grit);

        // House pad, grassy lip and a footpath down to the western rock face.
        let ax = x.abs();
        let az = z.abs();
        let lip = length_4(
            (ax - 7.0).fast_max(f32x4::ZERO),
            (az - 6.0).fast_max(f32x4::ZERO),
        );
        let lawn = 12.0 - 0.13 * lip;
        let pad = mix_4(lawn, h, smooth_4(7.0, 23.0, lip));
        let trail = (z + 6.0 + clamp_4((-x - 8.0) * 0.79, 0.0, 19.0)).abs();
        let path = smooth_4(8.0, 14.0, -x)
            * (f32x4::ONE - smooth_4(3.0, 11.0, trail))
            * (f32x4::ONE - smooth_4(38.0, 46.0, -x));
        let at_home = ax.cmp_lt(f32x4::splat(48.0)) & az.cmp_lt(f32x4::splat(40.0));
        let pad = mix_4(pad, 12.0 - 7.0 * smooth_4(8.0, 32.0, -x), path);
        h = at_home.blend(pad, h);
        clamp_4(h, BED, PEAK)
    }

    /// [`column`](Self::column) of the four columns `(x[k], z[k])`, `k` in
    /// `0..4`, each in the bits of the column on its own: nine calls of the
    /// lane kernel for the four, where the four on their own make thirty-six
    /// of the crate, and the arithmetic between them on four lanes. A noise
    /// a call takes the value of (`coast` and `fold` of `u` and `v`) is taken
    /// once the four have that value, as the column takes it.
    fn column_4(&self, x: [f32; 4], z: [f32; 4]) -> [Column; 4] {
        let (x, z) = (f32x4::from(x), f32x4::from(z));
        let height = self.height_4(x, z);
        // Two intersecting contour families, with a gently undulating floor.
        let a = self.sample_4(x + 310.0, z, 125.0).abs();
        let b = self.sample_4(x, z - 120.0, 98.0).abs();
        let undulation = self.sample_4(x, z, 52.0);
        let radial = length_4(x, z);
        let wall = (4.0 - (a * 29.0).fast_min(b * 23.0)).fast_min(radial - 86.0);
        let floor = 5.0 + 2.7 * undulation;
        let roof = 5.0 + 0.9 * wall;

        // A wide, dry gallery from the path into the mountain. It opens
        // into a chamber and joins the contour tunnels beyond the bend.
        let axis = -25.0 - 15.0 * smooth_4(47.0, 94.0, -x);
        let chamber = 1.0 - smooth_4(3.0, 23.0, (x + 75.0).abs());
        let gallery = (6.0 + 5.0 * chamber + undulation - (z - axis).abs())
            .fast_min(-x - 31.0)
            .fast_min(x + 122.0);
        let blend = smooth_4(-6.0, 0.0, gallery);
        let gallery_wall = wall.fast_max(gallery);
        let gallery_floor = mix_4(
            floor,
            5.0 + 0.65 * undulation * smooth_4(42.0, 60.0, -x),
            blend,
        );
        let gallery_roof = mix_4(roof, 6.0 + gallery_wall * 0.65 + undulation, blend);
        let in_gallery = x.cmp_lt(f32x4::splat(-7.0))
            & x.cmp_gt(f32x4::splat(-146.0))
            & z.abs().cmp_lt(f32x4::splat(76.0));
        let lane = LaneColumn {
            height,
            wall: in_gallery.blend(gallery_wall, wall),
            floor: in_gallery.blend(gallery_floor, floor),
            ceiling: in_gallery.blend(gallery_floor + gallery_roof, floor + roof),
        };
        let [height, floor, ceiling, wall] =
            [lane.height, lane.floor, lane.ceiling, lane.wall].map(f32x4::to_array);
        std::array::from_fn(|k| Column {
            height: height[k],
            floor: floor[k],
            ceiling: ceiling[k],
            wall: wall[k],
        })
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
        // VoxelBuffer traverses ZXY rows with contiguous Y values. Take the
        // columns of a row four at a time and dispatch storage depth once per
        // block.
        let lo = [origin.x as f32, bottom, origin.z as f32];
        let hi = [
            lo[0] + step * size.x as f32,
            top,
            lo[2] + step * size.z as f32,
        ];
        let cuts: Vec<_> = self
            .passages
            .iter()
            .filter(|cut| cut.intersects(lo, hi))
            .copied()
            .collect();
        let depth = input.buffer.channel_depth(SDF);
        // The four columns of the row from the one the current group began
        // at on, taken when the row reaches that column.
        let mut group: [Column; 4] = Default::default();
        for z in 0..size.z {
            let world_z = origin.z as f32 + step * z as f32;
            input.buffer.read_write_area(
                Vector3i::new(0, 0, z),
                Vector3i::new(size.x, size.y, z + 1),
                SDF,
                |p, _| {
                    // The first voxel of a group is where its four columns are
                    // taken, each where the column on its own is taken; the
                    // columns past the last group of four are the lanes of a
                    // group the block ends within.
                    if p.y == 0 && p.x % 4 == 0 {
                        let xs = [0, 1, 2, 3].map(|k| origin.x as f32 + step * (p.x + k) as f32);
                        group = self.column_4(xs, [world_z; 4]);
                    }
                    let y = bottom + step * p.y as f32;
                    let original = group[(p.x % 4) as usize].sdf(y);
                    let value = if cuts.is_empty() {
                        original
                    } else {
                        self.excavate(original, [lo[0] + step * p.x as f32, y, world_z], &cuts)
                    };
                    real_to_raw_voxel(value, depth)
                },
            );
        }
        input.buffer.compress_uniform_channels();
        GenResult::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::noise::set_noise_lanes;
    use crate::storage::{ChannelDepth, Compression, VoxelBuffer};

    #[test]
    fn separate_passages_preserve_the_shelf_and_match_block_samples() {
        let cuts = [
            [-83., -16., -59.],
            [-61., -16., -59.],
            [3.5, 5., 0.6],
            [-72., -6., -77.],
            [-72., -6., -42.],
            [3., 5., 0.5],
        ];
        let map = Fjord::with_passages(731, &cuts).unwrap();
        for (height, air) in [(-14., true), (-9., false), (-4., true)] {
            assert_eq!(map.sdf(-72., height, -59.) > 0., air);
        }
        for lod in 0..=3 {
            for x in [-96, -80, -64] {
                let origin = Vector3i::new(x, -18, -70);
                let mut block = VoxelBuffer::with_size(Vector3i::new(16, 16, 16));
                block.set_channel_depth(SDF, ChannelDepth::Bit32);
                map.generate_block(VoxelQueryData {
                    buffer: &mut block,
                    origin_in_voxels: origin,
                    lod,
                });
                for z in 0..16 {
                    for x in 0..16 {
                        for y in 0..16 {
                            let p = origin + Vector3i::new(x << lod, y << lod, z << lod);
                            assert_eq!(
                                block.get_voxel_f(x, y, z, SDF),
                                map.sdf(p.x as f32, p.y as f32, p.z as f32)
                            );
                        }
                    }
                }
            }
        }
        assert!(Fjord::with_passages(731, &cuts[1..]).is_none());
        let mut invalid = cuts;
        invalid[0][0] = f32::NAN;
        assert!(Fjord::with_passages(731, &invalid).is_none());
    }

    /// Puts the lanes back as they were when it goes out of scope.
    struct LanesAsTheyWere(bool);

    impl Drop for LanesAsTheyWere {
        fn drop(&mut self) {
            set_noise_lanes(self.0);
        }
    }

    /// The four numbers of a column, to compare them in their bits.
    fn column_bits(column: &Column) -> [u32; 4] {
        [
            column.height.to_bits(),
            column.floor.to_bits(),
            column.ceiling.to_bits(),
            column.wall.to_bits(),
        ]
    }

    /// Positions a column of the fjord is taken at: every whole one around the
    /// starting cove, where the inlet, the house pad and the gallery each
    /// begin and end between two of them, and a sparse grid over fractions
    /// out to the world's regions.
    fn positions() -> Vec<(f32, f32)> {
        let mut positions = Vec::new();
        for z in -80..80 {
            for x in -120..120 {
                positions.push((x as f32, z as f32));
            }
        }
        for i in 0..64 {
            for j in 0..64 {
                positions.push((
                    i as f32 * 131.0 - 4096.0 + 0.25,
                    j as f32 * 197.0 - 4096.0 - 0.5,
                ));
            }
        }
        positions
    }

    #[test]
    fn four_columns_are_the_four_taken_one_at_a_time() {
        // A block takes four columns of a row at a time, the noises on the
        // lane kernels and the arithmetic on four lanes. On the lanes and off
        // them, each of the four is the column taken on its own, in every bit
        // of its four numbers.
        let map = Fjord::new(731);
        let positions = positions();
        assert_eq!(positions.len() % 4, 0);
        let mut columns = 0;
        let mut different = 0;
        let mut first = None;
        let mut in_gallery = 0;
        for lanes in [true, false] {
            let _restore = LanesAsTheyWere(set_noise_lanes(lanes));
            for at in (0..positions.len()).step_by(4) {
                let x = std::array::from_fn(|k| positions[at + k].0);
                let z = std::array::from_fn(|k| positions[at + k].1);
                let four = map.column_4(x, z);
                for k in 0..4 {
                    let column = map.column(x[k], z[k]);
                    if lanes {
                        in_gallery +=
                            usize::from(x[k] < -7.0 && x[k] > -146.0 && z[k].abs() < 76.0);
                    }
                    columns += 1;
                    if column_bits(&four[k]) != column_bits(&column) {
                        different += 1;
                        first = first.or(Some((
                            lanes,
                            x[k],
                            z[k],
                            column_bits(&four[k]),
                            column_bits(&column),
                        )));
                    }
                }
            }
        }
        println!("{columns} columns, {different} different, {in_gallery} in the gallery");
        assert_eq!(columns, 2 * positions.len());
        assert!(in_gallery > 0, "no column lies in the gallery");
        assert_eq!(different, 0, "the first column that differs: {first:?}");
    }

    #[test]
    fn blocks_are_the_single_samples_on_every_width_and_lod() {
        // A block of a width that leaves none and one to three columns past
        // the last group of four, on every LOD up to four, from the bottom
        // layer a block of which samples to the top one: four columns at a
        // time fill what the single samples fill, voxel for voxel and in the
        // same bits, on the lanes and off them. The origins put a column 86
        // from the origin, where what the wall takes off is a zero (`(86,
        // 0)`), in a group and at the end of one.
        let map = Fjord::new(731);
        for lanes in [true, false] {
            let _restore = LanesAsTheyWere(set_noise_lanes(lanes));
            for lod in 0..=4 {
                for width in 1..=9 {
                    let size = Vector3i::new(width, 6, 3);
                    for origin in [
                        Vector3i::new(-37, -64, -11),
                        Vector3i::new(-37, -2, -11),
                        Vector3i::new(-11, 2, -60),
                        Vector3i::new(-37, 48, -11),
                        Vector3i::new(-37, 126, -11),
                        Vector3i::new(84, 3, -2),
                        Vector3i::new(83, 3, -2),
                        Vector3i::new(1000, -8, 1000),
                        Vector3i::new(-112, 4, -40),
                    ] {
                        let mut block = VoxelBuffer::with_size(size);
                        block.set_channel_depth(SDF, ChannelDepth::Bit32);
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
                                        block.get_voxel(x, y, z, SDF),
                                        real_to_raw_voxel(
                                            map.generate_single(p, SDF).as_real(),
                                            ChannelDepth::Bit32
                                        ),
                                        "voxel {p:?}, lanes {lanes}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }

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
