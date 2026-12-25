use voxel_core::destruction::mine::Mine;

fn update(m: &mut Mine, t: u32) -> Vec<i64> {
    let brush = match t {
        12 => Some(([7, 1, 22], [9, 7, 24])),
        21 => Some(([6, 1, 22], [10, 7, 24])),
        30 => Some(([7, 1, 31], [9, 7, 33])),
        42 => Some(([6, 1, 31], [10, 7, 33])),
        60 => Some(([5, 1, 16], [11, 7, 17])),
        72 => Some(([5, 1, 15], [11, 7, 17])),
        120 | 330 => {
            let z = if t == 120 { 48 } else { 80 };
            Some(([3, 1, z - 1], [5, 9, z + 1]))
        }
        150 | 360 => {
            let z = if t == 150 { 48 } else { 80 };
            Some(([11, 1, z - 1], [13, 9, z + 1]))
        }
        215 => Some(([15, 1, 36], [16, 8, 44])),
        240 => Some(([15, 1, 36], [17, 8, 44])),
        375 => Some(([15, 1, 68], [17, 8, 76])),
        _ => None,
    };
    if let Some((lo, hi)) = brush {
        assert!(m.dig(lo, hi).unwrap() > 0);
    }
    m.advance(t - 1).unwrap()
}

#[test]
fn cross_seam_reloads_preserve_both_halos_and_never_partially_apply() {
    let mut m = Mine::default();
    m.focus(0, false).unwrap();
    let before = m.snapshot().unwrap();
    assert_eq!(m.dig([6, 1, 31], [10, 7, 33]), None);
    assert_eq!(m.snapshot().unwrap(), before);
    m.focus(31, false).unwrap();
    for p in 0..6 {
        m.page(p).unwrap();
    }
    assert_eq!(m.dig([6, 1, 31], [10, 7, 33]), Some(48));
    assert_eq!(m.dirty(), (1 << 2) | (1 << 4));
    let west = m.page(2).unwrap();
    let east = m.page(4).unwrap();
    assert_eq!(&west[16 * 324..], &east[..648]);
    m.focus(120, false).unwrap();
    assert!(m.page(2).is_none());
    m.focus(32, false).unwrap();
    assert_eq!(m.page(2).unwrap(), west);
    assert_eq!(m.page(4).unwrap(), east);
    assert_eq!(m.dig([6, 1, 31], [10, 7, 33]), Some(0));
    assert!(m.advance(1).is_none());
}

#[test]
fn staggered_post_still_carries_the_roof_until_its_last_bridge_is_cut() {
    let mut m = Mine::default();
    m.focus(48, false).unwrap();
    // Remove one post and keep a path that must cross the seam at mid-height.
    assert_eq!(m.dig([3, 1, 47], [5, 9, 49]), Some(32));
    assert_eq!(m.dig([11, 1, 47], [13, 4, 48]), Some(6));
    assert_eq!(m.dig([11, 5, 48], [13, 9, 49]), Some(8));
    assert_eq!(m.advance(0).unwrap()[2], 0);
    let mut peer = Mine::restore(&m.snapshot().unwrap()).unwrap();
    peer.focus(48, false).unwrap();
    assert_eq!(peer.dig([11, 4, 47], [13, 5, 48]), Some(2));
    peer.focus(120, false).unwrap();
    assert_eq!(peer.advance(1).unwrap()[2], 2);
    assert_eq!(m.advance(1).unwrap()[2], 0);
}

#[test]
fn roof_and_water_continue_out_of_view_and_after_both_crash_boundaries() {
    let mut m = Mine::default();
    m.focus(0, true).unwrap();
    let mut peers = Vec::<Mine>::new();
    let mut earlier = vec![];
    let mut bypass = false;
    for t in 1..=2700 {
        let row = update(&mut m, t);
        assert_eq!(row[10..].iter().sum::<i64>(), 53_760_000);
        if t < 150 {
            assert_eq!(row[2], 0);
        }
        if t < 360 {
            assert_eq!(row[4], 0);
        }
        if t < 240 {
            assert_eq!(row[7], 0);
            assert_eq!(row[11..], [0, 0, 0]);
        }
        bypass |= row[7] > 0;
        if t == 1800 {
            assert!(row[12] > 0);
        }
        for peer in &mut peers {
            peer.focus(if t == 375 { 72 } else { 0 }, false).unwrap();
            assert_eq!(update(peer, t), row);
            assert_eq!(m.surface(), peer.surface());
        }
        if t == 369 || t == 378 {
            assert!(row[5] > 0 && row[5] < 3200);
            let mut chunks = m.snapshot().unwrap();
            let recovered = Mine::restore(&chunks).unwrap();
            assert_eq!(recovered.snapshot().unwrap(), chunks);
            peers.push(recovered);
            if t == 369 {
                earlier = chunks;
            } else {
                assert!(Mine::restore(&chunks[..15]).is_none());
                chunks[8] = earlier[8].clone();
                assert!(Mine::restore(&chunks).is_none());
                let mut bad = m.snapshot().unwrap();
                bad[16][5] ^= 1;
                assert!(Mine::restore(&bad).is_none());
            }
        }
    }
    assert!(bypass);
    for peer in peers {
        assert_eq!(m.snapshot(), peer.snapshot());
    }
}

