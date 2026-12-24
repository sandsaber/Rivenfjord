//! Label each tile separately. A seam joins labels only where two solid
//! samples share a face. An interior cut can split labels without changing
//! a single seam sample, so every changed tile must be relabelled.
use super::incremental::neighbours;
use super::{
    joint_components, touches_anchor, Box3i, SupportConfig, SupportWork, Vector3i as I,
    MAX_SUPPORT_LINKS, MAX_SUPPORT_NODES,
};
use crate::destruction::volume::{index, position, Volume, TILE};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub(crate) struct Hierarchy {
    tiles: Vec<Arc<Tile>>,
}

#[derive(Debug)]
struct Tile {
    origin: I,
    size: I,
    // Zero is air. Labels 1..=4096 fit even in a full 16³ tile.
    labels: Vec<u16>,
    rooted: Vec<bool>,
}

impl Tile {
    fn build(
        v: &Volume,
        origin: I,
        anchors: &[Box3i],
        config: SupportConfig,
        work: &mut SupportWork,
    ) -> Self {
        let size = (v.size - origin).min(I::splat(TILE));
        let n = size.volume_u64() as usize;
        work.affected += n;
        let mut labels = vec![0; n];
        let mut rooted = Vec::new();
        let mut stack = Vec::new();
        const WAIT: u16 = u16::MAX;
        for (i, label) in labels.iter_mut().enumerate() {
            if v.field[index(origin + position(i, size), v.size)] < 0 {
                *label = WAIT;
            }
        }
        for start in 0..n {
            if labels[start] != WAIT {
                continue;
            }
            let label = (rooted.len() + 1) as u16;
            let mut root = false;
            labels[start] = label;
            stack.push(start as u32);
            while let Some(i) = stack.pop() {
                root = root
                    || touches_anchor(
                        origin + position(i as usize, size),
                        1,
                        v.size,
                        anchors,
                        config,
                        None,
                    );
                neighbours(size, i, |j, _| {
                    let slot = &mut labels[j as usize];
                    if *slot == WAIT {
                        *slot = label;
                        stack.push(j);
                    }
                });
            }
            rooted.push(root);
        }
        Self {
            origin,
            size,
            labels,
            rooted,
        }
    }
}

impl Hierarchy {
    pub(super) fn empty(&self) -> bool {
        self.tiles.is_empty()
    }

    pub(super) fn resolve(
        &mut self,
        v: &Volume,
        anchors: &[Box3i],
        config: SupportConfig,
        changes: &[u32],
        work: &mut SupportWork,
    ) -> Option<Vec<u32>> {
        let grid = (v.size + I::splat(TILE - 1)) / TILE;
        let n = grid.volume_u64() as usize;
        let bake = |i, work: &mut SupportWork| {
            Arc::new(Tile::build(
                v,
                position(i, grid) * TILE,
                anchors,
                config,
                work,
            ))
        };
        if work.cold {
            self.tiles = (0..n).map(|i| bake(i, work)).collect();
        } else {
            let mut dirty = vec![false; n];
            for &i in changes {
                dirty[index(position(i as usize, v.size) / TILE, grid)] = true;
            }
            for (i, changed) in dirty.into_iter().enumerate() {
                if changed {
                    self.tiles[i] = bake(i, work);
                }
            }
        }

        let mut owners = Vec::new();
        let mut bases = Vec::with_capacity(n);
        work.parent_bytes = 0;
        for (i, tile) in self.tiles.iter().enumerate() {
            work.parent_bytes += tile.labels.len() * 2 + tile.rooted.len();
            bases.push(owners.len());
            if owners.len() + tile.rooted.len() > MAX_SUPPORT_NODES {
                return None;
            }
            owners.extend((0..tile.rooted.len()).map(|local| (i, local)));
        }
        if owners.is_empty() {
            return Some(Vec::new());
        }
        let mut edges = Vec::new();
        for (i, tile) in self.tiles.iter().enumerate() {
            if tile.rooted.is_empty() {
                continue;
            }
            let cell = position(i, grid);
            for axis in 0..3 {
                if cell[axis] + 1 == grid[axis] {
                    continue;
                }
                let mut other = cell;
                other[axis] += 1;
                let j = index(other, grid);
                let next = &self.tiles[j];
                if next.rooted.is_empty() {
                    continue;
                }
                let mut face = tile.size;
                face[axis] = 1;
                for p in Box3i::new(I::zero(), face).iter_cells_zxy() {
                    let mut q = p;
                    q[axis] = tile.size[axis] - 1;
                    work.neighbour_checks += 1;
                    let a = tile.labels[index(q, tile.size)] as usize;
                    let b = next.labels[index(p, next.size)] as usize;
                    if a != 0 && b != 0 {
                        if edges.len() >= MAX_SUPPORT_LINKS {
                            return None;
                        }
                        edges.push((bases[i] + a - 1, bases[j] + b - 1));
                    }
                }
            }
        }
        edges.sort_unstable();
        edges.dedup();
        let mut free = vec![false; owners.len()];
        for group in joint_components(owners.len(), &edges, &[]).ok()? {
            if group.iter().any(|&id| {
                let (i, k) = owners[id];
                self.tiles[i].rooted[k]
            }) {
                continue;
            }
            for id in group {
                free[id] = true;
            }
        }
        let mut seeds = Vec::new();
        for (i, tile) in self.tiles.iter().enumerate() {
            let flags = &free[bases[i]..bases[i] + tile.rooted.len()];
            if !flags.contains(&true) {
                continue;
            }
            for (j, &label) in tile.labels.iter().enumerate() {
                if label != 0 && flags[label as usize - 1] {
                    seeds.push(index(tile.origin + position(j, tile.size), v.size) as u32);
                }
            }
        }
        seeds.sort_unstable();
        Some(seeds)
    }
}
