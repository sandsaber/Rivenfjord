// MIT License
//
// Copyright (c) 2020 Jordan Peck
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
//
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
//
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
// SOFTWARE.

//! Scalar FastNoise2 kernels from thirdparty/fast_noise_2 at 44ef4bf1.
//! FastSIMD's scalar reciprocal, inverse square root, cosine and operation
//! order matter here. The other SIMD levels can produce different bits.

use fastnoise_lite::{FastNoiseLite, FractalType};
use std::array::from_fn;

const PRIMES: [i32; 4] = [501125321, 1136930381, 1720413743, 1066037191];
pub(super) const HASH_MULTIPLIER: i32 = 0x27d4eb2d;
pub(super) const SQRT3: f32 = 1.7320508;

/// A FastNoise2 source, either a built-in generator or an immutable decoded tree.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Encoded(std::sync::Arc<super::Tree>),
    OpenSimplex2,
    Simplex,
    Perlin,
    Value,
    Cellular {
        distance: i32,
        return_type: i32,
        indices: [u8; 2],
    },
    CellularValue {
        distance: i32,
        index: u8,
    },
}

impl Source {
    pub fn from_resource(
        kind: i32,
        distance: i32,
        return_type: i32,
        indices: [i32; 2],
    ) -> Option<Self> {
        let indices = indices.map(|i| i.clamp(0, 3) as u8);
        Some(match kind {
            0 => Self::OpenSimplex2,
            1 => Self::Simplex,
            2 => Self::Perlin,
            3 => Self::Value,
            4 => Self::Cellular {
                distance,
                return_type,
                indices,
            },
            6 => Self::CellularValue {
                distance,
                index: indices[0],
            },
            _ => return None,
        })
    }

    /// The common settings (seed, scale, fractal and jitter) live in the
    /// existing noise sampler. DomainScale runs inside each fractal octave.
    pub(crate) fn sample<const N: usize>(&self, settings: &FastNoiseLite, mut p: [f32; N]) -> f32 {
        // An encoded tree defines its own scale, fractals and transforms.
        if let Self::Encoded(tree) = self {
            return tree.sample(settings.seed, p);
        }
        let octaves = if settings.fractal_type == FractalType::None {
            1
        } else {
            settings.octaves.clamp(1, 32)
        };
        let mut amp = super::super::noise_range::fractal_bounding(settings.gain, octaves);
        let mut sum = 0.0;
        for i in 0..octaves {
            let seed = settings.seed.wrapping_add(i);
            let scaled = p.map(|x| x * settings.frequency);
            let noise = self.single(seed, scaled, settings.cellular_jitter_modifier);
            let value = match settings.fractal_type {
                FractalType::Ridged => 1.0 - 2.0 * noise.abs(),
                FractalType::PingPong => {
                    let t = (noise + 1.0) * settings.ping_pong_strength;
                    let t = t - (t * 0.5).round_ties_even() * 2.0;
                    if t < 1.0 {
                        t
                    } else {
                        2.0 - t
                    }
                }
                _ => noise,
            };
            sum += value * amp;
            p = p.map(|x| x * settings.lacunarity);
            amp *= settings.gain;
        }
        sum
    }

    pub(super) fn single<const N: usize>(&self, seed: i32, p: [f32; N], jitter: f32) -> f32 {
        match *self {
            Self::Encoded(ref tree) => tree.sample(seed, p),
            // OpenSimplex2 inherits Generator's 4D overload, which drops w.
            Self::OpenSimplex2 if N >= 3 => open_simplex_3d(seed, [p[0], p[1], p[2]]),
            Self::OpenSimplex2 | Self::Simplex => simplex(seed, p, *self == Self::OpenSimplex2),
            Self::Perlin | Self::Value => lattice(seed, p, *self == Self::Perlin),
            Self::Cellular {
                distance,
                return_type,
                indices,
            } => cellular(seed, p, jitter, distance, Some(return_type), indices),
            Self::CellularValue { distance, index } => {
                cellular(seed, p, jitter, distance, None, [index, 0])
            }
        }
    }
}

// FastSIMD's polynomial uses these rounded constants for quadrant reduction.
#[allow(clippy::approx_constant)]
pub(super) fn cos(angle: f32) -> f32 {
    let v = angle.abs();
    let v = v - (v * 0.1591549).floor() * 6.283185;
    let (a, sign) = if v < 1.570796 {
        (v, 1.0)
    } else if v < 4.712389 {
        (3.141593 - v, -1.0)
    } else {
        (6.283185 - v, 1.0)
    };
    let a = a * a;
    sign * (a * (a * 0.03679168 - 0.49558072) + 0.99940307)
}

