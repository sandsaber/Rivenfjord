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
    let mut worlds: Vec<_> = (0..8).map(|_| World::new(16, 5, &cells).unwrap()).collect();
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
            assert!(a.matches(&c));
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
    assert!(w.step(0, &[], 8, false).is_none());
    assert!(World::new(0, 0, &[]).is_none());
}
