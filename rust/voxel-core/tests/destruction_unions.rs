//! A model assembled from several closed shells that touch or overlap is the
//! union of their solids. The sign follows the nonzero winding rule, and an
//! interior sample measures its depth to the boundary of the union, never to
//! a face that another shell covers. The reference is one closed shell that
//! encloses the same solid.
use std::sync::Arc;
use voxel_core::destruction::source::{SourceMesh, SourceTriangle};
use voxel_core::destruction::volume::{BakePlan, Brush, Mode, Operation};
use voxel_core::math::{vector3::math as v3, Vector3f as V, Vector3i};

#[path = "destruction/fixture.rs"]
mod fixture;
use fixture::{cube, face, X, Y, Z};

fn moved(mut faces: Vec<SourceTriangle>, offset: V) -> Vec<SourceTriangle> {
    for f in &mut faces {
        for v in &mut f.vertices {
            *v += offset;
        }
    }
    faces
}

fn inverted(mut faces: Vec<SourceTriangle>) -> Vec<SourceTriangle> {
    for f in &mut faces {
        f.vertices.swap(1, 2);
    }
    faces
}

/// A unit box centred at `c`.
fn unit(c: V) -> Vec<SourceTriangle> {
    moved(cube(V::splat(0.5)), c)
}

/// Three unit cubes along X with two more above the right end. Neighbours
/// share whole faces, exactly as in a model built from abutting blocks.
fn l_shape() -> Vec<SourceTriangle> {
    let mut faces = unit(V::new(0.5, 0.5, 0.5));
    faces.extend(unit(V::new(1.5, 0.5, 0.5)));
    faces.extend(unit(V::new(2.5, 0.5, 0.5)));
    faces.extend(unit(V::new(2.5, 1.5, 0.5)));
    faces.extend(unit(V::new(2.5, 2.5, 0.5)));
    faces
}

/// Two triangles of a rectangle centred at `c`, `right` and `down` being its
/// unit axes and half-extents. `down × right` is the outward normal.
fn quad(out: &mut Vec<SourceTriangle>, c: V, right: V, down: V, surface: u16) {
    let [r, d] = [right, down].map(|axis| axis * 0.5);
    let corner = |[u, v]: [f32; 2]| c + r * (2. * u - 1.) + d * (2. * v - 1.);
    for uv in [
        [[0., 0.], [1., 0.], [1., 1.]],
        [[0., 0.], [1., 1.], [0., 1.]],
    ] {
        out.push(face(uv.map(corner), uv, surface));
    }
}

/// The same L as one closed shell.
fn l_single() -> Vec<SourceTriangle> {
    let mut out = Vec::new();
    // bottom, top of the long arm, top of the upright
    quad(&mut out, V::new(1., 0., 0.5), Z * 1., X * 2., 0);
    quad(&mut out, V::new(2.5, 0., 0.5), Z * 1., X * 1., 0);
    quad(&mut out, V::new(1., 1., 0.5), X * 2., Z * 1., 1);
    quad(&mut out, V::new(2.5, 3., 0.5), X * 1., Z * 1., 2);
    // outer left, inner corner, outer right
    quad(&mut out, V::new(0., 0.5, 0.5), Y * 1., Z * 1., 3);
    quad(&mut out, V::new(2., 2., 0.5), Y * 2., Z * 1., 4);
    quad(&mut out, V::new(3., 0.5, 0.5), Z * 1., Y * 1., 5);
    quad(&mut out, V::new(3., 2., 0.5), Z * 1., Y * 2., 5);
    // Front and back, each as the three rectangles of the L. Every edge of
    // a side face is one edge here, so no corner of one face lands inside
    // the edge of another.
    for (z, front) in [(0., true), (1., false)] {
        for (c, extent) in [
            (V::new(1., 0.5, z), V::new(2., 1., 0.)),
            (V::new(2.5, 0.5, z), V::new(1., 1., 0.)),
            (V::new(2.5, 2., z), V::new(1., 2., 0.)),
        ] {
            let (right, down) = if front {
                (X * extent.x, Y * extent.y)
            } else {
                (Y * extent.y, X * extent.x)
            };
            quad(&mut out, c, right, down, 6);
        }
    }
    out
}

fn inside_l(p: V) -> bool {
    (p.x > 0. && p.x < 3. && p.y > 0. && p.y < 1. && p.z > 0. && p.z < 1.)
        || (p.x > 2. && p.x < 3. && p.y > 0. && p.y < 3. && p.z > 0. && p.z < 1.)
}

