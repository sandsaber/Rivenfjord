//! Compound box colliders for editable rigid bodies. Box limits affect only
//! contact resolution. Mass properties always use the full occupied field.
use super::damage::MaterialMass;
use super::field::Field;
use super::support::{analyze_occupancy, SupportConfig};
use super::volume::{index, position, Volume, MAX_AXIS};
use crate::math::{
    conv::vec3i_to_vec3f as float, vector3::math as v, Box3i, Vector3d, Vector3f, Vector3i,
};

#[derive(Default, Debug)]
pub struct MassBoxes {
    /// Local bounding corners in metres.
    pub boxes: Vec<(Vector3f, Vector3f)>,
    pub center: Vector3f,
    /// Diagonal of the inertia tensor about the mass center for unit mass,
    /// in object axes. Multiply by the body mass before handing it to Godot.
    pub inertia: Vector3f,
}

/// CPU-side collision envelope and mass information for body publication.
#[derive(Debug)]
pub struct BodyShape {
    pub props: MassBoxes,
    pub impact_hull: Vec<Vector3f>,
    pub source_hull: Vec<Vector3f>,
    pub mass: Option<MaterialMass>,
}

impl MassBoxes {
    /// Retract exposed faces without opening seams at compound joints.
    /// Scaling a concave compound about its centre can push its inner faces
    /// into a neighbouring support. A convex hull can safely use that scale.
    /// Neither contact approximation changes the mass or centre of inertia.
    pub fn inset_contacts(&mut self, hull: &mut [Vector3f], skin: f32) {
        let Some(&(mut lo, mut hi)) = self.boxes.first() else {
            return;
        };
        if !skin.is_finite() || skin <= 0.0 {
            return;
        }
        if hull.is_empty() {
            self.inset_exposed_faces(skin);
            return;
        }
        for &(min, max) in &self.boxes {
            lo = v::min(lo, min);
            hi = v::max(hi, max);
        }
        let center = (lo + hi) * 0.5;
        let size = hi - lo;
        let scale = v::max(
            Vector3f::splat(1.0) - Vector3f::splat(2.0 * skin) / size,
            Vector3f::splat(0.65),
        );
        let inset = |p: Vector3f| center + (p - center) * scale;
        for (min, max) in &mut self.boxes {
            *min = inset(*min);
            *max = inset(*max);
        }
        for p in hull {
            *p = inset(*p);
        }
    }

    fn inset_exposed_faces(&mut self, skin: f32) {
        let shared = shared_faces(&self.boxes);
        self.inset_faces(skin, &shared);
    }

    fn inset_faces(&mut self, skin: f32, shared: &[u8]) {
        for ((lo, hi), &shared) in self.boxes.iter_mut().zip(shared) {
            for axis in 0..3 {
                // Keep at least 65% of a thin section.
                let amount = skin.min((hi[axis] - lo[axis]) * 0.175);
                if shared & (1 << (2 * axis)) == 0 {
                    lo[axis] += amount;
                }
                if shared & (2 << (2 * axis)) == 0 {
                    hi[axis] -= amount;
                }
            }
        }
    }
}

/// Every face-to-face joint, including a partial one, in original box
/// coordinates. Lower and upper are the boxes on the two sides of the plane.
fn for_each_joint(boxes: &[(Vector3f, Vector3f)], mut visit: impl FnMut(usize, usize, usize)) {
    for (i, &(lo, hi)) in boxes.iter().enumerate() {
        for (j, &(a, b)) in boxes[..i].iter().enumerate() {
            let overlap = v::min(hi, b) - v::max(lo, a);
            for axis in 0..3 {
                if overlap[(axis + 1) % 3] <= 0.0 || overlap[(axis + 2) % 3] <= 0.0 {
                    continue;
                }
                if lo[axis] == b[axis] {
                    visit(j, i, axis);
                }
                if hi[axis] == a[axis] {
                    visit(i, j, axis);
                }
            }
        }
    }
}

fn shared_faces(boxes: &[(Vector3f, Vector3f)]) -> Vec<u8> {
    let mut shared = vec![0u8; boxes.len()];
    for_each_joint(boxes, |lower, upper, axis| {
        shared[lower] |= 2 << (2 * axis);
        shared[upper] |= 1 << (2 * axis);
    });
    shared
}

/// The largest permitted lower bound and smallest permitted upper bound
/// of each box. Protect every original shared plane and a positive, central
/// part of every shared face's remaining overlap after the ordinary skin.
fn clipping_limits(
    original: &[(Vector3f, Vector3f)],
    inset: &[(Vector3f, Vector3f)],
    shared: &[u8],
    pitch: f32,
) -> Vec<(Vector3f, Vector3f)> {
    let half = pitch * 0.5;
    let mut limits: Vec<_> = original
        .iter()
        .zip(inset)
        .zip(shared)
        .map(|((&(a, b), &(lo, hi)), &mask)| {
            let mut lower = v::max(a + Vector3f::splat(half), lo);
            let mut upper = v::min(b - Vector3f::splat(half), hi);
            for axis in 0..3 {
                if mask & (1 << (2 * axis)) != 0 {
                    lower[axis] = lo[axis];
                }
                if mask & (2 << (2 * axis)) != 0 {
                    upper[axis] = hi[axis];
                }
            }
            (lower, upper)
        })
        .collect();
    for_each_joint(original, |a, b, axis| {
        let lo = v::max(inset[a].0, inset[b].0);
        let hi = v::min(inset[a].1, inset[b].1);
        for tangent in [(axis + 1) % 3, (axis + 2) % 3] {
            let quarter = (hi[tangent] - lo[tangent]) * 0.25;
            if quarter <= 0.0 {
                // The ordinary skin already consumed this overlap. Do not
                // further trim either box along the contested direction.
                for i in [a, b] {
                    limits[i].0[tangent] = inset[i].0[tangent];
                    limits[i].1[tangent] = inset[i].1[tangent];
                }
                continue;
            }
            for i in [a, b] {
                limits[i].0[tangent] = limits[i].0[tangent].min(lo[tangent] + quarter);
                limits[i].1[tangent] = limits[i].1[tangent].max(hi[tangent] - quarter);
            }
        }
    });
    limits
}

