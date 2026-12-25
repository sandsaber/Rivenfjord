//! Synchronous 4.7 replay. Static support is a six-connected path to
//! the floor. All free components descend one cell before the next edit.
//! The combined policies differ only in how they distribute changes.
mod publication;
pub use publication::FaceUpdate;

use super::journal::{Change, Journal, FINISH, OCCUPANCY};
use crate::destruction::{archive, flood, surface};
use crate::math::Vector3f;
use std::time::Instant;

const G: u8 = 1;
const P: u8 = 2;
const F: u8 = 4;
const W: u8 = 8;
const COLLECT: usize = 6;
const RETAINED: usize = 7;
const TRANSIENT: usize = 8;
const POLICIES: [u8; 9] = [0, G, P, F, W, 15, 15, 15, 15];
const INITIAL: [i64; 2] = [32_000_000, 1_000_000];

fn ns(t: Instant) -> i64 {
    t.elapsed().as_nanos() as i64
}

pub struct World {
    n: usize,
    gate: usize,
    tick: i64,
    cells: Vec<i32>,
    masks: Vec<i32>,
    columns: Vec<u64>,
    fixed: Vec<u64>,
    moving: Vec<usize>,
    openings: [i32; 8],
    water: [i64; 2],
    log: Journal,
    logged: usize,
    faces: Option<publication::FaceCache>,
}

fn sides(n: usize, c: usize) -> impl Iterator<Item = usize> {
    [
        (!c.is_multiple_of(n)).then(|| c - 1),
        (c % n + 1 < n).then_some(c + 1),
        (c >= n).then(|| c - n),
        (c + n < n * n).then_some(c + n),
    ]
    .into_iter()
    .flatten()
}

fn column(src: &[i32]) -> u64 {
    src.iter()
        .enumerate()
        .fold(0, |bits, (y, &id)| bits | (u64::from(id != 0) << y))
}

// Independent reference flood. A diagonal or corner does not carry load.
fn detailed(cells: &[i32], n: usize) -> Vec<u64> {
    let mut fixed = vec![0u64; n * n];
    let mut stack = Vec::new();
    for (c, bits) in fixed.iter_mut().enumerate() {
        if cells[c * n] != 0 {
            *bits = 1;
            stack.push(c * n);
        }
    }
    while let Some(i) = stack.pop() {
        let c = i / n;
        let y = i % n;
        let mut visit = |j: usize| {
            let bit = 1u64 << (j % n);
            if cells[j] != 0 && fixed[j / n] & bit == 0 {
                fixed[j / n] |= bit;
                stack.push(j);
            }
        };
        if y > 0 {
            visit(i - 1);
        }
        if y + 1 < n {
            visit(i + 1);
        }
        for other in sides(n, c) {
            visit(other * n + y);
        }
    }
    fixed
}

// Flood all connected vertical runs in a word, then send only newly
// reached heights across faces. A later arrival can wake a column again.
fn grouped(cols: &[u64], n: usize) -> Vec<u64> {
    let mut fixed = vec![0u64; cols.len()];
    let mut stack = Vec::new();
    for (c, &bits) in cols.iter().enumerate() {
        if bits & 1 != 0 {
            stack.push((c, 1u64));
        }
    }
    while let Some((c, seed)) = stack.pop() {
        let available = cols[c] & !fixed[c];
        let mut run = seed & available;
        if run == 0 {
            continue;
        }
        loop {
            let next = run | (((run << 1) | (run >> 1)) & available);
            if next == run {
                break;
            }
            run = next;
        }
        fixed[c] |= run;
        for other in sides(n, c) {
            let next = run & cols[other] & !fixed[other];
            if next != 0 {
                stack.push((other, next));
            }
        }
    }
    fixed
}

impl World {
    pub fn new(n: usize, gate: usize, cells: &[u8]) -> Option<Self> {
        if !matches!(n, 16 | 32 | 64) || cells.len() != n.pow(3) || gate > n - 5 {
            return None;
        }
        let mut w = Self {
            n,
            gate,
            tick: 0,
            cells: cells.iter().map(|&v| v as i32).collect(),
            masks: vec![0; cells.len()],
            columns: vec![0; n * n],
            fixed: Vec::new(),
            moving: Vec::new(),
            openings: [0; 8],
            water: INITIAL,
            log: Journal::default(),
            logged: 0,
            faces: None,
        };
        w.rebuild();
        Some(w)
    }

