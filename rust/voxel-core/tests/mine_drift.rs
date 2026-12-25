use voxel_core::destruction::mine::Mine;

fn next(m: &mut Mine, widen: bool) {
    let hit = match m.tick() {
        0 => Some([4, 2, 23]),
        1 => Some([11, 2, 23]),
        27 => Some([5, 2, 16]),
        37 => Some([8, 2, 16]),
        169 if widen => Some([4, 2, 32]),
        177 if widen => Some([11, 2, 32]),
        _ => None,
    };
    if let Some(at) = hit {
        assert!(m.excavate(at, false).unwrap() > 0);
    }
    m.advance_free(m.tick()).unwrap();
}

#[test]
fn broken_frame_drops_only_unsupported_runs_once() {
    let mut m = Mine::timber_gallery(false).unwrap();
    // Sever the front lintel at one cell. Each end still has its own post.
    assert_eq!(m.excavate([7, 4, 23], true), Some(1));
    assert!(m.drift().unwrap().beams.is_empty());
    assert_eq!(m.excavate([4, 2, 23], false), Some(6));
    let pieces = |m: &Mine| {
        m.drift()
            .unwrap()
            .beams
            .iter()
            .map(|b| b.cells)
            .collect::<Vec<_>>()
    };
    assert_eq!(pieces(&m), [3]);
    assert!(m.excavate([4, 2, 23], false).is_none());
    m.advance_free(0).unwrap();
    let mut m = Mine::restore(&m.snapshot().unwrap()).unwrap();
    m.focus(25, false).unwrap();
    assert_eq!(m.excavate([11, 2, 23], false), Some(6));
    assert_eq!(pieces(&m), [3, 8, 4]);
    assert_eq!(m.excavate([8, 4, 23], true), None);
    assert!(!m.install_rack(false));
}

#[test]
fn rotating_beams_resume_in_flight_and_while_bridged() {
    let mut m = Mine::timber_gallery(false).unwrap();
    let mut restored = Mine::timber_gallery(false).unwrap();
    let mut open = Mine::timber_gallery(true).unwrap();
    for tick in 1..=250 {
        next(&mut m, true);
        next(&mut restored, true);
        next(&mut open, false);
        if matches!(tick, 8 | 94 | 150 | 192) {
            let parts = m.snapshot().unwrap();
            assert!(parts.last().unwrap().starts_with(b"RMH3"));
            restored = Mine::restore(&parts).unwrap();
            restored.focus(25, false).unwrap();
        }
        assert_eq!(m.snapshot().unwrap(), restored.snapshot().unwrap());
        assert_eq!(m.surface(), restored.surface());
        assert_eq!(open.drift().unwrap().bridge_ticks, 0);
        for world in [&m, &open] {
            assert_eq!(world.water_ml().iter().sum::<i64>(), 53_760_000);
        }
        if tick == 95 {
            let b = m.drift().unwrap().beams[0];
            assert!(b.axis.z.abs() > 0.2 && b.centre.y > 0.6);
        }
        if tick == 150 {
            let d = m.drift().unwrap();
            assert!(d.bridge_ticks >= 30 && d.beams[0].axis.y.abs() > 0.2);
            assert!(open
                .drift()
                .unwrap()
                .beams
                .iter()
                .all(|b| b.centre.z > 13.2));
        }
    }
    assert_eq!(m.drift().unwrap().bridge_ticks, 0);
    assert!(m.drift().unwrap().beams.iter().all(|b| b.centre.z > 13.2));
    assert!(open.drift().unwrap().beams[0].axis.z.abs() > 0.9);
}