fn plane_excess(lo: Vector3f, hi: Vector3f, normal: Vector3d, offset: f64) -> f64 {
    (0..3)
        .map(|axis| {
            normal[axis]
                * f64::from(if normal[axis] < 0.0 {
                    lo[axis]
                } else {
                    hi[axis]
                })
        })
        .sum::<f64>()
        - offset
}

/// Retract only an exposed outer face of a box whose supporting corner
/// protrudes beyond a certified source plane. Prefer the least volume lost
/// for the projected correction and stop at the half-cell and seam limits.
fn fit_box(
    bounds: &mut (Vector3f, Vector3f),
    limits: (Vector3f, Vector3f),
    minimum: Vector3f,
    planes: &[(Vector3d, f64)],
) {
    let (lo, hi) = bounds;
    for &(normal, offset) in planes {
        let mut excess = plane_excess(*lo, *hi, normal, offset);
        if excess <= 0.0 {
            continue;
        }
        let mut axes = [0, 1, 2];
        let score = |axis: usize| f64::from(hi[axis] - lo[axis]) * normal[axis].abs();
        axes.sort_by(|&a, &b| score(b).total_cmp(&score(a)).then(a.cmp(&b)));
        for axis in axes {
            let weight = normal[axis].abs();
            if excess <= 0.0 {
                break;
            }
            if weight <= f64::EPSILON {
                continue;
            }
            let thickness = (hi[axis] - lo[axis] - minimum[axis]).max(0.0);
            let available = if normal[axis] > 0.0 {
                hi[axis] - limits.1[axis]
            } else {
                limits.0[axis] - lo[axis]
            };
            let movement =
                (excess / weight).min(f64::from(available.max(0.0).min(thickness))) as f32;
            if normal[axis] > 0.0 {
                hi[axis] -= movement;
            } else {
                lo[axis] += movement;
            }
            excess = plane_excess(*lo, *hi, normal, offset);
        }
    }
}

impl Volume {
    /// Resolve the shape exactly as requested by the body installer. The
    /// output contains only Rust data and can be prepared on a worker.
    pub fn body_shape(
        &self,
        budget: usize,
        prefer_hull: bool,
        substrate: i32,
        density: f32,
        contact_skin: f32,
    ) -> BodyShape {
        let mut props = self.mass_boxes(budget);
        let mut impact_hull = Vec::new();
        let mut source_hull = Vec::new();
        if prefer_hull {
            impact_hull = self.impact_hull(&props);
        }
        let mass = if substrate != 0 {
            if !prefer_hull {
                source_hull = self.intact_convex_hull().unwrap_or_default();
                if source_hull.is_empty() {
                    self.fit_contact_boxes(&mut props, contact_skin);
                } else {
                    props.inset_contacts(&mut source_hull, contact_skin);
                }
            }
            self.body_mass(&props, substrate, density)
        } else {
            None
        };
        BodyShape {
            props,
            impact_hull,
            source_hull,
            mass,
        }
    }

    /// Original source points in model-local metres for an unchanged convex
    /// piece. A tight fragment can qualify if it still contains the entire
    /// original material and its unmodified surface halo.
    pub fn intact_convex_hull(&self) -> Option<Vec<Vector3f>> {
        let points = self.base.source.convex_points()?;
        // Full instances check the page changes; fragment equality scans the
        // cropped field. Bound that scan at the body publication boundary.
        const MAX_CROP_SAMPLES: u64 = 262_144;
        if (self.fragment && self.size.volume_u64() > MAX_CROP_SAMPLES) || !self.matches_source() {
            return None;
        }
        Some(points.to_vec())
    }

    /// Conservative contact envelope for a cut compound from a certified
    /// convex original. The usual exposed-face skin still applies to every
    /// volume. Only an unpainted, strictly subtractive or unchanged field
    /// may also use its original outer supporting planes to limit excess.
    pub fn fit_contact_boxes(&self, props: &mut MassBoxes, skin: f32) {
        if !skin.is_finite() || skin <= 0.0 {
            return;
        }
        let Some(planes) = self.base.source.convex_support_planes() else {
            props.inset_exposed_faces(skin);
            return;
        };
        if !self.subtractive_contact_subset() {
            props.inset_exposed_faces(skin);
            return;
        }
        let original = props.boxes.clone();
        let shared = shared_faces(&original);
        props.inset_faces(skin, &shared);
        let pitch = self.base.pitch;
        let limits = clipping_limits(&original, &props.boxes, &shared, pitch);
        for ((bounds, &(lo, hi)), limit) in props.boxes.iter_mut().zip(&original).zip(limits) {
            let minimum = v::min(hi - lo, Vector3f::splat(pitch)) * 0.5;
            fit_box(bounds, limit, minimum, &planes);
        }
    }

    /// A cropped fragment has an air baseline in its own field, so compare
    /// directly to the original grid in model coordinates. A construction
    /// brush may deepen older solid samples even without leaving any paint.
    /// Reject that as well as added negative samples. Bound the full scan at
    /// the same size as the original convex-hull equality check.
    fn subtractive_contact_subset(&self) -> bool {
        const MAX_CROP_SAMPLES: u64 = 262_144;
        if self.has_paint() || self.size.volume_u64() > MAX_CROP_SAMPLES {
            return false;
        }
        self.field.iter().enumerate().all(|(i, &distance)| {
            let p = self.offset + position(i, self.size);
            distance >= self.base.samples[index(p, self.base.size)]
        })
    }

