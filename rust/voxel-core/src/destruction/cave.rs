//! Closed 0.5 m voxels. Only face-connected air cells can carry water.
//! The sparse hydraulic graph outlives the host's dense terrain pages.
use super::archive;

pub const CAPACITY: u32 = 125_000;
pub const PAGE: usize = 16;
const LIMIT: usize = 262_144;
const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Cell {
    id: u32,
    ml: u32,
    neighbours: [u32; 6],
    region: u32,
    head: u32,
}

impl Cell {
    fn new(id: u32, ml: u32) -> Self {
        Self {
            id,
            ml,
            neighbours: [NONE; 6],
            region: NONE,
            head: 0,
        }
    }
}

pub struct Cave {
    size: [usize; 3],
    cells: Vec<Cell>,
    tick: u32,
    regions: u32,
    total: u64,
}

fn count([x, y, z]: [usize; 3]) -> Option<usize> {
    let n = x.checked_mul(y)?.checked_mul(z)?;
    ((1..=LIMIT).contains(&n) && y <= 64).then_some(n)
}

impl Cave {
    /// Dense ZXY input (Y fastest). -1 is rock, 0 is dry air, positive is ml.
    pub fn from_cells(size: [usize; 3], input: &[i32]) -> Option<Self> {
        if count(size)? != input.len() {
            return None;
        }
        let mut cells = Vec::new();
        for (i, &ml) in input.iter().enumerate() {
            if !(-1..=CAPACITY as i32).contains(&ml) {
                return None;
            }
            if ml >= 0 {
                cells.push(Cell::new(i as u32, ml as u32));
            }
        }
        let total = cells.iter().map(|c| u64::from(c.ml)).sum();
        let mut cave = Self {
            size,
            cells,
            tick: 0,
            regions: 0,
            total,
        };
        cave.connect();
        Some(cave)
    }

    pub fn size(&self) -> [usize; 3] {
        self.size
    }
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn regions(&self) -> u32 {
        self.regions
    }

    fn pos(&self, id: u32) -> [usize; 3] {
        let [w, h, _] = self.size;
        let i = id as usize;
        [(i / h) % w, i % h, i / (w * h)]
    }

    fn id(&self, [x, y, z]: [usize; 3]) -> usize {
        (z * self.size[0] + x) * self.size[1] + y
    }

    fn inside(&self, p: [usize; 3]) -> bool {
        (0..3).all(|a| p[a] < self.size[a])
    }

    /// A region is a connected cavity, independent of the current waterline.
    pub fn region(&self, p: [usize; 3]) -> Option<u32> {
        if !self.inside(p) {
            return None;
        }
        let i = self
            .cells
            .binary_search_by_key(&(self.id(p) as u32), |c| c.id)
            .ok()?;
        Some(self.cells[i].region)
    }

    // Rebuild on edits, including splits where union-only repair would leave
    // a path through a plugged shaft. Scratch indices never enter the save.
    fn connect(&mut self) {
        let [w, h, d] = self.size;
        let mut index = vec![NONE; w * h * d];
        for (i, c) in self.cells.iter_mut().enumerate() {
            index[c.id as usize] = i as u32;
            c.region = NONE;
            c.neighbours = [NONE; 6];
        }
        for i in 0..self.cells.len() {
            let id = self.cells[i].id;
            let p = self.pos(id);
            for (a, stride) in [h, 1, w * h].into_iter().enumerate() {
                if p[a] + 1 < self.size[a] {
                    let j = index[id as usize + stride];
                    if j != NONE {
                        self.cells[i].neighbours[a] = j;
                        self.cells[j as usize].neighbours[a + 3] = i as u32;
                    }
                }
            }
        }
        self.regions = 0;
        let mut pending = Vec::new();
        for i in 0..self.cells.len() {
            if self.cells[i].region != NONE {
                continue;
            }
            let root = self.cells[i].id;
            self.regions += 1;
            self.cells[i].region = root;
            pending.push(i);
            while let Some(k) = pending.pop() {
                for j in self.cells[k].neighbours {
                    if j != NONE && self.cells[j as usize].region == NONE {
                        self.cells[j as usize].region = root;
                        pending.push(j as usize);
                    }
                }
            }
        }
    }