#[allow(clippy::approx_constant)]
pub(crate) fn tile_axis(i: u32, size: u32) -> (f32, f32) {
    let radius = size as f32 * 0.15915494;
    let angle = (i % size) as f32 * radius.recip();
    (cos(angle) * radius, cos(1.570796 - angle) * radius)
}

pub(crate) fn tile_position(x: u32, y: u32, width: u32, height: u32) -> [f32; 4] {
    let (x, z) = tile_axis(x, width);
    let (y, w) = tile_axis(y, height);
    [x, y, z, w]
}

pub(super) fn hash<const N: usize>(seed: i32, cell: [i32; N]) -> i32 {
    cell.into_iter()
        .zip(PRIMES)
        .fold(seed, |h, (x, prime)| h ^ x.wrapping_mul(prime))
}

pub(super) fn gradient<const N: usize>(h: i32, p: [f32; N], fancy: bool) -> f32 {
    let h = h.wrapping_mul(HASH_MULTIPLIER);
    let h = (h >> 15) ^ h;
    let signed = |value: f32, bits: i32, flag| if bits & flag != 0 { -value } else { value };
    let (x, y) = (p[0], p[1]);
    if fancy {
        let index = ((h & 0x3fffff) as f32 * (4.0 / 3.0)).round_ties_even() as i32;
        let (a, b) = if index & 4 == 0 { (x, y) } else { (y, x) };
        let dot = if index & 2 == 0 {
            a * SQRT3 + signed(b, index, 1)
        } else {
            2.0 * a
        };
        return signed(dot, index, 8);
    }
    if N == 2 {
        let (x, y) = (signed(x, h, 1), signed(y, h, 2));
        let (a, b) = if h & 4 == 0 { (x, y) } else { (y, x) };
        return (1.0 + std::f32::consts::SQRT_2) * a + b;
    }
    let z = p[2];
    if N == 3 {
        let mask = h & 13;
        let u = if mask < 8 { x } else { y };
        let v = match mask {
            0 | 1 => y,
            12 => x,
            _ => z,
        };
        return signed(u, h, 1) + signed(v, h, 2);
    }
    let mask = h & 24;
    let a = if mask > 0 { x } else { y };
    let b = if mask > 8 { y } else { z };
    let c = if mask > 16 { z } else { p[3] };
    signed(a, h, 1) + signed(b, h, 2) + signed(c, h, 4)
}

fn lattice<const N: usize>(seed: i32, p: [f32; N], perlin: bool) -> f32 {
    let origin = p.map(f32::floor);
    let frac: [f32; N] = from_fn(|i| p[i] - origin[i]);
    let mut values = [0.0; 16];
    let mut count = 1 << N;
    for (corner, value) in values[..count].iter_mut().enumerate() {
        let offset = |i: usize| ((corner >> i) & 1) as i32;
        let cell: [i32; N] = from_fn(|i| (origin[i] as i32).wrapping_add(offset(i)));
        let h = hash(seed, cell);
        *value = if perlin {
            gradient::<N>(h, from_fn(|i| frac[i] - offset(i) as f32), false)
        } else {
            h.wrapping_mul(h).wrapping_mul(HASH_MULTIPLIER) as f32 / i32::MAX as f32
        };
    }
    for t in frac {
        let t = if perlin {
            t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
        } else {
            t * t * (3.0 - t * 2.0)
        };
        count /= 2;
        for i in 0..count {
            let a = values[i * 2];
            values[i] = a + t * (values[i * 2 + 1] - a);
        }
    }
    if !perlin {
        values[0]
    } else {
        values[0] * if N == 2 { 0.579107 } else { 0.9649214 }
    }
}

fn contribution<const N: usize>(seed: i32, cell: [i32; N], delta: [f32; N], open: bool) -> f32 {
    let radius = if N == 2 { 0.5 } else { 0.6 };
    let t = if open {
        delta.iter().fold(radius, |t, d| t - d * d)
    } else {
        delta.iter().rev().fold(radius, |t, d| t - d * d)
    }
    .max(0.0);
    let t = t * t;
    gradient(hash(seed, cell), delta, open && N == 2) * (t * t)
}

