//! Lane kernels of the noise: the crate's scalar noise, four positions at a
//! time, in the bits of the crate.
//!
//! `fastnoise-lite` samples one position per call: `get_noise_2d` and
//! `get_noise_3d` read the settings, match the fractal and the kind, and run
//! the kernel on scalars. There is no batched form, and the noise is most of
//! what a sampled block costs. [`open_simplex_2d_4`] and [`open_simplex_3d_4`]
//! are the 2D and the 3D OpenSimplex2 kernels — the noise of the fjord of the
//! demo and of a graph's `Noise2D` and `Noise3D` nodes with no fractal — each
//! written once for four lanes, on `wide::f32x4` and `wide::i32x4`.
//! [`get_noise_2d_4`] and [`get_noise_3d_4`] are the crate's `get_noise_2d`
//! and `get_noise_3d` of a noise of the OpenSimplex2 kind on four lanes: the
//! frequency, the turn of any of the three rotations, and the octaves of the
//! fractals FBm, Ridged and PingPong, each folded as the crate folds it.
//!
//! They are the kernels of the crate and nothing else. What a call of the
//! crate does around a kernel is the caller's:
//!
//! - the kind is OpenSimplex2 and the fractal `None`; there is no warp, and
//!   no transform but the one the kernel does itself: the skew in 2D, where
//!   there is none to choose, and in 3D the turn of `r3 = 2/3` that the crate
//!   gives this kind unless another rotation is asked for;
//! - the coordinates arrive already multiplied by the frequency, as the
//!   crate's `transform_noise_coordinate_2d` and `_3d` hand them to the
//!   kernel. The multiplication is one rounding of `f32`, so `x * frequency`
//!   here is the same bits as inside the crate.
//!
//! [`get_noise_2d_4`] and [`get_noise_3d_4`] do what the crate does around a
//! kernel, in the crate's order, and answer `None` for a noise of another
//! kind. The coordinates are multiplied by the frequency, then skewed in 2D
//! and turned in 3D, once; each octave samples what the one before did times
//! the lacunarity, under a seed one up — wrapped where a release build of the
//! crate wraps it. The octaves are folded from zero into one sum, each
//! multiplied by an amplitude that the crate's `lerp` moves by the octave's
//! own value and that the gain scales at the end of the octave. Ridged takes
//! the size of a value with its sign bit cleared, and weights the next octave
//! by `1 - noise`. PingPong folds a value through the crate's `ping_pong`,
//! whose `trunc` the lanes take through the cast to `i32`, exact below `2^31`,
//! and as the value itself from there up and where it is not a number. In 2D
//! the FBm holds `noise + 1` at 2, and in 3D the crate does not.
//!
//! Two things the crate keeps private are worked out again from what it shows.
//! The bounding of a fractal is the crate's `calculate_fractal_bounding` over
//! `octaves` and `gain`: what the crate holds whenever those two were set
//! through their setters or left at their defaults, as every noise here is
//! built. Written into the fields directly, the crate keeps the bounding it
//! worked out before, and the lanes cannot see that. The turn of the 3D
//! coordinates is read off the rotation the way `update_transform_type_3d`
//! derives it for the OpenSimplex2 kinds, which the setter keeps in step.
//!
//! A warp is not in the lanes: it moves a position before the noise samples
//! it, and stays a call of the crate.
//!
//! [`open_simplex_3d_4`] goes into the loop that calls it, always: a graph's
//! row and the `Noise` generator sample through a wrapper that has to carry
//! it there, and left to a hint under the wrapper it stayed a call, and the
//! block was slower. [`open_simplex_2d_4`] is left to the hint: the fjord of
//! the demo calls it nine times a group, and with nine copies of it forced
//! into that loop the block was slower than with one call of the kernel a
//! noise. [`get_noise_2d_4`] and [`get_noise_3d_4`] stay calls, with the
//! fold of the octaves in them: a loop pays the call once per group of four,
//! not once a sample and not once an octave.
//!
//! Every operation is the crate's operation, in the crate's order, on four
//! lanes at once: the same constants rounded the same way, `(a * a) * (a * a)`
//! for a falloff, `xd * xg + yd * yg` for a gradient, and no fused
//! multiplication. The things the kernels branch on are masks, and each test
//! is the crate's own: a corner whose falloff does not count contributes zero
//! bits (its bits are masked off, not multiplied by zero: `0.0 * inf` is
//! `NaN`), and the corner next to the one the position is in is chosen before
//! its gradient is looked up.
//!
//! A falloff that is not a number is computed in 2D, where the crate computes
//! it (`!(a <= 0.)` is true for `NaN`), and left out in 3D, where the crate
//! leaves it out (`a > 0.` is false). So a coordinate of the 2D noise that is
//! not a number gives a value that is not a number, as it does with the
//! crate. Which sign that `NaN` carries is nothing the standard fixes, and
//! the two do not agree on it: the compiler takes it from another operand in
//! the scalar code than in the vector one. The parity test asks for a `NaN`
//! there, and for the bits everywhere else.
//!
//! The integer each kernel takes a coordinate to saturates like the cast
//! does, and the lanes take what the crate takes however far the corner is.
//! The 2D floor is the crate's `fast_floor` (`f as i32`, and one off below
//! zero), and the crate takes that one off with a checked subtraction: a
//! debug build of it panics on a skewed coordinate below `-2^31`, where a
//! release build wraps. The 3D round is the crate's `fast_round`, and its
//! signs are `(-1. - x0) as i32 | 1`; a corner past `2^31` gives a sign the
//! cast saturates to, and the crate doubles it with a checked `x_n_sign * 2`:
//! a debug build of it panics there, where a release build wraps. The lanes
//! wrap, as the release build does, since that is the build a terrain runs.
//! `tests/noise_lanes_parity.rs` holds the lanes to the crate on all of it.

