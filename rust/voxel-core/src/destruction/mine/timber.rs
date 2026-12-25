//! Cross ties in the guided rail channel. Integer millimetres and mm/s
//! keep contact and recovery decisions independent of the renderer.
use super::{flood, STEP, WIDTH};
use serde::{Deserialize, Serialize};

pub const FACE: usize = 22;
pub const LIMIT_N: i32 = 5500;
const SIDE: i32 = 280;
const STOP: i32 = FACE as i32 * 400 - SIDE / 2;
const END: i32 = 46 * 400 - SIDE / 2;
const MASS: f32 = 55.;
const DT: f32 = 1. / 30.;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tie {
    pub z: i32,
    pub y: i32,
    pub vz: i32,
    pub vy: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rack {
    pub ties: [Tie; 4],
    pub fixed: bool,
    pub caught: u8,
    pub load_n: i32,
    pub filtered_n: i32,
    pub released: u32,
}

impl Rack {
    pub(super) fn new(fixed: bool) -> Self {
        Self {
            ties: std::array::from_fn(|i| Tie {
                z: 8400 - i as i32 * 400,
                y: 140,
                vz: 0,
                vy: 0,
            }),
            fixed,
            caught: 0,
            load_n: 0,
            filtered_n: 0,
            released: 0,
        }
    }

    pub(super) fn crest(&self) -> f32 {
        f32::from(self.caught) * 0.28
    }

    pub(super) fn valid(&self, tick: u32) -> bool {
        let end = if self.released == 0 { STOP } else { END };
        let contacts = self
            .ties
            .iter()
            .enumerate()
            .filter(|(i, t)| t.z == STOP - *i as i32 * SIDE)
            .count() as u8;
        let phase_ok = if self.released == 0 {
            self.caught == contacts
        } else {
            self.caught == 0 && self.load_n > LIMIT_N && self.filtered_n > LIMIT_N
        };
        phase_ok
            && self.released <= tick
            && (!self.fixed || self.released == 0)
            && (0..=10_000_000).contains(&self.load_n)
            && (0..=10_000_000).contains(&self.filtered_n)
            && self.ties.iter().all(|t| {
                (6940..=end).contains(&t.z)
                    && (140..=3000).contains(&t.y)
                    && (-8000..=8000).contains(&t.vz)
                    && (-8000..=8000).contains(&t.vy)
            })
            && self
                .ties
                .windows(2)
                .all(|pair| pair[0].z - pair[1].z >= SIDE)
    }

    // Integrate water pressure on the wet part of each obstructed strip.
    fn pressure(&mut self, water: &[i64], tick: u32) {
        let h = f64::from(self.caught) * 0.28;
        let force = |ml: i64| {
            let depth = ml as f64 / 160000.;
            let wet = depth.min(h);
            9810. * 0.36 * wet * (depth - 0.5 * wet)
        };
        let mut net = 0.;
        for x in 6..10 {
            net += force(water[(FACE - 1) * WIDTH + x]) - force(water[(FACE + 1) * WIDTH + x]);
        }
        self.load_n = net.round().max(0.) as i32;
        self.filtered_n += (self.load_n - self.filtered_n) / 8;
        if !self.fixed && self.caught >= 2 && self.load_n > LIMIT_N && self.filtered_n > LIMIT_N {
            self.released = tick;
            // Impulse from the failed catcher over one physics step.
            let dv =
                (self.load_n as f32 * DT * 1000. / (MASS * f32::from(self.caught))).round() as i32;
            for tie in &mut self.ties[..self.caught as usize] {
                tie.vz = (tie.vz + dv).clamp(0, 8000);
            }
            self.caught = 0;
        }
    }

    pub(super) fn step(&mut self, tick: u32, water: &[i64], field: &mut [f32]) -> Option<()> {
        let mut samples = [0.; 160];
        for (i, tie) in self.ties.iter().enumerate() {
            for j in 0..4 {
                let k = 10 * (4 * i + j);
                samples[k..k + 10].copy_from_slice(&[
                    (6.5 + j as f32) * STEP,
                    tie.y as f32 * 0.001,
                    tie.z as f32 * 0.001,
                    0.,
                    tie.vy as f32 * 0.001,
                    tie.vz as f32 * 0.001,
                    0.28,
                    0.36 * 0.28,
                    0.36,
                    MASS * 0.25,
                ]);
            }
        }
        let forces = flood::couple_debris(WIDTH, STEP, water, field, &samples, DT)?;
        let mut stop = if self.released == 0 { STOP } else { END };
        self.caught = 0;
        for (i, tie) in self.ties.iter_mut().enumerate() {
            let force = |axis: usize| {
                forces[12 * i..12 * (i + 1)]
                    .chunks_exact(3)
                    .map(|p| p[axis])
                    .sum::<f32>()
            };
            let velocity =
                |old: i32, acc: f32| (old + (acc * DT * 1000.).round() as i32).clamp(-8000, 8000);
            tie.vy = velocity(tie.vy, force(1) / MASS - 9.81);
            tie.vz = velocity(tie.vz, force(2) / MASS);
            tie.y = (tie.y + tie.vy / 30).clamp(140, 3000);
            if tie.y == 140 || tie.y == 3000 {
                tie.vy = 0;
            }
            let lower = 6940 + (3 - i as i32) * SIDE;
            let next = tie.z + tie.vz / 30;
            tie.z = next.clamp(lower, stop);
            if next >= stop || next <= lower {
                tie.vz = 0;
            }
            if self.released == 0 && tie.z == STOP - i as i32 * SIDE {
                self.caught += 1;
            }
            stop = tie.z - SIDE;
        }
        if self.released == 0 {
            self.pressure(water, tick);
        }
        for x in 6..10 {
            field[4 * (FACE * WIDTH + x) + 1] = self.crest();
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jam() -> Rack {
        let mut r = Rack::new(false);
        for (i, t) in r.ties.iter_mut().enumerate() {
            t.z = STOP - i as i32 * SIDE;
        }
        r.caught = 4;
        r
    }

    #[test]
    fn equal_heads_and_one_pressure_pulse_cannot_release_the_catcher() {
        let mut r = jam();
        let mut water = vec![160000; (FACE + 2) * WIDTH];
        let downstream = (FACE + 1) * WIDTH + 6;
        for tick in 1..=200 {
            water[downstream..downstream + 4].fill(if tick == 77 { 0 } else { 160000 });
            r.pressure(&water, tick);
            assert_eq!(r.released, 0);
            assert_eq!(r.load_n > LIMIT_N, tick == 77);
        }
        // Even a residual high filtered load needs a real pressure difference.
        r.filtered_n = 9000;
        r.pressure(&water, 201);
        assert_eq!(r.released, 0);
        assert!(r.filtered_n > LIMIT_N);
        water[downstream..downstream + 4].fill(0);
        r.pressure(&water, 202);
        assert_eq!(r.released, 202);
    }

    #[test]
    fn reject_inconsistent_contacts_overlap_and_impossible_release() {
        let mut r = jam();
        assert!(r.valid(74));
        r.caught = 3;
        assert!(!r.valid(74));
        r.ties[3].z += 1;
        assert!(!r.valid(74));
        r = jam();
        r.released = 77;
        r.caught = 0;
        assert!(!r.valid(77));
        r.filtered_n = 5901;
        r.load_n = 10907;
        assert!(!r.valid(76));
        assert!(r.valid(77));
        r.fixed = true;
        assert!(!r.valid(77));
    }
}
