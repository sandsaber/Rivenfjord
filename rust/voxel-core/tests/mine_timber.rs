use voxel_core::destruction::mine::Mine;

fn channel(fixed: Option<bool>) -> Mine {
    let mut m = Mine::default();
    m.focus(25, false).unwrap();
    for t in 0..27 {
        match t + 1 {
            12 => {
                m.dig([7, 1, 22], [9, 7, 24]).unwrap();
            }
            21 => {
                m.dig([6, 1, 22], [10, 7, 24]).unwrap();
            }
            _ => {}
        }
        m.advance_free(t).unwrap();
    }
    m.dig([6, 1, 31], [10, 9, 33]).unwrap();
    m.dig([6, 7, 22], [10, 9, 24]).unwrap();
    if let Some(lock) = fixed {
        assert!(m.install_rack(lock));
    }
    m
}

fn step(m: &mut Mine) {
    let t = m.tick();
    match t {
        27 => {
            m.excavate([7, 2, 16], false).unwrap();
        }
        37 => {
            m.excavate([9, 2, 16], false).unwrap();
        }
        _ => {}
    }
    m.advance_free(t).unwrap();
}

#[test]
fn the_current_moves_timber_and_timber_changes_the_current_before_contact() {
    let mut bare = channel(None);
    let mut m = channel(Some(false));
    assert!(!m.install_rack(true));
    let initial = m.rack().unwrap().ties;
    while m.tick() < 60 {
        step(&mut m);
        step(&mut bare);
    }
    let rack = m.rack().unwrap();
    assert_eq!(rack.caught, 0);
    assert!(rack.ties[0].z > initial[0].z);
    assert_ne!(bare.surface(), m.surface());
    assert_ne!(bare.water_ml(), m.water_ml());
    assert!(!bare.install_rack(false));
}

#[test]
fn the_same_jam_survives_reload_and_breaks_under_sustained_load() {
    let mut m = channel(Some(false));
    let mut fixed = channel(Some(true));
    while m.tick() < 74 {
        step(&mut m);
        step(&mut fixed);
    }
    let rack = m.rack().unwrap();
    assert_eq!(rack.caught, 4);
    assert!(rack.load_n > 5500 && rack.filtered_n < 5500);
    let parts = m.snapshot().unwrap();
    assert!(parts.last().unwrap().starts_with(b"RMH2"));
    let mut restored = Mine::restore(&parts).unwrap();
    let downstream = |m: &Mine| m.water_ml()[23 * 32..].iter().sum::<i64>();
    for tick in 74..=204 {
        assert_eq!(m.snapshot(), restored.snapshot());
        assert_eq!(m.surface(), restored.surface());
        for world in [&m, &fixed] {
            assert_eq!(world.water_ml().iter().sum::<i64>(), 53_760_000);
        }
        let rack = m.rack().unwrap();
        assert_eq!(fixed.rack().unwrap().caught, 4);
        assert_eq!(fixed.rack().unwrap().released, 0);
        if tick < 77 {
            assert_eq!(rack.released, 0);
            assert_eq!(m.water_ml(), fixed.water_ml());
        } else {
            assert_eq!(rack.released, 77);
            assert_eq!(rack.caught, 0);
            assert!(rack.filtered_n > 5500 && rack.load_n > 5500);
            assert!(downstream(&m) > downstream(&fixed));
            if tick == 80 {
                restored = Mine::restore(&m.snapshot().unwrap()).unwrap();
            }
        }
        step(&mut m);
        step(&mut fixed);
        step(&mut restored);
    }
    assert!(m
        .rack()
        .unwrap()
        .ties
        .iter()
        .all(|t| t.z > 8800 && t.y > 140));
}
