//! Spatial splits with a median fallback. Each child has at most three
//! quarters of its parent's triangles, bounding the recursive traversal.

use super::{cross, dot, wide, SourceTriangle};
use crate::math::{vector3::math as v3, Vector3d, Vector3f};

#[derive(Debug)]
pub(super) struct Bvh {
    nodes: Vec<Node>,
    leaves: Vec<Face>,
    columns: Option<Columns>,
}

#[derive(Debug)]
struct Face {
    bounds: Bounds,
    index: u32,
}

#[derive(Debug)]
struct Node {
    bounds: Bounds,
    // Internal nodes have a left child immediately after the parent and
    // store the right child in start. Leaves store an interval of faces.
    start: u32,
    count: u32,
}

#[derive(Debug)]
struct Bounds {
    lo: Vector3f,
    hi: Vector3f,
}

impl Bounds {
    fn contains_column(&self, p: Vector3f) -> bool {
        p.x >= self.lo.x && p.x <= self.hi.x && p.z >= self.lo.z && p.z <= self.hi.z
    }

    fn lower_bound(&self, p: Vector3d) -> f64 {
        let d = |v: f64, a: f32, b: f32| (f64::from(a) - v).max(v - f64::from(b)).max(0.0);
        let x = d(p.x, self.lo.x, self.hi.x);
        let y = d(p.y, self.lo.y, self.hi.y);
        let z = d(p.z, self.lo.z, self.hi.z);
        x * x + y * y + z * z
    }
}

#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub index: u32,
    pub weights: [f64; 3],
    pub squared: f64,
}

pub(super) struct Crossing {
    pub y: f64,
    pub direction: i32,
}

