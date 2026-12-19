//! The lane kernels and the four-at-a-time wrappers of a sampler on the
//! inputs `noise_lanes_parity.rs` does not generate: a coordinate that is not
//! a number — the quiet one, one of another payload, and the bit pattern of a
//! signaling one —, both infinities, both zeros, the denormals down to the
//! smallest subnormal, negative half-integers, both sides of `2^31` where the
//! crate's floor and its signs saturate, the largest finite number, and
//! frequencies that overflow a finite coordinate to infinity, a negative one,
//! one whose product is a subnormal, and one that is not a number. The seeds
//! are `0`, `1`, `-1`, both ends of `i32`, and the three the parity suite
//! takes.
//!
//! [`open_simplex_2d_4`] and [`open_simplex_3d_4`] are asked on the
//! coordinates already multiplied by the frequency, as the crate multiplies
//! them inside, and the crate is asked for the position itself: every value
//! by the bits, except where both give a `NaN` in 2D, since which sign a
//! `NaN` carries is not fixed by the standard. A 3D coordinate that is not a
//! number gives zero, as it does with the crate, and is held to the bits.
//!
//! The crate refuses part of these positions in a debug build, where a
//! release build wraps: in 2D a skewed coordinate below `-2^31` panics in its
//! checked `fast_floor`, and in 3D a corner past `2^31` panics in its checked
//! `x_n_sign * 2`. The crate is asked under `catch_unwind`, and a position it
//! refuses is counted and not compared; its panics are kept from printing. A
//! release run of this test (`--release`) compares all of the positions. The
//! lanes answer every position, as the release build of the crate does.
//!
//! [`NoiseSampler::get_noise_2d_4`] and [`NoiseSampler::get_noise_3d_4`] are
//! asked on the hostile coordinates with the lanes on, against a scalar call
//! of the same sampler: the plain noise, the two fractals a domain warp
//! reads, an offset with a saturated seed, and a frequency that is not a
//! number.

use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType, RotationType3D};
use std::panic::catch_unwind;
use voxel_core::generators::noise::{set_noise_lanes, NoiseSampler};
use voxel_core::generators::noise_lanes::{open_simplex_2d_4, open_simplex_3d_4};
use voxel_core::generators::simple::NoiseConfig;

/// The seeds the extremes are taken for.
const SEEDS: [i32; 8] = [0, 1, -1, i32::MIN, i32::MAX, 1337, 731, -5];

/// The frequencies in 2D. Two of them overflow a finite coordinate to
/// infinity (`f32::MAX * 2.0`, `3e38 * 3.7`), one is negative, one makes a
/// subnormal product (`f32::MIN_POSITIVE * 1e-45`), and one is not a number.
const FREQUENCIES_2D: [f32; 7] = [1.0, 0.01, 2.0, 3.7, 1e-45, -0.05, f32::NAN];

/// The frequencies in 3D.
const FREQUENCIES_3D: [f32; 6] = [1.0, 0.01, 2.0, 3.7, -0.05, f32::NAN];

/// The crate with the settings the lanes are the kernel of.
fn crate_noise(seed: i32, frequency: f32) -> FastNoiseLite {
    let mut noise = FastNoiseLite::with_seed(seed);
    noise.set_noise_type(Some(NoiseType::OpenSimplex2));
    noise.set_fractal_type(Some(FractalType::None));
    noise.set_rotation_type_3d(Some(RotationType3D::None));
    noise.set_frequency(Some(frequency));
    noise
}

/// A number the way a message shows it: its digits and its bits.
fn shown(value: f32) -> String {
    format!("{value:.9} (0x{:08x})", value.to_bits())
}

/// Keeps the crate's panics from printing, for the rest of the run: a debug
/// build of it refuses thousands of the positions, and the test counts every
/// one. Any other panic prints as it does. The hook is the run's, not a
/// test's: the tests run alongside each other.
fn silence_the_crate() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let is_the_crate = info
                .location()
                .is_some_and(|location| location.file().contains("fastnoise-lite"));
            if !is_the_crate {
                hook(info);
            }
        }));
    });
}

/// What a test counted of its positions.
#[derive(Default)]
struct Tally {
    /// Positions both gave a number for, compared by the bits.
    compared: usize,
    /// Positions with a coordinate that is not a number: both give a `NaN`.
    not_numbers: usize,
    /// Positions the crate panicked on: its debug build past its range.
    refused: usize,
    different: Vec<String>,
}