    pub fn tick(&self) -> i64 {
        self.tick
    }

    /// Four columns per depth slice, low five occupancy bits per column.
    /// The host can replace a passage collider without inspecting rendered faces.
    pub fn passage(&self) -> [u8; 20] {
        std::array::from_fn(|i| {
            let z = self.gate + i / 4;
            let x = self.n / 2 - 2 + i % 4;
            (self.columns[z * self.n + x] & 31) as u8
        })
    }

    /// Synchronous grid replay only. Reconstruct support, movement and
    /// apertures from material cells rather than saving derived caches.
    pub fn checkpoint(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(26 + self.cells.len());
        bytes.extend([self.n as u8, self.gate as u8]);
        bytes.extend(self.tick.to_le_bytes());
        for v in self.water {
            bytes.extend(v.to_le_bytes());
        }
        bytes.extend(self.cells.iter().map(|&id| id as u8));
        archive::pack(b"RCG1", &bytes)
    }

    pub fn restore(data: &[u8]) -> Option<Self> {
        let bytes = archive::unpack(b"RCG1", data, 26 + 64 * 64 * 64).ok()?;
        let (header, cells) = bytes.split_at_checked(26)?;
        let read = |s: &[u8]| Some(i64::from_le_bytes(s.try_into().ok()?));
        let tick = read(&header[2..10])?;
        let water = [read(&header[10..18])?, read(&header[18..26])?];
        if !(0..i64::MAX).contains(&tick)
            || water.iter().any(|&v| v < 0)
            || water[0].checked_add(water[1])? != INITIAL[0] + INITIAL[1]
        {
            return None;
        }
        let mut world = Self::new(header[0] as usize, header[1] as usize, cells)?;
        world.tick = tick;
        world.water = water;
        Some(world)
    }

    fn rebuild(&mut self) {
        surface::face_masks(&self.cells, self.n, &mut self.masks);
        self.repack();
        self.support(false);
        self.aperture();
    }

    fn repack(&mut self) {
        for (c, row) in self.columns.iter_mut().zip(self.cells.chunks_exact(self.n)) {
            *c = column(row);
        }
    }

    fn support(&mut self, fast: bool) {
        self.fixed = if fast {
            grouped(&self.columns, self.n)
        } else {
            detailed(&self.cells, self.n)
        };
        self.moving.clear();
        for (c, &word) in self.columns.iter().enumerate() {
            let mut bits = word & !self.fixed[c];
            while bits != 0 {
                self.moving
                    .push(c * self.n + bits.trailing_zeros() as usize);
                bits &= bits - 1;
            }
        }
    }

    fn aperture(&mut self) {
        self.openings.fill(0);
        for x in self.n / 2 - 6..self.n / 2 + 6 {
            for y in 0..8 {
                if (self.gate..self.gate + 5)
                    .all(|z| self.cells[(z * self.n + x) * self.n + y] == 0)
                {
                    self.openings[y] += 1;
                }
            }
        }
    }

    fn flow(&mut self) -> i64 {
        let rows: Vec<_> = self
            .openings
            .iter()
            .enumerate()
            .filter(|(_, count)| **count > 0)
            .map(|(y, &width)| Vector3f::new(y as f32 * 0.2, width as f32 * 0.2, 0.2))
            .collect();
        let delta = flood::transfer_ml(&rows, [20., 20.], self.water, 0.25).unwrap_or_default();
        self.water[0] -= delta;
        self.water[1] += delta;
        delta
    }

