//! What the noise of the generators and of the noise nodes of a graph is
//! built from: the domain warp that moves the positions a noise samples, and
//! a noise with its warp, ready to sample. They are upstream's
//! `ZN_FastNoiseLiteGradient` and `ZN_FastNoiseLite` around the FastNoiseLite
//! library, which Godot's `FastNoiseLite` uses as well.
//!
//! [`NoiseSampler::get_noise_2d_4`] and [`NoiseSampler::get_noise_3d_4`] sample
//! four positions at a time, as the noise nodes of a compiled graph and the
//! `Noise` and `HeightmapNoise` generators ask for them, and the fjord of
//! the demo samples its nine noises through the 2D lane kernel the same way,
//! four columns at a time. A noise of the OpenSimplex2 kind with no warp and
//! no transform of a `FastNoise2` resource — one sample, or the octaves of an
//! FBm, a Ridged or a PingPong fractal, under any of the rotations in 3D —
//! goes to the lane kernels of [`super::noise_lanes`], which give the bits of
//! the crate; any other is four calls of the scalar path. The kernel of one
//! sample is inlined into the loop that asks for it; the octaves of a fractal
//! are folded by a call.

use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::generators::noise_lanes::{self, open_simplex_2d_4, open_simplex_3d_4};
use crate::generators::simple::NoiseConfig;
use crate::math::interval::{Interval, Interval2, Interval3};
/// Configuration types from the exact noise implementation used by the core.
pub use fastnoise_lite::{
    CellularDistanceFunction, CellularReturnType, DomainWarpType, FastNoiseLite, FractalType,
    NoiseType, RotationType3D,
};

/// The library's own domain warp amplitude, which an unset one keeps.
const DEFAULT_WARP_AMPLITUDE: f32 = 1.0;

// Four-wide OpenSimplex2 costs more than scalar sampling on Apple Silicon
// in the release measurements (M5 Pro). Keep the four-position API and
// the vectorized terrain math. Only the noise kernel changes. Debug builds
// keep the wrapping lane kernels for extreme inputs checked by parity tests.
static LANES: AtomicBool = AtomicBool::new(!cfg!(all(
    target_os = "macos",
    target_arch = "aarch64",
    not(debug_assertions)
)));

/// Test and benchmark switch: whether the lane kernels are taken — by
/// [`NoiseSampler::get_noise_2d_4`] and [`NoiseSampler::get_noise_3d_4`], and
/// by the fjord of the demo, which samples through the 2D one directly.
/// Returns what it was. A noise the lanes give is the crate's bits, so
/// nothing a terrain generates depends on it.
#[doc(hidden)]
pub fn set_noise_lanes(enabled: bool) -> bool {
    LANES.swap(enabled, Ordering::Relaxed)
}

/// Whether the lane kernels are taken: what the fjord of the demo reads for
/// the noises it samples through the 2D kernel directly, as
/// [`NoiseSampler::lane_kernel`] does for a sampler.
#[inline]
pub(crate) fn noise_lanes_enabled() -> bool {
    LANES.load(Ordering::Relaxed)
}

/// A domain warp: upstream's `ZN_FastNoiseLiteGradient`. The gradient of a
/// FastNoiseLite sampler moves every position, by up to `amplitude`. A setting
/// left unset is the library's own default.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WarpConfig {
    pub noise_type: Option<DomainWarpType>,
    pub seed: Option<i32>,
    pub frequency: Option<f32>,
    pub amplitude: Option<f32>,
    pub fractal_type: Option<FractalType>,
    pub fractal_octaves: Option<i32>,
    pub fractal_lacunarity: Option<f32>,
    pub fractal_gain: Option<f32>,
    pub rotation_type_3d: Option<RotationType3D>,
}

impl WarpConfig {
    /// The sampler that moves positions.
    pub fn build(&self) -> FastNoiseLite {
        let mut warp = FastNoiseLite::new();
        warp.set_domain_warp_type(self.noise_type);
        warp.set_seed(self.seed);
        warp.set_frequency(self.frequency);
        warp.set_domain_warp_amp(self.amplitude);
        warp.set_fractal_type(self.fractal_type);
        warp.set_fractal_octaves(self.fractal_octaves);
        warp.set_fractal_lacunarity(self.fractal_lacunarity);
        warp.set_fractal_gain(self.fractal_gain);
        warp.set_rotation_type_3d(self.rotation_type_3d);
        warp
    }

    /// Upstream's `warp_2d`: where the warp moves `(x, y)`.
    pub fn warp_2d(&self, x: f32, y: f32) -> (f32, f32) {
        self.build().domain_warp_2d(x, y)
    }

    /// Upstream's `warp_3d`: where the warp moves `(x, y, z)`.
    pub fn warp_3d(&self, x: f32, y: f32, z: f32) -> (f32, f32, f32) {
        self.build().domain_warp_3d(x, y, z)
    }

    /// How far the warp can move a position along an axis: the size of its
    /// amplitude.
    pub fn reach(&self) -> f32 {
        self.amplitude.unwrap_or(DEFAULT_WARP_AMPLITUDE).abs()
    }

