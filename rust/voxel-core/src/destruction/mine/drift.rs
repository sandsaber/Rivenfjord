//! Break a voxel frame into rigid runs. Contact and drag drive every pose.
use super::{cell, flood, Cuts, Mine, LENGTH, ROOFS, STEP, WIDTH};
use crate::math::{
    vector3::math::{clamp, cross, dot, length, normalized},
    Vector3f as V,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const R: f32 = 0.195;
const DT: f32 = 1. / 30.;
const X: V = V::new(1., 0., 0.);
const Y: V = V::new(0., 1., 0.);

pub const MAX_PIECES: usize = 28;

#[derive(Serialize, Deserialize)]
#[serde(remote = "V")]
struct Vector {
    x: f32,
    y: f32,
    z: f32,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beam {
    source: [u8; 3],
    pub cells: u8,
    #[serde(with = "Vector")]
    pub centre: V,
    #[serde(with = "Vector")]
    pub axis: V,
    #[serde(with = "Vector")]
    pub up: V,
    #[serde(with = "Vector")]
    pub velocity: V,
    #[serde(with = "Vector")]
    pub spin: V,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drift {
    pub beams: Vec<Beam>,
    pub bridge_ticks: u32,
}

fn frame([x, y, z]: [usize; 3]) -> bool {
    (22..24).contains(&z)
        && (4..12).contains(&x)
        && (y == 4 || (matches!(x, 4 | 11) && (1..4).contains(&y)))
}

impl Mine {
    /// Carve two posts and a double lintel from the first sluice.
    pub fn timber_gallery(wide: bool) -> Option<Self> {
        let mut m = Self::default();
        m.focus(25, false)?;
        for z in 22..24 {
            for x in 3..13 {
                for y in 1..=8 {
                    if !frame([x, y, z]) {
                        m.dig([x, y, z], [x + 1, y + 1, z + 1])?;
                    }
                }
            }
        }
        let (lo, hi) = if wide { (3, 13) } else { (6, 10) };
        m.dig([lo, 1, 31], [hi, 9, 33])?;
        m.drift = Some(Drift::default());
        Some(m)
    }
    pub fn drift(&self) -> Option<&Drift> {
        self.drift.as_ref()
    }

    // Each row is an independent frame. A cut through the lintel can
    // leave two supported ends or release just the shorter broken end.
    pub(super) fn detach(&mut self) -> Option<()> {
        let mut rows = Vec::new();
        for z in 22..24 {
            let mut loose = BTreeSet::new();
            for x in 4..12 {
                for y in 1..=4 {
                    if frame([x, y, z]) && self.cell(x, y, z) != 0 {
                        loose.insert((x, y));
                    }
                }
            }
            let mut pending = vec![(4, 1), (11, 1)];
            while let Some((x, y)) = pending.pop() {
                if loose.remove(&(x, y)) {
                    pending.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
                }
            }
            while let Some((x, y)) = loose.pop_first() {
                let mut end = x + 1;
                while loose.remove(&(end, y)) {
                    end += 1;
                }
                rows.push(([x, y, z], end));
            }
        }
        // Every affected column belongs to the resident frame page.
        // Remove it once, without re-entering the brush or detachment.
        for ([x, y, z], end) in rows {
            for i in x..end {
                let (page, index) = super::address(i, y, z);
                self.cuts[page].insert(index);
                self.invalidate_page(super::CutColumn {
                    x: i as u8,
                    z: z as u8,
                    levels: 1 << y,
                });
            }
            self.drift.as_mut()?.beams.push(Beam {
                source: [x as u8, y as u8, z as u8],
                cells: (end - x) as u8,
                centre: V::new((x + end) as f32 * 0.5, y as f32 - 0.5, z as f32 + 0.5) * STEP,
                axis: X,
                up: Y,
                velocity: V::zero(),
                spin: V::zero(),
            });
        }
        self.dirty &= self.resident;
        Some(())
    }
}

impl Beam {
    pub fn len_m(self) -> f32 {
        self.cells as f32 * STEP
    }
    fn mass(self) -> f32 {
        self.cells as f32 * 32.
    }
    fn arm(self, i: usize) -> V {
        self.axis * ((i as f32 + 0.5 - self.cells as f32 * 0.5) * STEP)
    }
    fn sphere(self, i: usize) -> V {
        self.centre + self.axis * ((i as f32 + 1. - self.cells as f32) * 0.5 * STEP)
    }
    fn spheres(self) -> impl Iterator<Item = V> {
        (0..2 * self.cells as usize - 1).map(move |i| self.sphere(i))
    }
    fn inertia_inv(self, v: V) -> V {
        let axial = self.axis * dot(self.axis, v);
        (axial * (6. / (STEP * STEP)) + (v - axial) * (12. / (self.len_m().powi(2) + STEP * STEP)))
            / self.mass()
    }
    fn impulse(&mut self, r: V, j: V) {
        self.velocity += j / self.mass();
        self.spin += self.inertia_inv(cross(r, j));
    }
    fn point_speed(self, r: V) -> V {
        self.velocity + cross(self.spin, r)
    }
    fn inverse_mass(self, r: V, n: V) -> f32 {
        let k = cross(r, n);
        1. / self.mass() + dot(k, self.inertia_inv(k))
    }
    fn integrate(&mut self, dt: f32) {
        self.spin = clamp(self.spin, V::splat(-8.), V::splat(8.));
        self.velocity = clamp(self.velocity, V::splat(-8.), V::splat(8.));
        self.centre += self.velocity * dt;
        self.axis = normalized(self.axis + cross(self.spin, self.axis) * dt);
        self.up += cross(self.spin, self.up) * dt;
        self.up = normalized(self.up - self.axis * dot(self.axis, self.up));
    }
}

// One sequential normal impulse with Coulomb friction. A missing second
// body denotes a solid voxel. Corrections never pin the beam to a throat.
fn contact(a: &mut Beam, mut b: Option<&mut Beam>, p: V, n: V, depth: f32) {
    let r = p - a.centre;
    let s = b.as_ref().map_or(V::zero(), |b| p - b.centre);
    let rel = a.point_speed(r) - b.as_ref().map_or(V::zero(), |b| b.point_speed(s));
    let vn = dot(rel, n);
    let inv = |v| a.inverse_mass(r, v) + b.as_ref().map_or(0., |b| b.inverse_mass(s, v));
    let j = (12. * depth - vn).max(0.) / inv(n);
    let t = normalized(rel - n * vn);
    let impulse = n * j - t * (dot(rel, t) / inv(t)).clamp(0., 0.35 * j);
    let share = b.as_ref().map_or(1., |b| b.mass() / (a.mass() + b.mass()));
    a.centre += n * (0.6 * share * depth);
    a.impulse(r, impulse);
    if let Some(b) = b.take() {
        b.centre -= n * (0.6 * (1. - share) * depth);
        b.impulse(s, -impulse);
    }
}

fn nearby(p: V, cuts: &Cuts, roof: [f32; 2], mut visit: impl FnMut(V, f32, usize, usize)) {
    let range = |s: f32| ((s - 0.22) / STEP).floor() as i32..=((s + 0.22) / STEP).floor() as i32;
    for z in range(p.z) {
        for x in range(p.x) {
            for y in range(p.y) {
                if y < 0 {
                    continue;
                }
                let outside = !(0..WIDTH as i32).contains(&x) || !(0..LENGTH as i32).contains(&z);
                let (xx, zz) = (x as usize, z as usize);
                let span = ROOFS.iter().enumerate().any(|(i, &r)| {
                    (3..13).contains(&xx)
                        && (r - 2..r + 2).contains(&zz)
                        && (y + 1) as f32 * STEP > roof[i]
                        && (y as f32) * STEP < roof[i] + 2.
                });
                if !outside && !span && (y >= 15 || cell(cuts, xx, y as usize + 1, zz) == 0) {
                    continue;
                }
                let lo = V::new(x as f32, y as f32, z as f32) * STEP;
                let delta = p - clamp(p, lo, lo + V::splat(STEP));
                let dist = length(delta);
                if dist < 0.22 && dist > 0. {
                    visit(delta / dist, R - dist, xx, zz);
                }
            }
        }
    }
}

impl Drift {
    pub(super) fn valid(&self, m: &Mine) -> bool {
        if self.beams.len() > MAX_PIECES || self.bridge_ticks > m.tick {
            return false;
        }
        let mut seen = BTreeSet::new();
        self.beams.iter().all(|b| {
            let [x, y, z] = b.source.map(usize::from);
            (1..=8).contains(&b.cells)
                && (x..x + b.cells as usize)
                    .all(|i| frame([i, y, z]) && m.cell(i, y, z) == 0 && seen.insert((i, y, z)))
                && (length(b.axis) - 1.).abs() < 0.001
                && (length(b.up) - 1.).abs() < 0.001
                && dot(b.axis, b.up).abs() < 0.001
                && length(b.spin) < 40.
                && length(b.velocity) < 20.
                && (0.0..WIDTH as f32 * STEP).contains(&b.centre.x)
                && (0.0..LENGTH as f32 * STEP).contains(&b.centre.z)
                && (0.0..100.).contains(&b.centre.y)
        })
    }

    pub(super) fn step(
        &mut self,
        cuts: &Cuts,
        roof: [f32; 2],
        water: &[i64],
        field: &mut [f32],
    ) -> Option<()> {
        // Rebuild coverage from current positions. The roof crests are applied afterwards.
        for f in field.chunks_exact_mut(4) {
            f[1] = 0.;
        }
        if self.beams.is_empty() {
            return Some(());
        }
        let mut samples = Vec::new();
        for &b in &self.beams {
            for i in 0..b.cells as usize {
                let r = b.arm(i);
                let p = b.centre + r;
                let v = b.point_speed(r);
                samples.extend([p.x, p.y, p.z, v.x, v.y, v.z, STEP, STEP * STEP, STEP, 32.]);
            }
        }
        let forces = flood::couple_debris(WIDTH, STEP, water, field, &samples, DT)?;
        let mut forces = forces.chunks_exact(3);
        for b in &mut self.beams {
            b.velocity.y -= 9.81 * DT;
            for i in 0..b.cells as usize {
                let f = forces.next()?;
                b.impulse(b.arm(i), V::new(f[0], f[1], f[2]) * DT);
            }
            b.spin *= 0.985;
        }
        for _ in 0..4 {
            for b in &mut self.beams {
                b.integrate(DT / 4.);
            }
            for i in 0..self.beams.len() {
                let (prev, tail) = self.beams.split_at_mut(i);
                let a = &mut tail[0];
                // Treat the continuous floor as one plane to avoid spurious
                // lateral impulses on internal edges of adjacent voxels.
                for _ in 0..4 {
                    for sign in [-1., 1.] {
                        let p = a.centre + a.axis * ((a.len_m() - STEP) * 0.5 * sign);
                        if p.y < R {
                            contact(a, None, p - Y * R, Y, R - p.y);
                        }
                    }
                }
                for i in 0..2 * a.cells as usize - 1 {
                    let p = a.sphere(i);
                    nearby(p, cuts, roof, |n, d, _, _| {
                        if d > 0. {
                            contact(a, None, p - n * R, n, d)
                        }
                    });
                }
                for b in prev {
                    for i in 0..2 * a.cells as usize - 1 {
                        for j in 0..2 * b.cells as usize - 1 {
                            let (p, q) = (a.sphere(i), b.sphere(j));
                            let d = length(p - q);
                            if d > 0. && d < 2. * R {
                                contact(a, Some(b), (p + q) * 0.5, (p - q) / d, 2. * R - d);
                            }
                        }
                    }
                }
            }
        }

        // A bridge is a connected chain of contacts to both shoulders.
        // This measurement never feeds back into the dynamics.
        let mut links = [0u32; MAX_PIECES];
        let (mut left, mut right) = (0u32, 0u32);
        for (i, &b) in self.beams.iter().enumerate() {
            for p in b.spheres() {
                nearby(p, cuts, roof, |_, _, x, z| {
                    if (31..=32).contains(&z) && (3..13).contains(&x) && cell(cuts, x, 1, z) != 0 {
                        if x < 8 {
                            left |= 1 << i;
                        } else {
                            right |= 1 << i;
                        }
                    }
                });
                for (j, other) in self.beams[..i].iter().enumerate() {
                    if other.spheres().any(|q| length(p - q) < 0.42) {
                        links[i] |= 1 << j;
                        links[j] |= 1 << i;
                    }
                }
            }
            for j in 0..b.cells as usize {
                let p = b.centre + b.arm(j);
                if p.x < 0. || p.z < 0. || p.x >= WIDTH as f32 * STEP || p.z >= LENGTH as f32 * STEP
                {
                    continue;
                }
                let k = (p.z / STEP) as usize * WIDTH + (p.x / STEP) as usize;
                let depth = water[k] as f32 / 160000.;
                let wet = (depth - p.y + R).clamp(0., 2. * R);
                field[4 * k + 1] = (field[4 * k + 1] + wet).min(depth);
            }
        }
        let mut reached = left;
        loop {
            let old = reached;
            for (i, link) in links.iter().enumerate() {
                if reached & (1 << i) != 0 {
                    reached |= link;
                }
            }
            if old == reached {
                break;
            }
        }
        self.bridge_ticks = if reached & right != 0 {
            self.bridge_ticks.saturating_add(1)
        } else {
            0
        };
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn removing_only_the_wood_restores_flow_under_the_same_head() {
        let mut m = Mine::timber_gallery(false).unwrap();
        for t in 0..150 {
            match t {
                0 => {
                    m.excavate([4, 2, 23], false).unwrap();
                }
                1 => {
                    m.excavate([11, 2, 23], false).unwrap();
                }
                27 => {
                    m.excavate([5, 2, 16], false).unwrap();
                }
                37 => {
                    m.excavate([8, 2, 16], false).unwrap();
                }
                _ => {}
            }
            m.advance_free(t).unwrap();
        }
        let parts = m.snapshot().unwrap();
        let mut clear = Mine::restore(&parts).unwrap();
        let mut jam = Mine::restore(&parts).unwrap();
        clear.drift = Some(Drift::default());
        let past = |m: &Mine| m.water_ml()[33 * WIDTH..].iter().sum::<i64>();
        let base = past(&jam);
        for t in 150..180 {
            jam.advance_free(t).unwrap();
            clear.advance_free(t).unwrap();
            assert_eq!(
                jam.water_ml().iter().sum::<i64>(),
                clear.water_ml().iter().sum::<i64>()
            );
            assert!(jam.drift().unwrap().bridge_ticks > 30);
            if matches!(t, 164 | 179) {
                println!(
                    "tick {} retained {} cleared {} ml",
                    t + 1,
                    past(&jam) - base,
                    past(&clear) - base
                );
                assert!(past(&clear) > past(&jam));
            }
        }
    }
    #[test]
    fn restore_rejects_duplicate_sources_and_invalid_orientation() {
        let mut m = Mine::timber_gallery(false).unwrap();
        for x in [4, 11] {
            m.excavate([x, 2, 23], false).unwrap();
        }
        let mut snapshot = m.freeze();
        let d = snapshot.header.drift.as_mut().unwrap();
        d.beams.push(d.beams[0]);
        assert!(Mine::restore(&snapshot.encode().unwrap()).is_none());
        m.drift.as_mut().unwrap().beams[0].axis = Y;
        assert!(Mine::restore(&m.snapshot().unwrap()).is_none());
    }
}