impl Bvh {
    pub fn new(triangles: &[SourceTriangle]) -> Result<Self, &'static str> {
        // Store each box alongside its source index in traversal order. A
        // rejected face needs no access to the much larger attribute record.
        let mut leaves = Vec::new();
        leaves
            .try_reserve_exact(triangles.len())
            .map_err(|_| "cannot allocate mesh index")?;
        for (index, triangle) in triangles.iter().enumerate() {
            let [a, b, c] = triangle.vertices;
            leaves.push(Face {
                bounds: Bounds {
                    lo: v3::min(a, v3::min(b, c)),
                    hi: v3::max(a, v3::max(b, c)),
                },
                index: index as u32,
            });
        }
        let mut nodes = Vec::new();
        // Splitting only when count > 4 leaves at least two faces in each
        // leaf, hence fewer nodes than triangles in the full binary tree.
        nodes
            .try_reserve_exact(triangles.len())
            .map_err(|_| "cannot allocate mesh hierarchy")?;
        Self::build(triangles, &mut nodes, &mut leaves, 0);
        Ok(Self {
            nodes,
            leaves,
            columns: None,
        })
    }

    fn build(faces: &[SourceTriangle], nodes: &mut Vec<Node>, order: &mut [Face], start: u32) {
        let mut lo = Vector3f::splat(f32::INFINITY);
        let mut hi = Vector3f::splat(f32::NEG_INFINITY);
        for face in order.iter() {
            lo = v3::min(lo, face.bounds.lo);
            hi = v3::max(hi, face.bounds.hi);
        }
        let parent = nodes.len();
        nodes.push(Node {
            bounds: Bounds { lo, hi },
            start,
            count: order.len() as u32,
        });
        if order.len() <= 4 {
            return;
        }
        let axis = v3::get_longest_axis(hi - lo);
        let center = |i: u32| {
            let [a, b, c] = faces[i as usize].vertices;
            f64::from(a.axis(axis)) + f64::from(b.axis(axis)) + f64::from(c.axis(axis))
        };
        // Prefer a geometric split to reduce overlap on curved meshes.
        // Compare sums of three vertex coordinates, as in center().
        let plane = (f64::from(lo.axis(axis)) + f64::from(hi.axis(axis))) * 1.5;
        let mut mid = 0;
        for i in 0..order.len() {
            if center(order[i].index) < plane {
                order.swap(i, mid);
                mid += 1;
            }
        }
        if mid.min(order.len() - mid) < order.len().div_ceil(4) {
            mid = order.len() / 2;
            order.select_nth_unstable_by(mid, |a, b| {
                center(a.index)
                    .total_cmp(&center(b.index))
                    .then(a.index.cmp(&b.index))
            });
        }
        let (left, right) = order.split_at_mut(mid);
        Self::build(faces, nodes, left, start);
        nodes[parent].count = 0;
        nodes[parent].start = nodes.len() as u32;
        Self::build(faces, nodes, right, start + mid as u32);
    }

    pub fn bounds(&self) -> (Vector3f, Vector3f) {
        (self.nodes[0].bounds.lo, self.nodes[0].bounds.hi)
    }

    pub fn nearest(&self, faces: &[SourceTriangle], p: Vector3f, limit: f64) -> Hit {
        self.nearest_where(faces, p, limit, |_, _| true)
    }

    /// Nearest face that `accept` admits at its closest point. A refused face
    /// does not shorten the search, so the result is the nearest accepted one.
    pub fn nearest_where(
        &self,
        faces: &[SourceTriangle],
        p: Vector3f,
        limit: f64,
        accept: impl Fn(u32, [f64; 3]) -> bool,
    ) -> Hit {
        let mut best = Hit {
            index: u32::MAX,
            weights: [0.0; 3],
            squared: limit,
        };
        self.search(0, faces, wide(p), &mut best, &accept);
        best
    }

    fn search(
        &self,
        id: usize,
        faces: &[SourceTriangle],
        p: Vector3d,
        best: &mut Hit,
        accept: &impl Fn(u32, [f64; 3]) -> bool,
    ) {
        let node = &self.nodes[id];
        if node.count == 0 {
            let left = id + 1;
            let right = node.start as usize;
            let l = self.nodes[left].bounds.lower_bound(p);
            let r = self.nodes[right].bounds.lower_bound(p);
            let (near, far) = if l <= r {
                ((l, left), (r, right))
            } else {
                ((r, right), (l, left))
            };
            if near.0 <= best.squared {
                self.search(near.1, faces, p, best, accept);
            }
            if far.0 <= best.squared {
                self.search(far.1, faces, p, best, accept);
            }
        } else {
            for face in &self.leaves[node.start as usize..(node.start + node.count) as usize] {
                // Keep near ties for the double-precision triangle test. Its
                // distance can round differently from the box distance.
                if face.bounds.lower_bound(p) > best.squared * (1.0 + f64::from(f32::EPSILON)) {
                    continue;
                }
                let index = face.index;
                let (squared, weights) = closest(p, faces[index as usize].vertices.map(wide));
                // Ties go to the first face in source order.
                if (squared < best.squared || (squared == best.squared && index < best.index))
                    && accept(index, weights)
                {
                    *best = Hit {
                        index,
                        weights,
                        squared,
                    };
                }
            }
        }
    }

    /// Only overlapping shells need repeated winding probes during nearest
    /// face search. A failed or too large index leaves the original BVH intact.
    pub(super) fn index_columns(&mut self, faces: &[SourceTriangle]) {
        self.columns = Columns::build(self, faces);
    }

    pub fn crossings(&self, faces: &[SourceTriangle], p: Vector3f, mut emit: impl FnMut(Crossing)) {
        let Some(columns) = &self.columns else {
            return self.column(0, faces, p, &mut emit);
        };
        let bounds = &self.nodes[0].bounds;
        let x = columns.cell(p.x, bounds.lo.x, bounds.hi.x);
        let z = columns.cell(p.z, bounds.lo.z, bounds.hi.z);
        let cell = z * columns.side + x;
        let range = columns.offsets[cell] as usize..columns.offsets[cell + 1] as usize;
        for &entry in &columns.entries[range] {
            let node = &self.nodes[(entry >> 4) as usize];
            if !node.bounds.contains_column(p) {
                continue;
            }
            let mut mask = entry & 15;
            while mask != 0 {
                let slot = node.start + mask.trailing_zeros();
                mask &= mask - 1;
                let face = self.leaves[slot as usize].index;
                if let Some(hit) = crossing(wide(p), faces[face as usize].vertices.map(wide)) {
                    emit(hit);
                }
            }
        }
    }

    fn column(
        &self,
        id: usize,
        faces: &[SourceTriangle],
        p: Vector3f,
        emit: &mut impl FnMut(Crossing),
    ) {
        let node = &self.nodes[id];
        if !node.bounds.contains_column(p) {
            return;
        }
        if node.count == 0 {
            self.column(id + 1, faces, p, emit);
            self.column(node.start as usize, faces, p, emit);
        } else {
            for face in &self.leaves[node.start as usize..(node.start + node.count) as usize] {
                let index = face.index;
                if let Some(hit) = crossing(wide(p), faces[index as usize].vertices.map(wide)) {
                    emit(hit);
                }
            }
        }
    }
}

/// A conservative XZ lookup for the same leaves visited by column().
/// Node order is preorder, so scanning the list preserves crossing order.
/// One u32 stores the node index and a bit for each of its four face slots.
#[derive(Debug)]
struct Columns {
    side: usize,
    offsets: Vec<u32>,
    entries: Vec<u32>,
}

impl Columns {
    // Limit duplication from large, overlapping bounds to 1 MiB per mesh.
    const MAX_ENTRIES: usize = 1 << 18;

    fn cell(&self, value: f32, lo: f32, hi: f32) -> usize {
        let t = (f64::from(value) - f64::from(lo)) / (f64::from(hi) - f64::from(lo));
        ((t * self.side as f64) as usize).min(self.side - 1)
    }

