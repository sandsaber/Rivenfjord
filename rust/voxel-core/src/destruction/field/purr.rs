//! Content-based sharing of live edit pages. A key only selects candidates.
//! Neither keys nor sharing decisions are persisted or sent to another host.
use super::{Page, Volume, PAGE};
use crate::hash::{hash_fmix32, hash_murmur3_one_32};
use std::hash::{DefaultHasher, Hasher};
use std::mem::{size_of, size_of_val};
use std::sync::Arc;
use wide::u32x4;

const STRIPE: usize = 128;
const LEAVES: usize = PAGE / STRIPE;
const SMALL: usize = 8;
pub const MAX_FIELDS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Strategy {
    Direct,
    Standard,
    Murmur,
    #[cfg(feature = "purr-lab")]
    Xxh3,
    Scalar,
    Purr,
    #[default]
    Adaptive,
}

#[derive(Default, Debug)]
pub struct Stats {
    pub pages: usize,
    pub distinct: usize,
    pub merged: usize,
    pub comparisons: usize,
    pub hashed_bytes: usize,
    pub leaf_bytes: usize,
    pub scratch_bytes: usize,
    pub direct: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Leaves {
    keys: [u64; LEAVES],
    dirty: u16,
    root: u64,
}

impl Default for Leaves {
    fn default() -> Self {
        Self {
            keys: [0; LEAVES],
            dirty: u16::MAX,
            root: 0,
        }
    }
}

fn combine(a: u64, b: u64) -> u64 {
    (a ^ b).rotate_left(23).wrapping_mul(0x9e3779b185ebca87)
}

// The scalar control and the four-lane implementation use identical wrapping
// operations. The tail stays byte-wise so a short last page never reads padding.
fn mix<const SIMD: bool>(bytes: &[u8], seed: u64) -> u64 {
    const PRIME: u32 = 0x9e3779b1;
    let (chunks, tail) = bytes.as_chunks::<16>();
    let mut lanes = [1, 3, 5, 7];
    if SIMD {
        let mut h = u32x4::new(lanes);
        for chunk in chunks {
            let input: [u32; 4] = bytemuck::pod_read_unaligned(chunk);
            let x = (h ^ u32x4::new(input)) * u32x4::splat(PRIME);
            h = (x << 13u32) | (x >> 19u32);
        }
        lanes = h.to_array();
    } else {
        for chunk in chunks {
            let input: [u32; 4] = bytemuck::pod_read_unaligned(chunk);
            for (lane, word) in lanes.iter_mut().zip(input) {
                *lane = (*lane ^ word).wrapping_mul(PRIME).rotate_left(13);
            }
        }
    }
    let mut key = combine(seed, bytes.len() as u64);
    for pair in lanes.chunks_exact(2) {
        key = combine(key, u64::from(pair[0]) | (u64::from(pair[1]) << 32));
    }
    tail.iter().fold(key, |h, &b| combine(h, b.into()))
}

impl Leaves {
    pub(super) fn touch(&mut self, offset: usize) {
        self.dirty |= 1 << (offset / STRIPE);
    }

