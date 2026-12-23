#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::{cube, X, Y, Z};
use std::collections::BTreeMap;
use std::sync::Arc;
use voxel_core::destruction::{
    archive::fingerprint,
    mesh::Slot,
    source::{SourceMesh, SourceTriangle},
    support::SupportConfig,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::{vector3::math as v, Vector3f as V};

fn prepare(faces: Vec<SourceTriangle>, pitch: f32, mode: Mode) -> Volume {
    let identity = fingerprint(&faces);
    let source = Arc::new(SourceMesh::new(faces).unwrap());
    Arc::new(Blueprint::prepare(source, pitch, 1, false, identity).unwrap()).instance(mode)
}

fn assert_original(volume: &mut Volume) {
    volume.invalidate_all();
    let mut seen = [false; 6];
    for tile in volume.rebuild().unwrap() {
        for (slot, vertices) in tile.surfaces {
            let Slot::Original(id) = slot else {
                panic!("unexpected {slot:?} on intact {:?}", volume.mode())
            };
            seen[id as usize] = true;
            let source_normal = [X, -X, Y, -Y, Z, -Z][id as usize];
            for tri in vertices.chunks_exact(3) {
                let outward = v::normalized(v::cross(
                    tri[2].position - tri[0].position,
                    tri[1].position - tri[0].position,
                ));
                assert!(
                    v::dot(outward, source_normal) > 0.0,
                    "projected through a different side"
                );
            }
        }
    }
    assert!(seen.into_iter().all(|side| side));
}

#[test]
fn original_finish_reaches_edges_after_restore_and_whole_piece_detachment() {
    for mode in [Mode::Smooth, Mode::Cubes] {
        for extent in [V::new(2., 1.5, 0.25), V::new(2.005, 1.505, 0.255)] {
            let mut field = prepare(cube(extent), 0.125, mode);
            assert_original(&mut field);
            field
                .edit(V::zero(), Brush::Sphere(0.8), Operation::Cut)
                .unwrap();
            assert!(field
                .rebuild()
                .unwrap()
                .iter()
                .any(|tile| tile.surfaces.contains_key(&Slot::Interior)));
            field
                .edit(V::zero(), Brush::Sphere(8.), Operation::Restore)
                .unwrap();
            assert_original(&mut field);
            let mut pieces = field
                .detach(
                    &[],
                    SupportConfig {
                        faces: 0,
                        ..Default::default()
                    },
                )
                .unwrap();
            assert_eq!(pieces.len(), 1);
            assert_original(&mut pieces[0]);
        }
    }
}

#[test]
fn solid_endpoints_own_the_finish_of_small_builds() {
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut blank = prepare(cube(V::new(2., 1.5, 1.)), 0.125, mode);
        blank
            .edit(V::zero(), Brush::Sphere(8.), Operation::Cut)
            .unwrap();
        assert_eq!(blank.solid_count(), 0);
        for radius in [0.125, 0.15, 0.275, 0.31, 0.5, 0.625] {
            let mut field = blank.clone();
            field
                .edit(V::splat(0.012), Brush::Sphere(radius), Operation::Build(5))
                .unwrap();
            assert!(field.solid_count() > 0);
            let mut count = 0;
            for tile in field.rebuild().unwrap() {
                for (slot, vertices) in tile.surfaces {
                    assert_eq!(slot, Slot::Built(5), "radius {radius}, {mode:?}");
                    count += vertices.len();
                }
            }
            assert!(count > 0);
        }
    }
}

#[test]
fn continuous_colors_match_across_diagonals_and_bevels() {
    let mut faces = cube(V::new(2., 1.5, 0.25));
    for triangle in &mut faces {
        triangle.surface = 0;
        triangle.colors = triangle
            .vertices
            .map(|p| [p.x / 4. + 0.5, p.y / 3. + 0.5, 0., 1.]);
    }
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut volume = prepare(faces.clone(), 0.25, mode);
        volume.invalidate_all();
        let mut colors = BTreeMap::new();
        for tile in volume.rebuild().unwrap() {
            for vertex in tile.surfaces.get(&Slot::Original(0)).into_iter().flatten() {
                let p = vertex.position;
                let key = [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
                if let Some(previous) = colors.insert(key, vertex.color) {
                    for (a, b) in previous.into_iter().zip(vertex.color) {
                        assert!((a - b).abs() < 1e-5, "color jump {a} to {b} at {p:?}");
                    }
                }
            }
        }
        assert!(colors.len() > 80);
    }
}

#[test]
fn secondary_chart_survives_bakes_and_does_not_alias_the_source_cache() {
    use voxel_core::destruction::service::Templates;
    let cache = Templates::default();
    let mut faces = cube(V::splat(1.));
    let prepare = |faces| cache.prepare(faces, 0.125, 1, false).unwrap();
    let (old, _) = prepare(faces.clone());
    for face in &mut faces {
        if face.surface % 2 == 0 {
            face.uv2 = Some(face.uv.map(|[u, v]| [u * 0.5 + 0.1, v * 0.25 + 0.2]));
        }
    }
    let (base, hit) = prepare(faces.clone());
    assert!(!hit);
    assert_eq!(base.prepared_data(), old.prepared_data());
    assert!(prepare(faces.clone()).1);
    for mode in [Mode::Smooth, Mode::Cubes] {
        let volume = base.instance(mode);
        let mut volume = volume.fork_delta(&old.instance(mode).delta()).unwrap();
        volume
            .edit(V::zero(), Brush::Sphere(0.5), Operation::Cut)
            .unwrap();
        let mut total = 0;
        for tile in volume.rebuild().unwrap() {
            for (slot, vertices) in &tile.surfaces {
                if matches!(slot, Slot::Original(id) if id % 2 == 0) {
                    let chart = &tile.secondary_uv[slot];
                    assert_eq!(vertices.len(), chart.len());
                    total += chart.len();
                    for (v, second) in vertices.iter().zip(chart) {
                        assert!((second[0] - (v.uv[0] * 0.5 + 0.1)).abs() < 1e-5);
                        assert!((second[1] - (v.uv[1] * 0.25 + 0.2)).abs() < 1e-5);
                    }
                } else {
                    assert!(!tile.secondary_uv.contains_key(slot));
                }
            }
        }
        assert!(total > 0);
    }
    faces[0].uv2 = Some([[f32::NAN; 2]; 3]);
    assert!(SourceMesh::new(faces.clone()).is_err());
    faces[0].uv2 = None;
    assert!(SourceMesh::new(faces).is_err());
}

