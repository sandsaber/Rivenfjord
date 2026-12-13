//! Palette edits on a resident object with optional mesher padding.
use crate::math::{Vector3f, Vector3i};
use crate::storage::{ChannelId, VoxelBuffer};

/// Fill empty cells with a palette index, or erase occupied cells with zero.
/// The center and returned positions are relative to the unpadded interior.
/// Report only changes, in Z-X-Y order for deterministic save deltas.
///
/// The visit budget applies to the clipped bounding box. Validate it before
/// the first write so callers can retry with a smaller brush.
pub fn edit_color_sphere(
    buffer: &mut VoxelBuffer,
    center: Vector3f,
    radius: f64,
    color: u8,
    padding: i32,
    max_visits: u64,
) -> Result<Vec<Vector3i>, &'static str> {
    if ![center.x, center.y, center.z]
        .into_iter()
        .all(f32::is_finite)
        || !radius.is_finite()
        || radius <= 0.0
        || radius > f64::from(f32::MAX)
    {
        return Err("expected a finite center and positive radius in voxel units");
    }
    let size = buffer.size();
    if padding < 0 || padding > size.x.min(size.y).min(size.z) / 2 {
        return Err("padding exceeds the buffer interior");
    }
    let interior = size - Vector3i::splat(2 * padding);
    let (lo, hi) = super::ops::sphere_bounds(center, radius as f32, interior);
    if hi.x <= lo.x || hi.y <= lo.y || hi.z <= lo.z {
        return Ok(Vec::new());
    }
    let span = hi - lo;
    if span.x as u64 * span.y as u64 * span.z as u64 > max_visits {
        return Err("brush exceeds the voxel visit limit");
    }

    let channel = ChannelId::Color.index();
    let mut changes = Vec::new();
    let radius_squared = radius * radius;
    for z in lo.z..hi.z {
        let dz = z as f32 + 0.5 - center.z;
        for x in lo.x..hi.x {
            let dx = x as f32 + 0.5 - center.x;
            for y in lo.y..hi.y {
                let dy = y as f32 + 0.5 - center.y;
                // Godot Vector3 uses single precision, while GDScript's radius is a float64.
                if f64::from(dx * dx + dy * dy + dz * dz) > radius_squared {
                    continue;
                }
                let cell = Vector3i::new(x, y, z);
                let p = cell + Vector3i::splat(padding);
                let air = buffer.get_voxel(p.x, p.y, p.z, channel) == 0;
                if air == (color != 0) {
                    buffer.set_voxel(color.into(), p.x, p.y, p.z, channel);
                    changes.push(cell);
                }
            }
        }
    }
    Ok(changes)
}