    /// Upstream's `get_fnl_gradient_range_2d`: a box of positions once every
    /// one in it is moved.
    pub fn range_2d(&self, x: Interval, y: Interval) -> Interval2 {
        let reach = self.reach();
        Interval2 {
            x: Interval::new(x.min - reach, x.max + reach),
            y: Interval::new(y.min - reach, y.max + reach),
        }
    }

    /// Upstream's `get_fnl_gradient_range_3d`.
    pub fn range_3d(&self, x: Interval, y: Interval, z: Interval) -> Interval3 {
        let reach = self.reach();
        Interval3 {
            x: Interval::new(x.min - reach, x.max + reach),
            y: Interval::new(y.min - reach, y.max + reach),
            z: Interval::new(z.min - reach, z.max + reach),
        }
    }
}

/// A noise with its warp, built once to sample many positions. A sample is
/// upstream's `ZN_FastNoiseLite::get_noise_2d` and `get_noise_3d`: the offset
/// shifts the position, a warp moves it, and the noise samples it there. Godot's
/// `FastNoiseLite` samples in the same order (measured in 4.7.2).
///
/// The noise is changed through [`Self::sampler_mut`] alone, and the lane
/// kernels are taken only while the crate's private settings of it are what
/// its fields give, as its setters leave them: [`Self::new`] builds the noise
/// through the setters, [`Self::from_noise`] works the settings out again,
/// and a borrow of the noise puts them in step when it ends.
pub struct NoiseSampler {
    fast_noise2: Option<crate::generators::fast_noise2::Source>,
    noise: FastNoiseLite,
    warp: Option<FastNoiseLite>,
    offset: [f32; 3],
    terrace: Option<crate::generators::fast_noise2::Terrace>,
    remap: Option<crate::generators::fast_noise2::Remap>,
    /// Whether the crate's private settings of `noise` are worked out from its
    /// fields, so that they are as its setters leave them and what the lanes
    /// work out again from the fields is what the crate samples by. Not while
    /// the noise is borrowed through [`NoiseSampler::sampler_mut`], which may
    /// have a field written into it directly, nor after a borrow that was
    /// forgotten.
    in_step: bool,
}

impl NoiseSampler {
    pub fn new(config: &NoiseConfig) -> Self {
        Self {
            fast_noise2: config.fast_noise2.clone(),
            noise: config.build(),
            warp: config.warp.as_deref().map(WarpConfig::build),
            offset: config.offset,
            terrace: config.terrace,
            remap: config.remap,
            in_step: true,
        }
    }

    /// The sampler of a noise as it is: no warp, no offset, no transform, so
    /// a position is sampled where it is given. The range analysis moves and
    /// grows the box of a noise before it looks at it, and takes its
    /// transforms of the range afterwards.
    ///
    /// The noise may have been built anywhere, a field written into it
    /// directly: the crate's private settings are worked out again from its
    /// fields first, so that the lanes give the crate's bits. Of a noise the
    /// crate's setters built, that changes nothing.
    pub fn from_noise(mut noise: FastNoiseLite) -> Self {
        put_in_step(&mut noise);
        Self {
            fast_noise2: None,
            noise,
            warp: None,
            offset: [0.0; 3],
            terrace: None,
            remap: None,
            in_step: true,
        }
    }

    /// The transforms of a `FastNoise2` resource, in the order it applies them.
    fn transform(&self, value: f32) -> f32 {
        let value = match self.terrace {
            Some(terrace) => terrace.apply(value),
            None => value,
        };
        match self.remap {
            Some(remap) => remap.apply(value),
            None => value,
        }
    }

    /// The sampler as it takes a position it is given: no warp, no offset.
    pub fn sampler(&self) -> &FastNoiseLite {
        &self.noise
    }

