#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::cube;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxel_core::destruction::{
    archive::fingerprint,
    mesh::{Slot, Tile},
    service::{Templates, Workers},
    source::SourceMesh,
    support::SupportConfig,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::{vector3::math as v, Vector3f as V};

fn base() -> Arc<Blueprint> {
    let triangles = cube(V::new(2., 1.5, 0.5));
    let identity = fingerprint(&triangles);
    let mesh = Arc::new(SourceMesh::new(triangles).unwrap());
    Arc::new(Blueprint::prepare(mesh, 0.125, 3, false, identity).unwrap())
}

fn tiles(v: &mut Volume) -> BTreeMap<[i32; 3], Tile> {
    v.rebuild()
        .unwrap()
        .into_iter()
        .map(|t| ([t.coordinate.x, t.coordinate.y, t.coordinate.z], t))
        .collect()
}

#[test]
fn shared_template_and_worker_shutdown_are_isolated() {
    let cache = Arc::new(Templates::default());
    let pool = Workers::new(3).unwrap();
    let mut tickets = Vec::new();
    for _ in 0..6 {
        let cache = cache.clone();
        tickets.push(
            pool.submit(move || cache.prepare(cube(V::splat(1.)), 0.1, 1, false).unwrap())
                .unwrap(),
        );
    }
    drop(pool);
    let results: Vec<_> = tickets.into_iter().map(|t| t.recv().unwrap()).collect();
    assert_eq!(results.iter().filter(|(_, hit)| !*hit).count(), 1);
    let (a, _) = &results[0];
    assert!(results.iter().all(|(b, _)| Arc::ptr_eq(a, b)));
    let mut edited = a.instance(Mode::Smooth);
    let intact = edited.clone();
    edited
        .edit(V::zero(), Brush::Sphere(0.7), Operation::Cut)
        .unwrap();
    assert!(edited.solid_count() < intact.solid_count());
    assert_eq!(intact.delta(), a.instance(Mode::Smooth).delta());
}

#[test]
fn local_remesh_equals_full_mesh_and_preserves_surfaces() {
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut v = base().instance(mode);
        v.invalidate_all();
        let mut active = tiles(&mut v);
        let original_slots: BTreeSet<_> = active
            .values()
            .flat_map(|t| t.surfaces.keys().copied())
            .collect();
        for id in 0..6 {
            assert!(original_slots.contains(&Slot::Original(id)));
        }
        let total = active.len();
        let center = V::new(-1., 0.4, 0.);
        let shape = Brush::Capsule {
            end: V::new(-1., 0.4, -1.),
            radius: 0.41,
        };
        v.edit(center, shape, Operation::Cut).unwrap();
        assert!(v.dirty_count() > 0 && v.dirty_count() < total);
        active.extend(tiles(&mut v));
        assert!(active
            .values()
            .any(|t| t.surfaces.contains_key(&Slot::Interior)));
        v.invalidate_all();
        let rebuilt = tiles(&mut v);
        for (k, tile) in &active {
            let other = &rebuilt[k];
            assert_eq!(tile.surfaces.len(), other.surfaces.len());
            for (mat, vertices) in &tile.surfaces {
                let b = &other.surfaces[mat];
                assert_eq!(vertices.len(), b.len());
                for (a, b) in vertices.iter().zip(b) {
                    assert_eq!(a.position, b.position);
                    assert_eq!(a.normal, b.normal);
                    assert_eq!(a.uv, b.uv);
                    assert_eq!(a.color, b.color);
                    assert!((v::length(a.normal) - 1.).abs() < 1e-4);
                    assert!(a.tangent.iter().all(|f| f.is_finite()));
                }
            }
        }
        let count = v.solid_count();
        v.edit(center, Brush::Box(V::splat(0.35)), Operation::Build(4))
            .unwrap();
        assert!(v.solid_count() > count);
        assert!(v
            .rebuild()
            .unwrap()
            .iter()
            .any(|t| t.surfaces.contains_key(&Slot::Built(4))));
        v.edit(V::zero(), Brush::Sphere(10.), Operation::Restore)
            .unwrap();
        assert_eq!(v.delta(), base().instance(mode).delta());
    }
}

