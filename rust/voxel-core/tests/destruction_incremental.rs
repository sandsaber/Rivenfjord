use std::sync::Arc;
use voxel_core::destruction::source::SourceMesh;
use voxel_core::destruction::support::{SupportConfig, NEG_X, NEG_Y, POS_Y};
use voxel_core::destruction::volume::{Blueprint, Brush, Mode, Operation, Volume};
use voxel_core::math::{Box3i, Vector3f as V, Vector3i as I};

#[path = "destruction/fixture.rs"]
mod fixture;

fn block() -> Volume {
    let source = SourceMesh::new(fixture::cube(V::new(1.5, 2., 1.5))).unwrap();
    Arc::new(Blueprint::prepare(Arc::new(source), 0.125, 0, false, 1).unwrap())
        .instance(Mode::Smooth)
}

fn check(full: &mut Volume, local: &mut Volume, anchors: &[Box3i], config: SupportConfig) -> usize {
    full.set_incremental_support(false);
    let a = full.detach(anchors, config).unwrap();
    let b = local.detach(anchors, config).unwrap();
    assert_eq!(a.len(), b.len());
    assert_eq!(full.delta(), local.delta());
    assert_eq!(full.solid_count(), local.solid_count());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.delta(), y.delta());
        assert_eq!(x.solid_count(), y.solid_count());
    }
    a.len()
}

#[test]
fn sever_repair_reload_and_fork_share_no_mutable_paths() {
    let mut full = block();
    let mut local = full.clone();
    local.set_incremental_support(true);
    let config = SupportConfig::default();
    assert_eq!(check(&mut full, &mut local, &[], config), 0);
    assert!(local.support_work().unwrap().cold);
    let mut snapshot = local.clone();
    let intact = snapshot.delta();
    for field in [&mut full, &mut local] {
        field
            .edit(V::zero(), Brush::Box(V::new(2., 0.15, 2.)), Operation::Cut)
            .unwrap();
    }
    assert_eq!(check(&mut full, &mut local, &[], config), 1);
    assert!(local.support_work().unwrap().detached > 0);
    assert_eq!(snapshot.delta(), intact);
    assert!(snapshot.detach(&[], config).unwrap().is_empty());
    assert_eq!(snapshot.support_work().unwrap().affected, 0);
    for field in [&mut full, &mut local] {
        field
            .edit(V::zero(), Brush::Sphere(5.), Operation::Restore)
            .unwrap();
    }
    assert_eq!(check(&mut full, &mut local, &[], config), 0);
    assert_eq!(local.delta(), intact);
    let mut restored = local.fork_delta(&local.delta()).unwrap();
    restored.set_incremental_support(true);
    assert_eq!(check(&mut full, &mut restored, &[], config), 0);
    assert!(restored.support_work().unwrap().cold);
}

#[test]
fn batched_writes_anchor_changes_and_budget_merges_match_reference() {
    let mut full = block();
    let mut local = full.clone();
    local.set_incremental_support(true);
    let mut tree = full.clone();
    tree.set_hierarchical_support(true);
    let mut shared = full.clone();
    shared.set_block_support(true);
    let mut adaptive = full.clone();
    adaptive.set_adaptive_support(true);
    let mut seed = 731_u32;
    let mut next = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        seed
    };
    let anchor = [Box3i::new(I::new(3, 3, 3), I::splat(6))];
    for step in 0..180 {
        for _ in 0..1 + next() % 5 {
            let at = V::new(
                (next() % 33) as f32 - 16.,
                (next() % 39) as f32 - 19.,
                (next() % 31) as f32 - 15.,
            ) * 0.1;
            let radius = (next() % 6 + 1) as f32 * 0.12;
            let op = match next() % 6 {
                0 => Operation::Build(1),
                1 => Operation::Restore,
                _ => Operation::Cut,
            };
            let a = full.edit(at, Brush::Sphere(radius), op).unwrap();
            let b = local.edit(at, Brush::Sphere(radius), op).unwrap();
            assert_eq!(a, b);
            assert_eq!(tree.edit(at, Brush::Sphere(radius), op).unwrap(), a);
            assert_eq!(shared.edit(at, Brush::Sphere(radius), op).unwrap(), a);
            assert_eq!(adaptive.edit(at, Brush::Sphere(radius), op).unwrap(), a);
        }
        let config = SupportConfig {
            faces: [NEG_Y, NEG_X, POS_Y, 0][step / 45],
            max_fragments: step % 5,
            min_samples: 1 + step % 10,
            keep_largest: step % 31 == 0,
            ..Default::default()
        };
        let anchors: &[Box3i] = if step % 13 < 5 { &anchor } else { &[] };
        check(&mut full.clone(), &mut tree, anchors, config);
        check(&mut full.clone(), &mut shared, anchors, config);
        check(&mut full.clone(), &mut adaptive, anchors, config);
        check(&mut full, &mut local, anchors, config);
    }
}