fn box_distance(p: V, half: V) -> f32 {
    let d = v3::abs(p) - half;
    v3::length(v3::max(d, V::zero())) + d.x.max(d.y).max(d.z).min(0.)
}

/// Whole-object grids that cover every covered face, at a binary and at a
/// pitch that is not representable in binary.
fn grids(mesh: &SourceMesh) -> Vec<Vec<i16>> {
    [
        (V::splat(-1.125), 0.25, Vector3i::splat(21)),
        (
            V::new(-1.21, -1.07, -1.13),
            0.06237,
            Vector3i::new(83, 83, 37),
        ),
        (V::new(0.375, 0.375, 0.375), 0.125, Vector3i::new(21, 21, 5)),
    ]
    .into_iter()
    .map(|(origin, pitch, size)| mesh.sample_grid(origin, pitch, size).unwrap())
    .collect()
}

fn sorted_geometry(tiles: &[voxel_core::destruction::mesh::Tile]) -> Vec<(V, V)> {
    let mut out: Vec<_> = tiles
        .iter()
        .flat_map(|t| t.surfaces.values().flatten())
        .map(|v| (v.position, v.normal))
        .collect();
    let key = |v: (V, V)| [v.0.x, v.0.y, v.0.z, v.1.x, v.1.y, v.1.z].map(f32::to_bits);
    out.sort_by_key(|v| key(*v));
    out
}

#[test]
fn abutting_shells_sample_like_the_one_closed_shell_of_the_same_solid() {
    let union = SourceMesh::new(l_shape()).unwrap();
    let single = SourceMesh::new(l_single()).unwrap();
    assert_eq!(union.bounds(), single.bounds());
    assert_eq!(union.bounds(), (V::zero(), V::new(3., 3., 1.)));
    for (a, b) in grids(&union).into_iter().zip(grids(&single)) {
        assert_eq!(a, b);
    }
    let mut points = Vec::new();
    for i in -4..34 {
        for j in -4..34 {
            points.push(V::new(i as f32 * 0.11, j as f32 * 0.11, 0.5));
        }
    }
    // Exactly on a covered face, and a hair beside it.
    points.extend([
        V::new(1., 0.5, 0.5),
        V::new(2., 0.5, 0.5),
        V::new(2.5, 1., 0.5),
        V::new(0.999, 0.5, 0.5),
        V::new(1.001, 0.5, 0.5),
        V::new(2.5, 0.999, 0.5),
        V::new(2.5, 1.001, 0.5),
        V::new(2.05, 0.95, 0.13),
    ]);
    for p in points {
        assert_eq!(union.signed_distance(p), single.signed_distance(p), "{p:?}");
        assert_eq!(union.signed_distance(p) < 0., inside_l(p), "{p:?}");
    }
    assert_eq!(union.signed_distance(V::new(1., 0.5, 0.5)), -0.5);
    assert_eq!(union.signed_distance(V::new(2.5, 1., 0.5)), -0.5);
}

#[test]
fn stacked_shells_match_the_analytic_box_on_a_covered_face() {
    // Two unit cubes stacked along X make the box of half-extent (1, .5, .5).
    let mut faces = unit(V::new(-0.5, 0., 0.));
    faces.extend(unit(V::new(0.5, 0., 0.)));
    let mesh = SourceMesh::new(faces).unwrap();
    let origin = V::splat(-1.25);
    let size = Vector3i::new(11, 11, 11);
    let grid = mesh.sample_grid(origin, 0.25, size).unwrap();
    let mut index = 0;
    for z in 0..size.z {
        for x in 0..size.x {
            for y in 0..size.y {
                let p = origin + V::new(x as f32, y as f32, z as f32) * 0.25;
                let analytic = box_distance(p, V::new(1., 0.5, 0.5));
                assert_eq!(
                    grid[index],
                    (analytic * 256. / 0.25).round() as i16,
                    "{p:?}"
                );
                index += 1;
            }
        }
    }
    // The sample at the origin sits on the covered face, half a metre deep.
    assert_eq!(grid[5 + 11 * (5 + 11 * 5)], -512);
}