fn prepare(m: &mut Mine, id: usize) -> voxel_core::destruction::mine::PreparedPage {
    use voxel_core::meshers::{CubesColorMode, CubesMesher};
    assert!(m.prefetch(
        id,
        CubesMesher::new().with_color_mode(CubesColorMode::Palette)
    ));
    assert!(!m.prefetch(id, CubesMesher::new()));
    let start = std::time::Instant::now();
    loop {
        if let Some(page) = m.poll() {
            assert_eq!(page.id, id);
            assert!(page.mesh.total_vertex_count() > 0);
            return page;
        }
        assert!(start.elapsed().as_secs() < 5);
        std::thread::yield_now();
    }
}

#[test]
fn delayed_neighbor_cannot_erase_a_seam_edit_or_cross_a_restore() {
    use voxel_core::storage::ChannelId;
    let color = ChannelId::Color.index();
    let mut m = Mine::default();
    m.focus(0, false).unwrap();
    let old = prepare(&mut m, 4);
    assert_eq!(m.dig([6, 1, 31], [10, 7, 33]), None);
    assert_eq!(m.dig([6, 1, 31], [10, 7, 32]), Some(24));
    m.focus(16, false).unwrap();
    assert!(!m.claim(4, old.ticket));
    assert_ne!(m.dirty() & (1 << 4), 0);
    let reference = m.page(4).unwrap();
    assert_ne!(old.cells.channel_bytes(color), reference);
    m.focus(0, false).unwrap();
    let fresh = prepare(&mut m, 4);
    assert_eq!(fresh.cells.channel_bytes(color), reference);
    let mut restored = Mine::restore(&m.snapshot().unwrap()).unwrap();
    let other = prepare(&mut restored, 4);
    restored.focus(16, false).unwrap();
    assert!(!restored.claim(4, fresh.ticket));
    assert!(restored.claim(4, other.ticket));
    assert!(!restored.claim(4, other.ticket));
    assert!(!m.claim(4, fresh.ticket));
    m.focus(16, false).unwrap();
    assert!(m.claim(4, fresh.ticket));
    assert_eq!(m.dirty() & (1 << 4), 0);
}

#[test]
fn pending_work_never_changes_a_save_or_blocks_destruction() {
    use voxel_core::meshers::CubesMesher;
    for _ in 0..8 {
        let mut m = Mine::default();
        m.focus(0, false).unwrap();
        let before = m.snapshot();
        assert!(!m.prefetch(0, CubesMesher::new()));
        assert!(m.prefetch(4, CubesMesher::new()));
        assert_eq!(m.snapshot(), before);
    }
}

#[test]
fn incremental_bed_matches_full_reconstruction_after_each_cut() {
    let mut mine = Mine::default();
    mine.focus(0, true).unwrap();
    // Above the water grid, across a seam, then through the reservoir.
    for (tick, (lo, hi)) in [
        ([6, 2, 31], [10, 7, 33]),
        ([6, 1, 31], [10, 7, 33]),
        ([5, 1, 15], [11, 7, 17]),
        ([15, 1, 36], [17, 8, 44]),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(mine.dig(lo, hi).unwrap() > 0);
        assert_eq!(mine.dig(lo, hi), Some(0));
        // Restore rechecks every bed value against the authoritative cut set.
        let mut rebuilt = Mine::restore(&mine.snapshot().unwrap()).unwrap();
        assert_eq!(mine.advance(tick as u32), rebuilt.advance(tick as u32));
        assert_eq!(mine.surface(), rebuilt.surface());
    }
}

