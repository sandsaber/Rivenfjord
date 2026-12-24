//! Separate leakage, overtopping and diversion at a two-route section.
use voxel_core::destruction::flood::grid_step;

#[derive(Default)]
struct Crossing {
    through: i64,
    over: i64,
    bypass: i64,
}

fn run(crest: f32, bypass: bool) -> Crossing {
    // The two vertical drifts share the first and last rows only.
    let mut field = vec![0.0; 3 * 9 * 4];
    for row in 1..8 {
        field[4 * (3 * row + 1)] = -1.;
    }
    let cut = 4 * (3 * 4);
    if crest < 0. {
        field[cut] = -1.;
    } else {
        field[cut + 1] = crest;
    }
    if !bypass {
        field[cut + 8] = -1.;
    }
    let mut water = vec![0; 27];
    water[0] = 2_000_000;
    let mut net = Crossing::default();
    for _ in 0..600 {
        let step = grid_step(3, 0.5, &water, &field, 1.0 / 60.0).unwrap();
        net.through += step.flux[cut + 3];
        net.over += step.flux[cut + 1] - step.flux[cut + 3];
        net.bypass += step.flux[cut + 9];
        field = step.field;
        water = step.water;
        assert_eq!(water.iter().sum::<i64>(), 2_000_000);
        assert_eq!(
            water[15..].iter().sum::<i64>(),
            net.through + net.over + net.bypass
        );
    }
    net
}

#[test]
fn no_credit_for_the_other_branch_or_an_overflow() {
    // A solid wall, a tall porous bank and a low bank at the same location.
    let closed = run(-1., false);
    assert_eq!((closed.through, closed.over, closed.bypass), (0, 0, 0));
    let detour = run(-1., true);
    assert!(detour.bypass > 0);
    assert_eq!((detour.through, detour.over), (0, 0));
    let porous = run(10., false);
    assert!(porous.through > 0);
    assert_eq!((porous.over, porous.bypass), (0, 0));
    let low = run(0.05, false);
    assert!(low.through > 0 && low.over > 0);
    assert_eq!(low.bypass, 0);
}