#[test]
fn authored_color_breaks_remain_split_on_one_surface() {
    let mut faces = cube(V::splat(1.));
    for triangle in &mut faces {
        triangle.surface = 0;
    }
    let white = [1.; 4];
    let black = [0., 0., 0., 1.];
    faces[0].colors = [white; 3];
    faces[1].colors = [black; 3];
    let source = SourceMesh::new(faces).unwrap();
    let points = [
        V::new(1., -0.5, 0.75),
        V::new(1., -0.5, 0.5),
        V::new(1., 0.5, 0.),
    ];
    assert!(source.project_face(points).iter().all(|p| p.color == white));
}

#[test]
fn material_boundaries_remain_watertight_across_tiles_and_crops() {
    fn check(field: &mut Volume) -> BTreeMap<([u32; 3], [u32; 3]), i32> {
        field.invalidate_all();
        let key = |p: V| [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits());
        let mut edges = BTreeMap::new();
        let mut slots = std::collections::BTreeSet::new();
        for tile in field.rebuild().unwrap() {
            for (slot, vertices) in &tile.surfaces {
                slots.insert(*slot);
                for tri in vertices.chunks_exact(3) {
                    let p = [tri[0].position, tri[1].position, tri[2].position];
                    assert!(v::length_squared(v::cross(p[1] - p[0], p[2] - p[0])) > 0.0);
                    for i in 0..3 {
                        *edges.entry((key(p[i]), key(p[(i + 1) % 3]))).or_default() += 1;
                    }
                }
            }
        }
        assert!(slots.contains(&Slot::Built(4)) && slots.contains(&Slot::Interior));
        for (&(a, b), &count) in &edges {
            assert_eq!(count, 1, "overlap");
            assert_eq!(edges.get(&(b, a)), Some(&1), "open boundary");
        }
        edges
    }
    let mut field = prepare(cube(V::new(1.9, 1.42, 0.26)), 0.113, Mode::Smooth);
    field
        .edit(V::new(-0.15, 0.09, 0.), Brush::Sphere(0.61), Operation::Cut)
        .unwrap();
    field
        .edit(
            V::new(0.37, 0.13, 0.06),
            Brush::Sphere(0.28),
            Operation::Build(4),
        )
        .unwrap();
    let before = check(&mut field);
    let mut fragments = field
        .detach(
            &[],
            SupportConfig {
                faces: 0,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(fragments.len(), 1);
    assert_eq!(check(&mut fragments[0]), before);
}

#[test]
fn shared_corners_keep_each_faces_color_slot_and_both_charts() {
    // All six faces meet another chart at the exact same positions. A
    // position-only cache of final attributes would bleed across these seams.
    let mut faces = cube(V::splat(1.));
    for f in &mut faces {
        let id = f32::from(f.surface);
        f.colors = [[id / 8., 1. - id / 8., 0.25, 0.75]; 3];
        f.uv = f.uv.map(|[u, v]| [u + id * 4., v]);
        f.uv2 = Some(f.uv.map(|[u, v]| [v, u + 8.]));
    }
    for mode in [Mode::Cubes, Mode::Smooth] {
        let mut volume = prepare(faces.clone(), 0.125, mode);
        for operation in [Operation::Cut, Operation::Restore] {
            volume
                .edit(V::new(0.8, 0.8, 0.8), Brush::Sphere(0.5), operation)
                .unwrap();
            volume.invalidate_all();
            let mut shared = false;
            for tile in volume.rebuild().unwrap() {
                let mut slots = BTreeMap::new();
                for (slot, vertices) in &tile.surfaces {
                    let Slot::Original(id) = *slot else { continue };
                    let chart = &tile.secondary_uv[slot];
                    assert_eq!(vertices.len(), chart.len());
                    let channel = f32::from(id) / 8.;
                    for (vertex, second) in vertices.iter().zip(chart) {
                        let p = vertex.position;
                        let key = [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
                        shared |= slots.insert(key, id).is_some_and(|previous| previous != id);
                        for (a, b) in
                            vertex
                                .color
                                .into_iter()
                                .zip([channel, 1. - channel, 0.25, 0.75])
                        {
                            assert!((a - b).abs() < 1e-6);
                        }
                        let [u, v] = vertex.uv;
                        assert!((u - f32::from(id) * 4. - 0.5).abs() < 1.);
                        assert!((second[0] - v).abs() < 1e-6 && (second[1] - u - 8.).abs() < 1e-5);
                    }
                }
            }
            assert!(shared, "fixture did not exercise a shared seam in {mode:?}");
        }
    }
}
