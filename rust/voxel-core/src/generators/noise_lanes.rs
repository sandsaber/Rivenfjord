//! Lane kernels of the noise: the crate's scalar noise, four positions at a
//! time, in the bits of the crate.
//!
//! `fastnoise-lite` samples one position per call: `get_noise_2d` reads the
//! settings, matches the fractal and the kind, and runs the kernel on scalars.
//! There is no batched form, and the noise is most of what a sampled block
//! costs. [`open_simplex_2d_4`] is the 2D OpenSimplex2 kernel — the noise of
//! the fjord of the demo and of a graph's `Noise2D` node with no fractal —
//! written once for four lanes, on `wide::f32x4`.
//!
//! It is the kernel of the crate and nothing else. What a call of the crate
//! does around the kernel is the caller's:
//!
//! - the kind is OpenSimplex2, the fractal `None`, and there is no warp and no
//!   rotation to choose in 2D;
//! - the coordinates arrive already multiplied by the frequency, as the
//!   crate's `transform_noise_coordinate_2d` hands them to the kernel. The
//!   multiplication is one rounding of `f32`, so `x * frequency` here is the
//!   same bits as inside the crate.
//!
//! Every operation is the crate's operation, in the crate's order, on four
//! lanes at once: the same constants rounded the same way, `(a * a) * (a * a)`
//! for a falloff, `xd * xg + yd * yg` for a gradient, and no fused
//! multiplication. The three things the kernel branches on are masks: a
//! corner whose falloff is not above zero contributes zero bits (its bits are
//! masked off, not multiplied by zero: `0.0 * inf` is `NaN`), a falloff that
//! is not a number is computed as the crate computes it (`!(a <= 0.)` is true
//! for `NaN`), and the third corner is chosen before its gradient is looked
//! up.
//!
//! A coordinate that is not a number gives a value that is not a number, as
//! it does with the crate. Which sign that `NaN` carries is nothing the
//! standard fixes, and the two do not agree on it: the compiler takes it from
//! another operand in the scalar code than in the vector one. The parity test
//! asks for a `NaN` there, and for the bits everywhere else.
//!
//! The floor is the crate's `fast_floor` (`f as i32`, and one off below zero),
//! which saturates like the cast does: a skewed coordinate of `f32::MAX` gives
//! `i32::MAX`, and one below `-2^31` gives `i32::MIN` less one. The crate
//! takes that one off with a checked subtraction, so a debug build of it
//! panics there while a release build wraps; the lanes wrap, as the release
//! build does, since that is the build a terrain runs. `tests/noise_lanes_parity.rs`
//! holds the lanes to the crate on all of it.

use wide::{f32x4, i32x4, CmpGt, CmpLt};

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

/// The constants of the crate's kernel, in the order the crate computes them
/// (`single_simplex_2d` and its `transform_noise_coordinate_2d`): each one
/// rounded once per operation in `f32`, as the crate's are.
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

/// 2D OpenSimplex2 noise of `seed` at four positions, in the bits of
/// `FastNoiseLite::get_noise_2d` on a noise of that kind with no fractal.
///
/// `x` and `y` hold the four coordinates of each axis, already multiplied by
/// the frequency (see the module). The result is the noise at `(x[k], y[k])`,
/// for `k` in `0..4`, in `[-1, 1]` where the crate's is.
#[inline]
pub fn open_simplex_2d_4(seed: i32, x: [f32; 4], y: [f32; 4]) -> [f32; 4] {
    // The skew of `transform_noise_coordinate_2d`.
    let x = f32x4::from(x);
    let y = f32x4::from(y);
    let skew = (x + y) * F2;
    let x = x + skew;
    let y = y + skew;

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

    ((n0 + n1 + n2) * SCALE).to_array()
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
