use voxel_core::destruction::{
    service::Templates,
    source::{SourceMesh, SourceTriangle},
};
use voxel_core::math::{vector3::math as v3, Vector3f as V, Vector3i};

#[path = "destruction/fixture.rs"]
mod fixture;
use fixture::{cube, face, X, Y, Z};

fn cylinder(segments: usize) -> Vec<SourceTriangle> {
    let mut faces = Vec::new();
    let ring = |i: usize| {
        let angle = std::f32::consts::TAU * i as f32 / segments as f32;
        X * angle.cos() + Z * angle.sin()
    };
    for i in 0..segments {
        let a = ring(i);
        // The side has separate positions at 0 and TAU. Both caps wrap.
        let b = ring(i + 1);
        let c = ring((i + 1) % segments);
        let uv = [[0., 0.], [1., 0.], [1., 1.]];
        faces.push(face([a - Y, b - Y, b + Y], uv, 4));
        faces.push(face([a - Y, b + Y, a + Y], uv, 4));
        faces.push(face([Y, a + Y, c + Y], uv, 9));
        faces.push(face([-Y, c - Y, a - Y], uv, 11));
    }
    faces
}

#[test]
fn split_vertices_keep_material_uv_color_and_clockwise_normal() {
    let mesh = SourceMesh::new(cube(V::splat(1.0))).unwrap();
    assert_eq!(mesh.bounds(), (V::splat(-1.), V::splat(1.)));
    for (id, normal) in [X, -X, Y, -Y, Z, -Z].into_iter().enumerate() {
        let s = mesh.sample(normal * 1.25);
        assert_eq!(s.normal, normal);
        assert_eq!(s.surface, id as u16);
        assert_eq!(s.distance, 0.25);
        assert_eq!(s.uv, [0.5, 0.5]);
    }
    let s = mesh.sample(V::new(0.875, -0.5, 0.5));
    assert_eq!(s.distance, -0.125);
    assert_eq!(s.uv, [0.75, 0.25]);
    assert_eq!(s.color, [0.75, 0.25, 0.25, 0.375]);
    // The corner nearest two surfaces keeps the first face in source order.
    let s = mesh.sample(V::new(2., 2., -0.5));
    assert_eq!(s.surface, 0);
    assert_eq!(s.uv, [0.25, 1.]);
    assert_eq!(s.distance, 2.0_f32.sqrt());
}

#[test]
fn remeshed_triangle_stays_in_one_uv_chart_at_a_material_boundary() {
    let mesh = SourceMesh::new(cube(V::splat(1.0))).unwrap();
    let points = [
        V::new(1., 0.5, 0.),
        V::new(1., 0.5, 0.5),
        V::new(0.875, 1.125, 0.),
    ];
    assert_eq!(mesh.sample(points[2]).surface, 2);
    let samples = mesh.project_face(points);
    assert!(samples.iter().all(|s| s.surface == 0 && s.normal == X));
    assert_eq!(samples[0].uv, [0.5, 0.75]);
    assert_eq!(samples[1].uv, [0.75, 0.75]);
    assert_eq!(samples[2].uv, [0.5, 1.0625]);
    assert_eq!(samples[2].distance, -0.125);
    assert_eq!(samples[2].color[1], 1.);
}

#[test]
fn grid_matches_analytic_box_on_diagonals_edges_corners_and_outside() {
    let extent = V::new(1., 0.75, 0.5);
    let mesh = SourceMesh::new(cube(extent)).unwrap();
    let size = Vector3i::new(23, 19, 17);
    let origin = V::new(-1.25, -1.125, -1.);
    let pitch = 0.125;
    let grid = mesh.sample_grid(origin, pitch, size).unwrap();
    let mut index = 0;
    for z in 0..size.z {
        for x in 0..size.x {
            for y in 0..size.y {
                let p = origin + V::new(x as f32, y as f32, z as f32) * pitch;
                let d = v3::abs(p) - extent;
                let analytic = v3::length(v3::max(d, V::zero())) + d.x.max(d.y).max(d.z).min(0.);
                assert!((mesh.signed_distance(p) - analytic).abs() < 1e-6, "{p:?}");
                assert_eq!(
                    grid[index],
                    (analytic * 256. / pitch).round() as i16,
                    "{p:?}"
                );
                index += 1;
            }
        }
    }
    assert_eq!(grid.len(), index);
}

