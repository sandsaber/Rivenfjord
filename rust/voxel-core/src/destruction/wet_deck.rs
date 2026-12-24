//! A bounded 60 Hz experiment. One integer ledger owns water, including
//! pore water. Each grain belongs to the field, the sump or the excavation tally.
use super::{
    catalogue::Catalogue,
    deck_dispatch::{Backend, Dispatch, Kernel},
    flood,
    grains::{Grid, GRAVEL, ROCK, SAND},
    timber::{Beam, Condition},
    volume::Blueprint,
};
use crate::math::Box3i;
use std::{sync::Arc, time::Instant};

mod recovery;

const W: usize = 32;
const N: usize = W * 16;
const DT: f32 = 1. / 60.;
const CELL: f32 = 0.25;
const AREA_ML: f32 = 62500.;
const COUNT: i64 = 12 * 28 * 4;
const MASS: [f64; 2] = [3.125, 3.75];
const FORCE: f64 = (MASS[0] + MASS[1]) * COUNT as f64 * 9.81 / 6.;
const HIGH: i64 = 40000;
const LOW: i64 = 13750;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Loaded,
    Intact,
    Repaired,
}

#[derive(Clone)]
struct State {
    tick: i32,
    broken: i32,
    release: i32,
    water: Vec<i64>,
    field: Vec<f32>,
    surface: Vec<f32>,
    pores: Vec<[f32; 2]>,
    ledger: i64,
    grid: Grid,
    removed: [i64; 2],
    fatigue: f32,
    exported: [i64; 2],
    swept: i64,
    forces: Vec<f32>,
}

pub struct Deck {
    base: Arc<Blueprint>,
    pack: Arc<Catalogue>,
    beam: Beam,
    support: Support,
    braced: bool,
    state: State,
}

/// A local mid-fall checkpoint. Body transforms and velocities belong
/// to the rigid host. Only this fixture's original template can resume it.
pub struct Checkpoint {
    timber: Vec<u8>,
    state: State,
    support: Support,
    braced: bool,
    base: Arc<Blueprint>,
    pack: Arc<Catalogue>,
}

impl Checkpoint {
    pub fn resume(&self) -> Option<Deck> {
        Some(Deck {
            base: self.base.clone(),
            pack: self.pack.clone(),
            beam: Beam::restore(&self.base, self.pack.clone(), &self.timber).ok()?,
            state: self.state.clone(),
            support: self.support,
            braced: self.braced,
        })
    }
}

impl State {
    fn new(active: bool) -> Option<Self> {
        let mut grid = Grid::new(64, 4407, active)?;
        if !grid.fill(Box3i::from_coords(0, 0, 32, 64, 64, 1), ROCK) {
            return None;
        }
        for layer in 0..8 {
            if !grid.fill(
                Box3i::from_coords(22, 16 + layer, 2, 12, 1, 28),
                if layer % 2 == 0 { GRAVEL } else { SAND },
            ) {
                return None;
            }
        }
        let water: Vec<_> = (0..N)
            .map(|i| HIGH - (HIGH - LOW) * (i % W) as i64 / (W - 1) as i64)
            .collect();
        let ledger = water.iter().sum();
        let mut state = Self {
            tick: 0,
            broken: 0,
            release: 0,
            water,
            field: vec![0.; N * 4],
            surface: vec![0.; N],
            pores: vec![[1., 1.]; N],
            ledger,
            grid,
            removed: [0; 2],
            fatigue: 0.,
            exported: [0; 2],
            swept: 0,
            forces: vec![],
        };
        for _ in 0..360 {
            state.water_step(None)?;
        }
        Some(state)
    }

    fn mean(&self, x: usize) -> f32 {
        (0..16).map(|z| self.surface[W * z + x]).sum::<f32>() / 16.
    }

    fn water_step(&mut self, route: Option<&mut Dispatch<'_>>) -> Option<[i64; 4]> {
        let next = flood::porous_routed(W, CELL, &self.water, &self.field, DT, &self.pores, route)?;
        self.field = next.field;
        self.water = next.water;
        let mut totals = [0; 4];
        for z in 0..16 {
            let i = z * W;
            // Reservoirs impose equal heads across arms. Record both signs
            // of every exchange, including a surge returning to the inlet.
            for (slot, j, v) in [(0, i, HIGH), (1, i + W - 1, LOW)] {
                let exchange = v - self.water[j];
                totals[slot] += exchange;
                self.water[j] = v;
                self.ledger += exchange;
            }
            totals[2] += next.flux[4 * (i + 14)];
            totals[3] += next.flux[4 * (i + 14) + 2];
        }
        for i in 0..N {
            self.surface[i] = match i % W {
                0 => HIGH as f32 / AREA_ML,
                31 => LOW as f32 / AREA_ML,
                _ => next.surface[4 * i],
            };
        }
        (self.ledger == self.water.iter().sum::<i64>()).then_some(totals)
    }

