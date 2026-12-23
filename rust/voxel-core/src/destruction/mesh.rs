//! Local rebuilds with a one-cell derivative halo. Cubes share the same
//! sample positions as Transvoxel, with faces halfway between neighbours.
use super::parallel::Helpers;
use super::source::TileProjector;
use super::volume::{index, Mode, Volume, AIR, TILE};
use crate::math::{
    conv::{round_to_int, vec3i_to_vec3f as float},
    vector3::math as v,
    Color8, Vector3f, Vector3i,
};
use crate::meshers::{
    cubes::{simple::build_simple_cubes, CubesArrays},
    transvoxel::{
        build_regular_mesh, BuildRegularMeshParams, Cache, MeshArrays, RegularMesherInput,
    },
};
use std::collections::BTreeMap;

mod collision;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Original(u16),
    Interior,
    Built(u8),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Finish {
    Source,
    Interior,
    Built(u8),
}

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub position: Vector3f,
    pub normal: Vector3f,
    pub uv: [f32; 2],
    pub color: [f32; 4],
    pub tangent: [f32; 4],
}

#[derive(Debug)]
pub struct Tile {
    pub coordinate: Vector3i,
    /// Non-indexed triangles. Attributes may differ across a texture seam.
    pub surfaces: BTreeMap<Slot, Vec<Vertex>>,
    /// Allocated only for source surfaces that actually carry a second chart.
    pub secondary_uv: BTreeMap<Slot, Vec<[f32; 2]>>,
}

impl Tile {
    pub(super) fn simplify_cut(&mut self) -> usize {
        let Some(before) = self.surfaces.get(&Slot::Interior).map(Vec::len) else {
            return 0;
        };
        collision::simplify_interior(self);
        (before - self.surfaces[&Slot::Interior].len()) / 3
    }

    /// Optional exact reduction of static collision triangles. The full
    /// visual mesh is retained, and irregular geometry uses its original faces.
    pub fn reduced_collision_faces(&self) -> Option<Vec<Vector3f>> {
        collision::reduce(self)
    }
}

pub(super) fn reduce_collision_triangles<I>(
    vertex_count: usize,
    triangles: impl Fn() -> I,
) -> Option<Vec<Vector3f>>
where
    I: Iterator<Item = [Vector3f; 3]>,
{
    collision::reduce_triangles(vertex_count, triangles)
}

const OVER_BUDGET: &str = "surface budget exceeded, increase pitch";
// A regular cell emits up to five triangles. Three different finishes
// split each triangle into six. Cubes emit at most (TILE+1) × TILE²
// quads per axis, below the same bound.
const TILE_VERTICES: usize = (TILE as usize).pow(3) * 5 * 6 * 3;

struct TileQueue<'a> {
    pending: std::slice::IterMut<'a, Tile>,
    remaining: Option<usize>,
    active: usize,
}

impl<'a> TileQueue<'a> {
    fn claim(&mut self, completed: Option<usize>) -> Result<Option<&'a mut Tile>, &'static str> {
        if let Some(used) = completed {
            self.active -= 1;
            self.remaining = self.remaining.and_then(|left| left.checked_sub(used));
        }
        let left = self.remaining.ok_or(OVER_BUDGET)?;
        // Retire helpers as the worst-case output of outstanding tiles
        // approaches the budget. The last worker drains even empty tiles.
        if self.active != 0 && self.active >= left / TILE_VERTICES {
            return Ok(None);
        }
        let slot = self.pending.next();
        self.active += usize::from(slot.is_some());
        Ok(slot)
    }
}

struct Grid {
    size: Vector3i,
    values: Vec<i16>,
}
const EDGE_MARGIN: f32 = 0.01;

