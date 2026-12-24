#[path = "destruction/fixture.rs"]
mod fixture;

use std::sync::Arc;
use voxel_core::{
    destruction::{
        catalogue::Catalogue,
        service::Templates,
        timber::{Beam, Condition},
        volume::Blueprint,
    },
    math::Vector3f as V,
};

const PACK: &str = include_str!("../../demo/mine/timber.json");

fn stock(extent: V) -> Arc<Blueprint> {
    Templates::default()
        .prepare(fixture::cube(extent), 0.125, 0, false)
        .unwrap()
        .0
}

#[test]
fn profiles_are_data_and_directional_limits_are_independent_of_finish() {
    let base = stock(V::new(2., 0.125, 0.125));
    let thick = stock(V::new(2., 0.25, 0.125));
    let pack = Catalogue::compile(PACK).unwrap();
    assert!(Beam::new(&base, pack.clone(), "mine:slate", 0).is_err());
    assert!(Beam::new(&base, pack.clone(), "mine:pine", 3).is_err());
    for (key, mass, dry, wet, across) in [
        ("mine:pine", 120., 3e6, 2.25e6, 1.2e6),
        ("mine:oak", 180., 5e6, 4e6, 2e6),
    ] {
        let mut b = Beam::new(&base, pack.clone(), key, 0).unwrap();
        let initial = b.capacity(false).unwrap();
        assert_eq!(initial.mass_kg, mass);
        assert_eq!(initial.strength_pa, dry);
        assert!((initial.failure_n - dry / 384.).abs() < 1e-8);
        assert_eq!(
            Beam::new(&thick, pack.clone(), key, 0)
                .unwrap()
                .capacity(false)
                .unwrap()
                .failure_n,
            initial.failure_n * 4.
        );
        assert!(
            (b.capacity(true).unwrap().failure_n - initial.failure_n + mass * 9.81 / 2.).abs()
                < 1e-8
        );
        b.set_condition(Condition {
            finish: 9,
            ..Default::default()
        })
        .unwrap();
        assert_eq!(b.capacity(false).unwrap(), initial);
        b.set_condition(Condition {
            wet: true,
            ..b.condition()
        })
        .unwrap();
        assert_eq!(b.capacity(false).unwrap().strength_pa, wet);
        assert_eq!(b.capacity(false).unwrap().mass_kg, mass * 1.2);
        b.set_condition(Condition {
            damage_pct: 25,
            ..b.condition()
        })
        .unwrap();
        assert_eq!(b.capacity(false).unwrap().strength_pa, wet * 0.75);
        assert!(b
            .set_condition(Condition {
                damage_pct: 101,
                ..b.condition()
            })
            .is_err());
        assert_eq!(b.condition().damage_pct, 25);
        assert!(!b.apply_load(0., true).unwrap());
        for axis in [1, 2] {
            let other = Beam::new(&base, pack.clone(), key, axis)
                .unwrap()
                .capacity(false)
                .unwrap();
            assert_eq!(other.mass_kg, initial.mass_kg);
            assert_eq!(other.strength_pa, across);
        }
    }
    let renamed = Catalogue::compile(
        &PACK
            .replace("mine:pine", "test:plank")
            .replace("3000000", "6000000"),
    )
    .unwrap();
    let b = Beam::new(&base, renamed, "test:plank", 0).unwrap();
    assert_eq!(b.capacity(false).unwrap().strength_pa, 6e6);
}