use super::noise_range::fractal_bounding;
use fastnoise_lite::{FastNoiseLite, FractalType, NoiseType, RotationType3D};
use std::ops::Neg;
use wide::{f32x4, i32x4, CmpGe, CmpGt, CmpLt};

/// The gradient table of the crate, `GRADIENTS_2D` of `fastnoise-lite`, as it
/// is published: 24 directions of the circle, five times round, and eight
/// more, an `xg` and its `yg` to a corner. A copy, since the crate keeps its
/// own private; `tests/noise_lanes_parity.rs` reaches every one of the 128
/// pairs through the crate and finds the same bits.
#[rustfmt::skip]
#[allow(clippy::excessive_precision)]
const GRADIENTS_2D: [f32; 256] = [
         0.130526192220052,  0.99144486137381,   0.38268343236509,   0.923879532511287,  0.608761429008721,  0.793353340291235,  0.793353340291235,  0.608761429008721,
         0.923879532511287,  0.38268343236509,   0.99144486137381,   0.130526192220051,  0.99144486137381,  -0.130526192220051,  0.923879532511287, -0.38268343236509,
         0.793353340291235, -0.60876142900872,   0.608761429008721, -0.793353340291235,  0.38268343236509,  -0.923879532511287,  0.130526192220052, -0.99144486137381,
        -0.130526192220052, -0.99144486137381,  -0.38268343236509,  -0.923879532511287, -0.608761429008721, -0.793353340291235, -0.793353340291235, -0.608761429008721,
        -0.923879532511287, -0.38268343236509,  -0.99144486137381,  -0.130526192220052, -0.99144486137381,   0.130526192220051, -0.923879532511287,  0.38268343236509,
        -0.793353340291235,  0.608761429008721, -0.608761429008721,  0.793353340291235, -0.38268343236509,   0.923879532511287, -0.130526192220052,  0.99144486137381,
         0.130526192220052,  0.99144486137381,   0.38268343236509,   0.923879532511287,  0.608761429008721,  0.793353340291235,  0.793353340291235,  0.608761429008721,
         0.923879532511287,  0.38268343236509,   0.99144486137381,   0.130526192220051,  0.99144486137381,  -0.130526192220051,  0.923879532511287, -0.38268343236509,
         0.793353340291235, -0.60876142900872,   0.608761429008721, -0.793353340291235,  0.38268343236509,  -0.923879532511287,  0.130526192220052, -0.99144486137381,
        -0.130526192220052, -0.99144486137381,  -0.38268343236509,  -0.923879532511287, -0.608761429008721, -0.793353340291235, -0.793353340291235, -0.608761429008721,
        -0.923879532511287, -0.38268343236509,  -0.99144486137381,  -0.130526192220052, -0.99144486137381,   0.130526192220051, -0.923879532511287,  0.38268343236509,
        -0.793353340291235,  0.608761429008721, -0.608761429008721,  0.793353340291235, -0.38268343236509,   0.923879532511287, -0.130526192220052,  0.99144486137381,
         0.130526192220052,  0.99144486137381,   0.38268343236509,   0.923879532511287,  0.608761429008721,  0.793353340291235,  0.793353340291235,  0.608761429008721,
         0.923879532511287,  0.38268343236509,   0.99144486137381,   0.130526192220051,  0.99144486137381,  -0.130526192220051,  0.923879532511287, -0.38268343236509,
         0.793353340291235, -0.60876142900872,   0.608761429008721, -0.793353340291235,  0.38268343236509,  -0.923879532511287,  0.130526192220052, -0.99144486137381,
        -0.130526192220052, -0.99144486137381,  -0.38268343236509,  -0.923879532511287, -0.608761429008721, -0.793353340291235, -0.793353340291235, -0.608761429008721,
        -0.923879532511287, -0.38268343236509,  -0.99144486137381,  -0.130526192220052, -0.99144486137381,   0.130526192220051, -0.923879532511287,  0.38268343236509,
        -0.793353340291235,  0.608761429008721, -0.608761429008721,  0.793353340291235, -0.38268343236509,   0.923879532511287, -0.130526192220052,  0.99144486137381,
         0.130526192220052,  0.99144486137381,   0.38268343236509,   0.923879532511287,  0.608761429008721,  0.793353340291235,  0.793353340291235,  0.608761429008721,
         0.923879532511287,  0.38268343236509,   0.99144486137381,   0.130526192220051,  0.99144486137381,  -0.130526192220051,  0.923879532511287, -0.38268343236509,
         0.793353340291235, -0.60876142900872,   0.608761429008721, -0.793353340291235,  0.38268343236509,  -0.923879532511287,  0.130526192220052, -0.99144486137381,
        -0.130526192220052, -0.99144486137381,  -0.38268343236509,  -0.923879532511287, -0.608761429008721, -0.793353340291235, -0.793353340291235, -0.608761429008721,
        -0.923879532511287, -0.38268343236509,  -0.99144486137381,  -0.130526192220052, -0.99144486137381,   0.130526192220051, -0.923879532511287,  0.38268343236509,
        -0.793353340291235,  0.608761429008721, -0.608761429008721,  0.793353340291235, -0.38268343236509,   0.923879532511287, -0.130526192220052,  0.99144486137381,
         0.130526192220052,  0.99144486137381,   0.38268343236509,   0.923879532511287,  0.608761429008721,  0.793353340291235,  0.793353340291235,  0.608761429008721,
         0.923879532511287,  0.38268343236509,   0.99144486137381,   0.130526192220051,  0.99144486137381,  -0.130526192220051,  0.923879532511287, -0.38268343236509,
         0.793353340291235, -0.60876142900872,   0.608761429008721, -0.793353340291235,  0.38268343236509,  -0.923879532511287,  0.130526192220052, -0.99144486137381,
        -0.130526192220052, -0.99144486137381,  -0.38268343236509,  -0.923879532511287, -0.608761429008721, -0.793353340291235, -0.793353340291235, -0.608761429008721,
        -0.923879532511287, -0.38268343236509,  -0.99144486137381,  -0.130526192220052, -0.99144486137381,   0.130526192220051, -0.923879532511287,  0.38268343236509,
        -0.793353340291235,  0.608761429008721, -0.608761429008721,  0.793353340291235, -0.38268343236509,   0.923879532511287, -0.130526192220052,  0.99144486137381,
         0.38268343236509,   0.923879532511287,  0.923879532511287,  0.38268343236509,   0.923879532511287, -0.38268343236509,   0.38268343236509,  -0.923879532511287,
        -0.38268343236509,  -0.923879532511287, -0.923879532511287, -0.38268343236509,  -0.923879532511287,  0.38268343236509,  -0.38268343236509,   0.923879532511287,
];

