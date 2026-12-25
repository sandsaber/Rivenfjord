//! Two connected basins with a common floor and a vertical, local-XY pane.
//! Scan only after edits. Each strip is (bottom, width, height) in metres.
use super::deck_dispatch::{Dispatch, Kernel};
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
    solve::<true, true>(width, pitch, water, field, seconds, None, None, None).map(|(step, _)| step)
}

/// Rebuild the uniform surface from an accepted state without integrating
/// another tick. This uses exactly the same projection as the live solver.
pub(super) fn project_surface(pitch: f32, water: &[i64], field: &[f32], surface: &mut [f32]) {
    let area_ml = pitch * pitch * 1e6;
    for (i, &ml) in water.iter().enumerate() {
        let k = 4 * i;
        let depth = ml as f32 / area_ml;
        surface[k] = field[k].max(0.) + depth;
        surface[k + 1] = depth;
        surface[k + 2..k + 4].copy_from_slice(&field[k + 2..k + 4]);
    }
}

/// Render the updated water without exporting per-face flow diagnostics.
pub(super) fn grid_surface_step(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    seconds: f32,
) -> Option<GridStep> {
    solve::<false, true>(width, pitch, water, field, seconds, None, None, None)
        .map(|(step, _)| step)
}

/// Advance a uniform grid when the caller only needs the next simulation state.
/// Use grid_step instead when any consumer reads flux or a surface this tick.
pub fn grid_state_step(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    seconds: f32,
) -> Option<(Vec<i64>, Vec<f32>)> {
    let (step, _) = solve::<false, false>(width, pitch, water, field, seconds, None, None, None)?;
    Some((step.water, step.field))
}

/// Aligned 2x2 finite volumes over a dense input/output grid. Pass the
/// returned map back on the next step. 0 is fine, 1 pins a cell to fine
/// resolution and 2 marks a previously merged cell for hysteresis.
pub fn adaptive_grid_step(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    seconds: f32,
    detail: &[u8],
) -> Option<(GridStep, Vec<u8>)> {
    if detail.len() != water.len() || detail.iter().any(|&v| v > 2) {
        return None;
    }
    solve::<true, true>(
        width,
        pitch,
        water,
        field,
        seconds,
        Some(detail),
        None,
        None,
    )
}

/// Bed thickness is field[4*i+1]. The first fraction sets water storage
/// within a deposit. The second scales the open width of a submerged face.
/// Both clear and pore water share one integer volume per column.
pub fn porous_step(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    seconds: f32,
    pores: &[[f32; 2]],
) -> Option<GridStep> {
    porous_routed(width, pitch, water, field, seconds, pores, None)
}

pub(super) fn porous_routed(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    seconds: f32,
    pores: &[[f32; 2]],
    route: Option<&mut Dispatch<'_>>,
) -> Option<GridStep> {
    if pores.len() != water.len()
        || pores
            .iter()
            .any(|&[void, pass]| !(0.05..=1.).contains(&void) || !(0.0..=void).contains(&pass))
    {
        return None;
    }
    solve::<true, true>(
        width,
        pitch,
        water,
        field,
        seconds,
        None,
        Some(pores),
        route,
    )
    .map(|(s, _)| s)
}

fn height(depth: f32, bed: f32, void: f32) -> f32 {
    depth + (1. - void) * bed.min(depth / void)
}

