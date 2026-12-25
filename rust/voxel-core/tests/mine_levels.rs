use voxel_core::destruction::mine_levels::{MineLevels, FLIGHT, WIDTH};

fn hit(m: &mut MineLevels, tick: u32) {
    match tick {
        30 | 72 => assert_eq!(m.strike(0, 6, 8, 3, 2), Some(6)),
        243 | 285 => assert_eq!(m.strike(1, 23, 8, 3, 2), Some(6)),
        _ => {}
    }
}

#[test]
fn no_vertical_shortcut_across_two_slabs() {
    let mut m = MineLevels::default();
    let mut sealed = MineLevels::default();
    let mut previous = [84_000_000, 0, 16_800_000, 0, 0];
    for t in 1..=600 {
        hit(&mut m, t);
        let row = m.advance(t - 1).unwrap();
        let base = sealed.advance(t - 1).unwrap();
        assert_eq!(row[1..6].iter().sum::<i64>(), 100_800_000);
        assert!(row[1..].iter().all(|v| *v >= 0));
        assert_eq!(row[1], previous[0] - row[6]);
        for i in 0..2 {
            assert_eq!(row[4 + i], previous[3 + i] + row[6 + i] - row[8 + i]);
        }
        assert_eq!(row[2], previous[1] + row[8] - row[7]);
        assert_eq!(row[3], previous[2] + row[9]);
        previous.copy_from_slice(&row[1..6]);
        if t < 72 {
            assert_eq!(base, row);
            assert_eq!(m.surface(0), sealed.surface(0));
        }
        if t < 72 + FLIGHT as u32 {
            assert_eq!(m.surface(1), sealed.surface(1));
        }
        if t < 285 + FLIGHT as u32 {
            assert_eq!(m.surface(2), sealed.surface(2));
        }
        if t == 72 {
            assert_eq!(row[10], 6);
            assert!(row[4] > 0);
        }
        if t == 102 {
            assert!(row[8] > 0);
        }
        if t == 285 {
            assert!(row[7] > 0);
        }
        if t == 315 {
            assert!(row[9] > 0);
        }
    }
    assert!(previous[1] > 0 && previous[2] > 16_800_000);
}

#[test]
fn resume_in_both_waterfalls_preserves_cells_and_momentum() {
    let mut m = MineLevels::default();
    let mut peers = Vec::<MineLevels>::new();
    for t in 1..=720 {
        hit(&mut m, t);
        let row = m.advance(t - 1).unwrap();
        for other in &mut peers {
            hit(other, t);
            assert_eq!(other.advance(t - 1), Some(row));
            assert_eq!(other.parcels(), m.parcels());
            for i in 0..3 {
                assert_eq!(other.surface(i), m.surface(i));
            }
        }
        if t == 87 || t == 300 {
            assert!(row[4] > 0);
            if t == 300 {
                assert!(row[5] > 0);
            }
            let mut save = m.snapshot().unwrap();
            let other = MineLevels::restore(&save).unwrap();
            assert_eq!(other.snapshot().unwrap(), save);
            peers.push(other);
            assert!(MineLevels::restore(&save[..save.len() - 1]).is_none());
            save[6] ^= 1;
            assert!(MineLevels::restore(&save).is_none());
        }
    }
}

#[test]
fn a_dry_shaft_and_midair_edits_never_create_water() {
    let mut m = MineLevels::default();
    let i = 8 * WIDTH + 12;
    assert_eq!(m.strike(1, 12, 8, 1, 1), Some(1));
    assert_eq!(m.strike(1, 12, 8, 1, 1), Some(1));
    assert_eq!(m.strike(1, 12, 8, 1, 1), Some(0));
    assert_eq!(m.strike(0, 0, 0, 1, 1), Some(0));
    let before = m.snapshot();
    assert_eq!(m.strike(2, 12, 8, 1, 1), None);
    assert_eq!(m.strike(0, 30, 9, usize::MAX, 1), None);
    assert!(m.advance(1).is_none());
    assert_eq!(m.snapshot(), before);
    for t in 1..=100 {
        if t == 10 {
            for _ in 0..2 {
                m.strike(0, 12, 8, 1, 1).unwrap();
            }
        }
        let row = m.advance(t - 1).unwrap();
        if t < 40 {
            assert_eq!(row[7], 0);
        }
        if t < 70 {
            assert_eq!(row[3], 16_800_000);
        }
        if t == 70 {
            assert!(row[9] > 0);
        }
        assert!(m.parcels().chunks_exact(4).all(|p| p[1] == i as i64));
    }
}

#[test]
fn state_only_and_dense_match_through_idle_flight_and_reload() {
    let mut fast = MineLevels::default();
    let mut dense = MineLevels::default();
    for t in 1..=600 {
        hit(&mut fast, t);
        hit(&mut dense, t);
        assert_eq!(fast.advance(t - 1), dense.advance_reference(t - 1));
        assert_eq!(fast.parcels(), dense.parcels());
        for level in 0..3 {
            assert_eq!(fast.surface(level), dense.surface(level));
        }
        if [1, 87, 300, 600].contains(&t) {
            let bytes = fast.snapshot().unwrap();
            assert_eq!(bytes, dense.snapshot().unwrap());
            fast = MineLevels::restore(&bytes).unwrap();
        }
    }
}

#[test]
fn state_only_keeps_face_velocities_even_below_one_millilitre() {
    use voxel_core::destruction::flood::{grid_state_step, grid_step};

    let mut water = vec![40, 40, 0, 0, 1000, 0];
    let mut field = vec![0.; 24];
    field[2] = 0.0001;
    field[8] = -1.;
    field[17] = 0.2;
    for tick in 0..60 {
        let control = grid_step(3, 0.5, &water, &field, 0.02).unwrap();
        (water, field) = grid_state_step(3, 0.5, &water, &field, 0.02).unwrap();
        assert_eq!(control.water, water);
        assert_eq!(control.field, field);
        if tick == 0 {
            assert_eq!(control.flux[0], 0);
            assert!(field[2] > 0.);
        }
    }
    assert!(grid_state_step(3, 0.5, &water, &field[..23], 0.02).is_none());
}