    /// The noise as it takes a position it is given, borrowed to change its
    /// settings.
    ///
    /// A setting the crate keeps a private derivative of goes through its
    /// setter — `set_noise_type`, `set_rotation_type_3d`, `set_fractal_octaves`
    /// and `set_fractal_gain` —, which keeps the crate in step at once.
    /// Written into its field directly, the crate goes on sampling by what it
    /// worked out before until the borrow ends, and then the borrow works the
    /// crate's settings out again from the fields, as the setter would have
    /// made them. So the lanes, which work the derivatives out again from the
    /// fields, give the crate's bits either way. `seed` and `frequency` have
    /// no derivative: they are written into their fields as they are.
    ///
    /// The borrow has to end as a borrow does. One that is forgotten puts
    /// nothing back in step, and the lanes are left out of the sampler from
    /// there on — its four are four calls of the scalar path, the crate's bits
    /// —, until the noise is borrowed again.
    pub fn sampler_mut(&mut self) -> SamplerMut<'_> {
        self.in_step = false;
        SamplerMut(self)
    }

    /// Noise of the 2D position `(x, y)`, shifted by the offset's x and y.
    pub fn get_noise_2d(&self, x: f32, y: f32) -> f32 {
        let (x, y) = (x + self.offset[0], y + self.offset[1]);
        let (x, y) = match &self.warp {
            Some(warp) => warp.domain_warp_2d(x, y),
            None => (x, y),
        };
        self.transform(match &self.fast_noise2 {
            Some(source) => source.sample(&self.noise, [x, y]),
            None => self.noise.get_noise_2d(x, y),
        })
    }

    /// FastNoise2 GenTileable2D samples a circle per axis in four dimensions.
    pub fn tileable_2d(&self, x: u32, y: u32, width: u32, height: u32) -> Option<f32> {
        if width == 0 || height == 0 {
            return None;
        }
        let source = self.fast_noise2.as_ref()?;
        let p = crate::generators::fast_noise2::tile_position(x, y, width, height);
        Some(self.transform(source.sample(&self.noise, p)))
    }

    /// Sample grayscale intensities in row order. For tileable images each
    /// axis has only width or height distinct points on its circle.
    pub fn sample_image(
        &self,
        width: u32,
        height: u32,
        tileable: bool,
        mut emit: impl FnMut(f32),
    ) -> bool {
        if tileable {
            use super::fast_noise2::tile_axis;
            let Some(source) = self.fast_noise2.as_ref() else {
                return false;
            };
            let mut columns = Vec::new();
            if columns.try_reserve_exact(width as usize).is_err() {
                return false;
            }
            columns.extend((0..width).map(|x| tile_axis(x, width)));
            for row in 0..height {
                let (y, w) = tile_axis(row, height);
                for &(x, z) in &columns {
                    let sample = self.transform(source.sample(&self.noise, [x, y, z, w]));
                    emit(0.5 * sample + 0.5);
                }
            }
        } else {
            for y in 0..height {
                for x in 0..width {
                    emit(0.5 * self.get_noise_2d(x as f32, y as f32) + 0.5);
                }
            }
        }
        true
    }

    /// Noise of the 3D position `(x, y, z)`.
    pub fn get_noise_3d(&self, x: f32, y: f32, z: f32) -> f32 {
        let (x, y, z) = (x + self.offset[0], y + self.offset[1], z + self.offset[2]);
        let (x, y, z) = match &self.warp {
            Some(warp) => warp.domain_warp_3d(x, y, z),
            None => (x, y, z),
        };
        self.transform(match &self.fast_noise2 {
            Some(source) => source.sample(&self.noise, [x, y, z]),
            None => self.noise.get_noise_3d(x, y, z),
        })
    }

    /// Noise of the four 2D positions `(x[k], y[k])`, `k` in `0..4`, each in
    /// the bits of [`Self::get_noise_2d`] on it.
    ///
    /// Always inlined, into the loop that calls it: the kernel of one sample
    /// reaches the loop through this wrapper, and as a call it costs a block
    /// a fifth more. Not left to a hint, which the size of the wrapper
    /// decides.
    #[inline(always)]
    pub fn get_noise_2d_4(&self, x: [f32; 4], y: [f32; 4]) -> [f32; 4] {
        if let Some((seed, frequency)) = self.lane_kernel() {
            let [ox, oy, _] = self.offset;
            return open_simplex_2d_4(seed, place(x, ox, frequency), place(y, oy, frequency));
        }
        // The octaves of a fractal, folded by a call: the kernel runs once an
        // octave in there, and most samples are one.
        if let Some(values) = self.lane_fractal_2d(x, y) {
            return values;
        }
        let mut value = [0.0; 4];
        for k in 0..4 {
            value[k] = self.get_noise_2d(x[k], y[k]);
        }
        value
    }

    /// Noise of the four 3D positions `(x[k], y[k], z[k])`, `k` in `0..4`,
    /// each in the bits of [`Self::get_noise_3d`] on it.
    ///
    /// Always inlined, as [`Self::get_noise_2d_4`] is.
    #[inline(always)]
    pub fn get_noise_3d_4(&self, x: [f32; 4], y: [f32; 4], z: [f32; 4]) -> [f32; 4] {
        // The kernel turns the 3D lattice as the crate does by default, so a
        // sample behind another rotation is the lane fractal's. The rotation
        // is a public field of the noise, and the crate goes by a transform of
        // it that it keeps private and its setter keeps in step; the lanes
        // work the turn out again from the field. So this gate may go by the
        // field only while the crate is in step with it: `lane_kernel` and the
        // lane fractals ask that first, and a noise it does not hold is the
        // scalar path's.
        let kernel = if self.noise.rotation_type_3d == RotationType3D::None {
            self.lane_kernel()
        } else {
            None
        };
        if let Some((seed, frequency)) = kernel {
            let [ox, oy, oz] = self.offset;
            return open_simplex_3d_4(
                seed,
                place(x, ox, frequency),
                place(y, oy, frequency),
                place(z, oz, frequency),
            );
        }
        if let Some(values) = self.lane_fractal_3d(x, y, z) {
            return values;
        }
        let mut value = [0.0; 4];
        for k in 0..4 {
            value[k] = self.get_noise_3d(x[k], y[k], z[k]);
        }
        value
    }

    /// The seed and the frequency the kernel of one sample takes, when this
    /// noise is one OpenSimplex2 sample the lanes give the bits of and the
    /// lanes are on: no fractal — under the three the crate samples an octave
    /// at a time, and under any other setting once, as under none —, no warp,
    /// and nothing of a `FastNoise2` resource, whose terrace and remap would
    /// change what a sample gives.
    ///
    /// Read at each call, not kept from the building: `sampler_mut` may have
    /// changed the noise since. Asked first, [`Self::lanes_in_step`]: the
    /// kernel and the lane fractals go by the fields of the noise, and the
    /// crate by what it worked out from them in private.
    #[inline]
    fn lane_kernel(&self) -> Option<(i32, f32)> {
        let noise = &self.noise;
        let plain = self.lanes_plain()
            && self.lanes_in_step()
            && noise.noise_type == NoiseType::OpenSimplex2
            && !matches!(
                noise.fractal_type,
                FractalType::FBm | FractalType::Ridged | FractalType::PingPong
            );
        (plain && LANES.load(Ordering::Relaxed)).then_some((noise.seed, noise.frequency))
    }

    /// The octaves of an FBm, a Ridged or a PingPong fractal in 2D, when the
    /// lanes are on and nothing of the sampler changes a sample outside the
    /// crate's own noise; `None` when they are not, and for a noise the lanes
    /// do not give, which is the crate's own. Out of line, with the fold: one
    /// sample has its kernel in the wrapper.
    #[inline(never)]
    fn lane_fractal_2d(&self, x: [f32; 4], y: [f32; 4]) -> Option<[f32; 4]> {
        if !self.lanes_plain() || !self.lanes_in_step() || !LANES.load(Ordering::Relaxed) {
            return None;
        }
        let [ox, oy, _] = self.offset;
        noise_lanes::get_noise_2d_4(&self.noise, shift(x, ox), shift(y, oy))
    }

    /// As [`Self::lane_fractal_2d`], in 3D: the octaves of a fractal, or one
    /// sample behind another rotation of the coordinates than the kernel's
    /// own.
    #[inline(never)]
    fn lane_fractal_3d(&self, x: [f32; 4], y: [f32; 4], z: [f32; 4]) -> Option<[f32; 4]> {
        if !self.lanes_plain() || !self.lanes_in_step() || !LANES.load(Ordering::Relaxed) {
            return None;
        }
        let [ox, oy, oz] = self.offset;
        noise_lanes::get_noise_3d_4(&self.noise, shift(x, ox), shift(y, oy), shift(z, oz))
    }

    /// Whether nothing of the sampler changes a sample outside the crate's
    /// own noise: no warp, which moves the position, and nothing of a
    /// `FastNoise2` resource, whose terrace and remap would change what a
    /// sample gives.
    #[inline]
    fn lanes_plain(&self) -> bool {
        self.fast_noise2.is_none()
            && self.warp.is_none()
            && self.terrace.is_none()
            && self.remap.is_none()
    }

    /// Whether the crate's private settings of the noise are in step with its
    /// fields, so that the turn of the 3D coordinates and the bounding of a
    /// fractal, which the lanes work out again from the fields, are what the
    /// crate samples by. Asked before the lanes are taken: not so while the
    /// noise is borrowed through [`Self::sampler_mut`], nor after a borrow
    /// that was forgotten, and then the four are the scalar path's.
    #[inline]
    fn lanes_in_step(&self) -> bool {
        self.in_step
    }
}