/// The gradient table of the crate's 3D kernel, `GRADIENTS_3D` of
/// `fastnoise-lite`: the 16 edges, the 24 diagonals of the faces and the 24
/// diagonals of the cube, two times round — an `xg`, a `yg` and a `zg` to a
/// corner. The crate's numbers, one corner to a row with its padding zero, so
/// that a corner's three parts are one load; `tests/noise_lanes_parity.rs`
/// reaches every one of the 64 corners through the crate and finds the same
/// bits.
#[rustfmt::skip]
const GRADIENTS_3D: [[f32; 4]; 64] = [
    [0., 1., 1., 0.], [0., -1., 1., 0.], [0., 1., -1., 0.], [0., -1., -1., 0.],
    [1., 0., 1., 0.], [-1., 0., 1., 0.], [1., 0., -1., 0.], [-1., 0., -1., 0.],
    [1., 1., 0., 0.], [-1., 1., 0., 0.], [1., -1., 0., 0.], [-1., -1., 0., 0.],
    [0., 1., 1., 0.], [0., -1., 1., 0.], [0., 1., -1., 0.], [0., -1., -1., 0.],
    [1., 0., 1., 0.], [-1., 0., 1., 0.], [1., 0., -1., 0.], [-1., 0., -1., 0.],
    [1., 1., 0., 0.], [-1., 1., 0., 0.], [1., -1., 0., 0.], [-1., -1., 0., 0.],
    [0., 1., 1., 0.], [0., -1., 1., 0.], [0., 1., -1., 0.], [0., -1., -1., 0.],
    [1., 0., 1., 0.], [-1., 0., 1., 0.], [1., 0., -1., 0.], [-1., 0., -1., 0.],
    [1., 1., 0., 0.], [-1., 1., 0., 0.], [1., -1., 0., 0.], [-1., -1., 0., 0.],
    [0., 1., 1., 0.], [0., -1., 1., 0.], [0., 1., -1., 0.], [0., -1., -1., 0.],
    [1., 0., 1., 0.], [-1., 0., 1., 0.], [1., 0., -1., 0.], [-1., 0., -1., 0.],
    [1., 1., 0., 0.], [-1., 1., 0., 0.], [1., -1., 0., 0.], [-1., -1., 0., 0.],
    [0., 1., 1., 0.], [0., -1., 1., 0.], [0., 1., -1., 0.], [0., -1., -1., 0.],
    [1., 0., 1., 0.], [-1., 0., 1., 0.], [1., 0., -1., 0.], [-1., 0., -1., 0.],
    [1., 1., 0., 0.], [-1., 1., 0., 0.], [1., -1., 0., 0.], [-1., -1., 0., 0.],
    [1., 1., 0., 0.], [0., -1., 1., 0.], [-1., 1., 0., 0.], [0., -1., -1., 0.]
];

