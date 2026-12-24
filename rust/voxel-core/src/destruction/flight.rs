//! Short ballistic transfers above a single water grid. The caller debits
//! each source before appending a record. Returning an error leaves it intact.

pub const LIMIT: usize = 2048;
pub const STRIDE: usize = 8;

pub struct Flight {
    pub water: Vec<i64>,
    pub field: Vec<f32>,
    pub airborne: Vec<f32>,
    pub foam: Vec<f32>,
    pub landed: [i64; 3],
    pub flying: [i64; 3],
    pub merged: usize,
    pub split: usize,
    pub deferred: usize,
}

fn cell(x: f32, z: f32, pitch: f32, width: usize, field: &[f32]) -> Option<usize> {
    let (a, b) = (x / pitch, z / pitch);
    if a < 0. || b < 0. || a >= width as f32 || b >= (field.len() / 4 / width) as f32 {
        return None;
    }
    let i = b as usize * width + a as usize;
    (field[4 * i] >= 0.).then_some(i)
}

/// Input records: x,y,z in metres from the grid corner, velocity in m/s,
/// whole millilitres, source (0..2 primary, 3..5 secondary). A fast primary
/// impact can rebound once, carrying a fraction of the incoming volume.
pub fn advance(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    particles: &[f32],
    foam: &[f32],
    dt: f32,
) -> Option<Flight> {
    advance_with_budget(width, pitch, water, field, particles, foam, dt, None)
}

// Keep the 5% rebound identical in whole ml. Joining two sub-threshold
// drops or pooling their rounding errors could create extra spray.
fn merge(a: &mut [f32], b: &[f32; STRIDE], pitch: f32) -> bool {
    let (left, right) = (a[6] as u32, b[6] as u32);
    let sum = left + right;
    if a[7] != b[7]
        || sum > 24_000
        || left % 20 + right % 20 >= 20
        || (a[1] - b[1]).abs() > 0.13
        || (a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2) > (0.6 * pitch).min(0.3).powi(2)
        || (a[3] - b[3]).powi(2) + (a[4] - b[4]).powi(2) + (a[5] - b[5]).powi(2) > 0.8 * 0.8
    {
        return false;
    }
    let fraction = right as f32 / sum as f32;
    for k in 0..6 {
        a[k] += fraction * (b[k] - a[k]);
    }
    a[6] = sum as f32;
    true
}