/// The noise of a [`NoiseSampler`], borrowed to change its settings: what
/// [`NoiseSampler::sampler_mut`] gives, and the noise itself while it lasts.
/// When it ends, the two settings the crate works out in private — the turn
/// of the 3D coordinates, out of the rotation and the kind, and the bounding
/// of a fractal, out of the octaves and the gain — are worked out again from
/// the fields, as the crate's own setters work them out. See
/// [`NoiseSampler::sampler_mut`] for what a field written directly does.
pub struct SamplerMut<'a>(&'a mut NoiseSampler);

impl Deref for SamplerMut<'_> {
    type Target = FastNoiseLite;

    fn deref(&self) -> &FastNoiseLite {
        &self.0.noise
    }
}

impl DerefMut for SamplerMut<'_> {
    fn deref_mut(&mut self) -> &mut FastNoiseLite {
        &mut self.0.noise
    }
}

impl Drop for SamplerMut<'_> {
    fn drop(&mut self) {
        put_in_step(&mut self.0.noise);
        self.0.in_step = true;
    }
}

/// Works the crate's private settings of the noise out again from its fields:
/// `set_rotation_type_3d` works the turn of the 3D coordinates, and the one
/// of a warp, out of the rotation and the kind, and `set_fractal_octaves` the
/// bounding of a fractal out of the octaves and the gain. What the crate holds
/// whenever its setters or its defaults set them — the same bits again —, and
/// the fields' own where a field was written into directly.
fn put_in_step(noise: &mut FastNoiseLite) {
    noise.set_rotation_type_3d(Some(noise.rotation_type_3d));
    noise.set_fractal_octaves(Some(noise.octaves));
}

/// Where four coordinates of an axis are sampled: shifted as the scalar path
/// shifts a position, and multiplied by the frequency as the crate's
/// `transform_noise_coordinate_2d` and `_3d` do, one rounding each.
#[inline]
fn place(axis: [f32; 4], shift: f32, frequency: f32) -> [f32; 4] {
    let mut placed = axis;
    for coordinate in &mut placed {
        *coordinate = (*coordinate + shift) * frequency;
    }
    placed
}