/// The constants of the crate's 2D kernel, in the order the crate computes
/// them (`single_simplex_2d` and its `transform_noise_coordinate_2d`): each
/// one rounded once per operation in `f32`, as the crate's are.
const SQRT3: f32 = 1.7320508075688772935274463415059;
/// How far the 2D lattice is skewed, the crate's `f2`.
const F2: f32 = 0.5 * (SQRT3 - 1.0);
/// How far a corner is skewed back, the crate's `g2`.
const G2: f32 = (3.0 - SQRT3) / 6.0;
/// The second corner's falloff is `C1 * t + (C2 + a0)`, with `t` the unskew.
const C1: f32 = 2.0 * (1.0 - 2.0 * G2) * (1.0 / G2 - 2.0);
const C2: f32 = -2.0 * (1.0 - 2.0 * G2) * (1.0 - 2.0 * G2);
const PRIME_X: i32 = 501125321;
const PRIME_Y: i32 = 1136930381;
/// What the crate scales the sum of the corners by.
#[allow(clippy::excessive_precision)]
const SCALE: f32 = 99.83685446303647;

/// The constants of the crate's 3D kernel, in the order the crate computes
/// them (`single_open_simplex_2` and its `transform_noise_coordinate_3d`).
const PRIME_Z: i32 = 1720413743;
/// How far the 3D lattice is turned, the crate's `r3`: a rotation, not a skew.
const R3: f32 = 2.0 / 3.0;
/// What the crate scales the sum of the four corners by.
#[allow(clippy::excessive_precision)]
const SCALE_3D: f32 = 32.69428253173828125;

/// The two constants of the crate's other turns of the 3D lattice
/// (`transform_noise_coordinate_3d`, `ImproveXYPlanes` and `ImproveXZPlanes`),
/// each rounded once as the crate's literal is.
#[allow(clippy::excessive_precision)]
const TURN_ASIDE: f32 = -0.211324865405187;
#[allow(clippy::excessive_precision)]
const TURN_FLAT: f32 = 0.577350269189626;

/// 2D OpenSimplex2 noise of `seed` at four positions, in the bits of
/// `FastNoiseLite::get_noise_2d` on a noise of that kind with no fractal.
///
/// `x` and `y` hold the four coordinates of each axis, already multiplied by
/// the frequency (see the module). The result is the noise at `(x[k], y[k])`,
/// for `k` in `0..4`, in `[-1, 1]` where the crate's is.
#[inline]
pub fn open_simplex_2d_4(seed: i32, x: [f32; 4], y: [f32; 4]) -> [f32; 4] {
    let [x, y] = skew_2d(f32x4::from(x), f32x4::from(y));
    simplex_2d(seed, x, y).to_array()
}

/// The crate's `get_noise_2d` of `noise` at four positions, in its bits, for
/// a noise of the OpenSimplex2 kind: the frequency, the skew, and one sample
/// or the octaves of an FBm, a Ridged or a PingPong fractal. `None` for a
/// noise of another kind, which is the crate's own to sample.
///
/// `x` and `y` hold the four coordinates of each axis as the crate's
/// `get_noise_2d` takes them: the frequency is the noise's (see the module).
#[inline(never)]
pub fn get_noise_2d_4(noise: &FastNoiseLite, x: [f32; 4], y: [f32; 4]) -> Option<[f32; 4]> {
    if noise.noise_type != NoiseType::OpenSimplex2 {
        return None;
    }
    // The frequency and the skew of `transform_noise_coordinate_2d`.
    let frequency = f32x4::splat(noise.frequency);
    let at = skew_2d(f32x4::from(x) * frequency, f32x4::from(y) * frequency);
    Some(match Fractal::of(noise.fractal_type) {
        // Under none the crate samples once, and under the two a domain warp
        // reads: as under none.
        None => simplex_2d(noise.seed, at[0], at[1]).to_array(),
        Some(fractal) => fold_octaves(noise, fractal, at, |seed, at| {
            simplex_2d(seed, at[0], at[1])
        }),
    })
}

/// The skew of the crate's `transform_noise_coordinate_2d`: `(x + y) * f2`
/// added to both, on four lanes of coordinates already multiplied by the
/// frequency.
#[inline(always)]
fn skew_2d(x: f32x4, y: f32x4) -> [f32x4; 2] {
    let skew = (x + y) * F2;
    [x + skew, y + skew]
}

/// The crate's `single_simplex_2d` on four lanes: `x` and `y` skewed as its
/// transform leaves them, on four lanes.
#[inline(always)]
fn simplex_2d(seed: i32, x: f32x4, y: f32x4) -> f32x4 {
    let i = floor_as_the_crate(x);
    let j = floor_as_the_crate(y);
    let xi = x - f32x4::from_i32x4(i);
    let yi = y - f32x4::from_i32x4(j);

    let t = (xi + yi) * G2;
    let x0 = xi - t;
    let y0 = yi - t;

    let i = i * i32x4::splat(PRIME_X);
    let j = j * i32x4::splat(PRIME_Y);

    let half = f32x4::splat(0.5);

    let a = half - x0 * x0 - y0 * y0;
    let (gx, gy) = gradients(seed, i, j);
    let n0 = falloff(a, gx * x0 + gy * y0);

    let c = C1 * t + (C2 + a);
    let (gx, gy) = gradients(seed, i + i32x4::splat(PRIME_X), j + i32x4::splat(PRIME_Y));
    let x2 = x0 + (2.0 * G2 - 1.0);
    let y2 = y0 + (2.0 * G2 - 1.0);
    let n2 = falloff(c, gx * x2 + gy * y2);

    // The third corner: above the diagonal it is the one up, else the one along.
    let up = y0.cmp_gt(x0);
    let x1 = x0 + up.blend(f32x4::splat(G2), f32x4::splat(G2 - 1.0));
    let y1 = y0 + up.blend(f32x4::splat(G2 - 1.0), f32x4::splat(G2));
    let up = bytemuck::cast::<f32x4, i32x4>(up);
    let along = up ^ i32x4::splat(-1);
    let i1 = i + (along & i32x4::splat(PRIME_X));
    let j1 = j + (up & i32x4::splat(PRIME_Y));
    let b = half - x1 * x1 - y1 * y1;
    let (gx, gy) = gradients(seed, i1, j1);
    let n1 = falloff(b, gx * x1 + gy * y1);

    (n0 + n1 + n2) * SCALE
}

