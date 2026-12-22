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
