//! Gravity bending of a single horizontal member clamped at its -X face.
//! Supports are rigid, frictionless props. The elastic modulus is uniform
//! and cancels in the compatibility equations. Lengths use local metres.
use super::support::{analyze_occupancy, SupportConfig};
use super::volume::{position, Volume};

const G: f64 = 9.81;
const MAX_CELLS: u64 = 262_144;
pub const MAX_LOADS: usize = 32;

#[derive(Debug)]
pub struct BeamStress {
    pub mass_kg: f64,
    pub root_n: f64,
    pub root_nm: f64,
    pub props_n: Vec<f64>,
    pub first_x: f64,
    pub pitch: f64,
    pub ratios: Vec<f32>,
    pub peak: usize,
}

#[derive(Default, Clone, Copy)]
struct Slice {
    cells: u32,
    sum: f64,
    sum2: f64,
    bottom: f64,
    top: f64,
}

impl Slice {
    fn add(&mut self, y: f64) {
        if self.cells == 0 {
            self.bottom = y;
            self.top = y;
        }
        self.cells += 1;
        self.bottom = self.bottom.min(y);
        self.top = self.top.max(y);
        self.sum += y;
        self.sum2 += y * y;
    }

    fn properties(self, pitch: f64) -> (f64, f64) {
        let n = f64::from(self.cells);
        let y = self.sum / n;
        // Parallel-axis theorem, including each square cell's own inertia.
        let inertia = (self.sum2 - self.sum * y + n / 12.) * pitch.powi(4);
        let fibre = ((self.top - y).max(y - self.bottom) + 0.5) * pitch;
        (inertia, fibre)
    }
}

// Solve the two unilateral contacts by testing the four possible sets of
// active props. A lifted prop carries no force and cannot penetrate the beam.
fn reactions(f: [[f64; 2]; 2], b: [f64; 2], n: usize) -> Result<[f64; 2], &'static str> {
    let det = f[0][0] * f[1][1] - f[0][1].powi(2);
    for mask in 0..(1 << n) {
        let r = match mask {
            0 => [0., 0.],
            1 => [b[0] / f[0][0], 0.],
            2 => [0., b[1] / f[1][1]],
            _ if det > 0. => [
                (b[0] * f[1][1] - b[1] * f[0][1]) / det,
                (b[1] * f[0][0] - b[0] * f[0][1]) / det,
            ],
            _ => continue,
        };
        if (0..n).all(|i| {
            let gap = f[i][0] * r[0] + f[i][1] * r[1] - b[i];
            let tol = 1e-9 * b[i].abs().max(1.);
            r[i].is_finite()
                && r[i] >= 0.
                && if mask & (1 << i) == 0 {
                    gap >= -tol
                } else {
                    gap.abs() <= tol
                }
        }) {
            return Ok(r);
        }
    }
    Err("invalid beam reactions")
}

