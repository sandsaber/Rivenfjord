//! DDA voxel raycasting — Amanatides & Woo fast voxel traversal.
//!
//! Ports `util/voxel_raycast.h` (header-only, ~130 LOC C++). The algorithm
//! steps through a uniform voxel grid along a ray, calling a predicate at
//! each voxel to determine if it's a hit.
//!
//! Reference: Amanatides & Woo, "A Fast Voxel Traversal Algorithm for
//! Ray Tracing" — <cse.yorku.ca/~amana/research/grid.pdf>.

use crate::math::{Vector3f, Vector3i};

/// State snapshot passed to the raycast predicate.
#[derive(Debug, Clone, Copy)]
pub struct VoxelRaycastState {
    /// The voxel the ray just left.
    pub prev_position: Vector3i,
    /// Parametric distance at `prev_position`.
    pub prev_distance: f32,
    /// The voxel the ray just entered.
    pub position: Vector3i,
    /// Parametric distance at `position`.
    pub distance: f32,
}

/// Result of a successful voxel raycast.
#[derive(Debug, Clone, Copy)]
pub struct VoxelRaycastHit {
    pub position: Vector3i,
    pub previous_position: Vector3i,
    pub distance: f32,
    /// Face normal derived from the step direction (points back toward the ray origin).
    pub normal: Vector3i,
}

/// DDA voxel raycast. Traverses voxels from `origin` along `direction`
/// (must be normalized), up to `max_distance`. Calls `predicate` at each
/// voxel; returns `Some(hit)` on the first voxel where `predicate` returns
/// `true`, or `None` if the ray exits `max_distance` without a hit.
///
/// Matches C++ `voxel_raycast` (util/voxel_raycast.h).
pub fn voxel_raycast<P>(
    origin: Vector3f,
    direction: Vector3f,
    max_distance: f32,
    predicate: P,
) -> Option<VoxelRaycastHit>
where
    P: FnMut(&VoxelRaycastState) -> bool,
{
    let mut predicate = predicate;

    let mut hit_pos = Vector3i::zero();
    let mut step = Vector3i::zero();
    let mut tdelta = [f64::INFINITY; 3];
    let mut tcross = [f64::INFINITY; 3];
    if !max_distance.is_finite() || max_distance < 0.0 || direction == Vector3f::zero() {
        return None;
    }
    for axis in 0..3 {
        let o = f64::from(origin[axis]);
        let d = f64::from(direction[axis]);
        if !d.is_finite() || !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&o) {
            return None;
        }
        hit_pos[axis] = o.floor() as i32;
        if d == 0.0 {
            continue;
        }
        step[axis] = if d > 0.0 { 1 } else { -1 };
        // At an exact boundary the first cell lies in the ray's direction.
        if d < 0.0 && o == o.floor() {
            hit_pos[axis] = hit_pos[axis].checked_sub(1)?;
        }
        let edge = f64::from(hit_pos[axis]) + if d > 0.0 { 1.0 } else { 0.0 };
        tdelta[axis] = d.abs().recip();
        tcross[axis] = (edge - o) / d;
    }

    let mut t = 0.0f32;
    loop {
        // Preserve the original tie break (Z before Y before X).
        let xy = if tcross[0] < tcross[1] { 0 } else { 1 };
        let axis = if tcross[xy] < tcross[2] { xy } else { 2 };
        if tcross[axis] > f64::from(max_distance) {
            return None;
        }
        let prev_pos = hit_pos;
        let t_prev = t;
        hit_pos[axis] = hit_pos[axis].checked_add(step[axis])?;
        t = tcross[axis] as f32;
        tcross[axis] += tdelta[axis];
        let mut normal = Vector3i::zero();
        normal[axis] = -step[axis];

        let state = VoxelRaycastState {
            prev_position: prev_pos,
            prev_distance: t_prev,
            position: hit_pos,
            distance: t,
        };

        if predicate(&state) {
            return Some(VoxelRaycastHit {
                position: hit_pos,
                previous_position: prev_pos,
                distance: t,
                normal,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_rays_before_visiting_a_cell() {
        let zero = Vector3f::zero();
        let x = Vector3f::new(1.0, 0.0, 0.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for (origin, dir, limit) in [
                (zero, x, bad),
                (Vector3f::splat(bad), x, 10.0),
                (zero, Vector3f::splat(bad), 10.0),
                (zero, zero, 1.0),
                (Vector3f::splat(i32::MIN as f32), -x, 1.0),
            ] {
                assert!(voxel_raycast(origin, dir, limit, |_| panic!("invalid ray")).is_none());
            }
        }
    }

    #[test]
    fn large_origin_keeps_unit_crossings() {
        let origin = Vector3f::new(33_554_432.0, 0.0, 0.0);
        let hit = voxel_raycast(origin, Vector3f::new(1.0, 0.0, 0.0), 2.0, |_| true).unwrap();
        assert_eq!((hit.position.x, hit.distance), (33_554_433, 1.0));
    }

    #[test]
    fn raycast_hits_solid_voxel_along_x() {
        // Ray from (0.5, 0.5, 0.5) along +X. Voxels 1,0,0 should be solid.
        let hit = voxel_raycast(
            Vector3f::new(0.5, 0.5, 0.5),
            Vector3f::new(1.0, 0.0, 0.0),
            100.0,
            |s| s.position == Vector3i::new(3, 0, 0),
        );
        assert!(hit.is_some(), "should hit voxel (3,0,0)");
        let h = hit.unwrap();
        assert_eq!(h.position, Vector3i::new(3, 0, 0));
        assert_eq!(h.previous_position, Vector3i::new(2, 0, 0));
        assert_eq!(h.normal, Vector3i::new(-1, 0, 0));
    }

    #[test]
    fn raycast_returns_none_when_no_hit() {
        let hit = voxel_raycast(
            Vector3f::new(0.5, 0.5, 0.5),
            Vector3f::new(1.0, 0.0, 0.0),
            5.0,
            |_| false, // No solid voxels
        );
        assert!(hit.is_none(), "should return None");
    }

    #[test]
    fn raycast_traverses_diagonal() {
        // Ray from origin along (1,1,1)/sqrt(3). Should hit voxel (2,2,2).
        let dir = Vector3f::new(1.0, 1.0, 1.0);
        let len = (dir.x * dir.x + dir.y * dir.y + dir.z * dir.z).sqrt();
        let ndir = Vector3f::new(dir.x / len, dir.y / len, dir.z / len);

        let hit = voxel_raycast(Vector3f::new(0.5, 0.5, 0.5), ndir, 100.0, |s| {
            s.position.x >= 2 && s.position.y >= 2 && s.position.z >= 2
        });
        assert!(hit.is_some(), "should hit diagonal voxel");
        let h = hit.unwrap();
        assert!(h.position.x >= 2 && h.position.y >= 2 && h.position.z >= 2);
    }

    #[test]
    fn raycast_negative_direction() {
        // Ray from (5.5, 0.5, 0.5) along -X. Should hit voxel (1,0,0).
        let hit = voxel_raycast(
            Vector3f::new(5.5, 0.5, 0.5),
            Vector3f::new(-1.0, 0.0, 0.0),
            100.0,
            |s| s.position == Vector3i::new(1, 0, 0),
        );
        assert!(hit.is_some());
        let h = hit.unwrap();
        assert_eq!(h.position, Vector3i::new(1, 0, 0));
        assert_eq!(h.normal, Vector3i::new(1, 0, 0)); // normal points +X (back toward origin)
    }
}
