use std::collections::HashSet;
use std::sync::Arc;
use voxel_core::destruction::{
    inertia::MassFrame,
    source::{SourceMesh, SourceTriangle},
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::{vector3::math as v, Box3i, Vector3f as V, Vector3i};

#[path = "destruction/fixture.rs"]
mod fixture;

fn block(half: V, pitch: f32) -> Volume {
    let source = Arc::new(SourceMesh::new(fixture::cube(half)).unwrap());
    Arc::new(Blueprint::prepare(source, pitch, 0, false, 13).unwrap()).instance(Mode::Cubes)
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() <= 2e-5 * b.abs().max(1.), "{a} != {b}");
}

fn frame(volume: &mut Volume) -> MassFrame {
    let a = volume.mass_frame(1, 1600., false).unwrap();
    let b = volume.mass_frame(1, 1600., true).unwrap();
    assert_eq!(a.tensor, b.tensor);
    assert_eq!(a.center, b.center);
    assert_eq!(a.mass_kg, b.mass_kg);
    let old = volume.material_mass_properties(1, 1600.).unwrap();
    assert_eq!(a.mass_kg, old.mass_kg);
    assert_eq!(a.center, old.center);
    let [x, y, z] = b.axes;
    close(v::dot(x, v::cross(y, z)), 1.);
    for i in 0..3 {
        close(b.tensor[i][i], old.inertia[i]);
        for j in 0..3 {
            close(v::dot(b.axes[i], b.axes[j]), f32::from(i == j));
            let m = v::dot(b.axes[i] * b.principal, b.axes[j]);
            assert!((m - b.tensor[i][j]).abs() <= 2e-6 * v::length(b.principal));
        }
    }
    b
}

#[test]
fn mirrored_elbows_have_opposite_products_and_the_same_spectrum() {
    for sign in [-1., 1.] {
        let mut stock = block(V::splat(1.5), 1.);
        stock
            .edit(V::zero(), Brush::Sphere(5.), Operation::Cut)
            .unwrap();
        assert!(stock.mass_frame(1, 1., true).is_none());
        for p in [V::zero(), fixture::X * sign, fixture::Y] {
            stock
                .edit(p, Brush::Sphere(0.1), Operation::Build(1))
                .unwrap();
        }
        let a = stock.mass_frame(1, 1., true).unwrap();
        close(a.mass_kg, 3.);
        close(a.center.x, sign / 3.);
        close(a.tensor[0].y, sign / 3.);
        close(a.tensor[0].x, 7. / 6.);
        close(a.tensor[2].z, 11. / 6.);
        let mut values = [a.principal.x, a.principal.y, a.principal.z];
        values.sort_by(f32::total_cmp);
        for (x, y) in values.into_iter().zip([5. / 6., 1.5, 11. / 6.]) {
            close(x, y);
        }
        frame(&mut stock);
    }
}

#[test]
fn changed_pages_and_density_are_local_to_each_fork() {
    let mut stock = block(V::splat(2.), 0.125);
    let uniform = frame(&mut stock);
    assert_eq!(frame(&mut stock).scanned_samples, 0);
    let mut branch = stock.clone();
    let at = V::new(0.5625, -0.3125, 0.8125);
    for op in [Operation::Cut, Operation::Build(5), Operation::Restore] {
        branch.edit(at, Brush::Sphere(0.06), op).unwrap();
        let m = frame(&mut branch);
        assert!(m.scanned_samples > 0 && m.scanned_samples <= 2048);
        if matches!(op, Operation::Build(_)) {
            assert!(m.mass_kg > uniform.mass_kg);
            assert!(m.tensor[0].y > 0. && m.tensor[0].z < 0. && m.tensor[1].z > 0.);
        }
        assert_eq!(frame(&mut stock).scanned_samples, 0);
    }
    assert_eq!(frame(&mut branch).tensor, uniform.tensor);
    let scaled = branch.mass_frame(1, 800., true).unwrap();
    assert_eq!(scaled.scanned_samples, 0);
    close(scaled.mass_kg, uniform.mass_kg * 0.5);
    let wood = branch.mass_frame(2, 1600., true).unwrap();
    assert_eq!(wood.scanned_samples, uniform.scanned_samples);
    close(wood.mass_kg, 650. * 64.);
    for density in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(branch.mass_frame(1, density, true).is_none());
    }
    assert!(branch.mass_frame(0, 1600., true).is_none());
}

fn cells(v: &Volume) -> HashSet<[i32; 3]> {
    Box3i::new(Vector3i::zero(), v.size())
        .iter_cells_zxy()
        .filter(|&p| v.signed_sample(p).unwrap() < 0)
        .map(|p| std::array::from_fn(|i| (16. * v.origin()[i]).round() as i32 + 2 * p[i]))
        .collect()
}