#[test]
fn overlapping_shells_take_their_union_and_an_inward_shell_a_cavity() {
    // B covers the upper half of A's +X face.
    let mut faces = cube(V::splat(1.));
    faces.extend(unit(V::new(1., 0.5, 0.5)));
    let inside = |p: V| {
        box_distance(p, V::splat(1.)) < 0.
            || box_distance(p - V::new(1., 0.5, 0.5), V::splat(0.5)) < 0.
    };
    let union = SourceMesh::new(faces.clone()).unwrap();
    // Under B, the covered part of the face of A is half a metre away.
    assert!((union.signed_distance(V::new(0.9, 0.5, 0.5)) + 0.5).abs() < 1e-5);
    assert!((union.signed_distance(V::new(0.9, -0.5, 0.5)) + 0.1).abs() < 1e-5);
    assert!((union.signed_distance(V::new(-0.9, 0.5, 0.5)) + 0.1).abs() < 1e-5);
    // A shell wound inward inside the union is empty space.
    let mut hollow = faces.clone();
    hollow.extend(inverted(unit(V::new(-0.4, -0.4, 0.))));
    let hollow = SourceMesh::new(hollow).unwrap();
    assert!((hollow.signed_distance(V::new(-0.4, -0.4, 0.)) - 0.5).abs() < 1e-5);
    assert!((hollow.signed_distance(V::new(-0.4, -0.4, 0.4)) - 0.1).abs() < 1e-5);
    // Between the cavity and the outer surface the material is still solid.
    assert!((hollow.signed_distance(V::new(-0.4, -0.4, 0.9)) + 0.1).abs() < 1e-5);
    assert_eq!(
        hollow.signed_distance(V::new(0.9, 0.5, 0.5)),
        union.signed_distance(V::new(0.9, 0.5, 0.5))
    );
    for i in -18..36 {
        for j in -18..36 {
            for k in -18..36 {
                let p = V::new(i as f32 * 0.09, j as f32 * 0.09, k as f32 * 0.09);
                let d = union.signed_distance(p);
                assert_eq!(d < 0., inside(p), "union {p:?}: {d}");
                assert_eq!(
                    hollow.signed_distance(p) < 0.,
                    inside(p) && box_distance(p - V::new(-0.4, -0.4, 0.), V::splat(0.5)) >= 0.,
                    "hollow {p:?}"
                );
            }
        }
    }
}

#[test]
fn a_mirrored_or_duplicated_union_is_the_same_solid() {
    let union = SourceMesh::new(l_shape()).unwrap();
    let mirrored = SourceMesh::new(inverted(l_shape())).unwrap();
    let faces = cube(V::splat(1.));
    let single = SourceMesh::new(faces.clone()).unwrap();
    let mut twice = faces.clone();
    twice.extend(faces);
    let twice = SourceMesh::new(twice).unwrap();
    for (a, b) in grids(&union).into_iter().zip(grids(&mirrored)) {
        assert_eq!(a, b);
    }
    assert_eq!(grids(&single), grids(&twice));
    for p in [
        V::new(1.2, 0.5, 0.5),
        V::new(2.5, 2., 0.5),
        V::new(-0.2, 2., 0.5),
        V::new(2.05, 0.95, 0.13),
    ] {
        assert_eq!(mirrored.signed_distance(p), union.signed_distance(p));
        // `inverted` swaps positions only. Compare what follows a real
        // mirrored import: the depth, the facing and the material.
        let (a, b) = (union.sample(p), mirrored.sample(p));
        assert_eq!(v3::abs(a.normal), v3::abs(b.normal));
        assert_eq!(a.surface, b.surface);
        assert_eq!(a.distance, b.distance);
    }
}

