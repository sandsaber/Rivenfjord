use std::sync::Arc;
use voxel_core::destruction::{
    service::Templates,
    source::{SourceMesh, SourceTriangle},
    volume::{Blueprint, Mode},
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
    // A cube that lacks a triangle is a sheet around a cavity, not a solid.
    let sheet = SourceMesh::new(valid[..11].to_vec()).unwrap();
    assert!(sheet.is_sheet());
    assert_eq!(sheet.triangles().len(), 11);
    // A triangle wound against its neighbours is turned the way they are.
    let mut flipped = valid.clone();
    flipped[0].vertices.swap(0, 1);
    let repaired = SourceMesh::new(flipped).unwrap();
    assert!(!repaired.is_sheet());
    assert_eq!(repaired.signed_distance(V::zero()), -1.);
    assert_eq!(repaired.sample(X * 1.5).normal, X);
    // Three faces that take one edge the same way are no mesh to make solid.
    let fan = [Y, Z, Y + Z].map(|far| face([V::zero(), X, far], [[0.; 2]; 3], 12));
    assert!(SourceMesh::new(fan.to_vec()).is_err());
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

/// Two triangles of a 2 by 2 square at `height`, drawn for a viewer above it.
fn ceiling(height: f32) -> Vec<SourceTriangle> {
    let corners = [
        V::new(-1., height, -1.),
        V::new(1., height, -1.),
        V::new(1., height, 1.),
        V::new(-1., height, 1.),
    ];
    [
        ([[0., 0.], [1., 0.], [1., 1.]], [0, 1, 2]),
        ([[0., 0.], [1., 1.], [0., 1.]], [0, 2, 3]),
    ]
    .into_iter()
    .map(|(uv, [a, b, c])| face([corners[a], corners[b], corners[c]], uv, 5))
    .collect()
}

#[test]
fn an_open_sheet_becomes_a_solid_behind_its_visible_side() {
    let sheet = Arc::new(SourceMesh::new(ceiling(0.)).unwrap());
    assert!(sheet.is_sheet());
    // A sheet may lie in one plane, and nothing lies inside it.
    assert_eq!(sheet.bounds(), (V::new(-1., 0., -1.), V::new(1., 0., 1.)));
    assert_eq!(sheet.signed_distance(V::zero()), 0.);
    assert_eq!(sheet.signed_distance(-Y * 0.5), 0.5);
    assert_eq!(sheet.signed_distance(Y * 0.5), 0.5);
    assert_eq!(
        sheet
            .sample_grid(-Y * 0.5, 0.25, Vector3i::new(1, 3, 1))
            .unwrap(),
        [512, 256, 0]
    );
    for pitch in [0., f32::NAN] {
        assert_eq!(sheet.solid_for(pitch).unwrap_err(), "invalid voxel pitch");
    }
    let solid = sheet.solid_for(0.25).unwrap();
    assert!(!solid.is_sheet());
    // The drawn side stays where it is. The back lies 1.25 pitches behind it.
    let thickness = 1.25 * 0.25;
    let back = -Y * thickness;
    assert_eq!(
        solid.bounds(),
        (V::new(-1., -thickness, -1.), V::new(1., 0., 1.))
    );
    assert_eq!(solid.triangles().len(), 12);
    assert_eq!(solid.signed_distance(-Y * 0.1), -0.1);
    assert_eq!(solid.signed_distance(Y * 0.2), 0.2);
    assert_eq!(solid.signed_distance(back - Y * 0.5), 0.5);
    // The rim closes the four sides.
    assert!((solid.signed_distance(V::new(1.2, -0.1, 0.)) - 0.2).abs() < 1e-6);
    // A back corner keeps the attributes of the front corner it moved from.
    let s = solid.sample(V::new(0.2, -0.9, 0.));
    assert!((s.distance - 0.5875).abs() < 1e-6);
    assert_eq!((s.normal, s.uv, s.surface), (-Y, [0.6, 0.5], 5));
    // So does a rim corner.
    let s = solid.sample(V::new(1.1, -0.1, 0.2));
    assert!((s.distance - 0.1).abs() < 1e-6);
    assert_eq!((s.normal, s.uv), (X, [1., 0.6]));
    let s = solid.sample(V::new(0., -0.1, -1.1));
    assert!((s.distance - 0.1).abs() < 1e-6);
    assert_eq!(s.uv, [0.5, 0.]);
    assert!(v3::length(s.normal + Z) < 1e-6);
    // Whatever the offset of the grid, a layer of samples lies behind the
    // drawn side, and none lies in front of it.
    let size = Vector3i::new(3, 8, 3);
    for step in 0..8 {
        let origin = V::new(-0.25, -0.5 + step as f32 * 0.03125, -0.25);
        let grid = solid.sample_grid(origin, 0.25, size).unwrap();
        let middle = &grid[32..40];
        let layers = middle.iter().filter(|d| **d < 0).count();
        assert!((1..=2).contains(&layers), "offset {step}: {middle:?}");
        for (y, d) in middle.iter().enumerate() {
            if *d < 0 {
                let y = origin.y + y as f32 * 0.25;
                assert!(y < 0. && y > -thickness, "{y}");
            }
        }
    }
    // The template a bake makes has that solid.
    let (base, hit) = Templates::default()
        .prepare(ceiling(0.), 0.25, 1, false)
        .unwrap();
    assert!(!hit);
    assert!(!base.source().is_sheet());
    assert_eq!(base.source().triangles().len(), 12);
    let volume = base.instance(Mode::Smooth);
    assert_eq!(volume.solid_count(), 128);
    assert_eq!(volume.signed_sample(Vector3i::new(8, 4, 8)), Some(-32));
    assert_eq!(volume.signed_sample(Vector3i::new(8, 5, 8)), Some(-32));
    assert_eq!(volume.signed_sample(Vector3i::new(8, 6, 8)), Some(224));
}

#[test]
fn faces_wound_against_their_neighbours_are_turned_and_a_mobius_strip_is_refused() {
    let mut plain = cube(V::splat(1.));
    with_secondary_uv(&mut plain);
    let plain = SourceMesh::new(plain).unwrap();
    // An export turns one triangle, attributes and all. They travel back with
    // its corners, so the point keeps the mapping it had.
    let mut faces = cube(V::splat(1.));
    with_secondary_uv(&mut faces);
    faces[3].vertices.swap(0, 1);
    faces[3].uv.swap(0, 1);
    faces[3].uv2.as_mut().unwrap().swap(0, 1);
    faces[3].colors.swap(0, 1);
    let repaired = SourceMesh::new(faces).unwrap();
    assert!(!repaired.is_sheet());
    let s = repaired.sample(V::new(-1., 0.5, 0.5));
    assert_eq!(
        (s.normal, s.uv, s.uv2, s.surface),
        (-X, [0.25, 0.75], Some([0.75, 0.25]), 1)
    );
    assert_eq!(s.color, [0.25, 0.75, 0.75, 0.625]);
    let probes = [
        V::new(-1., 0.5, 0.5),
        V::new(0.875, -0.5, 0.5),
        X * 1.5,
        -X * 0.75,
    ];
    same_solid(
        &repaired,
        &plain,
        &probes,
        V::splat(-1.5),
        Vector3i::splat(13),
    );
    // Most of a part decides the winding it keeps.
    let mut majority = cube(V::splat(1.));
    for f in &mut majority[..7] {
        f.vertices.swap(1, 2);
    }
    let majority = SourceMesh::new(majority).unwrap();
    assert!(!majority.is_sheet());
    assert_eq!(majority.signed_distance(V::zero()), -1.);
    for normal in [X, -X, Y, -Y, Z, -Z] {
        assert_eq!(majority.sample(normal * 1.25).normal, normal);
    }
    // A sheet whose face is reversed against its neighbours is the sheet again.
    let mut sheet = ceiling(0.);
    sheet[1].vertices.swap(0, 1);
    let solid = Arc::new(SourceMesh::new(sheet).unwrap())
        .solid_for(0.25)
        .unwrap();
    assert_eq!(
        solid.bounds(),
        (V::new(-1., -0.3125, -1.), V::new(1., 0., 1.))
    );
    assert_eq!(solid.signed_distance(-Y * 0.1), -0.1);
    assert_eq!(solid.signed_distance(Y * 0.2), 0.2);
    assert_eq!(solid.triangles().len(), 12);
    // A strip that turns over once on its way round has no winding at all.
    let h = 3.0f32.sqrt() / 2.;
    let stations = [
        (X, Y),
        (X * -0.5 + Z * h, V::new(-0.5 * h, 0.5, 0.75)),
        (X * -0.5 - Z * h, V::new(-0.5 * h, -0.5, -0.75)),
    ];
    let side = |station: usize, sign: f32| stations[station].0 * 2. + stations[station].1 * sign;
    let uv = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
    let mut strip = Vec::new();
    for i in 0..3 {
        // The last quad arrives at the first station turned over.
        let (a, b, c, d) = if i == 2 {
            (side(2, -1.), side(2, 1.), side(0, -1.), side(0, 1.))
        } else {
            (side(i, -1.), side(i, 1.), side(i + 1, 1.), side(i + 1, -1.))
        };
        strip.push(face([a, b, c], [uv[0], uv[1], uv[2]], 3));
        strip.push(face([c, d, a], [uv[2], uv[3], uv[0]], 3));
    }
    assert_eq!(
        SourceMesh::new(strip).unwrap_err(),
        "source mesh has open, non-manifold or inconsistently wound edges"
    );
}

/// A square of half-extents `right` and `down`, seen from the side that
/// `down × right` points to.
fn square(center: V, right: V, down: V) -> Vec<SourceTriangle> {
    let corner = |[u, v]: [f32; 2]| center + right * (2. * u - 1.) + down * (2. * v - 1.);
    [
        [[0., 0.], [1., 0.], [1., 1.]],
        [[0., 0.], [1., 1.], [0., 1.]],
    ]
    .into_iter()
    .map(|uv| face(uv.map(corner), uv, 3))
    .collect()
}

#[test]
fn a_sheet_keeps_its_thickness_at_a_fold_and_its_side_on_a_slope() {
    // The floor and the wall of a room: one seen from above, the other from
    // the room. Each is behind the other's side of the edge they share, and
    // both diagonals start at the same end of that edge.
    let mut faces = square(V::new(0., 0., -0.5), X, Z * 0.5);
    for (vertices, uv) in [
        (
            [V::new(1., 0., 0.), V::new(-1., 1., 0.), V::new(-1., 0., 0.)],
            [[0., 0.], [1., 0.], [1., 1.]],
        ),
        (
            [V::new(1., 0., 0.), V::new(1., 1., 0.), V::new(-1., 1., 0.)],
            [[0., 0.], [1., 1.], [0., 1.]],
        ),
    ] {
        faces.push(face(vertices, uv, 3));
    }
    let sheet = Arc::new(SourceMesh::new(faces).unwrap());
    assert!(sheet.is_sheet());
    let solid = sheet.solid_for(0.25).unwrap();
    let thickness = 1.25 * 0.25;
    let near = |p: V, d: f32| assert!((solid.signed_distance(p) - d).abs() < 1e-6, "{p:?}");
    // Four faces, their four backs, and two triangles for each of six rim edges.
    assert_eq!(solid.triangles().len(), 20);
    near(V::new(0., 0.5, 0.05), -0.05);
    // Behind the fold the floor is as thick as it is further away from it.
    near(V::new(0.3, -0.05, -0.3), -0.05);
    near(V::new(0.3, -thickness + 0.05, -0.3), -0.05);
    near(V::new(0.3, -thickness - 0.1, -0.3), 0.1);
    // The corner behind the fold is solid, up to the fold on both sides.
    near(V::new(0., -0.05, 0.05), -0.05 * 2.0_f32.sqrt());
    near(
        V::new(0., -thickness - 0.05, thickness + 0.05),
        0.05 * 2.0_f32.sqrt(),
    );

    // A small flap folded nearly back under a large sheet. It counts for the
    // angle it has at the fold, not for its area beside the sheet.
    let mut faces = square(V::new(40., 0., 0.), X * 40., Z * 0.5);
    let fold = [V::new(80., 0., 0.5), V::new(80., 0., -0.5)];
    let along = V::new(-0.985, -0.174, 0.);
    faces.push(face(
        [fold[0], fold[1], fold[1] + along * 3.],
        [[0.; 2]; 3],
        3,
    ));
    faces.push(face(
        [fold[0], fold[1] + along * 3., fold[0] + along * 3.],
        [[0.; 2]; 3],
        3,
    ));
    let sheet = Arc::new(SourceMesh::new(faces).unwrap());
    assert!(sheet.is_sheet());
    let solid = sheet.solid_for(0.25).unwrap();
    // The flap is seen from below, so its solid lies above it, and it reaches
    // out from under the sheet.
    let front = V::new(0.174, -0.985, 0.);
    let out = (fold[0] + fold[1]) * 0.5 + along * 2.6;
    assert!((solid.signed_distance(out - front * 0.05) + 0.05).abs() < 1e-3);
    assert!((solid.signed_distance(out + front * 0.05) - 0.05).abs() < 1e-3);

    // One triangle on a slope.
    let blade = vec![face(
        [V::zero(), V::new(0., 1., -1.), V::new(1., 0., -1.)],
        [[0., 0.], [1., 0.], [0., 1.]],
        7,
    )];
    let sheet = Arc::new(SourceMesh::new(blade).unwrap());
    assert!(sheet.is_sheet());
    let solid = sheet.solid_for(0.25).unwrap();
    let normal = V::splat(1. / 3.0_f32.sqrt());
    let centre = V::new(1., 1., -2.) / 3.;
    // Behind the drawn side, up to the back: the face's own attributes.
    let s = solid.sample(centre - normal * 0.1);
    assert!((s.distance + 0.1).abs() < 1e-6);
    assert!(v3::length(s.normal - normal) < 1e-6);
    assert!((s.uv[0] - 1. / 3.).abs() < 1e-6 && (s.uv[1] - 1. / 3.).abs() < 1e-6);
    assert_eq!(s.surface, 7);
    assert!((solid.sample(centre + normal * 0.1).distance - 0.1).abs() < 1e-6);
    let s = solid.sample(centre - normal * (thickness + 0.05));
    assert!((s.distance - 0.05).abs() < 1e-6);
    assert!(v3::length(s.normal + normal) < 1e-6);
    assert!((solid.sample(centre - normal * (thickness + 0.1)).distance - 0.1).abs() < 1e-6);
}

#[test]
fn the_closed_parts_of_a_mesh_stay_solid_beside_its_sheets() {
    let mut faces = cube(V::splat(1.));
    faces.extend(ceiling(0.).into_iter().map(|mut f| {
        for vertex in &mut f.vertices {
            *vertex += Y * 3.;
        }
        f
    }));
    let mesh = Arc::new(SourceMesh::new(faces).unwrap());
    assert!(mesh.is_sheet());
    let solid = mesh.solid_for(0.25).unwrap();
    assert_eq!(solid.triangles().len(), 24);
    assert_eq!(solid.signed_distance(V::zero()), -1.);
    assert!((solid.signed_distance(V::new(0., 2.8, 0.)) + 0.1125).abs() < 1e-6);
    assert!((solid.signed_distance(V::new(0., 3.2, 0.)) - 0.2).abs() < 1e-6);
    // A cube that lacks a triangle is a walled cavity, open where the hole is.
    let holed = Arc::new(SourceMesh::new(cube(V::splat(1.))[1..].to_vec()).unwrap());
    assert!(holed.is_sheet());
    let solid = holed.solid_for(0.25).unwrap();
    // Half a face is missing at two corners of the hole, so the wall they
    // still have keeps its thickness and the two others grow into the cavity.
    assert!((solid.signed_distance(V::zero()) - 0.518).abs() < 1e-3);
    assert!((solid.signed_distance(V::new(0.8, 0.5, -0.5)) + 0.1125).abs() < 1e-6);
    // The hole opens the cavity.
    assert!(solid.signed_distance(V::new(0.8, -0.5, 0.5)) > 0.);
}

#[test]
fn a_sheet_folded_onto_its_front_is_refused_and_a_template_reloads() {
    // The two faces share an edge and face away from each other.
    let faces = vec![
        face(
            [V::zero(), V::new(0., 1., -1.), V::new(1., 0., -1.)],
            [[0.; 2]; 3],
            0,
        ),
        face(
            [V::zero(), V::new(1., -1., 0.), V::new(0., 1., -1.)],
            [[0.; 2]; 3],
            0,
        ),
    ];
    let sheet = Arc::new(SourceMesh::new(faces).unwrap());
    assert!(sheet.is_sheet());
    assert_eq!(
        sheet.solid_for(0.25).unwrap_err(),
        "an open part of the mesh folds onto its own front: close its holes"
    );

    let cache = Templates::default();
    let (base, _) = cache.prepare(ceiling(0.), 0.25, 1, false).unwrap();
    // A record carries its pitch: the sheet is thickened again for that one.
    let sheet = Arc::new(SourceMesh::new(ceiling(0.)).unwrap());
    let data = base.prepared_data();
    let loaded = Blueprint::load_prepared(sheet, base.identity(), &data).unwrap();
    assert_eq!(loaded.prepared_data(), data);
    assert!(!loaded.source().is_sheet());
    let (thick, hit) = cache.prepare(ceiling(0.), 0.5, 1, false).unwrap();
    assert!(!hit);
    assert_eq!(thick.source().bounds().0.y, -0.625);
    // A sheet too large for the budget takes a coarser pitch, and is
    // thickened for the pitch it takes.
    let huge: Vec<_> = ceiling(0.)
        .into_iter()
        .map(|mut f| {
            for vertex in &mut f.vertices {
                *vertex *= 40.;
            }
            f
        })
        .collect();
    let base =
        Blueprint::prepare(Arc::new(SourceMesh::new(huge).unwrap()), 0.01, 0, true, 3).unwrap();
    assert!(base.pitch() > 0.01);
    assert!(!base.source().is_sheet());
    let thickness = -base.source().bounds().0.y;
    assert!(
        (thickness / base.pitch() - 1.25).abs() < 1e-6,
        "{thickness}"
    );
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
    // A missing face makes the cube a sheet around its cavity.
    faces.swap_remove(0);
    let sheet = SourceMesh::new(faces.clone()).unwrap();
    assert!(sheet.is_sheet());
    assert_eq!(sheet.triangles().len(), 13);
    // A face of that sheet reversed against its neighbour is turned back.
    faces[0].vertices.swap(0, 1);
    let repaired = SourceMesh::new(faces).unwrap();
    assert!(repaired.is_sheet());
    assert_eq!(repaired.triangles().len(), 13);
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
/// A torus about the Y axis, of Godot's TorusMesh proportions: the ring
/// 0.74 metres from the axis and the tube 0.34 metres in radius.
fn torus(rings: usize, segments: usize) -> Vec<SourceTriangle> {
    let point = |i: usize, j: usize| {
        let u = std::f32::consts::TAU * i as f32 / rings as f32;
        let v = std::f32::consts::TAU * j as f32 / segments as f32;
        V::new(
            (0.74 + 0.34 * v.cos()) * u.cos(),
            0.34 * v.sin(),
            (0.74 + 0.34 * v.cos()) * u.sin(),
        )
    };
    let mut faces = Vec::new();
    for i in 0..rings {
        for j in 0..segments {
            let (a, b, c, d) = (
                point(i, j),
                point(i + 1, j),
                point(i + 1, j + 1),
                point(i, j + 1),
            );
            faces.push(face([a, b, c], [[0.; 2]; 3], 0));
            faces.push(face([a, c, d], [[0.; 2]; 3], 0));
        }
    }
    faces
}

#[test]
#[ignore = "CPU timing of the bake; run with --release -- --ignored --nocapture"]
fn dense_mesh_bake_timing() {
    use std::time::Instant;

    let dense = Vector3i::splat(64);
    let toruses = [
        (24, 12, 0.085f32, Vector3i::new(29, 15, 29)),
        (96, 48, 0.02, Vector3i::new(125, 43, 125)),
    ];
    let mut cases: Vec<(&str, Vec<SourceTriangle>, V, f32, Vector3i)> = vec![
        (
            "cube",
            cube(V::splat(1.)),
            V::splat(-1.125),
            2.25 / 64.,
            dense,
        ),
        (
            "cylinder",
            cylinder(512),
            V::splat(-1.125),
            2.25 / 64.,
            dense,
        ),
    ];
    for (rings, segments, pitch, size) in toruses {
        cases.push((
            "torus",
            torus(rings, segments),
            V::new(
                -size.x as f32 * 0.5 * pitch,
                -size.y as f32 * 0.5 * pitch,
                -size.z as f32 * 0.5 * pitch,
            ),
            pitch,
            size,
        ));
    }
    for (name, faces, origin, pitch, size) in cases {
        let start = Instant::now();
        let mesh = SourceMesh::new(faces).unwrap();
        let build = start.elapsed();
        let mut times = Vec::new();
        let mut previous = None;
        for _ in 0..5 {
            let start = Instant::now();
            let tile = mesh.sample_grid(origin, pitch, size).unwrap();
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
        eprintln!(
            "{name}: {} triangles, index {build:?}, {} samples, bakes {times:?}, solid {solid}, sum {checksum}",
            mesh.triangles().len(),
            field.len()
        );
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

#[test]
fn a_sheet_with_a_sharp_crease_still_finds_a_pitch_that_fits() {
    // A long narrow notch, open towards +X, seen from the inside: two strips
    // that meet at X = 0 and drift 20 degrees apart. The vertex of that
    // crease moves four thicknesses behind it, past the end of the sheet.
    let length = 80.;
    let up = V::new(0.985, 0.174, 0.) * length;
    let down = V::new(0.985, -0.174, 0.) * length;
    let [p0, p1] = [V::new(0., 0., -0.5), V::new(0., 0., 0.5)];
    let uv = [
        [[0., 0.], [1., 0.], [1., 1.]],
        [[0., 0.], [1., 1.], [0., 1.]],
    ];
    let mut faces = Vec::new();
    for [a, b, c, d] in [[p0, p1, p1 + up, p0 + up], [p1, p0, p0 + down, p1 + down]] {
        faces.push(face([a, b, c], uv[0], 3));
        faces.push(face([a, c, d], uv[1], 3));
    }
    let sheet = Arc::new(SourceMesh::new(faces).unwrap());
    assert!(sheet.is_sheet());
    // Seen from inside the notch, each strip has its solid on the far side.
    let solid = sheet.solid_for(0.25).unwrap();
    assert!(solid.signed_distance(V::new(1., 0.3, 0.)) < 0.);
    assert!(solid.signed_distance(V::new(1., -0.3, 0.)) < 0.);
    assert!(solid.signed_distance(V::new(1., 0., 0.)) > 0.);
    // Too long for one axis at the requested pitch.
    let base = Blueprint::prepare(sheet, 0.01, 0, true, 3).unwrap();
    assert!(base.pitch() > 0.01);
    assert!(base.size().x <= 512);
    let (lo, hi) = base.source().bounds();
    assert!(lo.x < -4. * base.pitch(), "{lo:?}");
    assert!(hi.x > 78., "{hi:?}");
}

fn moved(mut faces: Vec<SourceTriangle>, offset: V) -> Vec<SourceTriangle> {
    for face in &mut faces {
        for vertex in &mut face.vertices {
            *vertex += offset;
        }
    }
    faces
}

#[test]
fn a_feature_thinner_than_the_pitch_leaves_samples_in_the_cells_it_passes_through() {
    // A closed plate a tenth of a metre thick, with no row of samples in it.
    let plate = Arc::new(SourceMesh::new(cube(V::new(1., 0.05, 1.))).unwrap());
    assert!(!plate.is_sheet());
    assert_eq!(plate.signed_distance(V::new(0., 0.1, 0.)), 0.1_f32 - 0.05);
    let pitch = 0.25;
    let grid = plate
        .sample_grid(V::new(-0.3, -0.15, -0.3), pitch, Vector3i::new(3, 5, 3))
        .unwrap();
    // The rows at -0.15 and at 0.1 lie in the cells of the plate's faces and
    // become material. The rows further away stay air.
    let column = [-102, -51, 307, 563, 819];
    assert_eq!(grid, column.repeat(9));
    // A plate a whole pitch thick holds a row wherever the grid falls, and
    // the air around it stays air.
    let thick = Arc::new(SourceMesh::new(cube(V::new(1., 0.125, 1.))).unwrap());
    let grid = thick
        .sample_grid(V::new(-0.3, -0.3, -0.3), pitch, Vector3i::new(1, 5, 1))
        .unwrap();
    assert_eq!(grid, [179, -77, 77, 333, 589]);

    // A fin on a block keeps a row of its own above the block.
    let mut faces = cube(V::splat(1.));
    faces.extend(moved(cube(V::new(1., 0.025, 1.)), Y * 1.5));
    let finned = Arc::new(SourceMesh::new(faces).unwrap());
    assert!(!finned.is_sheet());
    let grid = finned
        .sample_grid(V::new(-0.3, 0.05, -0.3), pitch, Vector3i::new(3, 8, 3))
        .unwrap();
    let middle = &grid[32..40];
    let signs: Vec<i32> = middle.iter().map(|d| (*d < 0) as i32).collect();
    assert_eq!(signs, [1, 1, 1, 1, 0, 0, 1, 0], "{middle:?}");
    assert_eq!(middle[4], 51);
    assert_eq!(middle[5], 179);
    assert_eq!(middle[6], -26);
    assert_eq!(middle[7], 282);
    // The faces of the block answer for a cell at a time on every thread.
    let (origin, pitch, size) = (V::new(-0.21, 1.2, -0.13), 0.06237, Vector3i::new(7, 9, 5));
    let whole = finned.sample_grid(origin, pitch, size).unwrap();
    let mut slices = Vec::new();
    for z in 0..size.z {
        slices.extend(
            finned
                .sample_grid(
                    origin + Z * (z as f32 * pitch),
                    pitch,
                    Vector3i::new(size.x, size.y, 1),
                )
                .unwrap(),
        );
    }
    assert_eq!(whole, slices);
    assert!(slices.iter().any(|d| *d < 0) && slices.iter().any(|d| *d > 0));

    // A solid smaller than a cell, with the middle of its bounds on its
    // surface: it used to bake to nothing.
    let mut speck = cube(V::splat(0.01));
    speck.extend(moved(cube(V::splat(0.01)), X * 0.02));
    let (base, _) = Templates::default().prepare(speck, 0.25, 1, false).unwrap();
    assert!(base.instance(Mode::Smooth).solid_count() > 0);
}
