//! An editable field inherits distances from a template, or air for a crop.
//! Snapshots share the page table and detach only pages touched by a write.
//! Page boundaries follow the on-disk Z-X-Y order and are invisible to tiles.
pub mod purr;
use super::samples::Samples;
use super::volume::{Volume, AIR};
use crate::math::Box3i;
use std::ops::Index;
use std::sync::Arc;

// Four KiB of distances. Keep material overrides lazy, even on a cut page.
pub(super) const PAGE: usize = 2048;
static EMPTY: [i16; PAGE] = [AIR; PAGE];

#[derive(Clone, Debug, Default)]
struct Page {
    sdf: Box<[i16]>,
    ink: Option<Box<[u8]>>,
    changes: usize,
    tree: Option<Box<purr::Leaves>>,
}

impl Page {
    fn paint(&self, offset: usize) -> u8 {
        self.ink.as_ref().map_or(0, |ink| ink[offset])
    }
}

#[derive(Clone, Debug)]
pub(super) struct Field {
    source: Option<Arc<Samples>>,
    pages: Arc<[Option<Arc<Page>>]>,
    len: usize,
    solids: usize,
    pub(super) support: Option<Box<super::support::incremental::Tracker>>,
    pub(super) moments: Option<Arc<super::inertia::Cache>>,
    pub(super) blocks: Option<Arc<Vec<Box3i>>>,
}

impl Field {
    pub fn from_source(samples: &Arc<Samples>, solids: usize) -> Self {
        Self {
            source: Some(samples.clone()),
            solids,
            ..Self::air(samples.len())
        }
    }

    pub fn air(len: usize) -> Self {
        Self {
            source: None,
            pages: Arc::default(),
            len,
            solids: 0,
            support: None,
            moments: None,
            blocks: None,
        }
    }

    pub fn solid_count(&self) -> usize {
        self.solids
    }

    pub fn has_paint(&self) -> bool {
        self.pages.iter().flatten().any(|page| page.ink.is_some())
    }

    pub fn change_count(&self) -> usize {
        self.pages.iter().flatten().map(|p| p.changes).sum()
    }

    #[inline]
    pub fn baseline(&self, i: usize) -> i16 {
        self.source.as_ref().map_or(AIR, |source| source[i])
    }

    #[inline]
    pub fn paint(&self, i: usize) -> u8 {
        self.pages
            .get(i / PAGE)
            .and_then(Option::as_ref)
            .map_or(0, |p| p.paint(i % PAGE))
    }

    #[inline]
    fn span(&self, i: usize) -> &[i16] {
        let n = (PAGE - i % PAGE).min(self.len - i);
        match self.pages.get(i / PAGE).and_then(Option::as_ref) {
            Some(data) => &data.sdf[i % PAGE..],
            None => self.source.as_ref().map_or(&EMPTY[..n], |s| {
                let row = s.span(i);
                &row[..row.len().min(n)]
            }),
        }
    }

    /// The halo of a tile may straddle the end of a storage page.
    pub fn copy_row(&self, mut i: usize, mut dst: &mut [i16]) {
        assert!(i <= self.len && dst.len() <= self.len - i);
        while !dst.is_empty() {
            let from = self.span(i);
            let n = dst.len().min(from.len());
            dst[..n].copy_from_slice(&from[..n]);
            dst = &mut dst[n..];
            i += n;
        }
    }