#[allow(clippy::too_many_arguments)]
fn solve<const FLUX: bool, const SURFACE: bool>(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &[f32],
    seconds: f32,
    detail: Option<&[u8]>,
    pores_by_cell: Option<&[[f32; 2]]>,
    route: Option<&mut Dispatch<'_>>,
) -> Option<(GridStep, Vec<u8>)> {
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
        let depth = ml as f32 / area_ml;
        surface[k] = f[0] + pores_by_cell.map_or(depth, |p| height(depth, f[1], p[i][0]));
    }
    let mut layout = Vec::new();
    let mut blocks = Vec::new();
    if let Some(previous) = detail {
        layout = previous.iter().map(|&v| v & 1).collect();
        let height = n / width;
        // A one-cell ring protects walls, crests, inflows and wet fronts.
        for z in (2..height.saturating_sub(2)).step_by(2) {
            for x in (2..width.saturating_sub(2)).step_by(2) {
                let i = z * width + x;
                let cells = [i, i + 1, i + width, i + width + 1];
                let keep = previous[i] == 2;
                let speed = if keep { 0.30 } else { 0.20 };
                let tolerance = if keep { 0.008 } else { 0.004 };
                let bed = field[4 * i];
                let quiet = |j: usize| {
                    let k = 4 * j;
                    previous[j] != 1
                        && field[k] == bed
                        && field[k + 1] == 0.
                        && water[j] as f32 >= 0.03 * area_ml
                        && (water[j] - water[i]).abs() as f32 <= tolerance * area_ml
                        && field[k + 2].abs().max(field[k + 3].abs()) <= speed
                };
                if !cells.into_iter().all(quiet)
                    || ![
                        i - width,
                        i - width + 1,
                        i - 1,
                        i + 2,
                        i + width - 1,
                        i + width + 2,
                        i + 2 * width,
                        i + 2 * width + 1,
                    ]
                    .into_iter()
                    .all(quiet)
                {
                    continue;
                }
                let volume = cells.iter().map(|&j| water[j]).sum::<i64>();
                let level = bed + volume as f32 / (4. * area_ml);
                for j in cells {
                    surface[4 * j] = level;
                    layout[j] = 2;
                }
                blocks.push(i);
            }
        }
    }
    // The deck kernel uses signed 32-bit millilitres. Even with four
    // incoming transfers the bound is well below i32::MAX.
    let route = route.filter(|r| {
        r.routed() && width == 32 && n == 512 && water.iter().all(|v| *v <= 50_000_000)
    });
    let mut next = if route.is_some() {
        Vec::new()
    } else {
        water.to_vec()
    };
    let mut state = field.to_vec();
    // Adaptive redistribution and the routed kernel both consume the flux array.
    debug_assert!(FLUX || (detail.is_none() && route.is_none()));
    let mut flux = if !FLUX { Vec::new() } else { vec![0; 4 * n] };
    for i in 0..n {
        let k = 4 * i;
        let coarse = !layout.is_empty() && layout[i] == 2;
        for (axis, j) in [(0, i + 1), (1, i + width)] {
            if coarse && (if axis == 0 { i % width } else { i / width }).is_multiple_of(2) {
                continue;
            }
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
            // Perimeter segments retain fine width. The pressure
            // gradient uses the distance between volume centres.
            let distance = if layout.is_empty() {
                pitch
            } else {
                pitch * (1. + 0.5 * (u8::from(coarse) + u8::from(layout[j] == 2)) as f32)
            };
            let velocity = ((field[v] + 9.81 * seconds / distance * (a - b))
                / (1. + 0.58 * seconds))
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
            let pass = pores_by_cell.map_or(0.08, |p| {
                let mut fraction = 1.0_f32;
                for cell in [i, j] {
                    if field[4 * cell + 1] > 0. {
                        fraction = fraction.min(p[cell][1]);
                    }
                }
                fraction
            });
            let pores = pass * submerged;
            let open = head - submerged + pores;
            if open <= 0. {
                continue;
            }
            let amount = (velocity.abs() * seconds * pitch * open * 1e6).round() as i64;
            let limit = (water[src] / 4).min((head * area_ml * 0.25) as i64);
            let delta = if src == i {
                amount.min(limit)
            } else {
                -amount.min(limit)
            };
            if route.is_none() {
                next[i] -= delta;
                next[j] += delta;
            }
            state[v] = velocity;
            if FLUX {
                flux[k + axis] = delta;
                flux[v] = (delta as f64 * f64::from(pores / open)).round() as i64;
            }
        }
    }
    if let Some(worker) = route {
        let mut packet = Vec::with_capacity(n * 3);
        for (i, &ml) in water.iter().enumerate() {
            packet.extend([ml as i32, flux[4 * i] as i32, flux[4 * i + 1] as i32]);
        }
        next = worker
            .run(Kernel::Water, packet)?
            .into_iter()
            .map(i64::from)
            .collect();
    }
    for i in blocks {
        distribute(i, width, &mut next, &mut state, &mut flux);
    }
    if SURFACE {
        project_surface(pitch, &next, &state, &mut surface);
        if let Some(pores) = pores_by_cell {
            for (i, p) in pores.iter().enumerate() {
                let k = 4 * i;
                let depth = height(surface[k + 1], field[k + 1], p[0]);
                surface[k] = field[k].max(0.) + depth;
                surface[k + 1] = depth;
            }
        }
    }
    Some((
        GridStep {
            water: next,
            field: state,
            flux,
            surface,
        },
        layout,
    ))
}

