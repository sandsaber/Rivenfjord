//! Measure local interfaces between structural solids. The common lattice
//! covers only an authored link's broad phase, not either object's full grid.
//! Each dual-grid face joins a solid on one side to a solid on the other.
//! Signed-distance crossings reject air gaps between the two occupied samples.
use super::{source::SourceMesh, volume::Volume};
use crate::math::{vector3::math as v, Vector3f, Vector3i};
use std::collections::BTreeMap;

const MAX_SAMPLES: usize = 1 << 20;

/// Rigid transform from baked model metres to world metres. Scale belongs
/// to the mesh bake; both distance fields use metres in this frame.
#[derive(Clone, Copy)]
pub struct ContactPose {
    pub origin: Vector3f,
    pub axes: [Vector3f; 3],
}

impl ContactPose {
    fn valid(self) -> bool {
        finite(self.origin)
            && self
                .axes
                .iter()
                .all(|&a| finite(a) && (v::length_squared(a) - 1.0).abs() < 0.001)
            && v::dot(self.axes[0], self.axes[1]).abs() < 0.001
            && v::dot(self.axes[0], self.axes[2]).abs() < 0.001
            && v::dot(self.axes[1], self.axes[2]).abs() < 0.001
    }

    fn local(self, world: Vector3f) -> Vector3f {
        let d = world - self.origin;
        let [x, y, z] = self.axes.map(|a| v::dot(a, d));
        Vector3f::new(x, y, z)
    }
}

/// Cold objects answer against their original triangle solid. Edited objects
/// answer against the same solid moved by what the edits changed, and with
/// construction material overrides. Fragments answer against their field.
#[derive(Clone, Copy)]
pub enum ContactGeometry<'a> {
    Source(&'a SourceMesh),
    Voxels(&'a Volume),
}

#[derive(Clone, Copy)]
pub struct ContactSolid<'a> {
    pub geometry: ContactGeometry<'a>,
    pub pose: ContactPose,
    pub substrate: u8,
}

#[derive(Clone, Copy)]
struct Sample {
    distance: f32,
    material: u8,
}

impl ContactSolid<'_> {
    fn valid_material(&self) -> bool {
        match self.geometry {
            ContactGeometry::Source(_) => super::catalogue::Catalogue::coast()
                .is_ok_and(|table| table.key(self.substrate).is_some()),
            ContactGeometry::Voxels(v) => v.catalogue().key(self.substrate).is_some(),
        }
    }

    fn sample(self, world: Vector3f) -> Sample {
        let point = self.pose.local(world);
        match self.geometry {
            ContactGeometry::Source(source) => Sample {
                distance: source.signed_distance(point),
                material: self.substrate,
            },
            ContactGeometry::Voxels(volume) => sample_edited(volume, point, self.substrate),
        }
    }
}

fn finite(p: Vector3f) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}

/// Trilinear SDF reconstruction, keeping the substrate of the closest
/// contributing negative corner (paint on positive samples carries no load).
pub(super) fn material_at(volume: &Volume, point: Vector3f, substrate: u8) -> u8 {
    sample_volume(volume, point, substrate).material
}

/// The field of a thin piece lies beside its triangles by more than a joint
/// may be open, so measuring an edited piece by the field alone would break
/// contacts nobody cut. Take the triangles and add the difference the edits
/// made to the field: none where nothing changed.
fn sample_edited(volume: &Volume, point: Vector3f, substrate: u8) -> Sample {
    let now = sample_volume(volume, point, substrate);
    if volume.is_fragment() {
        return now;
    }
    let base = volume.blueprint();
    let p = (point - volume.origin()) / base.pitch();
    let corner = Vector3i::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    let mut before = 0.0;
    let mut solid = [false; 2];
    if (0..3).all(|axis| corner[axis] >= 0 && corner[axis] < volume.size()[axis] - 1) {
        let f = p - Vector3f::new(corner.x as f32, corner.y as f32, corner.z as f32);
        for n in 0..8 {
            let d = Vector3i::new(n & 1, n >> 1 & 1, n >> 2);
            let weight = (0..3)
                .map(|axis| if d[axis] == 1 { f[axis] } else { 1.0 - f[axis] })
                .product::<f32>();
            let i = super::volume::index(corner + d, volume.size());
            before += f32::from(base.samples[i]) * weight;
            solid[0] |= base.samples[i] < 0;
            solid[1] |= volume.field[i] < 0;
        }
        before *= base.pitch() / 256.0;
        // A cell the edits emptied holds nothing, whatever the triangles say.
        if solid == [true, false] {
            return now;
        }
    } else {
        before = now.distance;
    }
    let mut distance = base.source.signed_distance(point) + (now.distance - before);
    // An edit that moved the surface past this point decides its side.
    if before < 0.0 && now.distance >= 0.0 {
        distance = distance.max(now.distance);
    } else if before >= 0.0 && now.distance < 0.0 {
        distance = distance.min(now.distance);
    }
    Sample { distance, ..now }
}

