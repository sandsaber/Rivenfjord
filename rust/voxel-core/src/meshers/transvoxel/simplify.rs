//! Endpoint mesh simplification for the regular Transvoxel surface. The
//! normalized quadric error and target ratio follow the meshoptimizer settings.

use super::MeshArrays;
use crate::math::vector3::math::{cross, dot, length, length_squared, max, min};
use crate::math::Vector3f;
use std::collections::HashMap;

type Triangle = [usize; 3];

#[derive(Clone, Copy)]
pub(crate) struct MeshOptimization {
    pub(crate) target_ratio: f32,
    pub(crate) error_threshold: f32,
}

#[derive(Clone, Copy, Default)]
struct Quadric {
    coefficients: [f64; 10],
    weight: f64,
}

impl Quadric {
    fn from_triangle([a, b, c]: [Vector3f; 3]) -> Self {
        let normal = cross(b - a, c - a);
        let area = length(normal);
        if area == 0.0 {
            return Self::default();
        }
        let normal = normal / area;
        let [x, y, z] = [normal.x, normal.y, normal.z].map(f64::from);
        let d = -(x * f64::from(a.x) + y * f64::from(a.y) + z * f64::from(a.z));
        let weight = f64::from(area).sqrt();
        let coefficients = [
            x * x,
            2.0 * x * y,
            2.0 * x * z,
            2.0 * x * d,
            y * y,
            2.0 * y * z,
            2.0 * y * d,
            z * z,
            2.0 * z * d,
            d * d,
        ]
        .map(|coefficient| coefficient * weight);
        Self {
            coefficients,
            weight,
        }
    }

    fn add(&mut self, other: Self) {
        for (sum, component) in self.coefficients.iter_mut().zip(other.coefficients) {
            *sum += component;
        }
        self.weight += other.weight;
    }

    fn error(self, point: Vector3f) -> f64 {
        if self.weight == 0.0 {
            return 0.0;
        }
        let [x, y, z] = [point.x, point.y, point.z].map(f64::from);
        let [xx, xy, xz, xw, yy, yz, yw, zz, zw, ww] = self.coefficients;
        let error = x * (xx * x + xy * y + xz * z + xw)
            + y * (yy * y + yz * z + yw)
            + z * (zz * z + zw)
            + ww;
        error.abs() / self.weight
    }
}

/// One list per vertex, all in one allocation.
struct Lists {
    starts: Vec<usize>,
    items: Vec<usize>,
}

impl Lists {
    /// `pairs` gives (vertex, item) twice, in the same order both times.
    fn new(vertex_count: usize, pairs: impl Iterator<Item = (usize, usize)> + Clone) -> Self {
        let mut starts = vec![0; vertex_count + 1];
        for (vertex, _) in pairs.clone() {
            starts[vertex + 1] += 1;
        }
        for i in 0..vertex_count {
            starts[i + 1] += starts[i];
        }
        let mut next = starts.clone();
        let mut items = vec![0; starts[vertex_count]];
        for (vertex, item) in pairs {
            items[next[vertex]] = item;
            next[vertex] += 1;
        }
        Self { starts, items }
    }
}

impl std::ops::Index<usize> for Lists {
    type Output = [usize];
    fn index(&self, vertex: usize) -> &[usize] {
        &self.items[self.starts[vertex]..self.starts[vertex + 1]]
    }
}

struct Topology {
    /// Sorted by vertices, each with its count per direction.
    edges: Vec<([usize; 2], [usize; 2])>,
    triangles_at_vertex: Lists,
    neighbors: Lists,
}

impl Topology {
    fn new(triangles: &[Triangle], vertex_count: usize) -> Self {
        let mut half_edges: Vec<(usize, usize, bool)> = triangles
            .iter()
            .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
            .map(|(from, to)| (from.min(to), from.max(to), from < to))
            .collect();
        half_edges.sort_unstable();
        let mut edges: Vec<([usize; 2], [usize; 2])> = Vec::with_capacity(half_edges.len() / 2 + 1);
        for (low, high, ascending) in half_edges {
            match edges.last_mut() {
                Some((key, incidence)) if *key == [low, high] => {
                    incidence[usize::from(ascending)] += 1;
                }
                _ => {
                    let mut incidence = [0; 2];
                    incidence[usize::from(ascending)] = 1;
                    edges.push(([low, high], incidence));
                }
            }
        }
        // The edges are sorted, so each vertex gets its neighbours sorted.
        let neighbors = Lists::new(
            vertex_count,
            edges.iter().flat_map(|&([a, b], _)| [(a, b), (b, a)]),
        );
        let triangles_at_vertex = Lists::new(
            vertex_count,
            triangles
                .iter()
                .enumerate()
                .flat_map(|(i, triangle)| triangle.map(|vertex| (vertex, i))),
        );
        Self {
            edges,
            triangles_at_vertex,
            neighbors,
        }
    }