#[test]
fn free_dig_last_timber_path_releases_once_and_survives_eviction() {
    let mut m = Mine::default();
    m.focus(48, false).unwrap();
    // Leave one continuous vertical column across the cut plane.
    assert_eq!(m.excavate([4, 4, 48], false), Some(12));
    for at in [[11, 4, 48], [12, 4, 48], [12, 4, 47]] {
        assert_eq!(m.excavate(at, true), Some(1));
    }
    m.advance_free(0).unwrap();
    assert_eq!(m.roofs()[0].release, 0);
    // Drop the far half of the same pair before cutting its last connection.
    m.focus(16, false).unwrap();
    let stale = prepare(&mut m, 6);
    assert_eq!(m.excavate([11, 4, 47], true), Some(1));
    m.advance_free(1).unwrap();
    assert_eq!(m.roofs()[0].release, 2);
    m.focus(48, false).unwrap();
    assert!(!m.claim(6, stale.ticket));
    let intact = m.roofs()[1];
    for tick in 2..17 {
        m.advance_free(tick).unwrap();
    }
    assert_eq!(m.roofs()[0].bottom_mm, 1974);
    let mut restored = Mine::restore(&m.freeze().encode().unwrap()).unwrap();
    restored.focus(116, false).unwrap();
    for tick in 17..32 {
        assert_eq!(m.roofs(), restored.roofs());
        assert_eq!(m.roofs()[1], intact);
        assert_eq!(m.roofs()[0].release, 2);
        m.advance_free(tick).unwrap();
        restored.advance_free(tick).unwrap();
        assert_eq!(m.snapshot(), restored.snapshot());
    }
    assert_eq!(restored.roofs()[0].bottom_mm, 0);
    restored.focus(48, false).unwrap();
    for page in [4, 6] {
        assert_eq!(m.page(page), restored.page(page));
    }
}

#[test]
fn flood_keeps_its_surface_on_reload_and_a_fallen_span_changes_the_flow() {
    fn volumes(m: &Mine) -> [i64; 4] {
        let mut sums = [0; 4];
        for (i, &ml) in m.water_ml().iter().enumerate() {
            let region = if i / 32 < 15 {
                0
            } else if i % 32 >= 16 {
                3
            } else if i / 32 < 48 {
                1
            } else {
                2
            };
            sums[region] += ml;
        }
        sums
    }

    let mut open = Mine::default();
    let mut blocked = Mine::default();
    for world in [&mut open, &mut blocked] {
        assert_eq!(
            world.surface()[4 * (32 + 3) + 1],
            384_000.0 / (0.4 * 0.4 * 1e6)
        );
        assert_eq!(
            world.surface(),
            Mine::restore(&world.snapshot().unwrap()).unwrap().surface()
        );
        world.focus(32, true).unwrap();
    }
    let mut restored = None;
    // The D7 sight lines select these cells before each 30 Hz update.
    for t in 1..=873 {
        let hit = match t {
            28 => Some([7, 2, 16]),
            45 => Some([9, 2, 16]),
            105 => Some([7, 5, 31]),
            121 => Some([9, 5, 31]),
            137 => Some([7, 2, 31]),
            153 => Some([9, 2, 31]),
            235 => Some([4, 4, 47]),
            283 => Some([11, 4, 47]),
            402 => Some([15, 2, 39]),
            438 => Some([15, 5, 39]),
            _ => None,
        };
        let step = |world: &mut Mine, break_last: bool| {
            match t {
                12 => {
                    world.dig([7, 1, 22], [9, 7, 24]).unwrap();
                }
                21 => {
                    world.dig([6, 1, 22], [10, 7, 24]).unwrap();
                }
                _ => {
                    if let Some(cell) = hit {
                        if t != 283 || break_last {
                            assert!(world.excavate(cell, false).unwrap() > 0);
                        }
                    }
                }
            }
            world.advance_free(t - 1).unwrap();
            assert_eq!(world.water_ml().iter().sum::<i64>(), 53_760_000);
        };
        step(&mut open, false);
        step(&mut blocked, true);
        if t < 283 {
            assert_eq!(open.water_ml(), blocked.water_ml());
        }
        if t < 28 {
            assert!(!blocked.has_outflow());
        }
        if t < 402 {
            assert_eq!(volumes(&blocked)[3], 0);
        }
        if let Some(peer) = &mut restored {
            step(peer, true);
            assert_eq!(peer.water_ml(), blocked.water_ml());
            assert_eq!(peer.surface(), blocked.surface());
        }
        if matches!(t, 299 | 308 | 589) {
            assert!(blocked
                .surface()
                .chunks_exact(4)
                .any(|s| s[1] > 0. && (s[2] != 0. || s[3] != 0.)));
            let snapshot = blocked.freeze().encode().unwrap();
            let mut peer = Mine::restore(&snapshot).unwrap();
            assert_eq!(peer.tick(), t);
            assert_eq!(peer.roofs(), blocked.roofs());
            assert_eq!(
                bytemuck::cast_slice::<f32, u8>(peer.surface()),
                bytemuck::cast_slice::<f32, u8>(blocked.surface())
            );
            peer.focus(if t == 589 { 112 } else { 40 }, false).unwrap();
            restored = Some(peer);
        }
    }
    assert_eq!(blocked.snapshot(), restored.unwrap().snapshot());
    let control = volumes(&open);
    let debris = volumes(&blocked);
    println!("Last post intact {control:?}, fallen span {debris:?}");
    assert_eq!(open.roofs()[0].release, 0);
    assert_eq!(blocked.roofs()[0].release, 283);
    assert!(control[2] > debris[2] && debris[3] > control[3]);
}
