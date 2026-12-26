//! Which parts of a cut piece still balance on what they rest on. The
//! support graph answers for a contact at all, this answers for its place.
use super::damage::REFERENCE_DENSITY;
use super::stress::{bearing_loads_while, Bearing, Load};
use super::support::{analyze_occupancy_impl, SupportConfig, MAX_FRAGMENTS};
use super::volume::{index, position, Blueprint, Volume};
use crate::math::{Box3i, Vector3f, Vector3i};

/// Solid samples joined through faces.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub samples: usize,
    /// At a reference density of one kg/m³, as `Volume::relative_mass`.
    pub mass: f32,
    /// Mass centre in model-local metres.
    pub center: Vector3f,
    /// The boxes it reaches, by their place in the query.
    pub touches: Vec<usize>,
    /// One of its samples. A box of this cell holds the part and no other.
    pub cell: Vector3i,
    /// The intact field held it apart from its main body already. An ornament
    /// is one: it belongs to the wall it is on and has no balance of its own.
    pub detail: bool,
}

impl Blueprint {
    /// Samples of the largest part of the intact field, in order.
    fn main_body(&self) -> Result<Vec<u32>, &'static str> {
        let config = SupportConfig {
            faces: 0,
            max_fragments: MAX_FRAGMENTS,
            ..SupportConfig::default()
        };
        let len = self.samples.len();
        let (report, _) = analyze_occupancy_impl(self.size, len, &[], config, false, None, || {
            self.samples.iter().map(|&s| u8::from(s < 0)).collect()
        })
        .map_err(|_| "invalid support parameters")?;
        let largest = report
            .fragments
            .into_iter()
            .max_by_key(|part| part.indices.len());
        let mut main = largest.map(|part| part.indices).unwrap_or_default();
        main.sort_unstable();
        Ok(main)
    }
}

impl Volume {
    /// The connected parts of the field, each with its weight and those of
    /// `boxes` it reaches. Past `MAX_FRAGMENTS` the smallest count as one.
    pub fn parts(&self, substrate: i32, boxes: &[Box3i]) -> Result<Vec<Part>, &'static str> {
        let stock = self
            .catalogue
            .material(substrate)
            .ok_or("unknown material")?
            .density_kg_m3;
        let config = SupportConfig {
            faces: 0,
            max_fragments: MAX_FRAGMENTS,
            ..SupportConfig::default()
        };
        let len = self.size.volume_u64() as usize;
        let (report, _) = analyze_occupancy_impl(self.size, len, &[], config, false, None, || {
            self.field.occupancy()
        })
        .map_err(|_| "invalid support parameters")?;
        let cell_m3 = f64::from(self.base.pitch).powi(3) * f64::from(self.base.mass_scale);
        let mut owner = vec![u16::MAX; len];
        let mut parts = Vec::with_capacity(report.fragments.len());
        for (n, fragment) in report.fragments.iter().enumerate() {
            let mut weight = 0u64;
            let mut sums = [0u64; 3];
            for &i in &fragment.indices {
                let i = i as usize;
                owner[i] = n as u16;
                let density = match self.field.paint(i) {
                    0 => stock,
                    id => {
                        self.catalogue
                            .material(id.into())
                            .ok_or("unknown material")?
                            .density_kg_m3
                    }
                };
                let p = position(i, self.size);
                weight += u64::from(density);
                for axis in 0..3 {
                    sums[axis] += u64::from(density) * p[axis] as u64;
                }
            }
            let [x, y, z] = sums.map(|s| (s as f64 / weight as f64) as f32);
            parts.push(Part {
                samples: fragment.indices.len(),
                mass: (weight as f64 * cell_m3 / f64::from(REFERENCE_DENSITY)) as f32,
                center: self.origin() + Vector3f::new(x, y, z) * self.base.pitch,
                touches: Vec::new(),
                cell: position(fragment.indices[0] as usize, self.size),
                detail: false,
            });
        }
        if parts.len() > 1 {
            let main = self.base.main_body()?;
            for part in &mut parts {
                let i = index(part.cell, self.size);
                part.detail = self.base.samples[i] < 0 && main.binary_search(&(i as u32)).is_err();
            }
        }
        for (n, area) in boxes.iter().enumerate() {
            let area = area.clipped_to_size(self.size);
            let end = area.position + area.size;
            for z in area.position.z..end.z {
                for x in area.position.x..end.x {
                    for y in area.position.y..end.y {
                        let part = owner[index(Vector3i::new(x, y, z), self.size)];
                        if let Some(part) = parts.get_mut(usize::from(part)) {
                            if part.touches.last() != Some(&n) {
                                part.touches.push(n);
                            }
                        }
                    }
                }
            }
        }
        Ok(parts)
    }
}

/// The corners of a seat, seen from above.
pub type Seat = (Vector3f, Vector3f);

fn cross(o: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = d[0] * d[0] + d[1] * d[1];
    let t = if len > 0. {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / len).clamp(0., 1.)
    } else {
        0.
    };
    (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
}

/// How far `at` lies outside the area the seats span together, seen from
/// above, in metres. Zero inside it, none without a seat.
pub fn overhang(at: Vector3f, seats: &[Seat]) -> Option<f32> {
    let mut points: Vec<[f64; 2]> = seats
        .iter()
        .flat_map(|(lo, hi)| [[lo.x, lo.z], [lo.x, hi.z], [hi.x, lo.z], [hi.x, hi.z]])
        .map(|p| p.map(f64::from))
        .collect();
    points.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    points.dedup();
    let first = *points.first()?;
    // The lower side forwards, then the upper side back.
    let mut hull: Vec<[f64; 2]> = Vec::with_capacity(points.len() + 1);
    for upper in [false, true] {
        let base = hull.len();
        for &p in &points {
            while hull.len() >= base + 2
                && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
        if !upper {
            points.reverse();
        }
    }
    let p = [f64::from(at.x), f64::from(at.z)];
    if hull.is_empty() {
        return Some(to_segment(p, first, first) as f32);
    }
    let edges = || (0..hull.len()).map(|i| (hull[i], hull[(i + 1) % hull.len()]));
    if hull.len() > 2 && edges().all(|(a, b)| cross(a, b, p) >= 0.) {
        return Some(0.);
    }
    edges()
        .map(|(a, b)| to_segment(p, a, b))
        .min_by(f64::total_cmp)
        .map(|d| d as f32)
}

/// For each body how far its weight, with all it carries, lies outside its
/// seats. `seats` holds the corners of each contact. A body without a seat
/// has none to lie outside of. One further out than its limit falls, and no
/// longer weighs on what is under it.
pub fn overhangs(
    bodies: &[Load],
    contacts: &[Bearing],
    seats: &[Seat],
    limits: &[f32],
) -> Result<Vec<Option<f32>>, &'static str> {
    if seats.len() != contacts.len() || limits.len() != bodies.len() {
        return Err("invalid seats");
    }
    let mut beds = vec![Vec::new(); bodies.len()];
    for (contact, &seat) in contacts.iter().zip(seats) {
        // The solve below rejects a contact without its bodies.
        if bodies.get(contact.support).is_some_and(|body| body.kg > 0.) {
            if let Some(bed) = beds.get_mut(contact.member) {
                bed.push(seat);
            }
        }
    }
    let mut result = vec![None; bodies.len()];
    bearing_loads_while(bodies, contacts, |i, load| {
        result[i] = overhang(load.point, &beds[i]);
        result[i].is_none_or(|out| out <= limits[i])
    })?;
    Ok(result)
}