    // An interior edge must share exactly the two opposite vertices of its
    // incident triangles. This prevents a collapse making a nonmanifold edge.
    fn has_manifold_link(&self, from: usize, to: usize) -> bool {
        self.neighbors[from]
            .iter()
            .filter(|neighbor| self.neighbors[to].binary_search(neighbor).is_ok())
            .count()
            == 2
    }
}

struct Collapse {
    from: usize,
    to: usize,
    error: f64,
}

impl Collapse {
    fn preserves_triangles(
        &self,
        triangles: &[Triangle],
        topology: &Topology,
        positions: &[Vector3f],
    ) -> bool {
        topology.triangles_at_vertex[self.from]
            .iter()
            .all(|&index| {
                let triangle = triangles[index];
                if triangle.contains(&self.to) {
                    return true; // The two triangles incident to the edge disappear.
                }
                let mut corners = triangle.into_iter().filter(|&vertex| vertex != self.from);
                let (Some(a), Some(b)) = (corners.next(), corners.next()) else {
                    return false;
                };
                // A tetrahedron or overlapping faces can satisfy the link count
                // while producing a duplicate triangle after the collapse.
                if topology.triangles_at_vertex[self.to]
                    .iter()
                    .any(|&i| triangles[i].contains(&a) && triangles[i].contains(&b))
                {
                    return false;
                }
                let before = cross(
                    positions[a] - positions[self.from],
                    positions[b] - positions[self.from],
                );
                let after = cross(
                    positions[a] - positions[self.to],
                    positions[b] - positions[self.to],
                );
                let area_before = f64::from(length_squared(before));
                let area_after = f64::from(length_squared(after));
                // Same angular cutoff as meshoptimizer. Also reject near-zero
                // area, which becomes unstable for physics and normal generation.
                area_after > area_before * 1.0e-8
                    && f64::from(dot(before, after)) > 0.25 * (area_before * area_after).sqrt()
            })
    }
}

pub(crate) fn simplify_regular_mesh(mesh: &mut MeshArrays, settings: MeshOptimization) {
    let target_index_count = (settings.target_ratio * mesh.indices.len() as f32) as usize;
    if mesh.indices.len() <= target_index_count || mesh.indices.len() < 3 {
        return;
    }
    let Some(positions) = normalized_positions(&mesh.vertices) else {
        return;
    };
    let vertex_count = positions.len();
    let mut triangles: Vec<Triangle> = mesh
        .indices
        .chunks_exact(3)
        .map(|indices| {
            [
                indices[0] as usize,
                indices[1] as usize,
                indices[2] as usize,
            ]
        })
        .collect();
    if triangles
        .iter()
        .flatten()
        .any(|&vertex| vertex >= vertex_count)
    {
        return;
    }
    triangles.retain(|&triangle| {
        let [a, b, c] = triangle.map(|index| positions[index]);
        length_squared(cross(b - a, c - a)) > 0.0
    });

    let mut locked = locked_vertices(mesh);
    let mut quadrics = initial_quadrics(&triangles, &positions);
    let mut topology = Topology::new(&triangles, vertex_count);
    let threshold = f64::from(settings.error_threshold).powi(2);
    let mut collapse_remap = Vec::with_capacity(vertex_count);
    let mut used_this_pass = vec![false; vertex_count];
    let mut candidates = Vec::new();
    while triangles.len() * 3 > target_index_count {
        candidates.clear();
        for &([a, b], incidence) in &topology.edges {
            if incidence != [1, 1] {
                // Preserve both endpoints of open, inconsistent, and
                // nonmanifold edges in this and later passes.
                locked[a] = true;
                locked[b] = true;
            }
        }
        for &([a, b], _) in &topology.edges {
            if locked[a] || locked[b] {
                continue;
            }
            let ab = quadrics[a].error(positions[b]);
            let ba = quadrics[b].error(positions[a]);
            let (from, to, error) = if ab <= ba { (a, b, ab) } else { (b, a, ba) };
            if error <= threshold {
                candidates.push(Collapse { from, to, error });
            }
        }
        candidates.sort_unstable_by(|a, b| {
            a.error
                .total_cmp(&b.error)
                .then_with(|| (a.from, a.to).cmp(&(b.from, b.to)))
        });

        collapse_remap.clear();
        collapse_remap.extend(0..vertex_count);
        used_this_pass.fill(false);
        let mut remaining = triangles.len();
        for candidate in &candidates {
            let Collapse { from, to, .. } = *candidate;
            if remaining * 3 <= target_index_count {
                break;
            }
            if used_this_pass[from]
                || used_this_pass[to]
                || !topology.has_manifold_link(from, to)
                || !candidate.preserves_triangles(&triangles, &topology, &positions)
            {
                continue;
            }
            for &vertex in topology.neighbors[from]
                .iter()
                .chain(&topology.neighbors[to])
            {
                used_this_pass[vertex] = true;
            }
            collapse_remap[from] = to;
            let source_quadric = quadrics[from];
            quadrics[to].add(source_quadric);
            remaining -= 2;
        }
        if remaining == triangles.len() {
            break;
        }
        triangles.retain_mut(|triangle| {
            *triangle = triangle.map(|vertex| collapse_remap[vertex]);
            let [a, b, c] = *triangle;
            a != b && b != c && c != a
        });
        if triangles.len() * 3 > target_index_count {
            topology = Topology::new(&triangles, vertex_count);
        }
    }

    if triangles.len() * 3 < mesh.indices.len() {
        compact_mesh(mesh, &triangles);
    }
}

