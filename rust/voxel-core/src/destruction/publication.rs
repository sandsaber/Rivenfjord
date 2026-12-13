//! Logical mesh payload waiting for publication. Count initialized vertices and
//! UV2 entries only, excluding spare capacity, map nodes and engine-side copies.
use super::mesh::{Tile, Vertex};
use std::mem::size_of;
use std::sync::{Arc, Mutex, MutexGuard};

fn tile_bytes(tile: &Tile) -> u64 {
    let vertices = tile.surfaces.values().map(Vec::len).sum::<usize>();
    let uv2 = tile.secondary_uv.values().map(Vec::len).sum::<usize>();
    (vertices * size_of::<Vertex>() + uv2 * size_of::<[f32; 2]>()) as u64
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TileBacklogStats {
    pub pending_bytes: u64,
    pub peak_bytes: u64,
    /// All bytes passed to track, including later cancellations.
    pub published_bytes: u64,
    pub taken_bytes: u64,
    pub discarded_bytes: u64,
}

/// Clones share a single ledger across producers, parent volumes and fragments.
#[derive(Clone, Default)]
pub struct TileBacklog(Arc<Mutex<TileBacklogStats>>);

impl TileBacklog {
    fn lock(&self) -> MutexGuard<'_, TileBacklogStats> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The snapshot always balances published = pending + taken + discarded.
    pub fn stats(&self) -> TileBacklogStats {
        *self.lock()
    }

    /// Charge a finished batch here, before sending a worker result or storing
    /// a synchronous rebuild. Moving the batch between owners keeps the charge.
    pub fn track(&self, tiles: Vec<Tile>) -> PendingTiles {
        let bytes = tiles.iter().map(tile_bytes).sum::<u64>();
        if bytes != 0 {
            let mut stats = self.lock();
            stats.pending_bytes += bytes;
            stats.published_bytes += bytes;
            stats.peak_bytes = stats.peak_bytes.max(stats.pending_bytes);
        }
        PendingTiles {
            tiles: tiles.into_iter(),
            backlog: (bytes != 0).then(|| self.clone()),
            remaining_bytes: bytes,
        }
    }
}

/// A single owner releases each tile once. Empty tiles still carry deletions.
#[derive(Default)]
pub struct PendingTiles {
    tiles: std::vec::IntoIter<Tile>,
    backlog: Option<TileBacklog>,
    remaining_bytes: u64,
}

impl PendingTiles {
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tiles.len() == 0
    }

    /// Ownership leaves the backlog here, before the consumer converts arrays.
    pub fn pop_front(&mut self) -> Option<Tile> {
        let tile = self.tiles.next()?;
        if let Some(backlog) = &self.backlog {
            let bytes = tile_bytes(&tile);
            self.remaining_bytes -= bytes;
            let mut stats = backlog.lock();
            stats.pending_bytes -= bytes;
            stats.taken_bytes += bytes;
        }
        Some(tile)
    }
}

impl Drop for PendingTiles {
    fn drop(&mut self) {
        if self.remaining_bytes == 0 {
            return;
        }
        if let Some(backlog) = &self.backlog {
            let mut stats = backlog.lock();
            stats.pending_bytes -= self.remaining_bytes;
            stats.discarded_bytes += self.remaining_bytes;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destruction::mesh::Slot;
    use crate::math::Vector3i;
    use std::sync::mpsc;

    const TRIANGLE: u64 = 3 * size_of::<Vertex>() as u64;

    fn tile(x: i32) -> Tile {
        let vertex = Vertex {
            position: Default::default(),
            normal: Default::default(),
            uv: [0.0; 2],
            color: [1.0; 4],
            tangent: [0.0; 4],
        };
        Tile {
            coordinate: Vector3i::new(x, 0, 0),
            surfaces: [(Slot::Original(0), vec![vertex; 3])].into(),
            secondary_uv: Default::default(),
        }
    }

    #[test]
    fn partial_drain_discards_only_unclaimed_tiles() {
        let backlog = TileBacklog::default();
        let mut batch = backlog.track(vec![tile(1), tile(2), tile(3)]);
        assert_eq!(batch.len(), 3);
        let taken = batch.pop_front().unwrap();
        assert_eq!(taken.coordinate.x, 1);
        assert_eq!(backlog.stats().pending_bytes, 2 * TRIANGLE);
        drop(batch);
        assert_eq!(
            backlog.stats(),
            TileBacklogStats {
                pending_bytes: 0,
                peak_bytes: 3 * TRIANGLE,
                published_bytes: 3 * TRIANGLE,
                taken_bytes: TRIANGLE,
                discarded_bytes: 2 * TRIANGLE,
            }
        );
    }

    #[test]
    fn abandoned_receiver_releases_queued_and_unsent_results() {
        let backlog = TileBacklog::default();
        let (tx, rx) = mpsc::channel();
        tx.send(backlog.track(vec![tile(1)])).unwrap();
        assert_eq!(backlog.stats().pending_bytes, TRIANGLE);
        drop(rx);
        assert!(tx.send(backlog.track(vec![tile(2)])).is_err());
        let stats = backlog.stats();
        assert_eq!(stats.pending_bytes, 0);
        assert_eq!(stats.discarded_bytes, 2 * TRIANGLE);
        assert_eq!(stats.peak_bytes, TRIANGLE);
    }

    #[test]
    fn concurrent_producers_share_one_peak() {
        let backlog = TileBacklog::default();
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|scope| {
            for x in 0..4 {
                let producer = backlog.clone();
                let tx = tx.clone();
                scope.spawn(move || tx.send(producer.track(vec![tile(x)])).unwrap());
            }
        });
        drop(tx);
        assert_eq!(backlog.stats().pending_bytes, 4 * TRIANGLE);
        for mut batch in rx {
            assert!(batch.pop_front().is_some());
            assert!(batch.is_empty());
        }
        let stats = backlog.stats();
        assert_eq!(stats.peak_bytes, 4 * TRIANGLE);
        assert_eq!(stats.pending_bytes, 0);
        assert_eq!(stats.taken_bytes, 4 * TRIANGLE);
        assert_eq!(stats.discarded_bytes, 0);
    }

    #[test]
    fn counts_only_live_vertices_and_present_uv2_across_slots() {
        let backlog = TileBacklog::default();
        let mut mixed = tile(1);
        let mut interior = mixed.surfaces[&Slot::Original(0)].clone();
        interior.reserve(20);
        mixed.surfaces.insert(Slot::Interior, interior);
        mixed
            .secondary_uv
            .insert(Slot::Original(0), vec![[0.0; 2]; 3]);
        let mut batch = backlog.track(vec![mixed]);
        let bytes = 2 * TRIANGLE + 3 * size_of::<[f32; 2]>() as u64;
        assert_eq!(backlog.stats().pending_bytes, bytes);
        assert!(batch.pop_front().is_some());
        assert_eq!(backlog.stats().taken_bytes, bytes);
        assert_eq!(backlog.stats().pending_bytes, 0);
    }

    #[test]
    fn zero_byte_deletions_are_still_delivered() {
        let backlog = TileBacklog::default();
        let mut deletion = tile(1);
        deletion.surfaces.clear();
        let mut batch = backlog.track(vec![deletion]);
        assert!(!batch.is_empty());
        assert!(batch.pop_front().is_some());
        assert!(batch.pop_front().is_none());
        assert_eq!(backlog.stats(), TileBacklogStats::default());
    }
}
