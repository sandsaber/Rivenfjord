//! Static controls for the 4.3a harbour room experiment.

const MASS_KG: f64 = 1500.0;
const WEIGHT_N: f64 = MASS_KG * 9.81;
// The normal limits match room_bake.gd. Shear is an independent fixture input.
const COMPRESSION_PA: f64 = 300_000.0;
const TENSION_PA: f64 = 100_000.0;
const SHEAR_PA: f64 = 30_000.0;
const RESIDUAL_LIMIT: f64 = 1.0e-10;
const MAX_STEPS: u32 = 8;
const COLUMNS: usize = 17;

type Pair = [f64; 2];
type Vector = [f64; 3];

#[derive(Clone, Copy)]
struct Bearing {
    center: Pair,
    span: Pair,
}

impl Bearing {
    fn area(self) -> f64 {
        self.span[0] * self.span[1]
    }
}

// X/Z centers and spans of the wall/deck patches in room_bake.gd's WALLS order.
const BEARINGS: [Bearing; 4] = [
    Bearing {
        center: [0.0, 2.1875],
        span: [4.0, 0.375],
    },
    Bearing {
        center: [2.6875, 0.0],
        span: [0.375, 3.0],
    },
    Bearing {
        center: [0.0, -2.1875],
        span: [4.0, 0.375],
    },
    Bearing {
        center: [-2.6875, 0.0],
        span: [0.375, 3.0],
    },
];

#[derive(Clone, Copy)]
struct Case {
    offset: Pair,
    health: f64,
    shear_per_weight: f64,
    grounded: bool,
}

fn cases(bearing: Bearing) -> [Case; 7] {
    let centered = Case {
        offset: [0.0; 2],
        health: 1.0,
        shear_per_weight: 0.0,
        grounded: true,
    };
    let eccentric = Case {
        offset: bearing.center.map(|axis| {
            if axis == 0.0 {
                0.0
            } else {
                -0.5 * axis.signum()
            }
        }),
        ..centered
    };
    let damaged = Case {
        health: 0.40,
        ..eccentric
    };
    [
        centered,
        eccentric,
        damaged,
        Case {
            health: 1.0,
            ..damaged
        },
        Case {
            shear_per_weight: 5.0,
            ..centered
        },
        Case {
            grounded: false,
            ..centered
        },
        Case {
            offset: bearing.center.map(|axis| -axis),
            ..centered
        },
    ]
}

fn peak_ratio(average: f64, bending: f64, shear_pa: f64, health: f64) -> f64 {
    let compression = (average + bending).max(0.0) / COMPRESSION_PA;
    let tension = (bending - average).max(0.0) / TENSION_PA;
    let shear = shear_pa / SHEAR_PA;
    compression.max(tension).max(shear) / health
}

fn analytical_ratio(bearing: Bearing, case: Case) -> f64 {
    let average = WEIGHT_N / bearing.area();
    // N times offset gives the moments. For each axis Z = A * span / 6.
    let bending = 6.0
        * average
        * (case.offset[0].abs() / bearing.span[0] + case.offset[1].abs() / bearing.span[1]);
    peak_ratio(
        average,
        bending,
        average * case.shear_per_weight,
        case.health,
    )
}

#[derive(Clone, Copy)]
struct Joint {
    bearing: Bearing,
    health: f64,
}

fn dot(a: Vector, b: Vector) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}

struct Equilibrium {
    traction_coefficients: Vector,
    residual: f64,
    steps: u32,
}

impl Equilibrium {
    fn ratio(&self, joint: Joint, shear_n: f64, shear_stiffness: f64) -> f64 {
        let [n, x, z] = self.traction_coefficients;
        let [cx, cz] = joint.bearing.center;
        let [sx, sz] = joint.bearing.span;
        let average = joint.health * (n + cx * x + cz * z);
        let bending = 0.5 * joint.health * (sx * x.abs() + sz * z.abs());
        let shear_pa = joint.health * shear_n / shear_stiffness;
        peak_ratio(average, bending, shear_pa, joint.health)
    }
}