fn normalized_positions(vertices: &[Vector3f]) -> Option<Vec<Vector3f>> {
    let mut lo = *vertices.first()?;
    let mut hi = lo;
    for &vertex in vertices {
        if ![vertex.x, vertex.y, vertex.z].iter().all(|v| v.is_finite()) {
            return None;
        }
        lo = min(lo, vertex);
        hi = max(hi, vertex);
    }
    let extent = hi - lo;
    let scale = extent.x.max(extent.y).max(extent.z);
    (scale > 0.0 && scale.is_finite()).then(|| {
        vertices
            .iter()
            .map(|&vertex| (vertex - lo) / scale)
            .collect()
    })
}

fn locked_vertices(mesh: &MeshArrays) -> Vec<bool> {
    let mut locked: Vec<bool> = mesh
        .lod_data
        .iter()
        .map(|attrib| {
            // Keep the entire morphing band intact when the transition triangles
            // are generated separately from the original SDF.
            attrib.cell_border_mask != 0
        })
        .collect();
    let mut seen = HashMap::with_capacity(mesh.vertices.len());
    for (i, vertex) in mesh.vertices.iter().enumerate() {
        let key = [vertex.x, vertex.y, vertex.z].map(|v| if v == 0.0 { 0 } else { v.to_bits() });
        if let Some(other) = seen.insert(key, i) {
            // Coincident vertices can carry different palettes or normals.
            locked[i] = true;
            locked[other] = true;
        }
    }
    locked
}

fn initial_quadrics(triangles: &[Triangle], positions: &[Vector3f]) -> Vec<Quadric> {
    let mut quadrics = vec![Quadric::default(); positions.len()];
    for &triangle in triangles {
        let quadric = Quadric::from_triangle(triangle.map(|vertex| positions[vertex]));
        for vertex in triangle {
            quadrics[vertex].add(quadric);
        }
    }
    quadrics
}

fn compact_mesh(mesh: &mut MeshArrays, triangles: &[Triangle]) {
    let mut remap = vec![-1i32; mesh.vertices.len()];
    for &vertex in triangles.iter().flatten() {
        remap[vertex] = 0;
    }
    let mut next = 0;
    for index in &mut remap {
        if *index >= 0 {
            *index = next;
            next += 1;
        }
    }
    mesh.indices.clear();
    mesh.indices
        .extend(triangles.iter().flatten().map(|&vertex| remap[vertex]));
    retain_used(&mut mesh.vertices, &remap);
    retain_used(&mut mesh.normals, &remap);
    retain_used(&mut mesh.lod_data, &remap);
    retain_used(&mut mesh.texture_data, &remap);
}

