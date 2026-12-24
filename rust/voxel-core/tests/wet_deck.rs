#[path = "destruction/fixture.rs"]
mod fixture;

use voxel_core::{
    destruction::{
        catalogue::Catalogue,
        flood,
        service::Templates,
        wet_deck::{Deck, Support},
    },
    math::Vector3f as V,
};

fn deck(key: &str, wet: bool, support: Support, braced: bool, active: bool) -> Deck {
    let base = Templates::default()
        .prepare(fixture::cube(V::new(2., 0.125, 0.125)), 0.125, 0, false)
        .unwrap()
        .0;
    Deck::new(
        &base,
        Catalogue::compile(include_str!("../../demo/mine/timber.json")).unwrap(),
        key,
        wet,
        support,
        braced,
        active,
    )
    .unwrap()
}

#[test]
fn storage_is_not_transmission_and_never_credits_displaced_water() {
    // At 0.9 / 0.75 m head the beds have identical solid volume.
    // The dry control uses the same grain inventory with no water.
    let mut flows = Vec::new();
    for (bed, void, pass, solid_ml) in [
        (0., 1., 1., 0),
        (0.5, 0.4, 0.16, 18750),
        (0.4, 0.25, 0.035, 18750),
    ] {
        let field = [0., bed, 0., 0., 0., bed, 0., 0.];
        let pores = [[void, pass]; 2];
        let water = [56250 - solid_ml, 46875 - solid_ml];
        let wet = flood::porous_step(2, 0.25, &water, &field, 1. / 60., &pores).unwrap();
        assert_eq!(wet.water.iter().sum::<i64>(), water.iter().sum::<i64>());
        assert_eq!(water[0] - wet.water[0], wet.flux[0]);
        let dry = flood::porous_step(2, 0.25, &[0, 0], &field, 1. / 60., &pores).unwrap();
        assert_eq!(dry.water, [0, 0]);
        assert_eq!(dry.flux, [0; 8]);
        let still = flood::porous_step(2, 0.25, &[water[0]; 2], &field, 1. / 60., &pores).unwrap();
        assert_eq!(still.flux, [0; 8]);
        assert!((still.surface[0] - 0.9).abs() < 1e-6);
        println!(
            "bed {bed} m flow {} ml pore {} ml",
            wet.flux[0], wet.flux[2]
        );
        flows.push(wet.flux[0]);
    }
    assert!(flows[0] > flows[1] && flows[0] > flows[2]);
    assert!(flood::porous_step(1, 0.25, &[5], &[0.; 4], 1. / 60., &[[0.0, 1.]]).is_none());
    let partial = flood::porous_step(
        1,
        0.25,
        &[6250],
        &[0., 0.5, 0., 0.],
        1. / 60.,
        &[[0.4, 0.08]],
    )
    .unwrap();
    assert!((partial.surface[0] - 0.25).abs() < 1e-6);
    let sealed = flood::porous_step(
        2,
        0.25,
        &[6250, 0],
        &[0., 0.5, 0., 0., 0., 0., 0., 0.],
        1. / 60.,
        &[[0.4, 0.]; 2],
    )
    .unwrap();
    assert_eq!(sealed.flux, [0; 8]);
}

#[test]
fn opposing_currents_reverse_wood_drag_and_water_impulse() {
    let point = [0.125, 0.3, 0.125, 0., 0., 0., 0.25, 0.0625, 0.25, 7.5];
    for v in [-1.0, 0., 1.] {
        let mut f = [0., 0., v, 0.];
        let forces = flood::couple_debris(1, 0.25, &[25000], &mut f, &point, 1. / 60.).unwrap();
        assert!(forces[1] > 0.);
        assert_eq!(forces[0] > 0., v > 0.);
        assert_eq!(forces[0] < 0., v < 0.);
        assert!((25. * (v - f[2]) - forces[0] / 60.).abs() < 1e-5);
    }
}

#[test]
fn checkpoint_dense_queue_and_ownership_agree_every_tick() {
    let mut a = deck("mine:pine", true, Support::Loaded, false, true);
    let mut b = deck("mine:pine", true, Support::Loaded, false, false);
    let mut restored = None;
    let mut released = 0;
    for tick in 1..=540 {
        let x = a.step(&[]).unwrap();
        let y = b.step(&[]).unwrap();
        assert_eq!(&x[..13], &y[..13]);
        assert_eq!(&x[14..23], &y[14..23]);
        assert!(a.same_state(&b));
        assert_eq!(x[6] + x[8] + x[25], 1344);
        assert_eq!(x[7] + x[9] + x[26], 1344);
        if let Some(ref mut c) = restored {
            let _: Vec<i64> = Deck::step(c, &[]).unwrap();
            assert!(a.same_state(c));
        }
        if tick == 132 {
            assert_eq!(x[1], 122);
            assert_eq!(x[10] + x[11], 0);
            let snap = a.checkpoint().unwrap();
            restored = Some(snap.resume().unwrap());
        }
        if tick == 200 {
            assert_eq!(x[10] + x[11], 2688);
        }
        if tick == 419 {
            assert_eq!(x[8] + x[9], 0);
        }
        if tick == 540 {
            assert!(x[8] + x[9] > 0 && x[25] + x[26] > 0);
            released = x[2];
        }
    }
    assert!((201..420).contains(&released));
    assert!(a.step(&[]).is_none());
}

