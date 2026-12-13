//! Local rebuilds with a one-cell derivative halo. Cubes share the same
//! sample positions as Transvoxel, with faces halfway between neighbours.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Slot {
    Original(u16),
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
}

struct Grid {
    size: Vector3i,
    values: Vec<i16>,
}
impl RegularMesherInput for Grid {
    fn len(&self) -> usize {
        self.values.len()
    }
    fn block_size(&self) -> Vector3i {
        self.size
    }
    fn sample_f32(&self, i: usize) -> f32 {
        // The regular mesher uses inverted distances and a strict < 0
        // comparison. A zero sample is air in both the physics and cube grids.
        if self.values[i] == 0 {
            -0.5 / 256.0
        } else {
            -f32::from(self.values[i]) / 256.0
        }
    }
}

impl Volume {
    /// Upload empty tiles too, so a deleted wall loses both mesh and collision.
    pub fn rebuild(&mut self) -> Result<Vec<Tile>, &'static str> {
        self.rebuild_with_budget(&mut 3_000_000)
    }

    /// Share a single vertex budget between the source and all of its islands.
    pub fn rebuild_with_budget(
        &mut self,
        remaining: &mut usize,
    ) -> Result<Vec<Tile>, &'static str> {
        let mut tiles = Vec::with_capacity(self.dirty.len());
        let mut cache = Cache::default();
        let mut total = 0usize;
        for &[x, y, z] in &self.dirty {
            let at = Vector3i::new(x, y, z);
            let tile = self.tile(at, &mut cache);
            total += tile.surfaces.values().map(Vec::len).sum::<usize>();
            if total > *remaining {
                return Err("surface budget exceeded, increase pitch");
            }
            tiles.push(tile);
        }
        *remaining -= total;
        self.dirty.clear();
        Ok(tiles)
    }

    fn tile(&self, coordinate: Vector3i, cache: &mut Cache) -> Tile {
        let start = coordinate * TILE;
        let mut tile = Tile {
            coordinate,
            surfaces: BTreeMap::new(),
        };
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
                row[lo as usize..hi as usize].copy_from_slice(&self.sdf[k..k + (hi - lo) as usize]);
                if lower.y == 1 {
                    row[0] = row[1];
                }
                solid |= row.iter().any(|d| *d < 0);
                empty |= row.iter().any(|d| *d >= 0);
            }
        }
        if !solid || !empty {
            return tile;
        }
        let (positions, normals, indices, offset) = if smooth {
            let mut arrays = MeshArrays::default();
            build_regular_mesh(
                &Grid { size, values },
                &BuildRegularMeshParams {
                    lod_index: 0,
                    edge_clamp_margin: 0.01,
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
        let origin = self.origin();
        for tri in indices.chunks_exact(3) {
            let ids = [tri[0] as usize, tri[1] as usize, tri[2] as usize];
            let grid = ids.map(|i| offset + positions[i]);
            let points = grid.map(|p| origin + p * self.base.pitch);
            let normals = ids.map(|i| normals[i]);
            let face = v::normalized(v::cross(points[2] - points[0], points[1] - points[0]));
            if v::length_squared(face) < 0.5 {
                continue;
            }
            let probe = round_to_int((grid[0] + grid[1] + grid[2]) / 3.0 - face * 0.5)
                .clamp(Vector3i::zero(), self.size - Vector3i::splat(1));
            let ink = self.paint[index(probe, self.size)];
            let projection = self.base.source.project_face(points);
            let tolerance = if smooth { 0.45 } else { 0.88 };
            let slot = if ink != 0 {
                Slot::Built(ink)
            } else if projection
                .iter()
                .all(|s| s.distance.abs() <= tolerance * self.base.pitch)
                && v::dot(projection[0].normal, face) > 0.15
            {
                Slot::Original(projection[0].surface)
            } else {
                Slot::Interior
            };
            let original = matches!(slot, Slot::Original(_));
            let uv = if original {
                projection.map(|s| s.uv)
            } else {
                points.map(|p| cut_uv(p, face))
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
                    color: if original {
                        projection[i].color
                    } else {
                        [1.0; 4]
                    },
                    tangent: [t.x, t.y, t.z, hand],
                });
            }
        }
        tile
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
