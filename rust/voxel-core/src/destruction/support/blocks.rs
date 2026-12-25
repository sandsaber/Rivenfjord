//! Exact, non-overlapping convex cells shared by support and collision.
//! Never reuse a contact skin or a coarsened collider for connectivity.
use super::{finish_islands, joint_components, validate, Island, Run, SupportConfig};
use crate::destruction::{
    debris::greedy,
    volume::{index, Volume},
};
use crate::math::{Box3i, Vector3i};
use std::sync::Arc;

// Limit the graph even for adversarial checkerboards. The caller falls
// back to the original run flood without modifying the field.
const LIMIT: usize = 1024;

fn bonds(size: Vector3i, cells: &[Box3i]) -> Vec<(usize, usize)> {
    let mut links = Vec::new();
    for axis in 0..3 {
        let mut ends = vec![Vec::new(); size[axis] as usize + 1];
        for (i, b) in cells.iter().enumerate() {
            ends[(b.position[axis] + b.size[axis]) as usize].push(i);
        }
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        for (i, b) in cells.iter().enumerate() {
            for &j in &ends[b.position[axis] as usize] {
                let a = cells[j];
                // Positive area on both tangents. A corner or an edge
                // alone cannot connect six-neighbour voxel components.
                let overlaps = |d: usize| {
                    a.position[d] < b.position[d] + b.size[d]
                        && b.position[d] < a.position[d] + a.size[d]
                };
                if overlaps(u) && overlaps(v) {
                    links.push((i.min(j), i.max(j)));
                }
            }
        }
    }
    links.sort_unstable();
    links
}

fn anchored(cell: Box3i, size: Vector3i, anchors: &[Box3i], config: SupportConfig) -> bool {
    (0..3).any(|axis| {
        let faces = config.faces >> (2 * axis);
        (faces & 1 != 0 && cell.position[axis] <= config.padding)
            || (faces & 2 != 0
                && cell.position[axis] + cell.size[axis] >= size[axis] - config.padding)
    }) || anchors.iter().any(|a| a.intersects(&cell))
}

impl Volume {
    pub(in crate::destruction) fn detach_blocks(
        &mut self,
        anchors: &[Box3i],
        config: SupportConfig,
    ) -> Result<Option<Vec<Volume>>, &'static str> {
        let size = self.size;
        let len = size.volume_u64() as usize;
        validate(size, len, anchors, config).map_err(|_| "invalid support parameters")?;
        let mut mask = Vec::new();
        let cells = if let Some(cells) = &self.field.blocks {
            Arc::clone(cells)
        } else {
            mask = self.field.occupancy();
            let Some(cells) = greedy(&mut mask, size, LIMIT) else {
                return Ok(None);
            };
            Arc::new(cells)
        };
        if cells.is_empty() {
            self.field.blocks = Some(cells);
            return Ok(Some(Vec::new()));
        }
        let groups = joint_components(cells.len(), &bonds(size, &cells), &[])
            .map_err(|_| "invalid block graph")?;
        let mut runs = Vec::new();
        let mut islands = Vec::new();
        let mut retained = 0;
        // Greedy seeds and component IDs both follow storage order.
        // Expand only loose components into the existing fragment policy.
        for group in groups {
            let count = group
                .iter()
                .map(|&i| cells[i].size.volume_u64() as usize)
                .sum::<usize>();
            if !config.keep_largest
                && group
                    .iter()
                    .any(|&i| anchored(cells[i], size, anchors, config))
            {
                retained += count;
                continue;
            }
            let first = runs.len() as u32;
            for i in group {
                let b = cells[i];
                let lo = b.position;
                let hi = lo + b.size;
                for z in lo.z..hi.z {
                    for x in lo.x..hi.x {
                        let start = index(Vector3i::new(x, lo.y, z), size) as u32;
                        runs.push(Run {
                            start,
                            end: start + b.size.y as u32,
                        });
                    }
                }
            }
            islands.push(Island {
                first,
                end: runs.len() as u32,
                samples: count as u32,
            });
        }
        let report = finish_islands(size, config, false, &runs, islands, retained)
            .map_err(|_| "invalid block support")?;
        if report.fragments.is_empty() {
            self.field.blocks = Some(cells);
            return Ok(Some(Vec::new()));
        }
        let parts: Vec<_> = report
            .fragments
            .iter()
            .map(|f| (f.bounds, f.indices.as_slice()))
            .collect();
        // Greedy consumed the occupancy mask. A reused partition needs a
        // fresh mask only if something actually detaches.
        mask.resize(len, 0);
        let mut children = self.extract(&parts, &mut mask, false)?;
        // A connected box belongs to one owner. Reuse the scratch mask for
        // the up to 256 child IDs; the parent is identified by its sign.
        for (id, (_, indices)) in parts.iter().enumerate() {
            for &i in *indices {
                mask[i as usize] = id as u8;
            }
        }
        let mut parent = Vec::new();
        let mut crops = vec![Vec::new(); children.len()];
        for &b in cells.iter() {
            let i = index(b.position, size);
            if self.field[i] < 0 {
                parent.push(b);
            } else {
                let id = mask[i] as usize;
                let offset = children[id].offset - self.offset;
                crops[id].push(Box3i::new(b.position - offset, b.size));
            }
        }
        self.field.blocks = Some(Arc::new(parent));
        for (child, crop) in children.iter_mut().zip(crops) {
            child.support_mode = super::super::volume::SupportMode::Blocks;
            child.field.blocks = Some(Arc::new(crop));
        }
        Ok(Some(children))
    }
}
