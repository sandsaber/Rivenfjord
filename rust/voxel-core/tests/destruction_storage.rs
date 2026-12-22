//! Dense controls exercise the same bake, edits, archive and tile pipeline.
#[path = "destruction/fixture.rs"]
mod fixture;

use std::sync::Arc;
use voxel_core::destruction::{
    service::Templates,
    source::SourceMesh,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
    FieldStorage,
};
use voxel_core::math::Vector3f as V;

fn compare(a: &mut Volume, b: &mut Volume) {
    assert_eq!(a.solid_count(), b.solid_count());
    assert_eq!(a.delta(), b.delta());
    a.invalidate_all();
    b.invalidate_all();
    let left = a.rebuild().unwrap();
    let right = b.rebuild().unwrap();
    assert_eq!(left.len(), right.len());
    for (x, y) in left.iter().zip(right) {
        assert_eq!(x.coordinate, y.coordinate);
        assert_eq!(x.surfaces.len(), y.surfaces.len());
        for (slot, vertices) in &x.surfaces {
            let other = &y.surfaces[slot];
            assert_eq!(vertices.len(), other.len());
            for (p, q) in vertices.iter().zip(other) {
                assert_eq!(p.position, q.position);
                assert_eq!(p.normal, q.normal);
                assert_eq!(p.uv, q.uv);
                assert_eq!(p.tangent, q.tangent);
                assert_eq!(p.color, q.color);
            }
        }
        assert_eq!(x.secondary_uv, y.secondary_uv);
    }
}

#[test]
fn edit_keeps_other_instances_and_pre_edit_snapshots_bit_exact() {
    let cache = Templates::default();
    let mesh = || fixture::cube(V::new(3., 4., 3.));
    let (a, hit) = cache
        .prepare_with_storage(mesh(), 0.25, 2, true, false)
        .unwrap();
    assert!(!hit);
    let (b, hit) = cache.prepare(mesh(), 0.25, 2, true).unwrap();
    assert!(!hit);
    let (c, hit) = cache.prepare(mesh(), 0.25, 2, true).unwrap();
    assert!(hit && Arc::ptr_eq(&b, &c));
    let data = a.prepared_data();
    assert_eq!(data, b.prepared_data());
    let restored = Arc::new(
        Blueprint::load_prepared(
            Arc::new(SourceMesh::new(mesh()).unwrap()),
            a.identity(),
            &data,
        )
        .unwrap(),
    );
    assert_eq!(restored.prepared_data(), data);
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut dense = a.instance(mode);
        let mut shared = b.instance(mode);
        let sibling = c.instance(mode);
        let before = FieldStorage::measure([&shared, &sibling]);
        assert_eq!(before.templates, 1);
        assert_eq!(before.dense_bytes + before.edit_bytes, 0);
        assert!(before.block_bytes + before.index_bytes < before.logical_bytes);
        let intact = sibling.delta();
        let point = V::new(2.8, 0., 0.);
        for v in [&mut dense, &mut shared] {
            assert!(v.edit(point, Brush::Sphere(1.2), Operation::Cut).unwrap() > 0);
        }
        compare(&mut dense, &mut shared);
        let mut old = shared.clone();
        let snapshot = old.delta();
        let one = FieldStorage::measure([&shared, &old]);
        assert!(one.pages > 1);
        assert_eq!(one.edit_bytes, FieldStorage::measure([&shared]).edit_bytes);
        for v in [&mut dense, &mut shared] {
            assert!(
                v.edit(point, Brush::Sphere(0.8), Operation::Build(2))
                    .unwrap()
                    > 0
            );
        }
        let both = FieldStorage::measure([&shared, &old]);
        assert!(both.edit_bytes > one.edit_bytes);
        assert_eq!(both.table_bytes, 2 * one.table_bytes);
        assert_eq!(sibling.delta(), intact);
        assert_eq!(old.delta(), snapshot);
        compare(&mut dense, &mut shared);
        let mut reload = restored.instance(mode).fork_delta(&snapshot).unwrap();
        compare(&mut old, &mut reload);
        assert_eq!(sibling.delta(), intact);
    }
}