/// A slot budget enables local merging and impact splitting. None keeps
/// the original fixed parcel step, including the single rebound.
#[allow(clippy::too_many_arguments)]
pub fn advance_with_budget(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    particles: &[f32],
    foam: &[f32],
    dt: f32,
    budget: Option<usize>,
) -> Option<Flight> {
    let n = water.len();
    let limit = budget.unwrap_or(LIMIT);
    if !(1..=65536).contains(&n)
        || width == 0
        || !n.is_multiple_of(width)
        || !(0.1..=10.).contains(&pitch)
        || !(0.0001..=0.05).contains(&dt)
        || field.len() != 4 * n
        || foam.len() != n
        || !(1..=LIMIT).contains(&limit)
        || particles.len() > limit * STRIDE
        || !particles.len().is_multiple_of(STRIDE)
        || water.iter().any(|w| !(0..=1_000_000_000_000).contains(w))
        || field.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
        || foam.iter().any(|v| !(0.0..=1.).contains(v))
    {
        return None;
    }
    let mut result = Flight {
        water: water.to_vec(),
        field: field.to_vec(),
        airborne: Vec::with_capacity(particles.len()),
        foam: vec![0.; n],
        landed: [0; 3],
        flying: [0; 3],
        merged: 0,
        split: 0,
        deferred: 0,
    };
    // Foam is only an impact marker. Transport it separately from volume.
    let decay = (-1.9 * dt).exp();
    for (i, &amount) in foam.iter().enumerate() {
        if amount < 0.001 || field[4 * i] < 0. {
            continue;
        }
        let mut left = amount * decay;
        for (axis, offset) in [(0, 1), (1, width)] {
            let speed = field[4 * i + 2 + axis];
            let j = if speed < 0. {
                i.checked_sub(offset)
            } else {
                Some(i + offset)
            };
            if let Some(j) =
                j.filter(|&j| j < n && (axis == 1 || i / width == j / width) && field[4 * j] >= 0.)
            {
                let sent = left * (speed.abs() * dt / pitch).min(1.);
                result.foam[j] = (result.foam[j] + sent).min(1.);
                left -= sent;
            }
        }
        result.foam[i] = (result.foam[i] + left).min(1.);
    }
    // One candidate per open column. Store an output offset so that
    // growing the buffer for spray cannot invalidate a candidate.
    let mut candidates = budget.map(|_| vec![usize::MAX; n]);
    let mut spare = limit - particles.len() / STRIDE;
    for p in particles.chunks_exact(STRIDE) {
        if p.iter().any(|v| !v.is_finite())
            || p[1].abs() > 10000.
            || p[3..6].iter().any(|v| v.abs() > 500.)
            || !(1.0..=1_000_000.).contains(&p[6])
            || p[6].fract() != 0.
            || !(0.0..=5.).contains(&p[7])
            || p[7].fract() != 0.
        {
            return None;
        }
        let (mut x, mut y, mut z) = (p[0], p[1], p[2]);
        let (mut vx, mut vy, mut vz) = (p[3], p[4], p[5]);
        let mut ml = p[6] as i64;
        let mut kind = p[7] as usize;
        let source = kind % 3;
        let mut impact = false;
        let mut i = cell(x, z, pitch, width, field)?;
        let steps = (2. * dt * vx.abs().max(vz.abs()) / pitch).ceil().max(1.) as usize;
        let h = dt / steps as f32;
        for _ in 0..steps {
            // Resolve one axis at a time so a diagonal cannot slip across
            // the corner of two closed cells. Stay in the last open column.
            if let Some(j) = cell(x + h * vx, z, pitch, width, field) {
                i = j;
                x += h * vx;
            } else {
                vx = 0.;
            }
            if let Some(j) = cell(x, z + h * vz, pitch, width, field) {
                i = j;
                z += h * vz;
            } else {
                vz = 0.;
            }
            y += h * (vy - 4.905 * h);
            vy -= 9.81 * h;
            let surface = field[4 * i] + result.water[i] as f32 / (pitch * pitch * 1e6);
            if y > surface {
                continue;
            }
            let rebound = if kind < 3 && vy < -2. && ml >= 40 {
                ml / 20
            } else {
                0
            };
            let deposit = ml - rebound;
            let new = result.water[i] + deposit;
            if new > 1_000_000_000_000 {
                return None;
            }
            for (axis, v) in [(2, vx), (3, vz)] {
                let speed = &mut result.field[4 * i + axis];
                *speed += (v - *speed) * (deposit as f32 / new as f32);
            }
            result.water[i] = new;
            result.landed[source] += deposit;
            result.foam[i] = (result.foam[i] + (deposit as f32).sqrt() * vy.abs() * 0.0014).min(1.);
            ml = rebound;
            if ml > 0 {
                // Subdivide only a substantial splash. Splitting every fast
                // drop makes the secondary spray dominate the live count.
                impact = vy < -3.2 && rebound >= 260;
                kind += 3;
                y = surface + 0.055;
                vy = (-vy * 0.36).min(2.8);
                vx = vx * 0.25 + 1.25 * (x * 47. + z * 13.).sin();
                vz = vz * 0.25 + 1.25 * (z * 31. + x * 23.).cos();
            }
            break;
        }
        if ml > 0 {
            result.flying[source] += ml;
            let mut drop = [x, y, z, vx, vy, vz, ml as f32, kind as f32];
            if let Some(slots) = &mut candidates {
                if impact {
                    // Reserve a slot for every unprocessed input. If full,
                    // keep the entire rebound in a single parcel.
                    if spare == 0 {
                        result.deferred += 1;
                    } else {
                        let half = ml / 2;
                        let mut other = drop;
                        other[6] = half as f32;
                        drop[6] -= other[6];
                        // Opposing lateral impulses preserve the parent
                        // rebound momentum even for an odd number of ml.
                        let ratio = other[6] / drop[6];
                        other[3] += 0.85;
                        drop[3] -= 0.85 * ratio;
                        result.airborne.extend_from_slice(&other);
                        result.split += 1;
                        spare -= 1;
                    }
                } else if kind < 3
                    && ml >= 40
                    && y > field[4 * i] + result.water[i] as f32 / (pitch * pitch * 1e6) + 0.18
                {
                    let offset = slots[i];
                    if offset != usize::MAX
                        && merge(&mut result.airborne[offset..offset + STRIDE], &drop, pitch)
                    {
                        result.merged += 1;
                        spare += 1;
                        continue;
                    }
                    slots[i] = result.airborne.len();
                }
            }
            result.airborne.extend_from_slice(&drop);
        } else {
            spare += 1;
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adaptive(p: &[f32], limit: usize) -> Flight {
        advance_with_budget(2, 1., &[0; 2], &[0.; 8], p, &[0.; 2], 1. / 60., Some(limit)).unwrap()
    }

    #[test]
    fn coherent_parcels_conserve_volume_centroid_and_velocity() {
        let p = [
            0.2, 2., 0.4, 0., 0., 0., 200., 1., 0.4, 2., 0.4, 0.4, 0., 0., 600., 1.,
        ];
        let r = adaptive(&p, 2);
        assert_eq!(
            (r.merged, r.airborne.len(), r.flying),
            (1, STRIDE, [0, 800, 0])
        );
        assert!((r.airborne[0] - 0.355).abs() < 1e-6);
        assert!((r.airborne[3] - 0.3).abs() < 1e-6);
        for (index, value) in [(8, 0.9), (9, 2.4), (11, 1.), (15, 2.), (15, 4.)] {
            let mut other = p;
            other[index] = value;
            assert_eq!(adaptive(&other, 2).merged, 0);
        }
        for volume in [20., 59.] {
            let mut small = p;
            small[6] = volume;
            small[14] = volume;
            assert_eq!(adaptive(&small, 2).merged, 0);
        }
    }

    #[test]
    fn distinct_columns_keep_separate_landing_times_and_volumes() {
        let mut p = vec![
            0.99, 1., 0.4, 0., 0., 0., 400., 1., 1.01, 1., 0.4, 0., 0., 0., 600., 1.,
        ];
        let field = [0., 0., 0., 0., 0.6, 0., 0., 0.];
        let mut water = vec![0; 2];
        for _ in 0..60 {
            let r = advance_with_budget(2, 1., &water, &field, &p, &[0.; 2], 1. / 60., Some(8))
                .unwrap();
            let fixed = advance(2, 1., &water, &field, &p, &[0.; 2], 1. / 60.).unwrap();
            assert_eq!(r.merged, 0);
            assert_eq!(r.water, fixed.water);
            assert_eq!(r.airborne, fixed.airborne);
            water = r.water;
            p = r.airborne;
        }
        assert!(p.is_empty());
        assert_eq!(water.iter().sum::<i64>(), 1000);
    }

    #[test]
    fn split_preserves_odd_rebound_and_reserves_later_input_slots() {
        let p = [
            0.4, 0.01, 0.4, 0., -5., 0., 5220., 1., 0.4, 1., 0.4, 0., 0., 0., 70., 2.,
        ];
        let limited = adaptive(&p, 2);
        let full = adaptive(&p, 3);
        assert_eq!(
            (limited.split, limited.deferred, limited.airborne.len()),
            (0, 1, 2 * STRIDE)
        );
        assert_eq!(
            (full.split, full.deferred, full.airborne.len()),
            (1, 0, 3 * STRIDE)
        );
        assert_eq!(full.water, limited.water);
        assert_eq!(full.flying, [0, 261, 70]);
        let (a, b) = full.airborne.split_at(STRIDE);
        assert_eq!(a[6] + b[6], 261.);
        assert!(a[3] - b[3] > 1.);
        assert!((a[3] * a[6] + b[3] * b[6] - 261. * limited.airborne[3]).abs() < 1e-5);
        let mut next = full;
        for _ in 0..50 {
            next = advance_with_budget(
                2,
                1.,
                &next.water,
                &next.field,
                &next.airborne,
                &next.foam,
                1. / 60.,
                Some(3),
            )
            .unwrap();
            assert_eq!(
                next.water.iter().sum::<i64>() + next.flying.iter().sum::<i64>(),
                5290
            );
            assert_eq!(next.split, 0);
        }
        assert!(next.airborne.is_empty());
    }

    #[test]
    fn dry_gap_debit_flight_rebound_and_single_return() {
        let mut water = vec![0; 8];
        let mut field = vec![0.; 32];
        let mut p = vec![0.4, 2.4, 0.5, 2., 0., 0., 1000., 1.];
        let mut returned = 0;
        let mut bounced = false;
        for tick in 0..150 {
            let r = advance(8, 1., &water, &field, &p, &[0.; 8], 1. / 60.).unwrap();
            returned += r.landed[1];
            assert_eq!(returned + r.flying[1], 1000);
            assert_eq!(r.water.iter().sum::<i64>(), returned);
            if tick < 39 {
                assert_eq!(returned, 0);
            }
            bounced |= r.airborne.get(7) == Some(&4.);
            water = r.water;
            field = r.field;
            p = r.airborne;
        }
        assert!(p.is_empty() && bounced);
        assert!(water[1] >= 950 && field[6] > 0.);
        assert_eq!(returned, 1000);
    }

    #[test]
    fn wall_intercepts_fast_particle_and_invalid_records_fail_atomically() {
        let mut field = [0.; 20];
        field[4] = -1.;
        let mut p = [0.1, 0.01, 0.1, 32., -1., 0., 71., 2.];
        let r = advance(5, 0.25, &[0; 5], &field, &p, &[0.; 5], 0.03).unwrap();
        assert_eq!(r.water, [71, 0, 0, 0, 0]);
        assert_eq!(r.landed, [0, 0, 71]);
        p[6] = 0.5;
        assert!(advance(5, 0.25, &[0; 5], &field, &p, &[0.; 5], 0.03).is_none());
        assert!(advance(
            5,
            0.25,
            &[0; 5],
            &field,
            &p.repeat(LIMIT + 1),
            &[0.; 5],
            0.03
        )
        .is_none());
    }
}