#[test]
fn split_reload_split_keeps_each_sample_once_and_recombines_the_tensor() {
    let mut parent = block(V::new(2., 1., 0.625), 0.125);
    let p = V::new(1.25, 0.375, 0.25);
    for op in [Operation::Cut, Operation::Build(5)] {
        parent
            .edit(p, Brush::Box(V::new(0.5, 0.25, 0.25)), op)
            .unwrap();
    }
    let before = frame(&mut parent);
    let all = cells(&parent);
    let mut parts = Vec::new();
    for x in [-1., 1.] {
        let points = [(x, -2.), (3., -2.), (3., 2.), (x, 2.)].map(|(a, b)| V::new(a, b, 0.));
        let mut cut = parent.slice_profile(&points, 2., 1, 1, None, None).unwrap();
        assert_eq!(cut.len(), 1);
        frame(&mut parent);
        parts.push(parent);
        let mut child = cut.pop().unwrap();
        let current = frame(&mut child);
        parent = child.fork_delta(&child.delta()).unwrap();
        let loaded = frame(&mut parent);
        assert!(loaded.scanned_samples > 0);
        assert_eq!(loaded.tensor, current.tensor);
        assert_eq!(loaded.center, current.center);
    }
    parts.push(parent);
    let mut union = HashSet::new();
    let mut total = 0.;
    let mut center = V::zero();
    let mut rows = [V::zero(); 3];
    for mut part in parts {
        for p in cells(&part) {
            assert!(union.insert(p));
        }
        let m = frame(&mut part);
        total += m.mass_kg;
        center += m.center * m.mass_kg;
        let r = m.center - before.center;
        for (i, row) in rows.iter_mut().enumerate() {
            *row += m.tensor[i] - r * (r[i] * m.mass_kg);
            row[i] += v::dot(r, r) * m.mass_kg;
        }
    }
    assert_eq!(union, all);
    close(total, before.mass_kg);
    for i in 0..3 {
        close(center[i] / total, before.center[i]);
        for (j, other) in before.tensor.iter().enumerate() {
            assert!((rows[i][j] - other[i]).abs() < 0.003);
        }
    }
}

// Independent signed tetrahedral integration for the uniform, closed box.
// A tetrahedron (0,a,b,c) contributes V * (ssᵀ + aaᵀ + bbᵀ + ccᵀ)/20.
fn mesh_control(faces: Vec<SourceTriangle>) -> Option<(f32, V, [V; 3])> {
    // Check directed edges before the game importer can repair winding.
    let mut edges = HashSet::new();
    for face in &faces {
        let vertices = face.vertices.map(|p| [p.x, p.y, p.z].map(f32::to_bits));
        for i in 0..3 {
            if !edges.insert((vertices[i], vertices[(i + 1) % 3])) {
                return None;
            }
        }
    }
    if edges.iter().any(|&(a, b)| !edges.contains(&(b, a))) {
        return None;
    }
    let mesh = SourceMesh::new(faces).ok()?;
    if mesh.is_sheet() {
        return None;
    }
    let mut volume = 0.;
    let mut first = V::zero();
    let mut second = [V::zero(); 3];
    for f in mesh.triangles() {
        let [a, b, c] = f.vertices;
        let dv = v::dot(a, v::cross(b, c)) / 6.;
        let s = a + b + c;
        volume += dv;
        first += s * (dv / 4.);
        for (i, row) in second.iter_mut().enumerate() {
            *row += (s * s[i] + a * a[i] + b * b[i] + c * c[i]) * (dv / 20.);
        }
    }
    let center = first / volume;
    for (i, row) in second.iter_mut().enumerate() {
        *row = (*row - center * (volume * center[i])) * volume.signum();
    }
    let tr = second[0].x + second[1].y + second[2].z;
    for (i, row) in second.iter_mut().enumerate() {
        *row = -*row;
        row[i] += tr;
    }
    Some((volume.abs(), center, second))
}

#[test]
fn closed_box_matches_triangle_integrals_at_three_resolutions() {
    let half = V::new(1., 1.5, 0.5);
    let mut faces = fixture::cube(half);
    let (volume, center, tensor) = mesh_control(faces.clone()).unwrap();
    for pitch in [0.25, 0.125, 0.0625] {
        let a = block(half, pitch).mass_frame(1, 1., true).unwrap();
        close(a.mass_kg, volume);
        for i in 0..3 {
            close(a.center[i], center[i]);
            for (j, other) in tensor.iter().enumerate() {
                close(a.tensor[i][j], other[i]);
            }
        }
    }
    faces[0].vertices.swap(0, 1);
    assert!(mesh_control(faces.clone()).is_none());
    faces.remove(0);
    assert!(mesh_control(faces).is_none());
}
