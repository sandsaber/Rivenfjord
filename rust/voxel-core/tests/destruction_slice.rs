#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::{X, Y, Z};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use voxel_core::destruction::{
    mesh::Slot,
    source::SourceMesh,
    volume::{Blueprint, Mode, Volume},
};
use voxel_core::math::{vector3::math, Vector3f as V};

fn slab(mode: Mode) -> Volume {
    let source = Arc::new(SourceMesh::new(fixture::cube(V::new(2., 2., 0.625))).unwrap());
    Arc::new(Blueprint::prepare(source, 0.125, 2, false, 31).unwrap()).instance(mode)
}

fn profile() -> Vec<V> {
    [
        (-1.5, -1.),
        (1.5, -1.),
        (1.5, 1.),
        (0., 1.),
        (0., 0.),
        (-1.5, 0.),
    ]
    .map(|(x, y)| X * x + Y * y)
    .to_vec()
}

fn keys(v: &Volume) -> HashSet<[i32; 3]> {
    let mut keys = HashSet::new();
    for p in
        voxel_core::math::Box3i::new(voxel_core::math::Vector3i::zero(), v.size()).iter_cells_zxy()
    {
        if v.signed_sample(p).unwrap() < 0 {
            let p = v.origin() + V::new(p.x as f32, p.y as f32, p.z as f32) * 0.125;
            keys.insert([p.x, p.y, p.z].map(|q| (q * 16.).round() as i32));
        }
    }
    keys
}

#[test]
fn concave_contour_is_winding_independent_and_voronoi_cells_stay_connected() {
    let old = slab(Mode::Smooth);
    let mut a = old.clone();
    let mut b = old.clone();
    let mut c = old.clone();
    let mut contour = profile();
    let pieces = a
        .slice_profile(&contour, 1., 7, 10, Some(73), None)
        .unwrap();
    contour.reverse();
    let other = b
        .slice_profile(&contour, 1., 7, 10, Some(73), None)
        .unwrap();
    let control = c.slice_profile(&contour, 1., 7, 10, None, None).unwrap();
    assert_eq!(a.delta(), b.delta());
    assert_eq!(a.delta(), c.delta());
    assert_eq!(pieces.len(), 7);
    assert_eq!(
        pieces.iter().map(Volume::delta).collect::<Vec<_>>(),
        other.iter().map(Volume::delta).collect::<Vec<_>>()
    );
    assert_ne!(pieces[0].delta(), control[0].delta());
    let mut union = keys(&a);
    for piece in pieces {
        let mut cells = keys(&piece);
        assert!(cells.len() >= 10);
        let mut queue = vec![*cells.iter().next().unwrap()];
        while let Some(p) = queue.pop() {
            if !cells.remove(&p) {
                continue;
            }
            assert!(union.insert(p));
            for axis in 0..3 {
                for step in [-2, 2] {
                    let mut q = p;
                    q[axis] += step;
                    queue.push(q);
                }
            }
        }
        assert!(cells.is_empty());
    }
    assert_eq!(union, keys(&old));
    let remaining = keys(&a);
    for [x, y, z] in keys(&old) {
        let inside = x.abs() < 24 && y.abs() < 16 && (x > 0 || y < 0);
        assert_eq!(!remaining.contains(&[x, y, z]), inside);
    }
}

#[test]
fn finite_depth_and_oblique_plane_preserve_material_outside_the_sweep() {
    let mut v = slab(Mode::Cubes);
    let old = keys(&v);
    let points = [-X - Y, X - Y, X + Y, -X + Y].map(|p| p + Z * (p.x * 0.25));
    let parts = v.slice_profile(&points, 0.2, 3, 1, Some(0), None).unwrap();
    let remaining = keys(&v);
    let mut count = 0;
    for &[x, y, z] in old.difference(&remaining) {
        assert!((z as f32 - x as f32 * 0.25).abs() / 16. <= 0.2 * 1.0625_f32.sqrt());
        assert!(y.abs() < 16);
        count += 1;
    }
    assert!(count > 100);
    assert_eq!(count, parts.iter().map(Volume::solid_count).sum::<usize>());
}

