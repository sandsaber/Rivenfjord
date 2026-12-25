use voxel_core::destruction::cave::{Cave, CAPACITY};

fn cut(c: &mut Cave, t: u32) {
    match t {
        30 => assert_eq!(c.edit([31, 8, 2], [33, 14, 6], false), Some(48)),
        60 | 180 => assert_eq!(c.edit([31, 14, 2], [33, 15, 6], false), Some(8)),
        100 => assert_eq!(c.edit([31, 14, 2], [33, 15, 6], true), Some(8)),
        _ => {}
    }
}

#[test]
fn gallery_recovers_in_flight_and_fills_only_connected_space() {
    let mut c = Cave::quarry();
    let mut peers = Vec::<Cave>::new();
    let bound = c.size();
    let total = c.measure([0; 3], bound).unwrap()[0];
    let control = c.measure([48, 0, 0], [64, 12, 6]);
    for t in 1..=600 {
        cut(&mut c, t);
        assert_eq!(c.advance(t - 1), Some(t));
        let path = (60..100).contains(&t) || t >= 180;
        assert_eq!(c.region([31, 16, 5]) == c.region([31, 3, 5]), path);
        let [below, cap] = c.measure([20, 0, 0], [43, 8, 6]).unwrap();
        assert_eq!(below == 0, t < 67);
        if t == 600 {
            assert_eq!(below, cap);
        }
        assert_eq!(c.measure([43, 0, 0], [44, 8, 6]).unwrap()[0], 0);
        assert_eq!(c.measure([48, 0, 0], [64, 12, 6]), control);
        assert_eq!(c.measure([0; 3], bound).unwrap()[0], total);
        for peer in &mut peers {
            cut(peer, t);
            assert_eq!(peer.advance(t - 1), Some(t));
            assert_eq!(peer.snapshot(), c.snapshot());
        }
        if t == 63 || t == 102 {
            assert!(c.measure([31, 8, 2], [33, 15, 6]).unwrap()[0] > 0);
            let restored = Cave::restore(&c.snapshot()).unwrap();
            for id in 0..6 {
                assert_eq!(restored.page(id), c.page(id));
            }
            peers.push(restored);
        }
    }
}

#[test]
fn pressure_fills_a_bend_but_cannot_jump_a_wall() {
    let f = CAPACITY as i32;
    // The outlet can only fill from below. A dry cavity is one wall away.
    let mut c = Cave::from_cells(
        [5, 4, 1],
        &[
            f, f, f, 0, f, -1, -1, -1, f, 0, -1, -1, -1, -1, -1, -1, 0, 0, 0, 0,
        ],
    )
    .unwrap();
    for t in 0..30 {
        c.advance(t).unwrap();
    }
    assert_eq!(c.measure([2, 1, 0], [3, 2, 1]), Some([125000, 125000]));
    assert_eq!(c.measure([4, 0, 0], [5, 4, 1]), Some([0, 500000]));
}

#[test]
fn competing_inlets_reserve_the_last_space_once() {
    let mut c = Cave::from_cells([3, 1, 1], &[125000, 124996, 125000]).unwrap();
    c.advance(0).unwrap();
    assert_eq!(c.measure([1, 0, 0], [2, 1, 1]).unwrap()[0], 124998);
    assert_eq!(c.measure([0; 3], c.size()).unwrap()[0], 374996);
    let mut vertical =
        Cave::from_cells([3, 2, 1], &[125000, 125000, 124999, -1, 125000, 125000]).unwrap();
    vertical.advance(0).unwrap();
    assert_eq!(vertical.measure([1, 0, 0], [2, 1, 1]).unwrap()[0], 125000);
    assert_eq!(
        vertical.measure([0; 3], vertical.size()).unwrap()[0],
        624999
    );
}

