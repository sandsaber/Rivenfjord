//! Two connected basins with a common floor and a vertical, local-XY pane.
//! Scan only after edits. Each strip is (bottom, width, height) in metres.
use super::volume::{index, Volume};
use crate::math::{Vector3f, Vector3i};

impl Volume {
    /// An opening must cross an originally solid column along local Z.
    /// Guard cells, blind holes and repaired columns cannot admit water.
    pub fn breach_rows(&self, centre_above_floor: f32) -> Option<Vec<Vector3f>> {
        if self.fragment || !centre_above_floor.is_finite() {
            return None;
        }
        let pitch = self.base.pitch;
        let mut rows = Vec::new();
        for y in 0..self.size.y {
            let mut width = 0;
            for x in 0..self.size.x {
                let mut removed = false;
                for z in 0..self.size.z {
                    let i = index(Vector3i::new(x, y, z), self.size);
                    if self.field[i] < 0 {
                        removed = false;
                        break;
                    }
                    removed |= self.base.samples[i] < 0;
                }
                width += i32::from(removed);
            }
            if width > 0 {
                let bottom = centre_above_floor + self.origin().y + (y as f32 - 0.5) * pitch;
                let top = bottom + pitch;
                if top > 0. {
                    rows.push(Vector3f::new(
                        bottom.max(0.),
                        width as f32 * pitch,
                        top - bottom.max(0.),
                    ));
                }
            }
        }
        Some(rows)
    }
}

/// Signed millilitres from basin A to B in one step. The caller debits
/// and credits this same integer. Cap the transfer at the lower sill and
/// at equal water levels, even if a large step spans the whole discharge.
pub fn transfer_ml(
    rows: &[Vector3f],
    areas: [f64; 2],
    water: [i64; 2],
    seconds: f64,
) -> Option<i64> {
    if rows.len() > super::volume::MAX_AXIS as usize
        || !seconds.is_finite()
        || seconds <= 0.
        || areas.iter().any(|a| !(0.001..=1e6).contains(a))
        || water.iter().any(|w| !(0..=1_000_000_000_000).contains(w))
    {
        return None;
    }
    let depths = [
        water[0] as f64 / 1e6 / areas[0],
        water[1] as f64 / 1e6 / areas[1],
    ];
    let from = usize::from(depths[1] > depths[0]);
    let high = depths[from];
    let low = depths[1 - from];
    let mut sill = high;
    let mut rate = 0.;
    let mut last_top = 0.;
    for row in rows {
        let [bottom, width, height] = [row.x, row.y, row.z].map(f64::from);
        if !bottom.is_finite()
            || bottom < 0.
            || bottom + 1e-5 < last_top
            || !width.is_finite()
            || width <= 0.
            || !height.is_finite()
            || height <= 0.
        {
            return None;
        }
        last_top = bottom + height;
        let wet = height.min(high - bottom);
        if wet > 0. {
            sill = sill.min(bottom);
            let head = high - low.max(bottom + 0.5 * wet);
            rate += 0.62 * width * wet * (2. * 9.81 * head).sqrt();
        }
    }
    let equal = (high - low) * areas[0] * areas[1] / (areas[0] + areas[1]);
    let limit = equal.min((high - sill) * areas[from]);
    // Round the rate, but never round the stopping threshold upwards.
    let amount = (rate * seconds * 1e6).round() as i64;
    let amount = amount.clamp(0, water[from].min((limit * 1e6).floor() as i64));
    Some(if from == 0 { amount } else { -amount })
}

/// One closed grid of water columns. Each field entry holds bed elevation
/// (negative for a wall), rubble height, then velocities on the +X and +Z faces.
/// Only the bed and rubble are inputs from the host between steps.
pub struct GridStep {
    pub water: Vec<i64>,
    pub field: Vec<f32>,
    /// Signed transfers on +X and +Z, then the portions passing through rubble.
    pub flux: Vec<i64>,
    /// Surface elevation, depth and outgoing velocities for the surface shader.
    pub surface: Vec<f32>,
}