/// Solve force and two moments for a rigid deck on linearly elastic patches.
/// The caller supplies live grounded joints with positive area and health.
/// Coordinates use 1 m as the characteristic length for wrench residuals.
fn equilibrate(joints: &[Joint], normal_n: f64, offset: Pair, limit: u32) -> Equilibrium {
    let rhs = [normal_n, normal_n * offset[0], normal_n * offset[1]];
    let mut stiffness = [[0.0; 3]; 3];
    for joint in joints {
        let [cx, cz] = joint.bearing.center;
        let [sx, sz] = joint.bearing.span;
        let center = [1.0, cx, cz];
        let k = joint.bearing.area() * joint.health;
        for (i, row) in stiffness.iter_mut().enumerate() {
            for (j, value) in row.iter_mut().enumerate() {
                *value += k * center[i] * center[j];
            }
        }
        // Integral of the squared coordinate about the patch centroid.
        stiffness[1][1] += k * sx * sx / 12.0;
        stiffness[2][2] += k * sz * sz / 12.0;
    }

    // Conjugate gradient with a diagonal preconditioner.
    let rhs_norm = dot(rhs, rhs).sqrt();
    let precondition = |r: Vector| std::array::from_fn(|i| r[i] / stiffness[i][i]);
    let mut solution = [0.0; 3];
    let mut residual = rhs;
    let mut direction = precondition(residual);
    let mut energy = dot(residual, direction);
    let mut steps = 0;
    while steps < limit && dot(residual, residual).sqrt() > RESIDUAL_LIMIT * rhs_norm {
        let projected = stiffness.map(|row| dot(row, direction));
        let curvature = dot(direction, projected);
        if curvature <= 0.0 || !curvature.is_finite() {
            break;
        }
        let alpha = energy / curvature;
        for i in 0..3 {
            solution[i] += alpha * direction[i];
            residual[i] -= alpha * projected[i];
        }
        let next = precondition(residual);
        let next_energy = dot(residual, next);
        direction = std::array::from_fn(|i| next[i] + next_energy / energy * direction[i]);
        energy = next_energy;
        steps += 1;
    }
    // Measure equilibrium from the resulting tractions, independent of the recurrence.
    let remaining = std::array::from_fn(|i| rhs[i] - dot(stiffness[i], solution));
    Equilibrium {
        traction_coefficients: solution,
        residual: dot(remaining, remaining).sqrt() / rhs_norm,
        steps,
    }
}

fn last_wall_holds(case: Case) -> bool {
    case.grounded
}

fn last_wall_solve(bearing: Bearing, case: Case) -> (f64, f64, u32) {
    // Use the patch centroid as the origin of this single-joint control.
    let joint = Joint {
        bearing: Bearing {
            center: [0.0; 2],
            ..bearing
        },
        health: case.health,
    };
    let equilibrium = equilibrate(&[joint], WEIGHT_N, case.offset, MAX_STEPS);
    let ratio = equilibrium.ratio(
        joint,
        WEIGHT_N * case.shear_per_weight,
        bearing.area() * case.health,
    );
    (ratio, equilibrium.residual, equilibrium.steps)
}