/// The crate's `fast_floor` on four lanes: `f as i32`, and one off where
/// `f >= 0.` is false. The cast saturates and makes a `NaN` zero; the one off
/// wraps (see the module).
#[inline]
fn floor_as_the_crate(f: f32x4) -> i32x4 {
    let truncated = f.trunc_int();
    let below_zero = f.cmp_lt(f32x4::ZERO);
    // The mask is all ones or all zeros a lane, so `& 1` is the one to take off.
    truncated - (bytemuck::cast::<f32x4, i32x4>(below_zero) & i32x4::splat(1))
}

/// What a corner contributes: `(a * a) * (a * a) * gradient` where `a > 0.` or
/// `a` is not a number, and zero bits where `a <= 0.`, as the kernel of the
/// crate has it.
#[inline]
fn falloff(a: f32x4, gradient: f32x4) -> f32x4 {
    let value = (a * a) * (a * a) * gradient;
    let live = a.cmp_gt(f32x4::ZERO) | a.is_nan();
    // A dead corner is all zero bits, a live one all ones: `&` is the blend.
    value & live
}

/// The gradient `(xg, yg)` of the crate's `grad_coord_2d` at four corners of
/// the lattice, `(x_primed, y_primed)` being the corners with their primes
/// multiplied in.
///
/// The hash is four lanes wide; the two loads of the table per lane are
/// scalar, since a vector has no gather that safe code could use. The table is
/// a kilobyte, and stays in the first level cache.
#[inline]
fn gradients(seed: i32, x_primed: i32x4, y_primed: i32x4) -> (f32x4, f32x4) {
    let hash = (i32x4::splat(seed) ^ x_primed ^ y_primed) * i32x4::splat(0x27d4eb2d);
    let hash: i32x4 = (hash ^ (hash >> 15)) & i32x4::splat(127 << 1);
    let [a, b, c, d] = hash.to_array();
    let xg = f32x4::from([
        GRADIENTS_2D[a as usize],
        GRADIENTS_2D[b as usize],
        GRADIENTS_2D[c as usize],
        GRADIENTS_2D[d as usize],
    ]);
    let yg = f32x4::from([
        GRADIENTS_2D[(a | 1) as usize],
        GRADIENTS_2D[(b | 1) as usize],
        GRADIENTS_2D[(c | 1) as usize],
        GRADIENTS_2D[(d | 1) as usize],
    ]);
    (xg, yg)
}

/// 3D OpenSimplex2 noise of `seed` at four positions, in the bits of
/// `FastNoiseLite::get_noise_3d` on a noise of that kind with no fractal and
/// the rotation the crate gives that kind by default.
///
/// `x`, `y` and `z` hold the four coordinates of each axis, already multiplied
/// by the frequency (see the module). The result is the noise at
/// `(x[k], y[k], z[k])`, for `k` in `0..4`.
#[inline(always)]
pub fn open_simplex_3d_4(seed: i32, x: [f32; 4], y: [f32; 4], z: [f32; 4]) -> [f32; 4] {
    // The rotation the crate gives this kind unless another one is asked for.
    let at = transform_3d(
        RotationType3D::None,
        f32x4::from(x),
        f32x4::from(y),
        f32x4::from(z),
    );
    single_open_simplex_2(seed, at).to_array()
}

/// The crate's `get_noise_3d` of `noise` at four positions, in its bits, for
/// a noise of the OpenSimplex2 kind: the frequency, the turn of any of the
/// three rotations, and one sample or the octaves of an FBm, a Ridged or a
/// PingPong fractal. `None` for a noise of another kind, which is the crate's
/// own to sample.
///
/// `x`, `y` and `z` hold the four coordinates of each axis as the crate's
/// `get_noise_3d` takes them: the frequency is the noise's (see the module).
#[inline(never)]
pub fn get_noise_3d_4(
    noise: &FastNoiseLite,
    x: [f32; 4],
    y: [f32; 4],
    z: [f32; 4],
) -> Option<[f32; 4]> {
    if noise.noise_type != NoiseType::OpenSimplex2 {
        return None;
    }
    // The frequency and the turn of `transform_noise_coordinate_3d`.
    let frequency = f32x4::splat(noise.frequency);
    let at = transform_3d(
        noise.rotation_type_3d,
        f32x4::from(x) * frequency,
        f32x4::from(y) * frequency,
        f32x4::from(z) * frequency,
    );
    Some(match Fractal::of(noise.fractal_type) {
        // Under none the crate samples once, and under the two a domain warp
        // reads: as under none.
        None => single_open_simplex_2(noise.seed, at).to_array(),
        Some(fractal) => fold_octaves(noise, fractal, [at.x, at.y, at.z], |seed, at| {
            single_open_simplex_2(
                seed,
                Axes {
                    x: at[0],
                    y: at[1],
                    z: at[2],
                },
            )
        }),
    })
}

