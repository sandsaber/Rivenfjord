#[path = "destruction/fixture.rs"]
mod fixture;

use voxel_core::destruction::{
    flood::transfer_ml,
    service::Templates,
    volume::{Brush, Mode, Operation, Volume},
};
use voxel_core::math::Vector3f as V;

fn pane() -> Volume {
    Templates::default()
        .prepare(fixture::cube(V::new(2., 2., 0.25)), 0.125, 1, false)
        .unwrap()
        .0
        .instance(Mode::Smooth)
}

#[test]
fn blind_holes_and_repairs_block_the_column() {
    let mut glass = pane();
    assert!(glass.breach_rows(2.).unwrap().is_empty());
    let hole = || Brush::Box(V::new(0.25, 0.25, 0.18));
    for (x, z) in [(1., 0.25), (-1., -0.25)] {
        assert!(
            glass
                .edit(V::new(x, 0., z), hole(), Operation::Cut)
                .unwrap()
                > 0
        );
    }
    assert!(glass.breach_rows(2.).unwrap().is_empty());
    let tool = || Brush::Box(V::new(0.25, 0.25, 0.6));
    glass.edit(V::zero(), tool(), Operation::Cut).unwrap();
    let rows = glass.breach_rows(2.).unwrap();
    assert!(!rows.is_empty());
    assert_eq!(transfer_ml(&rows, [1., 1.], [1_000_000, 0], 1.), Some(0));
    assert!(transfer_ml(&rows, [1., 1.], [3_000_000, 0], 1.).unwrap() > 0);
    glass.edit(V::zero(), tool(), Operation::Restore).unwrap();
    assert!(glass.breach_rows(2.).unwrap().is_empty());
}

#[test]
fn pressure_reverses_and_large_steps_stop_at_the_sill_or_equilibrium() {
    let opening = [V::new(7., 2., 2.)];
    assert_eq!(
        transfer_ml(&opening, [1., 1.], [10_000_000, 0], 100.),
        Some(3_000_000)
    );
    assert_eq!(
        transfer_ml(&opening, [1., 1.], [0, 10_000_000], 100.),
        Some(-3_000_000)
    );
    let floor = [V::new(0., 2., 2.)];
    assert_eq!(
        transfer_ml(&floor, [1., 1.], [7_000_000, 3_000_000], 100.),
        Some(2_000_000)
    );
    assert_eq!(
        transfer_ml(&floor, [2., 1.], [6_000_000, 0], 100.),
        Some(2_000_000)
    );
    assert_eq!(
        transfer_ml(&floor, [2., 1.], [4_000_000, 2_000_000], 1.),
        Some(0)
    );
    assert!(transfer_ml(&floor, [1., 0.], [8, 2], 1.).is_none());
    assert!(transfer_ml(&floor, [1., 1.], [-1, 2], 1.).is_none());
    assert!(transfer_ml(&[opening[0], opening[0]], [1., 1.], [5, 4], 1.).is_none());
    assert!(transfer_ml(&floor, [1., 1.], [1, 2], f64::NAN).is_none());
}

#[test]
fn shards_keep_glass_and_reloaded_opening_transfers_identical_water() {
    let mut glass = pane();
    let old = glass.clone();
    let pieces = glass
        .patterned_impact(
            V::new(0., 0., 0.25),
            V::new(0., 0., -0.25),
            1.,
            12,
            4,
            None,
            Some((731, 6)),
        )
        .unwrap();
    assert_eq!(pieces.len(), 12);
    // Each wedge reaches from the centre to the outer ring. An ordinary
    // oblique split can make twelve pieces without satisfying either bound.
    for shard in &pieces {
        let mut min_r2 = f32::INFINITY;
        let mut max_r2 = 0.0_f32;
        for p in voxel_core::math::Box3i::new(voxel_core::math::Vector3i::zero(), shard.size())
            .iter_cells_zxy()
        {
            if shard.signed_sample(p).is_some_and(|s| s < 0) {
                let v = shard.origin()
                    + voxel_core::math::conv::vec3i_to_vec3f(p) * shard.blueprint().pitch();
                let r2 = v.x * v.x + v.y * v.y;
                min_r2 = min_r2.min(r2);
                max_r2 = max_r2.max(r2);
            }
        }
        assert!(min_r2 < 0.09 && max_r2 > 0.49);
    }
    assert_eq!(
        old.solid_count(),
        glass.solid_count() + pieces.iter().map(Volume::solid_count).sum::<usize>()
    );
    let rows = glass.breach_rows(2.).unwrap();
    assert!(rows.len() > 8);
    let reload = old.fork_delta(&glass.delta()).unwrap();
    let loaded = reload.breach_rows(2.).unwrap();
    assert_eq!(rows, loaded);
    let mut water = [27_000_000, 0];
    for _ in 0..600 {
        let step = |r: &[V]| transfer_ml(r, [9., 9.], water, 1. / 60.).unwrap();
        let delta = step(&rows);
        assert!(delta >= 0);
        assert_eq!(step(&loaded), delta);
        water[0] -= delta;
        water[1] += delta;
        assert!(water[0] >= water[1]);
        assert_eq!(water.iter().sum::<i64>(), 27_000_000);
    }
    assert!(water[1] > 0);
}