fn field_value(value: i16) -> f32 {
    // The regular mesher uses inverted distances and a strict < 0
    // comparison. A zero sample is air in both the physics and cube grids.
    if value == 0 {
        -0.5 / 256.0
    } else {
        -f32::from(value) / 256.0
    }
}
impl RegularMesherInput for Grid {
    fn len(&self) -> usize {
        self.values.len()
    }
    fn block_size(&self) -> Vector3i {
        self.size
    }
    fn sample_f32(&self, i: usize) -> f32 {
        field_value(self.values[i])
    }
}

impl Volume {
    // Trace an actual solid/air transition. Proximity to the source plane
    // alone mistakes rounded edges for cuts and shallow cuts for exterior.
    fn edge_finish(&self, mut solid: Vector3i, mut air: Vector3i) -> Finish {
        if self.field[index(solid, self.size)] >= 0 {
            std::mem::swap(&mut solid, &mut air);
        }
        let ink = self.field.paint(index(solid, self.size));
        if ink != 0 {
            return Finish::Built(ink);
        }
        // A fragment has a tight local grid, but still uses the original
        // source field for its material mapping.
        let original = |p| self.base.samples[index(self.offset + p, self.base.size)] < 0;
        if original(solid) && !original(air) {
            Finish::Source
        } else {
            Finish::Interior
        }
    }

    fn crossing(&self, point: Vector3f) -> (Vector3f, Finish) {
        // Transvoxel clamps each crossing inside a lattice edge. Exactly
        // one component is fractional apart from interpolation roundoff.
        let mut a = round_to_int(point);
        let diff = point - float(a);
        let axis = v::get_longest_axis(diff).as_index();
        if diff[axis] < 0.0 {
            a[axis] -= 1;
        }
        let mut b = a;
        b[axis] += 1;
        // Interpolate in the source grid so a crop or a different tile
        // origin cannot move shared vertices by a few floating-point bits.
        let low = field_value(self.field[index(a, self.size)]);
        let high = field_value(self.field[index(b, self.size)]);
        let t = (high / (high - low)).clamp(EDGE_MARGIN, 1.0 - EDGE_MARGIN);
        let mut p = float(a + self.offset);
        p[axis] += 1.0 - t;
        (
            self.base.origin + p * self.base.pitch,
            self.edge_finish(a, b),
        )
    }