/// Where four coordinates of an axis are sampled: shifted as the scalar path
/// shifts a position.
#[inline]
fn shift(axis: [f32; 4], shift: f32) -> [f32; 4] {
    let mut shifted = axis;
    for coordinate in &mut shifted {
        *coordinate += shift;
    }
    shifted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::fast_noise2::{Remap, Terrace};
    use fastnoise_lite::NoiseType;

    fn warp() -> WarpConfig {
        WarpConfig {
            noise_type: Some(DomainWarpType::OpenSimplex2),
            seed: Some(7),
            frequency: Some(0.05),
            amplitude: Some(30.0),
            fractal_type: Some(FractalType::DomainWarpProgressive),
            fractal_octaves: Some(3),
            ..WarpConfig::default()
        }
    }

    fn config(with_warp: bool) -> NoiseConfig {
        NoiseConfig {
            seed: Some(11),
            frequency: Some(0.02),
            noise_type: Some(NoiseType::Perlin),
            fractal_type: Some(FractalType::FBm),
            warp: with_warp.then(|| Box::new(warp())),
            ..NoiseConfig::default()
        }
    }

    #[test]
    fn fast_noise_image_batches_match_every_scalar_sample() {
        let sampler = NoiseConfig {
            fast_noise2: Some(crate::generators::fast_noise2::Source::Simplex),
            ..NoiseConfig::default()
        }
        .sampler();
        for tiled in [false, true] {
            let mut pixels = Vec::new();
            assert!(sampler.sample_image(13, 9, tiled, |gray| pixels.push(gray)));
            assert_eq!(pixels.len(), 117);
            for y in 0..9 {
                for x in 0..13 {
                    let sample = if tiled {
                        sampler.tileable_2d(x, y, 13, 9).unwrap()
                    } else {
                        sampler.get_noise_2d(x as f32, y as f32)
                    };
                    assert_eq!(
                        pixels[(y * 13 + x) as usize].to_bits(),
                        (0.5 * sample + 0.5).to_bits()
                    );
                }
            }
        }
    }

    #[test]
    fn a_warp_moves_a_position_no_farther_than_its_amplitude() {
        let warp = warp();
        let mut far = 0.0f32;
        for index in 0..2000 {
            let (x, y, z) = (
                index as f32 * 7.31 - 7000.0,
                index as f32 * 3.7,
                12.5 - index as f32,
            );
            let (dx, dy, dz) = warp.warp_3d(x, y, z);
            far = far.max((dx - x).abs().max((dy - y).abs()).max((dz - z).abs()));
            let (dx, dy) = warp.warp_2d(x, y);
            far = far.max((dx - x).abs().max((dy - y).abs()));
        }
        assert!(far <= warp.reach(), "a position moved {far}");
        assert_eq!(warp.reach(), 30.0);
        // The box of the moved positions is the one around them.
        let range = warp.range_2d(Interval::new(10.0, 20.0), Interval::single(-4.0));
        assert_eq!(range.x, Interval::new(-20.0, 50.0));
        assert_eq!(range.y, Interval::new(-34.0, 26.0));
        // An amplitude left out is the library's own.
        assert_eq!(WarpConfig::default().reach(), 1.0);
    }

    #[test]
    fn a_noise_samples_where_its_warp_moved_the_position() {
        let plain = NoiseSampler::new(&config(false));
        let warped = NoiseSampler::new(&config(true));
        let reference = config(false).build();
        let warp = warp().build();
        let mut moved = false;
        for index in 0..500 {
            let (x, y, z) = (
                index as f32 * 1.7 - 400.0,
                index as f32 * 0.9,
                3.0 - index as f32 * 2.0,
            );
            // Without a warp, the position is the one given.
            assert_eq!(plain.get_noise_2d(x, y), reference.get_noise_2d(x, y));
            assert_eq!(plain.get_noise_3d(x, y, z), reference.get_noise_3d(x, y, z));
            // With one, it is where the warp moved it, and nothing more.
            let (wx, wy) = warp.domain_warp_2d(x, y);
            let (wx3, wy3, wz3) = warp.domain_warp_3d(x, y, z);
            assert_eq!(warped.get_noise_2d(x, y), reference.get_noise_2d(wx, wy));
            assert_eq!(
                warped.get_noise_3d(x, y, z),
                reference.get_noise_3d(wx3, wy3, wz3)
            );
            moved |= (wx - x).abs() > 1.0;
        }
        assert!(moved, "the warp never moved a position");
    }

    #[test]
    fn an_offset_shifts_where_a_noise_is_sampled() {
        let mut shifted = config(false);
        shifted.offset = [3.0, -5.0, 9.0];
        let sampler = NoiseSampler::new(&shifted);
        let reference = config(false).build();
        for index in 0..100 {
            let (x, y, z) = (index as f32 * 13.1, 2.0 - index as f32, index as f32 * 0.25);
            // A 2D position is shifted along x and y, a 3D one along all three.
            assert_eq!(
                sampler.get_noise_2d(x, y),
                reference.get_noise_2d(x + 3.0, y - 5.0)
            );
            assert_eq!(
                sampler.get_noise_3d(x, y, z),
                reference.get_noise_3d(x + 3.0, y - 5.0, z + 9.0)
            );
        }
    }

    #[test]
    fn the_transforms_of_a_fastnoise2_resource_apply_to_its_samples() {
        let mut shaped = config(false);
        shaped.terrace = Some(Terrace {
            multiplier: 4.0,
            smoothness: 0.0,
        });
        shaped.remap = Some(Remap {
            in_min: -1.0,
            in_max: 1.0,
            out_min: 3.0,
            out_max: 7.0,
        });
        let terrace = shaped.terrace;
        let sampler = NoiseSampler::new(&shaped);
        let reference = config(false).build();
        let shaped = |raw: f32| {
            let stepped = terrace.unwrap().apply(raw);
            (stepped + 1.0) / 2.0 * 4.0 + 3.0
        };
        for index in 0..200 {
            let (x, y, z) = (
                index as f32 * 3.3,
                index as f32 * 1.7 - 100.0,
                5.0 - index as f32,
            );
            assert_eq!(
                sampler.get_noise_2d(x, y),
                shaped(reference.get_noise_2d(x, y))
            );
            assert_eq!(
                sampler.get_noise_3d(x, y, z),
                shaped(reference.get_noise_3d(x, y, z))
            );
        }
    }

    #[test]
    fn the_offset_comes_before_the_warp() {
        let mut both = config(true);
        both.offset = [3.0, -5.0, 9.0];
        let sampler = NoiseSampler::new(&both);
        let reference = config(false).build();
        let warp = warp().build();
        for index in 0..200 {
            let (x, y, z) = (
                index as f32 * 5.3 - 500.0,
                index as f32 * 1.1,
                7.0 - index as f32,
            );
            let (sx, sy, sz) = (x + 3.0, y - 5.0, z + 9.0);
            let (wx, wy) = warp.domain_warp_2d(sx, sy);
            let (wx3, wy3, wz3) = warp.domain_warp_3d(sx, sy, sz);
            assert_eq!(sampler.get_noise_2d(x, y), reference.get_noise_2d(wx, wy));
            assert_eq!(
                sampler.get_noise_3d(x, y, z),
                reference.get_noise_3d(wx3, wy3, wz3)
            );
        }
    }

    /// Puts the lanes back as they were when it goes out of scope.
    struct LanesAsTheyWere(bool);

    impl Drop for LanesAsTheyWere {
        fn drop(&mut self) {
            set_noise_lanes(self.0);
        }
    }

    /// Four positions of either sign and of fractions, the `i`-th four.
    fn four_positions(i: usize) -> ([f32; 4], [f32; 4], [f32; 4]) {
        let at = |axis: usize, k: usize| {
            ((i * 4 + k) as f32 * 0.618 - 31.5) * (0.5f32.powi(axis as i32) + 0.1)
        };
        let axes = |axis| std::array::from_fn(|k| at(axis, k));
        (axes(0), axes(1), axes(2))
    }

    /// A noise for each thing that keeps it off the lane kernels — a
    /// `FastNoise2` source, a remap, another kind, a warp — and for each thing
    /// it takes them with: an offset, another seed and frequency, a fractal
    /// setting under which the crate samples once, as under none, and each of
    /// the three fractals and the two other rotations, which the lanes give.
    fn noises() -> Vec<NoiseConfig> {
        let source = NoiseConfig {
            fast_noise2: Some(crate::generators::fast_noise2::Source::Simplex),
            terrace: Some(Terrace {
                multiplier: 4.0,
                smoothness: 0.0,
            }),
            remap: Some(Remap {
                in_min: -1.0,
                in_max: 1.0,
                out_min: 3.0,
                out_max: 7.0,
            }),
            ..NoiseConfig::default()
        };
        let remapped = NoiseConfig {
            remap: source.remap,
            ..NoiseConfig::default()
        };
        let fbm = NoiseConfig {
            fractal_type: Some(FractalType::FBm),
            fractal_octaves: Some(3),
            ..NoiseConfig::default()
        };
        let ridged = NoiseConfig {
            fractal_type: Some(FractalType::Ridged),
            fractal_octaves: Some(5),
            fractal_gain: Some(0.6),
            fractal_weighted_strength: Some(0.4),
            ..NoiseConfig::default()
        };
        let ping_pong = NoiseConfig {
            fractal_type: Some(FractalType::PingPong),
            fractal_ping_pong_strength: Some(2.5),
            ..NoiseConfig::default()
        };
        let perlin = NoiseConfig {
            noise_type: Some(NoiseType::Perlin),
            ..NoiseConfig::default()
        };
        let turned = NoiseConfig {
            rotation_type_3d: Some(RotationType3D::ImproveXZPlanes),
            ..NoiseConfig::default()
        };
        let turned_xy = NoiseConfig {
            rotation_type_3d: Some(RotationType3D::ImproveXYPlanes),
            fractal_type: Some(FractalType::FBm),
            ..NoiseConfig::default()
        };
        let warped = config(true);
        let shifted = NoiseConfig {
            offset: [3.0, -5.0, 9.0],
            ..NoiseConfig::default()
        };
        let other = NoiseConfig {
            seed: Some(-5),
            frequency: Some(3.7),
            ..NoiseConfig::default()
        };
        let once = NoiseConfig {
            fractal_type: Some(FractalType::DomainWarpProgressive),
            ..NoiseConfig::default()
        };
        vec![
            NoiseConfig::default(),
            source,
            remapped,
            fbm,
            ridged,
            ping_pong,
            perlin,
            turned,
            turned_xy,
            warped,
            shifted,
            other,
            once,
        ]
    }

    #[test]
    fn four_at_a_time_are_the_four_scalar_samples() {
        // Every noise gives what four calls of its scalar path give, on the
        // lanes and off them.
        for lanes in [true, false] {
            let _restore = LanesAsTheyWere(set_noise_lanes(lanes));
            for config in noises() {
                let sampler = NoiseSampler::new(&config);
                for i in 0..400 {
                    let (x, y, z) = four_positions(i);
                    let two = sampler.get_noise_2d_4(x, y);
                    let three = sampler.get_noise_3d_4(x, y, z);
                    for k in 0..4 {
                        assert_eq!(
                            two[k].to_bits(),
                            sampler.get_noise_2d(x[k], y[k]).to_bits(),
                            "2D, lanes {lanes}, position {k} of {i}, noise {config:?}"
                        );
                        assert_eq!(
                            three[k].to_bits(),
                            sampler.get_noise_3d(x[k], y[k], z[k]).to_bits(),
                            "3D, lanes {lanes}, position {k} of {i}, noise {config:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn four_at_a_time_follows_the_settings_changed_since_it_was_built() {
        // `sampler_mut` changes the noise under a sampler that exists: what
        // the four give follows, as the kind that decides the lanes is read
        // at each call.
        let _restore = LanesAsTheyWere(set_noise_lanes(true));
        let mut sampler = NoiseSampler::new(&NoiseConfig::default());
        for settings in noises() {
            *sampler.sampler_mut() = settings.build();
            for i in 0..100 {
                let (x, y, z) = four_positions(i);
                let three = sampler.get_noise_3d_4(x, y, z);
                let two = sampler.get_noise_2d_4(x, y);
                for k in 0..4 {
                    assert_eq!(
                        three[k].to_bits(),
                        sampler.get_noise_3d(x[k], y[k], z[k]).to_bits()
                    );
                    assert_eq!(two[k].to_bits(), sampler.get_noise_2d(x[k], y[k]).to_bits());
                }
            }
        }
    }

    /// The four of a sampler against four calls of its scalar path, at
    /// positions that tell the turns of the 3D lattice apart.
    fn four_are_the_scalar(sampler: &NoiseSampler, what: &str) {
        for i in 0..100 {
            let (x, y, z) = four_positions(i);
            let three = sampler.get_noise_3d_4(x, y, z);
            let two = sampler.get_noise_2d_4(x, y);
            for k in 0..4 {
                assert_eq!(
                    three[k].to_bits(),
                    sampler.get_noise_3d(x[k], y[k], z[k]).to_bits(),
                    "3D, {what}, position {k} of {i}"
                );
                assert_eq!(
                    two[k].to_bits(),
                    sampler.get_noise_2d(x[k], y[k]).to_bits(),
                    "2D, {what}, position {k} of {i}"
                );
            }
        }
    }

    /// A field the crate keeps a private derivative of, written into the noise
    /// of a sampler directly, takes as its setter makes it: the crate samples
    /// by it, and the lanes with it. The rotation, the kind, the octaves and
    /// the gain, one at a time and together.
    #[test]
    fn a_field_written_directly_takes_as_its_setter_makes_it() {
        let _restore = LanesAsTheyWere(set_noise_lanes(true));
        let direct = |settings: NoiseConfig, write: fn(&mut FastNoiseLite), name: &str| {
            let mut written = NoiseSampler::new(&NoiseConfig::default());
            write(&mut written.sampler_mut());
            // The borrow ended: the lanes are taken again.
            assert!(written.lanes_in_step(), "{name}: in step after the borrow");
            let set = NoiseSampler::new(&settings);
            // The crate turns the lattice and folds the octaves as the field
            // says, as it does where the setter put it there.
            for i in 0..100 {
                let (x, y, z) = four_positions(i);
                for k in 0..4 {
                    assert_eq!(
                        written.sampler().get_noise_3d(x[k], y[k], z[k]).to_bits(),
                        set.sampler().get_noise_3d(x[k], y[k], z[k]).to_bits(),
                        "3D of the crate, {name}, position {k} of {i}"
                    );
                    assert_eq!(
                        written.sampler().get_noise_2d(x[k], y[k]).to_bits(),
                        set.sampler().get_noise_2d(x[k], y[k]).to_bits(),
                        "2D of the crate, {name}, position {k} of {i}"
                    );
                }
            }
            four_are_the_scalar(&written, name);
            four_are_the_scalar(&set, &format!("{name}, by the setter"));
        };
        direct(
            NoiseConfig {
                rotation_type_3d: Some(RotationType3D::ImproveXZPlanes),
                ..NoiseConfig::default()
            },
            |noise| noise.rotation_type_3d = RotationType3D::ImproveXZPlanes,
            "the rotation written into its field",
        );
        direct(
            NoiseConfig {
                noise_type: Some(NoiseType::OpenSimplex2),
                fractal_type: Some(FractalType::FBm),
                fractal_octaves: Some(5),
                fractal_gain: Some(0.6),
                ..NoiseConfig::default()
            },
            |noise| {
                noise.fractal_type = FractalType::FBm;
                noise.octaves = 5;
                noise.gain = 0.6;
            },
            "the octaves and the gain written into their fields",
        );
        let mut perlin = NoiseSampler::new(&NoiseConfig {
            noise_type: Some(NoiseType::Perlin),
            ..NoiseConfig::default()
        });
        perlin.sampler_mut().noise_type = NoiseType::OpenSimplex2;
        four_are_the_scalar(
            &perlin,
            "the kind written into its field after another kind",
        );
        let mut back = NoiseSampler::new(&NoiseConfig {
            rotation_type_3d: Some(RotationType3D::ImproveXYPlanes),
            ..NoiseConfig::default()
        });
        back.sampler_mut().rotation_type_3d = RotationType3D::None;
        four_are_the_scalar(&back, "the rotation written back to none");
    }

    /// A borrow of the noise that is forgotten puts nothing back in step: the
    /// lanes are left out from there on, and the four stay the scalar path's,
    /// until the noise is borrowed again.
    #[test]
    fn a_forgotten_borrow_keeps_the_four_on_the_scalar_path() {
        let _restore = LanesAsTheyWere(set_noise_lanes(true));
        let mut sampler = NoiseSampler::new(&NoiseConfig::default());
        {
            let mut borrow = sampler.sampler_mut();
            borrow.rotation_type_3d = RotationType3D::ImproveXZPlanes;
            std::mem::forget(borrow);
        }
        assert!(
            !sampler.lanes_in_step(),
            "nothing put the crate back in step"
        );
        // The crate still turns the lattice as it did by default, while the
        // field says another turn: the lanes would give other bits.
        four_are_the_scalar(&sampler, "a borrow that was forgotten");
        // The next borrow, though it changes nothing, puts the crate in step.
        sampler.sampler_mut();
        assert!(sampler.lanes_in_step(), "in step after the next borrow");
        let set = NoiseSampler::new(&NoiseConfig {
            rotation_type_3d: Some(RotationType3D::ImproveXZPlanes),
            ..NoiseConfig::default()
        });
        for i in 0..100 {
            let (x, y, z) = four_positions(i);
            for k in 0..4 {
                assert_eq!(
                    sampler.sampler().get_noise_3d(x[k], y[k], z[k]).to_bits(),
                    set.sampler().get_noise_3d(x[k], y[k], z[k]).to_bits()
                );
            }
        }
        four_are_the_scalar(&sampler, "after the borrow that was forgotten");
    }

    /// A noise taken as it is had its fields written by whoever built it: the
    /// crate's private settings are worked out again from them, and what its
    /// setters built is sampled as it was.
    #[test]
    fn a_noise_taken_as_it_is_is_put_in_step_and_one_the_setters_built_is_as_it_was() {
        let _restore = LanesAsTheyWere(set_noise_lanes(true));
        let mut written = NoiseConfig::default().build();
        written.rotation_type_3d = RotationType3D::ImproveXZPlanes;
        written.octaves = 7;
        written.fractal_type = FractalType::Ridged;
        let set = NoiseConfig {
            rotation_type_3d: Some(RotationType3D::ImproveXZPlanes),
            fractal_type: Some(FractalType::Ridged),
            fractal_octaves: Some(7),
            ..NoiseConfig::default()
        };
        let written = NoiseSampler::from_noise(written);
        assert!(written.lanes_in_step(), "in step from the start");
        let set = set.sampler();
        for i in 0..100 {
            let (x, y, z) = four_positions(i);
            for k in 0..4 {
                assert_eq!(
                    written.sampler().get_noise_3d(x[k], y[k], z[k]).to_bits(),
                    set.sampler().get_noise_3d(x[k], y[k], z[k]).to_bits()
                );
            }
        }
        four_are_the_scalar(
            &written,
            "a noise taken as it is, its fields written directly",
        );
        // A noise the setters built is sampled as it was.
        for config in noises() {
            let taken = NoiseSampler::from_noise(config.build());
            let built = config.build();
            for i in 0..100 {
                let (x, y, z) = four_positions(i);
                for k in 0..4 {
                    assert_eq!(
                        taken.sampler().get_noise_3d(x[k], y[k], z[k]).to_bits(),
                        built.get_noise_3d(x[k], y[k], z[k]).to_bits(),
                        "3D, noise {config:?}, position {k} of {i}"
                    );
                    assert_eq!(
                        taken.sampler().get_noise_2d(x[k], y[k]).to_bits(),
                        built.get_noise_2d(x[k], y[k]).to_bits(),
                        "2D, noise {config:?}, position {k} of {i}"
                    );
                }
            }
            four_are_the_scalar(&taken, "a noise the setters built, taken as it is");
        }
    }
}
