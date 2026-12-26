use voxel_core::destruction::stress::{bearing_loads, span_response, Bearing, Load, Seat};
use voxel_core::math::Vector3f as V;

fn load(kg: f32, x: f32) -> Load {
    Load {
        kg,
        point: V::new(x, 0., 0.),
    }
}
fn bearing(support: usize, member: usize, x: f32) -> Bearing {
    Bearing {
        support,
        member,
        point: V::new(x, 0., 0.),
        area: 1.,
    }
}

#[test]
fn beam_transmits_the_combined_moment_and_clamps_outside_the_span() {
    let mut beam = [load(10., -2.), load(10., 2.), load(40., 0.), load(60., 1.)];
    let mut cuts = [bearing(0, 2, -2.), bearing(1, 2, 2.), bearing(2, 3, 1.)];
    let a = bearing_loads(&beam, &cuts).unwrap();
    assert_eq!(a[2], load(60., 1.));
    assert_eq!(a[0], load(35., -2.));
    assert_eq!(a[1], load(65., 2.));
    cuts.reverse();
    assert_eq!(a, bearing_loads(&beam, &cuts).unwrap());
    beam[2].point.x = 6.;
    let outside = bearing_loads(&beam, &cuts).unwrap();
    assert_eq!((outside[0].kg, outside[1].kg), (0., 100.));
}

#[test]
fn arch_reacts_to_losing_one_spring_without_doubling_the_load() {
    let bodies = [load(20., -3.), load(20., 3.), load(100., 0.)];
    let bed = [bearing(0, 2, -3.), bearing(1, 2, 3.)];
    let initial = bearing_loads(&bodies, &bed).unwrap();
    assert_eq!((initial[0].kg, initial[1].kg), (50., 50.));
    let lost = bearing_loads(&bodies, &bed[..1]).unwrap();
    assert_eq!(lost[0], load(100., -3.));
    assert_eq!(lost[1].kg, 0.);
    let unloaded = bearing_loads(&[bodies[0], load(0., 3.), bodies[2]], &bed).unwrap();
    assert_eq!(lost, unloaded);
    assert!(bearing_loads(&bodies, &[bed[0], bearing(2, 0, 0.)]).is_err());
    assert!(bearing_loads(&bodies, &[bearing(3, 2, 1.)]).is_err());
    assert!(bearing_loads(&bodies, &[bearing(0, 2, f32::NAN)]).is_err());
}

#[test]
fn coincident_bearings_use_area_and_many_feet_conserve_mass() {
    let mut legs = [bearing(0, 3, -1.), bearing(1, 3, -1.), bearing(2, 3, -1.)];
    legs[0].area = 2.;
    let bodies = [load(10., 0.), load(10., 0.), load(10., 0.), load(400., 0.)];
    let result = bearing_loads(&bodies, &legs).unwrap();
    assert_eq!(
        (result[0].kg, result[1].kg, result[2].kg),
        (200., 100., 100.)
    );
    legs[1].point = V::new(1., 0., 1.);
    legs[2].point = V::new(1., 0., -1.);
    let result = bearing_loads(&bodies, &legs).unwrap();
    assert_eq!(result.iter().map(|b| b.kg).sum::<f32>(), 400.);
    assert_eq!(result[0].kg, 200.);
}

/// How far the reactions of a floor act from its load, in metres.
fn imbalance(seats: &[(f32, f32, f32)], at: (f32, f32)) -> (f64, Vec<f32>) {
    let mut bodies = vec![Load {
        kg: 10_000.,
        point: V::new(at.0, 0., at.1),
    }];
    let mut contacts = Vec::new();
    for (i, &(x, z, area)) in seats.iter().enumerate() {
        let point = V::new(x, 0., z);
        bodies.push(Load { kg: 1., point });
        contacts.push(Bearing {
            support: i + 1,
            member: 0,
            point,
            area,
        });
    }
    let result = bearing_loads(&bodies, &contacts).unwrap();
    let kg: Vec<f32> = result[1..].iter().map(|l| l.kg).collect();
    let moment = |f: &dyn Fn(&(f32, f32, f32)) -> f32| -> f64 {
        kg.iter()
            .zip(seats)
            .map(|(&kg, seat)| f64::from(kg) * f64::from(f(seat)))
            .sum::<f64>()
            / 10_000.
    };
    let x = moment(&|s| s.0) - f64::from(at.0);
    let z = moment(&|s| s.1) - f64::from(at.1);
    (x.hypot(z), kg)
}