    /// Upload empty tiles too, so a deleted wall loses both mesh and collision.
    pub fn rebuild(&mut self) -> Result<Vec<Tile>, &'static str> {
        self.rebuild_with_budget(&mut 3_000_000)
    }

    /// Share a single vertex budget between the source and all of its islands.
    pub fn rebuild_with_budget(
        &mut self,
        remaining: &mut usize,
    ) -> Result<Vec<Tile>, &'static str> {
        // A small local brush usually touches only a few tiles. Reserve
        // helpers for wider damage and the first publication of an object.
        let desired = if self.dirty.len() >= 12 {
            self.dirty.len().div_ceil(6)
        } else {
            1
        };
        let helpers = Helpers::reserve(desired, 8.min(*remaining / TILE_VERTICES));
        let mut tiles: Vec<_> = self
            .dirty
            .iter()
            .map(|&[x, y, z]| Tile {
                coordinate: Vector3i::new(x, y, z),
                surfaces: BTreeMap::new(),
                secondary_uv: BTreeMap::new(),
            })
            .collect();
        let balance = self.fill_tiles(&mut tiles, *remaining, &helpers)?;
        *remaining = balance;
        self.dirty.clear();
        Ok(tiles)
    }

    fn fill_tiles(
        &self,
        tiles: &mut [Tile],
        limit: usize,
        helpers: &Helpers,
    ) -> Result<usize, &'static str> {
        let fill = |tile: &mut Tile, cache: &mut Cache| {
            self.fill_tile(tile, cache);
            if self.simplify_cuts {
                collision::simplify_interior(tile);
            }
            tile.surfaces.values().map(Vec::len).sum::<usize>()
        };
        if helpers.threads() == 1 {
            let mut cache = Cache::default();
            return tiles.iter_mut().try_fold(limit, |left, tile| {
                left.checked_sub(fill(tile, &mut cache)).ok_or(OVER_BUDGET)
            });
        }
        // Each worker owns a disjoint output slot. Charge its finished tile
        // when requesting the next one, including on the last iteration.
        // None cancels further work. Only a complete batch consumes budget.
        let work = std::sync::Mutex::new(TileQueue {
            pending: tiles.iter_mut(),
            remaining: Some(limit),
            active: 0,
        });
        helpers.run("RivenTile", || {
            let mut cache = Cache::default();
            let mut used = None;
            loop {
                let slot = work
                    .lock()
                    .map_err(|_| "tile worker stopped")?
                    .claim(used)?;
                let Some(tile) = slot else { return Ok(()) };
                used = Some(fill(tile, &mut cache));
            }
        })?;
        work.into_inner()
            .map_err(|_| "tile worker stopped")?
            .remaining
            .ok_or(OVER_BUDGET)
    }

    fn fill_tile(&self, tile: &mut Tile, cache: &mut Cache) {
        let start = tile.coordinate * TILE;
        let smooth = self.mode == Mode::Smooth;
        let size = (self.size - start).min(Vector3i::splat(TILE))
            + Vector3i::splat(if smooth { 3 } else { 2 });
        let mut values = vec![AIR; (size.x * size.y * size.z) as usize];
        let mut solid = false;
        let mut empty = false;
        // The extra padding on the lower side is shared. Only the lower
        // cube tile emits a face on an internal plane.
        let lower = if smooth {
            Vector3i::zero()
        } else {
            start.min(Vector3i::splat(1))
        };
        for z in 0..size.z {
            for x in 0..size.x {
                let col = Vector3i::new(x, 0, z);
                let mut src = start + col.max(lower) - Vector3i::splat(1);
                src.y = start.y - 1;
                if src.x < 0 || src.z < 0 || src.x >= self.size.x || src.z >= self.size.z {
                    empty = true;
                    continue;
                }
                let dst = index(col, size);
                let row = &mut values[dst..dst + size.y as usize];
                let lo = (-src.y).max(0);
                let hi = size.y.min(self.size.y - src.y);
                let k = index(src + Vector3i::new(0, lo, 0), self.size);
                self.field.copy_row(k, &mut row[lo as usize..hi as usize]);
                if lower.y == 1 {
                    row[0] = row[1];
                }
                solid |= row.iter().any(|d| *d < 0);
                empty |= row.iter().any(|d| *d >= 0);
            }
        }
        if !solid || !empty {
            return;
        }
        let (positions, normals, indices, offset) = if smooth {
            let mut arrays = MeshArrays::default();
            build_regular_mesh(
                &Grid { size, values },
                &BuildRegularMeshParams {
                    lod_index: 0,
                    edge_clamp_margin: EDGE_MARGIN,
                },
                cache,
                &mut arrays,
            );
            (
                arrays.vertices,
                arrays.normals,
                arrays.indices,
                float(start),
            )
        } else {
            // Individual faces keep UV islands and per-cell material IDs intact.
            let ids: Vec<u32> = values.into_iter().map(|d| u32::from(d < 0)).collect();
            let mut arrays = [CubesArrays::default(), CubesArrays::default()];
            build_simple_cubes(&mut arrays, &ids, [size.x, size.y, size.z], |id| {
                Color8::new(255, 255, 255, if id == 0 { 0 } else { 255 })
            });
            let [a, _] = arrays;
            (
                a.positions,
                a.normals,
                a.indices,
                float(start) - Vector3f::splat(0.5),
            )
        };
        let crossings: Vec<_> = if smooth {
            positions
                .iter()
                .map(|p| self.crossing(*p + offset))
                .collect()
        } else {
            Vec::new()
        };
        let mut projector = TileProjector::new(&self.base.source);
        for tri in indices.chunks_exact(3) {
            let ids = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let grid = ids.map(|i| offset + positions[i]);
            let points = if smooth {
                ids.map(|i| crossings[i].0)
            } else {
                grid.map(|p| self.base.origin + (float(self.offset) + p) * self.base.pitch)
            };
            let normals = ids.map(|i| normals[i]);
            let face = v::normalized(v::cross(points[2] - points[0], points[1] - points[0]));
            if v::length_squared(face) < 0.5 {
                continue;
            }
            if smooth {
                let materials = ids.map(|i| crossings[i].1);
                split_finishes(points, normals, materials, |points, normals, finish| {
                    self.emit(tile, &mut projector, points, normals, face, finish);
                });
            } else {
                let center = (grid[0] + grid[1] + grid[2]) / 3.0;
                let finish = self.edge_finish(
                    round_to_int(center - face * 0.5),
                    round_to_int(center + face * 0.5),
                );
                self.emit(tile, &mut projector, points, normals, face, finish);
            }
        }
    }

    fn emit(
        &self,
        tile: &mut Tile,
        projector: &mut TileProjector<'_>,
        points: [Vector3f; 3],
        normals: [Vector3f; 3],
        face: Vector3f,
        finish: Finish,
    ) {
        let (slot, uv, colors) = match finish {
            Finish::Source => {
                let samples = projector.project(points, face, self.base.pitch);
                let slot = Slot::Original(samples[0].surface);
                if let [Some(a), Some(b), Some(c)] = samples.map(|s| s.uv2) {
                    tile.secondary_uv.entry(slot).or_default().extend([a, b, c]);
                }
                (slot, samples.map(|s| s.uv), samples.map(|s| s.color))
            }
            Finish::Built(id) => (
                Slot::Built(id),
                points.map(|p| cut_uv(p, face)),
                [[1.0; 4]; 3],
            ),
            Finish::Interior => (
                Slot::Interior,
                points.map(|p| cut_uv(p, face)),
                [[1.0; 4]; 3],
            ),
        };
        let vertices = tile.surfaces.entry(slot).or_default();
        let (tangent, bitangent) = tangents(points, uv);
        for i in 0..3 {
            let normal = if v::length_squared(normals[i]) > 0.5 {
                normals[i]
            } else {
                face
            };
            let mut t = v::normalized(tangent - normal * v::dot(tangent, normal));
            if v::length_squared(t) < 0.5 {
                let axis = if normal.x.abs() < 0.8 {
                    Vector3f::new(1.0, 0.0, 0.0)
                } else {
                    Vector3f::new(0.0, 1.0, 0.0)
                };
                t = v::normalized(v::cross(axis, normal));
            }
            let hand = if v::dot(v::cross(normal, t), bitangent) < 0.0 {
                -1.0
            } else {
                1.0
            };
            vertices.push(Vertex {
                position: points[i],
                normal,
                uv: uv[i],
                color: colors[i],
                tangent: [t.x, t.y, t.z, hand],
            });
        }
    }
}

