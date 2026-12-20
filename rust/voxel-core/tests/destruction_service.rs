#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::{cube, face, X, Y, Z};
use std::sync::{Arc, Barrier};
use voxel_core::destruction::service::{BakeSource, Templates, Workers};
use voxel_core::math::Vector3f as V;

#[test]
fn contact_input_and_mesh_requests_share_exact_bakes() {
    let mut solid = cube(V::splat(1.));
    solid.push(face([X, X, Z], [[0.; 2]; 3], 12));
    let sheet = vec![face([V::zero(), X, Y], [[0.; 2]; 3], 1)];
    for mut mesh in [solid, sheet] {
        let cache = Templates::default();
        let input = BakeSource::new(mesh.clone()).unwrap();
        assert_eq!(input.input_bytes(), std::mem::size_of_val(mesh.as_slice()));
        // A contact sheet can be thicker than the requested field.
        let _solid = input.solid_for(0.25).unwrap();
        let (first, hit) = cache
            .prepare_source(input.clone(), 0.125, 1, false)
            .unwrap();
        assert!(!hit);
        let (same, hit) = cache.prepare(mesh.clone(), 0.125, 1, false).unwrap();
        assert!(hit && Arc::ptr_eq(&first, &same));
        cache.clear();
        let (ordinary, hit) = cache.prepare(mesh.clone(), 0.125, 1, false).unwrap();
        assert!(!hit);
        assert_eq!(first.prepared_data(), ordinary.prepared_data());
        assert!(
            cache
                .prepare_source(input.clone(), 0.125, 1, false)
                .unwrap()
                .1
        );
        assert!(!cache.prepare_source(input, 0.25, 1, false).unwrap().1);
        for triangle in &mut mesh {
            triangle.uv2 = Some([[0.5; 2]; 3]);
        }
        let changed = BakeSource::new(mesh).unwrap();
        assert!(!cache.prepare_source(changed, 0.125, 1, false).unwrap().1);
    }
}

#[test]
fn simultaneous_cold_requests_share_one_blueprint() {
    let cache = Arc::new(Templates::default());
    let pool = Workers::new(4).unwrap();
    let start = Arc::new(Barrier::new(4));
    let tickets: Vec<_> = (0..4)
        .map(|_| {
            let cache = cache.clone();
            let start = start.clone();
            pool.submit(move || {
                let mesh = cube(V::splat(1.));
                start.wait();
                cache.prepare(mesh, 1. / 24., 1, false)
            })
            .unwrap()
        })
        .collect();
    let results: Vec<_> = tickets
        .into_iter()
        .map(|t| t.recv().unwrap().unwrap())
        .collect();
    let first = &results[0].0;
    assert_eq!(first.sample_count(), 56usize.pow(3));
    assert_eq!(results.iter().filter(|(_, hit)| !*hit).count(), 1);
    assert!(results.iter().all(|(base, _)| Arc::ptr_eq(first, base)));
}

#[test]
fn rejected_inputs_and_clear_leave_the_cache_reusable() {
    let cache = Templates::default();
    let mesh = cube(V::splat(1.));
    // Three faces that take one edge the same way are no mesh to make solid.
    let torn = [Y, Z, Y + Z].map(|far| face([V::zero(), X, far], [[0.; 2]; 3], 12));
    for _ in 0..2 {
        assert!(cache.prepare(torn.to_vec(), 0.25, 1, false).is_err());
        assert!(cache.prepare(mesh.clone(), f32::NAN, 1, false).is_err());
    }
    let prepare = || cache.prepare(mesh.clone(), 0.25, 1, false).unwrap();
    let (a, hit) = prepare();
    assert!(!hit);
    assert!(prepare().1);
    cache.clear();
    let (b, hit) = prepare();
    assert!(!hit);
    assert!(!Arc::ptr_eq(&a, &b));
    assert_eq!(a.prepared_data(), b.prepared_data());
}

#[test]
fn cache_evicts_the_least_recently_used_template_at_capacity() {
    let cache = Templates::default();
    let prepare = |id| {
        let mut mesh = cube(V::splat(1.));
        mesh[0].surface = id;
        cache.prepare(mesh, 0.5, 0, false).unwrap()
    };
    for id in 0..256 {
        assert!(!prepare(id).1);
    }
    assert!(prepare(0).1);
    assert!(!prepare(256).1);
    assert!(prepare(0).1);
    assert!(!prepare(1).1);
}
