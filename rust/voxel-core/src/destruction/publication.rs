//! Logical mesh payload waiting for publication. Count initialized vertices,
//! UV2 entries and indices, excluding spare capacity and engine-side copies.
use super::mesh::{reduce_collision_triangles, Slot, Tile, Vertex};
use crate::math::{Vector3f, Vector3i};
use std::sync::{Arc, Mutex, MutexGuard};
use std::{
    collections::{BTreeMap, HashMap},
    mem::size_of,
};

/// CPU data for one tile. Slots without an index array keep their original
/// triangle list; indexed slots contain vertices in first-occurrence order.
pub struct PublishedTile {
    pub coordinate: Vector3i,
    pub surfaces: BTreeMap<Slot, Vec<Vertex>>,
    pub secondary_uv: BTreeMap<Slot, Vec<[f32; 2]>>,
    pub indices: BTreeMap<Slot, Vec<u32>>,
}

impl From<Tile> for PublishedTile {
    fn from(tile: Tile) -> Self {
        Self {
            coordinate: tile.coordinate,
            surfaces: tile.surfaces,
            secondary_uv: tile.secondary_uv,
            indices: BTreeMap::new(),
        }
    }
}

/// Opt-in retention between visual upload and a quiet period. Move the
/// original buffers to a worker and republish only tiles that got smaller.
/// Indexed replacement needs the same welding policy, so skip it for now.
#[derive(Default)]
pub struct CutBatch {
    tiles: Vec<(PublishedTile, usize)>,
    bytes: usize,
}

impl CutBatch {
    pub fn retain(&mut self, tile: PublishedTile) {
        self.keep(tile, 1);
    }

    /// The cost of re-uploading a visual tile includes every surface.
    /// Require both an absolute saving and 8% of its original triangles.
    /// The smooth fixture paid for a scan without a single replacement.
    pub fn retain_adaptive(&mut self, tile: PublishedTile, mode: super::volume::Mode) {
        if mode == super::volume::Mode::Cubes {
            let triangles = tile.surfaces.values().map(Vec::len).sum::<usize>() / 3;
            self.keep(tile, 48.max((triangles * 2).div_ceil(25)));
        }
    }

    fn keep(&mut self, tile: PublishedTile, minimum: usize) {
        const LIMIT: usize = 32 * 1024 * 1024;
        if !tile.indices.is_empty()
            || tile
                .surfaces
                .get(&Slot::Interior)
                .is_none_or(|v| v.len() < 36 || v.len() / 3 <= minimum)
        {
            return;
        }
        let bytes = tile.bytes() as usize;
        if bytes <= LIMIT - self.bytes {
            self.tiles.push((tile, minimum));
            self.bytes += bytes;
        }
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn reduce(self) -> Vec<Tile> {
        self.tiles
            .into_iter()
            .filter_map(|(tile, minimum)| {
                let mut tile = tile.expand();
                (tile.simplify_cut() >= minimum).then_some(tile)
            })
            .collect()
    }
}

/// Exact, bitwise key: even a difference at a UV, tangent, color or normal
/// seam keeps the original corner. Each slot has a separate map.
fn vertex_key(vertex: &Vertex, uv2: Option<[f32; 2]>) -> [u32; 18] {
    let mut key = [0; 18];
    key[..3].copy_from_slice(
        &[vertex.position.x, vertex.position.y, vertex.position.z].map(f32::to_bits),
    );
    key[3..6]
        .copy_from_slice(&[vertex.normal.x, vertex.normal.y, vertex.normal.z].map(f32::to_bits));
    key[6..8].copy_from_slice(&vertex.uv.map(f32::to_bits));
    key[8..12].copy_from_slice(&vertex.color.map(f32::to_bits));
    key[12..16].copy_from_slice(&vertex.tangent.map(f32::to_bits));
    if let Some(uv2) = uv2 {
        key[16..].copy_from_slice(&uv2.map(f32::to_bits));
    }
    key
}

fn weld_surface(vertices: &mut Vec<Vertex>, uv2: Option<&mut Vec<[f32; 2]>>) -> Option<Vec<u32>> {
    let count = vertices.len();
    if !count.is_multiple_of(3)
        || count > i32::MAX as usize
        || uv2.as_ref().is_some_and(|uv2| uv2.len() != count)
    {
        return None;
    }
    let stride = size_of::<Vertex>() + usize::from(uv2.is_some()) * size_of::<[f32; 2]>();
    let mut map = HashMap::with_capacity(count / 2);
    let mut first = Vec::new();
    let mut indices = Vec::with_capacity(count);
    for (i, vertex) in vertices.iter().enumerate() {
        let key = vertex_key(vertex, uv2.as_ref().map(|uv2| uv2[i]));
        let index = *map.entry(key).or_insert_with(|| {
            first.push(i);
            (first.len() - 1) as u32
        });
        indices.push(index);
    }
    if first.len() * stride + count * size_of::<u32>() >= count * stride {
        return None;
    }
    drop(map);
    // The representatives are in ascending input order. Compact in place
    // without overwriting an unread representative, then release spare space.
    for (dst, &src) in first.iter().enumerate() {
        vertices[dst] = vertices[src];
    }
    vertices.truncate(first.len());
    vertices.shrink_to_fit();
    if let Some(uv2) = uv2 {
        for (dst, &src) in first.iter().enumerate() {
            uv2[dst] = uv2[src];
        }
        uv2.truncate(first.len());
        uv2.shrink_to_fit();
    }
    Some(indices)
}

impl PublishedTile {
    fn indexed(tile: Tile) -> Self {
        let mut tile = Self::from(tile);
        for (&slot, vertices) in &mut tile.surfaces {
            if let Some(indices) = weld_surface(vertices, tile.secondary_uv.get_mut(&slot)) {
                tile.indices.insert(slot, indices);
            }
        }
        tile
    }