fn retain_used<T>(values: &mut Vec<T>, remap: &[i32]) {
    let mut remap = remap.iter();
    values.retain(|_| remap.next().is_some_and(|&index| index >= 0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vector3i;
    use crate::meshers::transvoxel::texturing::TexturingMode;
    use crate::meshers::{MesherInput, MesherOutput, SurfaceArrays, TransvoxelMesher, VoxelMesher};
    use crate::storage::{ChannelDepth, ChannelId, VoxelBuffer};

    #[test]
    fn optimization_compacts_regular_mesh_and_preserves_its_seams_and_attributes() {
        let size = Vector3i::splat(19);
        let mut buffer = VoxelBuffer::with_size(size);
        let sdf = ChannelId::Sdf.index();
        let weights = ChannelId::Weights.index();
        let center = Vector3f::new(9.137, 9.37, 9.91);
        buffer.set_channel_depth(sdf, ChannelDepth::Bit32);
        for z in 0..size.z {
            for x in 0..size.x {
                for y in 0..size.y {
                    let p = Vector3f::new(x as f32, y as f32, z as f32);
                    buffer.set_voxel_f(length(p - center) - 9.2, x, y, z, sdf);
                    buffer.set_voxel(0x0018 + ((x + y + z) % 8) as u64, x, y, z, weights);
                }
            }
        }
        let mut input = MesherInput::new(&buffer, Vector3i::zero(), 0);
        input.lod_hint = true;
        input.collision_hint = true;
        let build = |mesher: TransvoxelMesher| {
            let mut output = MesherOutput::default();
            mesher
                .with_texturing(TexturingMode::Mixel4S4, false)
                .build(&mut output, &input);
            let SurfaceArrays::Transvoxel(mesh) = output.surfaces.remove(0).arrays else {
                panic!("expected transvoxel geometry");
            };
            (
                mesh,
                output.collision_surface.submesh_vertex_end as usize,
                output.collision_surface.submesh_index_end as usize,
            )
        };
        let (original, vertices, indices) = build(TransvoxelMesher::new());
        let (reduced, new_vertices, new_indices) =
            build(TransvoxelMesher::new().with_mesh_optimization(0.5, 0.2));
        let (_, _, strict_indices) =
            build(TransvoxelMesher::new().with_mesh_optimization(0.5, 0.0));
        let (identity, _, _) = build(TransvoxelMesher::new().with_mesh_optimization(1.0, 0.2));

        assert_eq!(identity.vertices, original.vertices);
        assert_eq!(identity.normals, original.normals);
        assert_eq!(identity.indices, original.indices);
        assert_eq!(identity.lod_data, original.lod_data);
        assert_eq!(identity.texture_data, original.texture_data);

        assert!(new_vertices < vertices && new_indices < indices);
        assert!(new_indices < strict_indices);
        assert!(vertices < original.vertices.len() && indices < original.indices.len());
        assert_eq!(reduced.vertices.len(), reduced.normals.len());
        assert_eq!(reduced.vertices.len(), reduced.lod_data.len());
        assert_eq!(reduced.vertices.len(), reduced.texture_data.len());
        assert_eq!(
            reduced.vertices[new_vertices..],
            original.vertices[vertices..]
        );
        assert_eq!(
            reduced.normals[new_vertices..],
            original.normals[vertices..]
        );
        assert_eq!(
            reduced.lod_data[new_vertices..],
            original.lod_data[vertices..]
        );
        assert_eq!(
            reduced.texture_data[new_vertices..],
            original.texture_data[vertices..]
        );
        assert!(reduced.indices[new_indices..]
            .iter()
            .map(|&index| index as usize - new_vertices)
            .eq(original.indices[indices..]
                .iter()
                .map(|&index| index as usize - vertices)));

        // Every retained vertex keeps the original normal, palette, and LOD
        // attributes. The complete band that morphs into transitions stays.
        let same_vertex = |before: usize, after: usize| {
            original.vertices[before] == reduced.vertices[after]
                && original.normals[before] == reduced.normals[after]
                && original.lod_data[before] == reduced.lod_data[after]
                && original.texture_data[before] == reduced.texture_data[after]
        };
        assert!(
            (0..new_vertices).all(|after| (0..vertices).any(|before| same_vertex(before, after)))
        );
        assert!((0..vertices)
            .filter(|&i| original.lod_data[i].cell_border_mask != 0)
            .all(|before| (0..new_vertices).any(|after| same_vertex(before, after))));
        assert!(reduced.indices[..new_indices].chunks_exact(3).all(|tri| {
            assert!(tri
                .iter()
                .all(|index| (0..new_vertices as i32).contains(index)));
            let a = reduced.vertices[tri[0] as usize];
            let b = reduced.vertices[tri[1] as usize];
            let c = reduced.vertices[tri[2] as usize];
            length_squared(cross(b - a, c - a)) > 0.0
        }));
    }
}