    // One writer. A simultaneous fall cannot overlap the anchored set:
    // any cell with support directly below it was already anchored.
    fn apply(&mut self, rows: &[i32]) -> (Vec<Change>, usize) {
        let n = self.n;
        let mut old = Vec::with_capacity(rows.len() + self.moving.len() * 2);
        let mut contacts = 0;
        for &i in &self.moving {
            let j = i - 1;
            if j.is_multiple_of(n) || self.fixed[j / n] & (1 << ((j % n) - 1)) != 0 {
                contacts += 1;
            }
            old.push((j, self.cells[j]));
            old.push((i, self.cells[i]));
            self.cells[j] = self.cells[i];
            self.cells[i] = 0;
        }
        for &r in rows {
            let i = r as usize >> 8;
            old.push((i, self.cells[i]));
            self.cells[i] = r & 255;
        }
        // Keep the first before-image even when an impact hits a moved cell.
        if !self.moving.is_empty() {
            old.sort_by_key(|v| v.0);
            old.dedup_by_key(|v| v.0);
        }
        let changes = old
            .into_iter()
            .filter_map(|(i, before)| {
                let after = self.cells[i];
                (before != after).then(|| Change {
                    cell: [(i / n % n) as i32, (i % n) as i32, (i / n / n) as i32],
                    before,
                    after,
                    mask: if before == 0 || after == 0 {
                        OCCUPANCY | FINISH
                    } else {
                        FINISH
                    },
                })
            })
            .collect();
        (changes, contacts)
    }

    pub fn instances(&self) -> Option<Vec<f32>> {
        surface::emit_instances(&self.cells, self.n, &self.masks)
    }

    pub fn matches(&self, b: &Self) -> bool {
        self.n == b.n
            && self.gate == b.gate
            && self.tick == b.tick
            && self.cells == b.cells
            && self.masks == b.masks
            && self.columns == b.columns
            && self.fixed == b.fixed
            && self.moving == b.moving
            && self.openings == b.openings
            && self.water == b.water
    }

