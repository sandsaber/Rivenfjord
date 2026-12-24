//! Coordinate an opaque colour mesh, its collision surface and a complete
//! floor-supported object. The padded border occludes faces but carries no load.
use super::journal::{region, Journal, ALL, FINISH, MATERIAL, MAX_INPUTS, OCCUPANCY, STATE};
use crate::destruction::support::{analyze_occupancy, SupportConfig};
use crate::math::{Box3i, Vector3i};
use crate::storage::{ChannelId, VoxelBuffer};

pub const MESH: u8 = 1;
pub const COLLIDER: u8 = 2;
pub const SUPPORT: u8 = 4;
pub const FULL: u8 = MESH | COLLIDER | SUPPORT;

#[derive(Debug)]
pub struct Plan {
    pub ticket: i64,
    pub cursor: i64,
    pub work: u8,
}

impl Journal {
    /// One slot owns all three outputs for this fixed padded box. Pass -1 on
    /// first use or after replacing the buffer. Advance the cursor only when
    /// accept succeeds and every selected result is installed in one owner turn.
    pub fn plan_patch(
        &mut self,
        slot: i64,
        cursor: i64,
        origin: [i32; 3],
        size: [i32; 3],
    ) -> Option<Plan> {
        if cursor < -1 || cursor > self.sequence() || size.iter().any(|&s| s < 3) {
            return None;
        }
        let mut last = origin;
        let mut count = 1usize;
        let lo = region(origin);
        for k in 0..3 {
            last[k] = origin[k].checked_add(size[k] - 1)?;
            count = count.checked_mul((last[k].div_euclid(16) - lo[k] + 1) as usize)?;
            if count > MAX_INPUTS {
                return None;
            }
        }
        let hi = region(last);
        let mut work = 0;
        if let Some(events) = self.since(cursor) {
            for event in events {
                if event.changes.is_empty() {
                    // Residency events discard the previous lifetime, including
                    // absent neighbours. There is no cell diff to replay.
                    if event
                        .updates
                        .iter()
                        .any(|u| (0..3).all(|k| (lo[k]..=hi[k]).contains(&u.region[k])))
                    {
                        work = FULL;
                    }
                }
                for change in &event.changes {
                    let p = change.cell;
                    if !(0..3).all(|k| (origin[k]..=last[k]).contains(&p[k])) {
                        continue;
                    }
                    if change.mask & (OCCUPANCY | FINISH | MATERIAL) != 0 {
                        work |= MESH;
                    }
                    if change.mask & OCCUPANCY != 0 {
                        work |= COLLIDER;
                    }
                    if change.mask & (OCCUPANCY | MATERIAL | STATE) != 0
                        && (0..3).all(|k| origin[k] < p[k] && p[k] < last[k])
                    {
                        work |= SUPPORT;
                    }
                    if work == FULL {
                        break;
                    }
                }
                if work == FULL {
                    break;
                }
            }
        } else {
            // The caller owns a current buffer, so a history gap costs a full rebuild.
            work = FULL;
        }
        let mut reads = Vec::with_capacity(count);
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    reads.push(([x, y, z], ALL));
                }
            }
        }
        Some(Plan {
            ticket: self.request(slot, &reads)?,
            cursor: self.sequence(),
            work,
        })
    }
}

/// Return anchored cells, free cells and the number of free islands. Report
/// detachment without removing material. The caller owns the handoff.
pub fn floor_support(buffer: &VoxelBuffer) -> Option<[usize; 3]> {
    let size = buffer.size() - Vector3i::splat(2);
    if size.x <= 0 || size.y <= 0 || size.z <= 0 {
        return None;
    }
    let mut solids = 0;
    let (report, _) = analyze_occupancy(
        size,
        size.volume_u64() as usize,
        &[],
        SupportConfig::default(),
        || {
            Box3i::new(Vector3i::splat(1), size)
                .iter_cells_zxy()
                .map(|p| {
                    let occupied = buffer.get_voxel(p.x, p.y, p.z, ChannelId::Color.index()) != 0;
                    solids += usize::from(occupied);
                    u8::from(occupied)
                })
                .collect()
        },
    )
    .ok()?;
    Some([
        report.retained_samples,
        solids - report.retained_samples,
        report.detached_islands,
    ])
}