    /// Reuse the collision pass's moments for uniform bodies. A painted
    /// fragment can have a different mass centre from its geometric centre.
    pub fn body_mass(
        &self,
        props: &MassBoxes,
        substrate: i32,
        density: f32,
    ) -> Option<MaterialMass> {
        if self.has_paint() {
            return self.material_mass_properties(substrate, density);
        }
        let mass_kg = self.solid_count() as f32
            * self.base.pitch.powi(3)
            * density
            * self.base.mass_scale
            * self.catalogue.density_scale(substrate)?;
        let inertia = props.inertia * mass_kg;
        if !mass_kg.is_finite()
            || mass_kg <= 0.0
            || (0..3).any(|axis| !inertia[axis].is_finite() || inertia[axis] <= 0.0)
        {
            return None;
        }
        Some(MaterialMass {
            mass_kg,
            center: props.center,
            inertia,
        })
    }

    /// Compact impact pieces can use a single convex contact shape to
    /// prevent adjacent voxel steps from locking together. Leave a small
    /// contact skin, capped at one quarter of a cell. Thin or sparse crops,
    /// pieces with an opening and pieces whose hull would cover a notch
    /// retain compound boxes.
    pub fn impact_hull(&self, props: &MassBoxes) -> Vec<Vector3f> {
        let span = self.size - Vector3i::splat(super::volume::GUARD * 2);
        if !self.fragment
            || props.boxes.len() <= 1
            || span.x.min(span.y).min(span.z) < 2
            || self.size.volume_u64() > 65_536
            || self.solid_count() * 5 < span.volume_u64() as usize
        {
            return Vec::new();
        }
        let mask = self.field.occupancy();
        let boxes = self.cell_boxes(props);
        if !self.is_compact(&mask)
            || hull_fill(&mask, self.size, &boxes) * FILL_DENOMINATOR > self.solid_count()
        {
            return Vec::new();
        }
        let pitch = self.base.pitch;
        let mut points = Vec::with_capacity(props.boxes.len() * 8);
        for &(lo, hi) in &props.boxes {
            for x in [lo.x, hi.x] {
                for y in [lo.y, hi.y] {
                    for z in [lo.z, hi.z] {
                        let corner = Vector3f::new(x, y, z);
                        let offset = props.center - corner;
                        let skin = (v::length(offset) * 0.04).min(pitch * 0.25);
                        points.push(corner + v::normalized(offset) * skin);
                    }
                }
            }
        }
        points
    }

    /// The compound boxes of `props` in sample coordinates.
    fn cell_boxes(&self, props: &MassBoxes) -> Vec<(Vector3i, Vector3i)> {
        let pitch = self.base.pitch;
        let corner = self.origin() - Vector3f::splat(pitch * 0.5);
        let cell = |p: Vector3f| {
            Vector3i::new(
                ((p.x - corner.x) / pitch).round() as i32,
                ((p.y - corner.y) / pitch).round() as i32,
                ((p.z - corner.z) / pitch).round() as i32,
            )
        };
        props
            .boxes
            .iter()
            .map(|&(lo, hi)| (cell(lo), cell(hi)))
            .collect()
    }

    fn is_compact(&self, mask: &[u8]) -> bool {
        if has_gap(mask, self.size) {
            return false;
        }
        // Reject multiple islands even when they share no grid lines.
        let config = SupportConfig {
            faces: 0,
            max_fragments: 0,
            ..Default::default()
        };
        analyze_occupancy(self.size, mask.len(), &[], config, || mask.to_vec())
            .is_ok_and(|(report, _)| report.detached_islands == 1)
    }

    /// Mating cut surfaces must not bridge air when the box budget runs out.
    /// Keep exact occupied cells for moments and retract only exposed contacts.
    pub fn cut_boxes(&self, budget: usize, skin: f32) -> Option<MassBoxes> {
        if !(1..=512).contains(&budget)
            || !skin.is_finite()
            || !(0.0..=self.base.pitch * 0.175).contains(&skin)
        {
            return None;
        }
        let cells = greedy(&mut self.field.occupancy(), self.size, budget)?;
        if cells.is_empty() {
            return None;
        }
        let mut props = block_properties(&cells, self.origin(), self.base.pitch);
        if skin > 0. {
            props.inset_exposed_faces(skin);
        }
        Some(props)
    }

    /// Greedily merge occupied sample cells in Y, X, Z order. If the exact
    /// compound exceeds the budget, retry with successively coarser occupancy
    /// and trim each box to its original samples. This can bridge small gaps
    /// but never discards material or expands beyond the occupied bounds.
    pub fn mass_boxes(&self, budget: usize) -> MassBoxes {
        let budget = budget.clamp(1, 256);
        if let Some(cells) = self.shared_blocks().filter(|cells| cells.len() <= budget) {
            return block_properties(cells, self.origin(), self.base.pitch);
        }
        decompose(
            &self.field,
            self.size,
            self.origin(),
            self.base.pitch,
            budget,
        )
    }
}

// A connected arch can still have a doorway. Permit single-cell surface
// notches but keep boxes across larger gaps on any axis. Track the last
// solid on each line in one ZXY pass. Coordinates are bounded by MAX_AXIS
// (512), so an unseen line cannot report a gap on its first solid.
fn has_gap(mask: &[u8], size: Vector3i) -> bool {
    const UNSEEN: u16 = MAX_AXIS as u16;
    let height = size.y as usize;
    let plane = height * size.x as usize;
    let mut last = vec![UNSEEN; plane + height];
    let (last_x, last_z) = last.split_at_mut(height);
    for (z, layer) in mask.chunks_exact(plane).enumerate() {
        last_x.fill(UNSEEN);
        let z = z as u16;
        for (x, row) in layer.chunks_exact(height).enumerate() {
            let prev_z = &mut last_z[x * height..(x + 1) * height];
            let x = x as u16;
            let mut last_y = UNSEEN;
            for (i, &solid) in row.iter().enumerate() {
                if solid == 0 {
                    continue;
                }
                let y = i as u16;
                if y > last_y + 2 || x > last_x[i] + 2 || z > prev_z[i] + 2 {
                    return true;
                }
                last_y = y;
                last_x[i] = x;
                prev_z[i] = z;
            }
        }
    }
    false
}

