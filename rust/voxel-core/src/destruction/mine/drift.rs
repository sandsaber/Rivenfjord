//! Break a voxel frame into rigid runs. Contact and drag drive every pose.
use super::{cell, flood, Cuts, Mine, LENGTH, ROOFS, STEP, WIDTH};
use crate::destruction::support::{CutError, SupportState};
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pair: Option<Passages>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Passages {
    /// Each set bit identifies one member of a component spanning this gap.
    pub masks: [u32; 2],
    pub second_ticks: u32,
}

fn spanning(links: &[u32], mut left: u32, right: u32) -> u32 {
    let mut result = 0;
    while left != 0 {
        let mut component = 1 << left.trailing_zeros();
        loop {
            let old = component;
            for (i, link) in links.iter().enumerate() {
                if component & (1 << i) != 0 {
                    component |= link;
                }
            }
            if component == old {
                break;
            }
        }
        left &= !component;
        if component & right != 0 {
            result |= component;
        }
    }
    result
}

fn frame([x, y, z]: [usize; 3]) -> bool {
    (22..24).contains(&z)
        && (4..12).contains(&x)
        && (y == 4 || (matches!(x, 4 | 11) && (1..4).contains(&y)))
}

impl Mine {
    /// Carve two posts and a double lintel from the first sluice.
    pub fn timber_gallery(wide: bool) -> Option<Self> {
        Self::gallery(if wide { 3 } else { 6 }, if wide { 13 } else { 10 }, false)
    }
    /// Narrow sluice followed by the two bearings under the first roof.
    pub fn twin_gallery() -> Option<Self> {
        Self::gallery(7, 11, true)
    }
    fn gallery(lo: usize, hi: usize, pair: bool) -> Option<Self> {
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

        m.dig([lo, 1, 31], [hi, 9, 33])?;
        m.drift = Some(Drift {
            pair: pair.then(Passages::default),
            ..Drift::default()
        });
        Some(m)
    }
    pub fn drift(&self) -> Option<&Drift> {
        self.drift.as_ref()
    }

