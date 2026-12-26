//! Exact page sums for a single-pitch volume. The frame maps principal
//! coordinates into model coordinates, including on an extracted crop.
use super::damage::REFERENCE_DENSITY;
use super::field::PAGE;
use super::volume::{position, Volume};
use crate::math::Vector3f;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MassFrame {
    pub mass_kg: f32,
    pub center: Vector3f,
    /// Rows of the central tensor in model axes (kg m²).
    pub tensor: [Vector3f; 3],
    /// Rows of the proper rotation whose columns are the principal axes.
    pub axes: [Vector3f; 3],
    pub principal: Vector3f,
    pub scanned_samples: usize,
    pub cached_bytes: usize,
}

#[derive(Clone, Debug)]
pub(super) struct Cache {
    substrate: i32,
    pages: Vec<Option<Sums>>,
}

impl Cache {
    pub(super) fn invalidate(&mut self, page: usize) {
        self.pages[page] = None;
    }
}

// MAX_SAMPLES * 100000 kg/m³ * MAX_AXIS² fits in u64. Use one grid
// origin for every page, even where a page starts inside a column.
#[derive(Clone, Copy, Default, Debug)]
struct Sums {
    weight: u64,
    first: [u64; 3],
    squares: [u64; 3],
    products: [u64; 3], // xy, yz, zx
}

impl Sums {
    fn add(&mut self, other: Self) {
        self.weight += other.weight;
        for i in 0..3 {
            self.first[i] += other.first[i];
            self.squares[i] += other.squares[i];
            self.products[i] += other.products[i];
        }
    }

    fn sample(&mut self, p: [u64; 3], w: u64) {
        self.weight += w;
        for i in 0..3 {
            let m = w * p[i];
            self.first[i] += m;
            self.squares[i] += m * p[i];
            self.products[i] += m * p[(i + 1) % 3];
        }
    }

    fn frame(self, pitch: f32, origin: Vector3f, density: f32) -> Option<MassFrame> {
        let w = self.weight as f64;
        let h = f64::from(pitch);
        let mass = w * h.powi(3) * f64::from(density) / f64::from(REFERENCE_DENSITY);
        if w == 0. || !mass.is_finite() || !(mass as f32).is_normal() || mass <= 0. {
            return None;
        }
        let mean = self.first.map(|x| x as f64 / w);
        let center = origin + vec3(mean) * pitch;
        let mut tensor = [[0.; 3]; 3];
        let scale = mass * h * h;
        let var: [f64; 3] = std::array::from_fn(|i| self.squares[i] as f64 / w - mean[i] * mean[i]);
        for i in 0..3 {
            let j = (i + 1) % 3;
            tensor[i][i] = scale * (var[j] + var[(i + 2) % 3] + 1. / 6.);
            let cross = scale * (mean[i] * mean[j] - self.products[i] as f64 / w);
            tensor[i][j] = cross;
            tensor[j][i] = cross;
        }
        let (values, axes) = principal(tensor);
        let principal = vec3(values);
        if (0..3).any(|i| !center[i].is_finite() || !principal[i].is_normal() || principal[i] <= 0.)
        {
            return None;
        }
        Some(MassFrame {
            mass_kg: mass as f32,
            center,
            tensor: tensor.map(vec3),
            axes: axes.map(vec3),
            principal,
            scanned_samples: 0,
            cached_bytes: 0,
        })
    }
}

fn vec3(v: [f64; 3]) -> Vector3f {
    Vector3f::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

// Symmetric Jacobi rotations. Avoid reordering nearly equal eigenvalues.
// Each turn also rotates the matching basis columns, preserving handedness.
fn principal(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut basis = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
    for _ in 0..24 {
        let (mut p, mut q) = (0, 1);
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > a[p][q].abs() {
                (p, q) = (i, j);
            }
        }
        let off = a[p][q];
        if off.abs() <= 1e-14 * a[p][p].max(a[q][q]) {
            break;
        }
        let tau = (a[q][q] - a[p][p]) / (2. * off);
        let t = tau.signum() / (tau.abs() + tau.hypot(1.));
        let c = 1. / t.hypot(1.);
        let s = t * c;
        let rotate = |row: &mut [f64; 3]| {
            (row[p], row[q]) = (c * row[p] - s * row[q], s * row[p] + c * row[q]);
        };
        for row in &mut basis {
            rotate(row);
        }
        let r = 3 - p - q;
        rotate(&mut a[r]);
        a[p][r] = a[r][p];
        a[q][r] = a[r][q];
        a[p][p] -= t * off;
        a[q][q] += t * off;
        a[p][q] = 0.;
        a[q][p] = 0.;
    }
    ([a[0][0], a[1][1], a[2][2]], basis)
}

impl Volume {
    /// Compare a direct pass with reuse of unchanged 2,048-sample pages.
    /// Only density ratios enter the cache. A new substrate needs fresh sums.
    pub fn mass_frame(&mut self, substrate: i32, density: f32, cached: bool) -> Option<MassFrame> {
        let stock = self.catalogue.material(substrate)?.density_kg_m3;
        let n = self.size.volume_u64() as usize;
        if self.solid_count() == 0 || !density.is_finite() || density <= 0. {
            return None;
        }
        if cached
            && self
                .field
                .moments
                .as_ref()
                .is_none_or(|m| m.substrate != substrate)
        {
            self.field.moments = Some(Arc::new(Cache {
                substrate,
                pages: vec![None; n.div_ceil(PAGE)],
            }));
        }
        let mut sum = Sums::default();
        let mut scanned = 0;
        for page in 0..n.div_ceil(PAGE) {
            if cached {
                if let Some(part) = self.field.moments.as_ref()?.pages[page] {
                    sum.add(part);
                    continue;
                }
            }
            let mut part = Sums::default();
            let start = page * PAGE;
            let end = (start + PAGE).min(n);
            scanned += end - start;
            for i in start..end {
                if self.field[i] >= 0 {
                    continue;
                }
                let id = self.field.paint(i);
                let rho = if id == 0 {
                    stock
                } else {
                    self.catalogue.material(id.into())?.density_kg_m3
                };
                let p = position(i, self.size);
                part.sample([p.x as u64, p.y as u64, p.z as u64], rho.into());
            }
            if cached {
                Arc::make_mut(self.field.moments.as_mut()?).pages[page] = Some(part);
            }
            sum.add(part);
        }
        let mut frame = sum.frame(
            self.base.pitch,
            self.origin(),
            density * self.base.mass_scale,
        )?;
        frame.scanned_samples = scanned;
        frame.cached_bytes = self
            .field
            .moments
            .as_ref()
            .map_or(0, |m| std::mem::size_of_val(m.pages.as_slice()));
        Some(frame)
    }
}