#[test]
fn three_and_four_seats_carry_the_load_where_it_stands() {
    let tripod = [(-3., -3., 0.5), (3., -3., 0.5), (0., 3., 0.5)];
    let table = [
        (-3., -3., 0.5),
        (3., -3., 0.5),
        (-3., 3., 0.5),
        (3., 3., 0.05),
    ];
    let row = [(-3., 0., 0.5), (-1., 0., 0.2), (2., 0., 0.5), (3., 0., 0.1)];
    for i in -28..=28 {
        for j in -28..=28 {
            let at = (i as f32 * 0.1, j as f32 * 0.1);
            if at.1 < 2.8 - at.0.abs() * 2. {
                let (off, kg) = imbalance(&tripod, at);
                assert!(off < 1e-3, "three seats at {at:?}: {off} m, {kg:?}");
            }
            let (off, kg) = imbalance(&table, at);
            assert!(off < 1e-3, "four seats at {at:?}: {off} m, {kg:?}");
        }
        let at = (i as f32 * 0.1, 0.);
        let (off, kg) = imbalance(&row, at);
        assert!(off < 1e-3, "seats in a row at {at:?}: {off} m, {kg:?}");
    }
    // Outside the footprint nothing balances: the nearest edge takes all.
    let (_, kg) = imbalance(&table, (-5., -3.));
    assert!((kg[0] - 10_000.).abs() < 1., "{kg:?}");
}

#[test]
fn a_nearly_destroyed_seat_gives_its_load_to_the_others() {
    let seat = |area| {
        [
            (-3., -3., 0.5),
            (3., -3., 0.5),
            (-3., 3., 0.5),
            (3., 3., area),
        ]
    };
    let share = |area| imbalance(&seat(area), (0., 0.)).1[3];
    assert!((share(0.5) - 2500.).abs() < 1.);
    assert!((share(0.05) - 769.2).abs() < 1., "{}", share(0.05));
    // Both reactions of a diagonal fall together, and never jump.
    let mut before = share(0.5);
    for step in 1..200 {
        let now = share(0.5 * (1. - step as f32 / 200.));
        assert!(
            now <= before + 0.5 && before - now < 200.,
            "{before} to {now}"
        );
        before = now;
    }
}

