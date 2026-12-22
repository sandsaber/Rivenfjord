#[path = "destruction/fixture.rs"]
mod fixture;

use voxel_core::destruction::{
    service::Templates,
    volume::{Brush, Mode, Operation, Volume},
};
use voxel_core::math::Vector3f as V;

fn gallery(depth: f32) -> Volume {
    Templates::default()
        .prepare(fixture::cube(V::new(4., depth * 0.5, 1.)), 0.125, 3, false)
        .unwrap()
        .0
        .instance(Mode::Cubes)
}

#[test]
fn uniform_load_matches_the_propped_and_free_cantilever() {
    let v = gallery(1.);
    let free = v.beam_stress(2, &[], &[]).unwrap();
    let weight = 8. * 2. * 650. * 9.81;
    assert!((free.root_n - weight).abs() < 0.01);
    assert!((free.root_nm - weight * 4.).abs() < 0.01);
    assert_eq!(free.peak, 0);
    assert!((f64::from(free.ratios[0]) - weight * 4. * 3. / 700000.).abs() < 1e-5);
    let supported = v.beam_stress(2, &[4.], &[]).unwrap();
    assert!((supported.props_n[0] / weight - 0.375).abs() < 0.0001);
    assert!((supported.root_nm / (8. * weight) - 0.125).abs() < 0.0001);
    assert!(supported.ratios[supported.peak] < 1. && free.ratios[0] > 1.);
    let thick = gallery(2.).beam_stress(2, &[], &[]).unwrap();
    assert!((thick.ratios[0] * 2. - free.ratios[0]).abs() < 1e-5);
    assert!(thick.ratios[0] < 1.);
}

#[test]
fn props_can_lift_off_and_reordering_does_not_change_equilibrium() {
    let v = gallery(1.);
    let p = 1_000_000.;
    let loads = [(4., p)];
    let a = v.beam_stress(2, &[-4. / 3., 4. / 3.], &loads).unwrap();
    let b = v.beam_stress(2, &[4. / 3., -4. / 3.], &loads).unwrap();
    let c = v.beam_stress(2, &[4. / 3.], &loads).unwrap();
    assert_eq!(a.props_n[0], 0.);
    assert!(a.root_n < 0.);
    assert_eq!(a.ratios, b.ratios);
    assert_eq!(a.ratios, c.ratios);
    assert!((a.props_n[1] - b.props_n[0]).abs() < 1e-6);
    let unloaded = v.beam_stress(2, &[4. / 3.], &[]).unwrap();
    assert!(((a.props_n[1] - unloaded.props_n[0]) / (p * 9.81) - 1.75).abs() < 0.001);
    assert!((a.root_n + a.props_n[1] - a.mass_kg * 9.81).abs() < 1e-6);
    assert!(
        (a.root_nm + a.props_n[1] * 16. / 3. - (p * 8. + unloaded.mass_kg * 4.) * 9.81).abs()
            < 1e-6
    );
}

#[test]
fn a_local_notch_moves_peak_and_repairs_restore_reactions() {
    let mut v = gallery(1.);
    let before = v.beam_stress(2, &[3.5], &[]).unwrap();
    let at = V::new(0., 0.25, 0.);
    let notch = || Brush::Box(V::new(0.25, 0.375, 2.));
    v.edit(at, notch(), Operation::Cut).unwrap();
    let cut = v.beam_stress(2, &[3.5], &[]).unwrap();
    assert!(cut.ratios[cut.peak] > before.ratios[before.peak]);
    assert!((cut.first_x + cut.pitch * cut.peak as f64).abs() < 0.4);
    assert_ne!(cut.props_n, before.props_n);
    v.edit(at, notch(), Operation::Restore).unwrap();
    assert_eq!(v.beam_stress(2, &[3.5], &[]).unwrap().ratios, before.ratios);
    v.edit(V::zero(), Brush::Box(V::new(0.5, 2., 2.)), Operation::Cut)
        .unwrap();
    assert!(v.beam_stress(2, &[], &[]).is_err());
}

#[test]
fn rejects_missing_clamp_duplicate_props_and_invalid_loads() {
    let mut v = gallery(1.);
    for props in [
        vec![0., 0.],
        vec![0., 1., 2.],
        vec![f64::NAN],
        vec![-4.],
        vec![4.1],
    ] {
        assert!(v.beam_stress(2, &props, &[]).is_err());
    }
    for load in [(f64::NAN, 0.), (0., -1.), (5., 1.), (0., f64::INFINITY)] {
        assert!(v.beam_stress(2, &[], &[load]).is_err());
    }
    v.edit(
        V::new(-4., 0., 0.),
        Brush::Box(V::new(0.5, 2., 2.)),
        Operation::Cut,
    )
    .unwrap();
    assert!(v.beam_stress(2, &[], &[]).is_err());
}
