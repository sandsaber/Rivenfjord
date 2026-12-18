//! The four-lane 2D OpenSimplex2 kernel against the crate it is the kernel of,
//! and against the C++.
//!
//! [`open_simplex_2d_4`] claims the bits of `FastNoiseLite::get_noise_2d` on a
//! noise of the OpenSimplex2 kind with no fractal, at any position. The crate
//! is asked first, and then the C++:
//!
//! - against `get_noise_2d` of the vendored crate (`rust/vendor/fastnoise-lite/src/lib.rs`),
//!   the coordinates multiplied by the frequency as the crate multiplies
//!   them: 2^20 random pairs for each of three seeds, lattices of step 100,
//!   1 and 0.01 and of half-integers, whole blocks of 16³ at the frequencies a
//!   terrain gives, and positions as far as a coordinate goes, `3e38` and the
//!   infinities among them;
//! - against `tests/golden/fastnoise_lite_cpp.txt`, the file that
//!   `fastnoise_parity.rs` holds the crate to the C++ with: the same points
//!   and the same settings, read here without the crate in between.
//!
//! Every value is held to the bits, with one exception the module names: a
//! coordinate that is not a number gives a `NaN`, and which sign a `NaN`
//! carries is not fixed by the standard. The crate itself refuses one corner
//! of the range in a debug build — a skewed coordinate at or below `-2^31`
//! panics in its checked `fast_floor`, where a release build wraps — so there
//! the lanes are held to the crate where it answers, and to its refusal where
//! it does not; a release run of this test (`--release`) holds them to the
//! crate on all of it.
//!
//! The gradient table of the lanes is a copy of the crate's, which keeps its
//! own private. So the test also counts which of the 128 pairs the compared
//! positions reach, and asks for every one.

use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType, RotationType3D};
use std::io::{BufRead, BufReader};
use std::panic::catch_unwind;
use voxel_core::generators::noise_lanes::open_simplex_2d_4;

/// The seeds the positions are taken for: the crate's own default, the seed
/// of the fjord resource of the demo, and a negative one.
const SEEDS: [i32; 3] = [1337, 731, -5];

/// The constants of the crate's 2D kernel the test needs to name a corner.
#[allow(clippy::excessive_precision)]
const SQRT3: f32 = 1.7320508075688772935274463415059;
const F2: f32 = 0.5 * (SQRT3 - 1.0);
const G2: f32 = (3.0 - SQRT3) / 6.0;
const PRIME_X: i32 = 501125321;
const PRIME_Y: i32 = 1136930381;

/// What the test counted of one set of positions.
#[derive(Debug)]
struct Tally {
    /// Positions both gave a number for, compared by the bits.
    compared: usize,
    /// Positions with a coordinate that is not a number: both give a `NaN`.
    not_numbers: usize,
    /// Positions the crate panicked on: its debug build below `-2^31`.
    refused: usize,
    different: Vec<String>,
    /// How many times each of the 128 gradient pairs was a corner of a
    /// compared position.
    gradients: [usize; 128],
}

impl Default for Tally {
    fn default() -> Self {
        Self {
            compared: 0,
            not_numbers: 0,
            refused: 0,
            different: Vec::new(),
            gradients: [0; 128],
        }
    }
}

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

/// The gradient pair the crate's `grad_coord_2d` looks up for a corner of the
/// lattice: `hash_2d`, then its shift and mask, all but the load.
fn gradient_of(seed: i32, x_primed: i32, y_primed: i32) -> usize {
    let hash = (seed ^ x_primed ^ y_primed).wrapping_mul(0x27d4eb2d);
    ((hash ^ (hash >> 15)) & (127 << 1)) as usize / 2
}

/// The crate's `fast_floor` where it is in range: the position is known to be
/// one the crate answers.
fn crate_floor(f: f32) -> i32 {
    if f >= 0.0 {
        f as i32
    } else {
        f as i32 - 1
    }
}

/// Counts the gradient pairs the three corners of a position reach, the
/// position being the crate's: `x` and `y` already multiplied by the
/// frequency.
fn reach_gradients(seed: i32, x: f32, y: f32, gradients: &mut [usize; 128]) {
    let skew = (x + y) * F2;
    let (x, y) = (x + skew, y + skew);
    let (i, j) = (crate_floor(x), crate_floor(y));
    let (xi, yi) = (x - i as f32, y - j as f32);
    let (i, j) = (i.wrapping_mul(PRIME_X), j.wrapping_mul(PRIME_Y));
    let t = (xi + yi) * G2;
    let third = if yi - t > xi - t {
        (i, j.wrapping_add(PRIME_Y))
    } else {
        (i.wrapping_add(PRIME_X), j)
    };
    for (x_primed, y_primed) in [
        (i, j),
        (i.wrapping_add(PRIME_X), j.wrapping_add(PRIME_Y)),
        third,
    ] {
        gradients[gradient_of(seed, x_primed, y_primed)] += 1;
    }
}

