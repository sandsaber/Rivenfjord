//! The four-lane kernels of the 2D and the 3D OpenSimplex2 noise against the
//! crate they are the kernels of, and against the C++.
//!
//! [`open_simplex_2d_4`] claims the bits of `FastNoiseLite::get_noise_2d` on a
//! noise of the OpenSimplex2 kind with no fractal, and [`open_simplex_3d_4`]
//! the bits of `get_noise_3d` on a noise of that kind and that fractal, with
//! the turn the crate gives it, at any position. The crate is asked first, and
//! then the C++:
//!
//! - against `get_noise_2d` and `get_noise_3d` of the vendored crate
//!   (`rust/vendor/fastnoise-lite/src/lib.rs`), the coordinates multiplied by
//!   the frequency as the crate multiplies them: 2^20 random pairs and triples
//!   for each of three seeds, lattices of step 100, 1 and 0.01 and of
//!   half-integers, whole blocks of 16³ at the frequencies a terrain gives,
//!   and positions as far as a coordinate goes, `3e38` and the infinities
//!   among them;
//! - against `tests/golden/fastnoise_lite_cpp.txt`, the file that
//!   `fastnoise_parity.rs` holds the crate to the C++ with: the same points
//!   and the same settings, read here without the crate in between.
//!
//! Every value is held to the bits, with one exception the module names: a 2D
//! coordinate that is not a number gives a `NaN`, and which sign a `NaN`
//! carries is not fixed by the standard. A 3D coordinate that is not a number
//! gives zero, as it does with the crate.
//!
//! The crate refuses two corners of the range in a debug build, where a
//! release build wraps: in 2D a skewed coordinate at or below `-2^31` panics
//! in its checked `fast_floor`, and in 3D a corner past `2^31` panics in its
//! checked `x_n_sign * 2`. The 2D lanes are held to the crate where it answers
//! and to its refusal where it does not; a release run of this test
//! (`--release`) holds them to the crate on all of it. In 3D the positions the
//! crate refuses are held to a model of the kernel written here on scalars,
//! operation for operation as the crate has it with the doubling wrapped —
//! what a release build of the crate gives — and the model is held to the
//! crate wherever the crate answers, so a release run holds the model to the
//! crate on all of it. Those positions are not a formality: past `2^31` the
//! crate takes the sign the cast saturates to, and answers a value that is not
//! zero where the `-1` or the `1` of a position in a cell would answer `0.0`.
//!
//! The gradient tables of the lanes are copies of the crate's, which keeps its
//! own private. So the test also counts which gradients the compared positions
//! reach — the 128 pairs in 2D, the 64 corners in 3D —, and asks for every
//! one. In 3D it counts too which of the six orders of the three distances
//! `(ax0, ay0, az0)` each of the kernel's two turns sees, and asks for every
//! one at both.
//!
//! [`get_noise_2d_4`] and [`get_noise_3d_4`] claim the bits of `get_noise_2d`
//! and `get_noise_3d` of a noise of the OpenSimplex2 kind whatever its
//! fractal — none, FBm, Ridged or PingPong — and, in 3D, its rotation. The
//! crate is asked first, and then the C++:
//!
//! - against the crate on every fractal under the golden's two sets of
//!   fractal settings and under the three rotations, and on each setting of
//!   the three fractals taken on its own past the range a terrain keeps it
//!   in: no octave, one, eight; a lacunarity that shrinks, that is nought,
//!   negative or not a number; a gain that is nought, negative, beyond one,
//!   not a number or endless; a weighted strength beyond its range; a
//!   ping-pong strength of either sign and past `2^31`, endless or not a
//!   number; a frequency that is nought or negative. The positions are ones
//!   the crate's debug build answers at every octave, with a coordinate that
//!   is not a number among them, and in 2D ones as far as a float goes on the
//!   positive side;
//! - against `tests/golden/fastnoise_lite_cpp.txt` on the golden's blocks of
//!   the OpenSimplex2 kind: eight of a fractal and three of a rotation, in 2D
//!   and in 3D.
//!
//! `seed += 1` is checked in the crate, and it steps at the end of every
//! octave, the last one too. So a debug build of it refuses a noise of an
//! octave or more with a seed at `i32::MAX`, where a release build wraps — and
//! so do the lanes. Either build holds the crate's refusals to exactly those
//! noises; a release run of the test holds the lanes to the crate there.

use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType, RotationType3D};
use std::io::{BufRead, BufReader};
use std::panic::catch_unwind;
use voxel_core::generators::noise_lanes::{
    get_noise_2d_4, get_noise_3d_4, open_simplex_2d_4, open_simplex_3d_4,
};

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

    /// A coordinate under `2^13`, at a power-of-two size from a 4096th up,
    /// either sign: small enough that the octaves of a fractal, each the
    /// lacunarity times the last, stay where the crate's debug build answers.
    fn coordinate_near(&mut self) -> f32 {
        let bits = self.next();
        let exponent = ((bits >> 57) % 26) as i32 - 12;
        ((bits >> 33) as i64 - (1 << 30)) as f32 / (1i64 << 30) as f32 * 2f32.powi(exponent)
    }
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

/// Keeps the crate's panics of the far sets from printing, for the rest of
/// the run: a debug build of it refuses the positions past its range, by the
/// thousand, and the sets expect every one. Any other panic prints as it does.
/// The hook is the run's, not a test's: the far sets run alongside each other.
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
    silence_the_crate();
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

/// The points of the C++ golden, and the blocks picked out of it: a block's
/// header and its values, a value in 2D then one in 3D per point.
type Golden = (Vec<[f32; 3]>, Vec<(String, Vec<f32>)>);

/// The points of the C++ golden and, for the blocks `is_the_lanes_block`
/// picks, their header and their values: a value in 2D then one in 3D per
/// point. The golden is the file of the repository; on a device, where that
/// path is not, `RV_GOLDEN_FILE` names it.
fn golden_blocks(is_the_lanes_block: impl Fn(&[&str]) -> bool) -> Golden {
    let in_repository = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/golden/fastnoise_lite_cpp.txt"
    );
    let named = std::env::var("RV_GOLDEN_FILE").ok();
    let path = named.as_deref().unwrap_or(in_repository);
    let file = std::fs::File::open(path)
        .expect("the golden is in the repository, or where RV_GOLDEN_FILE names it");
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
    let mut blocks = Vec::new();
    while let Some(header) = lines.next() {
        let words: Vec<&str> = header.split_whitespace().collect();
        let line = lines.next().expect("a line of values follows a header");
        if !is_the_lanes_block(&words) {
            continue;
        }
        let numbers = numbers(&line);
        assert_eq!(
            numbers.len(),
            point_count * 2,
            "{header}: a value per point"
        );
        blocks.push((header, numbers));
    }
    (points, blocks)
}