    fn bytes(&self) -> u64 {
        let vertices = self.surfaces.values().map(Vec::len).sum::<usize>();
        let uv2 = self.secondary_uv.values().map(Vec::len).sum::<usize>();
        let indices = self.indices.values().map(Vec::len).sum::<usize>();
        (vertices * size_of::<Vertex>() + uv2 * size_of::<[f32; 2]>() + indices * size_of::<u32>())
            as u64
    }

    fn triangles(&self) -> impl Iterator<Item = [Vector3f; 3]> + '_ {
        self.surfaces.iter().flat_map(|(slot, vertices)| {
            let indices = self.indices.get(slot);
            let count = indices.map_or(vertices.len(), Vec::len);
            (0..count / 3).map(move |i| {
                std::array::from_fn(|j| {
                    let corner = i * 3 + j;
                    let index = indices.map_or(corner, |indices| indices[corner] as usize);
                    vertices[index].position
                })
            })
        })
    }

    /// Opt-in static collision reduction reads the original triangle order
    /// through the index buffer. There is no separate pending collision mesh.
    pub fn reduced_collision_faces(&self) -> Option<Vec<Vector3f>> {
        if self.indices.iter().any(|(slot, indices)| {
            indices.is_empty()
                || !indices.len().is_multiple_of(3)
                || self
                    .surfaces
                    .get(slot)
                    .is_none_or(|vertices| indices.iter().any(|&i| i as usize >= vertices.len()))
        }) {
            return None;
        }
        if self.surfaces.iter().any(|(slot, vertices)| {
            !self
                .indices
                .get(slot)
                .map_or(vertices.len(), Vec::len)
                .is_multiple_of(3)
        }) {
            return None;
        }
        let count = self
            .surfaces
            .iter()
            .map(|(slot, vertices)| self.indices.get(slot).map_or(vertices.len(), Vec::len))
            .sum();
        reduce_collision_triangles(count, || self.triangles())
    }