    fn build(tree: &Bvh, faces: &[SourceTriangle]) -> Option<Self> {
        let bounds = &tree.nodes[0].bounds;
        if faces.len() < 32 || bounds.lo.x == bounds.hi.x || bounds.lo.z == bounds.hi.z {
            return None;
        }
        let side = faces.len().isqrt().clamp(16, 48);
        let mut columns = Self {
            side,
            offsets: Vec::new(),
            entries: Vec::new(),
        };
        columns.offsets.try_reserve_exact(side * side + 1).ok()?;
        columns.offsets.resize(side * side + 1, 0);
        let budget = Self::MAX_ENTRIES.min(64 * faces.len());
        let mut count = 0;
        // Count first, then fill a single flat array without per-cell allocation.
        for fill in [false, true] {
            for (id, node) in tree.nodes.iter().enumerate() {
                if node.count == 0 {
                    continue;
                }
                let mut mask = 0;
                for i in 0..node.count {
                    let face = tree.leaves[(node.start + i) as usize].index;
                    let [a, b, c] = faces[face as usize].vertices.map(|p| [p.x, p.z]);
                    // Two identical projected vertices make the edge functions
                    // zero and an exact opposite pair for every vertical ray.
                    if a != b && b != c && c != a {
                        mask |= 1 << i;
                    }
                }
                if mask == 0 {
                    continue;
                }
                let x = |v| columns.cell(v, bounds.lo.x, bounds.hi.x);
                let z = |v| columns.cell(v, bounds.lo.z, bounds.hi.z);
                let (x0, x1) = (x(node.bounds.lo.x), x(node.bounds.hi.x));
                let (z0, z1) = (z(node.bounds.lo.z), z(node.bounds.hi.z));
                if !fill {
                    count += (x1 - x0 + 1) * (z1 - z0 + 1);
                    if count > budget {
                        return None;
                    }
                }
                for row in z0..=z1 {
                    for col in x0..=x1 {
                        let slot = &mut columns.offsets[row * side + col + 1];
                        if fill {
                            columns.entries[*slot as usize] = (id as u32) << 4 | mask;
                        }
                        *slot += 1;
                    }
                }
            }
            if !fill {
                columns.entries.try_reserve_exact(count).ok()?;
                columns.entries.resize(count, 0);
                // Each cursor starts at its bucket's first element. After
                // filling it points just beyond that bucket, as crossings needs.
                let mut start = 0;
                for cursor in &mut columns.offsets[1..] {
                    let n = *cursor;
                    *cursor = start;
                    start += n;
                }
            }
        }
        Some(columns)
    }
}

/// A half-open edge rule in XZ gives one crossing at a shared diagonal and
/// a net zero count at a tangent. Form the edge functions symmetrically so
/// reversing a shared edge gives exactly the opposite value.
fn crossing(p: Vector3d, [a, b, c]: [Vector3d; 3]) -> Option<Crossing> {
    let edge = |a: Vector3d, b: Vector3d| (a.x - p.x) * (b.z - p.z) - (b.x - p.x) * (a.z - p.z);
    let u = edge(b, c);
    let v = edge(c, a);
    let w = edge(a, b);
    let area = u + v + w;
    if area == 0.0 {
        return None;
    }
    let inside = |weight: f64, a: Vector3d, b: Vector3d| {
        if weight == 0.0 {
            (a.z < b.z || (a.z == b.z && a.x > b.x)) == (area > 0.0)
        } else {
            (weight > 0.0) == (area > 0.0)
        }
    };
    (inside(u, b, c) && inside(v, c, a) && inside(w, a, b)).then_some(Crossing {
        y: (u * a.y + v * b.y + w * c.y) / area,
        direction: if area > 0.0 { 1 } else { -1 },
    })
}