/// The 2D OpenSimplex2 values of the C++ golden: its points `(x, z)` and what
/// the C++ gives there, for the blocks whose settings are the lanes': the kind
/// OpenSimplex2 with no fractal — under both sets of fractal settings, which
/// a missing fractal does not use, and in the block of the rotations, whose
/// 2D is the same kernel.
fn golden_2d() -> Vec<([f32; 2], f32)> {
    let (points, blocks) = golden_blocks(|words| {
        matches!(words[0], "NOISE" | "ROTATION") && words[1] == "OpenSimplex2" && words[2] == "None"
    });
    assert_eq!(
        blocks.len(),
        3,
        "the golden's blocks of OpenSimplex2 with no fractal"
    );
    // In 2D the point is `(x, z)`, as a 2D noise of a terrain samples it.
    blocks
        .iter()
        .flat_map(|(_, numbers)| points.iter().zip(numbers.chunks_exact(2)))
        .map(|(point, pair)| ([point[0], point[2]], pair[0]))
        .collect()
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

// ============================================================================
// 3D
// ============================================================================

/// The prime of the third axis, the crate's `PRIME_Z`, and what the crate
/// scales the sum of its four corners by.
const PRIME_Z: i32 = 1720413743;
#[allow(clippy::excessive_precision)]
const SCALE_3D: f32 = 32.69428253173828125;

/// The three distances of a turn, `(ax0, ay0, az0)`, from the largest to the
/// smallest: the six orders they can come in, by axis.
const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];

/// What the test counted of one set of 3D positions.
#[derive(Debug)]
struct Tally3d {
    /// Positions held to the crate by the bits.
    compared: usize,
    /// Positions the crate of this build refused: its debug build, at the
    /// checked doubling of a sign the cast saturated. They are held to what a
    /// release build of the crate gives, which the model below is.
    refused: usize,
    /// Positions where a sign the cast saturated still made a corner count:
    /// where the lanes have to take that sign and not the `-1` or the `1` a
    /// position in a cell gives.
    saturated: usize,
    different: Vec<String>,
    /// How many times each of the 64 gradients was looked up for a compared
    /// position.
    gradients: [usize; 64],
    /// How many times each of the six orders was the one at the first turn,
    /// and at the second.
    orders: [[usize; 6]; 2],
    /// Turns where two of the three distances are the same, so that the turn
    /// is chosen by the `>=` or the `>` alone. There are many: of the two
    /// turns of a random position, about one has two distances the same.
    tied: usize,
}

impl Default for Tally3d {
    fn default() -> Self {
        Self {
            compared: 0,
            refused: 0,
            saturated: 0,
            different: Vec::new(),
            gradients: [0; 64],
            orders: [[0; 6]; 2],
            tied: 0,
        }
    }
}

/// What the crate's 3D kernel does at one position.
#[derive(Debug)]
struct Model {
    value: f32,
    /// The gradients looked up, in the crate's order: a corner's when it counts.
    gradients: Vec<usize>,
    /// The order of the three distances at each turn (`ORDERS`), `None` where
    /// two of them are the same.
    orders: [Option<usize>; 2],
    /// Whether a corner counted on a sign the cast saturated: there the lanes
    /// have to take that sign, not the `-1` or the `1` a position in a cell
    /// gives.
    saturated: bool,
}

/// The crate's 3D kernel at one position — `single_open_simplex_2` after the
/// turn of `r3 = 2/3` of `transform_noise_coordinate_3d`, `x`, `y` and `z`
/// being already multiplied by the frequency — on scalars, operation for
/// operation as the crate has it. The test follows a position with it, and
/// holds the lanes to it where the crate of the running build refuses.
///
/// `wrapping` is the doubling `x_n_sign * 2` as a release build has it. A
/// debug build of the crate checks it, and panics on a sign the cast
/// saturated; without `wrapping` the model refuses the same positions, so the
/// test knows which refusals to expect of the crate.
fn model_3d(seed: i32, x: f32, y: f32, z: f32, wrapping: bool) -> Option<Model> {
    let r = (x + y + z) * (2.0f32 / 3.0);
    let (x, y, z) = (r - x, r - y, r - z);
    let fast_round = |f: f32| {
        if f >= 0.0 {
            (f + 0.5) as i32
        } else {
            (f - 0.5) as i32
        }
    };
    let (i, j, k) = (fast_round(x), fast_round(y), fast_round(z));
    let (mut x0, mut y0, mut z0) = (x - i as f32, y - j as f32, z - k as f32);

    let (mut xs, mut ys, mut zs) = (
        (-1.0 - x0) as i32 | 1,
        (-1.0 - y0) as i32 | 1,
        (-1.0 - z0) as i32 | 1,
    );
    let saturated = xs.wrapping_abs() != 1 || ys.wrapping_abs() != 1 || zs.wrapping_abs() != 1;
    let (mut ax0, mut ay0, mut az0) = (xs as f32 * -x0, ys as f32 * -y0, zs as f32 * -z0);

    let (mut i, mut j, mut k) = (
        i.wrapping_mul(PRIME_X),
        j.wrapping_mul(PRIME_Y),
        k.wrapping_mul(PRIME_Z),
    );
    let mut seed = seed;

    let mut value = 0.0f32;
    let mut gradients = Vec::new();
    let mut orders = [None; 2];
    let mut counted_saturated = false;
    let mut a = (0.6 - x0 * x0) - (y0 * y0 + z0 * z0);

    for (turn, order) in orders.iter_mut().enumerate() {
        let distances = [ax0, ay0, az0];
        *order = ORDERS.iter().position(|[first, second, third]| {
            distances[*first] > distances[*second] && distances[*second] > distances[*third]
        });
        if a > 0.0 {
            value += (a * a) * (a * a) * gradient(seed, [i, j, k], [x0, y0, z0]);
            gradients.push(gradient_of_corner(seed, [i, j, k]));
        }
        let signs = [xs, ys, zs];
        let mut b = a + 1.0;
        let mut corner = [i, j, k];
        let mut at = [x0, y0, z0];
        let axis = if ax0 >= ay0 && ax0 >= az0 {
            0
        } else if ay0 > ax0 && ay0 >= az0 {
            1
        } else {
            2
        };
        at[axis] += signs[axis] as f32;
        let twice = if wrapping {
            signs[axis].wrapping_mul(2)
        } else {
            signs[axis].checked_mul(2)?
        };
        b -= twice as f32 * at[axis];
        corner[axis] = corner[axis].wrapping_sub(signs[axis].wrapping_mul(PRIMES[axis]));
        if b > 0.0 {
            value += (b * b) * (b * b) * gradient(seed, corner, at);
            gradients.push(gradient_of_corner(seed, corner));
        }
        if saturated && (a > 0.0 || b > 0.0) {
            counted_saturated = true;
        }
        if turn == 1 {
            break;
        }

        ax0 = 0.5 - ax0;
        ay0 = 0.5 - ay0;
        az0 = 0.5 - az0;
        x0 = xs as f32 * ax0;
        y0 = ys as f32 * ay0;
        z0 = zs as f32 * az0;
        a += (0.75 - ax0) - (ay0 + az0);
        i = i.wrapping_add((xs >> 1) & PRIME_X);
        j = j.wrapping_add((ys >> 1) & PRIME_Y);
        k = k.wrapping_add((zs >> 1) & PRIME_Z);
        xs = -xs;
        ys = -ys;
        zs = -zs;
        seed = !seed;
    }

    Some(Model {
        value: value * SCALE_3D,
        gradients,
        orders,
        saturated: counted_saturated,
    })
}

