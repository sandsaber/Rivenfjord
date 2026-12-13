//! FastNoise2 kernels exclusive to serialized generators. See scalar.rs
//! for license and upstream revision.
use super::scalar::{self, SQRT3};
use std::array::from_fn;

/// Interpolate one vector per lattice corner, adding the resulting warp
/// to the original coordinates and returning its unscaled length.
pub(super) fn warp<const N: usize>(
    seed: i32,
    p: [f32; N],
    amplitude: f32,
    out: &mut [f32; N],
) -> f32 {
    let bits = 32 / N;
    let mask = (1 << bits) - 1;
    let center = mask as f32 * 0.5;
    let mut values = [[0.0; N]; 16];
    let mut count = 1 << N;
    for (corner, v) in values[..count].iter_mut().enumerate() {
        let cell: [i32; N] =
            from_fn(|i| (p[i].floor() as i32).wrapping_add(((corner >> i) & 1) as i32));
        let hash = scalar::hash(seed, cell).wrapping_mul(scalar::HASH_MULTIPLIER);
        *v = from_fn(|i| ((hash >> (bits * i)) & mask) as f32);
    }
    for x in p {
        let t = x - x.floor();
        let t = t * t * (3.0 - 2.0 * t);
        count /= 2;
        for i in 0..count {
            let a = values[i * 2];
            let b = values[i * 2 + 1];
            values[i] = from_fn(|j| a[j] + t * (b[j] - a[j]));
        }
    }
    let v = values[0].map(|x| (x - center) * center.recip());
    for i in 0..N {
        out[i] += v[i] * amplitude;
    }
    let square = v.iter().rev().map(|x| x * x).sum::<f32>();
    square * scalar::inv_sqrt(square)
}

fn fourth(x: f32) -> f32 {
    let x = x * x;
    x * x
}

pub(super) fn open_simplex_s<const N: usize>(seed: i32, p: [f32; N]) -> f32 {
    if N == 2 {
        return smooth2(seed, p[0], p[1]);
    }
    // Like OpenSimplex2, the 4D overload falls back to 3D.
    let f = (2.0 / 3.0) * (p[0] + p[1] + p[2]);
    let rotated = [p[0], p[1], p[2]].map(|x| f - x);
    let mut base = rotated.map(|x| x.floor() as i32);
    let mut frac = rotated.map(|x| x - x.floor());
    let mut value = 0.0;
    for seed in [seed, !seed] {
        let [x, y, z] = frac;
        let a = (((0.75 - z * z) - y * y) - x * x) * 0.5;
        let planes = [
            z + y + x - 1.5,
            z + y - x - 0.5,
            x - 0.5 + (z - y),
            x - 0.5 - (z - y),
        ];
        for (i, d) in planes.into_iter().enumerate() {
            let flip = d >= 0.0;
            let mut weight = if i == 0 { a } else { a - 0.5 + frac[i - 1] };
            if flip {
                weight += d;
            }
            let offset: [i32; 3] = from_fn(|j| i32::from(flip ^ (i == j + 1)));
            let vertex: [i32; 3] = from_fn(|j| base[j].wrapping_add(offset[j]));
            let delta: [f32; 3] = from_fn(|j| frac[j] - offset[j] as f32);
            value += fourth(weight.max(0.0))
                * scalar::gradient(scalar::hash(seed, vertex), delta, false);
        }
        for i in 0..3 {
            if frac[i] >= 0.5 {
                base[i] = base[i].wrapping_add(1);
                frac[i] -= 0.5;
            } else {
                frac[i] += 0.5;
            }
        }
    }
    144.73642 * value
}

fn smooth2(seed: i32, x: f32, y: f32) -> f32 {
    const G: f32 = (SQRT3 - 3.0) / 6.0;
    const DIAGONAL: f32 = 1.0 + 2.0 * G;
    let s = 0.5 * (SQRT3 - 1.0) * (x + y);
    let (x, y) = (x + s, y + s);
    let (bx, by) = (x.floor(), y.floor());
    let dot = |i: i32, j: i32, x: f32, y: f32| {
        let cell = [(bx as i32).wrapping_add(i), (by as i32).wrapping_add(j)];
        scalar::gradient(scalar::hash(seed, cell), [x, y], true)
    };
    let (x, y) = (x - bx, y - by);
    let upper = x + y > 1.0;
    let boundary = if upper { -1.0 } else { 0.0 };
    let fx = y - 2.0 * x < boundary;
    let fy = x - 2.0 * y < boundary;
    let t = G * (x + y);
    let (x, y) = (x + t, y + t);
    let weight = |x: f32, y: f32| (2.0 / 3.0 - y * y) - x * x;
    let a = weight(x, y);
    let mut value = fourth(a) * dot(0, 0, x, y);
    let a1 = 2.0 * DIAGONAL * (1.0 / G + 2.0) * t + (a - 2.0 * DIAGONAL * DIAGONAL);
    value += fourth(a1) * dot(1, 1, x - DIAGONAL, y - DIAGONAL);
    let shift = if upper { G + 1.0 } else { -G };
    let (x, y) = (x - shift, y - shift);
    let other = |forward| 2 * i32::from(forward) - i32::from(!upper);
    let (u, v) = if fx {
        (x - DIAGONAL, y - 2.0 * G)
    } else {
        (x + 1.0, y)
    };
    value += fourth(weight(u, v).max(0.0)) * dot(other(fx), i32::from(upper), u, v);
    let (u, v) = if fy {
        (x - 2.0 * G, y - DIAGONAL)
    } else {
        (x, y + 1.0)
    };
    value += fourth(weight(u, v).max(0.0)) * dot(i32::from(upper), other(fy), u, v);
    9.289937 * value
}

// FastSIMD::Pow_f32 uses its own log and exponential approximations,
// including the convention Log_f32(x <= 0) = 0.
pub(super) fn pow(value: f32, exponent: f32) -> f32 {
    let log = if value > 0.0 {
        let bits = value.max(f32::MIN_POSITIVE).to_bits();
        let mut x = f32::from_bits((bits & 0x7fffff) | 0x3f000000);
        let mut e = (bits >> 23) as f32 - 126.0;
        if x < std::f32::consts::FRAC_1_SQRT_2 {
            x += x;
            e -= 1.0;
        }
        x -= 1.0;
        let y = [
            -0.1151461,
            0.116769984,
            -0.12420141,
            0.14249323,
            -0.16668057,
            0.20000714,
            -0.24999994,
            0.3333333,
        ]
        .into_iter()
        .fold(0.070376836, |y, c| y * x + c);
        let square = x * x;
        let y = y * x * square * (e * -0.00021219444) - square * 0.5;
        x + y + e * 0.6933594
    } else {
        0.0
    };
    let mut x = (exponent * log).clamp(-88.37626, 88.37626);
    let k = (x * std::f32::consts::LOG2_E + 0.5).floor();
    x -= k * 0.6933594;
    x -= k * (-0.00021219444);
    let y = [0.0013981999, 0.008333452, 0.041665796, 0.16666666, 0.5]
        .into_iter()
        .fold(0.00019875691, |y, c| y * x + c);
    (y * (x * x) + (x + 1.0)) * f32::from_bits(((k as i32 + 127) as u32) << 23)
}