/// A hull may cover one cell in this many of the solid beyond one cell of
/// material. Impact pieces stay far below it. The notch of an L whose arms
/// are as wide as the notch reaches one in 25.
const FILL_DENOMINATOR: usize = 32;

/// Cells that a convex hull of the solid would cover beyond one cell of
/// material, in sample coordinates. A hull smooths the voxel steps of a
/// compact piece. It must not turn the notch of an L or the corner of a
/// bracket into contact with empty space. Slices along Z are exact for
/// boxes: the hull of a slice meets only the boxes that reach it.
fn hull_fill(mask: &[u8], size: Vector3i, boxes: &[(Vector3i, Vector3i)]) -> usize {
    let (sx, sz) = (size.x as usize, size.z as usize);
    let mut fill = 0;
    let mut points: Vec<(i32, i32)> = Vec::new();
    for z in 0..sz {
        points.clear();
        for &(lo, hi) in boxes {
            if !(lo.z..hi.z).contains(&(z as i32)) {
                continue;
            }
            for x in [lo.x, hi.x] {
                for y in [lo.y, hi.y] {
                    points.push((x, y));
                }
            }
        }
        points.sort_unstable();
        points.dedup();
        let corners: Vec<_> = points
            .iter()
            .map(|&(x, y)| (f64::from(x), f64::from(y)))
            .collect();
        let hull = convex_outline(&corners);
        if hull.len() < 3 {
            continue;
        }
        let bottom = hull.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let top = hull.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        // The outline winds counter-clockwise: a rising edge bounds the
        // right side of a row, a falling one the left.
        for y in bottom as usize..top as usize {
            let row = y as f64 + 0.5;
            let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
            for (a, b) in hull.iter().zip(hull.iter().cycle().skip(1)) {
                if (a.1 < row) == (b.1 < row) {
                    continue;
                }
                let x = a.0 + (b.0 - a.0) * (row - a.1) / (b.1 - a.1);
                if b.1 > a.1 {
                    high = high.min(x);
                } else {
                    low = low.max(x);
                }
            }
            // The cells whose centre the hull covers.
            let from = (low - 0.5).ceil().max(0.0) as usize;
            let to = (high - 0.5).ceil().clamp(0.0, sx as f64) as usize;
            for x in from..to.min(sx) {
                let cell = Vector3i::new(x as i32, y as i32, z as i32);
                if !near_solid(mask, size, cell) {
                    fill += 1;
                }
            }
        }
    }
    fill
}

/// Whether a cell of `mask` or one of its 26 neighbours holds material.
fn near_solid(mask: &[u8], size: Vector3i, cell: Vector3i) -> bool {
    (0..27).any(|n| {
        let p = cell + Vector3i::new(n % 3 - 1, n / 3 % 3 - 1, n / 9 - 1);
        (0..3).all(|a| p[a] >= 0 && p[a] < size[a]) && mask[index(p, size)] != 0
    })
}

