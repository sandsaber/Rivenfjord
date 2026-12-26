//! FastNoise2 node serialization at 44ef4bf1. Metadata.cpp writes each
//! generator's variables, required children and hybrids in that order.
//! References index completed nodes, so the resulting graph is acyclic.
//! Scalar formulas are under the MIT license reproduced in scalar.rs.

mod kernels;
#[cfg(test)]
mod tests;

use super::{scalar, Source};
use std::array::from_fn;

// Limit both the parser and the evaluation after expanding references.
// In particular, a chain of Add nodes sharing both children doubles the
// sample cost at each level, and nested fractals multiply that cost again.
const MAX_DEPTH: usize = 24;
const MAX_NODES: usize = 256;
const MAX_WORK: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct Tree {
    nodes: Vec<Node>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Input {
    Constant(f32),
    Node(usize),
}

#[derive(Debug, Clone, PartialEq)]
struct Node {
    kind: Kind,
    vars: [u32; 8],
    inputs: [Input; 5],
    depth: usize,
    work: usize,
}

// FastNoise_BuildList.inl and Metadata::GetAll(). Each row gives the
// variables (four bytes each), required generators and hybrid sources.
macro_rules! metadata {
    ($($kind:ident: $vars:literal, $required:literal, $hybrids:literal;)*) => {
        #[derive(Debug,Clone,Copy,PartialEq,Eq)]
        enum Kind { $($kind,)* }
        const METADATA: &[(Kind,&[u8],usize,usize)] = &[
            $((Kind::$kind,$vars,$required,$hybrids),)*
        ];
    };
}

metadata! {
    Constant: b"f",0,0;
    White: b"",0,0;
    Checkerboard: b"f",0,0;
    SineWave: b"f",0,0;
    PositionOutput: b"ffffffff",0,0;
    DistanceToPoint: b"iffff",0,0;
    Value: b"",0,0;
    Perlin: b"",0,0;
    Simplex: b"",0,0;
    OpenSimplex2: b"",0,0;
    CellularValue: b"ii",0,1;
    CellularDistance: b"iiii",0,1;
    CellularLookup: b"if",1,1;
    FractalFBm: b"if",1,2;
    FractalPingPong: b"if",1,3;
    FractalRidged: b"if",1,2;
    DomainWarpGradient: b"f",1,1;
    DomainWarpFractalProgressive: b"if",1,2;
    DomainWarpFractalIndependent: b"if",1,2;
    DomainScale: b"f",1,0;
    DomainOffset: b"",1,4;
    DomainRotate: b"fff",1,0;
    SeedOffset: b"i",1,0;
    Remap: b"ffff",1,0;
    ConvertRGBA8: b"ff",1,0;
    Add: b"",1,1;
    Subtract: b"",0,2;
    Multiply: b"",1,1;
    Divide: b"",0,2;
    Min: b"",1,1;
    Max: b"",1,1;
    MinSmooth: b"",1,2;
    MaxSmooth: b"",1,2;
    Fade: b"",2,1;
    Terrace: b"ff",1,0;
    PowFloat: b"",0,2;
    PowInt: b"i",1,0;
    DomainAxisScale: b"ffff",1,0;
    AddDimension: b"",1,1;
    RemoveDimension: b"i",1,0;
    GeneratorCache: b"",1,0;
    OpenSimplex2S: b"",0,0;
}

type DecodeResult<T> = Result<T, &'static str>;

impl Tree {
    // At most 256 records, each with a header, up to 32 bytes of
    // variables and up to five 5-byte constant or reference inputs.
    pub const MAX_ENCODED_LEN: usize = 24 * 1024;

    pub fn decode(text: &str) -> DecodeResult<Self> {
        if text.is_empty() || text.len() > Self::MAX_ENCODED_LEN || !text.len().is_multiple_of(4) {
            return Err("invalid encoded tree length");
        }
        let mut bytes = Vec::with_capacity(text.len() / 4 * 3);
        let mut acc = 0u32;
        let mut bits = 0;
        let mut padding = 0;
        for c in text.bytes() {
            let digit = match c {
                b'A'..=b'Z' => c - b'A',
                b'a'..=b'z' => c - b'a' + 26,
                b'0'..=b'9' => c - b'0' + 52,
                b'+' => 62,
                b'/' => 63,
                b'=' if padding < 2 => {
                    padding += 1;
                    continue;
                }
                _ => return Err("invalid base64 digit"),
            };
            if padding != 0 {
                return Err("invalid base64 padding");
            }
            acc = (acc << 6) | u32::from(digit);
            bits += 6;
            if bits >= 8 {
                bits -= 8;
                bytes.push((acc >> bits) as u8);
            }
        }
        if acc & ((1 << bits) - 1) != 0 {
            return Err("noncanonical base64 padding");
        }
        Self::from_bytes(&bytes)
    }

    fn from_bytes(bytes: &[u8]) -> DecodeResult<Self> {
        let mut reader = Reader {
            bytes,
            nodes: Vec::new(),
        };
        reader.node(1)?;
        if !reader.bytes.is_empty() {
            return Err("trailing bytes in encoded tree");
        }
        Ok(Self {
            nodes: reader.nodes,
        })
    }

    pub(super) fn sample<const N: usize>(&self, seed: i32, p: [f32; N]) -> f32 {
        let mut eval = Evaluator {
            nodes: &self.nodes,
            cache: [None; 3],
        };
        eval.eval(self.nodes.len() - 1, seed, p)
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    nodes: Vec<Node>,
}

impl Reader<'_> {
    fn read<const N: usize>(&mut self) -> DecodeResult<[u8; N]> {
        let (chunk, rest) = self
            .bytes
            .split_first_chunk::<N>()
            .ok_or("truncated encoded tree")?;
        self.bytes = rest;
        Ok(*chunk)
    }

    fn node(&mut self, depth: usize) -> DecodeResult<usize> {
        if depth > MAX_DEPTH {
            return Err("encoded tree is too deep");
        }
        let id = u16::from_le_bytes(self.read()?);
        if id == u16::MAX {
            let index = usize::from(u16::from_le_bytes(self.read()?));
            if index >= self.nodes.len() {
                return Err("invalid node reference");
            }
            return Ok(index);
        }
        let &(kind, vars, required, hybrids) = METADATA
            .get(usize::from(id))
            .ok_or("unknown generator ID")?;
        let mut node = Node {
            kind,
            vars: [0; 8],
            inputs: [Input::Constant(0.0); 5],
            depth: 1,
            work: 1,
        };
        for (i, &ty) in vars.iter().enumerate() {
            node.vars[i] = u32::from_le_bytes(self.read()?);
            if ty == b'f' && !node.f(i).is_finite() {
                return Err("nonfinite node variable");
            }
        }
        for i in 0..required + hybrids {
            node.inputs[i] = if i < required {
                Input::Node(self.node(depth + 1)?)
            } else {
                match self.read::<1>()?[0] {
                    0 => {
                        let value = f32::from_le_bytes(self.read()?);
                        if !value.is_finite() {
                            return Err("nonfinite hybrid constant");
                        }
                        Input::Constant(value)
                    }
                    1 => Input::Node(self.node(depth + 1)?),
                    _ => return Err("invalid hybrid type"),
                }
            };
        }
        node.validate(&self.nodes)?;
        let index = self.nodes.len();
        if index >= MAX_NODES {
            return Err("too many nodes in encoded tree");
        }
        self.nodes.push(node);
        Ok(index)
    }
}

impl Node {
    fn i(&self, index: usize) -> i32 {
        self.vars[index] as i32
    }
    fn f(&self, index: usize) -> f32 {
        f32::from_bits(self.vars[index])
    }

    fn validate(&mut self, nodes: &[Node]) -> DecodeResult<()> {
        use Kind::*;
        match self.kind {
            CellularDistance | CellularValue | CellularLookup | DistanceToPoint
                if self.i(0) > 4 || self.i(0) < 0 =>
            {
                return Err("invalid distance function")
            }
            CellularDistance if !(0..=4).contains(&self.i(3)) => {
                return Err("invalid cellular return type")
            }
            RemoveDimension if !(0..=3).contains(&self.i(0)) => return Err("invalid dimension"),
            FractalFBm
            | FractalPingPong
            | FractalRidged
            | DomainWarpFractalProgressive
            | DomainWarpFractalIndependent
                if !(1..=32).contains(&self.i(0)) =>
            {
                return Err("invalid octave count")
            }
            // Upstream bounds only the exponent's lower end; the work
            // estimate below bounds its upper one.
            PowInt if self.i(0) < 2 => return Err("invalid integer exponent"),
            // Upstream divides by this width and returns infinities.
            Remap | ConvertRGBA8 if self.f(0) == self.f(1) => return Err("empty input range"),
            _ => {}
        }
        let mut repetitions = 1;
        match self.kind {
            FractalFBm | FractalPingPong | FractalRidged => repetitions = self.i(0) as usize,
            DomainWarpFractalProgressive | DomainWarpFractalIndependent => {
                if !matches!(self.inputs[0],Input::Node(n) if nodes[n].kind == DomainWarpGradient) {
                    return Err("expected a domain warp source");
                }
                self.work += self.i(0) as usize * 16;
            }
            DomainWarpGradient => self.work += 16,
            CellularValue | CellularDistance | CellularLookup => self.work += 81,
            PowInt => self.work += self.i(0) as usize,
            _ => {}
        }
        for (i, &input) in self.inputs.iter().enumerate() {
            if let Input::Node(index) = input {
                let child = &nodes[index];
                self.depth = self.depth.max(child.depth + 1);
                self.work += child.work * if i == 0 { repetitions } else { 1 };
            }
        }
        if self.depth > MAX_DEPTH || self.work > MAX_WORK {
            return Err("encoded tree exceeds the evaluation limit");
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
struct CacheEntry {
    seed: i32,
    source: usize,
    point: [f32; 4],
    value: f32,
}

// No shared mutable state across terrain workers. GeneratorCache uses one
// slot per dimensionality and compares the source, seed and coordinates.
struct Evaluator<'a> {
    nodes: &'a [Node],
    cache: [Option<CacheEntry>; 3],
}

impl Evaluator<'_> {
    fn input<const N: usize>(&mut self, input: Input, seed: i32, p: [f32; N]) -> f32 {
        match input {
            Input::Constant(v) => v,
            Input::Node(n) => self.eval(n, seed, p),
        }
    }

    fn eval<const N: usize>(&mut self, id: usize, seed: i32, mut p: [f32; N]) -> f32 {
        use Kind::*;
        let node = &self.nodes[id];
        let f = |i| node.f(i);
        let int = |i| node.i(i);
        let src = node.inputs[0];
        let mut get = |i: usize| self.input(node.inputs[i], seed, p);
        match node.kind {
            Constant => f(0),
            White => {
                let h = scalar::hash(
                    seed,
                    p.map(|x| {
                        let v = x.to_bits() as i32;
                        v ^ (v >> 16)
                    }),
                );
                h.wrapping_mul(h).wrapping_mul(scalar::HASH_MULTIPLIER) as f32 / i32::MAX as f32
            }
            Checkerboard => {
                let scale = scalar::reciprocal(f(0));
                let bits = p
                    .iter()
                    .fold(0, |v, x| v ^ ((x * scale).round_ties_even() as i32));
                if bits & 1 == 0 {
                    1.0
                } else {
                    -1.0
                }
            }
            SineWave => {
                let scale = scalar::reciprocal(f(0));
                #[allow(clippy::approx_constant)]
                p.iter()
                    .rev()
                    .map(|x| scalar::cos(1.570796 - x * scale))
                    .product()
            }
            PositionOutput => (0..N).rev().map(|i| (p[i] + f(4 + i)) * f(i)).sum(),
            DistanceToPoint => scalar::distance::<N>(int(0), from_fn(|i| p[i] - f(1 + i))),
            Value => Source::Value.single(seed, p, 1.0),
            Perlin => Source::Perlin.single(seed, p, 1.0),
            Simplex => Source::Simplex.single(seed, p, 1.0),
            OpenSimplex2 => Source::OpenSimplex2.single(seed, p, 1.0),
            OpenSimplex2S => kernels::open_simplex_s(seed, p),
            CellularValue => Source::CellularValue {
                distance: int(0),
                index: int(1).clamp(0, 3) as u8,
            }
            .single(seed, p, get(0)),
            CellularDistance => Source::Cellular {
                distance: int(0),
                return_type: int(3),
                indices: [int(1), int(2)].map(|x| x.clamp(0, 3) as u8),
            }
            .single(seed, p, get(0)),
            CellularLookup => {
                let mut closest = f32::INFINITY;
                let mut point = p;
                scalar::visit_cells(seed, p, get(1), int(0), |dist, _, delta| {
                    if dist < closest {
                        closest = dist;
                        point = from_fn(|i| (delta[i] + p[i]) * f(1));
                    }
                });
                self.input(src, seed.wrapping_add(1), point)
            }
            FractalFBm | FractalPingPong | FractalRidged => self.fractal(node, seed, p),
            DomainWarpGradient => {
                let amplitude = get(1);
                kernels::warp(seed, p.map(|x| x * f(0)), amplitude, &mut p);
                self.input(src, seed, p)
            }
            DomainWarpFractalProgressive | DomainWarpFractalIndependent => {
                self.warp_fractal(node, seed, p)
            }
            DomainScale => self.input(src, seed, p.map(|x| x * f(0))),
            DomainOffset => {
                let offset: [f32; N] = from_fn(|i| p[i] + get(i + 1));
                self.input(src, seed, offset)
            }
            DomainRotate => {
                if N == 4 {
                    return get(0);
                }
                let (s, c) = f(0).sin_cos();
                let (sp, cp) = f(1).sin_cos();
                let (sr, cr) = f(2).sin_cos();
                let (x, y) = (p[0], p[1]);
                if N == 2 && sp == 0.0 && sr == 0.0 {
                    self.input(src, seed, [x * c - y * s, x * s + y * c])
                } else {
                    let z = if N == 3 { p[2] } else { 0.0 };
                    self.input(
                        src,
                        seed,
                        [
                            x * (c * cp)
                                + (y * (c * sp * sr - s * cr) + z * (c * sp * cr + s * sr)),
                            x * (s * cp)
                                + (y * (s * sp * sr + c * cr) + z * (s * sp * cr - c * sr)),
                            x * (-sp) + (y * (cp * sr) + z * (cp * cr)),
                        ],
                    )
                }
            }
            SeedOffset => self.input(src, seed.wrapping_add(int(0)), p),
            Remap => super::Remap {
                in_min: f(0),
                in_max: f(1),
                out_min: f(2),
                out_max: f(3),
            }
            .apply(get(0)),
            ConvertRGBA8 => {
                let gray = (get(0).min(f(1)).max(f(0)) - f(0)) * (255.0 / (f(1) - f(0)));
                let byte = gray.round_ties_even() as u32;
                f32::from_bits(0xff000000 | byte | (byte << 8) | (byte << 16))
            }
            Add => get(0) + get(1),
            Subtract => get(0) - get(1),
            Multiply => get(0) * get(1),
            Divide => get(0) / get(1),
            Min => get(0).min(get(1)),
            Max => get(0).max(get(1)),
            MinSmooth | MaxSmooth => {
                let sign = if node.kind == MinSmooth { 1.0 } else { -1.0 };
                let a = sign * get(0);
                let b = sign * get(1);
                let smooth = get(2).abs().max(f32::MIN_POSITIVE);
                let h = (smooth - (a - b).abs()).max(0.0) * scalar::reciprocal(smooth);
                sign * (a.min(b) - (1.0 / 6.0) * (h * h * h * smooth))
            }
            Fade => {
                let fade = get(2).abs();
                get(0) * (1.0 - fade) + get(1) * fade
            }
            Terrace => super::Terrace {
                multiplier: f(0),
                smoothness: f(1),
            }
            .apply(get(0)),
            PowFloat => kernels::pow(get(0), get(1)),
            PowInt => {
                let value = get(0);
                (2..int(0)).fold(value * value, |product, _| product * value)
            }
            DomainAxisScale => self.input(src, seed, from_fn::<_, N, _>(|i| p[i] * f(i))),
            AddDimension => match N {
                2 => {
                    let t = get(1);
                    self.input(src, seed, [p[0], p[1], t])
                }
                3 => {
                    let t = get(1);
                    self.input(src, seed, [p[0], p[1], p[2], t])
                }
                _ => get(0),
            },
            RemoveDimension => {
                let axis = int(0) as usize;
                if N == 2 || axis >= N {
                    return get(0);
                }
                let keep = |i| p[if i < axis { i } else { i + 1 }];
                if N == 3 {
                    self.input(src, seed, from_fn::<_, 2, _>(keep))
                } else {
                    self.input(src, seed, from_fn::<_, 3, _>(keep))
                }
            }
            GeneratorCache => {
                let Input::Node(source) = src else {
                    unreachable!("required generator")
                };
                if let Some(cached) = self.cache[N - 2] {
                    if cached.source == source && cached.seed == seed && cached.point[..N] == p {
                        return cached.value;
                    }
                }
                let value = self.eval(source, seed, p);
                let mut point = [0.0; 4];
                point[..N].copy_from_slice(&p);
                self.cache[N - 2] = Some(CacheEntry {
                    seed,
                    source,
                    point,
                    value,
                });
                value
            }
        }
    }

    fn fractal<const N: usize>(&mut self, node: &Node, seed: i32, mut p: [f32; N]) -> f32 {
        let gain = self.input(node.inputs[1], seed, p);
        let weight = self.input(node.inputs[2], seed, p);
        let strength = self.input(node.inputs[3], seed, p);
        let mut amplitude = node.bounding();
        let mut sum = 0.0;
        for i in 0..node.i(0) {
            let noise = self.input(node.inputs[0], seed.wrapping_add(i), p);
            let (value, target) = match node.kind {
                Kind::FractalRidged => (1.0 - 2.0 * noise.abs(), 1.0 - noise.abs()),
                _ => {
                    let value = if node.kind == Kind::FractalPingPong {
                        let t = (noise + 1.0) * strength;
                        let t = t - (t * 0.5).round_ties_even() * 2.0;
                        if t < 1.0 {
                            t
                        } else {
                            2.0 - t
                        }
                    } else {
                        noise
                    };
                    (value, (value + 1.0) * 0.5)
                }
            };
            sum += value * amplitude;
            amplitude *= 1.0 + weight * (target - 1.0);
            amplitude *= gain;
            p = p.map(|x| x * node.f(1));
        }
        sum
    }

    fn warp_fractal<const N: usize>(&mut self, node: &Node, seed: i32, p: [f32; N]) -> f32 {
        let Input::Node(index) = node.inputs[0] else {
            unreachable!("validated domain warp")
        };
        let warp = &self.nodes[index];
        let mut amp = node.bounding() * self.input(warp.inputs[1], seed, p);
        let weight = self.input(node.inputs[2], seed, p);
        let gain = self.input(node.inputs[1], seed, p);
        let mut freq = warp.f(0);
        let mut out = p;
        for i in 0..node.i(0) {
            let pos = if node.kind == Kind::DomainWarpFractalProgressive {
                out
            } else {
                p
            };
            let strength =
                kernels::warp(seed.wrapping_add(i), pos.map(|x| x * freq), amp, &mut out);
            freq *= node.f(1);
            amp *= 1.0 + weight * ((1.0 - strength) - 1.0);
            amp *= gain;
        }
        self.input(warp.inputs[0], seed, out)
    }
}

impl Node {
    fn bounding(&self) -> f32 {
        // Fractal::SetGain(generator) stores a constant gain of one for
        // purposes of calculating the initial amplitude.
        let gain = match self.inputs[1] {
            Input::Constant(gain) => gain,
            Input::Node(_) => 1.0,
        };
        crate::generators::noise_range::fractal_bounding(gain, self.i(0))
    }
}