/// A mixed triangle straddles the boundary between two or three finishes.
/// Cut its edges at the same midpoints on both neighbours to keep the surface
/// closed, and preserve the original triangle plane and winding.
fn split_finishes(
    points: [Vector3f; 3],
    normals: [Vector3f; 3],
    finishes: [Finish; 3],
    mut emit: impl FnMut([Vector3f; 3], [Vector3f; 3], Finish),
) {
    if finishes[0] == finishes[1] && finishes[1] == finishes[2] {
        emit(points, normals, finishes[0]);
        return;
    }
    let split = |i: usize, j: usize| {
        (
            (points[i] + points[j]) * 0.5,
            v::normalized(normals[i] + normals[j]),
        )
    };
    for i in 0..3 {
        let j = (i + 1) % 3;
        let k = (i + 2) % 3;
        if finishes[j] == finishes[k] {
            let (ab, nab) = split(i, j);
            let (ca, nca) = split(k, i);
            emit([points[i], ab, ca], [normals[i], nab, nca], finishes[i]);
            emit(
                [ab, points[j], points[k]],
                [nab, normals[j], normals[k]],
                finishes[j],
            );
            emit([ab, points[k], ca], [nab, normals[k], nca], finishes[j]);
            return;
        }
    }
    let center = (points[0] + points[1] + points[2]) / 3.0;
    let n = v::normalized(normals[0] + normals[1] + normals[2]);
    for i in 0..3 {
        let (ab, nab) = split(i, (i + 1) % 3);
        let (ca, nca) = split(i, (i + 2) % 3);
        emit([points[i], ab, center], [normals[i], nab, n], finishes[i]);
        emit([points[i], center, ca], [normals[i], n, nca], finishes[i]);
    }
}

