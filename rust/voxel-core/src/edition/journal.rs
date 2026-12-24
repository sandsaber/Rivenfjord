//! A single-writer, multi-reader change log. Coordinates are signed global
//! cells. Each journal belongs to one world at one resolution.
use crate::storage::{ChannelId, VoxelBuffer};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicI64, Ordering};

pub type Region = [i32; 3];
pub const OCCUPANCY: u8 = 1;
pub const FINISH: u8 = 2;
pub const MATERIAL: u8 = 4;
pub const STATE: u8 = 8;
pub const ALL: u8 = OCCUPANCY | FINISH | MATERIAL | STATE;
const HISTORY: usize = 256;
const CELLS: usize = 65536;
pub const MAX_INPUTS: usize = 4096;
const MAX_JOBS: usize = 1024;
static NEXT_TOKEN: AtomicI64 = AtomicI64::new(1);

pub fn region(cell: [i32; 3]) -> Region {
    cell.map(|x| x.div_euclid(16))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    pub cell: [i32; 3],
    pub mask: u8,
    pub before: i32,
    pub after: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    pub lifetime: i64,
    pub revisions: [i64; 4],
}

impl Stamp {
    fn matches(self, other: Self, mask: u8) -> bool {
        self.lifetime == other.lifetime
            && (0..4).all(|k| mask & (1 << k) == 0 || self.revisions[k] == other.revisions[k])
    }
}

#[derive(Debug)]
pub struct Update {
    pub region: Region,
    pub mask: u8,
    pub before: Stamp,
    pub after: Stamp,
}

#[derive(Debug)]
pub struct Entry {
    pub id: i64,
    pub tick: i64,
    pub changes: Vec<Change>,
    pub updates: Vec<Update>,
}

struct Request {
    token: i64,
    reads: Vec<(Region, u8, Stamp)>,
}

#[derive(Default)]
pub struct Journal {
    regions: BTreeMap<Region, Stamp>,
    entries: VecDeque<Entry>,
    cells: usize,
    requests: BTreeMap<i64, Request>,
    sequence: i64,
    tick: i64,
}

impl Journal {
    pub fn stamp(&self, key: Region) -> Stamp {
        self.regions.get(&key).copied().unwrap_or_default()
    }

    /// Retained change and revision arrays, excluding allocator and map overhead.
    pub(super) fn payload_bytes(&self) -> usize {
        self.entries
            .iter()
            .map(|e| {
                e.changes.capacity() * size_of::<Change>()
                    + e.updates.capacity() * size_of::<Update>()
            })
            .sum()
    }

    pub fn sequence(&self) -> i64 {
        self.sequence
    }

    /// Independent reader cursors. A gap requires an authoritative resnapshot.
    pub fn since(&self, cursor: i64) -> Option<impl Iterator<Item = &Entry>> {
        if cursor < self.sequence - self.entries.len() as i64 || cursor > self.sequence {
            return None;
        }
        Some(self.entries.iter().filter(move |e| e.id > cursor))
    }

    fn append(&mut self, entry: Entry) {
        self.tick = entry.tick;
        self.sequence = entry.id;
        self.cells += entry.changes.len();
        self.entries.push_back(entry);
        while self.cells > CELLS || self.entries.len() > HISTORY {
            if let Some(old) = self.entries.pop_front() {
                self.cells -= old.changes.len();
            }
        }
    }

    /// Record a validated world transaction. Host writes and this call must
    /// share one owner turn. At most one value per cell and channel per edit.
    pub fn record(&mut self, tick: i64, mut changes: Vec<Change>) -> Option<usize> {
        if tick < self.tick || changes.len() > CELLS {
            return None;
        }
        changes.retain(|c| c.before != c.after);
        if changes.is_empty() {
            return Some(0);
        }
        let id = self.sequence.checked_add(1)?;
        changes.sort_unstable_by_key(|c| (c.cell, c.mask));
        let mut last = None;
        let mut seen = 0;
        let mut masks = BTreeMap::new();
        for c in &changes {
            if last != Some(c.cell) {
                last = Some(c.cell);
                seen = 0;
            }
            if c.mask == 0 || c.mask & !ALL != 0 || seen & c.mask != 0 {
                return None;
            }
            seen |= c.mask;
            *masks.entry(region(c.cell)).or_insert(0_u8) |= c.mask;
        }
        let mut updates = Vec::with_capacity(masks.len());
        for (region, mask) in masks {
            let stamp = self.regions.entry(region).or_default();
            let before = *stamp;
            for k in 0..4 {
                if mask & (1 << k) != 0 {
                    stamp.revisions[k] = id;
                }
            }
            updates.push(Update {
                region,
                mask,
                before,
                after: *stamp,
            });
        }
        let count = changes.len();
        self.append(Entry {
            id,
            tick,
            changes,
            updates,
        });
        Some(count)
    }

