//! What the noise of the generators and of the noise nodes of a graph is
//! built from: the domain warp that moves the positions a noise samples, and
//! a noise with its warp, ready to sample. They are upstream's
//! `ZN_FastNoiseLiteGradient` and `ZN_FastNoiseLite` around the FastNoiseLite
//! library, which Godot's `FastNoiseLite` uses as well.

use crate::generators::simple::NoiseConfig;
use crate::math::interval::{Interval, Interval2, Interval3};
use fastnoise_lite::{DomainWarpType, FastNoiseLite, FractalType, RotationType3D};

/// The library's own domain warp amplitude, which an unset one keeps.
const DEFAULT_WARP_AMPLITUDE: f32 = 1.0;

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
pub struct NoiseSampler {
    fast_noise2: Option<crate::generators::fast_noise2::Source>,
    noise: FastNoiseLite,
    warp: Option<FastNoiseLite>,
    offset: [f32; 3],
    terrace: Option<crate::generators::fast_noise2::Terrace>,
    remap: Option<crate::generators::fast_noise2::Remap>,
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

    /// The sampler as it takes a position it is given, to change its settings.
    pub fn sampler_mut(&mut self) -> &mut FastNoiseLite {
        &mut self.noise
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
}
