use voxel_core::destruction::mine::{Mine, MineUpdate};
use MineUpdate::{Full, Independent, Shared};

fn publish(mine: &mut Mine, pages: &mut [Vec<u8>]) {
    for (id, bytes) in pages.iter_mut().enumerate() {
        if mine.dirty() & (1 << id) != 0 {
            *bytes = mine.page(id).unwrap();
        }
    }
    assert_eq!(mine.dirty(), 0);
}

#[test]
fn shared_and_independent_changes_match_a_dense_rebuild_across_a_fall() {
    let policies = [Full, Independent, Shared];
    let mut worlds = policies.map(|_| Mine::default());
    let mut pages = policies.map(|_| vec![Vec::new(); 16]);
    for world in &mut worlds {
        world.focus(32, true).unwrap();
    }
    let mut play = Mine::default();
    play.focus(32, true).unwrap();
    let mut playable_pages = vec![Vec::new(); 16];
    let mut bypass = false;
    let mut intact = Mine::default();
    intact.focus(32, true).unwrap();
    let mut diverted = false;
    for tick in 1..=480 {
        let cut = match tick {
            12 => Some(([6, 1, 22], [10, 7, 24])),
            24 => Some(([6, 1, 31], [10, 7, 33])),
            48 => Some(([5, 1, 16], [11, 7, 17])),
            60 | 62 => Some(([5, 1, 15], [11, 7, 16])),
            150 => Some(([3, 1, 47], [5, 9, 49])),
            300 => Some(([11, 4, 47], [13, 5, 49])),
            346 => Some(([15, 1, 36], [16, 8, 44])),
            362 => Some(([15, 1, 36], [17, 8, 44])),
            396 => Some(([3, 1, 79], [5, 9, 81])),
            422 => Some(([11, 1, 79], [13, 9, 81])),
            458 => Some(([15, 1, 68], [17, 8, 76])),
            _ => None,
        };
        if let Some((lo, hi)) = cut.filter(|_| tick != 300) {
            intact.dig(lo, hi).unwrap();
        }
        let control = intact.advance(tick - 1).unwrap();
        let mut reference = None;
        for i in 0..3 {
            let world = &mut worlds[i];
            if let Some((lo, hi)) = cut {
                let count = world.dig_tracked(lo, hi, policies[i]).unwrap();
                assert_eq!(count == 0, tick == 62);
                assert_eq!(world.dirty() == 0, count == 0);
            }
            publish(world, &mut pages[i]);
            let state = world.advance(tick - 1).unwrap();
            assert_eq!(state[2], if tick < 300 { 0 } else { 300 });
            assert_eq!(state[4], if tick < 422 { 0 } else { 422 });
            assert_eq!(state[10..].iter().sum::<i64>(), 53_760_000);
            bypass |= state[7] > 0;
            if tick <= 312 {
                assert_eq!(control[8], state[8]);
            } else if tick < 346 {
                diverted |= control[6] != state[6] && control[8] != state[8];
            }
            if tick == 312 {
                assert!((1..3200).contains(&state[3]));
                *world = Mine::restore(&world.snapshot().unwrap()).unwrap();
                world.focus(48, true).unwrap();
            }
            if i == 0 {
                reference = Some(state)
            } else {
                assert_eq!(Some(state), reference)
            }
        }
        if let Some((lo, hi)) = cut {
            play.dig(lo, hi).unwrap();
        }
        publish(&mut play, &mut playable_pages);
        let events = play.advance_play(tick - 1).unwrap();
        assert_eq!(events, reference.as_ref().unwrap()[..6]);
        if tick == 312 {
            play = Mine::restore(&play.snapshot().unwrap()).unwrap();
            play.focus(48, true).unwrap();
        }
        assert_eq!(playable_pages, pages[0]);
        assert_eq!(
            bytemuck::cast_slice::<_, u8>(play.surface()),
            bytemuck::cast_slice::<_, u8>(worlds[0].surface())
        );
        if cut.is_some() || tick % 12 == 0 {
            assert_eq!(play.snapshot(), worlds[0].snapshot());
        }
        for i in 1..3 {
            assert_eq!(worlds[0].surface(), worlds[i].surface());
            assert_eq!(pages[0], pages[i]);
            if cut.is_some() || tick % 12 == 0 {
                assert_eq!(worlds[0].snapshot(), worlds[i].snapshot());
            }
        }
    }
    assert!(bypass && diverted);
}

#[test]
fn a_later_cut_cannot_clear_a_pending_support_check() {
    for policy in [Full, Independent, Shared] {
        let mut world = Mine::default();
        world.focus(48, false).unwrap();
        let initial = world.snapshot().unwrap();
        assert_eq!(world.dig_tracked([4, 1, 31], [10, 8, 33], policy), None);
        assert_eq!(initial, world.snapshot().unwrap());
        for x in [3, 11] {
            assert_eq!(
                world.dig_tracked([x, 4, 47], [x + 2, 5, 49], policy),
                Some(4)
            );
        }
        assert_eq!(
            world.dig_tracked([15, 1, 36], [17, 8, 44], policy),
            Some(112)
        );
        assert!(world.advance(1).is_none());
        world.focus(110, false).unwrap();
        assert_eq!(world.advance(0).unwrap()[2], 1);
    }
}
