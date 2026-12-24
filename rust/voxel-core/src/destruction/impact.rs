//! Transfer the actual material under a contact into independently editable
//! pieces. Structural support is resolved separately on the remaining field.
use super::volume::{index, position, Brush, Volume, GUARD};
use crate::math::{
    conv::{ceil_to_int, floor_to_int, vec3i_to_vec3f as float},
    vector3::math as v,
    Box3i, Vector3f, Vector3i,
};

pub(super) const MAX_PIECES: usize = 16;

impl Volume {
    /// Fracture a rough-edged capsule in model metres. A point impact uses
    /// identical endpoints. Every displaced solid sample belongs to exactly
    /// one crop. A miss or a refused request leaves the parent untouched.
    pub fn impact(
        &mut self,
        center: Vector3f,
        end: Vector3f,
        radius: f32,
        pieces: usize,
        min_samples: usize,
    ) -> Result<Vec<Volume>, &'static str> {
        self.impact_with_ground(center, end, radius, pieces, min_samples, None)
    }

    /// Preserve material embedded in the current terrain when making chips.
    pub fn impact_with_ground(
        &mut self,
        center: Vector3f,
        end: Vector3f,
        radius: f32,
        pieces: usize,
        min_samples: usize,
        ground: Option<&super::ground::GroundContact>,
    ) -> Result<Vec<Volume>, &'static str> {
        self.patterned_impact(center, end, radius, pieces, min_samples, ground, None)
    }

    /// The caller supplies the same stable piece seed for a crop and its
    /// source. The hit capsule and energy limit still bound every removal.
    #[allow(clippy::too_many_arguments)]
    pub fn patterned_impact(
        &mut self,
        center: Vector3f,
        end: Vector3f,
        radius: f32,
        pieces: usize,
        min_samples: usize,
        ground: Option<&super::ground::GroundContact>,
        pattern: Option<(u32, u8)>,
    ) -> Result<Vec<Volume>, &'static str> {
        if pattern.is_some_and(|(_, id)| self.catalogue.key(id).is_none()) {
            return Err("invalid impact substrate");
        }
        if let Some(ground) = ground {
            ground.check(self)?;
        }
        if !(1..=MAX_PIECES).contains(&pieces) || min_samples == 0 {
            return Err("invalid impact piece budget");
        }
        let brush = Brush::Capsule { end, radius };
        let (min, max) = brush.bounds(center)?;
        let pitch = self.base.pitch;
        let origin = self.origin();
        let guard = Vector3i::splat(GUARD);
        let lo = floor_to_int((min - origin) / pitch).max(guard);
        let hi = ceil_to_int((max - origin) / pitch).min(self.size - guard);
        if (0..3).any(|axis| hi[axis] <= lo[axis]) {
            return Ok(Vec::new());
        }

        let mut hit = Vec::new();
        // Keep a coherent broken rim in the source grid, even for later
        // impacts on cropped pieces. Never reach outside the requested shape.
        let roughness = (pitch * 1.5).min(radius * 0.22);
        for p in Box3i::from_min_max(lo, hi).iter_cells_zxy() {
            let i = index(p, self.size);
            if self.field[i] >= 0 {
                continue;
            }
            let d = brush.distance(origin + float(p) * pitch, center, pitch);
            if d >= 0. {
                continue;
            }
            let cell = p + self.offset;
            let resistance = if let Some((seed, base)) = pattern {
                let ink = self.field.paint(i);
                let id = if ink == 0 { base } else { ink };
                let local = 0.5 + self.bond(seed, cell, id) * 0.25;
                // Stagger the weak beds of masonry and keep metal's edge
                // more uniform. The original grid fixes the grain in crops.
                match id {
                    1 | 3 | 4 if (cell.y as u32).wrapping_add(seed).is_multiple_of(4) => {
                        local * 0.35
                    }
                    5 => 0.75 + local * 0.25,
                    _ => local,
                }
            } else {
                (hash(index(cell / 2, self.base.size) as u32) & 255) as f32 / 255.
            };
            if d < -roughness * resistance && ground.is_none_or(|g| !g.embedded(p)) {
                hit.push(i as u32);
            }
        }
        // A thin glass pane cracks outwards from the contact, through its
        // full thickness. Keep the existing split for thick glass and edges
        // where a radial sector would produce an undersized rigid shard.
        if let Some((seed, 6)) = pattern {
            let axis = (0..3).min_by_key(|&a| self.size[a]).unwrap_or(2);
            let u = (axis + 1) % 3;
            let v = (axis + 2) % 3;
            if self.size[axis] * 2 <= self.size[u].min(self.size[v])
                && hit.len() / min_samples >= pieces
            {
                let mut shards = vec![Vec::new(); pieces];
                let phase = (hash(seed) & 255) as f32 / 256.;
                for &i in &hit {
                    let p = origin + float(position(i as usize, self.size)) * pitch - center;
                    let turn = (p[v].atan2(p[u]) / std::f32::consts::TAU + phase).rem_euclid(1.);
                    let slot = ((turn * pieces as f32) as usize).min(pieces - 1);
                    shards[slot].push(i);
                }
                if shards.iter().all(|s| s.len() >= min_samples) {
                    let groups: Vec<_> = shards
                        .iter()
                        .map(|shard| {
                            let mut lo = self.size;
                            let mut hi = Vector3i::zero();
                            for &i in shard {
                                let p = position(i as usize, self.size);
                                lo = lo.min(p);
                                hi = hi.max(p);
                            }
                            (
                                Box3i::from_min_max(lo, hi + Vector3i::splat(1)),
                                shard.as_slice(),
                            )
                        })
                        .collect();
                    let mut membership = vec![0; self.size.volume_u64() as usize];
                    return self.extract(&groups, &mut membership, true);
                }
            }
        }
        self.split_samples(hit, pieces, min_samples)
    }

    pub(super) fn split_samples(
        &mut self,
        mut hit: Vec<u32>,
        pieces: usize,
        min_samples: usize,
    ) -> Result<Vec<Volume>, &'static str> {
        if hit.is_empty() {
            return Ok(Vec::new());
        }

        let pieces = pieces.min((hit.len() / min_samples).max(1));
        let mut groups = Vec::with_capacity(pieces);
        partition(&mut hit, self.size, pieces, min_samples, &mut groups);
        let mut membership = vec![0; self.size.volume_u64() as usize];
        self.extract(&groups, &mut membership, true)
    }
}

