//! Compound box colliders for editable rigid bodies. Box limits affect only
//! contact resolution. Mass properties always use the full occupied field.
use super::field::Field;
use super::support::{analyze_occupancy, SupportConfig};
use super::volume::{index, position, Volume, MAX_AXIS};
use crate::math::{conv::vec3i_to_vec3f as float, vector3::math as v, Box3i, Vector3f, Vector3i};

#[derive(Default, Debug)]
pub struct MassBoxes {
    /// Local bounding corners in metres.
    pub boxes: Vec<(Vector3f, Vector3f)>,
    pub center: Vector3f,
    /// Diagonal of the inertia tensor about the mass center for unit mass,
    /// in object axes. Multiply by the body mass before handing it to Godot.
    pub inertia: Vector3f,
}

impl Volume {
    /// Compact impact pieces can use a single convex contact shape to
    /// prevent adjacent voxel steps from locking together. Leave a small
    /// contact skin, capped at one quarter of a cell. Thin or sparse crops
    /// retain compound boxes so a large opening does not get filled in.
    pub fn impact_hull(&self, props: &MassBoxes) -> Vec<Vector3f> {
        let span = self.size - Vector3i::splat(super::volume::GUARD * 2);
        if !self.fragment
            || props.boxes.len() <= 1
            || span.x.min(span.y).min(span.z) < 2
            || self.size.volume_u64() > 65_536
            || self.solid_count() * 5 < span.volume_u64() as usize
            || !self.is_compact()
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

    fn is_compact(&self) -> bool {
        let mask = self.field.occupancy();
        if has_gap(&mask, self.size) {
            return false;
        }
        // Reject multiple islands even when they share no grid lines.
        let config = SupportConfig {
            faces: 0,
            max_fragments: 0,
            ..Default::default()
        };
        analyze_occupancy(self.size, mask.len(), &[], config, || mask)
            .is_ok_and(|(report, _)| report.detached_islands == 1)
    }

    /// Greedily merge occupied sample cells in Y, X, Z order. If the exact
    /// compound exceeds the budget, retry with successively coarser occupancy
    /// and trim each box to its original samples. This can bridge small gaps
    /// but never discards material or expands beyond the occupied bounds.
    pub fn mass_boxes(&self, budget: usize) -> MassBoxes {
        decompose(
            &self.field,
            self.size,
            self.origin(),
            self.base.pitch,
            budget.clamp(1, 256),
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
    let mean = sum.map(|v| v as f64 / count as f64);
    // Each sample is a uniform cube. Its own variance per axis is pitch²/12.
    let [xx, yy, zz] = [0, 1, 2].map(|i| {
        ((squares[i] as f64 / count as f64 - mean[i] * mean[i] + 1.0 / 12.0)
            * f64::from(pitch).powi(2)) as f32
    });
    let center = origin + Vector3f::new(mean[0] as f32, mean[1] as f32, mean[2] as f32) * pitch;
    let inertia = Vector3f::new(yy + zz, xx + zz, xx + yy);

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
    MassBoxes {
        boxes,
        center,
        inertia,
    }
}

fn greedy(mask: &mut [u8], size: Vector3i, budget: usize) -> Option<Vec<Box3i>> {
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
            &Arc::new(sdf.to_vec()),
            sdf.iter().filter(|d| **d < 0).count(),
        );
        super::decompose(&field, size, origin, pitch, budget)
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