#[test]
fn atomic_plugs_and_invalid_input() {
    let mut c = Cave::from_cells([2, 3, 1], &[500, 0, -1, 100, -1, 0]).unwrap();
    let before = c.snapshot();
    assert_eq!(c.edit([0; 3], [2, 1, 1], true), None);
    assert_eq!(c.advance(1), None);
    assert_eq!(c.snapshot(), before);
    assert_eq!(c.edit([0; 3], [1, 1, 1], true), Some(1));
    assert_eq!(c.measure([0, 1, 0], [1, 2, 1]), Some([500, 125000]));
    let mut bytes = c.snapshot();
    bytes[5] ^= 1;
    assert!(Cave::restore(&bytes).is_none());
    assert!(Cave::from_cells([usize::MAX, 2, 1], &[]).is_none());
    assert!(Cave::from_cells([1, 1, 1], &[125001]).is_none());
    assert!(Cave::from_cells([1, 1, 1], &[-2]).is_none());
    assert!(c.page(usize::MAX).is_none());
}

#[test]
fn a_turn_in_z_and_an_overpass_do_not_connect_diagonally() {
    let mut c = Cave::from_cells([2, 3, 2], &[0, -1, 0, -1, -1, -1, -1, -1, 0, 0, -1, 0]).unwrap();
    assert_eq!(c.regions(), 3);
    assert_eq!(c.region([0, 2, 0]), c.region([1, 2, 1]));
    assert_ne!(c.region([0, 0, 0]), c.region([1, 0, 1]));
    assert_eq!(c.edit([0, 0, 1], [1, 1, 2], false), Some(1));
    assert_eq!(c.regions(), 2);
    assert_eq!(c.edit([0, 0, 1], [1, 1, 2], true), Some(1));
    assert_eq!(c.regions(), 3);
}

#[test]
fn fjord_sdf_crossing_preserves_the_shelf_until_drilled() {
    use voxel_core::generators::fjord::Fjord;
    let field = Fjord::with_passages(
        731,
        &[
            [-83., -16., -59.],
            [-61., -16., -59.],
            [3.5, 5., 0.6],
            [-72., -6., -77.],
            [-72., -6., -42.],
            [3., 5., 0.5],
        ],
    )
    .unwrap();
    let mut data = Vec::new();
    for z in 0..24 {
        for x in 0..32 {
            for y in 0..36 {
                let p = |i: usize, base: f32| base + (i as f32 + 0.5) * 0.5;
                let sample = field.sdf(p(x, -80.), p(y, -18.), p(z, -65.));
                data.push(if sample <= 0. {
                    -1
                } else if (24..28).contains(&y) {
                    125_000
                } else {
                    0
                });
            }
        }
    }
    let mut cave = Cave::from_cells([32, 36, 24], &data).unwrap();
    let total = cave.measure([0; 3], cave.size());
    let upper = [15, 27, 12];
    let lower = [16, 7, 12];
    assert!(cave.region(upper).is_some() && cave.region(lower).is_some());
    assert_ne!(cave.region(upper), cave.region(lower));
    for t in 0..90 {
        cave.advance(t).unwrap();
    }
    assert_eq!(cave.measure([0; 3], [32, 17, 24]).unwrap()[0], 0);
    let pages = [cave.page(0), cave.page(1)];
    assert!(cave.edit([15, 8, 11], [17, 27, 13], false).unwrap() > 0);
    assert_eq!(cave.region(upper), cave.region(lower));
    for (i, page) in pages.into_iter().enumerate() {
        assert_ne!(page, cave.page(i));
    }
    let mut peer = Cave::restore(&cave.snapshot()).unwrap();
    for t in 90..180 {
        cave.advance(t).unwrap();
        peer.advance(t).unwrap();
    }
    assert!(cave.measure([0; 3], [32, 17, 24]).unwrap()[0] > 0);
    assert_eq!(cave.snapshot(), peer.snapshot());
    assert_eq!(
        cave.measure([0; 3], cave.size()).unwrap()[0],
        total.unwrap()[0]
    );
}
