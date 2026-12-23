//! Static contact uses the positions alone. Only complete axis-aligned
//! rectangular runs are simplified, retaining every original boundary edge.
use super::{Slot, Tile, Vertex};
use crate::math::Vector3f;
use std::{collections::BTreeMap, ops::Range};

/// Finite f32 coordinates, ordered numerically and compared without tolerance.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Coordinate(u32);

impl Coordinate {
    fn new(value: f32) -> Self {
        let bits = if value == 0.0 { 0 } else { value.to_bits() };
        Self(if bits & (1 << 31) != 0 {
            !bits
        } else {
            bits ^ (1 << 31)
        })
    }

    fn value(self) -> f32 {
        f32::from_bits(if self.0 & (1 << 31) != 0 {
            self.0 ^ (1 << 31)
        } else {
            !self.0
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Plane {
    axis: usize,
    level: Coordinate,
}

impl Plane {
    fn point(self, u: Coordinate, v: Coordinate) -> Vector3f {
        let mut p = Vector3f::zero();
        p[self.axis] = self.level.value();
        p[(self.axis + 1) % 3] = u.value();
        p[(self.axis + 2) % 3] = v.value();
        p
    }
}

/// A candidate half-quad. Its three corners must be exactly three of the
/// rectangle's four corners, in one of the two consistent winding orders.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Cell {
    plane: Plane,
    positive: bool,
    v0: Coordinate,
    v1: Coordinate,
    u0: Coordinate,
    u1: Coordinate,
}

struct Half {
    cell: Cell,
    triangle: usize,
    missing: u8,
}

impl Half {
    fn classify(triangle: usize, points: [Vector3f; 3]) -> Option<Self> {
        let axis =
            (0..3).find(|&a| points[0][a] == points[1][a] && points[1][a] == points[2][a])?;
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let columns = points.map(|p| Coordinate::new(p[u]));
        let rows = points.map(|p| Coordinate::new(p[v]));
        let u0 = columns[0].min(columns[1]).min(columns[2]);
        let u1 = columns[0].max(columns[1]).max(columns[2]);
        let v0 = rows[0].min(rows[1]).min(rows[2]);
        let v1 = rows[0].max(rows[1]).max(rows[2]);
        if u0 == u1 || v0 == v1 {
            return None;
        }
        let corners = std::array::from_fn::<_, 3, _>(|i| {
            u8::from(columns[i] == u1) | (u8::from(rows[i] == v1) << 1)
        });
        if (0..3)
            .any(|i| (columns[i] != u0 && columns[i] != u1) || (rows[i] != v0 && rows[i] != v1))
            || corners[0] == corners[1]
            || corners[0] == corners[2]
            || corners[1] == corners[2]
        {
            return None;
        }
        let uv = corners.map(|c| (i32::from(c & 1), i32::from(c >> 1)));
        let positive =
            (uv[1].0 - uv[0].0) * (uv[2].1 - uv[0].1) > (uv[1].1 - uv[0].1) * (uv[2].0 - uv[0].0);
        Some(Self {
            cell: Cell {
                plane: Plane {
                    axis,
                    level: Coordinate::new(points[0][axis]),
                },
                positive,
                v0,
                v1,
                u0,
                u1,
            },
            triangle,
            missing: 6 - corners.iter().sum::<u8>(),
        })
    }
}

struct Quad {
    cell: Cell,
    triangles: [usize; 2],
}

fn pair_halves(mut halves: Vec<Half>) -> Vec<Quad> {
    halves.sort_unstable_by_key(|h| h.cell);
    let mut quads = Vec::with_capacity(halves.len() / 2);
    for pair in halves.chunk_by(|a, b| a.cell == b.cell) {
        // Opposite missing corners certify a shared diagonal and complete
        // rectangle coverage, with no overlapping or duplicate triangles.
        if let [a, b] = pair {
            if a.missing ^ b.missing == 3 {
                quads.push(Quad {
                    cell: a.cell,
                    triangles: [a.triangle, b.triangle],
                });
            }
        }
    }
    quads
}

#[derive(Clone, Copy)]
struct Row {
    start: usize,
    len: usize,
}

impl Row {
    fn end(self) -> usize {
        self.start + self.len
    }

    fn cells(self, quads: &[Quad]) -> &[Quad] {
        &quads[self.start..self.end()]
    }

    fn key(self, quads: &[Quad]) -> (Plane, bool, Coordinate, Coordinate, usize, Coordinate) {
        let first = quads[self.start].cell;
        let last = quads[self.end() - 1].cell;
        (
            first.plane,
            first.positive,
            first.u0,
            last.u1,
            self.len,
            first.v0,
        )
    }
}

fn rows(quads: &[Quad]) -> Vec<Row> {
    let mut rows = Vec::new();
    let mut start = 0;
    for run in quads.chunk_by(|a, b| {
        let (a, b) = (a.cell, b.cell);
        a.plane == b.plane
            && a.positive == b.positive
            && a.v0 == b.v0
            && a.v1 == b.v1
            && a.u1 == b.u0
    }) {
        rows.push(Row {
            start,
            len: run.len(),
        });
        start += run.len();
    }
    rows.sort_unstable_by_key(|r| r.key(quads));
    rows
}

fn joined_rows(a: Row, b: Row, quads: &[Quad]) -> bool {
    let (a0, b0) = (quads[a.start].cell, quads[b.start].cell);
    a0.plane == b0.plane
        && a0.positive == b0.positive
        && a0.v1 == b0.v0
        && a.len == b.len
        && a.cells(quads)
            .iter()
            .zip(b.cells(quads))
            .all(|(a, b)| a.cell.u0 == b.cell.u0 && a.cell.u1 == b.cell.u1)
}

struct Patch {
    plane: Plane,
    positive: bool,
    columns: Vec<Coordinate>,
    rows: Vec<Coordinate>,
    members: Range<usize>,
    valid: bool,
}

impl Patch {
    fn contains_interior(&self, u: Coordinate, v: Coordinate) -> bool {
        self.columns[0] < u
            && u < self.columns[self.columns.len() - 1]
            && self.rows[0] < v
            && v < self.rows[self.rows.len() - 1]
    }

    fn emit(&self, faces: &mut Vec<Vector3f>) {
        // An existing strictly interior grid node connects to every original
        // edge around the rectangle. Unlike two long triangles, this leaves
        // precisely the same edge endpoints at neighbouring cuts and tiles.
        let center = self.plane.point(
            self.columns[self.columns.len() / 2],
            self.rows[self.rows.len() / 2],
        );
        let mut emit_edge = |u0, v0, u1, v1| {
            let a = self.plane.point(u0, v0);
            let b = self.plane.point(u1, v1);
            faces.extend(if self.positive {
                [center, a, b]
            } else {
                [center, b, a]
            });
        };
        let u0 = self.columns[0];
        let u1 = self.columns[self.columns.len() - 1];
        let v0 = self.rows[0];
        let v1 = self.rows[self.rows.len() - 1];
        for u in self.columns.windows(2) {
            emit_edge(u[0], v0, u[1], v0);
            emit_edge(u[1], v1, u[0], v1);
        }
        for v in self.rows.windows(2) {
            emit_edge(u1, v[0], u1, v[1]);
            emit_edge(u0, v[1], u0, v[0]);
        }
    }

    fn saved_triangles(&self) -> usize {
        let (w, h) = (self.columns.len() - 1, self.rows.len() - 1);
        2 * (w * h - w - h)
    }
}

fn patches(quads: &[Quad], rows: &[Row]) -> Vec<Patch> {
    let mut patches = Vec::new();
    let mut start = 0;
    for grid in rows.chunk_by(|a, b| joined_rows(*a, *b, quads)) {
        let (w, h) = (grid[0].len, grid.len());
        if w * h > w + h {
            let first = quads[grid[0].start].cell;
            let mut columns = vec![first.u0];
            columns.extend(grid[0].cells(quads).iter().map(|q| q.cell.u1));
            let mut levels = vec![first.v0];
            levels.extend(grid.iter().map(|row| quads[row.start].cell.v1));
            patches.push(Patch {
                plane: first.plane,
                positive: first.positive,
                columns,
                rows: levels,
                members: start..start + h,
                valid: true,
            });
        }
        start += h;
    }
    patches
}

fn triangles(tile: &Tile) -> impl Iterator<Item = [Vector3f; 3]> + '_ {
    tile.surfaces.values().flat_map(|surface| {
        surface
            .chunks_exact(3)
            .map(|t| [t[0].position, t[1].position, t[2].position])
    })
}

/// Reject an otherwise rectangular run if a triangle outside it touches
/// its interior at any vertex (for example a perpendicular wall or seam).
/// Only new internal edges change, so original boundary junctions survive.
fn preserve_junctions(
    triangles: impl Iterator<Item = [Vector3f; 3]>,
    patches: &mut [Patch],
    owner: &[usize],
) {
    let mut by_plane = BTreeMap::<Plane, Vec<usize>>::new();
    for (i, patch) in patches.iter().enumerate() {
        by_plane.entry(patch.plane).or_default().push(i);
    }
    for (triangle, points) in triangles.enumerate() {
        for point in points {
            let vertex = [point.x, point.y, point.z].map(Coordinate::new);
            for axis in 0..3 {
                let plane = Plane {
                    axis,
                    level: vertex[axis],
                };
                if let Some(candidates) = by_plane.get(&plane) {
                    for &candidate in candidates {
                        let patch = &mut patches[candidate];
                        if patch.valid
                            && owner[triangle] != candidate
                            && patch
                                .contains_interior(vertex[(axis + 1) % 3], vertex[(axis + 2) % 3])
                        {
                            patch.valid = false;
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn reduce(tile: &Tile) -> Option<Vec<Vector3f>> {
    let vertices = tile.surfaces.values().map(Vec::len).sum::<usize>();
    if tile.surfaces.values().any(|s| !s.len().is_multiple_of(3)) {
        return None;
    }
    reduce_triangles(vertices, || triangles(tile))
}

pub(super) fn reduce_triangles<I>(
    vertices: usize,
    triangles: impl Fn() -> I,
) -> Option<Vec<Vector3f>>
where
    I: Iterator<Item = [Vector3f; 3]>,
{
    let Plan {
        owner,
        patches,
        saved,
    } = plan(vertices, &triangles, |_| true)?;
    let mut result = Vec::with_capacity(vertices - saved);
    for (i, points) in triangles().enumerate() {
        if owner[i] == usize::MAX || !patches[owner[i]].valid {
            result.extend(points);
        }
    }
    for patch in patches.iter().filter(|p| p.valid) {
        patch.emit(&mut result);
    }
    Some(result)
}

struct Plan {
    owner: Vec<usize>,
    patches: Vec<Patch>,
    saved: usize,
}

fn plan<I>(
    vertices: usize,
    triangles: impl Fn() -> I,
    eligible: impl Fn(usize) -> bool,
) -> Option<Plan>
where
    I: Iterator<Item = [Vector3f; 3]>,
{
    // At least a 2x3 grid of whole quads is required to save any triangles.
    if vertices < 36 {
        return None;
    }
    let mut halves = Vec::new();
    for (i, points) in triangles().enumerate() {
        if points
            .iter()
            .any(|p| !p.x.is_finite() || !p.y.is_finite() || !p.z.is_finite())
        {
            return None;
        }
        if eligible(i) {
            if let Some(half) = Half::classify(i, points) {
                halves.push(half);
            }
        }
    }
    if halves.len() < 12 {
        return None;
    }
    let quads = pair_halves(halves);
    let rows = rows(&quads);
    let mut patches = patches(&quads, &rows);
    if patches.is_empty() {
        return None;
    }
    let mut owner = vec![usize::MAX; vertices / 3];
    for (i, patch) in patches.iter().enumerate() {
        for row in &rows[patch.members.clone()] {
            for quad in row.cells(&quads) {
                for triangle in quad.triangles {
                    owner[triangle] = i;
                }
            }
        }
    }
    preserve_junctions(triangles(), &mut patches, &owner);
    let saved = patches
        .iter()
        .filter(|p| p.valid)
        .map(Patch::saved_triangles)
        .sum::<usize>()
        * 3;
    if saved == 0 {
        return None;
    }
    Some(Plan {
        owner,
        patches,
        saved,
    })
}

// Only the interior slot has affine cut UVs and no second chart. Keep
// curved bevels, authored faces and junctions with other materials intact.
pub(super) fn simplify_interior(tile: &mut Tile) {
    let Some(cut) = tile.surfaces.get(&Slot::Interior) else {
        return;
    };
    if cut.len() < 36 {
        return;
    }
    let first = tile
        .surfaces
        .range(..Slot::Interior)
        .map(|(_, s)| s.len() / 3)
        .sum::<usize>();
    let count = tile.surfaces.values().map(Vec::len).sum();
    let eligible = |i: usize| {
        if !(first..first + cut.len() / 3).contains(&i) {
            return false;
        }
        let start = 3 * (i - first);
        let t = &cut[start..start + 3];
        t.iter()
            .all(|v| v.normal == t[0].normal && v.tangent == t[0].tangent)
    };
    let Some(Plan {
        owner, mut patches, ..
    }) = plan(count, || triangles(tile), eligible)
    else {
        return;
    };
    let mut result = Vec::with_capacity(cut.len());
    let mut positions = Vec::new();
    let mut templates = vec![None; patches.len()];
    for (i, t) in cut.chunks_exact(3).enumerate() {
        let id = owner[first + i];
        if id == usize::MAX {
            continue;
        }
        let template = templates[id].get_or_insert(t[0]);
        if t[0].normal != template.normal || t[0].tangent != template.tangent {
            patches[id].valid = false;
        }
    }
    for (i, t) in cut.chunks_exact(3).enumerate() {
        let id = owner[first + i];
        if id == usize::MAX || !patches[id].valid {
            result.extend_from_slice(t);
        }
    }
    for (patch, template) in patches.iter().zip(templates) {
        if let Some(vertex) = template.filter(|_| patch.valid) {
            positions.clear();
            patch.emit(&mut positions);
            let mut axis = Vector3f::zero();
            axis[patch.plane.axis] = 1.;
            result.extend(positions.iter().map(|&position| Vertex {
                position,
                uv: super::cut_uv(position, axis),
                ..vertex
            }));
        }
    }
    if result.len() < cut.len() {
        tile.surfaces.insert(Slot::Interior, result);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        destruction::{
            mesh::{Slot, Vertex},
            source::SourceMesh,
            volume::{Blueprint, Brush, Mode, Operation},
        },
        math::{vector3::math as v, Vector3i},
    };
    use std::{sync::Arc, time::Instant};

    mod fixture {
        use crate as voxel_core;
        include!("../../../tests/destruction/fixture.rs");
    }

    fn tile(positions: impl IntoIterator<Item = Vector3f>) -> Tile {
        let vertices = positions
            .into_iter()
            .map(|position| Vertex {
                position,
                normal: Vector3f::zero(),
                uv: [0.0; 2],
                color: [1.0; 4],
                tangent: [0.0; 4],
            })
            .collect();
        Tile {
            coordinate: Vector3i::zero(),
            surfaces: [(Slot::Original(0), vertices)].into(),
            secondary_uv: Default::default(),
        }
    }

    fn grid(
        axis: usize,
        positive: bool,
        width: i32,
        height: i32,
        occupied: impl Fn(i32, i32) -> bool,
    ) -> Vec<Vector3f> {
        let node = |u: i32, v: i32| {
            let mut point = Vector3f::zero();
            point[axis] = -0.317;
            point[(axis + 1) % 3] = 0.173 * u as f32 - 0.75;
            point[(axis + 2) % 3] = 0.173 * v as f32 + 3.125;
            point
        };
        let mut positions = Vec::new();
        for v in 0..height {
            for u in 0..width {
                if !occupied(u, v) {
                    continue;
                }
                let [a, b, c, d] = [
                    node(u, v),
                    node(u + 1, v),
                    node(u + 1, v + 1),
                    node(u, v + 1),
                ];
                let mut triangles = if (u + v) % 2 == 0 {
                    [[a, b, c], [c, d, a]]
                } else {
                    [[a, b, d], [b, c, d]]
                };
                for triangle in &mut triangles {
                    if !positive {
                        triangle.swap(1, 2);
                    }
                    positions.extend(*triangle);
                }
            }
        }
        positions
    }

    type PointKey = [Coordinate; 3];

    fn key(p: Vector3f) -> PointKey {
        [p.x, p.y, p.z].map(Coordinate::new)
    }

    // The oriented uncancelled edges include openings, tile boundaries and
    // preexisting material-seam subdivisions. Interior edges cancel.
    fn boundary(positions: &[Vector3f]) -> BTreeMap<(PointKey, PointKey), i32> {
        let mut edges = BTreeMap::new();
        for t in positions.chunks_exact(3) {
            for i in 0..3 {
                let (a, b) = (key(t[i]), key(t[(i + 1) % 3]));
                let (edge, sign) = if a < b { ((a, b), 1) } else { ((b, a), -1) };
                *edges.entry(edge).or_default() += sign;
            }
        }
        edges.retain(|_, count| *count != 0);
        edges
    }

    fn area(positions: &[Vector3f]) -> f64 {
        positions
            .chunks_exact(3)
            .map(|t| f64::from(v::length(v::cross(t[1] - t[0], t[2] - t[0])) * 0.5))
            .sum()
    }

    fn compare(original: &[Vector3f], reduced: &[Vector3f]) {
        assert!(reduced.len() < original.len());
        assert!(
            boundary(original) == boundary(reduced),
            "boundary edge or winding changed"
        );
        assert!((area(original) - area(reduced)).abs() < 1e-4);
    }

    #[test]
    fn planar_grid_reduction_keeps_each_perimeter_edge_and_both_windings() {
        for axis in 0..3 {
            for positive in [false, true] {
                let original = grid(axis, positive, 16, 16, |_, _| true);
                let result = tile(original.iter().copied())
                    .reduced_collision_faces()
                    .unwrap();
                assert_eq!(original.len() / 3, 512);
                assert_eq!(result.len() / 3, 64);
                compare(&original, &result);
                let signed_area = |t: &[Vector3f]| v::cross(t[1] - t[0], t[2] - t[0])[axis];
                assert!(result
                    .chunks_exact(3)
                    .all(|t| (signed_area(t) > 0.0) == positive));
            }
        }
    }

    #[test]
    fn door_crack_sloped_faces_and_foreign_vertices_do_not_get_filled() {
        let mut original = grid(2, true, 16, 16, |u, v| {
            // A doorway open at the bottom, and a one-cell disconnected
            // vertical crack above the opening.
            !((6..10).contains(&u) && v < 9 || u == 8 && v >= 9)
        });
        let slope = [
            Vector3f::zero(),
            Vector3f::new(1.0, 0.1, 0.5),
            Vector3f::new(0.0, 0.5, 0.5),
        ];
        original.extend(slope);
        let result = tile(original.iter().copied())
            .reduced_collision_faces()
            .unwrap();
        compare(&original, &result);
        assert!(result.chunks_exact(3).any(|p| p == slope));
        assert!(result.len() < original.len() * 2 / 3);

        let mut attached = grid(2, true, 6, 6, |_, _| true);
        // A different face ends in the interior, not at a lattice node.
        // Simplification must preserve that original triangulation.
        let a = Vector3f::new(-0.2, 3.7, -0.317);
        attached.extend([
            a,
            a + Vector3f::new(0.3, 0.1, 0.3),
            a + Vector3f::new(0.0, 0.3, 0.3),
        ]);
        assert!(tile(attached).reduced_collision_faces().is_none());
    }

    #[test]
    fn real_wall_cut_reduces_static_collision_without_changing_surface() {
        let pitch = 0.25;
        let source =
            Arc::new(SourceMesh::new(fixture::cube(Vector3f::new(4.0, 2.0, 0.5))).unwrap());
        let base = Arc::new(Blueprint::prepare(source, pitch, 3, false, 1).unwrap());
        for mode in [Mode::Smooth, Mode::Cubes] {
            let mut field = base.instance(mode);
            field.rebuild().unwrap();
            assert!(
                field
                    .edit(
                        Vector3f::new(0.75, 0.1, 0.5),
                        Brush::Sphere(0.45),
                        Operation::Cut,
                    )
                    .unwrap()
                    > 0
            );
            let tiles = field.rebuild().unwrap();
            let mut before = 0;
            let mut after = 0;
            let mut elapsed = std::time::Duration::ZERO;
            for tile in &tiles {
                let original: Vec<_> = triangles(tile).flatten().collect();
                before += original.len() / 3;
                let start = Instant::now();
                let reduced = tile.reduced_collision_faces();
                elapsed += start.elapsed();
                if let Some(result) = reduced {
                    compare(&original, &result);
                    after += result.len() / 3;
                } else {
                    after += original.len() / 3;
                }
            }
            eprintln!(
                "{mode:?} cut, {} tiles: {before} -> {after} collision triangles in {elapsed:?}",
                tiles.len()
            );
            assert!(after < before * 3 / 4, "{mode:?} cut {before} -> {after}");
        }
    }
}
