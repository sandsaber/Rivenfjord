//! Stacked galleries with a separate free surface and momentum on each floor.
//! Each cut changes both the slab mesh and the vertical hydraulic connection.
use super::{archive, flood};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub const WIDTH: usize = 32;
pub const LENGTH: usize = 12;
pub const FLOORS: usize = 3;
pub const FLIGHT: usize = 30;
const N: usize = WIDTH * LENGTH;
const AREA_ML: f32 = 250_000.; // 0.5 m pitch, 1 m depth.
const LIMIT: i64 = 100_800_000;
const MAGIC: &[u8; 4] = b"RML1";

fn basin(i: usize) -> bool {
    (1..31).contains(&(i % WIDTH)) && (4..11).contains(&(i / WIDTH))
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Deck {
    ml: Vec<i64>,
    field: Vec<f32>,
    // Number of intact rock voxels under each cell, counted from the bottom.
    rock: Vec<u8>,
    // Only a freshly constructed level is known to be at rest. Restored
    // velocities may still carry momentum even if integer transfers round to 0.
    #[serde(skip)]
    resting: bool,
}

impl Deck {
    fn new(fill: i64) -> Self {
        let mut deck = Self {
            ml: vec![0; N],
            field: vec![0.; 4 * N],
            rock: vec![2; N],
            resting: true,
        };
        for i in 0..N {
            if basin(i) {
                deck.ml[i] = fill;
            } else {
                deck.field[i * 4] = -1.;
            }
        }
        deck
    }

    fn volume(&self) -> i64 {
        self.ml.iter().sum()
    }

    fn valid(&self, level: usize) -> bool {
        self.ml.len() == N
            && self.rock.len() == N
            && self.field.len() == 4 * N
            && (0..N).all(|i| {
                let f = &self.field[i * 4..i * 4 + 4];
                (0..=LIMIT).contains(&self.ml[i])
                    && self.rock[i] <= 2
                    && (self.rock[i] == 2 || (level + 1 < FLOORS && basin(i)))
                    && (basin(i) || self.ml[i] == 0)
                    && f[0] == if basin(i) { 0. } else { -1. }
                    && f[1] == 0.
                    && f[2].abs() <= 8.
                    && f[3].abs() <= 8.
            })
    }
}

#[derive(Serialize, Deserialize)]
struct Drop {
    level: usize,
    cell: usize,
    ml: i64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MineLevels {
    tick: u32,
    decks: [Deck; FLOORS],
    // Oldest first. A packet leaving on tick t lands on t + FLIGHT.
    flight: VecDeque<Vec<Drop>>,
}

impl Default for MineLevels {
    fn default() -> Self {
        Self {
            tick: 0,
            decks: [Deck::new(400_000), Deck::new(0), Deck::new(80_000)],
            flight: (0..FLIGHT).map(|_| Vec::new()).collect(),
        }
    }
}

impl MineLevels {
    pub fn tick(&self) -> u32 {
        self.tick
    }

    /// Remove one voxel layer within a half-open footprint. The foundation is permanent.
    pub fn strike(
        &mut self,
        level: usize,
        x: usize,
        z: usize,
        width: usize,
        length: usize,
    ) -> Option<usize> {
        if level >= FLOORS - 1
            || width == 0
            || length == 0
            || x.checked_add(width)? > WIDTH
            || z.checked_add(length)? > LENGTH
        {
            return None;
        }
        let mut removed = 0;
        for zz in z..z + length {
            for xx in x..x + width {
                let i = zz * WIDTH + xx;
                let rock = &mut self.decks[level].rock[i];
                if basin(i) && *rock > 0 {
                    *rock -= 1;
                    removed += 1;
                }
            }
        }
        Some(removed)
    }

    /// Padded ZXY bytes for VoxelMesherCubes. The uncut slab top is local y=0.
    pub fn slab(&self, level: usize) -> Option<Vec<u8>> {
        let deck = self.decks.get(level)?;
        let mut result = vec![0; (WIDTH + 2) * 4 * (LENGTH + 2)];
        for i in 0..N {
            let x = i % WIDTH;
            let z = i / WIDTH;
            let index = ((z + 1) * (WIDTH + 2) + x + 1) * 4;
            for y in 0..usize::from(deck.rock[i]) {
                result[index + y + 1] = if basin(i) && y == 0 {
                    7
                } else {
                    1 + ((x * 13 + z * 7 + level * 3 + y) % 5) as u8
                };
            }
        }
        Some(result)
    }

    pub fn surface(&self, level: usize) -> Option<Vec<f32>> {
        let d = self.decks.get(level)?;
        let mut out = d.field.clone();
        for (f, &v) in out.chunks_exact_mut(4).zip(&d.ml) {
            let h = v as f32 / AREA_ML;
            f[0] = h;
            f[1] = h;
        }
        Some(out)
    }

    pub fn parcels(&self) -> Vec<i64> {
        let mut out = Vec::new();
        for (age, group) in self.flight.iter().rev().enumerate() {
            for p in group {
                out.extend([p.level as i64, p.cell as i64, age as i64, p.ml]);
            }
        }
        out
    }

    fn volumes(&self) -> [i64; 5] {
        let mut ml = [
            self.decks[0].volume(),
            self.decks[1].volume(),
            self.decks[2].volume(),
            0,
            0,
        ];
        for p in self.flight.iter().flatten() {
            ml[3 + p.level] += p.ml;
        }
        ml
    }

    pub fn advance(&mut self, expected: u32) -> Option<[i64; 12]> {
        self.step(expected, false)
    }

    /// Dense control for comparing the optimized simulation with grid_step.
    pub fn advance_reference(&mut self, expected: u32) -> Option<[i64; 12]> {
        self.step(expected, true)
    }

    fn step(&mut self, expected: u32, reference: bool) -> Option<[i64; 12]> {
        if self.tick != expected {
            return None;
        }
        let tick = expected.checked_add(1)?;
        let mut landed = [0; 2];
        let mut leaving = [0; 2];
        let mut holes = [0; 2];
        for p in self.flight.pop_front()? {
            landed[p.level] += p.ml;
            let target = &mut self.decks[p.level + 1];
            target.ml[p.cell] += p.ml;
            target.resting = false;
        }
        let mut group = Vec::new();
        for (level, d) in self.decks.iter_mut().enumerate() {
            if level < FLOORS - 1 {
                for (i, v) in d.ml.iter_mut().enumerate() {
                    if d.rock[i] != 0 {
                        continue;
                    }
                    holes[level] += 1;
                    if *v == 0 {
                        continue;
                    }
                    // Free discharge through one cell, limited to available liquid.
                    let head = *v as f32 / AREA_ML;
                    let demand = 0.62 * AREA_ML * (2. * 9.81 * head).sqrt() / 30.;
                    let ml = (*v).min(demand.round() as i64);
                    *v -= ml;
                    leaving[level] += ml;
                    d.resting = false;
                    group.push(Drop { level, cell: i, ml });
                }
            }
            if reference {
                let next = flood::grid_step(WIDTH, 0.5, &d.ml, &d.field, 1. / 30.)?;
                d.ml = next.water;
                d.field = next.field;
            } else if !d.resting {
                (d.ml, d.field) = flood::grid_state_step(WIDTH, 0.5, &d.ml, &d.field, 1. / 30.)?;
            }
        }
        self.flight.push_back(group);
        self.tick = tick;
        let v = self.volumes();
        if v.iter().sum::<i64>() != LIMIT {
            return None;
        }
        Some([
            i64::from(tick),
            v[0],
            v[1],
            v[2],
            v[3],
            v[4],
            leaving[0],
            leaving[1],
            landed[0],
            landed[1],
            holes[0],
            holes[1],
        ])
    }

    pub fn snapshot(&self) -> Option<Vec<u8>> {
        Some(archive::pack(MAGIC, &serde_json::to_vec(self).ok()?))
    }

    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let raw = archive::unpack(MAGIC, bytes, 1024 * 1024).ok()?;
        let state: Self = serde_json::from_slice(&raw).ok()?;
        if state.tick == u32::MAX
            || state.flight.len() != FLIGHT
            || !state.decks.iter().enumerate().all(|(i, d)| d.valid(i))
        {
            return None;
        }
        for (age, group) in state.flight.iter().rev().enumerate() {
            if !group.is_empty() && age >= state.tick as usize {
                return None;
            }
            let mut last = None;
            for p in group {
                let id = (p.level, p.cell);
                if last.is_some_and(|prev| prev >= id)
                    || !(1..=LIMIT).contains(&p.ml)
                    || p.level >= FLOORS - 1
                    || p.cell >= N
                    || state.decks[p.level].rock[p.cell] != 0
                {
                    return None;
                }
                last = Some(id);
            }
        }
        (state.volumes().iter().sum::<i64>() == LIMIT).then_some(state)
    }
}