#[test]
fn reverted_edits_and_rejected_anchors_cannot_poison_the_cache() {
    let mut v = block();
    v.set_incremental_support(true);
    let config = SupportConfig::default();
    v.detach(&[], config).unwrap();
    for op in [Operation::Cut, Operation::Restore] {
        v.edit(V::zero(), Brush::Sphere(0.5), op).unwrap();
    }
    assert!(v.detach(&[], config).unwrap().is_empty());
    assert_eq!(v.support_work().unwrap().neighbour_checks, 0);
    assert!(v
        .detach(&[Box3i::new(I::zero(), I::zero())], config)
        .is_err());
    assert!(v.detach(&[], config).unwrap().is_empty());
    assert!(v.support_work().unwrap().cold);
    v.set_incremental_support(false);
    assert!(v.support_work().is_none());
}

// Independent bitset oracle. Only face neighbours (one changed coordinate)
// connect. Compare every destination after each of 256 initial edit masks.
fn supported(mask: u8) -> u8 {
    let mut reached = mask & 0x81;
    loop {
        let next = reached
            | (mask
                & (((reached & 0x55) << 1)
                    | ((reached & 0xaa) >> 1)
                    | ((reached & 0x33) << 2)
                    | ((reached & 0xcc) >> 2)
                    | reached.rotate_left(4)));
        if next == reached {
            return next;
        }
        reached = next;
    }
}

#[test]
fn all_two_cube_masks_with_opposite_corner_anchors() {
    check_masks(Volume::set_incremental_support);
}

#[test]
fn block_graph_matches_every_two_cube_transition() {
    check_masks(Volume::set_block_support);
}

#[test]
fn hierarchical_forks_preserve_all_two_cube_transitions() {
    check_masks(Volume::set_hierarchical_support);
}

fn check_masks(enable: fn(&mut Volume, bool)) {
    let source = SourceMesh::new(fixture::cube(V::splat(0.25))).unwrap();
    let mut empty = Arc::new(Blueprint::prepare(Arc::new(source), 0.25, 1, false, 7).unwrap())
        .instance(Mode::Cubes);
    empty
        .edit(V::zero(), Brush::Sphere(2.), Operation::Cut)
        .unwrap();
    assert_eq!(empty.solid_count(), 0);
    let lo = I::new(3, 3, 3);
    let cell = |i: u8| lo + I::new((i & 1) as i32, ((i >> 1) & 1) as i32, (i >> 2) as i32);
    let anchors = [0u8, 7].map(|i| Box3i::new(cell(i), I::splat(1)));
    let config = SupportConfig {
        faces: 0,
        ..Default::default()
    };
    enable(&mut empty, true);
    let change = |v: &mut Volume, mask: u8| {
        for i in 0..8 {
            let at = cell(i);
            let add = mask & (1 << i) != 0;
            if add != (v.signed_sample(at).unwrap() < 0) {
                let p = v.origin() + V::new(at.x as f32, at.y as f32, at.z as f32) * 0.25;
                v.edit(
                    p,
                    Brush::Sphere(0.02),
                    if add {
                        Operation::Build(1)
                    } else {
                        Operation::Cut
                    },
                )
                .unwrap();
            }
        }
    };
    for from in 0..=u8::MAX {
        let mut start = empty.clone();
        change(&mut start, from);
        start.detach(&anchors, config).unwrap();
        assert_eq!(start.solid_count(), supported(from).count_ones() as usize);
        for to in 0..=u8::MAX {
            let mut v = start.clone();
            change(&mut v, to);
            let released = v.detach(&anchors, config).unwrap();
            let retained = (0..8).fold(0u8, |mask, i| {
                mask | (u8::from(v.signed_sample(cell(i)).unwrap() < 0) << i)
            });
            assert_eq!(retained, supported(to), "from {from} to {to}");
            assert_eq!(
                v.solid_count() + released.iter().map(Volume::solid_count).sum::<usize>(),
                to.count_ones() as usize
            );
        }
    }
}

