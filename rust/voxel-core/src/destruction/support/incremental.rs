//! A supported voxel needs one path to an anchor. Store a direction to
//! its parent. After deletions, only descendants of removed parents can
//! have lost their paths. Reattach them from intact neighbours or anchors.
use super::super::volume::{position, Volume};
use super::{flood, touches_anchor, validate, Box3i, SupportConfig, Vector3i};
use std::sync::Arc;

const AIR: u8 = 0;
const WAIT: u8 = 1;
const ROOT: u8 = 2;
const PARENT: u8 = 3;
const PAGE: usize = 4096;
// Bound the journal even if many strokes arrive before one publication.
const MAX_FLIPS: usize = 65536;

#[derive(Clone, Copy, Debug, Default)]
pub struct SupportWork {
    pub cold: bool,
    pub flips: usize,
    pub affected: usize,
    pub neighbour_checks: usize,
    pub detached: usize,
    pub parent_bytes: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Tracker {
    pages: Arc<Vec<Arc<[u8]>>>,
    faces: u8,
    padding: i32,
    anchors: Vec<Box3i>,
    changes: Vec<u32>,
    pub(crate) work: SupportWork,
}

// Opposite neighbours are consecutive pairs. Test the boundaries before
// following an index so a run cannot wrap into the next column.
fn neighbours(size: Vector3i, i: u32, mut visit: impl FnMut(u32, u8)) {
    let p = position(i as usize, size);
    let stride = size.y as u32;
    let plane = stride * size.x as u32;
    if p.y > 0 {
        visit(i - 1, 0);
    }
    if p.y + 1 < size.y {
        visit(i + 1, 1);
    }
    if p.x > 0 {
        visit(i - stride, 2);
    }
    if p.x + 1 < size.x {
        visit(i + stride, 3);
    }
    if p.z > 0 {
        visit(i - plane, 4);
    }
    if p.z + 1 < size.z {
        visit(i + plane, 5);
    }
}

impl Tracker {
    pub(crate) fn flip(&mut self, i: usize) {
        if self.pages.is_empty() {
            return;
        }
        if self.changes.len() == MAX_FLIPS {
            self.reset();
        } else {
            self.changes.push(i as u32);
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    fn get(&self, i: u32) -> u8 {
        self.pages[i as usize / PAGE][i as usize % PAGE]
    }

    #[inline]
    fn set(&mut self, i: u32, state: u8) {
        let pages = Arc::make_mut(&mut self.pages);
        Arc::make_mut(&mut pages[i as usize / PAGE])[i as usize % PAGE] = state;
    }

    fn propagate(&mut self, size: Vector3i, queue: &mut Vec<u32>) {
        let mut cursor = 0;
        while cursor < queue.len() {
            let i = queue[cursor];
            cursor += 1;
            neighbours(size, i, |j, dir| {
                self.work.neighbour_checks += 1;
                if self.get(j) == WAIT {
                    self.set(j, PARENT + (dir ^ 1));
                    queue.push(j);
                }
            });
        }
    }

    fn rebuild(&mut self, v: &Volume, anchors: &[Box3i], config: SupportConfig) -> Vec<u32> {
        let mut mask = v.field.occupancy();
        self.work.cold = true;
        self.work.affected = mask.len();
        self.anchors = anchors.to_vec();
        self.faces = config.faces;
        self.padding = config.padding;
        self.changes.clear();
        let mut queue = Vec::new();
        for (i, s) in mask.iter_mut().enumerate() {
            if *s == WAIT && touches_anchor(position(i, v.size), 1, v.size, anchors, config, None) {
                *s = ROOT;
                queue.push(i as u32);
            }
        }
        self.pages = Arc::new(mask.chunks(PAGE).map(Arc::from).collect());
        self.propagate(v.size, &mut queue);
        if queue.len() == v.solid_count() {
            return Vec::new();
        }
        (0..mask.len() as u32)
            .filter(|&i| self.get(i) == WAIT)
            .collect()
    }

    fn repair(&mut self, v: &Volume, config: SupportConfig) -> Vec<u32> {
        let mut affected = Vec::new();
        for i in std::mem::take(&mut self.changes) {
            let solid = v.field[i as usize] < 0;
            if solid != (self.get(i) != AIR) {
                self.set(i, if solid { WAIT } else { AIR });
                affected.push(i);
            }
        }
        self.work.flips = affected.len();
        let mut cursor = 0;
        while cursor < affected.len() {
            let i = affected[cursor];
            cursor += 1;
            neighbours(v.size, i, |j, dir| {
                self.work.neighbour_checks += 1;
                if self.get(j) == PARENT + (dir ^ 1) {
                    self.set(j, WAIT);
                    affected.push(j);
                }
            });
        }
        self.work.affected = affected.len();
        let mut queue = Vec::new();
        for &i in &affected {
            if self.get(i) == AIR {
                continue;
            }
            if touches_anchor(
                position(i as usize, v.size),
                1,
                v.size,
                &self.anchors,
                config,
                None,
            ) {
                self.set(i, ROOT);
            } else {
                neighbours(v.size, i, |j, dir| {
                    self.work.neighbour_checks += 1;
                    if self.get(i) == WAIT && self.get(j) >= ROOT {
                        self.set(i, PARENT + dir);
                    }
                });
            }
            if self.get(i) >= ROOT {
                queue.push(i);
            }
        }
        self.propagate(v.size, &mut queue);
        affected.retain(|&i| self.get(i) == WAIT);
        affected.sort_unstable();
        affected
    }

    pub(crate) fn detach(
        &mut self,
        v: &mut Volume,
        anchors: &[Box3i],
        config: SupportConfig,
    ) -> Result<Vec<Volume>, &'static str> {
        let len = v.size.volume_u64() as usize;
        validate(v.size, len, anchors, config).map_err(|_| "invalid support parameters")?;
        self.work = SupportWork {
            parent_bytes: len,
            ..Default::default()
        };
        let free = if self.pages.is_empty()
            || self.faces != config.faces
            || self.padding != config.padding
            || self.anchors != anchors
        {
            self.rebuild(v, anchors, config)
        } else {
            self.repair(v, config)
        };
        self.work.detached = free.len();
        if free.is_empty() {
            return Ok(Vec::new());
        }
        // Keep the existing deterministic flood order and fragment ownership.
        // Only unsupported samples seed this pass. Extraction still uses a
        // volume-sized scratch mask and copies each fragment's normal halo.
        let mut membership = vec![0; len];
        for &i in &free {
            membership[i as usize] = 1;
            self.set(i, AIR);
        }
        let (report, mut membership) = flood(
            v.size,
            anchors,
            config,
            false,
            None,
            membership,
            Some(&free),
        )
        .map_err(|_| "invalid support parameters")?;
        let groups: Vec<_> = report
            .fragments
            .iter()
            .map(|f| (f.bounds, f.indices.as_slice()))
            .collect();
        v.extract(&groups, &mut membership, false)
    }
}
