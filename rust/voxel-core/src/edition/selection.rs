//! Synchronous cost selection for the bounded palette replay. Both paths
//! publish the same face and occupancy arrays, so switching never needs a
//! second, already-warm copy of the world.
use super::journal::{Change, Journal, FINISH, OCCUPANCY};
use crate::destruction::surface;
use std::time::Instant;

type Features = [f64; 6];
const LIMIT: usize = 256;
const LOCAL: usize = 1;

#[derive(Clone, Copy, Default)]
struct Fit {
    weights: Features,
    error: f64,
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or_default()
}

impl Fit {
    fn predict(&self, x: Features) -> f64 {
        self.weights
            .iter()
            .zip(x)
            .map(|(w, x)| w * x)
            .sum::<f64>()
            .max(0.)
    }

    // Ridge regression in normalized units. Positive regularization also
    // covers a calibration set with no boundary or no finish transitions.
    fn estimate(samples: &[(Features, f64)]) -> Option<Self> {
        if samples.len() < 12 {
            return None;
        }
        let mut a = [[0.; 7]; 6];
        for &(x, y) in samples {
            for i in 0..6 {
                for j in 0..6 {
                    a[i][j] += x[i] * x[j];
                }
                a[i][6] += x[i] * y;
            }
        }
        for (i, row) in a.iter_mut().enumerate() {
            row[i] += 0.001;
        }
        for i in 0..6 {
            let divisor = a[i][i];
            for v in &mut a[i] {
                *v /= divisor;
            }
            let pivot = a[i];
            for (j, row) in a.iter_mut().enumerate() {
                if j == i {
                    continue;
                }
                let scale = row[i];
                for (v, p) in row.iter_mut().zip(pivot) {
                    *v -= scale * p;
                }
            }
        }
        let mut fit = Self {
            weights: a.map(|r| r[6]),
            error: 0.,
        };
        if !fit.weights.iter().all(|v| v.is_finite()) {
            return None;
        }
        fit.error = median(
            samples
                .iter()
                .map(|&(x, y)| (y - fit.predict(x)).abs())
                .collect(),
        );
        Some(fit)
    }
}

#[derive(Default, Clone, Copy)]
struct Model {
    paths: [Fit; 2],
    // Cost of entering each mode from its opposite.
    entry: [f64; 2],
}

impl Model {
    fn choose(&self, x: Features, current: usize) -> (usize, [f64; 2]) {
        let mut price = self.paths.map(|f| f.predict(x));
        price[1 - current] += self.entry[1 - current];
        let margin = self.paths[0].error + self.paths[1].error;
        let switch = price[1 - current] + margin < price[current];
        (if switch { 1 - current } else { current }, price)
    }
}

#[derive(Clone, Copy)]
struct Observation {
    factors: Features,
    mode: usize,
    times: [u64; 2],
    transition: u64,
    changed: bool,
}

fn inputs(mut x: Features, rich: bool, consumer: usize, local: bool) -> Features {
    if !local {
        x[2] = 0.;
        x[3] = 0.;
        x[4] = 0.;
    }
    if !rich || consumer == 1 {
        x[4] = 0.;
        x[5] = 0.;
    }
    x
}

#[derive(Default)]
pub struct Calibration {
    rows: Vec<Observation>,
    models: Option<[[Model; 2]; 2]>,
}

impl Calibration {
    pub fn fit(&mut self) -> Option<Vec<f64>> {
        let mut models = [[Model::default(); 2]; 2];
        let mut result = Vec::new();
        for (rich, models) in models.iter_mut().enumerate() {
            for (consumer, model) in models.iter_mut().enumerate() {
                for mode in 0..2 {
                    let trials: Vec<_> = self.rows.iter().filter(|r| r.mode == mode).collect();
                    let samples: Vec<_> = trials
                        .iter()
                        .map(|r| {
                            (
                                inputs(r.factors, rich != 0, consumer, mode == LOCAL),
                                r.times[consumer] as f64,
                            )
                        })
                        .collect();
                    let fit = Fit::estimate(&samples)?;
                    model.paths[mode] = fit;
                    if consumer == 0 {
                        let costs: Vec<_> = trials
                            .iter()
                            .filter(|r| r.changed)
                            .map(|r| r.transition as f64)
                            .collect();
                        if costs.len() < 3 {
                            return None;
                        }
                        model.entry[mode] = median(costs);
                    }
                    result.extend(fit.weights);
                    result.extend([fit.error, model.entry[mode]]);
                }
            }
        }
        self.models = Some(models);
        self.rows.clear();
        Some(result)
    }