    /// Commands use the same increasing ZXY/palette packing as selection.
    /// A snapshot replaces derived data and starts a fresh journal.
    pub fn step(
        &mut self,
        expected: i64,
        rows: &[i32],
        arm: usize,
        reload: bool,
    ) -> Option<Vec<i64>> {
        let mode = *POLICIES.get(arm)?;
        let n = self.n;
        if expected != self.tick
            || rows.len() > self.cells.len()
            || rows.iter().any(|&r| (r as usize >> 8) >= self.cells.len())
            || rows.windows(2).any(|p| p[0] >> 8 >= p[1] >> 8)
        {
            return None;
        }
        let tick = expected.checked_add(1)?;
        let start = Instant::now();
        let mut copied = 0;
        if reload {
            // Only source cells, clock and reservoir volumes cross this
            // in-memory boundary. No mask, body or cache survives it.
            let cells: Vec<_> = self.cells.iter().map(|&v| v as u8).collect();
            let mut fresh = Self::new(n, self.gate, &cells)?;
            fresh.tick = self.tick;
            fresh.water = self.water;
            copied = cells.len() + 24;
            *self = fresh;
        }
        let restored = ns(start);
        let moved = self.moving.len();
        let (changes, contacts) = self.apply(rows);
        let count = changes.len();
        // A quiet step needs no publication. Only pending work means
        // the owner skipped a dirty batch and needs a fresh prefix.
        if self
            .faces
            .as_ref()
            .is_some_and(|cache| !cache.dirty.is_empty())
        {
            self.faces = None;
        }
        // Recolouring can leave the exposure mask unchanged. Occupancy
        // changes are handled below, including their six neighbours.
        if let Some(cache) = &mut self.faces {
            for change in changes.iter().filter(|ch| ch.mask == FINISH) {
                let [x, y, z] = change.cell.map(|v| v as usize);
                cache.dirty.push((z * n + x) * n + y);
            }
        }
        let planned = Instant::now();
        let mut marks = Vec::new();
        let mut aperture = false;
        let mut topology = false;
        let mut consider = |ch: &Change| {
            let [x, y, z] = ch.cell.map(|v| v as usize);
            let c = z * n + x;
            let bit = 1u64 << y;
            if marks.is_empty() {
                marks.resize(n * n, 0u64);
            }
            marks[c] |= bit | (bit << 1) | (bit >> 1);
            for other in sides(n, c) {
                marks[other] |= bit;
            }
        };
        let gate = self.gate;
        let wet = |ch: &Change| {
            let [x, y, z] = ch.cell.map(|v| v as usize);
            y < 8 && (gate..gate + 5).contains(&z) && (n / 2 - 6..n / 2 + 6).contains(&x)
        };
        let occupancy = |ch: &&Change| ch.mask & OCCUPANCY != 0;
        let mut journal_ns = 0;
        // The two shared paths use exactly the same dependency rules.
        // Consume one complete writer batch before any output is published.
        let mut dispatch = |batch: &[Change]| {
            for change in batch.iter().filter(occupancy) {
                topology = true;
                consider(change);
                let [x, y, z] = change.cell.map(|v| v as usize);
                self.columns[z * n + x] ^= 1u64 << y;
                aperture |= wet(change);
            }
        };
        // A batch larger than the log capacity still takes the original
        // independent fallback in the retained policies.
        let retain = matches!(arm, COLLECT | RETAINED) && (1..=65536).contains(&count);
        if arm == TRANSIENT {
            // A lab world can change policies between steps. Its private
            // history must not survive the transition, even on an idle tick.
            if self.logged != 0 {
                self.log = Journal::default();
                self.logged = 0;
            }
            dispatch(&changes);
        } else if arm == RETAINED && retain {
            let cursor = self.log.sequence();
            let t = Instant::now();
            self.log.record(tick, changes)?;
            journal_ns = ns(t);
            for entry in self.log.since(cursor)? {
                dispatch(&entry.changes);
            }
        } else {
            if arm == COLLECT && retain {
                let t = Instant::now();
                self.log.record(tick, changes.clone())?;
                journal_ns = ns(t);
            }
            // Independent readers receive the same compact, deduplicated
            // transaction. No reader rediscovers it by scanning the world.
            if mode & G != 0 {
                for change in changes.iter().filter(occupancy) {
                    consider(change);
                }
            }
            if mode & P != 0 {
                for change in changes.iter().filter(occupancy) {
                    let [x, y, z] = change.cell.map(|v| v as usize);
                    self.columns[z * n + x] ^= 1u64 << y;
                }
            }
            if mode & F != 0 {
                topology = changes.iter().any(|ch| ch.mask & OCCUPANCY != 0);
            }
            if mode & W != 0 {
                aperture = changes.iter().filter(occupancy).any(wet);
            }
        }
        if retain {
            self.logged = self.log.payload_bytes();
        }
        let tracking = ns(planned);
        let build = Instant::now();
        let mut touched = 0;
        if mode & G == 0 || count > self.cells.len() / 8 {
            self.faces = None;
            surface::face_masks(&self.cells, n, &mut self.masks);
            touched = self.cells.len();
        } else {
            for (c, &word) in marks.iter().enumerate() {
                let mut bits = word & (u64::MAX >> (64 - n));
                touched += bits.count_ones() as usize;
                while bits != 0 {
                    let y = bits.trailing_zeros() as usize;
                    let slot = c * n + y;
                    let mask = surface::mask_at(&self.cells, n, c % n, y, c / n);
                    if mask != self.masks[slot] {
                        if let Some(cache) = &mut self.faces {
                            cache.dirty.push(slot);
                        }
                        self.masks[slot] = mask;
                    }
                    bits &= bits - 1;
                }
            }
        }
        if mode & P == 0 {
            self.repack();
        }
        let geometry = ns(build);
        let fracture = Instant::now();
        if mode & F == 0 || topology {
            self.support(mode & F != 0);
        }
        let support = ns(fracture);
        let hydraulic = Instant::now();
        if mode & W == 0 || aperture {
            self.aperture();
        }
        let flux = self.flow();
        let flow = ns(hydraulic);
        self.tick = tick;
        let clear = (gate..gate + 5)
            .all(|z| (n / 2 - 2..n / 2 + 2).all(|x| self.columns[z * n + x] & 31 == 0));
        let resident = 4 * (self.cells.capacity() + self.masks.capacity())
            + 8 * (self.columns.capacity() + self.fixed.capacity())
            + self.moving.capacity() * size_of::<usize>()
            + self.logged;
        Some(vec![
            tick,
            count as i64,
            moved as i64,
            self.moving.len() as i64,
            contacts as i64,
            i64::from(clear),
            i64::from(self.openings.iter().sum::<i32>()),
            flux,
            self.water[1],
            touched as i64,
            resident as i64,
            copied as i64,
            journal_ns,
            tracking,
            geometry,
            support,
            flow,
            restored,
            ns(start),
        ])
    }
}