#[test]
fn thin_solids_keep_their_sign_even_below_a_quantization_step() {
    let mesh = SourceMesh::new(cube(V::new(1., 1e-8, 1.))).unwrap();
    assert_eq!(mesh.signed_distance(V::zero()), -1e-8);
    assert_eq!(mesh.signed_distance(Y * 2e-8), 1e-8);
    let grid = mesh
        .sample_grid(-Y * 200., 200., Vector3i::new(1, 3, 1))
        .unwrap();
    assert_eq!(grid, [256, -1, 256]);
    assert_eq!(
        mesh.sample_grid(Y, 1e-6, Vector3i::splat(1)).unwrap(),
        [32767]
    );
}

#[test]
fn cylinder_welds_periodic_roundoff_and_counts_cap_vertex_once() {
    let mesh = SourceMesh::new(cylinder(128)).unwrap();
    let center = mesh.signed_distance(V::zero());
    assert!((center + (std::f32::consts::PI / 128.).cos()).abs() < 1e-6);
    assert_eq!(mesh.sample(Y * 1.2).surface, 9);
    assert_eq!(mesh.sample(-Y * 1.2).surface, 11);
    assert_eq!(mesh.sample(X * 1.2).surface, 4);
    let grid = mesh
        .sample_grid(-Y * 1.5, 0.5, Vector3i::new(1, 7, 1))
        .unwrap();
    assert_eq!(grid, [256, 0, -256, -512, -256, 0, 256]);
}

#[test]
fn hollow_shell_and_mirrored_import_keep_the_correct_sign() {
    let mut faces = cube(V::splat(1.));
    for f in &mut faces {
        f.vertices.swap(1, 2);
    }
    let reversed = SourceMesh::new(faces.clone()).unwrap();
    assert_eq!(reversed.sample(X * 1.5).normal, X);
    assert_eq!(reversed.signed_distance(V::zero()), -1.);
    faces.extend(cube(V::splat(2.)));
    let hollow = SourceMesh::new(faces).unwrap();
    assert_eq!(hollow.signed_distance(V::zero()), 1.);
    assert_eq!(hollow.signed_distance(X * 1.25), -0.25);
    assert_eq!(hollow.sample(X * 0.75).normal, -X);
    let run = hollow
        .sample_grid(-Y * 3., 0.5, Vector3i::new(1, 13, 1))
        .unwrap();
    assert_eq!(
        run,
        [512, 256, 0, -256, 0, 256, 512, 256, 0, -256, 0, 256, 512]
    );
}

#[test]
fn invalid_topology_attributes_queries_and_grids_are_safe() {
    let valid = cube(V::splat(1.));
    assert!(SourceMesh::new(vec![]).is_err());
    assert!(SourceMesh::new(valid[..11].to_vec()).is_err());
    let mut flipped = valid.clone();
    flipped[0].vertices.swap(0, 1);
    assert!(SourceMesh::new(flipped).is_err());
    // The same closed shell twice is still one solid, not a torn mesh.
    let mut repeated = valid.clone();
    repeated.extend_from_slice(&valid);
    assert!(SourceMesh::new(repeated).is_ok());
    for attr in 0..3 {
        let mut bad = valid.clone();
        match attr {
            0 => bad[0].vertices[0].x = f32::INFINITY,
            1 => bad[0].colors[0][3] = f32::NEG_INFINITY,
            _ => bad[0].uv[2][1] = f32::NAN,
        }
        assert!(SourceMesh::new(bad).is_err());
    }
    let degenerate = face([V::zero(), X, X * 2.], [[0.; 2]; 3], 12);
    assert!(SourceMesh::new(vec![degenerate.clone()]).is_err());
    let mut mixed = valid;
    mixed.push(degenerate);
    let mesh = SourceMesh::new(mixed).unwrap();
    assert_eq!(mesh.triangles().len(), 12);
    assert_eq!(mesh.sample(V::splat(f32::NAN)).distance, f32::MAX);
    for pitch in [0., -1., f32::INFINITY, f32::NAN] {
        assert!(mesh
            .sample_grid(V::zero(), pitch, Vector3i::splat(1))
            .is_err());
    }
    for n in [-1, 0, 162, i32::MAX] {
        assert!(mesh.sample_grid(V::zero(), 1., Vector3i::splat(n)).is_err());
    }
    assert!(mesh
        .sample_grid(X * f32::MAX, f32::MAX, Vector3i::splat(2))
        .is_err());
}