    /// Keep the original non-indexed Tile API available to CPU consumers.
    fn expand(mut self) -> Tile {
        for (slot, indices) in self.indices {
            if let Some(vertices) = self.surfaces.get_mut(&slot) {
                *vertices = indices.iter().map(|&i| vertices[i as usize]).collect();
            }
            if let Some(uv2) = self.secondary_uv.get_mut(&slot) {
                *uv2 = indices.iter().map(|&i| uv2[i as usize]).collect();
            }
        }
        Tile {
            coordinate: self.coordinate,
            surfaces: self.surfaces,
            secondary_uv: self.secondary_uv,
        }
    }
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
        self.track_payload(tiles.into_iter().map(PublishedTile::from).collect())
    }

    /// Coordinated publication may index visual attributes before the worker
    /// result crosses to the owner. Never retain a larger index payload.
    pub fn track_indexed(&self, tiles: Vec<Tile>) -> PendingTiles {
        self.track_payload(tiles.into_iter().map(PublishedTile::indexed).collect())
    }

    fn track_payload(&self, tiles: Vec<PublishedTile>) -> PendingTiles {
        let bytes = tiles.iter().map(PublishedTile::bytes).sum::<u64>();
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
    tiles: std::vec::IntoIter<PublishedTile>,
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
        self.pop_front_published().map(PublishedTile::expand)
    }

    pub fn pop_front_published(&mut self) -> Option<PublishedTile> {
        let tile = self.tiles.next()?;
        if let Some(backlog) = &self.backlog {
            let bytes = tile.bytes();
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

    #[test]
    fn indexed_publication_preserves_all_corner_attributes_and_ledger() {
        let mut original = tile(1);
        let base = original.surfaces[&Slot::Original(0)][0];
        let mut variants = [base; 9];
        variants[1].uv[0] = 0.125;
        variants[2].tangent[0] = 0.1;
        variants[3].color[2] = 0.5;
        variants[4].normal.x = 0.25;
        variants[5].position.y = 1.0;
        variants[6].position.x = -0.0;
        // Two additional corners differ only in their second chart.
        let mut secondary = [[0.0; 2]; 9];
        secondary[7][0] = 0.25;
        secondary[8][1] = 0.75;
        original.surfaces.insert(
            Slot::Original(0),
            variants.iter().copied().cycle().take(36).collect(),
        );
        original.secondary_uv.insert(
            Slot::Original(0),
            secondary.iter().copied().cycle().take(36).collect(),
        );
        original.surfaces.insert(Slot::Built(1), vec![base; 6]);
        original
            .surfaces
            .insert(Slot::Interior, vec![variants[0], variants[1], variants[2]]);
        let copy = || Tile {
            coordinate: original.coordinate,
            surfaces: original.surfaces.clone(),
            secondary_uv: original.secondary_uv.clone(),
        };
        let raw_bytes = (45 * size_of::<Vertex>() + 36 * size_of::<[f32; 2]>()) as u64;
        let indexed_bytes =
            (13 * size_of::<Vertex>() + 9 * size_of::<[f32; 2]>() + 42 * size_of::<u32>()) as u64;
        assert!(indexed_bytes < raw_bytes);

        let backlog = TileBacklog::default();
        let mut batch = backlog.track_indexed(vec![copy(), copy()]);
        assert_eq!(backlog.stats().pending_bytes, indexed_bytes * 2);
        let payload = batch.pop_front_published().unwrap();
        assert_eq!(
            payload.indices[&Slot::Original(0)],
            (0..9).cycle().take(36).collect::<Vec<_>>()
        );
        assert_eq!(payload.indices[&Slot::Built(1)], vec![0; 6]);
        assert!(!payload.indices.contains_key(&Slot::Interior));
        assert_eq!(payload.bytes(), indexed_bytes);
        // The legacy CPU accessor expands back to the exact original Tile.
        for expanded in [payload.expand(), batch.pop_front().unwrap()] {
            assert_eq!(expanded.coordinate, original.coordinate);
            assert_eq!(expanded.secondary_uv, original.secondary_uv);
            let keys = |tile: &Tile, slot: Slot| {
                tile.surfaces[&slot]
                    .iter()
                    .enumerate()
                    .map(|(i, v)| vertex_key(v, tile.secondary_uv.get(&slot).map(|uv2| uv2[i])))
                    .collect::<Vec<_>>()
            };
            for slot in original.surfaces.keys() {
                assert_eq!(keys(&expanded, *slot), keys(&original, *slot));
            }
        }
        assert_eq!(backlog.stats().taken_bytes, indexed_bytes * 2);
        assert_eq!(backlog.stats().pending_bytes, 0);
        drop(backlog.track_indexed(vec![copy()]));
        assert_eq!(backlog.stats().discarded_bytes, indexed_bytes);

        let mut legacy = backlog.track(vec![copy()]);
        let payload = legacy.pop_front_published().unwrap();
        assert!(payload.indices.is_empty());
        assert_eq!(payload.bytes(), raw_bytes);
    }

    #[test]
    fn indexed_collision_reduction_reconstructs_the_original_rectangle() {
        let mut rectangle = tile(1);
        let base = rectangle.surfaces[&Slot::Original(0)][0];
        let mut vertices = Vec::new();
        for y in 0..4 {
            for x in 0..6 {
                let point = |dx, dy| Vertex {
                    position: Vector3f::new((x + dx) as f32, (y + dy) as f32, 1.0),
                    ..base
                };
                let [a, b, c, d] = [point(0, 0), point(1, 0), point(1, 1), point(0, 1)];
                vertices.extend([a, b, c, c, d, a]);
            }
        }
        rectangle.surfaces.insert(Slot::Original(0), vertices);
        let expected = rectangle.reduced_collision_faces().unwrap();
        let mut indexed = PublishedTile::indexed(rectangle);
        assert!(!indexed.indices.is_empty());
        assert_eq!(indexed.reduced_collision_faces(), Some(expected));
        // The opt-in CPU reducer rejects malformed publicly supplied indices.
        let valid = indexed.indices[&Slot::Original(0)].clone();
        indexed.indices.get_mut(&Slot::Original(0)).unwrap()[0] = u32::MAX;
        assert!(indexed.reduced_collision_faces().is_none());
        indexed.indices.insert(Slot::Original(0), vec![0; 4]);
        assert!(indexed.reduced_collision_faces().is_none());
        indexed.indices.insert(Slot::Original(0), Vec::new());
        assert!(indexed.reduced_collision_faces().is_none());
        indexed.indices.insert(Slot::Original(0), valid);
        indexed.indices.insert(Slot::Original(2), vec![0; 3]);
        assert!(indexed.reduced_collision_faces().is_none());
    }
}
