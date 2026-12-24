//! Short independent controls for storage and front tracking. Prescribe
//! the same dry collapse in both wet arms to isolate displacement.
use voxel_core::{
    destruction::{
        flood,
        grains::{Grid, GRAVEL, SAND},
    },
    math::Box3i,
};
fn main() {
    println!("case,tick,initial_bed_mm,initial_head_mm,water_ml,grains,water_front_cell,grain_front_cell,gate_ml,pore_ml,bed_profile_mm");
    for (name, void, pass) in [
        ("clear", 1f32, 1.),
        ("dry", 0.4, 0.),
        ("loose", 0.4, 0.16),
        ("dense", 0.25, 0.035),
    ] {
        let mut grid = Grid::new(32, 4407, false).unwrap();
        let stocked = name != "clear";
        if stocked {
            for y in 0..8 {
                assert!(grid.fill(
                    Box3i::from_coords(0, y, 0, 12, 1, 32),
                    if y % 2 == 0 { SAND } else { GRAVEL }
                ));
            }
        }
        let mut water = vec![0; 32];
        let head = if name == "dry" { 0 } else { 2500 };
        let height = if stocked { 1200. / (1. - void) } else { 0. };
        if head > 0 {
            water[..12].fill(if stocked { 81250 } else { 156250 });
        }
        let total = water.iter().sum::<i64>();
        let mut field = vec![0.; 128];
        let mut passed = 0;
        let mut filtered = 0;
        for tick in 0..=180 {
            if tick > 0 {
                grid.step();
            }
            let profile = grid.profile();
            let mut beds = [0.; 32];
            for (i, &n) in profile.iter().enumerate() {
                if stocked {
                    beds[i % 32] += n as f32 * 0.15 / (32. * (1. - void));
                }
            }
            for (x, b) in beds.iter().enumerate() {
                field[4 * x + 1] = *b;
            }
            if tick > 0 {
                let step =
                    flood::porous_step(32, 0.25, &water, &field, 1. / 60., &[[void, pass]; 32])
                        .unwrap();
                passed += step.flux[44];
                filtered += step.flux[46];
                water = step.water;
                field = step.field;
            }
            assert_eq!(total, water.iter().sum::<i64>());
            let grains = grid.inventory();
            assert_eq!(grains[..2], if stocked { [1536, 1536] } else { [0, 0] });
            if matches!(tick, 0 | 15 | 30 | 60 | 120 | 180) {
                let front = |pos: Option<usize>| pos.map_or(-1, |i| i as i32);
                let fluid = front(water.iter().rposition(|&v| v >= 3125));
                let solid = front(beds.iter().rposition(|&b| b > 0.));
                let profile = beds
                    .iter()
                    .map(|b| format!("{:.0}", b * 1000.))
                    .collect::<Vec<_>>()
                    .join(" ");
                println!("{name},{tick},{height:.0},{head},{total},{},{fluid},{solid},{passed},{filtered},{profile}",grains[0]+grains[1]);
            }
        }
    }
}