    pub fn writer(&mut self) -> Writer<'_> {
        Writer {
            field: self,
            active: None,
        }
    }

    #[cfg(test)]
    fn set(&mut self, i: usize, distance: i16, ink: u8) {
        self.writer().set(i, distance, ink);
    }

    /// Material-only overrides must be emitted even if the distance is restored.
    pub fn visit_changes(&self, mut visit: impl FnMut(usize, i16, u8)) {
        for (page, entry) in self.pages.iter().enumerate() {
            let Some(data) = entry else { continue };
            for (offset, &d) in data.sdf.iter().enumerate() {
                let base = self.baseline(page * PAGE + offset);
                let ink = data.paint(offset);
                if d != base || ink != 0 {
                    visit(page * PAGE + offset, d, ink);
                }
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &i16> {
        let mut i = 0;
        std::iter::from_fn(move || {
            if i == self.len {
                return None;
            }
            let span = self.span(i);
            i += span.len();
            Some(span)
        })
        .flatten()
    }

    /// Connectivity and compound boxes still see every sample in the object.
    pub fn occupancy(&self) -> Vec<u8> {
        let mut mask = Vec::with_capacity(self.len);
        mask.extend(self.iter().map(|&s| u8::from(s < 0)));
        mask
    }
}

/// Brush traversal, RVD1 records and runs of detached samples all have
/// contiguous spans in Z-X-Y order. Own the current page for a whole span
/// so updating a sample needs no reference counting. The exclusive borrow
/// keeps readers out until the last page has been returned.
pub(super) struct Writer<'a> {
    field: &'a mut Field,
    active: Option<(usize, Page)>,
}

impl Writer<'_> {
    fn flush(&mut self) {
        if let Some((index, data)) = self.active.take() {
            let slot = &mut Arc::make_mut(&mut self.field.pages)[index];
            if data.changes == 0 {
                *slot = None;
            } else if let Some(page) = slot {
                *Arc::make_mut(page) = data;
            } else {
                *slot = Some(Arc::new(data));
            }
        }
    }

    #[inline]
    pub fn read(&self, i: usize) -> (i16, u8) {
        if let Some((index, data)) = &self.active {
            if *index == i / PAGE {
                return (data.sdf[i % PAGE], data.paint(i % PAGE));
            }
        }
        (self.field[i], self.field.paint(i))
    }

    #[inline]
    pub fn baseline(&self, i: usize) -> i16 {
        self.field.baseline(i)
    }

    fn take_page(&mut self, page: usize) -> Page {
        self.flush();
        let field = &mut self.field;
        if field.pages.is_empty() {
            field.pages = (0..field.len.div_ceil(PAGE)).map(|_| None).collect();
        }
        // A flood can revisit the same page in thousands of different runs.
        // Keep its unique Arc in the table for flush to reuse.
        match &mut Arc::make_mut(&mut field.pages)[page] {
            Some(data) => std::mem::take(Arc::make_mut(data)),
            None => Page {
                sdf: {
                    let start = page * PAGE;
                    let mut data = vec![AIR; PAGE.min(field.len - start)];
                    if field.source.is_some() {
                        field.copy_row(start, &mut data);
                    }
                    data.into_boxed_slice()
                },
                ink: None,
                changes: 0,
                tree: None,
            },
        }
    }

    #[inline]
    pub fn set(&mut self, i: usize, distance: i16, ink: u8) {
        let page = i / PAGE;
        let offset = i % PAGE;
        let original = self.field.baseline(i);
        let data = match &mut self.active {
            Some((index, data)) if *index == page => data,
            _ => {
                let data = self.take_page(page);
                &mut self.active.insert((page, data)).1
            }
        };
        let old = data.sdf[offset];
        let old_ink = data.paint(offset);
        if let Some(tree) = &mut data.tree {
            // The first paint allocation also adds zero bytes to every
            // other leaf. Discard the old key layout in that case.
            if ink != 0 && data.ink.is_none() {
                data.tree = None;
            } else if old != distance || old_ink != ink {
                tree.touch(offset);
            }
        }
        if (old < 0) != (distance < 0) || (old < 0 && old_ink != ink) {
            if let Some(cache) = &mut self.field.moments {
                Arc::make_mut(cache).invalidate(page);
            }
        }
        if (old < 0) != (distance < 0) {
            self.field.blocks = None;
            if let Some(tracker) = &mut self.field.support {
                tracker.flip(i);
            }
        }
        let changed = original != old || old_ink != 0;
        let differs = original != distance || ink != 0;
        self.field.solids = self.field.solids - usize::from(old < 0) + usize::from(distance < 0);
        data.changes = data.changes - usize::from(changed) + usize::from(differs);
        data.sdf[offset] = distance;
        if ink != 0 || data.ink.is_some() {
            data.ink
                .get_or_insert_with(|| vec![0; data.sdf.len()].into_boxed_slice())[offset] = ink;
        }
    }
}

impl Drop for Writer<'_> {
    fn drop(&mut self) {
        self.flush();
    }
}

impl Index<usize> for Field {
    type Output = i16;

    #[inline]
    fn index(&self, i: usize) -> &i16 {
        if let Some(Some(page)) = self.pages.get(i / PAGE) {
            &page.sdf[i % PAGE]
        } else {
            self.source.as_ref().map_or(&AIR, |s| &s[i])
        }
    }
}

/// Heap payload retained by the given live volumes and their snapshots.
/// Count allocations once even when many instances share a template or edit.
#[derive(Default, Debug)]
pub struct FieldStorage {
    pub templates: usize,
    pub logical_bytes: usize,
    pub dense_bytes: usize,
    pub index_bytes: usize,
    pub block_bytes: usize,
    pub table_bytes: usize,
    pub edit_bytes: usize,
    pub pages: usize,
}