    /// The offline path may see the full trace. Inactive ticks cannot
    /// change modes. Start full and pay both directional transitions.
    pub fn offline(&self, costs: &[i64]) -> Option<Vec<i32>> {
        let model = self.models.as_ref()?[0];
        if !costs.len().is_multiple_of(4) || costs.len() > 4 * 4096 || costs.iter().any(|&v| v < 0)
        {
            return None;
        }
        let mut path = vec![0; costs.len() / 4];
        for (c, m) in model.iter().enumerate() {
            let mut last = [0., f64::INFINITY];
            let mut parents = Vec::new();
            for row in costs.chunks_exact(4) {
                let mut from = [0, 1];
                let mut next = last;
                if row[c] > 0 || row[c + 2] > 0 {
                    for mode in 0..2 {
                        let switch = last[1 - mode] + m.entry[mode];
                        if switch < last[mode] {
                            from[mode] = 1 - mode;
                            next[mode] = switch;
                        }
                        next[mode] += row[c + 2 * mode] as f64;
                    }
                }
                parents.push(from);
                last = next;
            }
            let mut chosen = usize::from(last[1] < last[0]);
            for (slot, from) in path.iter_mut().zip(parents).rev() {
                *slot |= (chosen as i32) << c;
                chosen = from[chosen];
            }
        }
        Some(path)
    }
}

pub struct Grid {
    n: usize,
    cells: Vec<i32>,
    masks: Vec<i32>,
    columns: Vec<u64>,
    pending: Option<Vec<u64>>,
    journal: Journal,
    revision: i64,
    modes: [usize; 2],
}

fn ns(start: Instant) -> u64 {
    start.elapsed().as_nanos() as u64
}

fn column(row: &[i32]) -> u64 {
    row.iter()
        .enumerate()
        .fold(0, |bits, (y, &v)| bits | (u64::from(v != 0) << y))
}

impl Grid {
    pub fn new(n: usize, materials: &[u8]) -> Option<Self> {
        if !(16..=64).contains(&n) || !n.is_multiple_of(16) || materials.len() != n.pow(3) {
            return None;
        }
        let cells: Vec<_> = materials.iter().map(|&v| i32::from(v)).collect();
        let mut masks = vec![0; cells.len()];
        surface::face_masks(&cells, n, &mut masks);
        let columns = cells.chunks_exact(n).map(column).collect();
        Some(Self {
            n,
            cells,
            masks,
            columns,
            pending: None,
            journal: Journal::default(),
            revision: 0,
            modes: [0; 2],
        })
    }

    pub fn instances(&self) -> Option<Vec<f32>> {
        surface::emit_instances(&self.cells, self.n, &self.masks)
    }

    pub fn occupied(&self, p: [i32; 3]) -> Option<bool> {
        if p.iter().any(|&x| x < 0 || x as usize >= self.n) {
            return None;
        }
        Some(self.columns[p[2] as usize * self.n + p[0] as usize] & (1u64 << p[1]) != 0)
    }

    pub fn matches(&self, source: &[u8]) -> bool {
        let mut masks = vec![0; self.masks.len()];
        self.cells
            .iter()
            .copied()
            .eq(source.iter().map(|&v| i32::from(v)))
            && surface::face_masks(&self.cells, self.n, &mut masks)
            && self.masks == masks
            && self
                .cells
                .iter()
                .enumerate()
                .all(|(i, &v)| (self.columns[i / self.n] & (1u64 << (i % self.n)) != 0) == (v != 0))
    }

