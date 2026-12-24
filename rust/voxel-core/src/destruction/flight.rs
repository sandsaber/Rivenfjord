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
    let n = water.len();
    if !(1..=65536).contains(&n)
        || width == 0
        || !n.is_multiple_of(width)
        || !(0.1..=10.).contains(&pitch)
        || !(0.0001..=0.05).contains(&dt)
        || field.len() != 4 * n
        || foam.len() != n
        || particles.len() > LIMIT * STRIDE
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
            result
                .airborne
                .extend_from_slice(&[x, y, z, vx, vy, vz, ml as f32, kind as f32]);
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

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
