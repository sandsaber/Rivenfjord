use voxel_core::{
    destruction::grains::{Grid, GRAVEL, ROCK, SAND},
    math::Box3i,
};

fn compare(dense: &mut Grid, active: &mut Grid) -> usize {
    let before = active.inventory();
    let a = dense.step_awake();
    let b = active.step();
    let after = active.inventory();
    assert!(active.same_cells(dense));
    assert_eq!((a.moved, a.conflicts), (b.moved, b.conflicts));
    assert_eq!(before[..2], after[..2]);
    assert_eq!(before[2] - after[2], a.moved as i64);
    assert!(b.visited <= a.visited && b.blocks <= a.blocks);
    a.moved
}

#[test]
fn columns_conserve_each_material_sleep_and_wake_at_the_seam() {
    for material in [SAND, GRAVEL] {
        for radius in [8, 16] {
            for height in [radius / 2, radius, radius * 3] {
                let setup =
                    |active| Grid::pile(96, 73191, active, material, radius, height, 12).unwrap();
                let (mut dense, mut active) = (setup(false), setup(true));
                let mut tick = 0;
                loop {
                    tick += 1;
                    assert!(tick < 3600);
                    if compare(&mut dense, &mut active) == 0 {
                        break;
                    }
                }
                let h = active.profile();
                assert!((0..96).all(|x| h[x] == 0
                    && h[95 * 96 + x] == 0
                    && h[x * 96] == 0
                    && h[x * 96 + 95] == 0));
                assert_eq!(
                    h.iter().sum::<i32>() as i64,
                    active.inventory()[usize::from(material - 1)]
                );
                println!("material {material} r={radius} h={height} quiet tick {tick}, peak {}, cells {}",h.iter().max().unwrap(),h.iter().sum::<i32>());
                for _ in 0..180 {
                    let s = active.step();
                    assert_eq!((s.moved, s.blocks, s.visited), (0, 0, 0));
                    assert_eq!(dense.step().moved, 0);
                }
                let gate = Box3i::from_coords(46, 12, 46, 4, 1, 4);
                for g in [&mut active, &mut dense] {
                    assert!(g.fill(gate, 0));
                }
                assert_eq!(compare(&mut dense, &mut active), 16);
                for _ in 0..3600 {
                    if compare(&mut dense, &mut active) == 0 {
                        break;
                    }
                }
                assert_eq!(active.step().blocks, 0);
                assert!(active.particles().iter().any(|p| p[1] == 0));
            }
        }
    }
}

fn one(x: i32, y: i32, z: i32) -> Box3i {
    Box3i::from_coords(x, y, z, 1, 1, 1)
}

#[test]
fn a_sealed_corner_blocks_a_diagonal_and_a_new_exit_wakes_its_source() {
    for kind in [SAND, GRAVEL] {
        let mut g = Grid::new(32, 0, true).unwrap();
        assert!(g.fill(one(15, 16, 15), kind));
        for p in [
            one(15, 15, 15),
            one(14, 16, 15),
            one(16, 16, 15),
            one(15, 16, 14),
            one(15, 16, 16),
        ] {
            assert!(g.fill(p, ROCK));
        }
        assert_eq!(g.step().moved, 0);
        assert_eq!(g.step().blocks, 0);
        assert!(g.fill(one(16, 16, 15), 0));
        assert_eq!(g.step().moved, 1);
        assert_eq!(g.particles()[0][1], 15);
    }
}

#[test]
fn two_sources_one_destination_and_a_moving_stop() {
    let init = |active| {
        let mut grid = Grid::new(32, 537, active).unwrap();
        assert!(grid.fill(Box3i::from_coords(0, 15, 0, 32, 1, 32), ROCK));
        assert!(grid.fill(one(16, 15, 16), 0));
        assert!(grid.fill(one(15, 16, 16), GRAVEL));
        assert!(grid.fill(one(17, 16, 16), SAND));
        assert!(grid.fill(one(16, 14, 16), ROCK));
        grid
    };
    let (mut dense, mut active) = (init(false), init(true));
    for g in [&mut dense, &mut active] {
        let first = g.step();
        assert_eq!((first.moved, first.conflicts), (1, 1));
    }
    assert!(active.same_cells(&dense));
    for g in [&mut dense, &mut active] {
        assert!(g.fill(one(16, 14, 16), 0));
        assert!(g.fill(one(16, 13, 16), ROCK));
    }
    assert_eq!(compare(&mut dense, &mut active), 1);
    // The winner slides off the new stop as the loser enters the opening.
    assert_eq!(compare(&mut dense, &mut active), 2);
    let grains = active.particles();
    assert!(grains.iter().any(|g| g[..3] == [16, 15, 16]));
    assert!(grains
        .iter()
        .any(|g| g[1] == 13 && (g[0] != 16 || g[2] != 16)));
    assert_eq!(active.inventory()[..2], [1, 1]);
}

#[test]
fn packed_limits_and_rejected_writes_are_atomic() {
    assert!(Grid::new(129, 0, false).is_none());
    assert!(Grid::pile(32, 1, true, ROCK, 8, 2, 1).is_none());
    let mut g = Grid::new(16, 1, true).unwrap();
    assert!(g.fill(one(1, 63, 1), SAND));
    assert!(!g.fill(Box3i::from_coords(0, 0, 0, 16, 64, 16), ROCK));
    assert!(!g.fill(one(i32::MAX, 0, 0), SAND));
    assert!(!g.fill(one(1, 63, 1), 0));
    for _ in 0..63 {
        assert_eq!(g.step().moved, 1);
    }
    assert_eq!(g.inventory(), [1, 0, 0]);
    assert_eq!(g.step().moved, 0);
    assert!(g.fill(Box3i::from_coords(0, 0, 0, 1, 64, 1), ROCK));
}

#[test]
fn mixed_bed_stays_identical_after_repeated_edits() {
    let init = |active| Grid::new(32, 5523, active).unwrap();
    let (mut dense, mut active) = (init(false), init(true));
    let mut state = 7u32;
    let mut next = || {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (state >> 16) as i32
    };
    for t in 0..240 {
        for _ in 0..32 {
            let at = one(next() % 32, next() % 39, next() % 32);
            let material = if t < 100 { (next() % 4) as u8 } else { 0 };
            assert_eq!(dense.fill(at, material), active.fill(at, material));
        }
        compare(&mut dense, &mut active);
    }
}

#[test]
fn dense_sleep_keeps_time_and_wakes_after_a_real_change() {
    for material in [SAND, GRAVEL] {
        let pile = || Grid::pile(48, 421, false, material, 5, 12, 8).unwrap();
        let (mut reference, mut auto) = (pile(), pile());
        for tick in 0..400 {
            if tick == 175 {
                assert!(!auto.fill(one(0, 8, 0), ROCK));
                assert!(auto.fill(one(0, 10, 0), 0));
            }
            if tick == 200 || tick == 305 {
                let gate = Box3i::from_coords(if tick == 200 { 22 } else { 26 }, 8, 22, 4, 1, 4);
                assert!(reference.fill(gate, 0) && auto.fill(gate, 0));
            }
            let a = reference.step_awake();
            let b = auto.step();
            assert_eq!((a.moved, a.conflicts), (b.moved, b.conflicts));
            assert!(reference.same_cells(&auto));
            if (150..200).contains(&tick) {
                assert!(a.visited > 0);
                assert_eq!((b.blocks, b.visited), (0, 0));
            }
            if tick == 200 {
                assert!(b.visited > 0 && b.moved > 0);
            }
        }
    }
}
