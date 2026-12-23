//! Clock and admission rules for one stream of local debris bursts.
//! No simulation state or device identifiers enter the authoritative world.
pub const HZ: u64 = 120;
pub const MAX_STEPS: u64 = 6;
const PITCHES: [u32; 4] = [128, 64, 32, 16];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Burst {
    pub pitch_mm: u32,
    pub fragments: u32,
    pub buffer_bytes: u64,
}

/// Each 512 × 1024 × 512 mm site has four triangular prisms per square
/// in each layer. Match the scratch and draw buffers of the compute lab.
fn layout(sites: u32, pitch_mm: u32) -> Burst {
    let fragments = sites * 2 * (512 / pitch_mm).pow(3);
    let grid: u64 = match fragments {
        0..=32768 => 128,
        32769..=262144 => 256,
        _ => 512,
    };
    Burst {
        pitch_mm,
        fragments,
        buffer_bytes: u64::from(fragments) * 132 + grid * grid * 64 + 180 * 10 * 4,
    }
}

#[derive(Default)]
pub struct DebrisBudget {
    // Zero means no prior burst.
    limit: u32,
    selected: u32,
    elapsed_us: u64,
    issued: u64,
    peak_debt: u64,
}

impl DebrisBudget {
    fn capacity(&self) -> u32 {
        if self.limit == 0 {
            16384
        } else {
            self.limit
        }
    }

    /// Start a new independent effect. Never resize fragments already in flight.
    /// Two pixels of detail and one step of camera travel are the lower bounds.
    pub fn begin(
        &mut self,
        sites: u32,
        pixel_mm: u32,
        speed_mm_s: u32,
        available_bytes: u64,
        pressure: u8,
    ) -> Option<Burst> {
        self.elapsed_us = 0;
        self.issued = 0;
        self.peak_debt = 0;
        self.selected = 0;
        if !matches!(sites, 4 | 16) || pressure > 2 {
            return None;
        }
        let limit = match pressure {
            2 => 2048,
            1 => 16384,
            _ => 131072,
        };
        let limit = limit.min(self.capacity());
        let min_pitch = pixel_mm
            .saturating_mul(2)
            .max(speed_mm_s.div_ceil(HZ as u32));
        let burst = PITCHES
            .into_iter()
            .rev()
            .filter(|&pitch| pitch >= min_pitch.min(128))
            .map(|pitch| layout(sites, pitch))
            .find(|b| b.fragments <= limit && b.buffer_bytes <= available_bytes)?;
        self.selected = burst.fragments;
        Some(burst)
    }

    /// Supply absolute microseconds since launch, excluding any earlier bursts.
    /// Keep unsent ticks as debt. A stale timestamp never advances the clock.
    pub fn advance(&mut self, elapsed_us: u64) -> u32 {
        if self.selected == 0 || elapsed_us < self.elapsed_us {
            return 0;
        }
        self.elapsed_us = elapsed_us;
        let due = self.pending();
        let issued = due.min(MAX_STEPS);
        self.issued += issued;
        self.peak_debt = self.peak_debt.max(due - issued);
        issued as u32
    }

    pub fn pending(&self) -> u64 {
        (u128::from(self.elapsed_us) * u128::from(HZ) / 1_000_000) as u64 - self.issued
    }

    /// The caller measures draw intervals including all submitted physics steps.
    pub fn finish(&mut self, p95_us: u64) -> bool {
        if self.selected == 0 || p95_us == 0 || self.issued == 0 {
            return false;
        }
        let current = self.capacity();
        if p95_us > 33_333 || self.peak_debt > 1 {
            self.limit = (self.selected / 8).max(2048);
        } else if p95_us <= 14_000 && self.peak_debt == 0 && self.selected * 8 > current {
            self.limit = (current * 8).min(131072);
        } else {
            self.limit = current;
        }
        self.selected = 0;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn start(b: &mut DebrisBudget) -> Burst {
        b.begin(16, 5, 0, u64::MAX, 0).unwrap()
    }

    #[test]
    fn frame_cadence_does_not_change_physics_time() {
        for fps in [24, 30, 60, 90, 120, 144, 240] {
            let mut b = DebrisBudget::default();
            start(&mut b);
            let steps: u32 = (1..=fps * 10).map(|i| b.advance(i * 1_000_000 / fps)).sum();
            assert_eq!(steps, 1200);
            assert_eq!(b.pending(), 0);
        }
    }

    #[test]
    fn stalls_keep_debt_and_reduce_the_next_burst() {
        let mut b = DebrisBudget::default();
        assert_eq!(start(&mut b).fragments, 16384);
        assert_eq!(b.advance(100_000), 6);
        assert_eq!(b.pending(), 6);
        assert_eq!(b.advance(99_999), 0);
        assert_eq!(b.advance(108_334), 6);
        assert_eq!(b.advance(116_667), 2);
        assert_eq!(b.pending(), 0);
        assert!(b.finish(12_000));
        assert!(!b.finish(12_000));
        assert_eq!(b.advance(120_000), 0);
        assert_eq!(start(&mut b).fragments, 2048);
    }

    #[test]
    fn admission_respects_quality_memory_and_heat() {
        let mut b = DebrisBudget::default();
        start(&mut b);
        b.advance(12_000);
        assert!(b.finish(10_000));
        let fine = start(&mut b);
        assert_eq!(fine.fragments, 131072);
        assert_eq!(fine.buffer_bytes, 21503008);
        for (pixel, speed, bytes, heat, pitch) in [
            (17, 0, u64::MAX, 0, 64),
            (5, 5000, u64::MAX, 0, 64),
            (5, 0, fine.buffer_bytes - 1, 0, 64),
            (5, 0, u64::MAX, 1, 64),
            (5, 0, u64::MAX, 2, 128),
            (5, 0, u64::MAX, 0, 32),
        ] {
            assert_eq!(
                b.begin(16, pixel, speed, bytes, heat).unwrap().pitch_mm,
                pitch
            );
        }
        assert!(b.begin(16, 1, 0, 0, 0).is_none());
        assert_eq!(b.advance(1_000_000), 0);
        assert!(b.begin(0, 1, 0, u64::MAX, 0).is_none());
    }
}