    fn deposit(&mut self, worker: &mut Dispatch<'_>) -> Option<[i64; 2]> {
        let mut total = [0; 2];
        let packed = if worker.routed() {
            let mut input = Vec::with_capacity(N * 16);
            for i in 0..N {
                for dz in 0..2 {
                    for dx in 0..2 {
                        input.extend(self.grid.column_words((i % W) * 2 + dx, (i / W) * 2 + dz));
                    }
                }
            }
            Some(worker.run(Kernel::Deposit, input)?)
        } else {
            None
        };
        for i in 0..N {
            let mut n = [0; 2];
            if let Some(words) = &packed {
                n = [i64::from(words[i] & 65535), i64::from(words[i] >> 16)];
            } else {
                for dz in 0..2 {
                    for dx in 0..2 {
                        let [s, g] = self.grid.deposit((i % W) * 2 + dx, (i / W) * 2 + dz);
                        n[0] += i64::from(s);
                        n[1] += i64::from(g);
                    }
                }
            }
            let count = n[0] + n[1];
            let gravel = n[1] as f32 / count.max(1) as f32;
            self.field[4 * i + 1] = count as f32 * 0.125 / 4.;
            self.pores[i] = [0.4, 0.035 + 0.125 * gravel];
            total[0] += n[0];
            total[1] += n[1];
        }
        Some(total)
    }

    fn clear_lane(&mut self) {
        for z in 24..32 {
            for x in 0..64 {
                while let Some(m) = self.grid.scoop(x, z, 0) {
                    self.removed[m as usize - 1] += 1;
                }
            }
        }
    }

    fn transport(&mut self) -> i64 {
        // A separate surface substep uses disjoint horizontal pairs.
        // Check the upstream free surface and the signed local face speed.
        let mut moved = 0;
        let head = self.mean(9) - self.mean(19);
        let seepage = head.signum() * (2. * 9.81 * head.abs()).sqrt();
        for z in 9..23 {
            for x in (4 + (self.tick as usize % 2)..46).step_by(2) {
                let i = z / 2 * W + x / 2;
                let v = self.field[4 * i + 2] + seepage;
                let src = if v >= 0. { x } else { x + 1 };
                let h = self.grid.deposit(src, z).iter().sum::<u32>();
                if h == 0
                    || self.water[i] == 0
                    || self.surface[i] + 0.25 < (h - 1) as f32 * 0.125
                    || v.abs() < 0.08
                {
                    continue;
                }
                let direction = if v >= 0. { 1 } else { -1 };
                if self.grid.scoop(src, z, direction).is_some() {
                    self.field[4 * i + 2] *= 0.99;
                    moved += 1;
                }
            }
        }
        // A downstream collection sump removes grains that leave the test reach.
        for z in 9..23 {
            if let Some(id) = self.grid.scoop(45, z, 0) {
                self.exported[id as usize - 1] += 1;
            }
        }
        self.swept += moved;
        moved
    }

    fn immerse(&mut self, samples: &[f32]) -> Option<()> {
        // Estimate immersion using the last free surface. Push wet volume
        // into an equivalent floor height, never into the water ledger.
        for i in 0..N {
            self.field[4 * i] = self.surface[i] - self.water[i] as f32 / AREA_ML;
        }
        self.forces = flood::couple_debris(W, CELL, &self.water, &mut self.field, samples, DT)?;
        for column in self.field.chunks_exact_mut(4) {
            column[0] = 0.;
        }
        for s in samples.chunks_exact(10) {
            let x = (s[0] / CELL).floor() as i32;
            let z = (s[2] / CELL).floor() as i32;
            if !(1..31).contains(&x) || !(0..16).contains(&z) {
                continue;
            }
            let i = z as usize * W + x as usize;
            let wet = (self.surface[i] - s[1] + 0.5 * s[6])
                .clamp(0., s[6].min(self.water[i] as f32 / AREA_ML));
            self.field[4 * i] = (self.field[4 * i] + wet * s[7] / (CELL * CELL)).min(0.35);
        }
        Some(())
    }
}

impl Deck {
    /// Six equal beams share a load and a split pattern. The host gives
    /// the twelve half-beams distinct rigid owners at the release tick.
    pub fn new(
        base: &Arc<Blueprint>,
        pack: Arc<Catalogue>,
        key: &str,
        wet: bool,
        support: Support,
        braced: bool,
        active: bool,
    ) -> Option<Self> {
        let mut beam = Beam::new(base, pack.clone(), key, 0).ok()?;
        beam.set_condition(Condition {
            wet,
            ..Default::default()
        })
        .ok()?;
        if base.pitch() != 0.125 || beam.parts()[0].solid_count() != 128 {
            return None;
        }
        Some(Self {
            base: base.clone(),
            pack,
            beam,
            support,
            braced,
            state: State::new(active)?,
        })
    }

