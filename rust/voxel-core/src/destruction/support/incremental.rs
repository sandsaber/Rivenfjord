//! A supported voxel needs one path to an anchor. Store a direction to
//! its parent. After deletions, only descendants of removed parents can
//! have lost their paths. Reattach them from intact neighbours or anchors.
use super::super::volume::{position, Volume};
use super::hierarchy::Hierarchy;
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
    /// Why an adaptive pass delegated to the reference flood.
    pub fallback: Option<&'static str>,
    pub flips: usize,
    pub affected: usize,
    pub neighbour_checks: usize,
    pub detached: usize,
    pub parent_bytes: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Tracker {
    pub(crate) adaptive: bool,
    pub(crate) hierarchy: Option<Hierarchy>,
    cooldown: u8,
    dense: bool,
    pages: Arc<Vec<Arc<[u8]>>>,
    faces: u8,
    padding: i32,
    anchors: Vec<Box3i>,
    changes: Vec<u32>,
    pub(crate) work: SupportWork,
}

// Opposite neighbours are consecutive pairs. Test the boundaries before
// following an index so a run cannot wrap into the next column.
pub(super) fn neighbours(size: Vector3i, i: u32, mut visit: impl FnMut(u32, u8)) {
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
        if self.pages.is_empty() && self.hierarchy.as_ref().is_none_or(Hierarchy::empty) {
            return;
        }
        if self.changes.len() == MAX_FLIPS {
            self.reset();
        } else {
            self.changes.push(i as u32);
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self {
            adaptive: self.adaptive,
            hierarchy: self.hierarchy.as_ref().map(|_| Hierarchy::default()),
            ..Self::default()
        };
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

    fn repair(&mut self, v: &Volume, config: SupportConfig, limit: usize) -> Option<Vec<u32>> {
        // Even a long series of cancelling writes must have bounded replay.
        if self.changes.len() > limit {
            return None;
        }
        let mut affected = Vec::new();
        for i in std::mem::take(&mut self.changes) {
            let solid = v.field[i as usize] < 0;
            if solid != (self.get(i) != AIR) {
                self.set(i, if solid { WAIT } else { AIR });
                affected.push(i);
            }
        }
        self.work.flips = affected.len();
        if affected.len() > limit {
            return None;
        }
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
            if affected.len() > limit {
                return None;
            }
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
        Some(affected)
    }

    // Only the disposable index has changed when a repair stops. Clear it
    // before the full pass so its own extraction cannot journal stale paths.
    fn fallback(&mut self, reason: &'static str, cooldown: u8, len: usize) {
        let checks = self.work.neighbour_checks;
        self.reset();
        self.cooldown = cooldown;
        self.work.fallback = Some(reason);
        self.work.neighbour_checks = checks;
        self.work.affected = len;
    }

    pub(crate) fn detach(
        &mut self,
        v: &mut Volume,
        anchors: &[Box3i],
        config: SupportConfig,
    ) -> Result<Option<Vec<Volume>>, &'static str> {
        let len = v.size.volume_u64() as usize;
        validate(v.size, len, anchors, config).map_err(|_| "invalid support parameters")?;
        self.work = SupportWork {
            parent_bytes: len,
            ..Default::default()
        };
        if let Some(tree) = &mut self.hierarchy {
            let cold = tree.empty()
                || self.faces != config.faces
                || self.padding != config.padding
                || self.anchors != anchors;
            self.faces = config.faces;
            self.padding = config.padding;
            if cold {
                self.anchors = anchors.to_vec();
            }
            self.work.cold = cold;
            self.work.flips = self.changes.len();
            let Some(free) = tree.resolve(v, anchors, config, &self.changes, &mut self.work) else {
                self.fallback("component budget", 0, len);
                return Ok(None);
            };
            self.changes.clear();
            // The field writer runs without its tracker during extraction.
            // Re-label those tiles on the next pass, even after a fork.
            for &i in &free {
                self.flip(i as usize);
            }
            return self.extract_free(v, anchors, config, free);
        }
        // Dense columns favour the run flood. For sparse fields, budget
        // invalidation by grid size, independent of hardware and timing.
        let limit = if self.adaptive {
            // Hysteresis prevents rebuilding the forest as soon as the
            // first large cut takes a dense object below one third.
            if v.solid_count() * (if self.dense { 4 } else { 3 }) >= len {
                self.fallback("dense", 0, len);
                self.dense = true;
                return Ok(None);
            }
            self.dense = false;
            if self.cooldown > 0 {
                self.fallback("cooldown", self.cooldown - 1, len);
                return Ok(None);
            }
            (len / 48).max(64)
        } else {
            usize::MAX
        };
        let free = if self.pages.is_empty()
            || self.faces != config.faces
            || self.padding != config.padding
            || self.anchors != anchors
        {
            self.rebuild(v, anchors, config)
        } else if let Some(free) = self.repair(v, config, limit) {
            free
        } else {
            // Avoid paying for a new index on each cut of a broad opening.
            self.fallback("budget", 4, len);
            return Ok(None);
        };
        for &i in &free {
            self.set(i, AIR);
        }
        self.extract_free(v, anchors, config, free)
    }

    fn extract_free(
        &mut self,
        v: &mut Volume,
        anchors: &[Box3i],
        config: SupportConfig,
        free: Vec<u32>,
    ) -> Result<Option<Vec<Volume>>, &'static str> {
        let len = v.size.volume_u64() as usize;
        self.work.detached = free.len();
        if free.is_empty() {
            return Ok(Some(Vec::new()));
        }
        // Keep the existing deterministic flood order and fragment ownership.
        // Only unsupported samples seed this pass. Extraction still uses a
        // volume-sized scratch mask and copies each fragment's normal halo.
        let mut membership = vec![0; len];
        for &i in &free {
            membership[i as usize] = 1;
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
        v.extract(&groups, &mut membership, false).map(Some)
    }
}