#[test]
fn wet_and_dry_beams_intact_repaired_and_pinned_beds() {
    for (key, wet, expected) in [
        ("mine:pine", false, 133),
        ("mine:pine", true, 122),
        ("mine:oak", false, 157),
        ("mine:oak", true, 143),
    ] {
        let mut a = deck(key, wet, Support::Loaded, true, true);
        let mut last = vec![];
        for _ in 0..540 {
            last = a.step(&[]).unwrap();
        }
        assert_eq!(last[1], expected);
        assert_eq!(last[2], 0);
        assert_eq!(last[15], 0);
        assert!(last[8] + last[9] > 0);
    }
    for support in [Support::Intact, Support::Repaired] {
        let mut a = deck("mine:pine", true, support, false, true);
        assert!(a.step(&[f32::NAN; 960]).is_none());
        for tick in 1..=540 {
            let x = a.step(&[]).unwrap();
            assert_eq!(x[0], tick);
            assert_eq!(x[1] + x[2] + x[8] + x[9] + x[10] + x[11], 0);
        }
    }
}

#[test]
fn routed_deck_matches_reference_through_break_sleep_erosion_and_dig() {
    use voxel_core::destruction::deck_dispatch::{Backend, Dispatch, Pair};
    let mut helper = Pair::start().unwrap();
    let mut direct = deck("mine:pine", true, Support::Loaded, false, false);
    let mut packed = deck("mine:pine", true, Support::Loaded, false, false);
    let mut two = deck("mine:pine", true, Support::Loaded, false, false);
    let mut calls = [0; 3];
    for tick in 1..=540 {
        let r = direct.step(&[]).unwrap();
        let mut serial = Dispatch::new(Backend::Packed, true);
        let mut parallel = Dispatch::new(Backend::Two(&mut helper), true);
        let p = packed.step_with(&[], &mut serial).unwrap();
        let q = two.step_with(&[], &mut parallel).unwrap();
        assert_eq!(serial.calls, parallel.calls);
        assert_eq!(serial.bytes, parallel.bytes);
        assert_eq!(serial.rejected + parallel.rejected, 0);
        assert_eq!(&r[..23], &p[..23]);
        assert_eq!(&r[..23], &q[..23]);
        assert_eq!(serial.calls[0], u64::from(tick == 122));
        for (total, n) in calls.iter_mut().zip(parallel.calls) {
            *total += n;
        }
        assert!(direct.same_state(&packed) && direct.same_state(&two));
        assert_eq!(direct.surface(), two.surface());
    }
    assert_eq!(calls, [1, 419, 540]);
}

#[test]
fn failed_or_stale_compute_uses_the_packet_reference_and_counts_rejections() {
    use voxel_core::destruction::deck_dispatch::{Backend, Dispatch, Kernel};
    let mut control = deck("mine:pine", true, Support::Loaded, false, false);
    let mut probe = deck("mine:pine", true, Support::Loaded, false, false);
    let mut wrong = |kind: Kernel, _: &[i32], n: usize| match kind {
        Kernel::Fracture => None,
        Kernel::Deposit => Some(vec![0; n - 1]),
        Kernel::Water => Some(vec![7; n]),
    };
    for _ in 0..150 {
        let mut checked = Dispatch::new(Backend::Compute(&mut wrong), true);
        probe.step_with(&[], &mut checked).unwrap();
        control.step(&[]).unwrap();
        assert_eq!(checked.rejected as u64, checked.calls.iter().sum::<u64>());
        assert!(probe.same_state(&control));
    }
}

#[test]
fn dense_archive_recovers_motion_erosion_and_bypass_without_reapplying_forces() {
    let fresh = || deck("mine:pine", true, Support::Loaded, false, false);
    let mut live = fresh();
    assert!(live.save_field().is_none());
    let mut prior = Vec::<Deck>::new();
    for tick in 1..=540 {
        let row = live.step(&[]).unwrap();
        for resumed in &mut prior {
            let other = resumed.step(&[]).unwrap();
            assert_eq!(row[..23], other[..23]);
            assert_eq!(row[25..], other[25..]);
            assert!(live.same_state(resumed));
            assert_eq!(live.surface(), resumed.surface());
        }
        if [132, 300, 420].contains(&tick) {
            let bytes = live.save_field().unwrap();
            let mut next = fresh();
            let mut bad = bytes.clone();
            bad[7] ^= 1;
            assert_eq!(next.load_field(&bad), None);
            assert_eq!(next.load_field(&bytes[..bytes.len() / 2]), None);
            assert_eq!(next.load_field(&bytes), Some(tick));
            assert_eq!(next.load_field(&bytes), None);
            assert_eq!(next.save_field().unwrap(), bytes);
            assert!(live.same_state(&next));
            assert!(next.forces().is_empty());
            assert!(deck("mine:oak", true, Support::Loaded, false, false)
                .load_field(&bytes)
                .is_none());
            assert!(deck("mine:pine", true, Support::Loaded, false, true)
                .load_field(&bytes)
                .is_none());
            prior.push(next);
        }
    }
}