/// The turn of the crate's `transform_noise_coordinate_3d` on four lanes, on
/// coordinates already multiplied by the frequency: the one the rotation asks
/// for, and for none the turn the crate gives the OpenSimplex2 kinds by
/// default.
#[inline(always)]
fn transform_3d(rotation: RotationType3D, x: f32x4, y: f32x4, z: f32x4) -> Axes {
    match rotation {
        RotationType3D::ImproveXYPlanes => {
            // `x += s2 - z` is `x + (s2 - z)`, and `y = y + s2 - z` is
            // `(y + s2) - z`: the crate's two ways of writing one sum, which
            // round apart.
            let xy = x + y;
            let s2 = xy * TURN_ASIDE;
            let z = z * TURN_FLAT;
            Axes {
                x: x + (s2 - z),
                y: (y + s2) - z,
                z: z + xy * TURN_FLAT,
            }
        }
        RotationType3D::ImproveXZPlanes => {
            let xz = x + z;
            let s2 = xz * TURN_ASIDE;
            let y = y * TURN_FLAT;
            Axes {
                x: x + (s2 - y),
                y: y + xz * TURN_FLAT,
                z: z + (s2 - y),
            }
        }
        // `r = (x + y + z) * r3`, and `r` less each of the three: a rotation,
        // not a skew.
        RotationType3D::None => {
            let r = (x + y + z) * f32x4::splat(R3);
            Axes {
                x: r - x,
                y: r - y,
                z: r - z,
            }
        }
    }
}

/// The crate's `single_open_simplex_2` on four lanes: the kernel alone, over
/// the coordinates as the turn of the transform leaves them.
#[inline(always)]
fn single_open_simplex_2(seed: i32, at: Axes) -> f32x4 {
    let (x, y, z) = (at.x, at.y, at.z);

    // The cell the position is in, and where in the cell it is.
    let i = round_as_the_crate(x);
    let j = round_as_the_crate(y);
    let k = round_as_the_crate(z);
    let x0 = x - f32x4::from_i32x4(i);
    let y0 = y - f32x4::from_i32x4(j);
    let z0 = z - f32x4::from_i32x4(k);

    // Which way each axis points from the corner of the cell (`x_n_sign`), and
    // how far the position is from the center of the cell along it (`ax0`).
    let sign = [
        sign_as_the_crate(x0),
        sign_as_the_crate(y0),
        sign_as_the_crate(z0),
    ];
    let neg_zero = f32x4::splat(-0.0);
    let floats = Floats {
        at: Axes {
            x: x0,
            y: y0,
            z: z0,
        },
        a: (f32x4::splat(0.6) - x0 * x0) - (y0 * y0 + z0 * z0),
        far: Axes {
            x: f32x4::from_i32x4(sign[0]) * (x0 ^ neg_zero),
            y: f32x4::from_i32x4(sign[1]) * (y0 ^ neg_zero),
            z: f32x4::from_i32x4(sign[2]) * (z0 ^ neg_zero),
        },
    };
    let lattice = Lattice {
        seed: i32x4::splat(seed),
        primed: [
            i * i32x4::splat(PRIME_X),
            j * i32x4::splat(PRIME_Y),
            k * i32x4::splat(PRIME_Z),
        ],
        sign,
    };

    // The crate's loop, twice: the corner of the cell and the one next to it,
    // then the same across the cell on the other lattice. The crate sums from
    // zero, and so do the lanes: `0. + n` is not `n` where `n` is a negative
    // zero, which a corner whose gradient is zero can give.
    let (n0, n1, lattice, floats) = turn(lattice, floats);
    let (n2, n3, _, _) = turn(lattice, floats);

    (f32x4::ZERO + n0 + n1 + n2 + n3) * f32x4::splat(SCALE_3D)
}

/// The fractals the lanes fold the octaves of a noise into: the crate's
/// `gen_fractal_fbm_*`, `gen_fractal_ridged_*` and `gen_fractal_ping_pong_*`.
/// Under none the crate samples once, as under the two fractals a domain warp
/// reads, and there is nothing to fold.
#[derive(Clone, Copy)]
enum Fractal {
    Fbm,
    Ridged,
    PingPong,
}

impl Fractal {
    /// The fractal the crate folds under `kind`, if it is one of the three.
    fn of(kind: FractalType) -> Option<Self> {
        match kind {
            FractalType::FBm => Some(Self::Fbm),
            FractalType::Ridged => Some(Self::Ridged),
            FractalType::PingPong => Some(Self::PingPong),
            _ => None,
        }
    }
}