fn simplex<const N: usize>(seed: i32, p: [f32; N], open: bool) -> f32 {
    const SQRT5: f32 = 2.236068;
    let (f, g, scale) = match N {
        2 => (
            (SQRT3 - 1.0) * 0.5,
            (3.0 - SQRT3) / 6.0,
            if open { 49.918427 } else { 38.283688 },
        ),
        3 => (1.0 / 3.0, 0.5, 32.694283),
        _ => ((SQRT5 - 1.0) / 4.0, (5.0 - SQRT5) / 20.0, 27.0),
    };
    let s = f * p.iter().sum::<f32>();
    let cell = p.map(|x| (x + s).floor());
    let frac: [f32; N] = from_fn(|i| p[i] + s - cell[i]);
    let delta: [f32; N] = if N == 2 {
        let shift = g * cell.iter().sum::<f32>();
        from_fn(|i| p[i] - (cell[i] - shift))
    } else {
        let shift = g * frac.iter().sum::<f32>();
        frac.map(|x| x - shift)
    };
    let mut rank = [0; N];
    for i in 0..N {
        for j in i + 1..N {
            let d = if N == 3 { &frac } else { &delta };
            let first = d[i] > d[j] || (N != 2 && d[i] == d[j]);
            rank[if first { i } else { j }] += 1;
        }
    }
    let mut value = 0.0;
    for corner in (0..=N).rev() {
        let offset = rank.map(|r| i32::from(r >= N - corner));
        let vertex: [i32; N] = from_fn(|i| (cell[i] as i32).wrapping_add(offset[i]));
        let d = if corner == N {
            delta.map(|d| d + (g * N as f32 - 1.0))
        } else {
            from_fn(|i| delta[i] - offset[i] as f32 + g * corner as f32)
        };
        value += contribution(seed, vertex, d, open);
    }
    scale * value
}

fn open_simplex_3d(seed: i32, p: [f32; 3]) -> f32 {
    let f = (2.0 / 3.0) * p.iter().sum::<f32>();
    let mut p = p.map(|x| f - x);
    let mut value = 0.0;
    for seed in [seed, !seed] {
        let near = p.map(f32::round_ties_even);
        let delta: [f32; 3] = from_fn(|i| p[i] - near[i]);
        let [x, y, z] = delta.map(f32::abs);
        let axis = if x >= y.max(z) {
            0
        } else if y >= z {
            1
        } else {
            2
        };
        let mut next = near;
        next[axis] += 1.0f32.copysign(delta[axis]);
        for cell in [next, near] {
            value += contribution(
                seed,
                cell.map(|x| x as i32),
                from_fn(|i| p[i] - cell[i]),
                true,
            );
        }
        p = p.map(|x| x + 0.5);
    }
    value * 32.694283
}

pub(super) fn inv_sqrt(x: f32) -> f32 {
    let a = f32::from_bits(0x5f3759dfu32.wrapping_sub(x.to_bits() >> 1));
    a * (1.5 - 0.5 * x * a * a)
}

pub(super) fn distance<const N: usize>(metric: i32, d: [f32; N]) -> f32 {
    match metric {
        2 => d.iter().rev().fold(0.0, |sum, x| sum + x.abs()),
        3 => d.iter().map(|x| x * x + x.abs()).sum(),
        4 => d.into_iter().map(f32::abs).fold(0.0, f32::max),
        _ => {
            let square = d.iter().map(|x| x * x).sum::<f32>();
            if metric == 0 {
                inv_sqrt(square) * square
            } else {
                square
            }
        }
    }
}

pub(super) fn reciprocal(value: f32) -> f32 {
    let r = f32::from_bits(0xbe6eb3beu32.wrapping_sub(value.to_bits()) >> 1);
    r * r
}

fn cellular<const N: usize>(
    seed: i32,
    p: [f32; N],
    jitter: f32,
    metric: i32,
    return_type: Option<i32>,
    indices: [u8; 2],
) -> f32 {
    let [a, b] = indices.map(|i| usize::from(i.min(3)));
    let last = if return_type.is_some() { a.max(b) } else { a };
    let mut nearest = [(f32::INFINITY, 0); 4];
    visit_cells(seed, p, jitter, metric, |distance, h, _| {
        let mut candidate = (distance, h);
        for current in &mut nearest[..=last] {
            if candidate.0 < current.0 {
                std::mem::swap(current, &mut candidate);
            }
        }
    });
    let Some(op) = return_type else {
        return nearest[a].1 as f32 / i32::MAX as f32;
    };
    // CellularDistance::GetReturn takes another root for each selected
    // Euclidean distance, even when both indices refer to the same entry.
    if metric == 0 {
        for i in [a, b] {
            nearest[i].0 *= inv_sqrt(nearest[i].0);
        }
    }
    let (x, y) = (nearest[a].0, nearest[b].0);
    match op {
        1 => x + y,
        2 => x - y,
        3 => x * y,
        4 => x * reciprocal(y),
        _ => x,
    }
}