impl FieldStorage {
    pub fn measure<'a>(volumes: impl IntoIterator<Item = &'a Volume>) -> Self {
        use std::collections::HashSet;
        let mut sources = HashSet::new();
        let mut tables = HashSet::new();
        let mut pages = HashSet::new();
        let mut result = Self::default();
        for volume in volumes {
            let samples = &volume.base.samples;
            if sources.insert(Arc::as_ptr(samples)) {
                let (dense, ids, blocks) = samples.bytes();
                result.templates += 1;
                result.logical_bytes += samples.len() * 2;
                result.dense_bytes += dense;
                result.index_bytes += ids;
                result.block_bytes += blocks;
            }
            let table = &volume.field.pages;
            if !table.is_empty() && tables.insert(table.as_ptr()) {
                result.table_bytes += std::mem::size_of_val(&**table);
                for page in table.iter().flatten() {
                    if pages.insert(Arc::as_ptr(page)) {
                        result.pages += 1;
                        result.edit_bytes +=
                            page.sdf.len() * 2 + page.ink.as_ref().map_or(0, |ink| ink.len());
                    }
                }
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_rows_across_mixed_and_short_pages_then_release_on_restore() {
        let n = 3 * PAGE + 3;
        let mut expected = (0..n).map(|i| (i % 37) as i16 - 4).collect::<Vec<_>>();
        let count = expected.iter().filter(|d| **d < 0).count();
        let base = Arc::new(Samples::from(expected.clone()));
        let mut a = Field::from_source(&base, count);
        for i in [PAGE - 1, PAGE, 3 * PAGE + 2] {
            a.set(i, -20, 2);
            expected[i] = -20;
        }
        let mut row = vec![0; n - 3];
        a.copy_row(3, &mut row);
        assert_eq!(row, expected[3..]);
        assert_eq!(a.solid_count(), expected.iter().filter(|d| **d < 0).count());
        let mut b = a.clone();
        assert!(Arc::ptr_eq(&a.pages, &b.pages));
        b.set(PAGE, base[PAGE], 0);
        assert!(b.pages[1].is_none());
        assert_eq!(a.paint(PAGE), 2);
        assert_eq!(b.paint(PAGE), 0);
        assert!(Arc::ptr_eq(
            a.pages[0].as_ref().unwrap(),
            b.pages[0].as_ref().unwrap()
        ));
        b.set(PAGE - 1, base[PAGE - 1], 0);
        b.set(3 * PAGE + 2, base[3 * PAGE + 2], 0);
        assert!(b.pages.iter().all(Option::is_none));
        assert_eq!(b.solid_count(), count);
        assert!(b.iter().eq(base.iter()));
        assert!(a.iter().eq(expected.iter()));
    }

    #[test]
    fn incremental_counts_and_changes_match_a_dense_reference() {
        let len = 4 * PAGE + 13;
        for pristine in [AIR, -12] {
            let mut field = if pristine == AIR {
                Field::air(len)
            } else {
                Field::from_source(&Arc::new(vec![pristine; len].into()), len)
            };
            let mut dense = vec![(pristine, 0); len];
            let mut seed = 731u32;
            for batch in 0..24 {
                let snapshot = field.clone();
                let before = dense.clone();
                let mut writes = field.writer();
                for _ in 0..1500 {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let i = seed as usize % len;
                    let (d, ink) = match (seed >> 16) % 5 {
                        0 => (pristine, 0),
                        1 => (-12, 4),
                        2 => (-1, 0),
                        3 => (0, 0),
                        _ => (AIR, 0),
                    };
                    assert_eq!(writes.read(i), dense[i]);
                    writes.set(i, d, ink);
                    assert_eq!(writes.read(i), (d, ink));
                    dense[i] = (d, ink);
                }
                drop(writes);
                for (s, reference) in [(&field, &dense), (&snapshot, &before)] {
                    let mut changes = Vec::new();
                    s.visit_changes(|i, d, ink| changes.push((i, d, ink)));
                    assert_eq!(s.change_count(), changes.len());
                    assert!(
                        changes.into_iter().eq(reference
                            .iter()
                            .enumerate()
                            .filter(|(_, pair)| **pair != (pristine, 0))
                            .map(|(i, &(d, ink))| (i, d, ink))),
                        "batch {batch}"
                    );
                    assert!(s
                        .occupancy()
                        .into_iter()
                        .eq(reference.iter().map(|(d, _)| u8::from(*d < 0))));
                    assert_eq!(
                        s.solid_count(),
                        reference.iter().filter(|(d, _)| *d < 0).count()
                    );
                }
            }
        }
    }
}