// Export the shared volume at fine resolution for debris, rendering and
// probes. Reconstruct the four internal transfers so that any section,
// even one bisecting a block, accounts for every ml of redistribution.
fn distribute(i: usize, w: usize, next: &mut [i64], field: &mut [f32], flux: &mut [i64]) {
    let cells = [i, i + 1, i + w, i + w + 1];
    let sum = cells.iter().map(|&j| next[j]).sum::<i64>();
    let mut excess = [0; 4];
    for (k, j) in cells.into_iter().enumerate() {
        let share = sum / 4 + i64::from((k as i64) < sum % 4);
        excess[k] = next[j] - share;
        next[j] = share;
    }
    // Continuity fixes three degrees of freedom. Choose the last to
    // minimise squared departures from the interpolated perimeter flow.
    let mut predicted = [0; 4];
    for (k, (j, axis, stride)) in [(i, 0, 1), (i + w, 0, 1), (i, 1, w), (i + 1, 1, w)]
        .into_iter()
        .enumerate()
    {
        let face = 4 * j + axis;
        let offset = 4 * stride;
        field[face + 2] = 0.5 * (field[face + 2 - offset] + field[face + 2 + offset]);
        predicted[k] = (flux[face - offset] + flux[face + offset]) / 2;
    }
    let [a, b, c, _] = excess;
    let [top, bottom, left, right] = predicted;
    let u = (top + a + c - bottom + a - left + right - b) / 4;
    flux[4 * i] = u;
    flux[4 * (i + w)] = a + c - u;
    flux[4 * i + 1] = a - u;
    flux[4 * (i + 1) + 1] = b + u;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_channel_refines_and_rejoins_without_hidden_section_transfers() {
        let w = 12;
        let n = 8 * w;
        let mut water = vec![100_000; n];
        let mut field = vec![0.; n * 4];
        let mut detail = vec![0; n];
        let mut refined = false;
        let mut rejoined = false;
        let mut crossed = [false; 2];
        for t in 0..1200 {
            if t == 1 {
                for row in water.chunks_exact_mut(w) {
                    row[0] += 50000;
                    row[w - 1] -= 50000;
                }
            }
            let (r, map) = adaptive_grid_step(w, 0.5, &water, &field, 1. / 60., &detail).unwrap();
            let middle = 2 * w + 4;
            if t == 0 {
                assert_eq!(map[middle], 2);
                assert_eq!(water, r.water);
            } else if map[middle] == 0 {
                refined = true;
            } else if refined {
                rejoined = true;
            }
            for (k, x) in [4, 5].into_iter().enumerate() {
                let sent = (0..8).map(|z| r.flux[4 * (z * w + x)]).sum::<i64>();
                let gained = (0..n)
                    .filter(|i| i % w > x)
                    .map(|i| r.water[i] - water[i])
                    .sum::<i64>();
                assert_eq!(sent, gained);
                crossed[k] |= sent != 0 && map[2 * w + x] == 2;
            }
            for (i, &before) in water.iter().enumerate() {
                let mut net = -r.flux[4 * i] - r.flux[4 * i + 1];
                if i % w > 0 {
                    net += r.flux[4 * (i - 1)];
                }
                if i >= w {
                    net += r.flux[4 * (i - w) + 1];
                }
                assert_eq!(before + net, r.water[i]);
                assert!(r.water[i] >= 0);
            }
            assert_eq!(r.water.iter().sum::<i64>(), n as i64 * 100_000);
            water = r.water;
            field = r.field;
            detail = map;
        }
        assert!(refined && rejoined && crossed == [true, true]);
    }

    #[test]
    fn obstacles_dry_front_and_pins_break_a_previously_calm_patch() {
        let mut water = [100_001; 49];
        let mut field = [0.; 196];
        let mut hints = [2; 49];
        let sample = |w: &[i64], f: &[f32], h: &[u8]| {
            adaptive_grid_step(7, 0.5, w, f, 0.02, h).unwrap().1[16]
        };
        assert_eq!(sample(&water, &field, &hints), 2);
        for channel in 0..4 {
            field[4 * 15 + channel] = 0.5;
            assert_eq!(sample(&water, &field, &hints), 0);
            field[4 * 15 + channel] = 0.;
        }
        water[15] = 0;
        assert_eq!(sample(&water, &field, &hints), 0);
        field[4 * 15] = -1.;
        assert_eq!(sample(&water, &field, &hints), 0);
        field[4 * 15] = 0.;
        water[15] = 100_001;
        hints[17] = 1;
        assert_eq!(sample(&water, &field, &hints), 0);
        hints[17] = 3;
        assert!(adaptive_grid_step(7, 0.5, &water, &field, 0.02, &hints).is_none());
        assert!(adaptive_grid_step(7, 0.5, &water, &field, 0.02, &hints[..48]).is_none());
    }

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

/// Couple immersion samples to the velocity channels of a water grid. Each
/// ten-float record contains grid-local centre and point velocity (XYZ),
/// vertical extent, footprint area, frontal width and dry mass in SI units.
/// The returned force triples are applied at those points by the rigid solver.
/// Water volumes stay unchanged. Horizontal drag reacts on the sampled cell.
pub fn couple_debris(
    width: usize,
    pitch: f32,
    water: &[i64],
    field: &mut [f32],
    samples: &[f32],
    seconds: f32,
) -> Option<Vec<f32>> {
    let n = water.len();
    if !(1..=65536).contains(&n)
        || width == 0
        || !n.is_multiple_of(width)
        || field.len() != 4 * n
        || !(0.1..=10.).contains(&pitch)
        || !(0.0001..=0.05).contains(&seconds)
        || samples.len() > 40960
        || !samples.len().is_multiple_of(10)
        || samples.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
        || samples
            .chunks_exact(10)
            .any(|s| s[6..].iter().any(|v| *v <= 0.))
        || water.iter().any(|v| !(0..=1_000_000_000_000).contains(v))
        || field.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
    {
        return None;
    }
    let mut forces = vec![0.; samples.len() / 10 * 3];
    let mut hits = Vec::with_capacity(samples.len() / 10);
    let mut counts = vec![0u16; n];
    for (id, s) in samples.chunks_exact(10).enumerate() {
        let x = s[0] / pitch;
        let z = s[2] / pitch;
        if x < 0. || z < 0. || x >= width as f32 || z >= (n / width) as f32 {
            continue;
        }
        let i = z as usize * width + x as usize;
        if water[i] == 0 || field[4 * i] < 0. {
            continue;
        }
        let depth = water[i] as f32 / (pitch * pitch * 1e6);
        let wet = (depth + field[4 * i] - s[1] + 0.5 * s[6]).clamp(0., s[6].min(depth));
        if wet > 0. {
            counts[i] += 1;
            hits.push((id, i, wet));
        }
    }
    // Evaluate all samples against the same pre-step velocity. Share cell
    // inertia among overlapping samples to avoid reversing the relative flow.
    let mut impulse = vec![[0f32; 2]; n];
    for (id, i, wet) in hits {
        let s = &samples[id * 10..];
        let f = &mut forces[id * 3..];
        let displaced = 1000. * s[7] * wet;
        let m = water[i] as f32 / (1000. * f32::from(counts[i]));
        let reduced = m * s[9] / (m + s[9]);
        let dx = field[4 * i + 2] - s[3];
        let dz = field[4 * i + 3] - s[5];
        // Platform hypotf can round differently on macOS and Android.
        // Square in f64 and round once to keep the feedback field reproducible.
        let speed = (f64::from(dx).powi(2) + f64::from(dz).powi(2)).sqrt() as f32;
        let drag = (0.5 * 1000. * 1.35 * s[8] * wet * speed).min(reduced / seconds);
        f[0] = drag * dx;
        f[2] = drag * dz;
        f[1] = 9.81 * displaced - (3.5 * displaced).min(s[9] / seconds) * s[4];
        impulse[i][0] += seconds * f[0];
        impulse[i][1] += seconds * f[2];
    }
    for (i, p) in impulse.iter().enumerate() {
        if counts[i] > 0 {
            let mass = water[i] as f32 / 1000.;
            field[4 * i + 2] -= p[0] / mass;
            field[4 * i + 3] -= p[1] / mass;
        }
    }
    Some(forces)
}

#[cfg(test)]
mod coupling_tests {
    use super::couple_debris;

    #[test]
    fn drag_exchanges_impulse_and_partial_immersion_supports_the_dry_mass() {
        let sample = [0.5, 1., 0.5, 0., 0., 0., 0.4, 0.5, 1., 100.];
        let mut field = [0., 0., 0., 2.];
        let dt = 1. / 60.;
        let f = couple_debris(1, 1., &[1_000_000], &mut field, &sample, dt).unwrap();
        assert!((f[1] - 981.).abs() < 0.001 && f[2] > 0.);
        assert!((f[2] * dt - 1000. * (2. - field[3])).abs() < 0.001);
        assert!(field[3] > 0. && field[3] < 2.);
        let dry = couple_debris(1, 1., &[0], &mut field, &sample, dt).unwrap();
        assert_eq!(dry, [0.; 3]);
    }

    #[test]
    fn overlapping_samples_cannot_reverse_a_shallow_cell() {
        let mut field = [0., 0., 1., 0.];
        let sample = [0.5, 0., 0.5, 0., 0., 0., 0.2, 0.3, 1., 25.];
        let forces = couple_debris(1, 1., &[5_000], &mut field, &sample.repeat(100), 0.05).unwrap();
        assert!(field[2] >= 0. && field[2] < 1.);
        assert!(forces.chunks_exact(3).all(|f| f[0] == forces[0]));
        let old = field;
        assert!(couple_debris(1, 1., &[5_000], &mut field, &sample[..9], 0.05).is_none());
        assert_eq!(old, field);
    }
}