/// Squared distance and barycentric coordinates of the closest point. For
/// exterior projections only the edges facing the query can be closest.
#[inline(always)]
pub(super) fn closest(p: Vector3d, [a, b, c]: [Vector3d; 3]) -> (f64, [f64; 3]) {
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let n = cross(ab, ac);
    let area2 = dot(n, n);
    let v = dot(n, cross(ap, ac));
    let w = dot(n, cross(ab, ap));
    let u = area2 - v - w;
    if u >= 0.0 && v >= 0.0 && w >= 0.0 {
        let h = dot(n, ap);
        return (h * h / area2, [u / area2, v / area2, w / area2]);
    }
    let edge = |start: Vector3d, delta: Vector3d| {
        let t = (dot(p - start, delta) / dot(delta, delta)).clamp(0.0, 1.0);
        let d = p - (start + delta * t);
        (dot(d, d), t)
    };
    let mut best = (f64::INFINITY, [0.0; 3]);
    if u < 0.0 {
        let (d, t) = edge(b, c - b);
        best = (d, [0.0, 1.0 - t, t]);
    }
    if v < 0.0 {
        let (d, t) = edge(a, ac);
        if d < best.0 {
            best = (d, [1.0 - t, 0.0, t]);
        }
    }
    if w < 0.0 {
        let (d, t) = edge(a, ab);
        if d < best.0 {
            best = (d, [1.0 - t, t, 0.0]);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destruction::source::SourceMesh;
    use Vector3f as V;

    fn sheet(x: f32, surface: u16) -> SourceTriangle {
        let uv = [[0., 0.], [1., 0.], [0., 1.]];
        SourceTriangle {
            vertices: uv.map(|[u, v]| V::new(x + 0.25 * u, u, v)),
            uv,
            uv2: Some(uv),
            colors: [[1.; 4]; 3],
            surface,
        }
    }

    fn compare_columns(tree: &Bvh, faces: &[SourceTriangle], point: V) -> usize {
        let mut reference = Vec::new();
        tree.column(0, faces, point, &mut |hit| {
            reference.push((hit.y.to_bits(), hit.direction))
        });
        let mut actual = Vec::new();
        tree.crossings(faces, point, |hit| {
            actual.push((hit.y.to_bits(), hit.direction))
        });
        assert_eq!(actual, reference, "column {point:?}");
        actual.len()
    }

    #[test]
    fn indexed_columns_keep_crossings_in_tree_order_at_seams_and_bin_edges() {
        for scale in [1.0, 0.00001, 1.0e12] {
            let mut faces = Vec::new();
            for z in -2..2 {
                for x in -2..2 {
                    let p = |dx, dz| V::new(x as f32 + dx, dx - dz, z as f32 + dz) * scale;
                    let a = p(0., 0.);
                    let b = p(1., 0.);
                    let c = p(1., 1.);
                    let d = p(0., 1.);
                    for vertices in [
                        [a, b, c],
                        [c, d, a],
                        [a, c, b],
                        [a, b, a + V::new(0., scale, 0.)],
                    ] {
                        faces.push(SourceTriangle {
                            vertices,
                            ..sheet(0., 0)
                        });
                    }
                }
            }
            let mut tree = Bvh::new(&faces).unwrap();
            tree.index_columns(&faces);
            assert!(tree.columns.is_some());
            let mut hits = 0;
            for x in -18..=18 {
                for z in -18..=18 {
                    let point = V::new(x as f32, 0., z as f32) * (scale / 8.);
                    for offset in [point.x.next_down(), point.x, point.x.next_up()] {
                        hits += compare_columns(&tree, &faces, V::new(offset, 0., point.z));
                    }
                }
            }
            assert!(hits > 1000);
        }
    }

    #[test]
    fn excessive_projected_overlap_retains_the_tree_traversal() {
        let faces = vec![sheet(0., 0); 1024];
        let mut tree = Bvh::new(&faces).unwrap();
        tree.index_columns(&faces);
        assert!(tree.columns.is_none());
        assert_eq!(
            compare_columns(&tree, &faces, V::new(0.0625, 0., 0.25)),
            faces.len()
        );
    }

    #[test]
    fn bounded_and_filtered_queries_match_exhaustive_search() {
        // Duplicates, shared bounds, an oblique plane and equidistant edges.
        let faces = [0., 5., -2., 2., -1., 1., 0., -5., 3., 0., -3.].map(|x| sheet(x, 0));
        let tree = Bvh::new(&faces).unwrap();
        for x in -24..=24 {
            for y in -4..=8 {
                let p = V::new(x as f32 * 0.25, y as f32 * 0.25, 0.5);
                for skip in [0, 1, 7, faces.len()] {
                    for limit in [0., 0.25, 1., f64::INFINITY] {
                        let hit = tree.nearest_where(&faces, p, limit, |i, _| i as usize >= skip);
                        let expected = faces
                            .iter()
                            .enumerate()
                            .skip(skip)
                            .map(|(i, f)| (i as u32, closest(wide(p), f.vertices.map(wide))))
                            .filter(|(_, (d, _))| *d <= limit)
                            .min_by(|(_, (a, _)), (_, (b, _))| a.total_cmp(b))
                            .unwrap_or((u32::MAX, (limit, [0.; 3])));
                        assert_eq!((hit.index, (hit.squared, hit.weights)), expected, "{p:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn projection_keeps_the_chart_even_beyond_the_first_search_radius() {
        let mesh = SourceMesh::new(vec![sheet(0., 7)]).unwrap();
        for offset in [0., 0.0625, 8.] {
            let points = sheet(offset, 7).vertices;
            let expected = mesh.project_face(points);
            assert_eq!(
                mesh.project_oriented(points, expected[0].normal, 0.125),
                expected
            );
        }
    }
}