#[test]
fn journal_overflow_rebuilds_instead_of_dropping_an_edit() {
    let mut v = block();
    v.set_incremental_support(true);
    let c = SupportConfig::default();
    v.detach(&[], c).unwrap();
    for _ in 0..3 {
        v.edit(V::zero(), Brush::Sphere(5.), Operation::Cut)
            .unwrap();
        v.edit(V::zero(), Brush::Sphere(5.), Operation::Restore)
            .unwrap();
    }
    assert!(v.detach(&[], c).unwrap().is_empty());
    assert!(v.support_work().unwrap().cold);
}

// Leave a narrow path around the cut. Many parents disappear even though
// the whole upper block remains connected. This is a bad case for repair.
#[test]
#[ignore = "manual timing, run in release without other CPU workloads"]
fn wide_cut_with_an_alternate_path() {
    use std::time::Instant;
    let mut full = block();
    let mut local = full.clone();
    local.set_incremental_support(true);
    let config = SupportConfig::default();
    assert_eq!(check(&mut full, &mut local, &[], config), 0);
    let mut samples = [Vec::new(), Vec::new()];
    let mut affected = 0;
    for run in 0..32 {
        let mut results = [Vec::new(), Vec::new()];
        for slot in [run % 2, 1 - run % 2] {
            let mut field = if slot == 0 {
                full.clone()
            } else {
                local.clone()
            };
            field
                .edit(
                    V::new(0., -1.5, 0.),
                    Brush::Box(V::new(1.34, 0.13, 2.1)),
                    Operation::Cut,
                )
                .unwrap();
            let start = Instant::now();
            let fragments = field.detach(&[], config).unwrap();
            samples[slot].push(start.elapsed().as_nanos());
            assert!(fragments.is_empty());
            if let Some(stats) = field.support_work() {
                affected = stats.affected;
            }
            results[slot] = field.delta();
        }
        assert_eq!(results[0], results[1]);
    }
    assert!(affected > full.solid_count() / 2);
    let medians = samples.map(|mut times| {
        times.sort_unstable();
        (times[15] + times[16]) / 2
    });
    println!(
        "grid={} solids={} affected={affected} full_ns={} repair_ns={}",
        full.size().volume_u64(),
        full.solid_count(),
        medians[0],
        medians[1]
    );
}

#[test]
fn adaptive_limits_descendants_and_rebuilds_after_cooldown() {
    let mut full = block();
    let mut local = full.clone();
    let c = SupportConfig::default();
    local.set_adaptive_support(true);
    check(&mut full, &mut local, &[], c);
    assert_eq!(local.support_work().unwrap().fallback, Some("dense"));
    // Narrow the block to a central pillar. Its broad horizontal cut costs
    // fewer edits than the limit but invalidates most of the parent paths.
    for field in [&mut full, &mut local] {
        for x in [-1.25, 1.25] {
            field
                .edit(
                    V::new(x, 0., 0.),
                    Brush::Box(V::new(0.65, 3., 2.)),
                    Operation::Cut,
                )
                .unwrap();
        }
    }
    check(&mut full, &mut local, &[], c);
    assert!(local.support_work().unwrap().cold);
    let cached = local.clone();
    for field in [&mut full, &mut local] {
        field
            .edit(V::zero(), Brush::Box(V::new(2., 0.12, 2.)), Operation::Cut)
            .unwrap();
    }
    assert_eq!(check(&mut full, &mut local, &[], c), 1);
    let w = local.support_work().unwrap();
    assert_eq!(w.fallback, Some("budget"));
    assert!(w.neighbour_checks > 0);
    assert_eq!(w.parent_bytes, 0);
    for _ in 0..4 {
        check(&mut full, &mut local, &[], c);
        assert_eq!(local.support_work().unwrap().fallback, Some("cooldown"));
    }
    check(&mut full, &mut local, &[], c);
    assert!(local.support_work().unwrap().cold);
    check(&mut full, &mut local, &[], c);
    assert_eq!(local.support_work().unwrap().affected, 0);
    let mut sibling = cached;
    sibling.detach(&[], c).unwrap();
    assert_eq!(sibling.support_work().unwrap().affected, 0);
    assert!(sibling.solid_count() > local.solid_count());
}