/// The primes of the three axes, the crate's.
const PRIMES: [i32; 3] = [PRIME_X, PRIME_Y, PRIME_Z];

/// The gradient the crate's `grad_coord_3d` looks up for a corner: `hash_3d`,
/// then its shift and mask, all but the load.
fn gradient_of_corner(seed: i32, corner: [i32; 3]) -> usize {
    let hash = (seed ^ corner[0] ^ corner[1] ^ corner[2]).wrapping_mul(0x27d4eb2d);
    ((hash ^ (hash >> 15)) & (63 << 2)) as usize / 4
}

/// The crate's `grad_coord_3d`: the gradient of the corner, dotted with the
/// position in the corner.
fn gradient(seed: i32, corner: [i32; 3], at: [f32; 3]) -> f32 {
    let hash = (seed ^ corner[0] ^ corner[1] ^ corner[2]).wrapping_mul(0x27d4eb2d);
    let index = ((hash ^ (hash >> 15)) & (63 << 2)) as usize;
    at[0] * GRADIENTS_3D[index] + at[1] * GRADIENTS_3D[index | 1] + at[2] * GRADIENTS_3D[index | 2]
}

/// The crate's `GRADIENTS_3D`, as it is published.
#[rustfmt::skip]
const GRADIENTS_3D: [f32; 256] = [
    0., 1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0.,
    1., 0., 1., 0., -1., 0., 1., 0., 1., 0., -1., 0., -1., 0., -1., 0.,
    1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0., 0.,
    0., 1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0.,
    1., 0., 1., 0., -1., 0., 1., 0., 1., 0., -1., 0., -1., 0., -1., 0.,
    1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0., 0.,
    0., 1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0.,
    1., 0., 1., 0., -1., 0., 1., 0., 1., 0., -1., 0., -1., 0., -1., 0.,
    1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0., 0.,
    0., 1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0.,
    1., 0., 1., 0., -1., 0., 1., 0., 1., 0., -1., 0., -1., 0., -1., 0.,
    1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0., 0.,
    0., 1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0.,
    1., 0., 1., 0., -1., 0., 1., 0., 1., 0., -1., 0., -1., 0., -1., 0.,
    1., 1., 0., 0., -1., 1., 0., 0., 1., -1., 0., 0., -1., -1., 0., 0.,
    1., 1., 0., 0., 0., -1., 1., 0., -1., 1., 0., 0., 0., -1., -1., 0.
];

/// Asks the crate and the lanes for every position, and holds the lanes to the
/// crate by the bits. Where the crate of the running build panics — its debug
/// build, at the checked doubling of a saturated sign — the lanes are held to
/// what a release build of the crate gives, which the model is; and the model
/// is held to the crate wherever the crate answers.
fn compare_3d(
    set: &str,
    noise: &FastNoiseLite,
    seed: i32,
    frequency: f32,
    positions: &[[f32; 3]],
    tally: &mut Tally3d,
) {
    for positions in positions.chunks_exact(4) {
        let xs = std::array::from_fn(|k| positions[k][0] * frequency);
        let ys = std::array::from_fn(|k| positions[k][1] * frequency);
        let zs = std::array::from_fn(|k| positions[k][2] * frequency);
        let lanes = open_simplex_3d_4(seed, xs, ys, zs);
        for k in 0..4 {
            let [x, y, z] = positions[k];
            let got = lanes[k];
            let place = format!("{set}: seed {seed}, frequency {frequency}, ({x:e}, {y:e}, {z:e})");
            // The crate takes `&self` and its settings are plain data.
            let answer = catch_unwind(|| noise.get_noise_3d(x, y, z));
            // What a release build of the crate does here, and what its debug
            // build does: the same, or a refusal at the checked doubling.
            let release = model_3d(seed, xs[k], ys[k], zs[k], true)
                .expect("a release build of the crate answers everywhere");
            let checked = if cfg!(debug_assertions) {
                model_3d(seed, xs[k], ys[k], zs[k], false)
            } else {
                None
            };
            let expected = match answer {
                Ok(expected) => {
                    if let Some(checked) = &checked {
                        assert_eq!(
                            checked.value.to_bits(),
                            expected.to_bits(),
                            "{place}: the model {} where the crate answers {}",
                            shown(checked.value),
                            shown(expected)
                        );
                    }
                    assert_eq!(
                        release.value.to_bits(),
                        expected.to_bits(),
                        "{place}: the model of a release build {} where the crate answers {}",
                        shown(release.value),
                        shown(expected)
                    );
                    expected
                }
                Err(_) => {
                    // A debug build of the crate refuses here; the sets count
                    // the refusals they expect, and a release build expects none.
                    assert!(
                        checked.is_none(),
                        "{place}: the crate refused a position whose doubling does not overflow"
                    );
                    tally.refused += 1;
                    release.value
                }
            };
            tally.compared += 1;
            if expected.to_bits() != got.to_bits() {
                tally.different.push(format!(
                    "{place}: the crate {}, the lanes {}",
                    shown(expected),
                    shown(got)
                ));
            }
            for gradient in &release.gradients {
                tally.gradients[*gradient] += 1;
            }
            for (turn, order) in release.orders.into_iter().enumerate() {
                match order {
                    Some(order) => tally.orders[turn][order] += 1,
                    None => tally.tied += 1,
                }
            }
            if release.saturated {
                tally.saturated += 1;
            }
        }
    }
}