/// Asks the crate and the lanes for every position, and holds the lanes to
/// what the crate gave. A position the crate panics on is counted as refused,
/// not compared.
fn compare(
    set: &str,
    noise: &FastNoiseLite,
    seed: i32,
    frequency: f32,
    positions: &[(f32, f32)],
    tally: &mut Tally,
) {
    for positions in positions.chunks_exact(4) {
        let xs = std::array::from_fn(|k| positions[k].0 * frequency);
        let ys = std::array::from_fn(|k| positions[k].1 * frequency);
        let lanes = open_simplex_2d_4(seed, xs, ys);
        for ((x, y), got) in positions.iter().zip(lanes) {
            // The crate takes `&self` and its settings are plain data.
            let answer = catch_unwind(|| noise.get_noise_2d(*x, *y));
            let Ok(expected) = answer else {
                tally.refused += 1;
                continue;
            };
            if expected.is_nan() && (x.is_nan() || y.is_nan()) {
                tally.not_numbers += 1;
                if !got.is_nan() {
                    tally.different.push(format!(
                        "{set}: seed {seed}, frequency {frequency}, ({x:e}, {y:e}) is not a number: the crate gives a NaN, the lanes {}",
                        shown(got)
                    ));
                }
                continue;
            }
            tally.compared += 1;
            if expected.to_bits() != got.to_bits() {
                tally.different.push(format!(
                    "{set}: seed {seed}, frequency {frequency}, ({x:e}, {y:e}): the crate {}, the lanes {}",
                    shown(expected),
                    shown(got)
                ));
            }
            // The corners are named where the crate's floor was in range.
            let (x, y) = (x * frequency, y * frequency);
            let skew = (x + y) * F2;
            if x + skew > -2147483648.0 && y + skew > -2147483648.0 {
                reach_gradients(seed, x, y, &mut tally.gradients);
            }
        }
    }
}

/// A small generator of positions, seeded: xorshift64, so that a run is the
/// same as the last.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A coordinate of a size a terrain meets or a float can hold, under 2^28:
    /// a fine grid near the origin, a power-of-two scale from a 4096th to
    /// 2^27, or any finite float the range holds — subnormals and all — with
    /// either sign.
    fn coordinate(&mut self) -> f32 {
        let bits = self.next();
        match bits >> 62 {
            0 => ((bits >> 40) as i64 - (1 << 23)) as f32 / 256.0,
            1 => {
                let exponent = ((bits >> 57) % 40) as i32 - 12;
                ((bits >> 33) as i32 - (1 << 30)) as f32 / (1i64 << 30) as f32 * 2f32.powi(exponent)
            }
            2 => f32::from_bits(((bits >> 32) as u32) & 0x4d7f_ffff),
            _ => -f32::from_bits(((bits >> 32) as u32) & 0x4d7f_ffff),
        }
    }
}

/// The positions of whole blocks of 16³ voxels, as a terrain samples a 2D
/// noise in them: `(x, z)` and `(y, z)` of every voxel, at the origins a
/// terrain gives its data blocks: near, far, and on both sides of zero.
fn block_positions() -> Vec<(f32, f32)> {
    let origins: [(i32, i32, i32); 6] = [
        (0, 0, 0),
        (16, 32, -8),
        (-80, 112, 64),
        (12345 * 16, -6789 * 16, 3 * 16),
        (1 << 20, -(1 << 20), 1 << 19),
        (-144, -16, 7),
    ];
    let mut positions = Vec::with_capacity(origins.len() * 2 * 16 * 16 * 16);
    for (ox, oy, oz) in origins {
        for a in 0..16 {
            for b in 0..16 {
                for c in 0..16 {
                    positions.push(((ox + a) as f32, (oz + c) as f32));
                    positions.push(((oy + b) as f32, (oz + c) as f32));
                }
            }
        }
    }
    positions
}

