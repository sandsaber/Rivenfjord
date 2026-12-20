use voxel_core::destruction::stress::{bearing_loads, Bearing, Load};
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