#[test]
fn adaptive_rejects_long_journals_and_keeps_its_policy_after_reset() {
    let mut full = block();
    let mut local = full.clone();
    let c = SupportConfig::default();
    local.set_adaptive_support(true);
    for field in [&mut full, &mut local] {
        field
            .edit(V::zero(), Brush::Sphere(5.), Operation::Cut)
            .unwrap();
    }
    check(&mut full, &mut local, &[], c);
    for field in [&mut full, &mut local] {
        field
            .edit(V::new(0., -1., 0.), Brush::Sphere(0.9), Operation::Restore)
            .unwrap();
    }
    check(&mut full, &mut local, &[], c);
    let w = local.support_work().unwrap();
    assert_eq!(w.fallback, Some("budget"));
    assert_eq!(w.neighbour_checks, 0);
    for field in [&mut full, &mut local] {
        field
            .edit(V::zero(), Brush::Sphere(5.), Operation::Restore)
            .unwrap();
    }
    check(&mut full, &mut local, &[], c);
    assert_eq!(local.support_work().unwrap().fallback, Some("dense"));
    local.set_incremental_support(true);
    check(&mut full, &mut local, &[], c);
    assert!(local.support_work().unwrap().cold);
    local.set_adaptive_support(false);
    assert!(local.support_work().is_none());
}

#[test]
fn dense_threshold_has_hysteresis() {
    let mut full = block();
    let mut local = full.clone();
    let c = SupportConfig::default();
    local.set_adaptive_support(true);
    check(&mut full, &mut local, &[], c);
    for v in [&mut full, &mut local] {
        v.edit(
            V::new(1.0, 0., 0.),
            Brush::Box(V::new(0.9, 3., 2.)),
            Operation::Cut,
        )
        .unwrap();
    }
    check(&mut full, &mut local, &[], c);
    let len = local.size().volume_u64() as usize;
    assert!((len / 4..len / 3).contains(&local.solid_count()));
    assert_eq!(local.support_work().unwrap().fallback, Some("dense"));
    let mut fresh = full.clone();
    fresh.set_adaptive_support(true);
    check(&mut full, &mut fresh, &[], c);
    assert!(fresh.support_work().unwrap().cold);
}

fn check_boxes(v: &Volume) {
    let cells = v.shared_blocks().unwrap();
    let mut reference = v.clone();
    reference.set_block_support(false);
    assert_eq!(
        cells.iter().map(|b| b.size.volume_u64()).sum::<u64>(),
        v.solid_count() as u64
    );
    for budget in [1, 32, 256] {
        let a = reference.mass_boxes(budget);
        let b = v.mass_boxes(budget);
        assert_eq!(a.boxes, b.boxes);
        assert_eq!(a.center, b.center);
        assert_eq!(a.inertia, b.inertia);
    }
}

#[test]
fn block_colliders_preserve_an_open_door_and_transfer_to_crops() {
    let mut v = block();
    v.set_block_support(true);
    let config = SupportConfig::default();
    v.edit(
        V::new(0., -1., 0.),
        Brush::Box(V::new(0.65, 1.3, 2.)),
        Operation::Cut,
    )
    .unwrap();
    assert!(v.detach(&[], config).unwrap().is_empty());
    check_boxes(&v);
    assert!(v
        .mass_boxes(256)
        .boxes
        .iter()
        .all(|(lo, hi)| { hi.x <= -0.5 || lo.x >= 0.5 || lo.y >= 0.1 }));
    let door = v.clone();
    v.edit(
        V::new(0., -0.8, 0.),
        Brush::Box(V::new(2., 0.17, 2.)),
        Operation::Cut,
    )
    .unwrap();
    assert!(v.shared_blocks().is_none());
    let mut parts = v.detach(&[], config).unwrap();
    assert_eq!(parts.len(), 1);
    check_boxes(&door);
    check_boxes(&v);
    let mut arch = parts.remove(0);
    check_boxes(&arch);
    arch.edit(
        V::new(0., 1., 0.),
        Brush::Box(V::new(0.2, 2., 2.)),
        Operation::Cut,
    )
    .unwrap();
    assert!(arch.shared_blocks().is_none());
    let children = arch.detach(&[], config).unwrap();
    assert_eq!(children.len(), 1);
    check_boxes(&arch);
    check_boxes(&children[0]);
    let restored = door.fork_delta(&door.delta()).unwrap();
    assert!(restored.shared_blocks().is_none());
}