/// The crate's three fractals on four lanes, each the crate's own loop: one
/// call of `sample` an octave, the first at `at` and each next at the
/// coordinates of the one before times the lacunarity, the seed one up each
/// time, and the octaves folded from zero into one sum. In 2D — two axes —
/// the crate holds `noise + 1` at 2 where it weights the next octave, and in
/// 3D it does not.
#[inline]
fn fold_octaves<const AXES: usize>(
    noise: &FastNoiseLite,
    fractal: Fractal,
    mut at: [f32x4; AXES],
    mut sample: impl FnMut(i32, &[f32x4; AXES]) -> f32x4,
) -> [f32; 4] {
    let (one, half, two) = (f32x4::ONE, f32x4::splat(0.5), f32x4::splat(2.0));
    let (lacunarity, gain) = (f32x4::splat(noise.lacunarity), f32x4::splat(noise.gain));
    let weighted = f32x4::splat(noise.weighted_strength);
    let strength = f32x4::splat(noise.ping_pong_strength);
    let mut seed = noise.seed;
    // The crate sums from zero, and so do the lanes: `0. + n` is not `n`
    // where `n` is a negative zero, which an octave can give.
    let mut sum = f32x4::ZERO;
    // What the crate holds in its private `fractal_bounding` (see the module).
    let mut amp = f32x4::splat(fractal_bounding(noise.gain, noise.octaves));
    for _ in 0..noise.octaves {
        let value = sample(seed, &at);
        // `seed += 1`: wrapped, as a release build of the crate has it.
        seed = seed.wrapping_add(1);
        // What the octave adds to the sum, and what it moves the amplitude by:
        // the crate's `lerp(1., b, weighted_strength)` is `1. + weighted * (b - 1.)`.
        let weight = match fractal {
            Fractal::Fbm if AXES == 2 => {
                sum += value * amp;
                (value + one).min(two) * half
            }
            Fractal::Fbm => {
                sum += value * amp;
                (value + one) * half
            }
            // `noise = abs(noise)`: the size of the value, its sign bit cleared.
            Fractal::Ridged => {
                let value = value.abs();
                sum += (value * -2.0 + one) * amp;
                one - value
            }
            Fractal::PingPong => {
                let value = ping_pong((value + one) * strength);
                sum += (value - half) * two * amp;
                value
            }
        };
        amp *= one + weighted * (weight - one);
        for coordinate in &mut at {
            *coordinate *= lacunarity;
        }
        amp *= gain;
    }
    sum.to_array()
}

/// The crate's `ping_pong` on four lanes: `t` less twice the whole part of
/// its half, then itself below 1 and `2. - t` from 1 up. A value that is not
/// a number is below nothing, so the crate takes `2. - t` there, and so do the
/// lanes.
#[inline]
fn ping_pong(t: f32x4) -> f32x4 {
    let t = t - trunc(t * 0.5) * 2.0;
    t.cmp_lt(f32x4::ONE).blend(t, 2.0 - t)
}

/// `f32::trunc` on four lanes. Under `2^31` the whole part is had through
/// the cast to `i32`, which truncates, and back, which is exact there; from
/// `2^31` up a float is whole already, and a value that is not a number stays
/// one: both are taken as they are. The sign is the value's own, so that
/// `-0.5` gives `-0.`.
#[inline]
fn trunc(value: f32x4) -> f32x4 {
    let whole = f32x4::from_i32x4(value.fast_trunc_int());
    let under = value.abs().cmp_lt(2147483648.0);
    under.blend(whole, value) | (value & f32x4::splat(-0.0))
}

/// The same position of the same axis on four lanes.
#[derive(Clone, Copy)]
struct Axes {
    x: f32x4,
    y: f32x4,
    z: f32x4,
}

impl Axes {
    /// The crate's `grad_coord_3d`: `xd * xg + yd * yg + zd * zg`.
    #[inline]
    fn dot(self, gradient: Axes) -> f32x4 {
        self.x * gradient.x + self.y * gradient.y + self.z * gradient.z
    }
}

/// Where the crate's loop stands at the top of a turn, in floats: the corner
/// `(x0, y0, z0)` and its falloff `a`, and how far the position is from the
/// center of the cell, `(ax0, ay0, az0)`.
#[derive(Clone, Copy)]
struct Floats {
    at: Axes,
    a: f32x4,
    far: Axes,
}

/// A corner of the lattice on four lanes: `i`, `j` and `k` with their primes
/// multiplied in, the sign of each axis, and the seed the corner is hashed with.
#[derive(Clone, Copy)]
struct Lattice {
    seed: i32x4,
    primed: [i32x4; 3],
    /// `x_n_sign`, `y_n_sign`, `z_n_sign`.
    sign: [i32x4; 3],
}