impl Volume {
    /// Evaluate a connected beam on demand after edits or support changes.
    /// Loads are (local X, kg). The clamp may resist tension and moment.
    /// Use the material's gameplay section capacity as the bending limit.
    pub fn beam_stress(
        &self,
        material: i32,
        props: &[f64],
        loads: &[(f64, f64)],
    ) -> Result<BeamStress, &'static str> {
        let profile = self
            .catalogue
            .material(material)
            .ok_or("invalid beam material")?;
        if self.fragment
            || self.has_paint()
            || !self.elements.is_empty()
            || self.size.volume_u64() > MAX_CELLS
            || self.solid_count() == 0
            || props.len() > 2
            || loads.len() > MAX_LOADS
        {
            return Err("expected a bounded homogeneous beam");
        }
        let mut sections = vec![Slice::default(); self.size.x as usize];
        let (islands, _) = analyze_occupancy(
            self.size,
            self.size.volume_u64() as usize,
            &[],
            SupportConfig {
                faces: 0,
                keep_largest: true,
                max_fragments: 0,
                ..Default::default()
            },
            || self.field.occupancy(),
        )
        .map_err(|_| "invalid beam shape")?;
        if islands.detached_islands != 0 {
            return Err("disconnected beam");
        }
        let mut clamp = self.size.x;
        for (i, &v) in self.field.iter().enumerate() {
            let p = position(i, self.size);
            if self.base.samples[i] < 0 {
                clamp = clamp.min(p.x);
            }
            if v < 0 {
                let section = &mut sections[p.x as usize];
                section.add(f64::from(p.y));
            }
        }
        let start = sections
            .iter()
            .position(|s| s.cells > 0)
            .ok_or("empty beam")?;
        let last = sections
            .iter()
            .rposition(|s| s.cells > 0)
            .ok_or("empty beam")?;
        let sections = &sections[start..=last];
        if sections.len() < 2 || start != clamp as usize {
            return Err("missing beam clamp");
        }
        let pitch = f64::from(self.base.pitch);
        let first = f64::from(self.origin().x) + start as f64 * pitch;
        let root = first - 0.5 * pitch;
        let tip = root + sections.len() as f64 * pitch;
        if props
            .iter()
            .any(|&x| !x.is_finite() || x < root + pitch || x > tip)
            || (props.len() == 2 && (props[0] - props[1]).abs() < pitch)
            || loads.iter().any(|&(x, kg)| {
                !(root..=tip).contains(&x) || !kg.is_finite() || !(0.0..=1e10).contains(&kg)
            })
        {
            return Err("invalid beam supports or loads");
        }

        // Sweep from the tip. Integrate moment times unit-load moment / I
        // at the midpoint of each slice. All slices have the same width.
        let mut flex = [[0.; 2]; 2];
        let mut free = [0.; 2];
        let mut force = 0.;
        let mut moment = 0.;
        let mut demand = vec![0.; sections.len()];
        for (i, s) in sections.iter().enumerate().rev() {
            let x = first + i as f64 * pitch;
            let weight = f64::from(s.cells) * pitch.powi(3) * f64::from(profile.density_kg_m3) * G;
            let applied = |x: f64| {
                loads
                    .iter()
                    .map(|&(at, kg)| kg * G * (at - x).max(0.))
                    .sum::<f64>()
            };
            let mid = moment + (0.5 * force + 0.125 * weight) * pitch + applied(x);
            let (inertia, _) = s.properties(pitch);
            for (j, &p) in props.iter().enumerate() {
                let arm = (p - x).max(0.);
                free[j] += mid * arm / inertia;
                for (k, &q) in props.iter().enumerate() {
                    flex[j][k] += arm * (q - x).max(0.) / inertia;
                }
            }
            moment += (force + 0.5 * weight) * pitch;
            force += weight;
            demand[i] = moment + applied(x - 0.5 * pitch);
        }
        let r = reactions(flex, free, props.len())?;
        let mass_kg = force / G + loads.iter().map(|&(_, kg)| kg).sum::<f64>();
        for (i, m) in demand.iter_mut().enumerate() {
            let x = root + i as f64 * pitch;
            for (j, &p) in props.iter().enumerate() {
                *m -= r[j] * (p - x).max(0.);
            }
        }
        let mut peak = 0;
        let mut ratios = Vec::with_capacity(sections.len());
        for (i, s) in sections.iter().enumerate() {
            let (inertia, fibre) = s.properties(pitch);
            // Test both faces of a notch, including the free end's zero moment.
            let m = demand[i]
                .abs()
                .max(demand.get(i + 1).copied().unwrap_or_default().abs());
            let ratio = (m * fibre / (inertia * f64::from(profile.capacity_pa))) as f32;
            if !ratio.is_finite() {
                return Err("beam stress overflow");
            }
            ratios.push(ratio);
            if ratio > ratios[peak] {
                peak = i;
            }
        }
        Ok(BeamStress {
            mass_kg,
            root_n: mass_kg * G - r[0] - r[1],
            root_nm: demand[0],
            props_n: r[..props.len()].to_vec(),
            first_x: first,
            pitch,
            ratios,
            peak,
        })
    }
}
