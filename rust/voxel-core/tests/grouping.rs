use voxel_core::edition::grouping::World;

fn index(x: usize, y: usize, z: usize) -> usize {
    (z * 16 + x) * 16 + y
}

#[test]
fn seal_reopen_and_drop_across_reload() {
    let mut cells = vec![0; 4096];
    for x in 2..14 {
        for y in 0..8 {
            cells[index(x, y, 7)] = 3;
        }
    }
    for y in 0..16 {
        cells[index(0, y, 1)] = 2;
    }
    let mut worlds: Vec<_> = (0..9).map(|_| World::new(16, 5, &cells).unwrap()).collect();
    let mut breach = Vec::new();
    for x in 6..10 {
        for y in 0..5 {
            breach.push((index(x, y, 7) << 8) as i32);
        }
    }
    let repair = breach.iter().map(|&r| r | 3).collect();
    for (tick, edits) in [
        vec![(index(0, 0, 1) << 8) as i32],
        breach.clone(),
        breach,
        repair,
        vec![],
    ]
    .iter()
    .enumerate()
    {
        let mut results = Vec::new();
        for (arm, w) in worlds.iter_mut().enumerate() {
            results.push(w.step(tick as i64, edits, arm, tick == 1).unwrap());
        }
        let r = &results[0];
        for (arm, w) in worlds.iter().enumerate() {
            assert_eq!(results[arm][..9], r[..9]);
            assert!(w.matches(&worlds[0]));
            assert_eq!(w.instances(), worlds[0].instances());
        }
        assert_eq!(r[5] == 1, (1..=2).contains(&tick));
        assert_eq!(r[7] > 0, (1..=2).contains(&tick));
        if tick == 0 {
            assert_eq!(r[3], 15);
        }
        if tick == 1 {
            assert_eq!(&r[2..5], &[15, 0, 1]);
        }
        if tick == 2 {
            assert_eq!(r[1], 0);
        }
    }
}

#[test]
fn compare_every_update_with_full_flood_and_exposure_on_adversarial_inputs() {
    for n in [16usize, 32, 64] {
        let mut seed = 47u32;
        let mut next = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            seed >> 24
        };
        let cells: Vec<_> = (0..n.pow(3))
            .map(|_| if next() < 70 { 1 } else { 0 })
            .collect();
        let mut a = World::new(n, 5, &cells).unwrap();
        let mut c = World::new(n, 5, &cells).unwrap();
        let mut transient = World::new(n, 5, &cells).unwrap();
        for tick in 0..12 {
            let edits: Vec<_> = (0..n.pow(3))
                .filter_map(|i| {
                    if next() < 2 {
                        Some(((i as i32) << 8) | (next() as i32 % 3))
                    } else {
                        None
                    }
                })
                .collect();
            let x = a.step(tick, &edits, 0, tick == 6).unwrap();
            let y = c.step(tick, &edits, 7, tick == 6).unwrap();
            assert_eq!(x[..9], y[..9]);
            let z = transient.step(tick, &edits, 8, tick == 6).unwrap();
            assert_eq!(x[..9], z[..9]);
            assert_eq!(y[9], z[9]);
            assert_eq!(z[12], 0);
            assert!(a.matches(&c) && a.matches(&transient));
        }
    }
}

#[test]
fn bad_input_and_stale_ticks_leave_world_intact() {
    let new = || World::new(16, 5, &[0; 4096]).unwrap();
    let mut w = new();
    for (tick, cmd) in [
        (1, vec![2]),
        (0, vec![-1]),
        (0, vec![1, 2]),
        (0, vec![256, 0]),
        (0, vec![4096 << 8]),
    ] {
        assert!(w.step(tick, &cmd, 7, true).is_none());
        assert!(w.matches(&new()));
    }
    assert!(w.step(0, &[], 9, false).is_none());
    assert!(World::new(0, 0, &[]).is_none());
}

#[test]
fn transient_drops_previous_history_only_on_an_accepted_step() {
    let base = [0; 4096];
    let mut switched = World::new(16, 5, &base).unwrap();
    let mut independent = World::new(16, 5, &base).unwrap();
    for (tick, edits, arm) in [
        (0, &[3][..], 7),
        (1, &[], 8),
        (2, &[5], 8),
        (3, &[5], 8),
        (4, &[0], 7),
    ] {
        assert!(switched.step(tick + 1, &[], 8, true).is_none());
        let a = independent.step(tick, edits, 5, false).unwrap();
        let other = switched.step(tick, edits, arm, false).unwrap();
        assert_eq!(a[..10], other[..10]);
        assert!(independent.matches(&switched));
        if arm == 8 {
            assert_eq!(other[10], a[10]);
            assert_eq!(other[12], 0);
            assert_eq!(other[9], 0);
        } else {
            assert!(other[10] > a[10]);
        }
    }
}

#[test]
fn transient_consumes_the_whole_transaction_across_the_retention_limit() {
    for count in [65_536, 65_537] {
        let base = vec![0; 64 * 64 * 64];
        let mut worlds: Vec<_> = (0..4).map(|_| World::new(64, 30, &base).unwrap()).collect();
        let fill: Vec<_> = (0..count).map(|i| (i << 8) | 3).collect();
        for (tick, rows) in [(0, fill.as_slice()), (1, &[0][..]), (2, &[][..])] {
            let mut out = Vec::new();
            for (w, arm) in worlds.iter_mut().zip([0, 5, 7, 8]) {
                out.push(w.step(tick, rows, arm, tick == 2).unwrap());
            }
            for i in 1..4 {
                assert!(worlds[0].matches(&worlds[i]));
                assert_eq!(out[0][..9], out[i][..9]);
            }
            assert_eq!(out[1][9..12], out[3][9..12]);
            assert_eq!(out[3][12], 0);
            if tick == 0 {
                assert_eq!(out[3][1], i64::from(count));
                assert_eq!(out[2][10] > out[1][10], count == 65_536);
            } else if tick == 1 {
                assert!(out[2][10] > out[1][10]);
            } else {
                assert_eq!(out[2][10], out[1][10]);
            }
        }
    }
}

#[test]
fn durable_replay_preserves_falling_cells_water_and_passage_bits() {
    let mut cells = vec![0; 4096];
    for y in 0..9 {
        cells[index(6, y, 5)] = 2;
    }
    cells[index(9, 4, 9)] = 5;
    let mut first = World::new(16, 5, &cells).unwrap();
    assert_eq!(first.passage()[0], 31);
    assert_eq!(first.passage()[19], 16);
    first
        .step(0, &[(index(6, 0, 5) << 8) as i32], 8, false)
        .unwrap();
    let bytes = first.checkpoint();
    let mut next = World::restore(&bytes).unwrap();
    assert!(first.matches(&next));
    assert_eq!(next.tick(), 1);
    assert!(next.step(0, &[], 5, false).is_none());
    for tick in 1..16 {
        let a = first.step(tick, &[], 0, false).unwrap();
        let b = next
            .step(tick, &[], if tick % 2 == 0 { 5 } else { 8 }, false)
            .unwrap();
        assert_eq!(a[..9], b[..9]);
        assert_eq!(first.passage(), next.passage());
        assert!(first.matches(&next));
    }
    for i in [0, 4, 8, 12, 16, bytes.len() - 1] {
        let mut bad = bytes.clone();
        bad[i] ^= 0x80;
        assert!(World::restore(&bad).is_none());
        assert!(World::restore(&bytes[..i]).is_none());
    }
}
