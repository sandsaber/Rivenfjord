use voxel_core::destruction::landing::{landing, Landing, MAX_JOINTS};

const SIZE: [f64; 3] = [8., 1., 2.];
const SEAMS: [[f64; 2]; 3] = [[-2., 1.], [0., 1.], [2., 1.]];

fn span(speed: f64, bearings: [f64; 2]) -> Landing {
    landing(2, SIZE, 10400., bearings, [speed, 0.], &SEAMS).unwrap()
}

#[test]
fn one_budget_for_arrest_rebound_and_partial_braking() {
    let hit = |after| landing(2, SIZE, 10400., [-3., 3.], [4., after], &SEAMS).unwrap();
    let full = hit(0.);
    assert_eq!(full.work_j, 83200.);
    assert_eq!(full.work_j, hit(-4.).work_j);
    assert_eq!(hit(2.).work_j, full.work_j * 0.75);
    assert_eq!(hit(5.).work_j, 0.);
    for speed in [-3., 0., 0.5] {
        assert_eq!(span(speed, [-3., 3.]).failed, None);
    }
    assert_eq!(full.reactions_n, [332800., 332800.]);
    assert_eq!(full.moments_nm, [166400., 332800., 166400.]);
    assert_eq!(full.failed, Some(1));
}

#[test]
fn overhangs_reverse_the_moment_and_offset_bearings_preserve_balance() {
    let short = span(6., [-2., 2.]);
    assert_eq!(short.moments_nm[1], 0.);
    assert_eq!(short.moments_nm[0], -short.work_j / 0.125 / 4.);
    assert_eq!(short.failed, Some(0));
    let offset = span(6., [-1., 3.]);
    let [a, b] = offset.reactions_n;
    assert_eq!(a, 3. * b);
    assert_eq!(a + b, offset.work_j / 0.125);
}

#[test]
fn area_and_material_change_the_first_failed_bond() {
    let hit = |material, joints: &[[f64; 2]]| {
        landing(material, SIZE, 10400., [-3., 3.], [2.6, 0.], joints).unwrap()
    };
    assert_eq!(hit(2, &SEAMS).failed, None);
    assert_eq!(hit(3, &SEAMS).failed, Some(1));
    let mut damaged = SEAMS;
    damaged[0][1] = 0.15;
    assert_eq!(hit(2, &damaged).failed, Some(0));
    assert_eq!(hit(2, &SEAMS).failed, None);
}

#[test]
fn invalid_geometry_or_nonfinite_motion_never_breaks_a_joint() {
    for s in [
        &[][..],
        &[[0., 0.]],
        &[[0., 1.1]],
        &[[4., 1.]],
        &[[0., 1.], [0., 1.]],
        &[[0., 1.]; MAX_JOINTS + 1],
    ] {
        assert!(landing(2, SIZE, 1., [-3., 3.], [1., 0.], s).is_err());
    }
    for bed in [[0., 1.], [-5., 1.], [-1., -0.1], [f64::NAN, 1.]] {
        assert!(landing(2, SIZE, 1., bed, [1., 0.], &SEAMS).is_err());
    }
    assert!(landing(1, SIZE, 1., [-3., 3.], [1., 0.], &SEAMS).is_err());
    assert!(landing(3, SIZE, 1., [-3., 3.], [f64::NAN, 0.], &SEAMS).is_err());
}