impl Tally {
    /// The test fails when a position came out different, or when the crate
    /// answered too few of the positions for the count to mean anything:
    /// `least` is below what it answers in a debug build.
    fn finish(self, what: &str, least: usize) {
        assert!(
            self.different.is_empty(),
            "{} {} differences of {} compared ({} NaN pairs, {} refused):\n{}",
            self.different.len(),
            what,
            self.compared,
            self.not_numbers,
            self.refused,
            self.different
                .iter()
                .take(30)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
        assert!(
            self.compared >= least,
            "{}: the crate answered {} positions, fewer than the {least} the extremes need",
            what,
            self.compared
        );
        println!(
            "noise lanes, extremes {what}: {} compared, {} not numbers, {} refused by the crate",
            self.compared, self.not_numbers, self.refused
        );
    }
}

/// The coordinates of each axis in 2D, with the half-integers around the
/// last one a float keeps its fraction at.
fn coordinates_2d() -> Vec<f32> {
    vec![
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.5,
        -0.5,
        1.5,
        -1.5,
        2.5,
        -2.5,
        3.5,
        -3.5,
        127.5,
        -127.5,
        f32::MIN_POSITIVE,
        -f32::MIN_POSITIVE,
        1e-41,
        -1e-41,
        3e-44,
        f32::from_bits(1),           // the smallest subnormal
        f32::from_bits(0x007f_ffff), // the largest subnormal
        f32::MIN_POSITIVE * 0.5,
        8388607.5,
        -8388607.5,
        8388608.5,
        1073741824.0,
        2147483520.0,
        2147483648.0,
        -2147483648.0,
        2147483647.5,
        -2147483647.5,
        4294967296.0,
        1e10,
        1e30,
        3e38,
        -3e38,
        f32::MAX,
        -f32::MAX,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::from_bits(0x7fa0_0000), // a quiet NaN of another payload
        f32::from_bits(0x7f80_0001), // the bit pattern of a signaling NaN
    ]
}

/// The coordinates of each axis in 3D.
fn coordinates_3d() -> Vec<f32> {
    vec![
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.5,
        -0.5,
        1.5,
        -1.5,
        f32::MIN_POSITIVE,
        -f32::MIN_POSITIVE,
        1e-41,
        f32::from_bits(1),
        f32::from_bits(0x007f_ffff),
        8388607.5,
        -8388608.5,
        1073741824.0,
        2147483520.0,
        2147483648.0,
        -2147483648.0,
        3221225472.0,
        4294967296.0,
        1e10,
        3e38,
        f32::MAX,
        -f32::MAX,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
        f32::from_bits(0x7fa0_0000),
        f32::from_bits(0x7f80_0001),
    ]
}

/// On the extremes the 2D kernel gives the bits of the crate where the crate
/// answers, and a `NaN` where it gives one.
#[test]
fn on_the_extremes_the_2d_kernel_gives_the_bits_of_the_crate() {
    let coordinates = coordinates_2d();
    let mut tally = Tally::default();
    silence_the_crate();
    for &seed in &SEEDS {
        for &frequency in &FREQUENCIES_2D {
            let noise = crate_noise(seed, frequency);
            for &x in &coordinates {
                for &y in &coordinates {
                    // The kernel takes the coordinates already multiplied by
                    // the frequency, as the crate multiplies them inside.
                    let (xf, yf) = (x * frequency, y * frequency);
                    let lanes = open_simplex_2d_4(seed, [xf; 4], [yf; 4]);
                    let Ok(expected) = catch_unwind(|| noise.get_noise_2d(x, y)) else {
                        tally.refused += 1;
                        continue;
                    };
                    let got = lanes[0];
                    if expected.is_nan() || got.is_nan() {
                        if expected.is_nan() && got.is_nan() {
                            tally.not_numbers += 1;
                            continue;
                        }
                        tally.different.push(format!(
                            "2d seed {seed} freq {frequency} ({x:e}, {y:e}): crate {}, lanes {}",
                            shown(expected),
                            shown(got)
                        ));
                        continue;
                    }
                    tally.compared += 1;
                    if expected.to_bits() != got.to_bits() {
                        tally.different.push(format!(
                            "2d seed {seed} freq {frequency} ({x:e}, {y:e}): crate {}, lanes {}",
                            shown(expected),
                            shown(got)
                        ));
                    }
                }
            }
        }
    }
    assert!(
        tally.not_numbers > 0,
        "positions that are not a number were asked"
    );
    tally.finish("2d", 50_000);
}

/// On the extremes the 3D kernel gives the bits of the crate where the crate
/// answers.
#[test]
fn on_the_extremes_the_3d_kernel_gives_the_bits_of_the_crate() {
    let coordinates = coordinates_3d();
    let mut tally = Tally::default();
    silence_the_crate();
    for &seed in &SEEDS {
        for &frequency in &FREQUENCIES_3D {
            let noise = crate_noise(seed, frequency);
            for &x in &coordinates {
                for &y in &coordinates {
                    for &z in &coordinates {
                        let (xf, yf, zf) = (x * frequency, y * frequency, z * frequency);
                        let lanes = open_simplex_3d_4(seed, [xf; 4], [yf; 4], [zf; 4]);
                        let Ok(expected) = catch_unwind(|| noise.get_noise_3d(x, y, z)) else {
                            tally.refused += 1;
                            continue;
                        };
                        let got = lanes[0];
                        tally.compared += 1;
                        if expected.to_bits() != got.to_bits() {
                            tally.different.push(format!(
                                "3d seed {seed} freq {frequency} ({x:e}, {y:e}, {z:e}): crate {}, lanes {}",
                                shown(expected),
                                shown(got)
                            ));
                        }
                    }
                }
            }
        }
    }
    tally.finish("3d", 900_000);
}

/// Puts the lanes back as they were when it goes out of scope.
struct LanesAsTheyWere(bool);

impl Drop for LanesAsTheyWere {
    fn drop(&mut self) {
        set_noise_lanes(self.0);
    }
}

/// Four at a time of a sampler are four calls of its scalar path on the
/// hostile coordinates, with the lanes on: the plain noise, the two fractals
/// a domain warp reads, an offset with a saturated seed, and a frequency that
/// is not a number.
#[test]
fn four_at_a_time_of_a_sampler_are_the_scalar_samples_on_the_extremes() {
    let _restore = LanesAsTheyWere(set_noise_lanes(true));

    let configs: Vec<(&str, NoiseConfig)> = vec![
        ("plain", NoiseConfig::default()),
        (
            "domain_warp_progressive_fractal",
            NoiseConfig {
                fractal_type: Some(FractalType::DomainWarpProgressive),
                ..NoiseConfig::default()
            },
        ),
        (
            "domain_warp_independent_fractal",
            NoiseConfig {
                fractal_type: Some(FractalType::DomainWarpIndependent),
                ..NoiseConfig::default()
            },
        ),
        (
            "offset_and_seed",
            NoiseConfig {
                offset: [3.5, -2.5, f32::MAX],
                seed: Some(i32::MIN),
                frequency: Some(2.0),
                ..NoiseConfig::default()
            },
        ),
        (
            "nan_frequency",
            NoiseConfig {
                frequency: Some(f32::NAN),
                ..NoiseConfig::default()
            },
        ),
    ];

    let coordinates = vec![
        0.0,
        -0.0,
        1.5,
        -1.5,
        1e-41,
        f32::from_bits(1),
        8388607.5,
        2147483648.0,
        -2147483648.0,
        3e38,
        f32::MAX,
        -f32::MAX,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NAN,
    ];

    let mut tally = Tally::default();
    silence_the_crate();
    for (name, config) in &configs {
        let sampler = NoiseSampler::new(config);
        for &x in &coordinates {
            for &y in &coordinates {
                for &z in coordinates.iter().step_by(3) {
                    let two = sampler.get_noise_2d_4([x; 4], [y; 4]);
                    let three = sampler.get_noise_3d_4([x; 4], [y; 4], [z; 4]);
                    let scalar2 = catch_unwind(|| sampler.get_noise_2d(x, y));
                    let scalar3 = catch_unwind(|| sampler.get_noise_3d(x, y, z));
                    let (Ok(s2), Ok(s3)) = (scalar2, scalar3) else {
                        tally.refused += 1;
                        continue;
                    };
                    tally.compared += 2;
                    if s2.to_bits() != two[0].to_bits() {
                        tally.different.push(format!(
                            "{name} 2d ({x:e}, {y:e}): scalar {}, lanes {}",
                            shown(s2),
                            shown(two[0])
                        ));
                    }
                    if s3.to_bits() != three[0].to_bits() {
                        tally.different.push(format!(
                            "{name} 3d ({x:e}, {y:e}, {z:e}): scalar {}, lanes {}",
                            shown(s3),
                            shown(three[0])
                        ));
                    }
                }
            }
        }
    }
    tally.finish("wrapper", 2_000);
}