#[test]
fn a_grid_too_far_from_the_origin_for_its_pitch_is_refused() {
    // At 2^21 single precision steps by 0.25: twice the pitch. Every sample
    // of an axis would take one position, and a solid would fill the field.
    for (far, ok) in [(32_768., true), (2_097_152., false)] {
        let mut faces = cube(V::splat(1.0));
        for face in &mut faces {
            for vertex in &mut face.vertices {
                *vertex += V::new(far, 0., 0.);
            }
        }
        let mesh = SourceMesh::new(faces).unwrap();
        let grid = mesh.sample_grid(V::new(far - 2., -2., -2.), 0.125, Vector3i::splat(33));
        assert_eq!(grid.is_ok(), ok, "at {far}");
        let baked = Templates::default().prepare(
            {
                let mut faces = cube(V::splat(1.0));
                for face in &mut faces {
                    for vertex in &mut face.vertices {
                        *vertex += V::new(far, 0., 0.);
                    }
                }
                faces
            },
            0.125,
            3,
            false,
        );
        assert_eq!(baked.is_ok(), ok, "baked at {far}");
        if !ok {
            assert_eq!(
                baked.unwrap_err(),
                "voxel grid pitch is below the precision of its coordinates"
            );
        }
    }
}

/// `cube`, with the sides in `fine` divided into a 3 by 3 grid of quads.
fn with_fine_sides(extent: V, fine: &[usize]) -> Vec<SourceTriangle> {
    let mut faces = Vec::new();
    for (side, (n, right, down)) in [
        (X, Z, Y),
        (-X, -Z, Y),
        (Y, X, Z),
        (-Y, -X, Z),
        (Z, Y, X),
        (-Z, -Y, X),
    ]
    .into_iter()
    .enumerate()
    {
        let corner = |u: f32, v: f32| (n + right * (2. * u - 1.) + down * (2. * v - 1.)) * extent;
        let steps = if fine.contains(&side) { 3 } else { 1 };
        for i in 0..steps {
            for j in 0..steps {
                let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                let (s, t) = ((i + 1) as f32 / steps as f32, (j + 1) as f32 / steps as f32);
                let uv = [[u, v], [s, v], [s, t], [u, t]];
                let [a, b, c, d] = uv.map(|[u, v]| corner(u, v));
                faces.push(face([a, b, c], [uv[0], uv[1], uv[2]], side as u16));
                faces.push(face([a, c, d], [uv[0], uv[2], uv[3]], side as u16));
            }
        }
    }
    faces
}