#[test]
fn round_trip_preserves_grain_and_fragment_ownership() {
    let base = stock(V::new(1., 0.625, 0.75));
    let pack = Catalogue::compile(PACK).unwrap();
    let changed = Catalogue::compile(&PACK.replace("3000000", "4000000")).unwrap();
    for key in ["mine:pine", "mine:oak"] {
        let mut b = Beam::new(&base, pack.clone(), key, 1).unwrap();
        b.set_condition(Condition {
            finish: 3,
            wet: true,
            damage_pct: 20,
        })
        .unwrap();
        let original = b.parts()[0].clone();
        let count = original.solid_count();
        let intact = b.save().unwrap();
        let mut b = Beam::restore(&base, pack.clone(), &intact).unwrap();
        assert_eq!(b.save().unwrap(), intact);
        let limit = b.capacity(true).unwrap().failure_n;
        assert!(b.apply_load(f64::NAN, true).is_err());
        assert!(!b.apply_load(limit - 0.01, true).unwrap());
        assert!(b.apply_load(limit, true).unwrap());
        assert!(!b.apply_load(limit * 2., true).unwrap());
        let mut saved = b.save().unwrap();
        assert!(Beam::restore(&base, changed.clone(), &saved).is_err());
        let r = Beam::restore(&base, pack.clone(), &saved).unwrap();
        assert_eq!(r.axis(), 1);
        assert_eq!(r.key(), key);
        assert_eq!(r.condition(), b.condition());
        assert_eq!(r.parts().len(), 2);
        assert_eq!(r.save().unwrap(), saved);
        for (i, p) in r.parts().iter().enumerate() {
            assert_eq!(p.solid_count(), count / 2);
            let strike = |mut v: voxel_core::destruction::volume::Volume| {
                let at = V::new(i as f32 - 0.5, 0., 0.);
                let chips = v
                    .patterned_impact(at, at, 0.4, 2, 1, None, Some((523, pack.id(key).unwrap())))
                    .unwrap();
                assert!(!chips.is_empty());
                let mut removed = std::collections::BTreeSet::new();
                for chip in chips {
                    let cells = voxel_core::math::Box3i::from_min_max(
                        voxel_core::math::Vector3i::zero(),
                        chip.size(),
                    );
                    for cell in cells.iter_cells_zxy() {
                        if chip.signed_sample(cell).unwrap() < 0 {
                            let xyz = (chip.origin() - base.origin()) / base.pitch();
                            assert!(removed.insert([
                                cell.x + xyz.x as i32,
                                cell.y + xyz.y as i32,
                                cell.z + xyz.z as i32
                            ]));
                        }
                    }
                }
                (removed, v.delta())
            };
            let restored_hit = strike(p.clone());
            assert_eq!(restored_hit, strike(b.parts()[i].clone()));
            assert_eq!(restored_hit.0, strike(original.clone()).0);
        }
        saved[5] ^= 1;
        assert!(Beam::restore(&base, pack.clone(), &saved).is_err());
    }
}

#[test]
fn reject_invalid_profiles_and_odd_spans() {
    for (old, new) in [
        ("3000000", "0"),
        ("1200000", "3200000"),
        ("75,", "101,"),
        ("120}", "90}"),
        ("schema\": 2", "schema\": 1"),
    ] {
        assert!(Catalogue::compile(&PACK.replace(old, new)).is_err());
    }
    let pack = Catalogue::compile(PACK).unwrap();
    assert!(Beam::new(&stock(V::new(1.0625, 0.125, 0.125)), pack, "mine:pine", 0).is_err());
}

#[test]
fn protocol_point_load_without_self_weight() {
    let pack = Catalogue::compile(PACK).unwrap();
    for (depth, expected) in [(0.2, 750_000.), (0.4, 187_500.)] {
        let base = Templates::default()
            .prepare(fixture::cube(V::new(1., depth / 2., 0.05)), 0.05, 0, false)
            .unwrap()
            .0;
        let beam = Beam::new(&base, pack.clone(), "mine:pine", 0).unwrap();
        let c = beam.capacity(false).unwrap();
        let stress = c.strength_pa * 1000. / c.failure_n;
        assert!((stress / expected - 1.).abs() <= 1e-4);
    }
}

#[test]
fn rotating_grain_changes_the_rim_of_the_same_strike() {
    let base = stock(V::new(1., 0.625, 0.75));
    let pack = Catalogue::compile(PACK).unwrap();
    for key in ["mine:pine", "mine:oak"] {
        let impact = |axis| {
            let beam = Beam::new(&base, pack.clone(), key, axis).unwrap();
            let mut field = beam.parts()[0].clone();
            field
                .patterned_impact(
                    V::zero(),
                    V::zero(),
                    0.55,
                    2,
                    1,
                    None,
                    Some((523, pack.id(key).unwrap())),
                )
                .unwrap();
            field.delta()
        };
        assert_ne!(impact(0), impact(1));
    }
}
