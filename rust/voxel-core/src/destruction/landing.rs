//! First bending failure in a uniform horizontal span landing on two bearings.
//! Local X is measured from the mass centre. The contact work estimate is
//! shared by the entire span, independent of the number of manifold points.
use super::damage::Material;

pub const MAX_JOINTS: usize = 63;
const STOP_M: f64 = 0.125;

#[derive(Debug)]
pub struct Landing {
    pub work_j: f64,
    pub reactions_n: [f64; 2],
    pub moments_nm: Vec<f64>,
    pub capacities_nm: Vec<f64>,
    pub peak: usize,
    pub failed: Option<usize>,
}

/// Dimensions are length, depth and width in metres. Speeds are signed
/// downwards, immediately before and after the impact. Each joint supplies
/// its X and the surviving fraction of its bending capacity.
pub fn landing(
    material: i32,
    size: [f64; 3],
    mass_kg: f64,
    bearings: [f64; 2],
    speeds: [f64; 2],
    joints: &[[f64; 2]],
) -> Result<Landing, &'static str> {
    let [length, depth, width] = size;
    let [a, b] = bearings;
    let [before, after] = speeds;
    let half = length * 0.5;
    if size.iter().any(|&v| !v.is_finite() || v <= 0.)
        || !mass_kg.is_finite()
        || mass_kg <= 0.
        || !before.is_finite()
        || !after.is_finite()
        || !(-half..0.).contains(&a)
        || !(b > 0. && b <= half)
        || joints.is_empty()
        || joints.len() > MAX_JOINTS
        || joints.windows(2).any(|p| p[0][0] >= p[1][0])
        || joints
            .iter()
            .any(|&[x, f]| !(x > -half && x < half && f > 0. && f <= 1.))
    {
        return Err("invalid landing geometry or motion");
    }
    // Gameplay calibration. Unreinforced mortar is weak in tension.
    let fraction = match material {
        2 => 1.,
        3 => 0.2,
        _ => return Err("unsupported joint material"),
    };
    let profile = Material::from_id(material).ok_or("missing joint profile")?;
    let capacity = f64::from(profile.capacity_pa) * fraction * width * depth.powi(2) / 6.;
    // Only the loss of downward kinetic energy up to first arrest is
    // available. A rebound cannot add a second budget to the same contact.
    let work_j = if before > 0.5 && after < before {
        0.5 * mass_kg * (before.powi(2) - after.max(0.).powi(2))
    } else {
        0.
    };
    let force = work_j / STOP_M;
    let reactions_n = [force * b / (b - a), -force * a / (b - a)];
    let mut moments_nm = Vec::with_capacity(joints.len());
    let mut capacities_nm = Vec::with_capacity(joints.len());
    let mut peak = 0;
    let mut highest = 0.;
    for (i, &[x, remaining]) in joints.iter().enumerate() {
        // Sum the two upward reactions and the distributed inertial load
        // to the left of the cut. Overhangs can reverse the bending sign.
        let moment = reactions_n[0] * (x - a).max(0.) + reactions_n[1] * (x - b).max(0.)
            - 0.5 * force * (x + half).powi(2) / length;
        let limit = capacity * remaining;
        let ratio = moment.abs() / limit;
        if !ratio.is_finite() || !limit.is_finite() || !work_j.is_finite() {
            return Err("landing calculation overflow");
        }
        moments_nm.push(moment);
        capacities_nm.push(limit);
        if ratio > highest {
            highest = ratio;
            peak = i;
        }
    }
    Ok(Landing {
        work_j,
        reactions_n,
        moments_nm,
        capacities_nm,
        peak,
        failed: (highest > 1.).then_some(peak),
    })
}