#[test]
fn fragments_survive_roundtrip_and_can_split_again() {
    let base = base();
    let mut v = base.instance(Mode::Smooth);
    let p = base.prepared_data();
    let reloaded = Arc::new(
        Blueprint::load_prepared(
            Arc::new(SourceMesh::new(cube(V::new(2., 1.5, 0.5))).unwrap()),
            base.identity(),
            &p,
        )
        .unwrap(),
    );
    let fresh = reloaded.instance(Mode::Smooth);
    v.edit(V::zero(), Brush::Box(V::new(3., 0.20, 1.)), Operation::Cut)
        .unwrap();
    let before = v.solid_count();
    let mut children = v.detach(&[], SupportConfig::default()).unwrap();
    assert_eq!(children.len(), 1);
    let mut child = children.pop().unwrap();
    assert_eq!(v.solid_count() + child.solid_count(), before);
    for part in [&v, &child] {
        let delta = part.delta();
        let copy = fresh.fork_delta(&delta).unwrap();
        assert_eq!(part.is_fragment(), copy.is_fragment());
        assert_eq!(part.solid_count(), copy.solid_count());
        assert_eq!(copy.delta(), delta);
    }
    child
        .edit(
            V::new(0., 1., 0.),
            Brush::Box(V::new(0.25, 2., 1.)),
            Operation::Cut,
        )
        .unwrap();
    assert_eq!(
        child.detach(&[], SupportConfig::default()).unwrap().len(),
        1
    );
}

#[test]
fn rejection_is_atomic_and_stamps_are_local() {
    let a = base();
    let mut v = a.instance(Mode::Smooth);
    let before = v.delta();
    assert!(v
        .edit(V::zero(), Brush::Sphere(f32::NAN), Operation::Cut)
        .is_err());
    assert!(v
        .edit(V::zero(), Brush::Sphere(0.25), Operation::Build(8))
        .is_err());
    assert_eq!(before, v.delta());
    let shape = SourceMesh::new(cube(V::new(0.5, 0.25, 1.))).unwrap();
    assert!(
        v.edit(V::zero(), Brush::Stamp(&shape), Operation::Cut)
            .unwrap()
            > 0
    );
    let delta = v.delta();
    for i in [0, 1, 6, 12, 16, delta.len() - 1] {
        let mut broken = delta.clone();
        broken[i] ^= 0x40;
        assert!(v.fork_delta(&broken).is_err());
        assert!(v.fork_delta(&delta[..i]).is_err());
    }
    assert!(v.fork_delta(&delta).is_ok());
    assert_eq!(delta, v.delta());
    let wrong = Templates::default()
        .prepare(cube(V::splat(0.5)), 0.125, 3, false)
        .unwrap()
        .0;
    assert!(wrong.instance(Mode::Cubes).fork_delta(&delta).is_err());
}

#[test]
fn exactly_zero_samples_open_a_real_gap_in_both_meshers() {
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut v = base().instance(mode);
        v.edit(
            V::zero(),
            Brush::Box(V::new(4.0, 0.0625, 2.0)),
            Operation::Cut,
        )
        .unwrap();
        v.invalidate_all();
        let mut top = false;
        let mut bottom = false;
        for tile in v.rebuild().unwrap() {
            for vertices in tile.surfaces.values() {
                for tri in vertices.chunks_exact(3) {
                    assert!(
                        !tri.iter().any(|a| a.position.y < 0.)
                            || !tri.iter().any(|a| a.position.y > 0.),
                        "face bridges the cut"
                    );
                    if tri.iter().all(|a| a.position.y.abs() < 0.2) {
                        top |= tri[0].normal.y < -0.5;
                        bottom |= tri[0].normal.y > 0.5;
                    }
                }
            }
        }
        assert!(top && bottom);
        assert_eq!(v.detach(&[], SupportConfig::default()).unwrap().len(), 1);
    }
}

