use std::sync::Arc;
use voxel_core::destruction::{
    purr::{share, Strategy, MAX_FIELDS},
    source::SourceMesh,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
    FieldStorage,
};
use voxel_core::math::Vector3f as V;

#[path = "destruction/fixture.rs"]
mod fixture;

fn block() -> Volume {
    let source = SourceMesh::new(fixture::cube(V::splat(1.))).unwrap();
    Arc::new(Blueprint::prepare(Arc::new(source), 0.125, 0, false, 49).unwrap())
        .instance(Mode::Cubes)
}

#[test]
fn material_replay_restore_and_branch_isolation() {
    let source = block();
    let mut cohort = vec![source.clone(); 36];
    let mut ids = Vec::new();
    for mode in [
        Strategy::Direct,
        Strategy::Standard,
        Strategy::Murmur,
        #[cfg(feature = "purr-lab")]
        Strategy::Xxh3,
        Strategy::Scalar,
        Strategy::Purr,
        Strategy::Adaptive,
    ] {
        let mut fields = cohort.clone();
        let mut profile = Vec::new();
        for step in 0..4 {
            for (i, v) in fields.iter_mut().enumerate() {
                let p = V::new(0.0625, 0.0625, 0.0625);
                let op = match step {
                    0 => Operation::Cut,
                    1 => Operation::Build(if i % 2 == 0 { 2 } else { 5 }),
                    2 => {
                        if i == 0 {
                            Operation::Cut
                        } else {
                            continue;
                        }
                    }
                    _ => Operation::Restore,
                };
                v.edit(p, Brush::Sphere(if step == 3 { 2. } else { 0.12 }), op)
                    .unwrap();
            }
            let before: Vec<_> = fields.iter().map(Volume::delta).collect();
            let stats = share(&mut fields.iter_mut().collect::<Vec<_>>(), mode).unwrap();
            assert_eq!(before, fields.iter().map(Volume::delta).collect::<Vec<_>>());
            assert_eq!(stats.distinct, FieldStorage::measure(&fields).pages);
            if step == 0 {
                assert!(stats.merged > 0);
            }
            if step == 1 {
                assert_ne!(before[0], before[1]);
                assert_eq!(before[0], before[2]);
                let loaded = source.fork_delta(&before[0]).unwrap();
                assert_eq!(loaded.delta(), before[0]);
            }
            if step == 2 {
                assert_ne!(before[0], before[2]);
            }
            if step == 3 {
                assert_eq!(stats.pages, 0);
            }
            profile.push((stats.distinct, before));
        }
        if ids.is_empty() {
            ids = profile;
        } else {
            assert_eq!(profile, ids);
        }
    }
    cohort.resize(MAX_FIELDS + 1, source);
    assert!(share(
        &mut cohort.iter_mut().collect::<Vec<_>>(),
        Strategy::Adaptive
    )
    .is_none());
}

#[test]
fn shared_tables_survive_noop_and_only_changed_stripes_are_read() {
    let mut v = block();
    let p = V::splat(0.0625);
    v.edit(p, Brush::Sphere(0.1), Operation::Cut).unwrap();
    let cold = share(&mut [&mut v], Strategy::Purr).unwrap();
    let mut twin = v.clone();
    let before = FieldStorage::measure([&v, &twin]);
    let warm = share(&mut [&mut v, &mut twin], Strategy::Purr).unwrap();
    assert_eq!(warm.hashed_bytes, 0);
    assert_eq!(
        before.table_bytes,
        FieldStorage::measure([&v, &twin]).table_bytes
    );
    v.edit(p, Brush::Sphere(0.11), Operation::Cut).unwrap();
    let partial = share(&mut [&mut v, &mut twin], Strategy::Purr).unwrap();
    assert!(partial.hashed_bytes > 0 && partial.hashed_bytes < cold.hashed_bytes);
    assert_ne!(v.delta(), twin.delta());
}