    fn refresh<const SIMD: bool>(&mut self, page: &Page, stats: &mut Stats) -> u64 {
        if self.dirty == 0 {
            return self.root;
        }
        let count = page.sdf.len().div_ceil(STRIPE);
        for i in 0..count {
            if self.dirty & (1 << i) == 0 {
                continue;
            }
            let start = i * STRIPE;
            let end = (start + STRIPE).min(page.sdf.len());
            let bytes = bytemuck::cast_slice(&page.sdf[start..end]);
            let mut key = mix::<SIMD>(bytes, i as u64);
            stats.hashed_bytes += bytes.len();
            if let Some(ink) = &page.ink {
                key = mix::<SIMD>(&ink[start..end], key);
                stats.hashed_bytes += end - start;
            }
            self.keys[i] = key;
        }
        self.root = self.keys[..count]
            .iter()
            .copied()
            .fold(page.sdf.len() as u64, combine);
        self.dirty = 0;
        self.root
    }
}

fn purr<const SIMD: bool>(slot: &mut Arc<Page>, stats: &mut Stats) -> u64 {
    if let Some(keys) = &slot.tree {
        if keys.dirty == 0 {
            return keys.root;
        }
    }
    // Never clone a shared payload just to populate an optional index.
    if let Some(page) = Arc::get_mut(slot) {
        let mut keys = page.tree.take().unwrap_or_default();
        let key = keys.refresh::<SIMD>(page, stats);
        page.tree = Some(keys);
        key
    } else {
        let mut keys = slot.tree.as_deref().cloned().unwrap_or_default();
        keys.refresh::<SIMD>(slot, stats)
    }
}

fn murmur(bytes: &[u8]) -> u64 {
    let (words, tail) = bytes.as_chunks::<4>();
    let mut h = words.iter().fold(0, |h, &word| {
        hash_murmur3_one_32(u32::from_le_bytes(word), h)
    });
    if !tail.is_empty() {
        let mut last = [0; 4];
        last[..tail.len()].copy_from_slice(tail);
        h ^= u32::from_le_bytes(last)
            .wrapping_mul(0xcc9e2d51)
            .rotate_left(15)
            .wrapping_mul(0x1b873593);
    }
    hash_fmix32(h ^ bytes.len() as u32).into()
}

fn key(page: &mut Arc<Page>, mode: Strategy, stats: &mut Stats) -> u64 {
    let distances = bytemuck::cast_slice(&page.sdf);
    let mut channels = |hash: fn(&[u8]) -> u64| {
        stats.hashed_bytes += distances.len();
        let h = hash(distances);
        if let Some(ink) = &page.ink {
            stats.hashed_bytes += ink.len();
            combine(h, hash(ink))
        } else {
            h
        }
    };
    match mode {
        Strategy::Standard => channels(|bytes| {
            let mut h = DefaultHasher::new();
            h.write(bytes);
            h.finish()
        }),
        Strategy::Murmur => channels(murmur),
        #[cfg(feature = "purr-lab")]
        Strategy::Xxh3 => channels(twox_hash::XxHash3_64::oneshot),
        Strategy::Scalar => purr::<false>(page, stats),
        Strategy::Purr | Strategy::Adaptive => purr::<true>(page, stats),
        Strategy::Direct => 0,
    }
}

fn same(a: &Page, b: &Page) -> bool {
    a.changes == b.changes && a.sdf == b.sdf && a.ink == b.ink
}

struct Pool {
    unique: Vec<(u64, Arc<Page>)>,
    slots: Vec<usize>,
    stats: Stats,
}

impl Pool {
    fn new(count: usize, mode: Strategy) -> Self {
        let direct = mode == Strategy::Direct || (mode == Strategy::Adaptive && count <= SMALL);
        let capacity = if direct {
            0
        } else {
            (2 * count).next_power_of_two()
        };
        Self {
            unique: Vec::with_capacity(count),
            slots: vec![0; capacity],
            stats: Stats {
                direct,
                ..Default::default()
            },
        }
    }

    fn visit(&mut self, page: &mut Arc<Page>, mode: Strategy) -> bool {
        let before = self.stats.merged;
        let tag = if self.stats.direct {
            0
        } else {
            key(page, mode, &mut self.stats)
        };
        self.intern(page, tag);
        self.stats.merged != before
    }