#[test]
fn whole_free_object_retains_surface_normals_and_appearance() {
    let mut v = base().instance(Mode::Smooth);
    v.edit(V::new(0.5, 0., 0.4), Brush::Sphere(0.56), Operation::Cut)
        .unwrap();
    let samples = |v: &mut Volume| {
        v.invalidate_all();
        let mut output = BTreeMap::new();
        for tile in v.rebuild().unwrap() {
            for vertices in tile.surfaces.values() {
                for vertex in vertices {
                    let p = vertex.position;
                    let key = [p.x, p.y, p.z].map(|c| (c * 10_000.0).round() as i32);
                    output.insert(key, vertex.normal);
                }
            }
        }
        output
    };
    let before = samples(&mut v);
    let mut whole = v
        .detach(
            &[],
            SupportConfig {
                faces: 0,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(whole.len(), 1);
    assert_eq!(v.solid_count(), 0);
    let after = samples(&mut whole[0]);
    assert_eq!(before.len(), after.len());
    for (p, n) in before {
        assert!(v::distance(n, after[&p]) < 0.0001);
    }
}

#[test]
fn queue_budget_and_bad_template_are_rejected() {
    let workers = Workers::new(1).unwrap();
    assert!(workers.submit_sized(usize::MAX, || {}).is_err());
    let original = base();
    let mut data = original.prepared_data();
    data[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Blueprint::load_prepared(
        Arc::new(SourceMesh::new(cube(V::new(2., 1.5, 0.5))).unwrap()),
        original.identity(),
        &data
    )
    .is_err());
}

#[test]
fn material_contact_checks_a_local_patch_on_the_bearing_surface() {
    let mut v = base().instance(Mode::Smooth);
    let lo = V::new(-1.5, 1.3, -0.25);
    let hi = V::new(-1., 1.7, 0.25);
    assert!(!v.contact_lost(lo, hi));
    v.edit(V::new(-1.25, 1.5, 0.), Brush::Sphere(0.65), Operation::Cut)
        .unwrap();
    assert!(v.contact_lost(lo, hi));
    assert!(!v.contact_lost(-hi, -lo));
    assert!(!v.contact_lost(V::splat(2.), V::splat(30.)));
    v.edit(
        V::new(-1.25, 1.5, 0.),
        Brush::Sphere(0.8),
        Operation::Restore,
    )
    .unwrap();
    assert!(!v.contact_lost(lo, hi));
}

#[test]
fn checked_device_distances_keep_cpu_occupancy_and_reject_a_bad_field() {
    use voxel_core::destruction::volume::BakePlan;
    let triangles = cube(V::splat(1.));
    let identity = fingerprint(&triangles);
    let mesh = Arc::new(SourceMesh::new(triangles).unwrap());
    let plan = || BakePlan::prepare(mesh.clone(), 0.125, 0, false, identity).unwrap();
    let p = plan();
    assert!(p.fits_device());
    let cpu = p.finish(None).unwrap();
    let data: Vec<_> = mesh
        .sample_grid(cpu.origin(), cpu.pitch(), cpu.size())
        .unwrap()
        .into_iter()
        .map(|n| f32::from(n) / 256.0)
        .collect();
    let gpu = plan().finish(Some(&data)).unwrap();
    assert_eq!(gpu.prepared_data(), cpu.prepared_data());
    assert!(plan().finish(Some(&data[1..])).is_err());
    let mut invalid = data.clone();
    invalid[1] = f32::NAN;
    assert!(plan().finish(Some(&invalid)).is_err());
    invalid[1] = -data[1];
    assert!(plan().finish(Some(&invalid)).is_err());
    invalid[1] = data[1];
    invalid[257] += 1.0;
    assert!(plan().finish(Some(&invalid)).is_err());
}