/// The origins a terrain gives its data blocks: near, far, and on both sides
/// of zero.
const BLOCK_ORIGINS: [(i32, i32, i32); 6] = [
    (0, 0, 0),
    (16, 32, -8),
    (-80, 112, 64),
    (12345 * 16, -6789 * 16, 3 * 16),
    (1 << 20, -(1 << 20), 1 << 19),
    (-144, -16, 7),
];

/// The voxels of whole blocks of 16³, as a terrain samples a 3D noise in them.
fn block_positions_3d() -> Vec<[f32; 3]> {
    let mut positions = Vec::with_capacity(BLOCK_ORIGINS.len() * 16 * 16 * 16);
    for (ox, oy, oz) in BLOCK_ORIGINS {
        for a in 0..16 {
            for b in 0..16 {
                for c in 0..16 {
                    positions.push([(ox + a) as f32, (oy + b) as f32, (oz + c) as f32]);
                }
            }
        }
    }
    positions
}

/// The voxels of whole blocks of 16³ voxels, as a terrain samples a 2D
/// noise in them: `(x, z)` and `(y, z)` of every voxel.
fn block_positions() -> Vec<(f32, f32)> {
    let mut positions = Vec::with_capacity(BLOCK_ORIGINS.len() * 2 * 16 * 16 * 16);
    for (ox, oy, oz) in BLOCK_ORIGINS {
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
fn random_triples_lattices_and_blocks_give_the_bits_of_the_crate_in_3d() {
    let mut total = Tally3d::default();
    for seed in SEEDS {
        // 2^20 random triples for the seed, under six frequencies.
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ seed as u64);
        let random: Vec<[f32; 3]> = (0..1usize << 20)
            .map(|_| {
                let x = rng.coordinate();
                let y = rng.coordinate();
                [x, y, rng.coordinate()]
            })
            .collect();
        for frequency in [1.0f32, 0.01, 0.06, 0.5, 3.7, 1e-4] {
            compare_3d(
                "random",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &random,
                &mut total,
            );
        }
        // Lattices: of step 100, of step 1, of step 0.01, and of half-integers.
        let lattice_100: Vec<[f32; 3]> = (-32..32)
            .flat_map(|a| {
                (-32..32).flat_map(move |b| {
                    (-32..32).map(move |c| [a as f32 * 100.0, b as f32 * 100.0, c as f32 * 100.0])
                })
            })
            .collect();
        for frequency in [0.01f32, 1.0, 0.06] {
            compare_3d(
                "lattice of step 100",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &lattice_100,
                &mut total,
            );
        }
        let units: Vec<[f32; 3]> = (-16..24)
            .flat_map(|a| {
                (-16..24).flat_map(move |b| (-16..24).map(move |c| [a as f32, b as f32, c as f32]))
            })
            .collect();
        for frequency in [0.01f32, 1.0] {
            compare_3d(
                "lattice of step 1",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &units,
                &mut total,
            );
        }
        let hundredths: Vec<[f32; 3]> = (-256..256)
            .flat_map(|a| {
                (-8..8).flat_map(move |b| {
                    (-8..8).map(move |c| [a as f32 * 0.01, b as f32 * 0.01, c as f32 * 0.01])
                })
            })
            .collect();
        for frequency in [1.0f32, 100.0] {
            compare_3d(
                "lattice of step 0.01",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &hundredths,
                &mut total,
            );
        }
        let halves: Vec<[f32; 3]> = (-32..32)
            .flat_map(|a| {
                (-32..32).flat_map(move |b| {
                    (-32..32).map(move |c| [a as f32 + 0.5, b as f32 + 0.5, c as f32 + 0.5])
                })
            })
            .collect();
        for frequency in [1.0f32, 0.05] {
            compare_3d(
                "lattice of half-integers",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &halves,
                &mut total,
            );
        }
        // The diagonal of the cube, the planes about it and the axes: where
        // two of the three distances are the same, or all three, and the turn
        // is chosen by the `>=` or the `>` alone.
        let diagonal: Vec<[f32; 3]> = (-512..512)
            .flat_map(|step| {
                let t = step as f32 / 64.0;
                [
                    [t, t, t],
                    [t, t, 0.0],
                    [t, 0.0, t],
                    [0.0, t, t],
                    [t, t, -t],
                    [t, -t, t],
                    [-t, t, t],
                    [t, -t, -t],
                    [t, 0.0, 0.0],
                    [0.0, t, 0.0],
                    [0.0, 0.0, t],
                ]
            })
            .collect();
        for frequency in [1.0f32, 0.05] {
            compare_3d(
                "the diagonal and the planes about it",
                &crate_noise(seed, frequency),
                seed,
                frequency,
                &diagonal,
                &mut total,
            );
        }
        // Whole blocks of 16³ voxels, at the frequencies a terrain gives.
        let blocks = block_positions_3d();
        for frequency in [0.01f32, 0.05, 0.1, 1.0, 3.7] {
            compare_3d(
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
        total.saturated, 0,
        "no position of this set has a saturated sign make a corner count: the far set has those"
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
    // The six orders of the three distances, at both turns.
    for (turn, orders) in total.orders.iter().enumerate() {
        let untaken: Vec<usize> = orders
            .iter()
            .enumerate()
            .filter(|(_, &count)| count == 0)
            .map(|(index, _)| index)
            .collect();
        assert!(
            untaken.is_empty(),
            "orders of the distances no compared position has at turn {turn}: {untaken:?} (of {orders:?})"
        );
    }
    assert!(
        total.tied > 0,
        "positions where two distances are the same were compared"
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
        "noise lanes, 3D: {} values compared with the crate, {} different, every gradient and every order of the distances reached: {:?} a turn, {} turns with two distances the same",
        total.compared,
        total.different.len(),
        total.orders,
        total.tied
    );
}

/// Positions past `2^31` after the turn, where the cast saturates the crate's
/// sign of an axis: a lattice about `2^31` on its three axes, on the float
/// grid there (128 wide); and four positions on which the crate answers a
/// value far from zero where the signs `-1` and `1` of a position in a cell
/// would answer `0.0`.
fn past_the_sign() -> Vec<[f32; 3]> {
    let mut positions = Vec::new();
    let base = 2147483648.0f32;
    for a in (-256..=256).step_by(64) {
        for b in (-256..=256).step_by(64) {
            for c in (-256..=256).step_by(64) {
                positions.push([
                    base + a as f32 * 128.0,
                    base + b as f32 * 128.0,
                    base + c as f32 * 128.0,
                ]);
            }
        }
    }
    positions.extend(
        [
            [2147499776.0, 2147469056.0, 2147479552.0],
            [2147470848.0, 2147500032.0, 2147492864.0],
            [2147474944.0, 2147488000.0, 2147478528.0],
            [2147471616.0, 2147495936.0, 2147471104.0],
        ]
        .iter(),
    );
    let unsigned = positions.clone();
    for position in &unsigned {
        for mask in 1..8 {
            let sign = |bit: u32, v: f32| if mask & bit == 0 { v } else { -v };
            positions.push([
                sign(1, position[0]),
                sign(2, position[1]),
                sign(4, position[2]),
            ]);
        }
    }
    positions
}

#[test]
fn as_far_as_a_coordinate_goes_in_3d_the_bits_hold() {
    let magnitudes = [
        0.0f32,
        0.5,
        1.0,
        127.5,
        32768.0,
        8388607.5,
        8388608.5,
        1073741824.0,
        1610612736.0,
        2147483520.0,
        2147483648.0,
        3221225472.0,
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
            for c in magnitudes {
                for mask in 0..8 {
                    let sign = |bit: u32, v: f32| if mask & bit == 0 { v } else { -v };
                    positions.push([sign(1, a), sign(2, b), sign(4, c)]);
                }
            }
        }
    }
    let past_the_sign = past_the_sign();
    positions.extend_from_slice(&past_the_sign);
    let frequencies = [1.0f32, 0.5, 1e-4];
    let mut total = Tally3d::default();
    silence_the_crate();
    for &frequency in &frequencies {
        compare_3d(
            "far",
            &crate_noise(SEEDS[0], frequency),
            SEEDS[0],
            frequency,
            &positions,
            &mut total,
        );
    }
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
    // Where the crate refuses: at a sign the cast saturates, whose doubling
    // overflows, and only there, in a debug build; nowhere in a release one.
    let mut expected_refusals = 0usize;
    if cfg!(debug_assertions) {
        for &frequency in &frequencies {
            for &[x, y, z] in &positions {
                if model_3d(SEEDS[0], x * frequency, y * frequency, z * frequency, false).is_none()
                {
                    expected_refusals += 1;
                }
            }
        }
    }
    assert_eq!(
        total.refused, expected_refusals,
        "the crate refuses exactly the positions past its doubling"
    );
    assert!(
        total.saturated > 1000,
        "{} positions where a saturated sign made a corner count",
        total.saturated
    );
    assert!(total.compared > 200_000, "{} compared", total.compared);
    println!(
        "noise lanes, 3D far: {} compared, {} with a saturated sign counting, {} refused by the crate",
        total.compared, total.saturated, total.refused
    );
}

/// The 3D OpenSimplex2 values of the C++ golden: its points and what the C++
/// gives there in 3D, for the blocks whose settings are the lanes': the kind
/// OpenSimplex2 with no fractal, under both sets of fractal settings. The
/// blocks of a fractal and of a rotation are [`get_noise_3d_4`'s], and
/// `the_cpp_golden_of_the_fractals_and_the_rotations_comes_out_in_the_same_bits`
/// holds them: there the turn is the transform's, which `open_simplex_3d_4`
/// does not take.
fn golden_3d() -> Vec<([f32; 3], f32)> {
    let (points, blocks) = golden_blocks(|words| {
        words[0] == "NOISE" && words[1] == "OpenSimplex2" && words[2] == "None"
    });
    assert_eq!(
        blocks.len(),
        2,
        "the golden's blocks of OpenSimplex2 with no fractal"
    );
    blocks
        .iter()
        .flat_map(|(_, numbers)| points.iter().zip(numbers.chunks_exact(2)))
        .map(|(point, pair)| (*point, pair[1]))
        .collect()
}

#[test]
fn the_cpp_golden_of_the_3d_noise_comes_out_in_the_same_bits() {
    // The golden's noise: frequency 0.06 and seed 42 (`rust/cpp-baseline/dump_noise.cpp`).
    let frequency = 0.06f32;
    let seed = 42;
    let values = golden_3d();
    let mut different = Vec::new();
    for positions in values.chunks_exact(4) {
        let xs = std::array::from_fn(|k| positions[k].0[0] * frequency);
        let ys = std::array::from_fn(|k| positions[k].0[1] * frequency);
        let zs = std::array::from_fn(|k| positions[k].0[2] * frequency);
        let lanes = open_simplex_3d_4(seed, xs, ys, zs);
        for (([x, y, z], expected), got) in positions.iter().zip(lanes) {
            if got.to_bits() != expected.to_bits() {
                different.push(format!(
                    "({x:e}, {y:e}, {z:e}): the C++ {}, the lanes {}",
                    shown(*expected),
                    shown(got)
                ));
            }
        }
    }
    assert_eq!(values.len(), 64, "two blocks of 32 points");
    assert!(
        different.is_empty(),
        "{} of {} values differ from the C++:\n{}",
        different.len(),
        values.len(),
        different.join("\n")
    );
}

// ============================================================================
// The fractals and the rotations
// ============================================================================

/// The fractals of the C++ golden's blocks, by the names the blocks carry.
const FRACTALS: [(FractalType, &str); 4] = [
    (FractalType::None, "None"),
    (FractalType::FBm, "FBm"),
    (FractalType::Ridged, "Ridged"),
    (FractalType::PingPong, "PingPong"),
];

/// The rotations of the C++ golden's blocks, by the names the blocks carry.
const ROTATIONS: [(RotationType3D, &str); 3] = [
    (RotationType3D::None, "None"),
    (RotationType3D::ImproveXYPlanes, "ImproveXYPlanes"),
    (RotationType3D::ImproveXZPlanes, "ImproveXZPlanes"),
];

/// The two sets of fractal settings of the C++ golden (`FRACTALS` of
/// `rust/cpp-baseline/dump_noise.cpp`): octaves, lacunarity, gain, weighted
/// strength and ping-pong strength. The first is the library's own.
const FRACTAL_SETTINGS: [(i32, f32, f32, f32, f32); 2] =
    [(3, 2.0, 0.5, 0.0, 2.0), (5, 1.7, 0.6, 0.4, 2.5)];

/// A noise of the OpenSimplex2 kind as the test sets it: the golden's first
/// set of fractal settings, its frequency and its seed, and no rotation.
#[derive(Clone, Copy)]
struct Settings {
    fractal: FractalType,
    octaves: i32,
    lacunarity: f32,
    gain: f32,
    weighted: f32,
    ping_pong: f32,
    rotation: RotationType3D,
    seed: i32,
    frequency: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            fractal: FractalType::None,
            octaves: 3,
            lacunarity: 2.0,
            gain: 0.5,
            weighted: 0.0,
            ping_pong: 2.0,
            rotation: RotationType3D::None,
            // The golden's noise: frequency 0.06 and seed 42.
            seed: 42,
            frequency: 0.06,
        }
    }
}

impl Settings {
    /// The crate's noise, set the way a builder of the engine sets one:
    /// through the setters, which keep the bounding and the turn the crate
    /// keeps private in step with the octaves, the gain and the rotation.
    fn noise(self) -> FastNoiseLite {
        let mut noise = FastNoiseLite::with_seed(self.seed);
        noise.set_noise_type(Some(NoiseType::OpenSimplex2));
        noise.set_frequency(Some(self.frequency));
        noise.set_fractal_type(Some(self.fractal));
        noise.set_fractal_octaves(Some(self.octaves));
        noise.set_fractal_lacunarity(Some(self.lacunarity));
        noise.set_fractal_gain(Some(self.gain));
        noise.set_fractal_weighted_strength(Some(self.weighted));
        noise.set_fractal_ping_pong_strength(Some(self.ping_pong));
        noise.set_rotation_type_3d(Some(self.rotation));
        noise
    }
}

/// The noises the fractals and the rotations are held on, each with its name
/// for a message: every fractal under the golden's two sets of fractal
/// settings and under the three rotations; and, from the golden's second set,
/// each setting of the three fractals taken on its own past the range a
/// terrain keeps it in.
fn settings() -> Vec<(String, Settings)> {
    let mut out = Vec::new();
    for (set, (octaves, lacunarity, gain, weighted, ping_pong)) in
        FRACTAL_SETTINGS.into_iter().enumerate()
    {
        for (fractal, fractal_name) in FRACTALS {
            for (rotation, rotation_name) in ROTATIONS {
                out.push((
                    format!("{fractal_name}, the settings {set}, {rotation_name}"),
                    Settings {
                        fractal,
                        octaves,
                        lacunarity,
                        gain,
                        weighted,
                        ping_pong,
                        rotation,
                        ..Settings::default()
                    },
                ));
            }
        }
    }
    let second = Settings {
        octaves: 5,
        lacunarity: 1.7,
        gain: 0.6,
        weighted: 0.4,
        ping_pong: 2.5,
        ..Settings::default()
    };
    let alone: [(&str, Settings); 33] = [
        (
            "no octave",
            Settings {
                octaves: 0,
                ..second
            },
        ),
        (
            "one octave",
            Settings {
                octaves: 1,
                ..second
            },
        ),
        (
            "two octaves",
            Settings {
                octaves: 2,
                ..second
            },
        ),
        (
            "eight octaves",
            Settings {
                octaves: 8,
                ..second
            },
        ),
        (
            "no octave, asked for below one",
            Settings {
                octaves: -1,
                ..second
            },
        ),
        (
            "a lacunarity of 1",
            Settings {
                lacunarity: 1.0,
                ..second
            },
        ),
        (
            "a lacunarity of 0.5",
            Settings {
                lacunarity: 0.5,
                ..second
            },
        ),
        (
            "a lacunarity of 0",
            Settings {
                lacunarity: 0.0,
                ..second
            },
        ),
        (
            "a lacunarity of 3",
            Settings {
                lacunarity: 3.0,
                ..second
            },
        ),
        (
            "a lacunarity of -2",
            Settings {
                lacunarity: -2.0,
                ..second
            },
        ),
        (
            "a lacunarity that is not a number",
            Settings {
                lacunarity: f32::NAN,
                ..second
            },
        ),
        (
            "a gain of 0",
            Settings {
                gain: 0.0,
                ..second
            },
        ),
        (
            "a gain of 1",
            Settings {
                gain: 1.0,
                ..second
            },
        ),
        (
            "a gain of -0.5",
            Settings {
                gain: -0.5,
                ..second
            },
        ),
        (
            "a gain of 1.5",
            Settings {
                gain: 1.5,
                ..second
            },
        ),
        (
            "a gain that is not a number",
            Settings {
                gain: f32::NAN,
                ..second
            },
        ),
        (
            "an endless gain",
            Settings {
                gain: f32::INFINITY,
                ..second
            },
        ),
        (
            "no weighted strength",
            Settings {
                weighted: 0.0,
                ..second
            },
        ),
        (
            "a weighted strength of 1",
            Settings {
                weighted: 1.0,
                ..second
            },
        ),
        (
            "a weighted strength of -0.5",
            Settings {
                weighted: -0.5,
                ..second
            },
        ),
        (
            "a weighted strength that is not a number",
            Settings {
                weighted: f32::NAN,
                ..second
            },
        ),
        (
            "a ping-pong strength of 0.5",
            Settings {
                ping_pong: 0.5,
                ..second
            },
        ),
        (
            "a ping-pong strength of 4",
            Settings {
                ping_pong: 4.0,
                ..second
            },
        ),
        (
            "a ping-pong strength of 0",
            Settings {
                ping_pong: 0.0,
                ..second
            },
        ),
        (
            "a ping-pong strength of -0",
            Settings {
                ping_pong: -0.0,
                ..second
            },
        ),
        (
            "a ping-pong strength of -2",
            Settings {
                ping_pong: -2.0,
                ..second
            },
        ),
        (
            "a ping-pong strength past 2^31",
            Settings {
                ping_pong: 1e10,
                ..second
            },
        ),
        (
            "an endless ping-pong strength",
            Settings {
                ping_pong: f32::INFINITY,
                ..second
            },
        ),
        (
            "a ping-pong strength that is not a number",
            Settings {
                ping_pong: f32::NAN,
                ..second
            },
        ),
        ("a seed of -1", Settings { seed: -1, ..second }),
        (
            "a frequency of 0",
            Settings {
                frequency: 0.0,
                ..second
            },
        ),
        (
            "a frequency of -3.7",
            Settings {
                frequency: -3.7,
                ..second
            },
        ),
        (
            "a frequency of a 10,000th",
            Settings {
                frequency: 1e-4,
                ..second
            },
        ),
    ];
    for (fractal, fractal_name) in &FRACTALS[1..] {
        for (what, settings) in &alone {
            out.push((
                format!("{fractal_name} on {what}"),
                Settings {
                    fractal: *fractal,
                    ..*settings
                },
            ));
        }
    }
    out
}

/// What the test counted of the fractal and the rotation sets.
#[derive(Default)]
struct TallyFold {
    /// Values held by the bits.
    compared: usize,
    /// Values asked for that are not a number, which the lanes give as one too.
    not_numbers: usize,
    different: Vec<String>,
}

/// Holds a value of the lanes to the one asked for: by the bits; and where
/// that one is not a number, as a value that is not a number either — which
/// sign a `NaN` carries is not fixed by the standard.
fn hold(place: &str, expected: f32, got: f32, tally: &mut TallyFold) {
    if expected.is_nan() {
        tally.not_numbers += 1;
        if !got.is_nan() {
            tally.different.push(format!(
                "{place}: a value that is not a number was asked for, the lanes give {}",
                shown(got)
            ));
        }
        return;
    }
    tally.compared += 1;
    if expected.to_bits() != got.to_bits() {
        tally.different.push(format!(
            "{place}: asked for {}, the lanes {}",
            shown(expected),
            shown(got)
        ));
    }
}

/// Asks the crate and the lanes for every position in both planes — in 2D
/// `(x, z)`, as a 2D noise of a terrain samples it — and holds the lanes to
/// the crate. The positions are ones the crate answers at.
fn compare_fold(name: &str, noise: &FastNoiseLite, positions: &[[f32; 3]], tally: &mut TallyFold) {
    for positions in positions.chunks_exact(4) {
        let [x, y, z] = std::array::from_fn(|axis| std::array::from_fn(|k| positions[k][axis]));
        let three = get_noise_3d_4(noise, x, y, z).expect("a noise of the OpenSimplex2 kind");
        let two = get_noise_2d_4(noise, x, z).expect("a noise of the OpenSimplex2 kind");
        for k in 0..4 {
            let [x, y, z] = positions[k];
            hold(
                &format!("{name}, 2D ({x:e}, {z:e})"),
                noise.get_noise_2d(x, z),
                two[k],
                tally,
            );
            hold(
                &format!("{name}, 3D ({x:e}, {y:e}, {z:e})"),
                noise.get_noise_3d(x, y, z),
                three[k],
                tally,
            );
        }
    }
}

/// Every fractal under every rotation gives the bits of the crate: on the
/// golden's settings, and on each setting taken past the range a terrain
/// keeps it in, where an octave is worth nothing, the coordinates stop
/// growing or stop being numbers, the amplitude is endless or not a number,
/// and PingPong folds a value past `2^31`.
#[test]
fn the_fractals_and_the_rotations_give_the_bits_of_the_crate() {
    // 2^13 random triples, a lattice of step 1 across the origin, and
    // positions with a coordinate that is not a number.
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    let mut positions: Vec<[f32; 3]> = (0..1 << 13)
        .map(|_| {
            [
                rng.coordinate_near(),
                rng.coordinate_near(),
                rng.coordinate_near(),
            ]
        })
        .collect();
    positions.extend((-8..8).flat_map(|a| {
        (-8..8).flat_map(move |b| (-8..8).map(move |c| [a as f32, b as f32, c as f32]))
    }));
    for b in [0.0f32, 1.5, -70.0, 0.25, -0.0] {
        positions.push([f32::NAN, b, b]);
        positions.push([b, f32::NAN, b]);
        positions.push([b, b, f32::NAN]);
        positions.push([f32::NAN, f32::NAN, f32::NAN]);
    }
    // In 2D, as far as a float goes on the positive side. Past `2^31` the
    // crate's floor saturates without a refusal, where below `-2^31` its
    // checked subtraction refuses in a debug build; so the far pairs are not
    // asked of a noise whose octaves turn negative: a negative frequency, or a
    // negative lacunarity — nor of one whose lacunarity is not a number, where
    // the lanes have the lattice to hold them.
    let far_2d = [
        (f32::INFINITY, 1.0),
        (1.5, f32::INFINITY),
        (f32::INFINITY, f32::INFINITY),
        (f32::MAX, 0.25),
        (0.25, f32::MAX),
        (3e38, 3e38),
        (1e30, 2.5),
        (2147483648.0, 0.5),
    ];
    let mut total = TallyFold::default();
    let noises = settings();
    for (name, settings) in &noises {
        let noise = settings.noise();
        compare_fold(name, &noise, &positions, &mut total);
        if settings.lacunarity >= 0.0 && settings.frequency >= 0.0 {
            for positions in far_2d.chunks_exact(4) {
                let [x, z] = [
                    std::array::from_fn(|k| positions[k].0),
                    std::array::from_fn(|k| positions[k].1),
                ];
                let two = get_noise_2d_4(&noise, x, z).expect("a noise of the OpenSimplex2 kind");
                for ((x, z), got) in positions.iter().zip(two) {
                    hold(
                        &format!("{name}, 2D far ({x:e}, {z:e})"),
                        noise.get_noise_2d(*x, *z),
                        got,
                        &mut total,
                    );
                }
            }
        }
    }
    assert_eq!(noises.len(), 24 + 3 * 33, "the sets the test asks for");
    assert!(
        total.different.is_empty(),
        "{} of {} values differ:\n{}",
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
        "noise lanes, fractals and rotations: {} noises, {} compared, {} not numbers",
        noises.len(),
        total.compared,
        total.not_numbers
    );
}

/// A seed at the top of its range runs past it over the octaves: `seed += 1`
/// is checked in the crate, and it steps at the end of every octave, the last
/// one too — so its debug build refuses any noise of an octave with such a
/// seed, and its release build wraps. The lanes wrap. Either build holds the
/// crate's refusals to exactly the noises of an octave or more — none with no
/// octave, every position with one, two or five — and a release run holds the
/// lanes to the crate on all of it.
#[test]
fn a_seed_that_runs_past_its_end_wraps_as_a_release_build_does() {
    let mut rng = Rng(0xA076_1D64_78BD_B9D1);
    let positions: Vec<[f32; 3]> = (0..2048)
        .map(|_| {
            [
                rng.coordinate_near(),
                rng.coordinate_near(),
                rng.coordinate_near(),
            ]
        })
        .collect();
    let mut total = TallyFold::default();
    let mut refused = 0usize;
    silence_the_crate();
    for (fractal, fractal_name) in &FRACTALS[1..] {
        for (rotation, rotation_name) in &ROTATIONS {
            for octaves in [0, 1, 2, 5] {
                let name = format!(
                    "{fractal_name} of {octaves} octaves, {rotation_name}, the seed i32::MAX"
                );
                let noise = Settings {
                    fractal: *fractal,
                    octaves,
                    rotation: *rotation,
                    seed: i32::MAX,
                    ..Settings::default()
                }
                .noise();
                for positions in positions.chunks_exact(4) {
                    let [x, y, z] =
                        std::array::from_fn(|axis| std::array::from_fn(|k| positions[k][axis]));
                    let three =
                        get_noise_3d_4(&noise, x, y, z).expect("a noise of the OpenSimplex2 kind");
                    let two =
                        get_noise_2d_4(&noise, x, z).expect("a noise of the OpenSimplex2 kind");
                    for k in 0..4 {
                        let [x, y, z] = positions[k];
                        let place = format!("{name}, ({x:e}, {y:e}, {z:e})");
                        // The crate takes `&self` and its settings are plain data.
                        let answers = (
                            catch_unwind(|| noise.get_noise_2d(x, z)),
                            catch_unwind(|| noise.get_noise_3d(x, y, z)),
                        );
                        match answers {
                            (Ok(expected), Ok(expected_3d)) => {
                                hold(&format!("{place}, 2D"), expected, two[k], &mut total);
                                hold(&format!("{place}, 3D"), expected_3d, three[k], &mut total);
                            }
                            // The crate steps the seed at the end of an octave, the last one too.
                            (Err(_), Err(_)) if octaves > 0 => refused += 1,
                            _ => panic!(
                                "{place}: the crate refused one plane of a position and answered \
                                 the other, or refused an octave that does not pass the end of the seed"
                            ),
                        }
                    }
                }
            }
        }
    }
    let expected_refusals = if cfg!(debug_assertions) {
        3 * 3 * 3 * positions.len()
    } else {
        0
    };
    assert_eq!(
        refused, expected_refusals,
        "the crate refuses exactly the positions whose octaves pass the end of the seed"
    );
    assert!(
        total.different.is_empty(),
        "{} of {} values differ:\n{}",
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
        "noise lanes, the seed past its end: {} compared, {} refused by the crate",
        total.compared, refused
    );
}

/// The settings of a block of the golden's, from its header: a `NOISE` block
/// of the OpenSimplex2 kind under its fractal and its set of fractal settings,
/// and a `ROTATION` block under its rotation; each at the golden's frequency
/// and seed.
fn golden_settings(words: &[&str]) -> Settings {
    match words[0] {
        "NOISE" => {
            let fractal = FRACTALS
                .iter()
                .find(|(_, name)| *name == words[2])
                .expect("a fractal of the golden")
                .0;
            let set: usize = words[3].parse().expect("a set of fractal settings");
            let (octaves, lacunarity, gain, weighted, ping_pong) = FRACTAL_SETTINGS[set];
            Settings {
                fractal,
                octaves,
                lacunarity,
                gain,
                weighted,
                ping_pong,
                ..Settings::default()
            }
        }
        "ROTATION" => {
            let rotation = ROTATIONS
                .iter()
                .find(|(_, name)| *name == words[2])
                .expect("a rotation of the golden")
                .0;
            Settings {
                rotation,
                ..Settings::default()
            }
        }
        other => panic!("not a block of the noise: {other}"),
    }
}

#[test]
fn the_cpp_golden_of_the_fractals_and_the_rotations_comes_out_in_the_same_bits() {
    let (points, blocks) = golden_blocks(|words| {
        matches!(words[0], "NOISE" | "ROTATION") && words[1] == "OpenSimplex2"
    });
    assert_eq!(
        blocks.len(),
        11,
        "the golden's blocks of OpenSimplex2: eight of a fractal and three of a rotation"
    );
    let mut compared = 0usize;
    let mut different = Vec::new();
    for (header, numbers) in &blocks {
        let noise = golden_settings(&header.split_whitespace().collect::<Vec<_>>()).noise();
        // A value in 2D, then one in 3D, per point; in 2D the point is `(x, z)`.
        for (four, values) in points.chunks_exact(4).zip(numbers.chunks_exact(8)) {
            let [x, y, z] = std::array::from_fn(|axis| std::array::from_fn(|k| four[k][axis]));
            let two = get_noise_2d_4(&noise, x, z).expect("a noise of the OpenSimplex2 kind");
            let three = get_noise_3d_4(&noise, x, y, z).expect("a noise of the OpenSimplex2 kind");
            for k in 0..4 {
                let [x, y, z] = four[k];
                for (plane, expected, got) in [
                    ("2D", values[2 * k], two[k]),
                    ("3D", values[2 * k + 1], three[k]),
                ] {
                    compared += 1;
                    if got.to_bits() != expected.to_bits() {
                        different.push(format!(
                            "{header}, ({x:e}, {y:e}, {z:e}), {plane}: the C++ {}, the lanes {}",
                            shown(expected),
                            shown(got)
                        ));
                    }
                }
            }
        }
    }
    assert_eq!(
        compared,
        11 * 32 * 2,
        "a value in 2D and one in 3D per point of eleven blocks"
    );
    assert!(
        different.is_empty(),
        "{} of {} values differ from the C++:\n{}",
        different.len(),
        compared,
        different.join("\n")
    );
}