#[test]
fn invalid_budget_or_contour_and_miss_are_atomic() {
    let mut v = slab(Mode::Smooth);
    let before = v.delta();
    for bad in [
        vec![],
        vec![X, Y, Z, X],
        vec![X, Y, Z, V::zero()],
        vec![X, X * 2., X * 3.],
        vec![X; 65],
        vec![X, Y, Z * f32::NAN],
    ] {
        assert!(v.slice_profile(&bad, 1., 3, 1, Some(1), None).is_err());
    }
    for depth in [0., -1., f32::INFINITY, f32::NAN] {
        assert!(v
            .slice_profile(&profile(), depth, 2, 1, None, None)
            .is_err());
    }
    assert!(v.slice_profile(&profile(), 1., 17, 1, None, None).is_err());
    let away: Vec<_> = profile().iter().map(|p| *p + Z * 10.).collect();
    assert!(v
        .slice_profile(&away, 1., 3, 1, Some(1), None)
        .unwrap()
        .is_empty());
    assert_eq!(v.delta(), before);
}

#[test]
fn disconnected_cut_requires_enough_sites_and_leaves_no_partial_edit() {
    let mut v = slab(Mode::Smooth);
    let vertical = [
        V::new(-0.2, -3., 0.),
        V::new(0.2, -3., 0.),
        V::new(0.2, 3., 0.),
        V::new(-0.2, 3., 0.),
    ];
    v.slice_profile(&vertical, 1., 1, 1, None, None).unwrap();
    let before = v.delta();
    let horizontal = vertical.map(|p| V::new(p.y, p.x, 0.));
    assert!(v
        .slice_profile(&horizontal, 1., 1, 1, Some(7), None)
        .is_err());
    assert_eq!(v.delta(), before);
    assert_eq!(
        v.slice_profile(&horizontal, 1., 2, 1, Some(7), None)
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn simplification_preserves_seams_area_and_all_authored_data() {
    for mode in [Mode::Cubes, Mode::Smooth] {
        let mut raw = slab(mode);
        raw.invalidate_all();
        let mut compact = raw.clone();
        compact.set_simplify_cuts(true);
        let mut a = raw.slice_profile(&profile(), 1., 1, 1, None, None).unwrap();
        let mut b = compact
            .slice_profile(&profile(), 1., 1, 1, None, None)
            .unwrap();
        a.push(raw);
        b.push(compact);
        let mut saved = 0;
        for (mut va, mut vb) in a.into_iter().zip(b) {
            assert_eq!(va.delta(), vb.delta());
            let left = va.rebuild().unwrap();
            let right = vb.rebuild().unwrap();
            assert_eq!(left.len(), right.len());
            for (a, b) in left.iter().zip(right.iter()) {
                assert_eq!(a.coordinate, b.coordinate);
                assert_eq!(a.secondary_uv, b.secondary_uv);
                assert_eq!(
                    a.surfaces.keys().collect::<Vec<_>>(),
                    b.surfaces.keys().collect::<Vec<_>>()
                );
                for (slot, old) in &a.surfaces {
                    let new = &b.surfaces[slot];
                    if *slot != Slot::Interior {
                        assert_eq!(old.len(), new.len());
                        for (a, b) in old.iter().zip(new) {
                            assert_eq!(
                                (a.position, a.normal, a.uv, a.tangent, a.color),
                                (b.position, b.normal, b.uv, b.tangent, b.color)
                            );
                        }
                        continue;
                    }
                    saved += old.len() - new.len();
                    let measure = |vertices: &[voxel_core::destruction::mesh::Vertex]| {
                        let mut edges = BTreeMap::new();
                        let mut area = 0.;
                        let key = |v: V| [v.x, v.y, v.z].map(f32::to_bits);
                        for tri in vertices.chunks_exact(3) {
                            area += math::length(math::cross(
                                tri[1].position - tri[0].position,
                                tri[2].position - tri[0].position,
                            )) as f64;
                            for i in 0..3 {
                                let (p, q) = (key(tri[i].position), key(tri[(i + 1) % 3].position));
                                let (edge, n) = if p < q { ((p, q), 1) } else { ((q, p), -1) };
                                *edges.entry(edge).or_insert(0) += n;
                            }
                        }
                        edges.retain(|_, n| *n != 0);
                        (edges, area)
                    };
                    let (ea, aa) = measure(old);
                    let (eb, ab) = measure(new);
                    assert_eq!(ea, eb);
                    assert!((aa - ab).abs() < 1e-5);
                }
            }
        }
        if mode == Mode::Cubes {
            assert!(saved > 0);
        }
    }
}

#[test]
fn cut_contacts_fail_closed_and_preserve_inertia_and_separation() {
    let mut wall = slab(Mode::Cubes);
    let mut parts = wall
        .slice_profile(&profile(), 1., 7, 10, Some(73), None)
        .unwrap();
    assert!(wall.cut_boxes(1, 0.).is_none());
    assert!(wall.cut_boxes(513, 0.).is_none());
    assert!(wall.cut_boxes(512, 0.125).is_none());
    assert!(wall.cut_boxes(512, f32::NAN).is_none());
    parts.push(wall);
    let mut prior = Vec::<(V, V)>::new();
    for piece in parts {
        let exact = piece.cut_boxes(512, 0.).unwrap();
        let skin = piece.cut_boxes(512, 0.015).unwrap();
        let control = piece.mass_boxes(1);
        assert_eq!(skin.center, control.center);
        assert_eq!(skin.inertia, control.inertia);
        let mut count = 0;
        for (&(a, b), &(lo, hi)) in exact.boxes.iter().zip(&skin.boxes) {
            assert!((0..3).all(|k| a[k] <= lo[k] && lo[k] < hi[k] && hi[k] <= b[k]));
            let span = (b - a) * 8.;
            count += (span.x * span.y * span.z) as usize;
            for &(x, y) in &prior {
                assert!((0..3).any(|k| y[k] <= a[k] || b[k] <= x[k]));
            }
            prior.push((a, b));
        }
        assert_eq!(count, piece.solid_count());
    }
}

#[test]
fn delayed_tiles_match_inline_and_skip_unchanged_patches() {
    use voxel_core::destruction::publication::{CutBatch, PublishedTile};
    let mut wall = slab(Mode::Cubes);
    wall.slice_profile(&profile(), 1., 7, 10, Some(73), None)
        .unwrap();
    let mut inline = wall.clone();
    inline.set_simplify_cuts(true);
    wall.invalidate_all();
    let mut batch = CutBatch::default();
    let mut before = BTreeMap::new();
    for tile in wall.rebuild().unwrap() {
        before.insert(
            [tile.coordinate.x, tile.coordinate.y, tile.coordinate.z],
            tile.surfaces.values().map(Vec::len).sum::<usize>(),
        );
        batch.retain(PublishedTile::from(tile));
    }
    assert!(batch.bytes() > 0);
    let mut reduced = batch.reduce().into_iter();
    let mut saved = 0;
    for tile in inline.rebuild().unwrap() {
        let vertices = tile.surfaces.values().map(Vec::len).sum::<usize>();
        let old = before[&[tile.coordinate.x, tile.coordinate.y, tile.coordinate.z]];
        if old != vertices {
            let other = reduced.next().unwrap();
            assert_eq!(tile.coordinate, other.coordinate);
            assert_eq!(tile.surfaces.len(), other.surfaces.len());
            for (slot, vertices) in &tile.surfaces {
                let actual = &other.surfaces[slot];
                assert_eq!(vertices.len(), actual.len());
                for (a, b) in vertices.iter().zip(actual) {
                    assert_eq!(
                        (a.position, a.normal, a.uv, a.color, a.tangent),
                        (b.position, b.normal, b.uv, b.color, b.tangent)
                    );
                }
            }
            assert_eq!(tile.secondary_uv, other.secondary_uv);
            saved += old - vertices;
        }
    }
    assert!(saved > 0 && reduced.next().is_none());
}

#[test]
fn adaptive_replacements_require_absolute_and_relative_savings() {
    use voxel_core::destruction::publication::{CutBatch, PublishedTile};
    let mut wall = slab(Mode::Cubes);
    wall.slice_profile(&profile(), 1., 7, 10, Some(73), None)
        .unwrap();
    let mut batch = CutBatch::default();
    let mut smooth = CutBatch::default();
    let mut expected = Vec::new();
    let mut skipped = 0;
    for tile in wall.rebuild().unwrap() {
        let n = tile.surfaces.values().map(Vec::len).sum::<usize>() / 3;
        let copy = || voxel_core::destruction::mesh::Tile {
            coordinate: tile.coordinate,
            surfaces: tile.surfaces.clone(),
            secondary_uv: tile.secondary_uv.clone(),
        };
        let mut baseline = CutBatch::default();
        baseline.retain(PublishedTile::from(copy()));
        if let Some(reduced) = baseline.reduce().pop() {
            let saved = n - reduced.surfaces.values().map(Vec::len).sum::<usize>() / 3;
            if saved >= 48 && saved * 100 >= 8 * n {
                expected.push(tile.coordinate);
            } else {
                skipped += 1;
            }
        }
        smooth.retain_adaptive(PublishedTile::from(copy()), Mode::Smooth);
        batch.retain_adaptive(PublishedTile::from(tile), Mode::Cubes);
    }
    assert_eq!(smooth.bytes(), 0);
    assert!(!expected.is_empty() && skipped > 0);
    assert_eq!(
        batch
            .reduce()
            .into_iter()
            .map(|t| t.coordinate)
            .collect::<Vec<_>>(),
        expected
    );
}