/// One turn of the crate's loop: what the corner it starts at contributes and
/// what the corner it steps to contributes, and where the loop stands for the
/// other turn.
#[inline(always)]
fn turn(lattice: Lattice, floats: Floats) -> (f32x4, f32x4, Lattice, Floats) {
    let (x0, y0, z0) = (floats.at.x, floats.at.y, floats.at.z);
    let (ax0, ay0, az0) = (floats.far.x, floats.far.y, floats.far.z);
    let (i, j, k) = (lattice.primed[0], lattice.primed[1], lattice.primed[2]);
    let a = floats.a;

    let n0 = live_falloff(a, gradient(lattice.seed, [i, j, k], floats.at));

    // The turn steps along the axis the position is farthest from the center
    // on. The crate asks it of each position; the lanes take all three ways
    // and the masks keep one, in the crate's order: a comparison that is not
    // true leaves the axis out, as it does in the crate, `NaN` included.
    let along_x = (ax0.cmp_ge(ay0)) & (ax0.cmp_ge(az0));
    let along_y = ((ay0.cmp_gt(ax0)) & (ay0.cmp_ge(az0))) & (!along_x);
    let along_z = (!along_x) & (!along_y);
    let along = [along_x, along_y, along_z];
    let primes = [
        i32x4::splat(PRIME_X),
        i32x4::splat(PRIME_Y),
        i32x4::splat(PRIME_Z),
    ];

    // The corner it steps to: the axis it moves along less its sign times the
    // prime (`i1 = i - x_n_sign * PRIME_X` along x, and so on), the others as
    // they were.
    let stepped: [i32x4; 3] = std::array::from_fn(|axis| {
        let moves = bytemuck::cast::<f32x4, i32x4>(along[axis]);
        lattice.primed[axis] - (moves & (lattice.sign[axis] * primes[axis]))
    });
    let sign = lattice.sign.map(f32x4::from_i32x4);
    // `(x_n_sign * 2) as f32`: wrapped, as a release build of the crate has it.
    let twice = lattice.sign.map(|s| f32x4::from_i32x4(s * i32x4::splat(2)));
    let (sx, sy, sz) = (sign[0], sign[1], sign[2]);
    let x1 = x0 + sx;
    let y1 = y0 + sy;
    let z1 = z0 + sz;
    let one = a + f32x4::ONE;
    let b = along_x.blend(
        one - twice[0] * x1,
        along_y.blend(one - twice[1] * y1, one - twice[2] * z1),
    );
    let stepped_at = Axes {
        x: along_x.blend(x1, x0),
        y: along_y.blend(y1, y0),
        z: along_z.blend(z1, z0),
    };
    let n1 = live_falloff(b, gradient(lattice.seed, stepped, stepped_at));

    // The other turn starts across the cell, on the other lattice: `0.5 - ax0`
    // is how far the corner across is, the signs flip, and so does the seed.
    let half = f32x4::splat(0.5);
    let ax0 = half - ax0;
    let ay0 = half - ay0;
    let az0 = half - az0;
    let floats = Floats {
        at: Axes {
            x: sx * ax0,
            y: sy * ay0,
            z: sz * az0,
        },
        a: a + ((f32x4::splat(0.75) - ax0) - (ay0 + az0)),
        far: Axes {
            x: ax0,
            y: ay0,
            z: az0,
        },
    };
    let lattice = Lattice {
        seed: !lattice.seed,
        primed: std::array::from_fn(|axis| {
            lattice.primed[axis] + ((lattice.sign[axis] >> 1) & primes[axis])
        }),
        sign: lattice.sign.map(Neg::neg),
    };
    (n0, n1, lattice, floats)
}

/// What a corner contributes in 3D: `(a * a) * (a * a) * gradient` where
/// `a > 0.`, and zero bits where it is not. A falloff that is not a number
/// adds nothing here, where the 2D kernel computes it: the 3D kernel of the
/// crate tests `a > 0.`, which a `NaN` fails.
#[inline]
fn live_falloff(a: f32x4, gradient: f32x4) -> f32x4 {
    // A dead corner is all zero bits, a live one all ones: `&` is the blend.
    ((a * a) * (a * a) * gradient) & a.cmp_gt(f32x4::ZERO)
}

/// The crate's `fast_round` on four lanes: `(f + 0.5) as i32` from zero up and
/// `(f - 0.5) as i32` below. The cast saturates and makes a `NaN` zero.
#[inline]
fn round_as_the_crate(f: f32x4) -> i32x4 {
    let half = f
        .cmp_ge(f32x4::ZERO)
        .blend(f32x4::splat(0.5), f32x4::splat(-0.5));
    (f + half).trunc_int()
}

/// The crate's `x_n_sign` of four lanes, `(-1. - x0) as i32 | 1`: `-1` from
/// zero up and `1` below, and saturated where the corner is far out, as the
/// cast is — the lanes take the value the crate takes, not the `-1` or the `1`
/// a position in a cell would give.
#[inline]
fn sign_as_the_crate(x0: f32x4) -> i32x4 {
    (f32x4::splat(-1.0) - x0).trunc_int() | i32x4::ONE
}

/// The gradient `(xg, yg, zg)` of the crate's `grad_coord_3d` on four lanes
/// dotted with the position, the corner being `x`, `y` and `z` with their
/// primes multiplied in.
///
/// The hash is four lanes wide. The table is read one row to a lane and turned
/// a component to a lane, since a vector has no gather that safe code could
/// use; it is a kilobyte, and stays in the first level cache.
#[inline]
fn gradient(seed: i32x4, corner: [i32x4; 3], at: Axes) -> f32x4 {
    let hash = (seed ^ corner[0] ^ corner[1] ^ corner[2]) * i32x4::splat(0x27d4eb2d);
    let hash: i32x4 = (hash ^ (hash >> 15)) & i32x4::splat(63 << 2);
    let [a, b, c, d] = hash.to_array();
    let [x, y, z, _] = f32x4::transpose([
        f32x4::from(GRADIENTS_3D[a as usize >> 2]),
        f32x4::from(GRADIENTS_3D[b as usize >> 2]),
        f32x4::from(GRADIENTS_3D[c as usize >> 2]),
        f32x4::from(GRADIENTS_3D[d as usize >> 2]),
    ]);
    at.dot(Axes { x, y, z })
}