    fn local_faces(&mut self, flips: &[usize]) -> usize {
        let Some(marks) = self.pending.as_mut() else {
            return 0;
        };
        let n = self.n;
        for &i in flips {
            let col = i / n;
            let bit = 1u64 << (i % n);
            marks[col] |= bit | (bit << 1) | (bit >> 1);
            if !col.is_multiple_of(n) {
                marks[col - 1] |= bit;
            }
            if col % n + 1 < n {
                marks[col + 1] |= bit;
            }
            if col >= n {
                marks[col - n] |= bit;
            }
            if col + n < marks.len() {
                marks[col + n] |= bit;
            }
        }
        let mut touched = 0;
        for (col, word) in marks.iter_mut().enumerate() {
            let mut bits = std::mem::take(word) & (u64::MAX >> (64 - n));
            touched += bits.count_ones() as usize;
            while bits != 0 {
                let y = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let i = col * n + y;
                self.masks[i] = surface::mask_at(&self.cells, n, col % n, y, col / n);
            }
        }
        touched
    }

    /// Bound the local halo by seven visits per edit. Large batches
    /// use full masks, while columns can still toggle one bit per edit.
    /// No calibration or feature pass is needed. No-op rows can only
    /// make the estimate conservative.
    pub fn apply(&mut self, expected: i64, rows: &[i32]) -> Option<Vec<i64>> {
        let mode = if rows.len() <= self.cells.len() / 8 {
            3
        } else if rows.len() <= self.cells.len() / 4 {
            2
        } else {
            0
        };
        self.update(expected, rows, mode, &mut Calibration::default())
    }

    /// Rows are strictly increasing ZXY indices in the upper bits, with
    /// a palette byte in the low bits. Reject stale or duplicate batches
    /// before touching the world. Strategies 0..3 force two bits, 4 and 5
    /// run the fitted policies, and 6/7 collect full/local calibration.
    pub fn update(
        &mut self,
        expected: i64,
        rows: &[i32],
        strategy: i32,
        cal: &mut Calibration,
    ) -> Option<Vec<i64>> {
        let start = Instant::now();
        if self.revision != expected
            || !(0..=7).contains(&strategy)
            || rows.len() > 65536
            || rows.iter().any(|&r| (r as usize >> 8) >= self.cells.len())
            || rows.windows(2).any(|p| p[0] >> 8 >= p[1] >> 8)
            || (strategy >= 6 && (cal.models.is_some() || cal.rows.len() >= LIMIT))
        {
            return None;
        }
        let next = expected.checked_add(1)?;
        let n = self.n;
        let mut flips = Vec::with_capacity(rows.len());
        let mut changes = Vec::with_capacity(rows.len());
        for &r in rows {
            let i = r as usize >> 8;
            let before = self.cells[i];
            let after = r & 255;
            if before == after {
                continue;
            }
            let flip = (before == 0) != (after == 0);
            if flip {
                flips.push(i);
            }
            changes.push(Change {
                cell: [(i / n % n) as i32, (i % n) as i32, (i / n / n) as i32],
                mask: if flip { OCCUPANCY | FINISH } else { FINISH },
                before,
                after,
            });
        }
        let edits = self.journal.record(next, changes)?;
        let rich = strategy >= 5;
        let feature_start = Instant::now();
        let (b, df, sample) = if strategy >= 4 && !flips.is_empty() {
            features(&self.cells, n, &flips, rich)
        } else {
            (0, 0, 0)
        };
        let feature_ns = ns(feature_start);
        for &r in rows {
            self.cells[r as usize >> 8] = r & 255;
        }
        self.revision = next;
        let k = flips.len();
        let x = [
            1.,
            self.cells.len() as f64 / 4096.,
            k as f64 / 4096.,
            b as f64 / 4096.,
            df as f64 / 4096.,
            sample as f64 / 256. * self.cells.len() as f64 / 4096.,
        ];
        let previous = self.modes;
        let mut prices = [0i64; 4];
        let mut times = [0; 2];
        let mut affected = 0;
        let mut conversion = 0;
        if k != 0 {
            for (c, selected) in self.modes.iter_mut().enumerate() {
                *selected = match strategy {
                    0..=3 => (strategy as usize >> c) & 1,
                    6 | 7 => strategy as usize - 6,
                    _ => {
                        if let Some(models) = &cal.models {
                            let m = models[usize::from(rich)][c];
                            let (mode, cost) = m.choose(x, *selected);
                            prices[c * 2] = cost[0] as i64;
                            prices[c * 2 + 1] = cost[1] as i64;
                            mode
                        } else {
                            0
                        }
                    }
                }
            }
            if self.modes[0] != previous[0] {
                let t = Instant::now();
                self.pending = (self.modes[0] == LOCAL).then(|| vec![0; n * n]);
                conversion = ns(t);
            }
            let t = Instant::now();
            if self.modes[0] == LOCAL {
                affected = self.local_faces(&flips);
            } else {
                surface::face_masks(&self.cells, n, &mut self.masks);
                affected = self.cells.len();
            }
            times[0] = ns(t);
            let t = Instant::now();
            if self.modes[1] == LOCAL {
                for &i in &flips {
                    self.columns[i / n] ^= 1 << (i % n);
                }
            } else {
                for (bits, row) in self.columns.iter_mut().zip(self.cells.chunks_exact(n)) {
                    *bits = column(row);
                }
            }
            times[1] = ns(t);
            if strategy >= 6 {
                cal.rows.push(Observation {
                    factors: x,
                    mode: self.modes[0],
                    times,
                    transition: conversion,
                    changed: previous[0] != self.modes[0],
                });
            }
        }
        let mut result = vec![
            edits as i64,
            k as i64,
            b as i64,
            df as i64,
            sample as i64,
            (self.modes[0] + 2 * self.modes[1]) as i64,
            affected as i64,
            feature_ns as i64,
            conversion as i64,
            times[0] as i64,
            times[1] as i64,
            ns(start) as i64,
        ];
        result.extend(prices);
        Some(result)
    }
}