    /// Start a fresh residency. This also invalidates a read of an absent
    /// neighbour. Eviction removes the key and cancels outstanding reads.
    pub fn residency(&mut self, tick: i64, key: Region, present: bool) -> Option<i64> {
        if tick < self.tick {
            return None;
        }
        let id = self.sequence.checked_add(1)?;
        let before = self.stamp(key);
        let after = if present {
            let stamp = Stamp {
                lifetime: id,
                ..Stamp::default()
            };
            self.regions.insert(key, stamp);
            stamp
        } else {
            self.regions.remove(&key);
            Stamp::default()
        };
        self.requests
            .retain(|_, r| !r.reads.iter().any(|(k, _, _)| *k == key));
        self.append(Entry {
            id,
            tick,
            changes: Vec::new(),
            updates: vec![Update {
                region: key,
                mask: ALL,
                before,
                after,
            }],
        });
        Some(id)
    }

    /// Reserve one publication slot per output, including the owner's
    /// region in the actual read set. Capture input bytes in the same
    /// critical section, before dispatch. Tokens never survive a restart.
    pub fn request(&mut self, slot: i64, reads: &[(Region, u8)]) -> Option<i64> {
        if slot < 0
            || reads.is_empty()
            || reads.len() > MAX_INPUTS
            || (self.requests.len() >= MAX_JOBS && !self.requests.contains_key(&slot))
            || reads.iter().any(|(_, m)| *m == 0 || m & !ALL != 0)
        {
            return None;
        }
        let reads = reads
            .iter()
            .map(|&(key, mask)| (key, mask, self.stamp(key)))
            .collect();
        let token = NEXT_TOKEN
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .ok()?;
        self.requests.insert(slot, Request { token, reads });
        Some(token)
    }

    /// Consume once immediately before installing the result under the
    /// same owner. A superseded worker cannot remove a newer request.
    pub fn accept(&mut self, slot: i64, token: i64) -> bool {
        if self.requests.get(&slot).map(|r| r.token) != Some(token) {
            return false;
        }
        self.requests.remove(&slot).is_some_and(|r| {
            r.reads
                .into_iter()
                .all(|(key, mask, stamp)| stamp.matches(self.stamp(key), mask))
        })
    }
}

/// One palette transaction, including bounds and compare-before-write
/// checks. Every row is global x,y,z,expected,value. Zero is air. Nonzero
/// recolouring preserves substrate. The optional journal is the only
/// difference between the measurement arms.
pub fn apply_palette(
    buffer: &mut VoxelBuffer,
    origin: [i32; 3],
    tick: i64,
    rows: &[i32],
    journal: Option<&mut Journal>,
) -> Option<usize> {
    if tick < 0 || !rows.len().is_multiple_of(5) || rows.len() / 5 > CELLS {
        return None;
    }
    let size = buffer.size();
    let channel = ChannelId::Color as usize;
    let mut changes = Vec::with_capacity(rows.len() / 5);
    for r in rows.chunks_exact(5) {
        let cell = [r[0], r[1], r[2]];
        let (x, y, z) = (
            r[0].checked_sub(origin[0])?,
            r[1].checked_sub(origin[1])?,
            r[2].checked_sub(origin[2])?,
        );
        if !(0..size.x).contains(&x)
            || !(0..size.y).contains(&y)
            || !(0..size.z).contains(&z)
            || !(0..=255).contains(&r[3])
            || !(0..=255).contains(&r[4])
            || buffer.get_voxel(x, y, z, channel) != r[3] as u64
        {
            return None;
        }
        if r[3] != r[4] {
            let mask = if r[3] == 0 || r[4] == 0 { ALL } else { FINISH };
            changes.push(Change {
                cell,
                mask,
                before: r[3],
                after: r[4],
            });
        }
    }
    changes.sort_unstable_by_key(|c| c.cell);
    if changes.windows(2).any(|w| w[0].cell == w[1].cell) {
        return None;
    }
    let count = changes.len();
    let accepted = if let Some(log) = journal {
        log.record(tick, changes)?;
        if count == 0 {
            return Some(0);
        }
        &log.entries.back()?.changes
    } else {
        &changes
    };
    for c in accepted {
        let [x, y, z] = c.cell;
        buffer.set_voxel(
            c.after as u64,
            x - origin[0],
            y - origin[1],
            z - origin[2],
            channel,
        );
    }
    Some(count)
}