    fn intern(&mut self, page: &mut Arc<Page>, tag: u64) {
        let mut place = tag as usize & self.slots.len().wrapping_sub(1);
        let mut probe = 0;
        loop {
            let entry = if self.stats.direct {
                if probe == self.unique.len() {
                    break;
                }
                probe
            } else {
                let Some(i) = self.slots[place].checked_sub(1) else {
                    break;
                };
                i
            };
            let (other, stored) = &self.unique[entry];
            if tag == *other {
                if Arc::ptr_eq(page, stored) {
                    return;
                }
                self.stats.comparisons += 1;
                if same(page, stored) {
                    *page = Arc::clone(stored);
                    self.stats.merged += 1;
                    return;
                }
            }
            probe += 1;
            if !self.stats.direct {
                place = (place + 1) & (self.slots.len() - 1);
            }
        }
        self.unique.push((tag, Arc::clone(page)));
        if !self.stats.direct {
            self.slots[place] = self.unique.len();
        }
        if page.tree.is_some() {
            self.stats.leaf_bytes += size_of::<Leaves>();
        }
    }
}

/// Consolidate one bounded cohort. The temporary index holds no pages after
/// return. A later write uses the normal field copy-on-write path.
pub fn share(fields: &mut [&mut Volume], mode: Strategy) -> Option<Stats> {
    if fields.len() > MAX_FIELDS {
        return None;
    }
    let count = fields
        .iter()
        .map(|v| v.field.pages.iter().flatten().count())
        .sum();
    // Bound the quadratic direct control and pathological same-key runs.
    if count > 8192 {
        return None;
    }
    let mut pool = Pool::new(count, mode);
    for v in fields {
        if v.field.pages.is_empty() {
            continue;
        }
        let table = &mut v.field.pages;
        if let Some(slots) = Arc::get_mut(table) {
            for page in slots.iter_mut().flatten() {
                pool.visit(page, mode);
            }
        } else {
            // A snapshot can share the entire table. Detach it only when
            // an actual replacement was found, not for a read-only lookup.
            for i in 0..table.len() {
                let Some(mut page) = table[i].clone() else {
                    continue;
                };
                if pool.visit(&mut page, mode) {
                    Arc::make_mut(table)[i] = Some(page);
                }
            }
        }
    }
    pool.stats.pages = count;
    pool.stats.distinct = pool.unique.len();
    pool.stats.scratch_bytes =
        pool.unique.capacity() * size_of::<(u64, Arc<Page>)>() + size_of_val(pool.slots.as_slice());
    Some(pool.stats)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destruction::field::Field;

    #[test]
    fn equal_tags_do_not_alias_different_payloads_or_change_counts() {
        let mut pool = Pool::new(6, Strategy::Purr);
        let mut first = Arc::new(Page {
            sdf: vec![-1; PAGE].into(),
            changes: 1,
            ..Default::default()
        });
        pool.intern(&mut first, 17);
        for case in 0..4 {
            let mut other = first.as_ref().clone();
            match case {
                0 => other.sdf[PAGE - 1] = 1,
                1 => other.ink = Some(vec![2; PAGE].into()),
                2 => other.changes = 2,
                _ => other.sdf = vec![-1; 17].into(),
            }
            let mut slot = Arc::new(other);
            pool.intern(&mut slot, 17);
            assert!(!Arc::ptr_eq(&slot, &first));
        }
        let mut slot = Arc::new(first.as_ref().clone());
        pool.intern(&mut slot, 17);
        assert!(Arc::ptr_eq(&slot, &first));
        assert_eq!(pool.unique.len(), 5);
    }

    #[test]
    fn dirty_keys_match_full_recomputation_for_tail_ink_and_cancelled_writes() {
        for n in [1, 7, 8, 31, 127, 128, 129, 1977, PAGE] {
            let mut field = Field::air(n);
            field.writer().set(0, -1, 0);
            let mut rng = 742u32;
            for step in 0..64 {
                let mut stats = Stats::default();
                let page = Arc::make_mut(&mut field.pages)[0].as_mut().unwrap();
                let k = purr::<true>(page, &mut stats);
                let mut rebuilt = Leaves::default();
                assert_eq!(k, rebuilt.refresh::<false>(page, &mut Stats::default()));
                if step == 1 {
                    assert_eq!(stats.hashed_bytes, n * 3);
                }
                let cold = stats.hashed_bytes;
                assert_eq!(purr::<false>(page, &mut stats), k);
                assert_eq!(stats.hashed_bytes, cold);
                let mut w = field.writer();
                for _ in 0..5 {
                    rng = rng.wrapping_mul(1664525).wrapping_add(1013904223);
                    let i = rng as usize % n;
                    let old = w.read(i);
                    w.set(i, -3, 1);
                    w.set(i, old.0, old.1);
                    w.set(i, -2, if step % 2 == 0 { 2 } else { 4 });
                }
            }
        }
        assert_eq!(murmur(b"foo"), 0xf6a5c420);
    }
}