#[test]
fn parts_that_never_measure_depth_like_separate_solids() {
    // Eight separate blocks: none can cover a face of another, so each sample
    // takes the depth of the nearest block alone.
    let centres: Vec<V> = (0..8)
        .map(|i| {
            let angle = i as f32 * std::f32::consts::TAU / 8.;
            V::new(angle.cos() * 1.6, 0.5, angle.sin() * 1.6)
        })
        .collect();
    let mut faces = Vec::new();
    for c in &centres {
        faces.extend(unit(*c));
    }
    let mesh = SourceMesh::new(faces).unwrap();
    assert!(!mesh.has_covered_faces());
    let mut checked = 0;
    for i in -24..24 {
        for j in -8..8 {
            for k in -24..24 {
                let p = V::new(i as f32 * 0.17, j as f32 * 0.17, k as f32 * 0.17);
                let expected = centres
                    .iter()
                    .map(|c| box_distance(p - *c, V::splat(0.5)))
                    .fold(f32::INFINITY, f32::min);
                assert!(
                    (mesh.signed_distance(p) - expected).abs() < 1e-5,
                    "{p:?}: {} vs {expected}",
                    mesh.signed_distance(p)
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 48 * 16 * 48);
}

#[test]
fn a_leaking_shell_with_abutting_faces_is_refused_and_a_flipped_one_is_turned() {
    let mut missing = l_shape();
    missing.remove(5);
    // Every cube of the L shares edges with the next, so the leak of one
    // turns the whole shape into a sheet. The faces the cubes abut by face
    // each other, so the sheet cannot be thickened: a bake refuses it.
    let sheet = Arc::new(SourceMesh::new(missing).unwrap());
    assert!(sheet.is_sheet());
    assert_eq!(
        sheet.solid_for(0.125).unwrap_err(),
        "an open part of the mesh folds onto its own front: close its holes"
    );
    // A triangle wound against its neighbours is turned the way they are.
    let mut flipped = l_shape();
    flipped[7].vertices.swap(0, 1);
    let flipped = SourceMesh::new(flipped).unwrap();
    assert!(!flipped.is_sheet());
    let plain = SourceMesh::new(l_shape()).unwrap();
    let size = Vector3i::splat(17);
    let grid = |mesh: &SourceMesh| mesh.sample_grid(V::splat(-0.5), 0.25, size);
    assert_eq!(grid(&flipped).unwrap(), grid(&plain).unwrap());
    // A shell and its exact inward copy enclose no signed volume.
    let mut cancelled = cube(V::splat(1.));
    cancelled.extend(inverted(cube(V::splat(1.))));
    assert!(SourceMesh::new(cancelled).is_err());
    // An open flap beside a closed shape leaves the shape solid.
    let mut with_flap = l_shape();
    with_flap.push(face(
        [V::new(0., 2., 0.), V::new(1., 2., 0.), V::new(0., 3., 0.)],
        [[0.; 2]; 3],
        3,
    ));
    let sheet = Arc::new(SourceMesh::new(with_flap).unwrap());
    assert!(sheet.is_sheet());
    let solid = sheet.solid_for(0.25).unwrap();
    assert_eq!(solid.triangles().len(), 5 * 12 + 8);
    assert_eq!(solid.signed_distance(V::new(0.5, 0.5, 0.5)), -0.5);
    assert_eq!(solid.signed_distance(V::new(2.5, 2.5, 0.5)), -0.5);
    // The flap is 1.25 pitches thick behind its visible side, which faces -Z.
    assert_eq!(solid.signed_distance(V::new(0.2, 2.1, 0.05)), -0.05);
    assert_eq!(solid.signed_distance(V::new(0.2, 2.1, -0.05)), 0.05);
    assert_eq!(solid.signed_distance(V::new(0.2, 2.1, 0.4)), 0.4 - 0.3125);
}

#[test]
fn a_union_cuts_and_meshes_like_the_one_closed_shell() {
    let mesh = |faces| std::sync::Arc::new(SourceMesh::new(faces).unwrap());
    let prepare = |mesh| {
        std::sync::Arc::new(
            BakePlan::prepare(mesh, 0.125, 1, false, 7)
                .unwrap()
                .finish(None)
                .unwrap(),
        )
    };
    // The device baker measures the plain nearest triangle. Stay on the CPU.
    assert!(!BakePlan::prepare(mesh(l_shape()), 0.125, 1, false, 7)
        .unwrap()
        .fits_device());
    assert!(BakePlan::prepare(mesh(l_single()), 0.125, 1, false, 7)
        .unwrap()
        .fits_device());
    let mut union = prepare(mesh(l_shape())).instance(Mode::Smooth);
    let mut single = prepare(mesh(l_single())).instance(Mode::Smooth);
    assert_eq!(union.size(), single.size());
    assert_eq!(union.solid_count(), single.solid_count());
    // One cut straddles the inner corner where two covered faces meet.
    for volume in [&mut union, &mut single] {
        assert!(
            volume
                .edit(V::new(2., 1., 0.5), Brush::Sphere(0.45), Operation::Cut)
                .unwrap()
                > 0
        );
        // Build into the notch right beside that corner.
        assert!(
            volume
                .edit(
                    V::new(1.9, 1.2, 0.5),
                    Brush::Box(V::splat(0.2)),
                    Operation::Build(3)
                )
                .unwrap()
                > 0
        );
        volume.invalidate_all();
    }
    assert_eq!(union.solid_count(), single.solid_count());
    let a = sorted_geometry(&union.rebuild().unwrap());
    let b = sorted_geometry(&single.rebuild().unwrap());
    assert!(a.len() > 300);
    assert_eq!(a.len(), b.len());
    assert!(a
        .iter()
        .zip(&b)
        .all(|(a, b)| v3::length_squared(a.0 - b.0) < 1e-10 && a.1 == b.1));
}
