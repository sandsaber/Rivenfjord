//! Upright structures under gravity. Downward loads use kg and world metres.
//! A bearing can carry compression only. The graph contains live contacts.
use super::support::{MAX_SUPPORT_LINKS, MAX_SUPPORT_NODES};
use crate::math::Vector3f;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Load {
    pub kg: f32,
    pub point: Vector3f,
}

#[derive(Clone, Copy, Debug)]
pub struct Bearing {
    pub support: usize,
    pub member: usize,
    pub point: Vector3f,
    pub area: f32,
}

fn finite(p: Vector3f) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}

#[derive(Clone, Copy, Default)]
struct Resultant {
    mass: f64,
    moment: [f64; 3],
}
impl Resultant {
    fn add(&mut self, kg: f64, point: Vector3f) {
        self.mass += kg;
        for axis in 0..3 {
            self.moment[axis] += kg * f64::from(point[axis]);
        }
    }

    fn load(&self, fallback: Vector3f) -> Load {
        let mut point = fallback;
        if self.mass > 0.0 {
            for axis in 0..3 {
                point[axis] = (self.moment[axis] / self.mass) as f32;
            }
        }
        Load {
            kg: self.mass as f32,
            point,
        }
    }
}

/// Start with uniform pressure. Move weight towards the contact that
/// most reduces the remaining horizontal moment. Each update is a convex
/// combination and preserves the total force even outside the footprint.
/// Two distinct bearings give the lever rule in one step.
fn shares(bed: &[Bearing], at: Vector3f, fractions: &mut Vec<f64>) {
    fractions.clear();
    let area: f64 = bed.iter().map(|b| f64::from(b.area)).sum();
    fractions.extend(bed.iter().map(|b| f64::from(b.area) / area));
    if bed.len() < 2 {
        return;
    }
    let offset = |b: &Bearing| {
        [
            f64::from(b.point.x) - f64::from(at.x),
            f64::from(b.point.z) - f64::from(at.z),
        ]
    };
    let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
    let mut r = [0.; 2];
    for (b, &f) in bed.iter().zip(fractions.iter()) {
        let p = offset(b);
        r[0] += p[0] * f;
        r[1] += p[1] * f;
    }
    for _ in 0..12 {
        if dot(r, r) < 1e-12 {
            break;
        }
        let mut best = 0;
        for i in 1..bed.len() {
            if dot(r, offset(&bed[i])) < dot(r, offset(&bed[best])) {
                best = i;
            }
        }
        let p = offset(&bed[best]);
        let d = [r[0] - p[0], r[1] - p[1]];
        let len = dot(d, d);
        if len <= 1e-16 {
            break;
        }
        let t = (dot(r, d) / len).clamp(0., 1.);
        if t < 1e-9 {
            break;
        }
        for f in fractions.iter_mut() {
            *f *= 1. - t;
        }
        fractions[best] += t;
        r[0] -= d[0] * t;
        r[1] -= d[1] * t;
    }
}

/// Resolve imposed loads in stable leaf-to-root order. The returned loads
/// exclude each member's own mass. Missing bearings transmit nothing.
/// Cycles have no topological solution and return an error before publication.
pub fn bearing_loads(bodies: &[Load], contacts: &[Bearing]) -> Result<Vec<Load>, &'static str> {
    let n = bodies.len();
    if n > MAX_SUPPORT_NODES
        || contacts.len() > MAX_SUPPORT_LINKS
        || bodies
            .iter()
            .any(|b| !finite(b.point) || !b.kg.is_finite() || b.kg < 0.)
    {
        return Err("invalid structural masses");
    }
    let mut beds = vec![Vec::new(); n];
    let mut pending = vec![0usize; n];
    for &c in contacts {
        if c.support >= n
            || c.member >= n
            || c.member == c.support
            || !finite(c.point)
            || !c.area.is_finite()
            || c.area <= 0.
        {
            return Err("invalid bearing");
        }
        if bodies[c.support].kg > 0. && bodies[c.member].kg > 0. {
            beds[c.member].push(c);
            pending[c.support] += 1;
        }
    }
    let mut queue: VecDeque<_> = (0..n).filter(|&i| pending[i] == 0).collect();
    let mut result = vec![Resultant::default(); n];
    let mut fractions = Vec::new();
    let mut visited = 0;
    while let Some(i) = queue.pop_front() {
        visited += 1;
        let mut applied = result[i];
        applied.add(f64::from(bodies[i].kg), bodies[i].point);
        if applied.mass > f64::from(f32::MAX) {
            return Err("structural mass overflow");
        }
        let bed = &mut beds[i];
        if bed.is_empty() {
            continue;
        }
        bed.sort_unstable_by(|a, b| {
            a.support
                .cmp(&b.support)
                .then(a.point.x.total_cmp(&b.point.x))
                .then(a.point.z.total_cmp(&b.point.z))
                .then(a.point.y.total_cmp(&b.point.y))
                .then(a.area.total_cmp(&b.area))
        });
        shares(bed, applied.load(bodies[i].point).point, &mut fractions);
        for (c, &share) in bed.iter().zip(&fractions) {
            result[c.support].add(share * applied.mass, c.point);
            pending[c.support] -= 1;
            if pending[c.support] == 0 {
                queue.push_back(c.support);
            }
        }
    }
    if visited != n {
        return Err("cyclic structural graph");
    }
    Ok(result
        .iter()
        .zip(bodies)
        .map(|(r, b)| r.load(b.point))
        .collect())
}
