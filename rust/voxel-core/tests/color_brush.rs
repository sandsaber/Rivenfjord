use voxel_core::edition::color_brush::edit_color_sphere;
use voxel_core::math::{Vector3f, Vector3i};
use voxel_core::storage::{ChannelId, VoxelBuffer};

const COLOR: usize = ChannelId::Color.index();

#[test]
fn clipped_strokes_match_a_full_scan_in_save_order() {
    let size = Vector3i::new(8, 7, 9);
    let mut buffer = VoxelBuffer::with_size(size);
    buffer.fill(99, COLOR);
    for z in 1..8 {
        for x in 1..7 {
            for y in 1..6 {
                buffer.set_voxel(if y == 3 { 7 } else { 0 }, x, y, z, COLOR);
            }
        }
    }
    let mut expected = buffer.copy_to_owned();
    for (center, radius, value) in [
        (Vector3f::new(3.5, 2.5, 4.5), 1.0, 3),
        (Vector3f::new(3.5, 2.5, 4.5), 1.0, 4),
        (Vector3f::new(-0.2, 1.2, 3.8), 3.75, 12),
        (Vector3f::new(5.9, 3.3, 5.5), 4.1, 0),
        (Vector3f::splat(1.0), 100.0, 0),
        (Vector3f::splat(1.0), 100.0, 255),
    ] {
        let mut delta = Vec::new();
        for z in 0..7 {
            for x in 0..6 {
                for y in 0..5 {
                    let distance = (x as f32 + 0.5 - center.x).powi(2)
                        + (y as f32 + 0.5 - center.y).powi(2)
                        + (z as f32 + 0.5 - center.z).powi(2);
                    let old = expected.get_voxel(x + 1, y + 1, z + 1, COLOR);
                    if f64::from(distance) <= radius * radius && (old == 0) == (value != 0) {
                        expected.set_voxel(value.into(), x + 1, y + 1, z + 1, COLOR);
                        delta.push(Vector3i::new(x, y, z));
                    }
                }
            }
        }
        let actual = edit_color_sphere(&mut buffer, center, radius, value, 1, 210).unwrap();
        assert_eq!(actual, delta);
        for z in 0..size.z {
            for x in 0..size.x {
                for y in 0..size.y {
                    assert_eq!(
                        buffer.get_voxel(x, y, z, COLOR),
                        expected.get_voxel(x, y, z, COLOR)
                    );
                }
            }
        }
    }
}

#[test]
fn rejects_invalid_or_over_budget_strokes_before_mutation() {
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(6));
    let center = Vector3f::splat(2.0);
    for (position, radius, padding, budget) in [
        (center, 4.0, 1, 63),
        (center, 1.0, -1, 100),
        (center, 1.0, i32::MAX, 100),
        (center, 0.0, 1, 100),
        (center, f64::INFINITY, 1, 100),
        (Vector3f::splat(f32::NAN), 1.0, 1, 100),
    ] {
        assert!(edit_color_sphere(&mut buffer, position, radius, 1, padding, budget).is_err());
    }
    for far in [f32::MAX, f32::MIN] {
        assert!(
            edit_color_sphere(&mut buffer, Vector3f::splat(far), 2.0, 1, 1, 0)
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(
        edit_color_sphere(&mut buffer, center, 4.0, 1, 1, 64)
            .unwrap()
            .len(),
        64
    );
}