/// Rows are wall-major, then case-major, in the order documented in
/// research/rd04-3a-hybrid/bonds.md. Every row has seventeen columns.
pub fn trial() -> Vec<f64> {
    let mut rows = Vec::with_capacity(BEARINGS.len() * 7 * COLUMNS);
    for (wall, bearing) in BEARINGS.into_iter().enumerate() {
        for (id, case) in cases(bearing).into_iter().enumerate() {
            let (analytical, iterative, residual, steps) = if case.grounded {
                let (ratio, residual, steps) = last_wall_solve(bearing, case);
                (analytical_ratio(bearing, case), ratio, residual, steps)
            } else {
                (0.0, 0.0, 0.0, 0)
            };
            let resolved = residual.is_finite() && residual <= RESIDUAL_LIMIT;
            let load_limit = |ratio: f64| if ratio > 0.0 { WEIGHT_N / ratio } else { 0.0 };
            rows.extend([
                wall as f64,
                id as f64,
                MASS_KG,
                case.offset[0],
                case.offset[1],
                case.health,
                case.shear_per_weight,
                f64::from(case.grounded),
                f64::from(last_wall_holds(case)),
                f64::from(case.grounded && analytical <= 1.0),
                f64::from(case.grounded && resolved && iterative <= 1.0),
                load_limit(analytical),
                if resolved { load_limit(iterative) } else { 0.0 },
                analytical,
                iterative,
                residual,
                f64::from(steps),
            ]);
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_last_walls_match_the_bonded_limit() {
        let rows = trial();
        assert_eq!(rows.len(), 4 * 7 * COLUMNS);
        assert!(rows.iter().all(|value| value.is_finite()));
        for (wall, group) in rows.chunks_exact(7 * COLUMNS).enumerate() {
            let expected = [true, true, false, true, false, false, false];
            for (case, row) in group.chunks_exact(COLUMNS).enumerate() {
                assert_eq!(row[0], wall as f64);
                assert_eq!(row[1], case as f64);
                assert_eq!(row[2], MASS_KG);
                assert_eq!(row[8], f64::from(case != 5));
                assert_eq!(row[9], f64::from(expected[case]));
                assert_eq!(row[10], row[9]);
                assert!((row[11] - row[12]).abs() < 1.0e-8);
                assert!((row[13] - row[14]).abs() < RESIDUAL_LIMIT);
                assert!(row[15] <= RESIDUAL_LIMIT);
            }
            let centered = &group[..COLUMNS];
            let eccentric = &group[COLUMNS..2 * COLUMNS];
            let repaired = &group[3 * COLUMNS..4 * COLUMNS];
            let shear = &group[4 * COLUMNS..5 * COLUMNS];
            let ungrounded = &group[5 * COLUMNS..6 * COLUMNS];
            assert_eq!(centered[11], BEARINGS[wall].area() * COMPRESSION_PA);
            assert_eq!(eccentric[2..], repaired[2..]);
            assert!((shear[11] - BEARINGS[wall].area() * SHEAR_PA / 5.0).abs() < 1.0e-8);
            assert!(ungrounded[11..].iter().all(|&value| value == 0.0));
        }
    }

    #[test]
    fn biaxial_moments_add_at_the_same_corner() {
        let bearing = BEARINGS[0];
        let case = Case {
            offset: [0.75, -0.5],
            ..cases(bearing)[0]
        };
        let expected = WEIGHT_N / 1.5 * (6.0 * (0.75 / 4.0 + 0.5 / 0.375) - 1.0) / TENSION_PA;
        let (iterative, residual, _) = last_wall_solve(bearing, case);
        assert!((analytical_ratio(bearing, case) - expected).abs() < RESIDUAL_LIMIT);
        assert!((iterative - expected).abs() < RESIDUAL_LIMIT);
        assert!(residual <= RESIDUAL_LIMIT);
    }

    #[test]
    fn bounded_solve_reports_imbalance_and_redistributes_after_a_loss() {
        let joints = BEARINGS.map(|bearing| Joint {
            bearing,
            health: 1.0,
        });
        let offset = [0.9, 0.7];
        let solve = |live: &[Joint], limit| equilibrate(live, WEIGHT_N, offset, limit);
        let initial = solve(&joints, MAX_STEPS);
        assert!(initial.residual <= RESIDUAL_LIMIT);
        let live = &joints[1..];
        let short = solve(live, 1);
        assert_eq!(short.steps, 1);
        assert!(short.residual > RESIDUAL_LIMIT);
        let after = solve(live, MAX_STEPS);
        assert!(after.steps <= MAX_STEPS);
        assert!(after.residual <= RESIDUAL_LIMIT);
        let stiffness = |grounded: &[Joint]| grounded.iter().map(|j| j.bearing.area()).sum();
        let initial_east = initial.ratio(joints[1], 0.0, stiffness(&joints));
        let after_east = after.ratio(joints[1], 0.0, stiffness(live));
        assert!(after_east > initial_east);
    }

    #[test]
    #[ignore = "microbenchmark"]
    fn measure_solves() {
        use std::{hint::black_box, time::Instant};

        fn median_ns<T>(input: &[(Bearing, Case)], solve: impl Fn(Bearing, Case) -> T) -> f64 {
            const REPEATS: u32 = 5000;
            let mut timings = [0.0; 9];
            for time in &mut timings {
                let start = Instant::now();
                for _ in 0..REPEATS {
                    for &(bearing, case) in input {
                        black_box(solve(black_box(bearing), black_box(case)));
                    }
                }
                *time = start.elapsed().as_secs_f64() * 1.0e9
                    / (f64::from(REPEATS) * input.len() as f64);
            }
            timings.sort_by(f64::total_cmp);
            timings[timings.len() / 2]
        }

        let input: Vec<_> = BEARINGS
            .into_iter()
            .flat_map(|bearing| {
                cases(bearing)
                    .into_iter()
                    .filter(|case| case.grounded)
                    .map(move |case| (bearing, case))
            })
            .collect();
        let steps: u32 = input.iter().map(|&(b, c)| last_wall_solve(b, c).2).sum();
        let residual = input
            .iter()
            .map(|&(b, c)| last_wall_solve(b, c).1)
            .fold(0.0, f64::max);
        println!(
            "{} grounded cases, mean {:.2} iterations, max residual {:.3e}",
            input.len(),
            f64::from(steps) / input.len() as f64,
            residual,
        );
        println!(
            "Median nanoseconds per evaluation\nlast wall {:.1}, analytical {:.1}, iterative {:.1}",
            median_ns(&input, |_, case| last_wall_holds(case)),
            median_ns(&input, analytical_ratio),
            median_ns(&input, last_wall_solve),
        );
    }
}