use std::sync::Arc;
use voxel_core::destruction::{
    source::SourceMesh,
    support::SupportConfig,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
#[path = "destruction/fixture.rs"]
mod fixture;

fn pier() -> Volume {
    let source = Arc::new(SourceMesh::new(fixture::cube(V::new(2., 2., 1.))).unwrap());
    Arc::new(Blueprint::prepare(source, 0.25, 2, false, 41).unwrap()).instance(Mode::Smooth)
}

fn notch(x: f32) -> Volume {
    let mut v = pier();
    v.edit(
        V::new(x, 0., 0.),
        Brush::Box(V::new(0.5, 0.55, 1.5)),
        Operation::Cut,
    )
    .unwrap();
    v
}

#[test]
fn same_area_edge_notch_fails_while_the_central_opening_holds() {
    let mut middle = notch(0.);
    let side = notch(1.5);
    assert_eq!(middle.solid_count(), side.solid_count());
    let weight = load(620_000., 0.);
    let report = |p: &Volume| p.section_stress(1, 1600., weight).unwrap();
    let a = report(&middle);
    let b = report(&side);
    assert_eq!(a.compression, b.compression);
    assert!(a.ratio < 1. && b.ratio > 1., "{a:?} {b:?}");
    assert!(a.moment_nm < 0.01 && b.direction.x > 0.99);
    assert!(middle
        .fracture_section(1, 1600., weight, 24, 1, None)
        .unwrap()
        .is_empty());
    let mirrored = report(&notch(-1.5));
    assert_eq!(b.ratio, mirrored.ratio);
    assert!(mirrored.direction.x < -0.99);
    assert_eq!(report(&pier()).ratio, 0.);
}

#[test]
fn matter_built_beside_a_notch_does_not_hide_it() {
    let weight = load(620_000., 0.);
    let mut v = notch(1.5);
    let cut = v.section_stress(1, 1600., weight).unwrap();
    // A buttress in front brings back as many cells as the notch took.
    v.edit(
        V::new(0., 0., 1.25),
        Brush::Box(V::new(2., 1.5, 0.25)),
        Operation::Build(1),
    )
    .unwrap();
    assert!(v.solid_count() >= pier().solid_count());
    let built = v.section_stress(1, 1600., weight).unwrap();
    assert!(
        built.ratio > 0. && built.ratio < cut.ratio,
        "{built:?} against {cut:?}"
    );
    assert!(v.load_ratio(1600., 200_000., 620_000.).unwrap() > 0.);
    // The same cells put back do repair it.
    v.edit(V::zero(), Brush::Sphere(5.), Operation::Restore)
        .unwrap();
    assert_eq!(v.section_stress(1, 1600., weight).unwrap().ratio, 0.);
}

#[test]
fn delayed_failure_rechecks_repairs_and_does_not_break_an_unloaded_pier() {
    let mut v = notch(1.5);
    let weight = load(620_000., 0.);
    assert!(v.section_stress(1, 1600., weight).unwrap().ratio > 1.);
    assert!(v
        .fracture_section(1, 1600., load(0., 0.), 84, 1, None)
        .unwrap()
        .is_empty());
    v.edit(V::zero(), Brush::Sphere(5.), Operation::Restore)
        .unwrap();
    assert!(v.matches_source());
    assert!(v
        .fracture_section(1, 1600., weight, 84, 1, None)
        .unwrap()
        .is_empty());
    assert!(v.section_stress(1, 1600., load(1., f32::NAN)).is_err());
}

#[test]
fn repeatable_staggered_fault_severs_the_neck_and_preserves_every_sample() {
    let v = notch(1.5);
    let break_at = |mut p: Volume, seed| {
        let chips = p
            .fracture_section(1, 1600., load(620_000., 0.), seed, 4, None)
            .unwrap();
        assert!(!chips.is_empty());
        let delta = p.delta();
        let top = p.detach(&[], SupportConfig::default()).unwrap();
        assert_eq!(top.len(), 1);
        assert!(p.solid_count() > 0);
        let count = p.solid_count()
            + top[0].solid_count()
            + chips.iter().map(Volume::solid_count).sum::<usize>();
        assert_eq!(count, v.solid_count());
        delta
    };
    let a = break_at(v.clone(), 731);
    assert_eq!(a, break_at(pier().fork_delta(&v.delta()).unwrap(), 731));
    assert_ne!(a, break_at(v.clone(), 1729));
}

#[test]
fn lateral_strike_follows_the_seed_material_and_hit_point() {
    let v = pier();
    let strike = |mut body: Volume, seed, x, material| {
        let p = V::new(x, 0., -1.);
        let chips = body
            .patterned_impact(
                p,
                p + V::new(0., 0., 1.5),
                0.88,
                4,
                4,
                None,
                Some((seed, material)),
            )
            .unwrap();
        assert_eq!(chips.len(), 4);
        assert_eq!(
            chips.iter().map(Volume::solid_count).sum::<usize>() + body.solid_count(),
            v.solid_count()
        );
        body.delta()
    };
    let a = strike(v.clone(), 731, 0., 1);
    assert_eq!(a, strike(v.fork_delta(&v.delta()).unwrap(), 731, 0., 1));
    assert_ne!(a, strike(v.clone(), 732, 0., 1));
    assert_ne!(a, strike(v.clone(), 731, 0.5, 1));
    assert_ne!(a, strike(v.clone(), 731, 0., 2));
}

#[test]
fn moving_weight_balances_each_seat_until_the_weaker_joint_breaks() {
    let bed = [-5., 5.].map(|x| Seat {
        point: load(0., x).point,
        area: 2.,
        capacity_pa: 1_600_000.,
    });
    let mut damaged = bed;
    damaged[1].area = 0.55;
    let mut first = None;
    for step in 0..=100 {
        let x = step as f32 * 0.1 - 5.;
        let loads = [load(160000., 0.), load(8000., 0.), load(10000., x)];
        let control = span_response(bed, &loads).unwrap();
        let actual = span_response(damaged, &loads).unwrap();
        let [a, b] = actual.forces_n;
        assert!((a + b - 178000. * 9.81).abs() < 1e-6);
        assert!((b * 10. - (178000. * 5. + 10000. * f64::from(x)) * 9.81).abs() < 0.1);
        assert!((b - control.forces_n[1]).abs() < 0.1);
        assert_eq!(control.overloaded, [false, false]);
        if actual.overloaded[1] {
            first.get_or_insert(step);
            assert!((actual.unbalanced_nm - b * 10.).abs() < 0.1);
        } else {
            assert_eq!(actual.unbalanced_nm, 0.);
        }
    }
    assert_eq!(first, Some(58));
}

#[test]
fn centroid_shift_rotated_axis_and_no_tension() {
    let bed = [0., 4.].map(|z| Seat {
        point: V::new(1., 2., z),
        area: 1.,
        capacity_pa: 1e6,
    });
    let weight = Load {
        kg: 100.,
        point: V::new(1., 3., 2.),
    };
    let mut wider = bed;
    wider[1].point.z = 5.;
    let intact = span_response(bed, &[weight]).unwrap();
    let moved = span_response(wider, &[weight]).unwrap();
    assert!((moved.forces_n[0] - 60. * 9.81).abs() < 1e-5);
    assert!(moved.forces_n[0] > intact.forces_n[0]);
    let beyond = span_response(
        bed,
        &[Load {
            point: V::new(1., 3., 6.),
            ..weight
        }],
    )
    .unwrap();
    assert_eq!(beyond.forces_n[0], 0.);
    assert!((beyond.unbalanced_nm - 1962.).abs() < 1e-6);
    assert!(span_response([bed[0]; 2], &[weight]).is_err());
    assert!(span_response(bed, &[]).is_err());
    assert!(span_response(bed, &[load(-1., 1.)]).is_err());
    assert!(span_response(bed, &[load(1., f32::NAN)]).is_err());
    for bad in [0., -1., f32::NAN, f32::INFINITY] {
        assert!(span_response(
            [
                Seat {
                    area: bad,
                    ..bed[0]
                },
                bed[1]
            ],
            &[weight]
        )
        .is_err());
        assert!(span_response(
            [
                Seat {
                    capacity_pa: bad,
                    ..bed[0]
                },
                bed[1]
            ],
            &[weight]
        )
        .is_err());
    }
}