fn cut_uv(p: Vector3f, face: Vector3f) -> [f32; 2] {
    let n = v::abs(face);
    if n.y >= n.x && n.y >= n.z {
        [p.x, p.z]
    } else if n.x >= n.z {
        [p.z, -p.y]
    } else {
        [p.x, -p.y]
    }
}

fn tangents(p: [Vector3f; 3], uv: [[f32; 2]; 3]) -> (Vector3f, Vector3f) {
    let a = p[1] - p[0];
    let b = p[2] - p[0];
    let u = uv[1][0] - uv[0][0];
    let v = uv[1][1] - uv[0][1];
    let s = uv[2][0] - uv[0][0];
    let t = uv[2][1] - uv[0][1];
    let det = u * t - s * v;
    if !det.is_finite() || det.abs() < 1e-12 {
        return (a, b);
    }
    let tangent = (a * t - b * v) / det;
    let bitangent = (b * u - a * s) / det;
    if v::length_squared(tangent).is_finite() && v::length_squared(bitangent).is_finite() {
        (tangent, bitangent)
    } else {
        (a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::meshers::transvoxel::regular_tables::REGULAR_CELL_DATA;

    fn queue(tiles: &mut [Tile], limit: usize) -> TileQueue<'_> {
        TileQueue {
            pending: tiles.iter_mut(),
            remaining: Some(limit),
            active: 0,
        }
    }

    fn tiles() -> [Tile; 5] {
        std::array::from_fn(|i| Tile {
            coordinate: Vector3i::new(i as i32, 0, 0),
            surfaces: BTreeMap::new(),
            secondary_uv: BTreeMap::new(),
        })
    }

    #[test]
    fn workers_retire_before_overcommitting_the_remaining_vertices() {
        assert!(REGULAR_CELL_DATA
            .iter()
            .all(|cell| cell.triangle_count() <= 5));
        assert!(3 * (TILE + 1) * TILE * TILE * 6 <= TILE_VERTICES as i32);
        let mut tiles = tiles();
        let mut batch = queue(&mut tiles, TILE_VERTICES * 2);
        assert_eq!(batch.claim(None).unwrap().unwrap().coordinate.x, 0);
        assert_eq!(batch.claim(None).unwrap().unwrap().coordinate.x, 1);
        assert!(batch.claim(None).unwrap().is_none());
        assert!(batch.claim(Some(3)).unwrap().is_none());
        assert_eq!(
            batch
                .claim(Some(TILE_VERTICES))
                .unwrap()
                .unwrap()
                .coordinate
                .x,
            2
        );
        assert_eq!(
            batch
                .claim(Some(TILE_VERTICES - 3))
                .unwrap()
                .unwrap()
                .coordinate
                .x,
            3
        );
        assert_eq!(batch.claim(Some(0)).unwrap().unwrap().coordinate.x, 4);
        assert!(batch.claim(Some(0)).unwrap().is_none());
        assert_eq!(batch.active, 0);
        assert_eq!(batch.remaining, Some(0));
    }

    #[test]
    fn last_tile_can_cancel_the_batch_without_claiming_another_slot() {
        let mut tiles = tiles();
        let mut batch = queue(&mut tiles[..1], 0);
        assert!(batch.claim(None).unwrap().is_some());
        assert_eq!(batch.claim(Some(3)).unwrap_err(), OVER_BUDGET);
        assert!(batch.claim(None).is_err());
    }
}
