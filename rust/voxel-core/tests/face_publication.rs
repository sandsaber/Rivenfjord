use voxel_core::edition::grouping::World;

fn apply(
    w: &mut World,
    tick: i64,
    gpu: &mut Vec<f32>,
    adaptive: bool,
) -> (usize, usize, bool, bool) {
    let patch = w.face_update(tick, gpu.len() / 16, adaptive).unwrap();
    let count = patch.records.len();
    let stats = (
        patch.generated,
        patch.relocated,
        patch.rebuilt,
        patch.fallback,
    );
    gpu.resize(count * 16, 0.);
    let mut end = 0;
    for r in patch.ranges {
        assert!(r.start >= end && !r.is_empty() && r.end <= count);
        end = r.end;
        gpu[r.start * 16..r.end * 16].copy_from_slice(patch.records[r].as_flattened());
    }
    assert_eq!(gpu.as_slice(), patch.records.as_flattened());
    assert!(w.matches_faces(gpu));
    assert_eq!(gpu.len(), w.instances().unwrap().len());
    stats
}

#[test]
fn relocations_recolour_growth_and_empty_prefix() {
    for adaptive in [false, true] {
        let mut cells = vec![0; 4096];
        for i in [0, 32, 64] {
            cells[i] = 1;
        }
        let mut w = World::new(16, 5, &cells).unwrap();
        let mut gpu = vec![];
        assert_eq!(apply(&mut w, 0, &mut gpu, adaptive).0, 18);
        let mut bad = gpu.clone();
        bad.copy_within(0..16, 16);
        assert!(!w.matches_faces(&bad));
        bad = gpu.clone();
        bad[14] = 2.;
        assert!(!w.matches_faces(&bad));
        assert!(w.face_update(1, 0, adaptive).is_none());
        for (tick, edits) in [
            vec![32 << 8],
            vec![(64 << 8) | 5],
            vec![(32 << 8) | 2, (96 << 8) | 4],
            vec![],
            vec![0, 32 << 8, 64 << 8, 96 << 8],
            vec![3],
        ]
        .iter()
        .enumerate()
        {
            w.step(tick as i64, edits, 5, tick == 3).unwrap();
            let (generated, moved, rebuilt, _) = apply(&mut w, tick as i64 + 1, &mut gpu, adaptive);
            if tick == 0 {
                assert_eq!(moved, 6);
            }
            if tick == 1 {
                assert_eq!(generated, 6);
            }
            assert_eq!(rebuilt, tick == 3);
            if tick == 4 {
                assert!(gpu.is_empty());
            }
        }
        let patch = w.face_update(6, 0, adaptive).unwrap();
        assert_eq!(patch.ranges.len(), 1);
        assert_eq!(patch.ranges[0], 0..6);
    }
}

#[test]
fn skipped_publication_and_dense_rebuild_cannot_leave_stale_slots() {
    let mut w = World::new(16, 5, &[0; 4096]).unwrap();
    let mut gpu = vec![];
    apply(&mut w, 0, &mut gpu, false);
    w.step(0, &[2], 5, false).unwrap();
    w.step(1, &[3], 5, false).unwrap();
    assert!(apply(&mut w, 2, &mut gpu, true).2);
    let wave: Vec<_> = (0..4096).map(|i| (i << 8) | 4).collect();
    w.step(2, &wave, 5, false).unwrap();
    assert!(apply(&mut w, 3, &mut gpu, true).2);
    w.step(3, &[1], 5, false).unwrap();
    assert_eq!(apply(&mut w, 4, &mut gpu, true).0, 3);
}

#[test]
fn scattered_edits_and_motion_preserve_the_reference_through_repeated_cuts() {
    let mut cells = vec![0; 32 * 32 * 32];
    for i in (0..cells.len()).step_by(64) {
        cells[i..i + 16].fill(2);
    }
    let mut reference = World::new(32, 12, &cells).unwrap();
    let mut w = World::new(32, 12, &cells).unwrap();
    let mut gpu = vec![];
    apply(&mut w, 0, &mut gpu, true);
    let mut fallback = false;
    for tick in 0..18 {
        let edits: Vec<_> = (0..512)
            .step_by(11)
            .map(|c| ((c * 64 + tick % 8) << 8) | if tick % 2 == 0 { 3 } else { 0 })
            .collect();
        reference.step(tick.into(), &edits, 0, tick == 6).unwrap();
        w.step(tick.into(), &edits, 5, tick == 6).unwrap();
        fallback |= apply(&mut w, i64::from(tick) + 1, &mut gpu, true).3;
        assert!(reference.matches(&w) && reference.matches_faces(&gpu));
    }
    assert!(fallback);
}

#[test]
fn quiet_steps_do_not_turn_a_recolour_into_a_full_rebuild() {
    let mut cells = vec![0; 4096];
    for i in (0..4096).step_by(512) {
        cells[i] = 1;
    }
    let mut w = World::new(16, 5, &cells).unwrap();
    let mut gpu = vec![];
    apply(&mut w, 0, &mut gpu, false);
    for tick in 0..5 {
        w.step(tick, &[], 5, false).unwrap();
    }
    w.step(5, &[3], 5, false).unwrap();
    assert_eq!(apply(&mut w, 6, &mut gpu, false), (6, 0, false, false));
}