/// Integrate level differences on faces, with drag and a bounded upwind flux.
/// A cell can donate at most a quarter of its old volume per face. All transfers
/// use the same old levels, so even a dry front moves at most one cell per step.
pub fn grid_step(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    seconds: f32,
) -> Option<GridStep> {
    let n = water.len();
    if !(1..=65536).contains(&n)
        || width == 0
        || !n.is_multiple_of(width)
        || field.len() != 4 * n
        || !(0.1..=10.).contains(&pitch)
        || !(0.0001..=0.05).contains(&seconds)
    {
        return None;
    }
    let area_ml = pitch * pitch * 1e6;
    let mut surface = vec![0.; 4 * n];
    for (i, &ml) in water.iter().enumerate() {
        let k = 4 * i;
        let f = &field[k..k + 4];
        if !(0..=1_000_000_000_000).contains(&ml)
            || !(-1.0..=10000.).contains(&f[0])
            || !(0.0..=10000.).contains(&f[1])
            || !f[2].is_finite()
            || !f[3].is_finite()
            || (f[0] < 0. && ml != 0)
        {
            return None;
        }
        surface[k] = f[0] + ml as f32 / area_ml;
    }
    let mut next = water.to_vec();
    let mut state = field.to_vec();
    let mut flux = vec![0; 4 * n];
    for i in 0..n {
        let k = 4 * i;
        for (axis, j) in [(0, i + 1), (1, i + width)] {
            let v = k + 2 + axis;
            state[v] = 0.;
            if j >= n
                || (axis == 0 && j.is_multiple_of(width))
                || field[k] < 0.
                || field[4 * j] < 0.
            {
                continue;
            }
            let sill = field[k].max(field[4 * j]);
            let a = surface[k].max(sill);
            let b = surface[4 * j].max(sill);
            let velocity = ((field[v] + 9.81 * seconds / pitch * (a - b)) / (1. + 0.58 * seconds))
                .clamp(-8., 8.);
            let (src, head) = if velocity >= 0. {
                (i, a - sill)
            } else {
                (j, b - sill)
            };
            if head <= 0. {
                continue;
            }
            // Rubble narrows the wet face below its crest. Water above it can
            // pass unhindered. The void fraction models unresolved channels.
            let crest = (field[k] + field[k + 1]).max(field[4 * j] + field[4 * j + 1]);
            let submerged = head.min(crest - sill);
            let pores = 0.08 * submerged;
            let open = head - submerged + pores;
            let amount = (velocity.abs() * seconds * pitch * open * 1e6).round() as i64;
            let limit = (water[src] / 4).min((head * area_ml * 0.25) as i64);
            let delta = if src == i {
                amount.min(limit)
            } else {
                -amount.min(limit)
            };
            next[i] -= delta;
            next[j] += delta;
            state[v] = velocity;
            flux[k + axis] = delta;
            flux[v] = (delta as f64 * f64::from(pores / open)).round() as i64;
        }
    }
    for (i, &ml) in next.iter().enumerate() {
        let k = 4 * i;
        let depth = ml as f32 / area_ml;
        surface[k] = field[k].max(0.) + depth;
        surface[k + 1] = depth;
        surface[k + 2] = state[k + 2];
        surface[k + 3] = state[k + 3];
    }
    Some(GridStep {
        water: next,
        field: state,
        flux,
        surface,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wet_front_respects_walls_row_ends_and_sills() {
        let mut f = [0.; 24];
        f[4] = -1.;
        f[20] = 2.;
        let water = [0, 0, 1_000_000, 0, 0, 0];
        let step = grid_step(3, 1., &water, &f, 0.03).unwrap();
        assert_eq!(step.water, water);
        f[20] = 0.;
        let step = grid_step(3, 1., &water, &f, 0.03).unwrap();
        assert!(step.water[5] > 0);
        assert_eq!(step.water[4], 0);
        assert_eq!(step.water.iter().sum::<i64>(), 1_000_000);
        assert!(grid_step(4, 1., &water, &f, 0.03).is_none());
        f[0] = f32::NAN;
        assert!(grid_step(3, 1., &water, &f, 0.03).is_none());
    }

    #[test]
    fn pore_flow_overtopping_and_reverse_are_distinct() {
        let mut f = [0.; 8];
        let dry = [1_000_000, 0];
        let clear = grid_step(1, 1., &dry, &f, 0.03).unwrap();
        f[5] = 2.;
        let blocked = grid_step(1, 1., &dry, &f, 0.03).unwrap();
        assert!(blocked.flux[1] > 0 && blocked.flux[1] < clear.flux[1]);
        assert_eq!(blocked.flux[1], blocked.flux[3]);
        f[5] = 0.5;
        let over = grid_step(1, 1., &dry, &f, 0.03).unwrap();
        assert!(over.flux[1] > over.flux[3] && over.flux[3] > 0);
        let back = grid_step(1, 1., &[0, 1_000_000], &f, 0.03).unwrap();
        assert_eq!(back.flux[1], -over.flux[1]);
        assert_eq!(back.flux[3], -over.flux[3]);
    }

    #[test]
    fn a_four_way_drain_never_spends_the_same_water_twice() {
        let mut f = vec![0.; 36];
        let mut water = vec![0; 9];
        water[4] = 250_003;
        for _ in 0..600 {
            let step = grid_step(3, 0.1, &water, &f, 0.05).unwrap();
            assert!(step.water.iter().all(|&x| x >= 0));
            assert_eq!(step.water.iter().sum::<i64>(), 250_003);
            water = step.water;
            f = step.field;
        }
    }
}