    pub fn checkpoint(&self) -> Option<Checkpoint> {
        Some(Checkpoint {
            timber: self.beam.save().ok()?,
            state: self.state.clone(),
            support: self.support,
            braced: self.braced,
            base: self.base.clone(),
            pack: self.pack.clone(),
        })
    }

    pub fn surface(&self) -> &[f32] {
        &self.state.surface
    }
    pub fn bed(&self) -> Vec<f32> {
        self.state.field.chunks_exact(4).map(|p| p[1]).collect()
    }
    pub fn particles(&self) -> Vec<[i32; 4]> {
        self.state.grid.particles()
    }
    pub fn forces(&self) -> &[f32] {
        &self.state.forces
    }
    pub fn same_state(&self, other: &Self) -> bool {
        let (a, b) = (&self.state, &other.state);
        a.tick == b.tick
            && a.water == b.water
            && a.field == b.field
            && a.grid.same_cells(&b.grid)
            && a.removed == b.removed
            && a.exported == b.exported
            && a.broken == b.broken
            && a.release == b.release
            && a.fatigue == b.fatigue
            && a.swept == b.swept
    }

    pub fn step(&mut self, samples: &[f32]) -> Option<Vec<i64>> {
        self.step_with(samples, &mut Dispatch::new(Backend::Direct, false))
    }

    /// The caller supplies one synchronous route per tick. The reference
    /// keeps its original in-place loops and requires no packets.
    pub fn step_with(&mut self, samples: &[f32], route: &mut Dispatch<'_>) -> Option<Vec<i64>> {
        let s = &mut self.state;
        if s.tick >= 540
            || (!samples.is_empty()
                && (s.broken == 0
                    || samples.len() != 12 * 8 * 10
                    || samples.chunks_exact(10).any(|p| {
                        p.iter().any(|v| !v.is_finite() || v.abs() > 1000.)
                            || p[6..].iter().any(|v| *v <= 0.)
                    })))
        {
            return None;
        }
        let start = Instant::now();
        s.tick += 1;
        let t = s.tick;
        let load_tick = if s.broken == 0 { t } else { s.broken };
        let mut load = FORCE.min(f64::from((load_tick - 96).max(0)) * 200.);
        if self.support == Support::Intact || (self.support == Support::Repaired && t >= 110) {
            load = 0.;
        }
        let mut moved = 0;
        let mut visited = 0;
        if s.broken == 0 && self.beam.apply_routed(load, true, Some(route)).ok()? {
            if self.beam.parts().len() != 2
                || self.beam.parts().iter().any(|p| p.solid_count() != 64)
            {
                return None;
            }
            s.broken = t;
        }
        if s.broken != 0 {
            if t == 420 {
                s.clear_lane();
            }
            // Restrict descent to every second tick in the wet bed.
            if t - s.broken < 12 || (t - s.broken) % 2 == 0 {
                let step = s.grid.step();
                moved = step.moved;
                visited = step.visited;
            }
        }
        let mut drift = 0;
        if s.release != 0 {
            drift = s.transport();
        }
        let gather = Instant::now();
        let deposited = if s.broken != 0 {
            s.deposit(route)?
        } else {
            [0, 0]
        };
        let regroup = gather.elapsed().as_nanos();
        s.immerse(samples)?;
        let [inlet, outlet, flux, pore] = s.water_step(Some(route))?;
        let head = s.mean(9) - s.mean(19);
        // Accumulate excess head only on a real deposit. Reinforcement
        // pins its surface against erosion but still permits seepage.
        if !self.braced && s.release == 0 && deposited.iter().sum::<i64>() > COUNT {
            s.fatigue = ((head - 0.18) * DT + s.fatigue).max(0.);
            if s.fatigue > 0.175 && head > 0.18 {
                s.release = t;
            }
        }
        let inv = s.grid.inventory();
        if inv[0] + s.removed[0] + s.exported[0] != COUNT
            || inv[1] + s.removed[1] + s.exported[1] != COUNT
        {
            return None;
        }
        let cap = self.beam.capacity(true).ok()?;
        let ms = |m: f32| (m * 1000.).round() as i64;
        Some(vec![
            t as i64,
            s.broken as i64,
            s.release as i64,
            load.round() as i64,
            cap.failure_n.round() as i64,
            (cap.mass_kg * 1000.).round() as i64,
            inv[0],
            inv[1],
            s.removed[0],
            s.removed[1],
            deposited[0],
            deposited[1],
            moved as i64,
            visited as i64,
            drift,
            s.swept,
            ms(s.mean(9)),
            ms(s.mean(19)),
            s.ledger,
            inlet,
            outlet,
            flux,
            pore,
            regroup as i64,
            start.elapsed().as_nanos() as i64,
            s.exported[0],
            s.exported[1],
        ])
    }
}
