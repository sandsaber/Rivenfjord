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

/// Shares of a rigid plate on springs as stiff as each contact is wide. A
/// contact that would have to pull lets go, the one pulling most first. Seats
/// in one line, or on one point, have no plane: they answer along that line,
/// or by their area alone. The last contact is never let go.
fn plate(bed: &[Bearing], at: [f64; 2], fractions: &mut [f64]) {
    // A negative fraction marks a contact that let go.
    fractions.fill(0.);
    for _ in 0..bed.len() {
        let mut area = 0.;
        let mut center = [0.; 2];
        for (b, _) in bed.iter().zip(&*fractions).filter(|(_, &f)| f >= 0.) {
            let k = f64::from(b.area);
            area += k;
            center[0] += k * f64::from(b.point.x);
            center[1] += k * f64::from(b.point.z);
        }
        let center = center.map(|v| v / area);
        let arm = |b: &Bearing| {
            [
                f64::from(b.point.x) - center[0],
                f64::from(b.point.z) - center[1],
            ]
        };
        let (mut xx, mut xz, mut zz) = (0., 0., 0.);
        for (b, _) in bed.iter().zip(&*fractions).filter(|(_, &f)| f >= 0.) {
            let k = f64::from(b.area);
            let [x, z] = arm(b);
            xx += k * x * x;
            xz += k * x * z;
            zz += k * z * z;
        }
        let load = [at[0] - center[0], at[1] - center[1]];
        let trace = xx + zz;
        let det = xx * zz - xz * xz;
        let tilt = if trace <= area * 1e-12 {
            [0.; 2]
        } else if det <= trace * trace * 1e-9 {
            // One line: only the part of the moment along it has an answer.
            [
                (xx * load[0] + xz * load[1]) / (trace * trace),
                (xz * load[0] + zz * load[1]) / (trace * trace),
            ]
        } else {
            [
                (zz * load[0] - xz * load[1]) / det,
                (xx * load[1] - xz * load[0]) / det,
            ]
        };
        let mut pulling = None;
        let mut most = -1e-12;
        for (i, b) in bed.iter().enumerate() {
            if fractions[i] < 0. {
                continue;
            }
            let [x, z] = arm(b);
            let share = f64::from(b.area) * (1. / area + tilt[0] * x + tilt[1] * z);
            fractions[i] = share.max(0.);
            if share < most {
                most = share;
                pulling = Some(i);
            }
        }
        let Some(i) = pulling else { break };
        fractions[i] = -1.;
    }
    for f in fractions {
        *f = f.max(0.);
    }
}

/// Start with the answer of a rigid plate. Where it leaves a moment, move
/// weight towards the contact that most reduces it. Each update is a convex
/// combination and preserves the total force even outside the footprint.
/// Two distinct bearings give the lever rule.
fn shares(bed: &[Bearing], at: Vector3f, fractions: &mut Vec<f64>) {
    fractions.clear();
    fractions.resize(bed.len(), 1.);
    if bed.len() < 2 {
        return;
    }
    plate(bed, [f64::from(at.x), f64::from(at.z)], fractions);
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

/// A compression-only seat beneath one span. Area is in square metres.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub point: Vector3f,
    pub area: f32,
    pub capacity_pa: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpanResponse {
    /// Demands immediately before any seat fails.
    pub forces_n: [f64; 2],
    pub pressure_pa: [f64; 2],
    pub overloaded: [bool; 2],
    /// Signed longitudinal moment that the surviving point supports
    /// cannot carry. Positive tips towards seat 1. No seat means free fall.
    pub unbalanced_nm: f64,
}

/// Evaluate a simply supported span at the current load positions. Use the
/// same compression solve as the structure, isolated from neighbouring spans
/// sharing these piers. The host owns fracture, motion and subsequent edits.
/// This longitudinal model excludes torsion and horizontal arch thrust.
pub fn span_response(seats: [Seat; 2], loads: &[Load]) -> Result<SpanResponse, &'static str> {
    if loads.len() > MAX_SUPPORT_NODES
        || seats.iter().any(|b| {
            !finite(b.point)
                || !b.area.is_finite()
                || b.area <= 0.
                || !b.capacity_pa.is_finite()
                || b.capacity_pa <= 0.
        })
    {
        return Err("invalid span bearings");
    }
    let origin = seats[0].point;
    let offset = |p: Vector3f| {
        [
            f64::from(p.x) - f64::from(origin.x),
            f64::from(p.z) - f64::from(origin.z),
        ]
    };
    let [dx, dz] = offset(seats[1].point);
    let length = dx.hypot(dz);
    if length <= 1e-6 {
        return Err("coincident span bearings");
    }
    let mut total = Resultant::default();
    let mut moment = 0.;
    for &load in loads {
        if !finite(load.point) || !load.kg.is_finite() || load.kg < 0. {
            return Err("invalid span load");
        }
        let kg = f64::from(load.kg);
        total.add(kg, load.point);
        let [x, z] = offset(load.point);
        moment += kg * 9.81 * (x * dx + z * dz) / length;
    }
    if total.mass <= 0. || total.mass > f64::from(f32::MAX) {
        return Err("invalid span mass");
    }
    let bed = [0, 1].map(|i| Bearing {
        support: i,
        member: 2,
        point: seats[i].point,
        area: seats[i].area,
    });
    let mut fractions = Vec::with_capacity(2);
    shares(&bed, total.load(origin).point, &mut fractions);
    let weight = total.mass * 9.81;
    let forces_n = [0, 1].map(|i| fractions[i] * weight);
    let pressure_pa = [0, 1].map(|i| forces_n[i] / f64::from(seats[i].area));
    let overloaded = [0, 1].map(|i| pressure_pa[i] > f64::from(seats[i].capacity_pa));
    let unbalanced_nm = match overloaded {
        [false, false] => moment - moment.clamp(0., length * weight),
        [false, true] => moment,
        [true, false] => moment - length * weight,
        [true, true] => 0.,
    };
    Ok(SpanResponse {
        forces_n,
        pressure_pa,
        overloaded,
        unbalanced_nm,
    })
}

/// Resolve imposed loads in stable leaf-to-root order. The returned loads
/// exclude each member's own mass. Missing bearings transmit nothing.
/// Cycles have no topological solution and return an error before publication.
pub fn bearing_loads(bodies: &[Load], contacts: &[Bearing]) -> Result<Vec<Load>, &'static str> {
    bearing_loads_while(bodies, contacts, |_, _| true)
}

/// The same, asking `stands` for each body with a bearing whether it holds
/// under its whole load. One that does not falls and transmits nothing.
pub(super) fn bearing_loads_while(
    bodies: &[Load],
    contacts: &[Bearing],
    mut stands: impl FnMut(usize, Load) -> bool,
) -> Result<Vec<Load>, &'static str> {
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
        let load = applied.load(bodies[i].point);
        if stands(i, load) {
            shares(bed, load.point, &mut fractions);
        } else {
            fractions.clear();
            fractions.resize(bed.len(), 0.);
        }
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