/// Two meshes of one solid answer alike: the same surface at the same
/// distance, and a mapping that differs only by the rounding of a triangle.
fn same_solid(a: &SourceMesh, b: &SourceMesh, probes: &[V], origin: V, size: Vector3i) {
    for &p in probes {
        let (x, y) = (a.sample(p), b.sample(p));
        assert_eq!(
            (x.distance, x.normal, x.surface),
            (y.distance, y.normal, y.surface),
            "{p:?}"
        );
        let near = |x: f32, y: f32| (x - y).abs() <= 1e-5;
        assert!(x.uv.iter().zip(y.uv).all(|(x, y)| near(*x, y)), "{p:?}");
        assert!(
            x.color.iter().zip(y.color).all(|(x, y)| near(*x, y)),
            "{p:?}"
        );
        if let (Some(x), Some(y)) = (x.uv2, y.uv2) {
            assert!(x.iter().zip(y).all(|(x, y)| near(*x, y)), "{p:?}");
        }
    }
    let grid = |mesh: &SourceMesh| mesh.sample_grid(origin, 0.25, size);
    assert_eq!(grid(a).unwrap(), grid(b).unwrap());
}

fn with_secondary_uv(faces: &mut [SourceTriangle]) {
    for face in faces {
        face.uv2 = Some(face.uv.map(|[u, v]| [v, u]));
    }
}

#[test]
fn a_face_that_its_neighbour_divided_along_an_edge_is_split_to_meet_it() {
    let probes = [
        V::new(1.1, 0.75, 0.5),
        V::zero(),
        V::new(1.3, 1.3, 0.3),
        V::splat(0.5),
        V::new(0.9, 1.2, -0.4),
        V::new(-1.05, 0.1, 0.95),
        V::new(0.2, -0.7, -1.1),
        V::new(1., 0.9, 0.7),
        V::new(1.2, 1., 0.),
        V::new(1.1, 0.95, 0.1),
        V::new(-1.05, -0.4, -0.95),
        V::new(-0.4, -1.05, 0.95),
    ];
    // The +Y side meets the edge (1, 1, z) in two triangles, and the +X
    // side meets it in one: a seam that ends in the middle of a face.
    let mut faces = cube(V::splat(1.));
    let middle = X + Y;
    assert_eq!(faces[4].vertices, [Y - X - Z, Y + X - Z, Y + X + Z]);
    faces[4].vertices[2] = middle;
    faces[4].uv[2] = [1., 0.5];
    faces[4].colors[2] = [1., 0.5, 0., 0.5];
    faces.push(face(
        [Y - X - Z, middle, Y + X + Z],
        [[0., 0.], [1., 0.5], [1., 1.]],
        2,
    ));
    with_secondary_uv(&mut faces);
    let mut whole = cube(V::splat(1.));
    with_secondary_uv(&mut whole);
    let (torn, plain) = (
        SourceMesh::new(faces.clone()).unwrap(),
        SourceMesh::new(whole).unwrap(),
    );
    assert_eq!(torn.triangles().len(), 14);
    same_solid(&torn, &plain, &probes, V::splat(-1.5), Vector3i::splat(13));
    let s = torn.sample(V::new(1.1, 0.95, 0.1));
    assert_eq!(s.surface, 0);
    assert_eq!(s.uv, [0.55, 0.975]);
    assert_eq!(s.uv2, Some([0.975, 0.55]));
    // Three sides divided three ways against three left whole. A coarse
    // triangle along one divided edge becomes three, and one in the corner
    // of two becomes seven.
    let torn = SourceMesh::new(with_fine_sides(V::splat(1.), &[2, 4, 5])).unwrap();
    assert_eq!(torn.triangles().len(), 80);
    let plain = SourceMesh::new(cube(V::splat(1.))).unwrap();
    same_solid(&torn, &plain, &probes, V::splat(-1.5), Vector3i::splat(13));
    // A box that is not a cube, with five sides divided.
    let extent = V::new(2., 0.75, 1.5);
    let torn = SourceMesh::new(with_fine_sides(extent, &[0, 1, 3, 4, 5])).unwrap();
    assert_eq!(torn.triangles().len(), 104);
    let plain = SourceMesh::new(cube(extent)).unwrap();
    let far: Vec<_> = probes
        .iter()
        .map(|p| V::new(p.x * 2., p.y * 0.75, p.z * 1.5))
        .collect();
    same_solid(
        &torn,
        &plain,
        &far,
        V::new(-2.5, -1.5, -2.),
        Vector3i::new(21, 13, 17),
    );
    // A missing face is still a hole.
    faces.swap_remove(0);
    assert_eq!(
        SourceMesh::new(faces).unwrap_err(),
        "source mesh has open, non-manifold or inconsistently wound edges"
    );
    // The seam ends a rounding away from the edge it lies on.
    let mut near = cube(V::splat(1.));
    let off = V::new(1. + 4.0 * f32::EPSILON, 1., 0.);
    near[4].vertices[2] = off;
    near.push(face(
        [Y - X - Z, off, Y + X + Z],
        [[0., 0.], [1., 0.5], [1., 1.]],
        2,
    ));
    let torn = SourceMesh::new(near).unwrap();
    assert_eq!(torn.triangles().len(), 14);
    assert_eq!(
        torn.bounds(),
        (V::splat(-1.), V::new(1. + 4.0 * f32::EPSILON, 1., 1.))
    );
}