#[test]
fn random_pairs_lattices_and_blocks_give_the_bits_of_the_crate() {
    let mut total = Tally::default();
    for seed in SEEDS {
        // 2^20 random pairs for the seed, under six frequencies that keep a
        // coordinate where the crate's floor is in range.
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ seed as u64);
        let random: Vec<(f32, f32)> = (0..1usize << 20)
            .map(|_| {
                let x = rng.coordinate();
                (x, rng.coordinate())
            })
            .collect();
        for frequency in [1.0f32, 0.01, 0.06, 0.5, 3.7, 1e-4] {
            compare(
                "random",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &random,
                &mut total,
            );
        }
        // Lattices: of step 100, of step 1, of step 0.01, and of half-integers.
        let lattice_100: Vec<(f32, f32)> = (-128..128)
            .flat_map(|k| (-128..128).map(move |m| (k as f32 * 100.0, m as f32 * 100.0)))
            .collect();
        for frequency in [0.01f32, 1.0, 0.06] {
            compare(
                "lattice of step 100",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &lattice_100,
                &mut total,
            );
        }
        let units: Vec<(f32, f32)> = (-64..192)
            .flat_map(|k| (-64..192).map(move |m| (k as f32, m as f32)))
            .collect();
        for frequency in [0.01f32, 1.0] {
            compare(
                "lattice of step 1",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &units,
                &mut total,
            );
        }
        let hundredths: Vec<(f32, f32)> = (-8192..8192)
            .flat_map(|k| (-4..4).map(move |m| (k as f32 * 0.01, m as f32 * 0.01)))
            .collect();
        for frequency in [1.0f32, 100.0] {
            compare(
                "lattice of step 0.01",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &hundredths,
                &mut total,
            );
        }
        let halves: Vec<(f32, f32)> = (-128..128)
            .flat_map(|k| (-128..128).map(move |m| (k as f32 + 0.5, m as f32 + 0.5)))
            .collect();
        for frequency in [1.0f32, 0.05] {
            compare(
                "lattice of half-integers",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &halves,
                &mut total,
            );
        }
        // Whole blocks of 16³ voxels, at the frequencies a terrain gives.
        let blocks = block_positions();
        for frequency in [0.01f32, 0.05, 0.1, 1.0, 3.7] {
            compare(
                "blocks of 16³",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &blocks,
                &mut total,
            );
        }
    }
    assert!(total.compared > 20_000_000, "{} compared", total.compared);
    assert_eq!(
        total.refused, 0,
        "the crate answered every position of this set"
    );
    assert_eq!(
        total.not_numbers, 0,
        "no position of this set is not a number"
    );
    let uncovered: Vec<usize> = total
        .gradients
        .iter()
        .enumerate()
        .filter(|(_, &count)| count == 0)
        .map(|(index, _)| index)
        .collect();
    assert!(
        uncovered.is_empty(),
        "gradients no compared position reaches: {uncovered:?}"
    );
    assert!(
        total.different.is_empty(),
        "{} of {} values differ from the crate:\n{}",
        total.different.len(),
        total.compared,
        total
            .different
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    println!(
        "noise lanes: {} values compared with the crate, {} different, every gradient pair reached",
        total.compared,
        total.different.len()
    );
}

/// Where the crate's floor leaves `i32`: a skewed coordinate at or below this
/// panics the crate's debug build and wraps its release one.
const CRATE_FLOOR_EDGE: f32 = -2147483648.0;

