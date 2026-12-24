//! An opt-in face stream for the synchronous coupled replay. Only a
//! compact visible prefix is drawn. Slot order has no gameplay meaning.
use super::World;
use crate::destruction::surface::face_record;
use std::{collections::HashMap, ops::Range};

type Record = [f32; 16];
const LIMIT: usize = 524_288;
const GAP: usize = 16;

#[derive(Default)]
pub(super) struct FaceCache {
    records: Vec<Record>,
    slots: HashMap<u32, u32>,
    pub(super) dirty: Vec<usize>,
}

pub struct FaceUpdate<'a> {
    pub records: &'a [Record],
    pub ranges: Vec<Range<usize>>,
    pub generated: usize,
    pub relocated: usize,
    pub changed: usize,
    pub runs: usize,
    pub rebuilt: bool,
    pub fallback: bool,
    pub cache_bytes: usize,
}

fn key(record: &Record) -> u32 {
    record[12] as u32 * 6 + record[13] as u32
}

impl FaceCache {
    fn rebuild(world: &World) -> Option<Self> {
        let count = world
            .masks
            .iter()
            .map(|m| m.count_ones() as usize)
            .sum::<usize>();
        if count > LIMIT {
            return None;
        }
        let mut cache = Self {
            records: Vec::with_capacity(count),
            slots: HashMap::with_capacity(count),
            ..Self::default()
        };
        for (i, &mask) in world.masks.iter().enumerate() {
            if mask == 0 {
                continue;
            }
            for face in 0..6 {
                if mask & (1 << face) != 0 {
                    cache
                        .slots
                        .insert((i * 6 + face) as u32, cache.records.len() as u32);
                    cache
                        .records
                        .push(face_record(i, face, world.cells[i], world.n));
                }
            }
        }
        Some(cache)
    }

    fn remove(&mut self, slot: usize, written: &mut Vec<usize>) {
        self.records.swap_remove(slot);
        if slot < self.records.len() {
            // The former tail can itself be edited later in this batch.
            self.slots.insert(key(&self.records[slot]), slot as u32);
            written.push(slot);
        }
    }

    fn reconcile(&mut self, world: &World, written: &mut Vec<usize>) -> (usize, usize) {
        self.dirty.sort_unstable();
        self.dirty.dedup();
        let mut generated = 0;
        let mut relocated = 0;
        while let Some(i) = self.dirty.pop() {
            for face in 0..6 {
                let k = (i * 6 + face) as u32;
                if world.masks[i] & (1 << face) == 0 {
                    if let Some(slot) = self.slots.remove(&k) {
                        self.remove(slot as usize, written);
                        relocated += usize::from((slot as usize) < self.records.len());
                    }
                    continue;
                }
                let slot = *self.slots.entry(k).or_insert(self.records.len() as u32) as usize;
                if slot < self.records.len() && self.records[slot][14] == world.cells[i] as f32 {
                    continue;
                }
                let record = face_record(i, face, world.cells[i], world.n);
                if slot == self.records.len() {
                    self.records.push(record);
                } else {
                    self.records[slot] = record;
                }
                generated += 1;
                written.push(slot);
            }
        }
        (generated, relocated)
    }
}

impl World {
    /// Consume the current revision synchronously. A caller that loses
    /// its backing buffer passes capacity zero to republish every live slot.
    pub fn face_update(
        &mut self,
        expected: i64,
        capacity: usize,
        adaptive: bool,
    ) -> Option<FaceUpdate<'_>> {
        if expected != self.tick {
            return None;
        }
        let existing = self.faces.take();
        let rebuilt = existing.is_none();
        let mut cache = match existing {
            Some(c) => c,
            None => FaceCache::rebuild(self)?,
        };
        let mut written = Vec::new();
        let (generated, relocated) = if rebuilt {
            (cache.records.len(), 0)
        } else {
            cache.reconcile(self, &mut written)
        };
        let count = cache.records.len();
        if count > LIMIT {
            return None;
        }
        written.sort_unstable();
        written.dedup();
        written.truncate(written.partition_point(|&slot| slot < count));
        let changed = if rebuilt { count } else { written.len() };
        let mut ranges = Vec::<Range<usize>>::new();
        for slot in written {
            if let Some(last) = ranges.last_mut() {
                if slot <= last.end + GAP {
                    last.end = slot + 1;
                    continue;
                }
            }
            ranges.push(slot..slot + 1);
        }
        let runs = ranges.len();
        let bytes = cache.records.capacity() * size_of::<Record>()
            + cache.slots.capacity() * 8
            + cache.dirty.capacity() * size_of::<usize>();
        let force = rebuilt || count > capacity;
        let fallback = adaptive
            && !force
            && count != 0
            && (runs > 12 || ranges.iter().map(Range::len).sum::<usize>() * 5 >= count * 3);
        if (force || fallback) && count != 0 {
            ranges.clear();
            ranges.push(0..count);
        }
        let records = &self.faces.insert(cache).records;
        Some(FaceUpdate {
            records,
            ranges,
            generated,
            relocated,
            changed,
            runs,
            rebuilt,
            fallback,
            cache_bytes: bytes,
        })
    }

    /// Check the full reference against the active GPU prefix in arbitrary
    /// slot order. Clearing consumed bits rejects duplicate face IDs.
    pub fn matches_faces(&self, records: &[f32]) -> bool {
        if !records.len().is_multiple_of(16) {
            return false;
        }
        let mut masks = self.masks.clone();
        for r in records.chunks_exact(16) {
            let i = r[12] as usize;
            let f = r[13] as usize;
            if i >= masks.len()
                || f >= 6
                || masks[i] & (1 << f) == 0
                || r != face_record(i, f, self.cells[i], self.n)
            {
                return false;
            }
            masks[i] &= !(1 << f);
        }
        masks.iter().all(|&m| m == 0)
    }
}