/// The counter-clockwise outline of points sorted by X then Y, without
/// points that lie on an edge of the result.
fn convex_outline(points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let turn = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull = Vec::with_capacity(2 * points.len());
    for &p in points {
        while hull.len() >= 2 && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    let lower = hull.len() + 1;
    for &p in points.iter().rev().skip(1) {
        while hull.len() >= lower && turn(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
            hull.pop();
        }
        hull.push(p);
    }
    hull.pop();
    // The edge that closes the outline can hold one too.
    while hull.len() > 2 && turn(hull[hull.len() - 2], hull[hull.len() - 1], hull[0]) <= 0.0 {
        hull.pop();
    }
    hull
}

fn decompose(
    sdf: &Field,
    size: Vector3i,
    origin: Vector3f,
    pitch: f32,
    budget: usize,
) -> MassBoxes {
    let mut count = 0u64;
    let mut sum = [0u64; 3];
    let mut squares = [0u64; 3];
    let mut occupied = sdf.occupancy();
    for (column, row) in occupied.chunks_exact(size.y as usize).enumerate() {
        let x = (column % size.x as usize) as u64;
        let z = (column / size.x as usize) as u64;
        let mut n = 0;
        for (y, &s) in row.iter().enumerate() {
            if s != 0 {
                n += 1;
                sum[1] += y as u64;
                squares[1] += (y * y) as u64;
            }
        }
        count += n;
        sum[0] += n * x;
        sum[2] += n * z;
        squares[0] += n * x * x;
        squares[2] += n * z * z;
    }
    if count == 0 {
        return MassBoxes::default();
    }
    let mut step = 1;
    let mut grid = size;
    let cells = loop {
        if let Some(boxes) = greedy(&mut occupied, grid, budget) {
            break boxes;
        }
        step *= 2;
        grid = (size + Vector3i::splat(step - 1)) / step;
        occupied.clear();
        occupied.resize(grid.volume_u64() as usize, 0);
        for (i, &s) in sdf.iter().enumerate() {
            if s < 0 {
                occupied[index(position(i, size) / step, grid)] = 1;
            }
        }
    };
    let corner = origin - Vector3f::splat(pitch * 0.5);
    let mut boxes = Vec::with_capacity(cells.len());
    for cell in cells {
        let mut lo = cell.position * step;
        let mut hi = ((cell.position + cell.size) * step).min(size);
        if step > 1 {
            let region = Box3i::from_min_max(lo, hi);
            lo = size;
            hi = Vector3i::zero();
            for p in region.iter_cells_zxy() {
                if sdf[index(p, size)] < 0 {
                    lo = lo.min(p);
                    hi = hi.max(p + Vector3i::splat(1));
                }
            }
        }
        boxes.push((corner + float(lo) * pitch, corner + float(hi) * pitch));
    }
    properties(boxes, origin, pitch, count, sum, squares)
}

fn properties(
    boxes: Vec<(Vector3f, Vector3f)>,
    origin: Vector3f,
    pitch: f32,
    count: u64,
    sum: [u64; 3],
    squares: [u64; 3],
) -> MassBoxes {
    let mean = sum.map(|v| v as f64 / count as f64);
    // Each sample is a uniform cube. Its own variance per axis is pitch²/12.
    let [xx, yy, zz] = [0, 1, 2].map(|i| {
        ((squares[i] as f64 / count as f64 - mean[i] * mean[i] + 1.0 / 12.0)
            * f64::from(pitch).powi(2)) as f32
    });
    let center = origin + Vector3f::new(mean[0] as f32, mean[1] as f32, mean[2] as f32) * pitch;
    let inertia = Vector3f::new(yy + zz, xx + zz, xx + yy);

    MassBoxes {
        boxes,
        center,
        inertia,
    }
}

// Sum the exact integer moments of solid cell centres. Never integrate
// a coarsened collider or a box with a contact inset applied.
fn block_properties(cells: &[Box3i], origin: Vector3f, pitch: f32) -> MassBoxes {
    if cells.is_empty() {
        return MassBoxes::default();
    }
    let corner = origin - Vector3f::splat(pitch * 0.5);
    let mut boxes = Vec::with_capacity(cells.len());
    let mut count = 0;
    let mut sum = [0; 3];
    let mut squares = [0; 3];
    for cell in cells {
        let n = cell.size.volume_u64();
        count += n;
        for axis in 0..3 {
            let start = cell.position[axis] as u64;
            let len = cell.size[axis] as u64;
            let pairs = len * (len - 1);
            let rows = n / len;
            sum[axis] += rows * (len * start + pairs / 2);
            squares[axis] +=
                rows * (len * start * start + pairs * start + pairs * (2 * len - 1) / 6);
        }
        boxes.push((
            corner + float(cell.position) * pitch,
            corner + float(cell.position + cell.size) * pitch,
        ));
    }
    properties(boxes, origin, pitch, count, sum, squares)
}

pub(super) fn greedy(mask: &mut [u8], size: Vector3i, budget: usize) -> Option<Vec<Box3i>> {
    let mut result = Vec::new();
    for i in 0..mask.len() {
        if mask[i] == 0 {
            continue;
        }
        if result.len() == budget {
            return None;
        }
        let lo = position(i, size);
        let mut hi = lo + Vector3i::splat(1);
        while hi.y < size.y && mask[i + (hi.y - lo.y) as usize] != 0 {
            hi.y += 1;
        }
        let span = (hi.y - lo.y) as usize;
        let full = |x, z| {
            let start = index(Vector3i::new(x, lo.y, z), size);
            !mask[start..start + span].contains(&0)
        };
        while hi.x < size.x && full(hi.x, lo.z) {
            hi.x += 1;
        }
        while hi.z < size.z && (lo.x..hi.x).all(|x| full(x, hi.z)) {
            hi.z += 1;
        }
        for z in lo.z..hi.z {
            for x in lo.x..hi.x {
                let start = index(Vector3i::new(x, lo.y, z), size);
                mask[start..start + span].fill(0);
            }
        }
        result.push(Box3i::from_min_max(lo, hi));
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn decompose(
        sdf: &[i16],
        size: Vector3i,
        origin: Vector3f,
        pitch: f32,
        budget: usize,
    ) -> MassBoxes {
        let field = Field::from_source(
            &Arc::new(sdf.to_vec().into()),
            sdf.iter().filter(|d| **d < 0).count(),
        );
        super::decompose(&field, size, origin, pitch, budget)
    }

    #[test]
    fn inset_preserves_shared_faces_and_mass() {
        let mut m = MassBoxes {
            boxes: vec![
                (Vector3f::zero(), Vector3f::new(1., 0.1, 1.)),
                (Vector3f::new(1., 0., 0.), Vector3f::new(2., 0.1, 1.)),
            ],
            center: Vector3f::new(1., 0.05, 0.5),
            inertia: Vector3f::splat(2.),
        };
        let mut points = [Vector3f::zero()];
        m.inset_contacts(&mut points, 0.08);
        assert_eq!(m.boxes[0].0, points[0]);
        assert_eq!(m.boxes[0].1.x, m.boxes[1].0.x);
        assert!(m.boxes[0].1.y - m.boxes[0].0.y > 0.064);
        assert_eq!(m.center, Vector3f::new(1., 0.05, 0.5));
        assert_eq!(m.inertia, Vector3f::splat(2.));
    }

    #[test]
    fn inset_does_not_close_a_concavity_or_separate_a_partial_joint() {
        let mut shape = MassBoxes {
            boxes: vec![
                (Vector3f::zero(), Vector3f::new(1., 3., 1.)),
                (Vector3f::new(1., 2., 0.), Vector3f::new(4., 3., 1.)),
                (Vector3f::new(3., 0., 0.), Vector3f::new(4., 2., 1.)),
            ],
            ..Default::default()
        };
        let original = shape.boxes.clone();
        shape.inset_contacts(&mut [], 0.08);
        for (&(a, b), &(lo, hi)) in shape.boxes.iter().zip(&original) {
            for i in 0..3 {
                assert!(a[i] >= lo[i] && b[i] <= hi[i] && a[i] < b[i]);
            }
        }
        assert_eq!(shape.boxes[0].1.x, shape.boxes[1].0.x);
        assert_eq!(shape.boxes[1].0.y, shape.boxes[2].1.y);
        assert!(shape.boxes[2].0.x > 3.);
    }

    #[test]
    fn rectangular_solid_has_analytic_inertia_and_offset() {
        let size = Vector3i::new(4, 6, 8);
        let origin = Vector3f::new(-1.0, 3.0, 5.0);
        let shape = decompose(&[-1; 192], size, origin, 0.5, 4);
        assert_eq!(
            shape.boxes,
            [(
                origin - Vector3f::splat(0.25),
                origin + Vector3f::new(1.75, 2.75, 3.75)
            )]
        );
        assert_eq!(shape.center, origin + Vector3f::new(0.75, 1.25, 1.75));
        let expected = Vector3f::new(25.0, 20.0, 13.0) / 12.0;
        for axis in 0..3 {
            assert!((shape.inertia[axis] - expected[axis]).abs() < 1e-6);
        }
        assert!(decompose(&[0; 192], size, origin, 0.5, 4).boxes.is_empty());
    }

    #[test]
    fn doorway_remains_open_and_budget_does_not_change_mass_properties() {
        let size = Vector3i::new(9, 7, 3);
        let sdf: Vec<_> = Box3i::new(Vector3i::zero(), size)
            .iter_cells_zxy()
            .map(|p| {
                if p.y < 5 && (2..7).contains(&p.x) {
                    0
                } else {
                    -1
                }
            })
            .collect();
        let detailed = decompose(&sdf, size, Vector3f::zero(), 1.0, 3);
        let coarse = decompose(&sdf, size, Vector3f::zero(), 1.0, 1);
        assert_eq!(detailed.boxes.len(), 3);
        assert_eq!(coarse.boxes.len(), 1);
        assert_eq!(detailed.center, coarse.center);
        assert_eq!(detailed.inertia, coarse.inertia);
        for (i, &s) in sdf.iter().enumerate() {
            let p = float(position(i, size));
            let hits = detailed
                .boxes
                .iter()
                .filter(|(lo, hi)| (0..3).all(|a| lo[a] <= p[a] && p[a] < hi[a]))
                .count();
            assert_eq!(hits, usize::from(s < 0));
        }
    }

    #[test]
    fn odd_sized_sparse_field_has_no_overlapping_or_missing_cells_after_merging() {
        let size = Vector3i::new(27, 21, 17);
        let sdf: Vec<_> = (0..size.volume_u64())
            .map(|i| if i % 23 == 0 { -1 } else { 1 })
            .collect();
        for budget in [1, 7, 32, 256] {
            let result = decompose(&sdf, size, Vector3f::zero(), 1.0, budget);
            assert!((1..=budget).contains(&result.boxes.len()));
            let mut covered = vec![false; sdf.len()];
            for (lo, hi) in result.boxes {
                let min = Vector3i::new(lo.x.ceil() as i32, lo.y.ceil() as i32, lo.z.ceil() as i32);
                let max = Vector3i::new(hi.x.ceil() as i32, hi.y.ceil() as i32, hi.z.ceil() as i32);
                let area = Box3i::from_min_max(min, max);
                assert!(Box3i::new(Vector3i::zero(), size).contains_box(area));
                assert!(!area.is_empty());
                for p in area.iter_cells_zxy() {
                    let cell = &mut covered[index(p, size)];
                    assert!(!*cell);
                    *cell = true;
                }
            }
            assert!(sdf.iter().zip(covered).all(|(&s, hit)| s >= 0 || hit));
        }
    }

    #[test]
    fn only_internal_gaps_wider_than_one_cell_reject_a_hull() {
        for axis in 0..3 {
            let mut size = Vector3i::new(6, 7, 8);
            size[axis] = MAX_AXIS;
            let mut mask = vec![0; size.volume_u64() as usize];
            let mut p = size - Vector3i::splat(1);
            mask[index(p, size)] = 1;
            p[axis] -= 2;
            mask[index(p, size)] = 1;
            assert!(!has_gap(&mask, size));

            p[axis] -= 3;
            mask[index(p, size)] = 1;
            assert!(has_gap(&mask, size));
        }
    }

    /// The occupancy of a shape and its compound boxes in sample coordinates.
    fn shape(
        size: Vector3i,
        solid: impl Fn(Vector3i) -> bool,
    ) -> (Vec<u8>, Vec<(Vector3i, Vector3i)>) {
        let mask: Vec<u8> = (0..size.volume_u64() as usize)
            .map(|i| u8::from(solid(position(i, size))))
            .collect();
        let sdf: Vec<i16> = mask
            .iter()
            .map(|&m| if m != 0 { -256 } else { 256 })
            .collect();
        let props = super::decompose(
            &Field::from_source(
                &Arc::new(sdf.into()),
                mask.iter().filter(|&m| *m != 0).count(),
            ),
            size,
            Vector3f::zero(),
            1.0,
            256,
        );
        let cells = props
            .boxes
            .iter()
            .map(|&(lo, hi)| {
                let cell = |p: Vector3f| {
                    Vector3i::new(
                        (p.x + 0.5).round() as i32,
                        (p.y + 0.5).round() as i32,
                        (p.z + 0.5).round() as i32,
                    )
                };
                (cell(lo), cell(hi))
            })
            .collect();
        (mask, cells)
    }

    #[test]
    fn outline_skips_collinear_corners_and_winds_counter_clockwise() {
        let square = [(0., 0.), (4., 0.), (4., 4.), (0., 4.)];
        let points = [
            (0., 0.),
            (2., 0.),
            (4., 0.),
            (4., 4.),
            (3., 4.),
            (0., 4.),
            (0., 2.),
        ];
        assert_eq!(convex_outline(&points), square);
        assert_eq!(convex_outline(&[(0., 0.), (2., 0.), (4., 0.)]).len(), 2);
    }

    #[test]
    fn hull_fill_counts_only_what_lies_beyond_one_cell_of_material() {
        // An L of two boxes: the hull covers half of its notch, most of it
        // within one cell of an arm.
        let size = Vector3i::new(10, 10, 6);
        let (mask, boxes) = shape(size, |p| p.x < 5 || p.y < 5);
        assert_eq!(boxes.len(), 2);
        assert_eq!(hull_fill(&mask, size, &boxes), 18);
        assert_eq!(hull_fill(&vec![1; 600], size, &boxes), 0);

        // The steps of a slanted face are convex: the hull adds nothing.
        for size in [Vector3i::new(16, 11, 4), Vector3i::new(18, 9, 4)] {
            let slope = if size.x == 16 { 2 } else { 3 };
            let (mask, boxes) = shape(size, |p| p.y >= p.x / slope && p.y < p.x / slope + 3);
            assert!(boxes.len() > 1);
            assert_eq!(hull_fill(&mask, size, &boxes), 0, "{size:?}");
        }

        // A corner bracket and a bent bar leave a large empty corner.
        let size = Vector3i::new(10, 10, 10);
        let (mask, boxes) = shape(size, |p| {
            p.x < 3 && (p.y < 3 || p.z < 3) || p.y < 3 && p.z < 3
        });
        assert!(hull_fill(&mask, size, &boxes) * FILL_DENOMINATOR > 216);
        let size = Vector3i::new(16, 3, 16);
        let (mask, boxes) = shape(size, |p| {
            (p.x - p.z).abs() <= 1 || (p.x + p.z - 15).abs() <= 1
        });
        assert!(hull_fill(&mask, size, &boxes) * FILL_DENOMINATOR > 264);
    }

    #[test]
    fn a_hull_never_covers_the_notch_of_a_corner_piece() {
        use crate::destruction::{
            service::Templates,
            volume::{Brush, Mode, Operation},
        };
        let (source, _) = Templates::default()
            .prepare(fixture::cube(Vector3f::new(1., 1., 0.25)), 0.125, 3, false)
            .unwrap();
        // One impact takes every remaining solid of a slab as a single piece.
        let piece = |cut: Option<(Vector3f, f32)>| {
            let mut volume = source.instance(Mode::Smooth);
            if let Some((center, half)) = cut {
                volume
                    .edit(
                        center,
                        Brush::Box(Vector3f::new(half, half, 2.)),
                        Operation::Cut,
                    )
                    .unwrap();
            }
            volume
                .impact(Vector3f::zero(), Vector3f::zero(), 5., 1, 1)
                .unwrap()
                .remove(0)
        };
        let whole = piece(None);
        let nicked = piece(Some((Vector3f::new(1., 1., 0.), 0.25)));
        let corner = piece(Some((Vector3f::new(0.6, 0.6, 0.), 0.6)));
        assert_eq!(
            (
                whole.solid_count(),
                nicked.solid_count(),
                corner.solid_count()
            ),
            (1024, 1008, 768)
        );
        // A box needs one compound box and no hull.
        assert_eq!(whole.mass_boxes(32).boxes.len(), 1);
        assert!(whole.impact_hull(&whole.mass_boxes(32)).is_empty());
        let authored = whole.body_shape(32, false, 2, 1600.0, 0.02);
        assert_eq!(authored.source_hull.len(), 8);
        assert!(authored.impact_hull.is_empty());
        let expected_mass = whole.body_mass(&whole.mass_boxes(32), 2, 1600.0).unwrap();
        let mass = authored.mass.unwrap();
        assert_eq!(mass.mass_kg, expected_mass.mass_kg);
        assert_eq!(mass.center, expected_mass.center);
        assert_eq!(mass.inertia, expected_mass.inertia);
        // A notch of two cells is a surface step: the hull covers little.
        let props = nicked.mass_boxes(32);
        assert!(props.boxes.len() > 1 && !nicked.impact_hull(&props).is_empty());
        let impact = nicked.body_shape(32, true, 2, 1600.0, 0.02);
        assert_eq!(impact.impact_hull, nicked.impact_hull(&props));
        assert!(impact.source_hull.is_empty());
        assert_eq!(impact.props.boxes, props.boxes);
        let ordinary = nicked.body_shape(32, false, 0, 1600.0, 0.02);
        assert!(ordinary.source_hull.is_empty() && ordinary.impact_hull.is_empty());
        assert!(ordinary.mass.is_none());
        assert_eq!(ordinary.props.boxes, props.boxes);
        // Every earlier gate admits the corner piece: one island, no gap on
        // an axis. Its hull would cover half of the notch.
        let props = corner.mass_boxes(32);
        assert!(props.boxes.len() > 1);
        let mask = corner.field.occupancy();
        assert!(corner.is_compact(&mask));
        assert!(!has_gap(&mask, corner.size));
        assert!(
            corner.impact_hull(&props).is_empty(),
            "a hull filled the notch"
        );
    }

    #[test]
    fn intact_convex_prism_uses_original_points_after_detachment_and_restore() {
        use crate::destruction::{service::Templates, volume::Mode};

        // The tapered drum used for castle galleries and roofs, with cap
        // centers and split UV seams. Offset it from the origin and mirror it
        // to exercise model coordinates and the source orientation factor.
        let sides = 12;
        let offset = Vector3f::new(2.5, 1.25, -3.);
        let ring = |i: usize, radius: f32, y: f32| {
            let theta = std::f64::consts::TAU * (i as f64 + 0.5) / sides as f64;
            Vector3f::new(
                -(theta.cos() as f32) * radius,
                y,
                (theta.sin() as f32) * radius,
            ) + offset
        };
        let mut faces = Vec::new();
        for i in 0..sides {
            let j = (i + sides - 1) % sides;
            let (a, b) = (ring(j, 1.8, -2.), ring(i, 1.8, -2.));
            let (c, d) = (ring(i, 0.23, 2.), ring(j, 0.23, 2.));
            for vertices in [
                [a, b, c],
                [c, d, a],
                [offset + Vector3f::new(0., 2., 0.), d, c],
                [offset - Vector3f::new(0., 2., 0.), b, a],
            ] {
                faces.push(fixture::face(vertices, [[0.; 2]; 3], 0));
            }
        }
        let (base, _) = Templates::default()
            .prepare(faces.clone(), 0.125, 3, false)
            .unwrap();
        let mut parent = base.instance(Mode::Smooth);
        let points = parent.intact_convex_hull().unwrap();
        assert_eq!(points.len(), sides * 2 + 2);
        assert!(faces
            .iter()
            .flat_map(|t| t.vertices)
            .all(|p| points.contains(&p)));
        let mass = parent.mass_boxes(32);
        let count = parent.solid_count();
        let config = SupportConfig {
            faces: 0,
            min_samples: 12,
            ..Default::default()
        };
        let mut children = parent.detach(&[], config).unwrap();
        assert_eq!(children.len(), 1);
        let child = children.remove(0);
        assert!(child.is_fragment());
        assert_ne!(child.origin(), parent.origin());
        assert_eq!(child.solid_count(), count);
        assert_eq!(parent.solid_count(), 0);
        assert!(parent.intact_convex_hull().is_none());
        assert_eq!(child.intact_convex_hull(), Some(points.clone()));
        let child_mass = child.mass_boxes(32);
        assert!(v::length(child_mass.center - mass.center) < 1e-5);
        assert!(v::length(child_mass.inertia - mass.inertia) < 1e-5);
        let restored = parent.fork_delta(&child.delta()).unwrap();
        assert_eq!(restored.intact_convex_hull(), Some(points));
    }

    #[test]
    fn source_hull_rejects_an_edited_field_even_if_its_solid_count_matches() {
        use crate::destruction::{
            service::Templates,
            volume::{Brush, Mode, Operation},
        };
        let (base, _) = Templates::default()
            .prepare(fixture::cube(Vector3f::splat(1.)), 0.25, 3, false)
            .unwrap();
        let mut volume = base.instance(Mode::Smooth);
        assert_eq!(volume.intact_convex_hull().unwrap().len(), 8);
        let count = volume.solid_count();
        // A tiny interior edit changes signed distances between samples,
        // without changing their signs.
        assert!(
            volume
                .edit(Vector3f::zero(), Brush::Sphere(0.1), Operation::Cut)
                .unwrap()
                > 0
        );
        assert_eq!(volume.solid_count(), count);
        assert!(volume.intact_convex_hull().is_none());
        let mut children = volume
            .detach(
                &[],
                SupportConfig {
                    faces: 0,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(children.len(), 1);
        let child = children.remove(0);
        assert_eq!(child.solid_count(), count);
        assert!(child.intact_convex_hull().is_none());
    }

    #[test]
    fn source_hull_rejects_concave_shells_gaps_and_thickened_sheets() {
        use crate::destruction::{service::Templates, source::SourceMesh, volume::Mode};
        let cube = fixture::cube(Vector3f::splat(1.));
        let [a, b, c] = cube[0].vertices;
        let d = cube[1].vertices[2];
        let mut dented = cube[2..].to_vec();
        for (u, w) in [(a, b), (b, c), (c, d), (d, a)] {
            dented.push(fixture::face(
                [u, w, Vector3f::new(0.5, 0., 0.)],
                [[0.; 2]; 3],
                0,
            ));
        }
        let mut separate = cube.clone();
        for face in &mut separate {
            face.vertices = face.vertices.map(|p| p + Vector3f::new(3., 0., 0.));
        }
        separate.extend(cube.clone());
        for faces in [dented, separate, cube[..2].to_vec()] {
            let (base, _) = Templates::default().prepare(faces, 0.25, 0, false).unwrap();
            let volume = base.instance(Mode::Smooth);
            assert!(volume.matches_source());
            assert!(volume.intact_convex_hull().is_none());
        }
        // A winding-balanced mesh can still have more than two faces per
        // edge. It cannot certify an original convex hull.
        let doubled = cube.iter().chain(&cube).cloned().collect();
        assert!(SourceMesh::new(doubled).unwrap().convex_points().is_none());
    }

    mod fixture {
        use crate as voxel_core;
        include!("../../tests/destruction/fixture.rs");
    }

    #[test]
    #[ignore = "CPU timing for 64 impact pieces, run in release mode with --nocapture"]
    fn impact_collider_batch() {
        use crate::destruction::{service::Templates, volume::Mode};
        use std::{hint::black_box, time::Instant};

        // Use the wall and contact dimensions from demo/tools/impact_check.gd.
        let (wall, _) = Templates::default()
            .prepare(fixture::cube(Vector3f::new(3.5, 1.5, 0.4)), 0.125, 3, false)
            .unwrap();
        let mut parts = Vec::new();
        for i in 0..16 {
            let x = (i as f32 - 7.5) * 0.3;
            let a = Vector3f::new(x, 0.0, 0.4);
            let b = Vector3f::new(x, 0.0, -0.5);
            parts.extend(
                wall.instance(Mode::Smooth)
                    .impact(a, b, 0.72, 4, 8)
                    .unwrap(),
            );
        }
        assert_eq!(parts.len(), 64);
        let mut times = [0; 11];
        for t in &mut times {
            let start = Instant::now();
            for _ in 0..100 {
                for part in &parts {
                    let props = black_box(part.mass_boxes(32));
                    black_box(part.impact_hull(&props));
                }
            }
            *t = start.elapsed().as_nanos() / 100;
        }
        times.sort_unstable();
        println!(
            "64 impact pieces, median mass_boxes + impact_hull: {} ns",
            times[5]
        );
    }
}