#[test]
fn too_many_blocks_fall_back_without_joining_across_air() {
    let mut field = block();
    for axis in 0..3 {
        for j in -8..8 {
            let mut at = V::zero();
            at[axis] = j as f32 * 0.25 + 0.0625;
            let mut extent = V::splat(3.);
            extent[axis] = 0.05;
            field.edit(at, Brush::Box(extent), Operation::Cut).unwrap();
        }
    }
    assert!(field.solid_count() > 1024);
    let mut shared = field.clone();
    shared.set_block_support(true);
    let config = SupportConfig {
        faces: 0,
        max_fragments: 4,
        ..Default::default()
    };
    assert_eq!(check(&mut field, &mut shared, &[], config), 4);
    assert!(shared.shared_blocks().is_none());
}

#[test]
fn internal_cut_changes_remote_support_without_changing_seams() {
    let source = SourceMesh::new(fixture::cube(V::new(3., 0.5, 0.5))).unwrap();
    let mut bridge = Arc::new(Blueprint::prepare(Arc::new(source), 0.125, 0, false, 42).unwrap())
        .instance(Mode::Cubes);
    bridge
        .edit(V::zero(), Brush::Sphere(5.), Operation::Cut)
        .unwrap();
    let change = |v: &mut Volume, x, y, op| {
        let p = v.origin() + V::new(x as f32 + 3., y as f32 + 3., 4.) * 0.125;
        v.edit(p, Brush::Sphere(0.04), op).unwrap();
    };
    for x in 0..48 {
        change(&mut bridge, x, 0, Operation::Build(1));
    }
    for x in 2..=8 {
        change(&mut bridge, x, 4, Operation::Build(1));
    }
    for y in 1..4 {
        for x in [2, 8] {
            change(&mut bridge, x, y, Operation::Build(1));
        }
    }
    let anchors = [Box3i::new(I::new(3, 3, 4), I::splat(1))];
    let cfg = SupportConfig {
        faces: 0,
        ..Default::default()
    };
    let mut cached = bridge.clone();
    cached.set_hierarchical_support(true);
    assert_eq!(check(&mut bridge, &mut cached, &anchors, cfg), 0);
    let pristine = cached.delta();
    for (x, n) in [(5, 60), (11, 24)] {
        let (mut reference, mut local) = (bridge.clone(), cached.clone());
        for v in [&mut reference, &mut local] {
            change(v, x, 0, Operation::Cut);
        }
        assert_eq!(
            check(&mut reference, &mut local, &anchors, cfg),
            usize::from(x == 11)
        );
        assert_eq!(local.solid_count(), n);
        let work = local.support_work().unwrap();
        assert!(!work.cold && work.fallback.is_none());
        assert_eq!(work.affected, 16 * 14 * 14);
        assert_eq!(check(&mut reference, &mut local, &anchors, cfg), 0);
        let mut reloaded = cached.fork_delta(&local.delta()).unwrap();
        reloaded.set_hierarchical_support(true);
        assert_eq!(check(&mut reference, &mut reloaded, &anchors, cfg), 0);
        assert_eq!(check(&mut reference, &mut local, &[], cfg), 1);
        assert_eq!(local.solid_count(), 0);
        assert_eq!(cached.delta(), pristine);
    }
}

#[test]
fn repeated_sparse_queries_index_only_until_an_explicit_override() {
    let c = SupportConfig::default();
    let mut full = block();
    for x in [-1.25, 1.25] {
        full.edit(
            V::new(x, 0., 0.),
            Brush::Box(V::new(0.82, 3., 2.)),
            Operation::Cut,
        )
        .unwrap();
    }
    let mut auto = full.clone();
    check(&mut full, &mut auto, &[], c);
    assert!(auto.support_work().is_none());
    check(&mut full, &mut auto, &[], c);
    assert!(auto.support_work().unwrap().cold);
    check(&mut full, &mut auto, &[], c);
    assert_eq!(auto.support_work().unwrap().affected, 0);
    for v in [&mut auto, &mut full] {
        v.edit(V::zero(), Brush::Box(V::new(2., 0.12, 2.)), Operation::Cut)
            .unwrap();
    }
    assert_eq!(check(&mut full, &mut auto, &[], c), 1);
    auto.set_adaptive_support(false);
    for _ in 0..3 {
        check(&mut full, &mut auto, &[], c);
        assert!(auto.support_work().is_none());
    }
    let mut dense = block();
    dense.detach(&[], c).unwrap();
    assert!(dense.support_work().is_none());
    for _ in 0..2 {
        dense.detach(&[], c).unwrap();
        let stats = dense.support_work().unwrap();
        assert_eq!(stats.fallback, Some("dense"));
        assert_eq!(stats.parent_bytes, 0);
    }
}
