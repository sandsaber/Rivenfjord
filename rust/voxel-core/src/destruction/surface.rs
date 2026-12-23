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
                masks[i] = if materials[i] == 0 {
                    0
                } else {
                    i32::from(y == 0 || materials[i - 1] == 0)
                        | (i32::from(y + 1 == n || materials[i + 1] == 0) << 1)
                        | (i32::from(x == 0 || materials[i - n] == 0) << 2)
                        | (i32::from(x + 1 == n || materials[i + n] == 0) << 3)
                        | (i32::from(z == 0 || materials[i - plane] == 0) << 4)
                        | (i32::from(z + 1 == n || materials[i + plane] == 0) << 5)
                };
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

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