    /// Half-open box. A plug can displace water up the same open column.
    /// Refuse the whole edit if any column has insufficient room.
    pub fn edit(&mut self, lo: [usize; 3], hi: [usize; 3], rock: bool) -> Option<usize> {
        if (0..3).any(|a| hi[a] <= lo[a] || hi[a] > self.size[a]) {
            return None;
        }
        let mut data = vec![-1; count(self.size)?];
        for c in &self.cells {
            data[c.id as usize] = c.ml as i32;
        }
        let mut changed = 0;
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                let base = self.id([x, 0, z]);
                let mut displaced = 0;
                for y in lo[1]..hi[1] {
                    let v = &mut data[base + y];
                    if rock && *v >= 0 {
                        displaced += *v;
                        *v = -1;
                        changed += 1;
                    } else if *v < 0 {
                        if displaced > 0 {
                            return None;
                        }
                        if !rock {
                            *v = 0;
                            changed += 1;
                        }
                    }
                }
                for v in &mut data[base + hi[1]..base + self.size[1]] {
                    if displaced == 0 || *v < 0 {
                        break;
                    }
                    let moved = displaced.min(CAPACITY as i32 - *v);
                    *v += moved;
                    displaced -= moved;
                }
                if displaced > 0 {
                    return None;
                }
            }
        }
        if changed != 0 {
            let mut next = Self::from_cells(self.size, &data)?;
            if next.total != self.total {
                return None;
            }
            next.tick = self.tick;
            *self = next;
        }
        Some(changed)
    }

    /// Fall at most one cell per 30 Hz tick. The ascending Y order visits
    /// the receiver first, so a newly arrived packet cannot fall twice.
    pub fn advance(&mut self, expected: u32) -> Option<u32> {
        if self.tick != expected {
            return None;
        }
        self.tick = self.tick.checked_add(1)?;
        let cells = &mut self.cells;
        for i in 0..cells.len() {
            let down = cells[i].neighbours[4];
            if down != NONE && cells[i].ml != 0 {
                let n = down as usize;
                let moved = cells[i].ml.min(CAPACITY - cells[n].ml);
                cells[i].ml -= moved;
                cells[n].ml += moved;
            }
        }
        // Only a continuous full column transmits the load above it.
        for i in (0..cells.len()).rev() {
            let above = cells[i].neighbours[1];
            cells[i].head = cells[i].ml
                + if above != NONE && cells[i].ml == CAPACITY {
                    cells[above as usize].head
                } else {
                    0
                };
        }
        // One visit per lateral face. Alternate sweep direction to reduce bias.
        // Debit and reserve space immediately, including competing inlets.
        for k in 0..cells.len() {
            let i = if self.tick.is_multiple_of(2) {
                k
            } else {
                cells.len() - 1 - k
            };
            for axis in [0, 2] {
                let j = cells[i].neighbours[axis] as usize;
                if j == NONE as usize {
                    continue;
                }
                let (src, dst) = if cells[i].head > cells[j].head {
                    (i, j)
                } else {
                    (j, i)
                };
                let down = cells[src].neighbours[4];
                if down != NONE && cells[down as usize].ml < CAPACITY {
                    continue;
                }
                let delta = ((cells[src].head - cells[dst].head) / 4)
                    .min(CAPACITY / 4)
                    .min(cells[src].ml)
                    .min(CAPACITY - cells[dst].ml);
                cells[src].ml -= delta;
                cells[dst].ml += delta;
            }
        }
        self.equalize();
        Some(self.tick)
    }

    // A flooded bend can feed a low pocket even when all horizontal faces
    // are saturated. Move at most a quarter cell between free surfaces per
    // full component. Never cross an air gap or pull from under a solid lid.
    fn equalize(&mut self) {
        let h = self.size[1] as u32;
        let cells = &mut self.cells;
        let mut seen = vec![false; cells.len()];
        let mut stack = Vec::new();
        for start in 0..cells.len() {
            if seen[start] || cells[start].ml != CAPACITY {
                continue;
            }
            let mut high = None;
            let mut low = None;
            stack.push(start);
            seen[start] = true;
            while let Some(i) = stack.pop() {
                let c = cells[i];
                let above = c.neighbours[1] as usize;
                if above < cells.len() && cells[above].ml < CAPACITY {
                    let source = if cells[above].ml == 0 { i } else { above };
                    let candidate = (cells[source].id % h, cells[source].ml, source);
                    high = Some(candidate.max(high.unwrap_or(candidate)));
                }
                for n in c.neighbours {
                    if n == NONE {
                        continue;
                    }
                    let j = n as usize;
                    if cells[j].ml == CAPACITY {
                        if !seen[j] {
                            seen[j] = true;
                            stack.push(j);
                        }
                    } else {
                        let down = cells[j].neighbours[4];
                        if down != NONE && cells[down as usize].ml < CAPACITY {
                            continue;
                        }
                        let candidate = (cells[j].id % h, cells[j].ml, j);
                        low = Some(candidate.min(low.unwrap_or(candidate)));
                    }
                }
            }
            if let (Some((top, ml, src)), Some((bottom, used, dst))) = (high, low) {
                if top > bottom {
                    let delta = ml.min(CAPACITY - used).min(CAPACITY / 4);
                    cells[src].ml -= delta;
                    cells[dst].ml += delta;
                }
            }
        }
    }

    /// Water and available cavity capacity in an arbitrary half-open box.
    pub fn measure(&self, lo: [usize; 3], hi: [usize; 3]) -> Option<[i64; 2]> {
        if (0..3).any(|a| hi[a] <= lo[a] || hi[a] > self.size[a]) {
            return None;
        }
        let mut result = [0, 0];
        for cell in &self.cells {
            let p = self.pos(cell.id);
            if (0..3).all(|a| (lo[a]..hi[a]).contains(&p[a])) {
                result[0] += i64::from(cell.ml);
                result[1] += i64::from(CAPACITY);
            }
        }
        Some(result)
    }

    /// Dense colour page with padding, cut along X. Each boundary face
    /// belongs to the lower page. Mirror the first interior slice on the left.
    pub fn page(&self, page: usize) -> Option<Vec<u8>> {
        let [w, h, d] = self.size;
        let start = page.checked_mul(PAGE)?;
        if start >= w {
            return None;
        }
        let width = PAGE.min(w - start);
        let mut data = vec![0; (width + 2) * (h + 2) * (d + 2)];
        for z in 0..d {
            for x in 0..width + 2 {
                if x == 0 && start == 0 || x == width + 1 && start + width == w {
                    continue;
                }
                let gx = start + x.saturating_sub(1);
                for y in 0..h {
                    if self.region([gx, y, z]).is_none() {
                        data[((z + 1) * (width + 2) + x) * (h + 2) + y + 1] =
                            1 + ((gx * 17 + y * 11 + z * 13 + gx * y) % 5) as u8;
                    }
                }
            }
        }
        Some(data)
    }

    /// Contiguous wet vertical runs as (x, y, z, height) in voxel units.
    pub fn columns(&self, start: usize, end: usize) -> Vec<f32> {
        let mut out = Vec::new();
        let mut last = NONE;
        for cell in &self.cells {
            if cell.ml == 0 {
                continue;
            }
            let [x, y, z] = self.pos(cell.id);
            if x < start || x >= end {
                continue;
            }
            let depth = cell.ml as f32 / CAPACITY as f32;
            if y > 0 && last == cell.id - 1 {
                if let Some(top) = out.last_mut() {
                    *top += depth;
                }
            } else {
                out.extend([x as f32, y as f32, z as f32, depth]);
            }
            last = if cell.ml == CAPACITY { cell.id } else { NONE };
        }
        out
    }

    pub fn snapshot(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity(24 + 8 * self.cells.len());
        for v in self.size {
            raw.extend((v as u32).to_le_bytes());
        }
        raw.extend(self.tick.to_le_bytes());
        raw.extend(self.total.to_le_bytes());
        for cell in &self.cells {
            raw.extend(cell.id.to_le_bytes());
            raw.extend(cell.ml.to_le_bytes());
        }
        archive::pack(b"RCW1", &raw)
    }

    pub fn restore(bytes: &[u8]) -> Option<Self> {
        let raw = archive::unpack(b"RCW1", bytes, 24 + 8 * LIMIT).ok()?;
        let mut words = raw
            .chunks_exact(4)
            .map(|a| Some(u32::from_le_bytes(a.try_into().ok()?)));
        if raw.len() < 24 || !raw.len().is_multiple_of(8) {
            return None;
        }
        let size = [
            words.next()?? as usize,
            words.next()?? as usize,
            words.next()?? as usize,
        ];
        let tick = words.next()??;
        let total = u64::from(words.next()??) | (u64::from(words.next()??) << 32);
        let mut input = vec![-1; count(size)?];
        let mut previous = None;
        while let Some(id) = words.next() {
            let i = id? as usize;
            if previous.is_some_and(|p| p >= i) {
                return None;
            }
            *input.get_mut(i)? = i32::try_from(words.next()??).ok()?;
            previous = Some(i);
        }
        let mut cave = Self::from_cells(size, &input)?;
        if cave.total != total || tick == u32::MAX {
            return None;
        }
        cave.tick = tick;
        Some(cave)
    }
}

