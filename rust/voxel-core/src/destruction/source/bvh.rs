//! Spatial splits with a median fallback. Each child has at most three
//! quarters of its parent's triangles, bounding the recursive traversal.

use super::{cross, dot, wide, SourceTriangle};
use crate::math::{vector3::math as v3, Vector3d, Vector3f};

#[derive(Debug)]
pub(super) struct Bvh {
    nodes: Vec<Node>,
    leaves: Vec<Face>,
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
        Ok(Self { nodes, leaves })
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

    pub fn crossings(&self, faces: &[SourceTriangle], p: Vector3f, mut emit: impl FnMut(Crossing)) {
        self.column(0, faces, p, &mut emit);
    }

    fn column(
        &self,
        id: usize,
        faces: &[SourceTriangle],
        p: Vector3f,
        emit: &mut impl FnMut(Crossing),
    ) {
        let node = &self.nodes[id];
        if p.x < node.bounds.lo.x
            || p.x > node.bounds.hi.x
            || p.z < node.bounds.lo.z
            || p.z > node.bounds.hi.z
        {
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
    (inside(u, b, c) && inside(v, c, a) && inside(w, a, b)).then(|| Crossing {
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