#[test]
fn worker_tiles_reproduce_the_same_zxy_field() {
    let mesh = SourceMesh::new(cylinder(96)).unwrap();
    let size = Vector3i::new(15, 15, 8);
    let origin = V::new(-1.75, -1.75, -2.);
    let pitch = 0.25;
    let whole = mesh
        .sample_grid(origin, pitch, Vector3i::new(15, 15, 16))
        .unwrap();
    std::thread::scope(|s| {
        let tile = |z: f32| mesh.sample_grid(origin + Z * z, pitch, size).unwrap();
        let a = s.spawn(move || tile(0.));
        let b = s.spawn(move || tile(2.));
        assert_eq!([a.join().unwrap(), b.join().unwrap()].concat(), whole);
    });
}

/// Run with `cargo test --release -p voxel-core --test destruction_source -- --ignored --nocapture`.
#[test]
#[ignore = "CPU timing for mesh preparation and dense voxelization"]
fn dense_mesh_bake_timing() {
    use std::time::Instant;

    for faces in [cube(V::splat(1.)), cylinder(512)] {
        let start = Instant::now();
        let mesh = SourceMesh::new(faces).unwrap();
        let build = start.elapsed();
        let mut times = Vec::new();
        let mut previous = None;
        for _ in 0..4 {
            let start = Instant::now();
            let tile = mesh
                .sample_grid(V::splat(-1.125), 2.25 / 64., Vector3i::splat(64))
                .unwrap();
            times.push(start.elapsed());
            if let Some(ref other) = previous {
                assert_eq!(&tile, other);
            }
            previous = Some(tile);
        }
        let field = previous.unwrap();
        let solid = field.iter().filter(|v| **v < 0).count();
        let checksum = field.iter().map(|&v| i64::from(v)).sum::<i64>();
        assert!(solid > 0 && solid < field.len());
        eprintln!("{} triangles, index {build:?}, {} samples, bakes {times:?}, solid {solid}, sum {checksum}",mesh.triangles().len(),field.len());
    }
}

#[test]
fn parallel_grid_matches_single_slice_bakes_at_non_binary_pitch() {
    let pitch = 0.06237;
    // Both cost classes include a final short batch. The detailed mesh
    // exercises the parallel path even though it has fewer than 65k samples.
    for (segments, size) in [
        (48, Vector3i::new(53, 38, 51)),
        (96, Vector3i::new(31, 33, 37)),
    ] {
        let mesh = SourceMesh::new(cylinder(segments)).unwrap();
        let origin = V::splat(-1.21);
        let parallel = mesh.sample_grid(origin, pitch, size).unwrap();
        let mut reference = Vec::new();
        for z in 0..size.z {
            reference.extend(
                mesh.sample_grid(
                    origin + Z * (z as f32 * pitch),
                    pitch,
                    Vector3i::new(size.x, size.y, 1),
                )
                .unwrap(),
            );
        }
        assert_eq!(parallel, reference);
    }
}