impl Cave {
    /// A cutaway of a sinuous reservoir, a pinched lower passage and a sealed
    /// side pool. The solver receives only rock and water, never room IDs.
    pub fn quarry() -> Self {
        let size = [96, 24, 6];
        let mut cells = vec![-1; 96 * 24 * 6];
        for z in 1..6 {
            for x in 0..96 {
                let edge = (x * 7 + z * 3 + x / 3) % 3;
                let mut carve = |floor: usize, roof: usize, line: usize| {
                    for y in floor..roof {
                        cells[(z * 96 + x) * 24 + y] = if y < line { CAPACITY as i32 } else { 0 };
                    }
                };
                if (10 + edge..51 - edge).contains(&x) {
                    carve(15 + usize::from(!(18..=44).contains(&x)), 23 - edge / 2, 21);
                }
                if (21 + edge..44 - edge).contains(&x) {
                    let rise = usize::from(!(25..=39).contains(&x));
                    carve(
                        2 + rise,
                        if (29..35).contains(&x) {
                            8
                        } else {
                            7 - edge / 2
                        },
                        0,
                    );
                }
                if (48 + edge..64 - edge).contains(&x) {
                    carve(3 + edge / 2, 11 - edge, 7);
                }
                if (66..93).contains(&x) {
                    carve(5 + edge, 14 + edge, 0);
                }
                if (2..16).contains(&x) {
                    carve(4 + edge, 11 + edge, 0);
                }
            }
        }
        Self::from_cells(size, &cells).unwrap_or_else(|| unreachable!("fixed quarry dimensions"))
    }
}