fn sample_volume(volume: &Volume, point: Vector3f, substrate: u8) -> Sample {
    let pitch = volume.blueprint().pitch();
    let p = (point - volume.origin()) / pitch;
    if (0..3).any(|axis| p[axis] < 0.0 || p[axis] >= (volume.size()[axis] - 1) as f32) {
        return Sample {
            distance: pitch,
            material: substrate,
        };
    }
    let base = Vector3i::new(p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32);
    let fraction = p - Vector3f::new(base.x as f32, base.y as f32, base.z as f32);
    let mut distance = 0.0;
    let mut material = substrate;
    let mut highest = -1.0;
    for dx in 0..=1 {
        for dy in 0..=1 {
            for dz in 0..=1 {
                let weights = [dx, dy, dz].map(|i| i as f32);
                let weight = (1.0 - (fraction.x - weights[0]).abs())
                    * (1.0 - (fraction.y - weights[1]).abs())
                    * (1.0 - (fraction.z - weights[2]).abs());
                let at = base + Vector3i::new(dx, dy, dz);
                let index = super::volume::index(at, volume.size());
                let sdf = volume.field[index];
                distance += f32::from(sdf) * weight;
                if sdf < 0 && weight > highest {
                    highest = weight;
                    let paint = volume.field.paint(index);
                    material = if paint == 0 { substrate } else { paint };
                }
            }
        }
    }
    Sample {
        distance: distance * pitch / 256.0,
        material,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ContactPatch {
    pub centroid: Vector3f,
    /// Area-weighted world direction from the first solid to the second.
    pub normal: Vector3f,
    pub area: f32,
    /// The least box around the middles of its faces.
    pub lo: Vector3f,
    pub hi: Vector3f,
    pub materials: [u8; 2],
}

struct Lattice {
    origin: Vector3f,
    step: f32,
    size: [usize; 3],
    samples: Vec<[Sample; 2]>,
}

impl Lattice {
    fn index(&self, p: [usize; 3]) -> usize {
        (p[2] * self.size[0] + p[0]) * self.size[1] + p[1]
    }
    fn point(&self, p: [usize; 3]) -> Vector3f {
        self.origin + Vector3f::new(p[0] as f32, p[1] as f32, p[2] as f32) * self.step
    }
    fn could_touch(&self, solid: ContactSolid<'_>) -> bool {
        // A face needs a negative sample of each solid. Even the second-side
        // exact-zero exception in add_face requires a negative next node.
        // Check the whole lattice, including its halo and lookahead nodes.
        for z in 0..self.size[2] {
            for x in 0..self.size[0] {
                for y in 0..self.size[1] {
                    let distance = solid.sample(self.point([x, y, z])).distance;
                    if distance < 0.0 || !distance.is_finite() {
                        return true;
                    }
                }
            }
        }
        false
    }
    fn gradient(&self, p: [usize; 3], side: usize) -> Vector3f {
        let mut result = Vector3f::zero();
        for axis in 0..3 {
            let mut lo = p;
            let mut hi = p;
            lo[axis] = lo[axis].saturating_sub(1);
            hi[axis] = (hi[axis] + 1).min(self.size[axis] - 1);
            let d0 = self.samples[self.index(lo)][side].distance;
            let d1 = self.samples[self.index(hi)][side].distance;
            result[axis] = (d1 - d0) / (hi[axis] - lo[axis]) as f32;
        }
        result
    }
}

#[derive(Clone)]
struct Face {
    centroid: Vector3f,
    normal: Vector3f,
    area: f32,
    materials: [u8; 2],
}

/// Refine the interface on the original query, not just the two lattice
/// distances. Near a box edge or an edited SDF cell the nearest boundary
/// changes along the segment, and linear interpolation alone can invent a
/// clearance between two perfectly mating surfaces.
fn crossing(solid: ContactSolid<'_>, start: Vector3f, end: Vector3f, d0: f32, d1: f32) -> f32 {
    let t = d0 / (d0 - d1);
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let query = |t| solid.sample(start + (end - start) * t).distance;
    let at = query(t);
    if at.abs() <= (d0 - d1).abs() * 0.001 {
        return t;
    }
    let (mut lo, mut hi) = if (at < 0.0) == (d0 < 0.0) {
        (t, 1.0)
    } else {
        (0.0, t)
    };
    for _ in 0..10 {
        let t = (lo + hi) * 0.5;
        if (query(t) < 0.0) == (d0 < 0.0) {
            lo = t;
        } else {
            hi = t;
        }
    }
    (lo + hi) * 0.5
}

/// Contact faces cover one lattice square. Only neighbouring squares sharing
/// a complete edge and material pair are joined into a patch. Holes, corners
/// touching at one point, and disconnected patches remain independent.
fn add_face(
    lattice: &Lattice,
    low: [usize; 3],
    high: [usize; 3],
    axis: usize,
    tolerance: f32,
    solids: [ContactSolid<'_>; 2],
) -> Option<Face> {
    let a = lattice.samples[lattice.index(low)];
    let b = lattice.samples[lattice.index(high)];
    // Try the two directions of this shared cell face. Simultaneous exit and
    // entry use the midpoint of the two reconstructed interfaces.
    for (from, to, start, end, sign) in [(a, b, low, high, 1.0), (b, a, high, low, -1.0)] {
        // An exact lattice node on the interface belongs to the reverse
        // side only when the following cell really enters that solid. The
        // strict first-side test makes the shared face appear just once.
        let second_inside = to[1].distance < 0.0
            || (to[1].distance == 0.0 && {
                let mut next = end;
                if sign > 0.0 {
                    next[axis] += 1;
                } else if next[axis] > 0 {
                    next[axis] -= 1;
                } else {
                    continue;
                }
                next[axis] < lattice.size[axis]
                    && lattice.samples[lattice.index(next)][1].distance < 0.0
            });
        if from[0].distance >= 0.0 || !second_inside {
            continue;
        }
        let p0 = lattice.point(start);
        let p1 = lattice.point(end);
        let t_first = (to[0].distance >= 0.0)
            .then(|| crossing(solids[0], p0, p1, from[0].distance, to[0].distance));
        let t_second = (from[1].distance >= 0.0)
            .then(|| crossing(solids[1], p0, p1, from[1].distance, to[1].distance));
        let (t, first) = match (t_first, t_second) {
            (Some(x), Some(y)) if (y - x) * lattice.step <= tolerance => ((x + y) * 0.5, true),
            (Some(x), None) => (x, true),
            (None, Some(y)) => (y, false),
            _ => continue,
        };
        let side = usize::from(!first);
        let orient = if first { 1.0 } else { -1.0 };
        let g0 = lattice.gradient(start, side);
        let g1 = lattice.gradient(end, side);
        let gradient = (g0 * (1.0 - t) + g1 * t) * orient;
        let mut normal = v::normalized(gradient);
        if !finite(normal) || normal[axis] * sign <= 0.0 {
            normal = Vector3f::zero();
            normal[axis] = sign;
        }
        let centroid = lattice.point(start) * (1.0 - t) + lattice.point(end) * t;
        // A sloped interface contributes its projected area to the lattice
        // face. Applying the normal component converts summed projections to
        // surface area without counting a diagonal wall twice.
        return Some(Face {
            centroid,
            normal,
            area: lattice.step * lattice.step * normal[axis].abs(),
            materials: [from[0].material, to[1].material],
        });
    }
    None
}

fn root(parents: &mut [usize], mut i: usize) -> usize {
    while i != parents[i] {
        parents[i] = parents[parents[i]];
        i = parents[i];
    }
    i
}

fn join(parents: &mut [usize], a: usize, b: usize) {
    let a = root(parents, a);
    let b = root(parents, b);
    parents[a.max(b)] = a.min(b);
}

struct Moments {
    area: f32,
    center: Vector3f,
    normal: Vector3f,
    lo: Vector3f,
    hi: Vector3f,
}

impl Default for Moments {
    fn default() -> Self {
        Self {
            area: 0.0,
            center: Vector3f::zero(),
            normal: Vector3f::zero(),
            lo: Vector3f::splat(f32::INFINITY),
            hi: Vector3f::splat(f32::NEG_INFINITY),
        }
    }
}

/// Measure surviving patches in world metres. `lo` and `hi` enclose the
/// candidate joint; a one-step halo permits distances on either side to
/// be reconstructed even when the candidate region is a thin plane.
pub fn contact_patches(
    first: ContactSolid<'_>,
    second: ContactSolid<'_>,
    lo: Vector3f,
    hi: Vector3f,
    pitch: f32,
) -> Result<Vec<ContactPatch>, &'static str> {
    if !first.pose.valid()
        || !second.pose.valid()
        || !finite(lo)
        || !finite(hi)
        || !pitch.is_finite()
        || !(0.001..=100.0).contains(&pitch)
        || !first.valid_material()
        || !second.valid_material()
        || (0..3).any(|axis| hi[axis] < lo[axis])
    {
        return Err("invalid contact sampling frame");
    }
    let extent = (hi - lo) / pitch;
    if (0..3).any(|axis| extent[axis] > MAX_SAMPLES as f32) {
        return Err("contact sample budget exceeded");
    }
    let size = [extent.x, extent.y, extent.z].map(|d| d.ceil() as usize + 3);
    let count = size[0]
        .checked_mul(size[1])
        .and_then(|n| n.checked_mul(size[2]));
    let Some(count) = count.filter(|&n| n <= MAX_SAMPLES) else {
        return Err("contact sample budget exceeded");
    };
    let lattice = Lattice {
        origin: lo - Vector3f::splat(pitch * 0.5),
        step: pitch,
        size,
        samples: Vec::new(),
    };
    // In a mixed pair, a cut that left no negative sample in the contact
    // region needs neither the queries of the cold source nor a lattice.
    let voxel_side = match (first.geometry, second.geometry) {
        (ContactGeometry::Voxels(_), ContactGeometry::Source(_)) => Some(first),
        (ContactGeometry::Source(_), ContactGeometry::Voxels(_)) => Some(second),
        _ => None,
    };
    if voxel_side.is_some_and(|solid| !lattice.could_touch(solid)) {
        return Ok(Vec::new());
    }
    Ok(measure_lattice(lattice, count, [first, second], lo, hi))
}

fn measure_lattice(
    mut lattice: Lattice,
    count: usize,
    solids: [ContactSolid<'_>; 2],
    lo: Vector3f,
    hi: Vector3f,
) -> Vec<ContactPatch> {
    let size = lattice.size;
    let pitch = lattice.step;
    lattice.samples = Vec::with_capacity(count);
    for z in 0..size[2] {
        for x in 0..size[0] {
            for y in 0..size[1] {
                let point = lattice.point([x, y, z]);
                lattice
                    .samples
                    .push(solids.map(|solid| solid.sample(point)));
            }
        }
    }
    let mut faces = Vec::new();
    let mut parents = Vec::new();
    let mut edges = BTreeMap::new();
    // Only absorb quantization/roundoff error. An empty gap wider than this
    // is a broken joint, even when both sides occupy the broad phase.
    let tolerance = pitch * 0.015;
    for z in 0..size[2] {
        for x in 0..size[0] {
            for y in 0..size[1] {
                let low = [x, y, z];
                for axis in 0..3 {
                    let mut high = low;
                    high[axis] += 1;
                    if high[axis] == size[axis] {
                        continue;
                    }
                    let Some(face) = add_face(&lattice, low, high, axis, tolerance, solids) else {
                        continue;
                    };
                    if (0..3).any(|i| {
                        face.centroid[i] < lo[i] - tolerance || face.centroid[i] > hi[i] + tolerance
                    }) {
                        continue;
                    }
                    let idx = faces.len();
                    parents.push(idx);
                    let u = (axis + 1) % 3;
                    let v = (axis + 2) % 3;
                    // Four grid edges bounding the shared square. Include
                    // the physical materials so changes of either side keep
                    // distinct stress inputs at a continuous joint.
                    for (along, across) in [(u, v), (v, u)] {
                        let corner = high;
                        let mut opposite = corner;
                        opposite[across] += 1;
                        for at in [corner, opposite] {
                            let key = (at, along, face.materials);
                            if let Some(&prior) = edges.get(&key) {
                                join(&mut parents, idx, prior);
                            } else {
                                edges.insert(key, idx);
                            }
                        }
                    }
                    faces.push(face);
                }
            }
        }
    }
    let mut moments: BTreeMap<usize, Moments> = BTreeMap::new();
    for (i, face) in faces.iter().enumerate() {
        let total = moments.entry(root(&mut parents, i)).or_default();
        total.area += face.area;
        total.center += face.centroid * face.area;
        total.normal += face.normal * face.area;
        for axis in 0..3 {
            total.lo[axis] = total.lo[axis].min(face.centroid[axis]);
            total.hi[axis] = total.hi[axis].max(face.centroid[axis]);
        }
    }
    moments
        .into_iter()
        .map(|(i, m)| ContactPatch {
            centroid: m.center / m.area,
            normal: if v::length_squared(m.normal) > 1e-12 {
                v::normalized(m.normal)
            } else {
                faces[i].normal
            },
            area: m.area,
            lo: m.lo,
            hi: m.hi,
            materials: faces[i].materials,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destruction::volume::{Blueprint, Brush, Mode, Operation};
    use std::sync::Arc;

    mod fixture {
        use crate as voxel_core;
        include!("../../tests/destruction/fixture.rs");
    }

    #[test]
    fn mixed_contact_preflight_matches_exhaustive_lattice_for_rotated_cuts() {
        use fixture::{cube, Y};
        let pitch = 0.125;
        let source = Arc::new(SourceMesh::new(cube(Vector3f::splat(1.0))).unwrap());
        let base = Arc::new(Blueprint::prepare(source, pitch, 3, false, 1).unwrap());
        let intact = base.instance(Mode::Smooth);
        let mut cut = intact.clone();
        cut.edit(Y, Brush::Box(Vector3f::new(1.5, 0.8, 1.5)), Operation::Cut)
            .unwrap();
        let mut strip = intact.clone();
        strip
            .edit(Y, Brush::Box(Vector3f::new(0.2, 0.5, 1.5)), Operation::Cut)
            .unwrap();
        assert!(cut.solid_count() > 0);

        let mut seed = 41_u32;
        let mut random = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32
        };
        let abs = |p: Vector3f| Vector3f::new(p.x.abs(), p.y.abs(), p.z.abs());
        let mut skipped = 0;
        let mut surviving = 0;
        for i in 0..32 {
            let [a, b, c] = std::array::from_fn(|_| (random() * std::f32::consts::TAU).sin_cos());
            let x = Vector3f::new(a.1 * b.1, a.0 * b.1, -b.0);
            let up = Vector3f::new(-a.0, a.1, 0.0);
            let forward = Vector3f::new(a.1 * b.0, a.0 * b.0, b.1);
            let y = up * c.1 + forward * c.0;
            let z = forward * c.1 - up * c.0;
            let center = Vector3f::new(random(), random(), random()) * 8.0;
            let extent = (abs(x) + abs(z)) * 0.4 + abs(y) * 0.015;
            let lo = center - extent;
            let hi = center + extent;
            let step = [0.0625, pitch, 0.25][i % 3];
            let d = (hi - lo) / step;
            let size = [d.x, d.y, d.z].map(|n| n.ceil() as usize + 3);
            let lattice = || Lattice {
                origin: lo - Vector3f::splat(step * 0.5),
                step,
                size,
                samples: Vec::new(),
            };
            let pose = |origin| ContactPose {
                origin,
                axes: [x, y, z],
            };
            for field in [&intact, &cut, &strip] {
                let voxel = ContactSolid {
                    geometry: ContactGeometry::Voxels(field),
                    pose: pose(center - y),
                    substrate: 1,
                };
                let cold = ContactSolid {
                    geometry: ContactGeometry::Source(base.source()),
                    pose: pose(center + y),
                    substrate: 2,
                };
                skipped += usize::from(!lattice().could_touch(voxel));
                for [first, second] in [[voxel, cold], [cold, voxel]] {
                    let exhaustive =
                        measure_lattice(lattice(), size.iter().product(), [first, second], lo, hi);
                    surviving += usize::from(!exhaustive.is_empty());
                    assert_eq!(
                        contact_patches(first, second, lo, hi, step).unwrap(),
                        exhaustive,
                        "case {i} at pitch {step}"
                    );
                }
            }
        }
        assert!(
            skipped > 0 && surviving > 0,
            "skipped {skipped}, surviving {surviving}"
        );
    }
}
