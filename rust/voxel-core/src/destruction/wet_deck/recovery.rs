//! Durable field half of the 4.6 wet pine checkpoint. The rigid host
//! pairs it with the post-integration bodies at the same tick.
use super::{Beam, Deck, Support, COUNT, N};
use crate::destruction::archive;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Field {
    tick: i32,
    timber: Vec<u8>,
    erosion: i32,
    water: Vec<i64>,
    ledger: i64,
    // Preserve the original float bits. Deposit height and permeability
    // are deterministic functions of the stored columns.
    flow: Vec<u32>,
    surface: Vec<u32>,
    fatigue: u32,
    grain_tick: u32,
    settled: bool,
    columns: Vec<[u64; 2]>,
    removed: [i64; 2],
    exported: [i64; 2],
    swept: i64,
}

fn floats(bits: &[u32], size: usize, min: f32, max: f32) -> Option<Vec<f32>> {
    if bits.len() != size {
        return None;
    }
    bits.iter()
        .map(|&b| {
            let v = f32::from_bits(b);
            (min..=max).contains(&v).then_some(v)
        })
        .collect()
}

impl Deck {
    fn wet_pine(&self) -> bool {
        !self.braced
            && self.support == Support::Loaded
            && self.beam.key() == "mine:pine"
            && self.beam.condition().wet
    }

    /// The caller checkpoints after applying this tick's forces, so no
    /// forces are pending. Scheduled grain queues need a different format.
    pub fn save_field(&self) -> Option<Vec<u8>> {
        let s = &self.state;
        if !self.wet_pine() || s.broken != 122 {
            return None;
        }
        let (grain_tick, settled, columns) = s.grid.dense_columns()?;
        let f = Field {
            tick: s.tick,
            timber: self.beam.save().ok()?,
            erosion: s.release,
            water: s.water.clone(),
            ledger: s.ledger,
            flow: s.field.iter().map(|v| v.to_bits()).collect(),
            surface: s.surface.iter().map(|v| v.to_bits()).collect(),
            fatigue: s.fatigue.to_bits(),
            grain_tick,
            settled,
            columns,
            removed: s.removed,
            exported: s.exported,
            swept: s.swept,
        };
        Some(archive::pack(b"RWF1", &serde_json::to_vec(&f).ok()?))
    }

    /// Validate against a freshly configured deck. Publish both owners
    /// together only after checking the partition and both ledgers.
    pub fn load_field(&mut self, data: &[u8]) -> Option<i32> {
        if self.state.tick != 0 || !self.wet_pine() {
            return None;
        }
        let raw = archive::unpack(b"RWF1", data, 512 * 1024).ok()?;
        let f: Field = serde_json::from_slice(&raw).ok()?;
        let age = f.tick.checked_sub(122)?;
        let fatigue = f32::from_bits(f.fatigue);
        if !(122..=540).contains(&f.tick)
            || f.grain_tick != (age.min(11) + 1 + (age - 10).max(0) / 2) as u32
            || !(0.0..=100.).contains(&fatigue)
            || (f.erosion != 0 && !(123..=f.tick).contains(&f.erosion))
            || !(0..=540 * 294).contains(&f.swept)
            || f.water.len() != N
            || f.water.iter().any(|&v| !(0..=50_000_000).contains(&v))
            || f.water.iter().sum::<i64>() != f.ledger
            || f.removed
                .iter()
                .chain(&f.exported)
                .any(|v| !(0..=COUNT).contains(v))
        {
            return None;
        }
        let beam = Beam::restore(&self.base, self.pack.clone(), &f.timber).ok()?;
        if beam.key() != self.beam.key()
            || beam.axis() != self.beam.axis()
            || beam.condition() != self.beam.condition()
            || beam.parts().len() != 2
        {
            return None;
        }
        let mut s = self.state.clone();
        s.grid.load_columns(f.grain_tick, f.settled, &f.columns)?;
        let inv = s.grid.inventory();
        if (0..2).any(|i| inv[i] + f.removed[i] + f.exported[i] != COUNT) {
            return None;
        }
        s.tick = f.tick;
        s.broken = 122;
        s.release = f.erosion;
        s.water = f.water;
        s.ledger = f.ledger;
        s.surface = floats(&f.surface, N, 0., 1000.)?;
        s.field = floats(&f.flow, N * 4, -1000., 1000.)?;
        s.fatigue = fatigue;
        s.removed = f.removed;
        s.exported = f.exported;
        s.swept = f.swept;
        // Recreate pore fractions from grain composition and check the
        // contact surface before exposing the recovered deck.
        s.deposit(&mut super::Dispatch::new(super::Backend::Direct, false))?;
        if !s.field.iter().zip(f.flow).all(|(v, b)| v.to_bits() == b) {
            return None;
        }
        self.state = s;
        self.beam = beam;
        Some(f.tick)
    }
}
