//! Dense reference for the compute surface pass. Y varies fastest.
pub const MAX_SIDE: usize = 128;

/// A zero material is air. Missing neighbours outside this cube are air.
/// Bits 0..5 denote -Y, +Y, -X, +X, -Z, +Z respectively.
pub fn face_masks(materials: &[i32], n: usize, masks: &mut [i32]) -> bool {
    if !(1..=MAX_SIDE).contains(&n) || materials.len() != n.pow(3) || masks.len() != materials.len()
    {
        return false;
    }
    let plane = n * n;
    for z in 0..n {
        for x in 0..n {
            let start = z * plane + x * n;
            for y in 0..n {
                let i = start + y;
                masks[i] = mask_at(materials, n, x, y, z);
            }
        }
    }
    true
}

#[inline]
pub(crate) fn mask_at(materials: &[i32], n: usize, x: usize, y: usize, z: usize) -> i32 {
    let plane = n * n;
    let i = z * plane + x * n + y;
    if materials[i] == 0 {
        0
    } else {
        i32::from(y == 0 || materials[i - 1] == 0)
            | (i32::from(y + 1 == n || materials[i + 1] == 0) << 1)
            | (i32::from(x == 0 || materials[i - n] == 0) << 2)
            | (i32::from(x + 1 == n || materials[i + n] == 0) << 3)
            | (i32::from(z == 0 || materials[i - plane] == 0) << 4)
            | (i32::from(z + 1 == n || materials[i + plane] == 0) << 5)
    }
}

/// Emit one unit +Z quad per exposed face, in cell and face order.
/// Each record contains three rows of a 3D transform, then the cell
/// index, face index, material and side length as exact float integers.
pub fn face_instances(materials: &[i32], n: usize) -> Option<Vec<f32>> {
    if !(1..=MAX_SIDE).contains(&n) || materials.len() != n.pow(3) {
        return None;
    }
    let mut masks = vec![0; materials.len()];
    if !face_masks(materials, n, &mut masks) {
        return None;
    }
    emit_instances(materials, n, &masks)
}

pub(crate) fn emit_instances(materials: &[i32], n: usize, masks: &[i32]) -> Option<Vec<f32>> {
    let count = masks.iter().map(|m| m.count_ones() as usize).sum::<usize>();
    if count > 524_288 {
        return None;
    }
    let mut result = Vec::with_capacity(count * 16);
    for (i, &mask) in masks.iter().enumerate() {
        if mask == 0 {
            continue;
        }
        let material = materials[i];
        if material.unsigned_abs() > 1 << 24 {
            return None;
        }
        for face in 0..6 {
            if mask & (1 << face) != 0 {
                result.extend_from_slice(&face_record(i, face, material, n));
            }
        }
    }
    Some(result)
}

/// MultiMesh transform followed by the cell, direction, palette and grid side.
pub(crate) fn face_record(i: usize, face: usize, material: i32, n: usize) -> [f32; 16] {
    let center = [
        (i / n % n) as f32 + 0.5,
        (i % n) as f32 + 0.5,
        (i / (n * n)) as f32 + 0.5,
    ];
    let axis = [1, 0, 2][face / 2];
    let sign = if face.is_multiple_of(2) { -1. } else { 1. };
    let mut row = [0.; 16];
    row[((axis + 1) % 3) * 4] = 1.;
    row[((axis + 2) % 3) * 4 + 1] = sign;
    row[axis * 4 + 2] = sign;
    for k in 0..3 {
        row[k * 4 + 3] = center[k] + row[k * 4 + 2] * 0.5;
    }
    row[12..].copy_from_slice(&[i as f32, face as f32, material as f32, n as f32]);
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quads_close_the_cube_and_face_outwards() {
        let faces = face_instances(&[9], 1).unwrap();
        assert_eq!(faces.len(), 6 * 16);
        for (f, r) in faces.chunks_exact(16).enumerate() {
            assert_eq!(r[12..], [0., f as f32, 9., 1.]);
            for k in 0..3 {
                let j = ((k + 1) % 3) * 4;
                let l = ((k + 2) % 3) * 4;
                assert_eq!(r[j] * r[l + 1] - r[l] * r[j + 1], r[k * 4 + 2]);
                assert_eq!(r[k * 4 + 3], 0.5 + r[k * 4 + 2] * 0.5);
            }
            assert_eq!(
                r[[1, 0, 2][f / 2] * 4 + 2],
                if f % 2 == 0 { -1. } else { 1. }
            );
        }
        let pair = face_instances(&[2, 3, 0, 0, 0, 0, 0, 0], 2).unwrap();
        assert_eq!(pair.len(), 10 * 16);
        for r in pair.chunks_exact(16) {
            assert_ne!(r[13], 1. - r[12]);
        }
        assert!(face_instances(&[0], 1).unwrap().is_empty());
        assert!(face_instances(&[i32::MIN], 1).is_none());
        assert!(face_instances(&[1], 0).is_none());
        let stripes: Vec<_> = (0..128 * 128 * 128).map(|i| i % 2).collect();
        assert!(face_instances(&stripes, 128).is_none());
    }

    #[test]
    fn cube_edges_do_not_wrap_and_only_air_exposes_a_face() {
        let mut field = [1; 27];
        field[13] = -3;
        let mut masks = [0; 27];
        assert!(face_masks(&field, 3, &mut masks));
        assert_eq!(masks[0], 21);
        assert_eq!(masks[26], 42);
        assert_eq!(masks[13], 0);
        assert_eq!(masks.iter().map(|m| m.count_ones()).sum::<u32>(), 54);
        field[13] = 0;
        assert!(face_masks(&field, 3, &mut masks));
        for (i, bit) in [(12, 2), (14, 1), (10, 8), (16, 4), (4, 32), (22, 16)] {
            assert_ne!(masks[i] & bit, 0);
        }
        assert_eq!(masks[13], 0);
        assert_eq!(masks.iter().map(|m| m.count_ones()).sum::<u32>(), 60);
    }

    #[test]
    fn invalid_shapes_leave_the_output_alone() {
        let mut out = [7];
        assert!(!face_masks(&[], 0, &mut out));
        assert!(!face_masks(&[1], usize::MAX, &mut out));
        assert!(!face_masks(&[1; 8], 2, &mut out));
        assert!(!face_masks(&[], 1, &mut out));
        assert_eq!(out, [7]);
        assert!(face_masks(&[4], 1, &mut out));
        assert_eq!(out, [63]);
    }
}