pub(super) fn visit_cells<const N: usize>(
    seed: i32,
    p: [f32; N],
    jitter: f32,
    metric: i32,
    mut visit: impl FnMut(f32, i32, [f32; N]),
) {
    let (bits, scale) = match N {
        2 => (16, 0.437016),
        3 => (10, 0.396144),
        _ => (8, 0.366025),
    };
    let mask = (1 << bits) - 1;
    let jitter = scale * jitter;
    let origin = p.map(|x| (x.round_ties_even() as i32).wrapping_sub(1));
    // Visit x outermost, preserving the first candidate in every tie.
    for mut id in 0..3_usize.pow(N as u32) {
        let mut cell = origin;
        let mut delta = [0.0; N];
        for i in (0..N).rev() {
            let offset = id % 3;
            id /= 3;
            cell[i] = cell[i].wrapping_add(offset as i32);
            delta[i] = origin[i] as f32 - p[i];
            for _ in 0..offset {
                delta[i] += 1.0;
            }
        }
        let h = hash(seed, cell).wrapping_mul(HASH_MULTIPLIER);
        let direction: [f32; N] =
            from_fn(|i| ((h >> (i * bits)) & mask) as f32 - mask as f32 * 0.5);
        let magnitude = direction.iter().rev().map(|x| x * x).sum();
        let factor = jitter * inv_sqrt(magnitude);
        for i in 0..N {
            delta[i] += direction[i] * factor;
        }
        visit(distance(metric, delta), h, delta);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::simple::NoiseConfig;

    #[test]
    fn matches_pinned_scalar_samples_and_tiles() {
        // FastNoise2 44ef4bf1, only FASTSIMD_COMPILE_SCALAR enabled, g++
        // -O1 -fwrapv -ffp-contract=off. DomainScale(1/8), GenSingle2D,
        // GenSingle3D and GenTileable2D(12, 8, 1, 1337) at offsets 0,17,83.
        let expected = [
            [0xbe386e87, 0xbecb2faa, 0x3f0ee1a1, 0xbf57ff59, 0x3f66a272],
            [0x3ecd48f1, 0x3e5455b8, 0xbe9dacc5, 0xbe432daa, 0x3dac8e07],
            [0xbefc6ae5, 0xbc1ca512, 0xbd52c0fa, 0xbd401ce0, 0x3d88f6be],
            [0xbc5905e0, 0x3e83d57c, 0xbf3067f2, 0xbf348a73, 0xbf331fe4],
            [0x3f74b993, 0x3f68faa8, 0x3f56f58f, 0x3f6c6087, 0x3f6f656c],
            [0x3fe28732, 0x3fbc98aa, 0x3fb1985c, 0x3fc0bca6, 0x3fe3f637],
            [0xbde7c8d0, 0xbdf425c0, 0xbe9abdf4, 0xbca5d640, 0xbddd5d00],
            [0x4098ad52, 0x408f9aaf, 0x4064efec, 0x40846a71, 0x409e466a],
            [0x3f73c997, 0x3f6d112a, 0x3f427010, 0x3f82db30, 0x3f59cf88],
            [0x3dae70a4, 0xbf69a3e9, 0x3d6007c1, 0x3d6007c1, 0x3d6007c1],
            [0x3f042495, 0xbf311afe, 0x3f1d0756, 0xbf3521c1, 0x3f1d0756],
            [0xbf311afe, 0xbeed059c, 0xbf3521c1, 0xbea7fbed, 0xbf3521c1],
            [0x3ed8d8c2, 0xbcdbbc3c, 0xbe48f8e0, 0xbcf66170, 0x3d826903],
            [0x3e8419eb, 0x3f504b58, 0x3f3ba03f, 0x3f55783e, 0x3f47a8ff],
            [0xbe4d2d2e, 0x3e386a5d, 0x3f17ed21, 0x3eb8e69d, 0x3eddef64],
        ];
        for (i, bits) in expected.into_iter().enumerate() {
            let (kind, metric, indices, fractal) = match i {
                0..=3 => (i as i32, 0, [0, 1], FractalType::None),
                4..=8 => (4, i as i32 - 4, [2, 3], FractalType::None),
                9..=11 => (6, 4, [i as i32 - 9, 1], FractalType::None),
                12 => (1, 0, [0, 1], FractalType::FBm),
                13 => (2, 0, [0, 1], FractalType::Ridged),
                _ => (3, 0, [0, 1], FractalType::PingPong),
            };
            let sampler = NoiseConfig {
                seed: Some(1337),
                frequency: Some(0.125),
                fast_noise2: Source::from_resource(kind, metric, metric, indices),
                fractal_type: Some(fractal),
                cellular_jitter: Some(if kind == 4 { 0.63 } else { 1.0 }),
                ..Default::default()
            }
            .sampler();
            let tile = |x, y| sampler.tileable_2d(x, y, 12, 8).unwrap();
            let samples = [
                sampler.get_noise_2d(3.125, -11.75),
                sampler.get_noise_3d(3.125, -11.75, 5.25),
                tile(0, 0),
                tile(5, 1),
                tile(11, 6),
            ];
            assert_eq!(samples.map(f32::to_bits), bits, "case {i}: {samples:?}");
            assert_eq!(tile(5, 1), tile(17, 9));
        }
    }
}