/// As far as a coordinate goes, the bits hold: up to `3e38` and `f32::MAX`,
/// over the `2^31` where the crate's floor saturates, the infinities and the
/// not-a-numbers among them.
#[test]
fn as_far_as_a_coordinate_goes_the_bits_hold() {
    let magnitudes = [
        0.0f32,
        0.5,
        1.0,
        127.5,
        32768.0,
        8388607.5,
        8388608.5,
        1073741824.0,
        2147483520.0,
        2147483648.0,
        4294967296.0,
        1e10,
        1e15,
        1e20,
        1e30,
        3e38,
        f32::MAX,
        f32::INFINITY,
        f32::NAN,
    ];
    let mut positions = Vec::new();
    for a in magnitudes {
        for b in magnitudes {
            for (x, y) in [(a, b), (-a, b), (a, -b), (-a, -b)] {
                positions.push((x, y));
                positions.push((y, x));
            }
        }
    }
    let frequencies = [1.0f32, 0.5, 1e-4];
    let mut total = Tally::default();
    // The crate's panic message is of no interest here, and there is one per
    // refused position in a debug build.
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for &frequency in &frequencies {
        compare(
            "far",
            &crate_noise(SEEDS[0], frequency),
            SEEDS[0],
            frequency,
            &positions,
            &mut total,
        );
    }
    std::panic::set_hook(hook);
    assert!(
        total.different.is_empty(),
        "{} of {} values differ from the crate:\n{}",
        total.different.len(),
        total.compared,
        total
            .different
            .iter()
            .take(20)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
    // Where the crate refuses: at and below `-2^31` after the skew, and only
    // there, in a debug build; nowhere in a release one.
    let mut expected_refusals = 0usize;
    for &frequency in &frequencies {
        for &(x, y) in &positions {
            let (x, y) = (x * frequency, y * frequency);
            let skew = (x + y) * F2;
            if x + skew <= CRATE_FLOOR_EDGE || y + skew <= CRATE_FLOOR_EDGE {
                expected_refusals += 1;
            }
        }
    }
    assert_eq!(
        total.refused,
        if cfg!(debug_assertions) {
            expected_refusals
        } else {
            0
        },
        "the crate refuses exactly the positions past its floor"
    );
    assert!(total.compared > 1000, "{} compared", total.compared);
    assert!(
        total.not_numbers > 0,
        "positions that are not a number were asked"
    );
    println!(
        "noise lanes, far: {} compared, {} not numbers, {} refused by the crate",
        total.compared, total.not_numbers, total.refused
    );
}

fn numbers(line: &str) -> Vec<f32> {
    line.split_whitespace()
        .map(|word| word.parse::<f32>().expect("the golden holds numbers"))
        .collect()
}

/// The 2D OpenSimplex2 values of the C++ golden: its points `(x, z)` and what
/// the C++ gives there, for the blocks whose settings are the lanes': the kind
/// OpenSimplex2 with no fractal — under both sets of fractal settings, which
/// a missing fractal does not use, and in the block of the rotations, whose
/// 2D is the same kernel.
fn golden_2d() -> Vec<([f32; 2], f32)> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/fastnoise_lite_cpp.txt"
    );
    let file = std::fs::File::open(path).expect("the golden is in the repository");
    let mut lines = BufReader::new(file)
        .lines()
        .map(|line| line.expect("the golden is UTF-8"));
    assert_eq!(
        lines.next().as_deref(),
        Some("FASTNOISELITE_CPP 1"),
        "the golden's banner"
    );
    let point_count: usize = lines
        .next()
        .expect("the golden lists its points")
        .strip_prefix("POINTS ")
        .expect("the second line counts the points")
        .parse()
        .expect("a number of points");
    let points: Vec<[f32; 3]> = (0..point_count)
        .map(|_| {
            let numbers = numbers(&lines.next().expect("a point per line"));
            [numbers[0], numbers[1], numbers[2]]
        })
        .collect();
    let mut values = Vec::new();
    let mut blocks = 0usize;
    while let Some(header) = lines.next() {
        let words: Vec<&str> = header.split_whitespace().collect();
        let line = lines.next().expect("a line of values follows a header");
        let is_the_lanes_block = matches!(words[0], "NOISE" | "ROTATION")
            && words[1] == "OpenSimplex2"
            && words[2] == "None";
        if !is_the_lanes_block {
            continue;
        }
        let numbers = numbers(&line);
        assert_eq!(
            numbers.len(),
            point_count * 2,
            "{header}: a value per point"
        );
        blocks += 1;
        // A value in 2D then one in 3D per point, and in 2D the point is
        // `(x, z)`, as a 2D noise of a terrain samples it.
        for (point, pair) in points.iter().zip(numbers.chunks_exact(2)) {
            values.push(([point[0], point[2]], pair[0]));
        }
    }
    assert_eq!(
        blocks, 3,
        "the golden's blocks of OpenSimplex2 with no fractal"
    );
    values
}

#[test]
fn the_cpp_golden_comes_out_in_the_same_bits() {
    // The golden's noise: frequency 0.06 and seed 42 (`rust/cpp-baseline/dump_noise.cpp`).
    let frequency = 0.06f32;
    let seed = 42;
    let values = golden_2d();
    let mut different = Vec::new();
    for positions in values.chunks_exact(4) {
        let xs = std::array::from_fn(|k| positions[k].0[0] * frequency);
        let ys = std::array::from_fn(|k| positions[k].0[1] * frequency);
        let lanes = open_simplex_2d_4(seed, xs, ys);
        for (([x, y], expected), got) in positions.iter().zip(lanes) {
            if got.to_bits() != expected.to_bits() {
                different.push(format!(
                    "({x:e}, {y:e}): the C++ {}, the lanes {}",
                    shown(*expected),
                    shown(got)
                ));
            }
        }
    }
    assert_eq!(values.len(), 96, "three blocks of 32 points");
    assert!(
        different.is_empty(),
        "{} of {} values differ from the C++:\n{}",
        different.len(),
        values.len(),
        different.join("\n")
    );
}