impl Volume {
    /// Use source coordinates and the part's grain even on a cropped fragment.
    pub(super) fn bond(&self, seed: u32, p: Vector3i, id: u8) -> f32 {
        let size = self.base.size;
        let mut group = p / 2;
        if self.catalogue.has_grain(id) {
            let axis = self
                .grain_axis
                .unwrap_or_else(|| v::get_longest_axis(float(size)).as_index());
            group[axis] = p[axis] / 8;
        }
        let h = hash(seed ^ (id as u32).wrapping_mul(0x9e3779b9) ^ index(group, size) as u32);
        ((h & 255) as f32 - 127.5) / 64.
    }
}

pub(super) fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Split on oblique planes across the longest dimension. Integer projection
/// and a unique lattice tie-break keep the result independent of worker order.
/// Each level partitions in place. At most four levels for sixteen parts.
fn partition<'a>(
    samples: &'a mut [u32],
    size: Vector3i,
    pieces: usize,
    minimum: usize,
    out: &mut Vec<(Box3i, &'a [u32])>,
) {
    let mut lo = size;
    let mut hi = Vector3i::zero();
    for &i in samples.iter() {
        let p = position(i as usize, size);
        lo = lo.min(p);
        hi = hi.max(p);
    }
    let bounds = Box3i::from_min_max(lo, hi + Vector3i::splat(1));
    if pieces == 1 {
        out.push((bounds, samples));
        return;
    }
    let axis = v::get_longest_axis(float(bounds.size)).as_index();
    let seed = hash(index(lo, size) as u32 ^ samples.len() as u32);
    let mut normal = [0; 3];
    normal[axis] = 256;
    normal[(axis + 1) % 3] = (seed & 255) as i32 - 128;
    normal[(axis + 2) % 3] = ((seed >> 8) & 255) as i32 - 128;
    let left = pieces / 2;
    // A perfectly balanced tree produces visibly uniform blocks. Bias the
    // cut, leaving enough samples on either side for every requested child.
    let target = samples.len() * left / pieces;
    let variation = ((seed >> 16) & 255) as i32 - 128;
    let mid = (target as i32 + variation * target as i32 / 256) as usize;
    let mid = mid.clamp(left * minimum, samples.len() - (pieces - left) * minimum);
    samples.select_nth_unstable_by_key(mid, |&i| {
        let p = position(i as usize, size);
        (p.x * normal[0] + p.y * normal[1] + p.z * normal[2], i)
    });
    let (a, b) = samples.split_at_mut(mid);
    partition(a, size, left, minimum, out);
    partition(b, size, pieces - left, minimum, out);
}
