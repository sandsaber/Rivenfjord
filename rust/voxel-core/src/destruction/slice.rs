//! Transfer the material inside a finite planar profile to editable pieces.
use super::ground::GroundContact;
use super::impact::{hash, MAX_PIECES};
use super::volume::{index, position, Volume, GUARD};
use crate::math::{
    conv::{ceil_to_int, floor_to_int, vec3i_to_vec3f as float},
    vector3::math as v,
    Box3i, Vector3f as V, Vector3i as I,
};

const MAX_POINTS: usize = 64;
const AIR: u8 = 255;
const FREE: u8 = 254;

struct Profile {
    normal: V,
    axis: usize,
    lo: V,
    hi: V,
}

impl Profile {
    fn new(points: &[V], depth: f32) -> Result<Self, &'static str> {
        if !(3..=MAX_POINTS).contains(&points.len())
            || !depth.is_finite()
            || !(0.0..=1e7).contains(&depth)
            || depth == 0.
            || points
                .iter()
                .any(|p| (0..3).any(|axis| !p[axis].is_finite() || p[axis].abs() > 1e7))
        {
            return Err("invalid cut profile or half-depth");
        }
        let mut lo = points[0];
        let mut hi = lo;
        let mut normal = V::zero();
        for (a, b) in edges(points) {
            if a == b {
                return Err("zero length profile edge");
            }
            normal += v::cross(a - points[0], b - points[0]);
            lo = v::min(lo, a);
            hi = v::max(hi, a);
        }
        let span = v::length(hi - lo);
        if v::length(normal) <= span * span * 1e-6 {
            return Err("degenerate cut profile");
        }
        normal = v::normalized(normal);
        if points
            .iter()
            .any(|p| v::dot(*p - points[0], normal).abs() > span * 1e-5)
        {
            return Err("nonplanar cut profile");
        }
        let axis = v::get_longest_axis(v::abs(normal)).as_index();
        let reach = v::abs(normal) * depth;
        Ok(Self {
            normal,
            axis,
            lo: lo - reach,
            hi: hi + reach,
        })
    }

    fn contains(&self, points: &[V], depth: f32, p: V) -> bool {
        let h = v::dot(p - points[0], self.normal);
        if h.abs() > depth {
            return false;
        }
        let q = p - self.normal * h;
        let (u, w) = ((self.axis + 1) % 3, (self.axis + 2) % 3);
        // Even-odd fill in the dominant projection. A half-open edge
        // rule counts a vertex once and is independent of winding.
        let mut inside = false;
        for (a, b) in edges(points) {
            if (a[w] > q[w]) != (b[w] > q[w]) {
                let x = f64::from(a[u]) - f64::from(q[u]);
                let y = f64::from(a[w]) - f64::from(q[w]);
                let s = x * (f64::from(b[w]) - f64::from(q[w]))
                    - y * (f64::from(b[u]) - f64::from(q[u]));
                inside ^= (s > 0. && b[w] > a[w]) || (s < 0. && b[w] < a[w]);
            }
        }
        inside
    }
}

fn edges(points: &[V]) -> impl Iterator<Item = (V, V)> + '_ {
    points
        .iter()
        .copied()
        .zip(points.iter().copied().cycle().skip(1))
}