    fn frame_row(&self, z: usize) -> Option<SupportState<'static>> {
        static ROW: std::sync::LazyLock<Option<super::SupportLayout>> =
            std::sync::LazyLock::new(|| super::SupportLayout::grid([8, 4, 1]).ok());
        let mut present = 0u64;
        for x in 4..12 {
            for y in 1..=4 {
                if frame([x, y, z]) && self.cell(x, y, z) != 0 {
                    present |= 1 << ((y - 1) * 8 + x - 4);
                }
            }
        }
        let state = ROW.as_ref()?.state(0x81, u32::MAX as u64 ^ present).ok()?;
        // Detached runs must already have left the voxel pages at restore.
        (state.revision().attached() == present).then_some(state)
    }

    /// The two independent rows of the installed frame, rear then front.
    pub fn frame_revision(&self) -> Option<u64> {
        self.drift.as_ref()?;
        let rear = self.frame_row(22)?.revision().attached();
        let front = self.frame_row(23)?.revision().attached();
        Some(rear | (front << 32))
    }

    /// A delayed hit addresses the original voxel, never the next cell on
    /// the same ray. An old frame cannot authorize a different cut.
    pub fn cut_frame(
        &mut self,
        expected: u64,
        at: [usize; 3],
        precision: bool,
    ) -> Result<usize, CutError> {
        if !frame(at) || self.drift.is_none() {
            return Err(CutError::InvalidMembers);
        }
        if self.frame_revision() != Some(expected) {
            return Err(CutError::StaleRevision);
        }
        if self.cell(at[0], at[1], at[2]) == 0 {
            return Ok(0);
        }
        self.excavate(at, precision).ok_or(CutError::InvalidMembers)
    }

    // Resolve both rows before mutating either one. A stroke can cross
    // both layers and can directly remove part of a falling lintel.
    pub(super) fn frame_losses(&self, lo: [usize; 3], hi: [usize; 3]) -> Option<[u64; 2]> {
        let mut lost = [0; 2];
        for z in lo[2].max(22)..hi[2].min(24) {
            let mut row = self.frame_row(z)?;
            let mut hits = 0;
            for x in lo[0].max(4)..hi[0].min(12) {
                for y in lo[1].max(1)..hi[1].min(5) {
                    hits |= 1 << ((y - 1) * 8 + x - 4);
                }
            }
            lost[z - 22] = row.cut(row.revision(), hits).ok()?.released;
        }
        Some(lost)
    }

    pub(super) fn detach(&mut self, losses: [u64; 2]) -> Option<()> {
        let mut rows = Vec::new();
        for (layer, mut loose) in losses.into_iter().enumerate() {
            let z = 22 + layer;
            // Keep the original x-major body order for saved identities and contacts.
            for x in 4..12 {
                for y in 1..=4 {
                    let bit = (y - 1) * 8 + x - 4;
                    if loose & (1 << bit) == 0 {
                        continue;
                    }
                    let length = ((loose >> bit).trailing_ones() as usize).min(12 - x);
                    loose &= !(((1u64 << length) - 1) << bit);
                    rows.push(([x, y, z], x + length));
                }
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
        if self.beams.len() > MAX_PIECES
            || self.bridge_ticks > m.tick
            || m.frame_revision().is_none()
        {
            return false;
        }
        if let Some(pair) = &self.pair {
            if pair.second_ticks > m.tick
                || pair.masks.iter().any(|bits| bits >> self.beams.len() != 0)
                || (pair.masks[0] != 0) != (self.bridge_ticks != 0)
                || (pair.masks[1] != 0) != (pair.second_ticks != 0)
            {
                return false;
            }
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
        let (mut left, mut right) = ([0u32; 2], [0u32; 2]);
        for (i, &b) in self.beams.iter().enumerate() {
            for p in b.spheres() {
                nearby(p, cuts, roof, |_, _, x, z| {
                    let gap = match z {
                        31 | 32 => 0,
                        47 | 48 if self.pair.is_some() => 1,
                        _ => return,
                    };
                    if (3..13).contains(&x) && cell(cuts, x, 1, z) != 0 {
                        if x < 8 {
                            left[gap] |= 1 << i;
                        } else {
                            right[gap] |= 1 << i;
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
        let masks = std::array::from_fn::<_, 2, _>(|i| spanning(&links, left[i], right[i]));
        self.bridge_ticks = if masks[0] != 0 {
            self.bridge_ticks.saturating_add(1)
        } else {
            0
        };
        if let Some(pair) = &mut self.pair {
            pair.masks = masks;
            pair.second_ticks = if masks[1] != 0 {
                pair.second_ticks.saturating_add(1)
            } else {
                0
            };
        }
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

    fn route(m: &mut Mine, cut: usize) {
        let t = m.tick();
        if t == 165 {
            m.focus(40, false).unwrap();
        }
        let hit = match t {
            0 => Some([4, 2, 23]),
            1 => Some([11, 2, 23]),
            27 => Some([5, 2, 16]),
            37 => Some([8, 2, 16]),
            169 => Some([cut, 2, 32]),
            177 => Some([11, 2, 32]),
            _ => None,
        };
        if let Some(at) = hit {
            assert!(m.excavate(at, false).unwrap() > 0);
        }
        m.advance_free(t).unwrap();
    }

    #[test]
    fn same_beams_span_two_openings_and_reload_during_the_second() {
        let mut m = Mine::twin_gallery().unwrap();
        let mut other = Mine::twin_gallery().unwrap();
        let mut restart = None;
        let mut first_mask = 0;
        let mut second_mask = 0;
        for t in 1..=400 {
            route(&mut m, 5);
            route(&mut other, 4);
            let d = m.drift().unwrap();
            let p = d.pair.as_ref().unwrap();
            if t == 340 {
                let save = m.snapshot().unwrap();
                restart = Mine::restore(&save);
                assert!(restart.is_some());
            } else if let Some(copy) = &mut restart {
                route(copy, 5);
            }
            if let Some(copy) = &restart {
                assert_eq!(copy.snapshot().unwrap(), m.snapshot().unwrap());
                assert_eq!(copy.surface(), m.surface());
            }
            if t >= 2 {
                assert_eq!(d.beams.len(), 2);
            }
            if t == 150 {
                first_mask = p.masks[0];
                assert!(d.bridge_ticks >= 30);
            }
            if t == 250 {
                assert_eq!(p.masks, [0; 2]);
                assert!(d
                    .beams
                    .iter()
                    .all(|b| b.centre.z > 13.2 && b.centre.z < 18.8));
            }
            if t >= 340 {
                second_mask |= p.masks[1];
                assert!(p.second_ticks >= 20);
            }
            assert_eq!(
                other.drift().unwrap().pair.as_ref().unwrap().second_ticks,
                0
            );
            assert_eq!(m.water.iter().sum::<i64>(), 53_760_000);
        }
        assert_eq!((first_mask, second_mask), (3, 3));
    }

    #[test]
    fn measure_each_obstruction_without_changing_the_opening() {
        for (tick, row) in [(140, 33), (340, 49)] {
            let mut m = Mine::twin_gallery().unwrap();
            for _ in 0..tick {
                route(&mut m, 5);
            }
            let past = |m: &Mine| m.water[row * WIDTH..].iter().sum::<i64>();
            let base = past(&m);
            let mut clear = Mine::restore(&m.snapshot().unwrap()).unwrap();
            clear.drift = Some(Drift::default());
            for t in tick..tick + 25 {
                for world in [&mut m, &mut clear] {
                    world.advance_free(t).unwrap();
                }
            }
            println!(
                "row {row} over 25 steps held {} cleared {} ml",
                past(&m) - base,
                past(&clear) - base
            );
            assert!(past(&clear) > past(&m));
        }
    }

    #[test]
    #[ignore = "geometry sweep for the D10 report"]
    fn passage_sweep() {
        for (x, width) in [(7, 4), (5, 4), (6, 4), (6, 3), (7, 3), (6, 5), (5, 5)] {
            for (l, r) in [(5, 11), (4, 11), (4, 10), (5, 10)] {
                let l = if l >= x { x - 2 } else { l };
                let r = if r < x + width { x + width + 1 } else { r };
                let mut m = Mine::gallery(x, x + width, true).unwrap();
                let mut longest = [0; 2];
                let mut masks = [0; 2];
                for t in 0..510 {
                    if t == 177 {
                        m.excavate([r, 2, 32], false).unwrap();
                        m.advance_free(t).unwrap();
                    } else {
                        route(&mut m, l);
                    }
                    let d = m.drift().unwrap();
                    let p = d.pair.as_ref().unwrap();
                    for (i, n) in [d.bridge_ticks, p.second_ticks].into_iter().enumerate() {
                        if n > longest[i] {
                            longest[i] = n;
                            masks[i] = p.masks[i];
                        }
                    }
                }
                println!(
                    "sweep,{x},{width},{l},{r},{},{},{},{}",
                    longest[0], longest[1], masks[0], masks[1]
                );
            }
        }
    }
}