// K counts occupancy flips. B counts changed cells incident on block
// boundaries. The extended feature counts signed face changes exactly.
fn features(cells: &[i32], n: usize, flips: &[usize], rich: bool) -> (usize, usize, usize) {
    let mut b = 0;
    let mut df = 0;
    let mut delta = if rich {
        vec![0i8; cells.len()]
    } else {
        Vec::new()
    };
    for &i in flips {
        let (x, y, z) = (i / n % n, i % n, i / n / n);
        b += usize::from([x, y, z].iter().any(|v| matches!(v % 16, 0 | 15)));
        if rich {
            let sign = if cells[i] == 0 { 1 } else { -1 };
            df += 6;
            for (coord, stride) in [(y, 1), (x, n), (z, n * n)] {
                if coord > 0 && delta[i - stride] == sign {
                    df -= 2;
                }
            }
            delta[i] = sign;
        }
    }
    let mut sample = 0;
    if rich {
        for j in 0..256 {
            let i = (j * 1009 + 17) % cells.len();
            sample += usize::from(cells[i] != 0);
        }
    }
    (b, df, sample)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_default_covers_thresholds_reversals_and_invalid_rows() {
        let mut cells = vec![0; 4096];
        let mut grid = Grid::new(16, &cells).unwrap();
        for (tick, (count, mode)) in [(512, 3), (513, 2), (1024, 2), (1025, 0), (1, 3)]
            .into_iter()
            .enumerate()
        {
            let rows: Vec<_> = (0..count)
                .map(|i| {
                    cells[i] ^= 1;
                    ((i as i32) << 8) | i32::from(cells[i])
                })
                .collect();
            assert!(grid.apply(tick as i64, &[1, 2]).is_none());
            let result = grid.apply(tick as i64, &rows).unwrap();
            assert_eq!(result[5], mode);
            assert!(grid.matches(&cells));
            assert!(grid.apply(tick as i64, &rows).is_none());
        }
    }

    #[test]
    fn exact_boundary_and_mixed_signs() {
        let mut cells = vec![0; 32 * 32 * 32];
        assert_eq!(features(&cells, 32, &[15, 16], true).1, 10);
        cells[16] = 1;
        assert_eq!(features(&cells, 32, &[15, 16], true).1, 12);
        assert_eq!(features(&cells, 32, &[31, 32], true).1, 12);
        let square: Vec<_> = (0..6)
            .flat_map(|x| (0..6).map(move |y| x * 32 + y))
            .collect();
        assert_eq!(features(&cells, 32, &square, true).1, 96);
    }

    #[test]
    fn stale_duplicate_and_out_of_bounds_edits_are_atomic() {
        let mut cal = Calibration::default();
        let data = vec![0; 4096];
        let mut grid = Grid::new(16, &data).unwrap();
        for (tick, rows) in [
            (1, vec![1]),
            (0, vec![1, 2]),
            (0, vec![256, 1]),
            (0, vec![1, -1]),
            (0, vec![4096 << 8]),
        ] {
            assert!(grid.update(tick, &rows, 4, &mut cal).is_none());
            assert!(grid.matches(&data));
        }
        let cold = grid.update(0, &[1], 4, &mut cal).unwrap();
        assert_eq!(cold[5], 0);
        let finish = grid.update(1, &[3], 3, &mut cal).unwrap();
        assert_eq!(&finish[..2], &[1, 0]);
        assert_eq!(grid.instances().unwrap()[14], 3.);
    }

    #[test]
    fn switches_preserve_borders_and_quiet_ticks() {
        let mut seed = 4109u32;
        for side in [16, 32, 48, 64] {
            let mut cells = vec![0; side * side * side];
            let mut grid = Grid::new(side, &cells).unwrap();
            let mut cal = Calibration::default();
            for tick in 0..28 {
                let mut rows = Vec::new();
                for (i, c) in cells.iter_mut().enumerate() {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    if tick % 5 != 4 && seed % 101 < if tick % 3 == 0 { 14 } else { 1 } {
                        *c = ((seed >> 24) % 4) as u8;
                        rows.push(((i as i32) << 8) | i32::from(*c));
                    }
                }
                let result = grid.update(tick, &rows, tick as i32 % 4, &mut cal).unwrap();
                assert!(grid.matches(&cells));
                if rows.is_empty() {
                    assert_eq!(result[8..11], [0, 0, 0]);
                }
            }
        }
    }

    #[test]
    fn fit_recovers_linear_prices_and_fallback() {
        let samples: Vec<_> = (1..50)
            .map(|k| ([1., 0., k as f64, 0., 0., 0.], (3 * k + 8) as f64))
            .collect();
        let f = Fit::estimate(&samples).unwrap();
        assert!((f.predict([1., 0., 7., 0., 0., 0.]) - 29.).abs() < 0.01);
        assert!(Fit::estimate(&samples[..2]).is_none());
        let mut m = Model::default();
        m.paths[0].weights[0] = 10.;
        m.paths[1].weights[0] = 5.;
        m.paths[0].error = 2.;
        m.entry = [0., 3.];
        assert_eq!(m.choose([1.; 6], 0).0, 0);
        m.entry[1] = 2.;
        assert_eq!(m.choose([1.; 6], 0).0, 1);
    }

    #[test]
    fn offline_pays_both_directions_and_never_switches_on_idle() {
        let m = Model {
            entry: [6., 8.],
            ..Default::default()
        };
        let cal = Calibration {
            models: Some([[m; 2]; 2]),
            ..Default::default()
        };
        let a = [10, 4, 5, 8];
        let b = [1, 4, 60, 8];
        let quiet = [0; 4];
        assert_eq!(cal.offline(&[a, b].concat()).unwrap(), [0, 0]);
        assert_eq!(
            cal.offline(&[a, a, quiet, a, b].concat()).unwrap(),
            [1, 1, 1, 1, 0]
        );
    }
}