impl Volume {
    /// Sweep a planar polygon by half_depth on both sides of its normal.
    /// None selects the existing oblique partition. Some(seed) partitions
    /// the struck material by shortest six-neighbour paths.
    pub fn slice_profile(
        &mut self,
        points: &[V],
        half_depth: f32,
        pieces: usize,
        min_samples: usize,
        voronoi_seed: Option<u32>,
        ground: Option<&GroundContact>,
    ) -> Result<Vec<Volume>, &'static str> {
        let profile = Profile::new(points, half_depth)?;
        if !(1..=MAX_PIECES).contains(&pieces) || min_samples == 0 {
            return Err("invalid slice budget");
        }
        if let Some(g) = ground {
            g.check(self)?;
        }
        let origin = self.origin();
        let pitch = self.base.pitch;
        let lo = floor_to_int((profile.lo - origin) / pitch).max(I::splat(GUARD));
        let hi = ceil_to_int((profile.hi - origin) / pitch)
            .min(self.size - I::splat(GUARD) - I::splat(1));
        if (0..3).any(|a| lo[a] > hi[a]) {
            return Ok(Vec::new());
        }
        let mut hit = Vec::new();
        for p in Box3i::from_min_max(lo, hi + I::splat(1)).iter_cells_zxy() {
            let i = index(p, self.size);
            if self.field[i] < 0
                && profile.contains(points, half_depth, origin + float(p) * pitch)
                && ground.is_none_or(|g| !g.embedded(p))
            {
                hit.push(i as u32);
            }
        }
        if hit.is_empty() {
            return Ok(Vec::new());
        }
        let Some(seed) = voronoi_seed else {
            return self.split_samples(hit, pieces, min_samples);
        };
        let groups = voronoi(&hit, self.size, pieces, min_samples, seed)?;
        let mut crops = Vec::with_capacity(groups.len());
        for group in &groups {
            let mut min = self.size;
            let mut max = I::zero();
            for &i in group {
                let p = position(i as usize, self.size);
                min = min.min(p);
                max = max.max(p);
            }
            crops.push((
                Box3i::from_min_max(min, max + I::splat(1)),
                group.as_slice(),
            ));
        }
        let mut mask = vec![0; self.size.volume_u64() as usize];
        self.extract(&crops, &mut mask, true)
    }
}

// Multi-source BFS with stable site order. The hit list is in storage
// order and lies inside GUARD, so all six neighbours are in bounds.
fn voronoi(
    hit: &[u32],
    size: I,
    pieces: usize,
    minimum: usize,
    seed: u32,
) -> Result<Vec<Vec<u32>>, &'static str> {
    let limit = pieces.min((hit.len() / minimum).max(1));
    let stride = size.y as u32;
    let plane = stride * size.x as u32;
    let mut owners = vec![AIR; size.volume_u64() as usize];
    let mut sites = vec![hit[hash(seed) as usize % hit.len()]];
    let mut queue = Vec::with_capacity(hit.len());
    let mut growing = true;
    loop {
        for &i in hit {
            owners[i as usize] = FREE;
        }
        queue.clear();
        let mut counts = [0usize; MAX_PIECES];
        for (id, &i) in sites.iter().enumerate() {
            owners[i as usize] = id as u8;
            queue.push(i);
        }
        let mut cursor = 0;
        while cursor < queue.len() {
            let i = queue[cursor];
            cursor += 1;
            let id = owners[i as usize];
            counts[id as usize] += 1;
            for j in [i - 1, i + 1, i - stride, i + stride, i - plane, i + plane] {
                if owners[j as usize] == FREE {
                    owners[j as usize] = id;
                    queue.push(j);
                }
            }
        }
        let missing = hit.iter().find(|&&i| owners[i as usize] == FREE);
        if growing && sites.len() < limit {
            // Cover disconnected regions first, then take a farthest sample.
            let next = missing.or_else(|| queue.last()).ok_or("empty slice")?;
            sites.push(*next);
            continue;
        }
        if missing.is_some() {
            return Err("slice needs more connected pieces");
        }
        if sites.len() > 1 {
            if let Some(id) = counts[..sites.len()].iter().position(|&n| n < minimum) {
                // Reassign all cells after retiring a small site. Never
                // attach across a gap just to meet the piece budget.
                growing = false;
                sites.remove(id);
                continue;
            }
        }
        let mut groups = vec![Vec::new(); sites.len()];
        for &i in hit {
            groups[owners[i as usize] as usize].push(i);
        }
        return Ok(groups);
    }
}
