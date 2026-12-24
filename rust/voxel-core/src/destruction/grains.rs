//! Dry grains on a bounded ZXY grid. Each column holds 64 vertical cells.
//! Sources read one snapshot. Only the winning move into each empty cell commits.
use crate::math::Box3i;

pub const SAND: u8 = 1;
pub const GRAVEL: u8 = 2;
pub const ROCK: u8 = 3;
const CARDINAL: [(i32, i32); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
const SIDES: [(i32, i32); 12] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
    (2, 0),
    (0, 2),
    (-2, 0),
    (0, -2),
];

#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Column {
    sand: u64,
    gravel: u64,
    rock: u64,
}

impl Column {
    fn grains(self) -> u64 {
        self.sand | self.gravel
    }
    fn occupied(self) -> u64 {
        self.grains() | self.rock
    }
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Step {
    pub visited: usize,
    pub blocks: usize,
    pub moved: usize,
    pub conflicts: usize,
}

// Pending bits are unique. A block enters the queue with its first source
// and leaves when its last source is read. Inactive ticks visit no blocks.
#[derive(Clone)]
struct Frontier {
    queued: Vec<u64>,
    blocks: Vec<Vec<usize>>,
    awake: Vec<usize>,
    changed: Vec<u64>,
    dirty: Vec<usize>,
}

impl Frontier {
    fn mark(&mut self, column: usize, bits: u64) {
        if self.changed[column] == 0 {
            self.dirty.push(column);
        }
        self.changed[column] |= bits;
    }

    fn schedule(&mut self, side: usize, column: usize, mut bits: u64) {
        bits &= !self.queued[column];
        self.queued[column] |= bits;
        let x = column % side;
        let z = column / side;
        let block = ((z / 16) * (side / 16) + x / 16) * 4;
        while bits != 0 {
            let y = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let id = block + y / 16;
            if self.blocks[id].is_empty() {
                self.awake.push(id);
            }
            self.blocks[id].push(column * 64 + y);
        }
    }

    fn wake(&mut self, side: usize, cells: &[Column]) {
        while let Some(col) = self.dirty.pop() {
            let changes = std::mem::take(&mut self.changed[col]);
            let rows = changes | (changes << 1);
            // Reverse the movement stencil. A source at y reads y and y-1.
            // A contested destination also wakes every losing source.
            self.schedule(side, col, cells[col].grains() & rows);
            for (dx, dz) in SIDES {
                if let Some(i) = neighbour(side, col, dx, dz) {
                    self.schedule(side, i, cells[i].grains() & rows);
                }
            }
        }
    }

    fn pop(&mut self) -> Option<usize> {
        let block = *self.awake.last()?;
        let source = self.blocks[block].pop()?;
        if self.blocks[block].is_empty() {
            self.awake.pop();
        }
        self.queued[source / 64] &= !(1 << (source % 64));
        Some(source)
    }
}

fn neighbour(side: usize, col: usize, dx: i32, dz: i32) -> Option<usize> {
    let x = (col % side) as i32 + dx;
    let z = (col / side) as i32 + dz;
    (x >= 0 && z >= 0 && x < side as i32 && z < side as i32).then(|| z as usize * side + x as usize)
}

fn mix(mut x: u32) -> u32 {
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

#[derive(Clone)]
pub struct Grid {
    side: usize,
    seed: u32,
    tick: u32,
    settled: bool,
    cells: Vec<Column>,
    active: Option<Frontier>,
    winners: Vec<u32>,
    targets: Vec<usize>,
}

impl Grid {
    pub fn new(side: usize, seed: u32, active: bool) -> Option<Self> {
        if !(16..=128).contains(&side) || !side.is_multiple_of(16) {
            return None;
        }
        let n = side * side;
        Some(Self {
            side,
            seed,
            tick: 0,
            settled: false,
            cells: vec![Column::default(); n],
            active: active.then(|| Frontier {
                queued: vec![0; n],
                blocks: vec![Vec::new(); n / 64],
                awake: Vec::new(),
                changed: vec![0; n],
                dirty: Vec::new(),
            }),
            winners: vec![0; n * 64],
            targets: Vec::new(),
        })
    }

    /// Reject edits that would silently consume grains. Zero removes rock.
    pub fn fill(&mut self, area: Box3i, material: u8) -> bool {
        let p = area.position;
        let s = area.size;
        if material > ROCK
            || (0..3).any(|i| {
                p[i] < 0 || s[i] <= 0 || s[i] > [self.side as i32, 64, self.side as i32][i] - p[i]
            })
        {
            return false;
        }
        let bits = (u64::MAX >> (64 - s.y)) << p.y;
        let columns = || (p.z..p.z + s.z).flat_map(|z| (p.x..p.x + s.x).map(move |x| (z, x)));
        for (z, x) in columns() {
            let c = self.cells[z as usize * self.side + x as usize];
            if (if material == 0 {
                c.grains()
            } else {
                c.occupied()
            }) & bits
                != 0
            {
                return false;
            }
        }
        for (z, x) in columns() {
            let i = z as usize * self.side + x as usize;
            let c = &mut self.cells[i];
            let old = c.occupied();
            match material {
                SAND => c.sand |= bits,
                GRAVEL => c.gravel |= bits,
                ROCK => c.rock |= bits,
                _ => c.rock &= !bits,
            }
            let changed = old ^ c.occupied();
            self.settled &= changed == 0;
            if let Some(queue) = &mut self.active {
                if changed != 0 {
                    queue.mark(i, changed);
                }
            }
        }
        true
    }

    /// A centred sample column on a single-cell deck. The lower chamber
    /// stays empty until the host removes part of the deck.
    pub fn pile(
        side: usize,
        seed: u32,
        active: bool,
        material: u8,
        radius: i32,
        height: i32,
        deck: i32,
    ) -> Option<Self> {
        let mut grid = Self::new(side, seed, active)?;
        let n = side as i32;
        if !(1..=n / 2).contains(&radius)
            || !(0..63).contains(&deck)
            || !(1..=63 - deck).contains(&height)
            || !matches!(material, SAND | GRAVEL)
        {
            return None;
        }
        grid.fill(Box3i::from_coords(0, deck, 0, n, 1, n), ROCK);
        for x in 0..n {
            for z in 0..n {
                if (2 * x + 1 - n).pow(2) + (2 * z + 1 - n).pow(2) <= 4 * radius * radius {
                    grid.fill(Box3i::from_coords(x, deck + 1, z, 1, height, 1), material);
                }
            }
        }
        Some(grid)
    }

    pub fn same_cells(&self, other: &Self) -> bool {
        self.cells == other.cells
    }

    // A dense checkpoint stores the two movable masks per column. Rock,
    // seed and dimensions come from the pristine fixture. The winners
    // table is scratch space and is empty between completed steps.
    pub(super) fn dense_columns(&self) -> Option<(u32, bool, Vec<[u64; 2]>)> {
        if self.active.is_some() || !self.targets.is_empty() {
            return None;
        }
        Some((
            self.tick,
            self.settled,
            self.cells.iter().map(|c| [c.sand, c.gravel]).collect(),
        ))
    }

    pub(super) fn load_columns(
        &mut self,
        tick: u32,
        settled: bool,
        columns: &[[u64; 2]],
    ) -> Option<()> {
        if self.active.is_some() || self.tick != 0 || columns.len() != self.cells.len() {
            return None;
        }
        for (c, &[sand, gravel]) in self.cells.iter_mut().zip(columns) {
            if sand & gravel != 0 || (sand | gravel) & c.rock != 0 {
                return None;
            }
            c.sand = sand;
            c.gravel = gravel;
        }
        self.tick = tick;
        self.settled = settled;
        Some(())
    }

    pub fn inventory(&self) -> [i64; 3] {
        let mut result = [0; 3];
        for c in &self.cells {
            result[0] += i64::from(c.sand.count_ones());
            result[1] += i64::from(c.gravel.count_ones());
            let mut bits = c.grains();
            while bits != 0 {
                result[2] += i64::from(bits.trailing_zeros());
                bits &= bits - 1;
            }
        }
        result
    }

    pub fn profile(&self) -> Vec<i32> {
        self.cells
            .iter()
            .map(|c| c.grains().count_ones() as i32)
            .collect()
    }

    /// Occupied grain centres in cell coordinates, for instancing.
    pub fn particles(&self) -> Vec<[i32; 4]> {
        let mut out = Vec::new();
        for (i, c) in self.cells.iter().enumerate() {
            let mut bits = c.grains();
            while bits != 0 {
                let y = bits.trailing_zeros();
                bits &= bits - 1;
                let id = if c.sand & (1 << y) != 0 { SAND } else { GRAVEL };
                out.push([
                    (i % self.side) as i32,
                    y as i32,
                    (i / self.side) as i32,
                    id.into(),
                ]);
            }
        }
        out
    }

    pub(super) fn column_words(&self, x: usize, z: usize) -> [i32; 4] {
        let c = self.cells[z * self.side + x];
        [
            c.sand as i32,
            (c.sand >> 32) as i32,
            c.gravel as i32,
            (c.gravel >> 32) as i32,
        ]
    }

    /// Only bottom-connected deposits displace water in the column model.
    pub(super) fn deposit(&self, x: usize, z: usize) -> [u32; 2] {
        let c = self.cells[z * self.side + x];
        let n = c.grains().trailing_ones();
        let sand = (c.sand & 1u64.checked_shl(n).unwrap_or(0).wrapping_sub(1)).count_ones();
        [sand, n - sand]
    }

    /// Remove one surface grain or shift it to a clear neighbouring column.
    /// The caller selects disjoint pairs, so a transfer cannot move twice.
    pub(super) fn scoop(&mut self, x: usize, z: usize, direction: i32) -> Option<u8> {
        let i = z * self.side + x;
        let c = self.cells[i];
        let high = 63usize.checked_sub(c.grains().leading_zeros() as usize)?;
        let bit = 1u64 << high;
        if c.rock & !(bit - 1) != 0 {
            return None;
        }
        let sand = c.sand & bit != 0;
        if direction != 0 {
            let j = neighbour(self.side, i, direction, 0)?;
            let target = if self.cells[j].occupied() & bit != 0 {
                // Lift a wet grain by one cell over an equal-height bed.
                if high == 63 || c.occupied() & (bit << 1) != 0 {
                    return None;
                }
                bit << 1
            } else {
                bit
            };
            if self.cells[j].occupied() & !(target - 1) != 0 {
                return None;
            }
            if sand {
                self.cells[j].sand |= target;
            } else {
                self.cells[j].gravel |= target;
            }
            if let Some(q) = &mut self.active {
                q.mark(j, target);
            }
        }
        self.cells[i].sand &= !bit;
        self.cells[i].gravel &= !bit;
        if let Some(q) = &mut self.active {
            q.mark(i, bit);
        }
        self.settled = false;
        Some(if sand { SAND } else { GRAVEL })
    }

    fn destination(&self, source: usize) -> Option<usize> {
        let y = source % 64;
        if y == 0 {
            return None;
        }
        let col = source / 64;
        let bit = 1u64 << y;
        if self.cells[col].occupied() & (bit >> 1) == 0 {
            return Some(source - 1);
        }
        let open = |dx, dz| {
            neighbour(self.side, col, dx, dz).is_some_and(|i| self.cells[i].occupied() & bit == 0)
        };
        if !CARDINAL.iter().any(|&(x, z)| open(x, z)) {
            return None;
        }
        let count = if self.cells[col].sand & bit != 0 {
            12
        } else {
            8
        };
        let start = (mix(self.seed ^ source as u32 ^ mix(self.tick)) as usize) % count;
        for offset in 0..count {
            let (x, z) = SIDES[(start + offset) % count];
            let Some(dest) = neighbour(self.side, col, x, z) else {
                continue;
            };
            if self.cells[dest].occupied() & (bit | (bit >> 1)) != 0 {
                continue;
            }
            // At least one face-connected route through the source layer.
            if x.abs() + z.abs() == 2
                && !(x != 0 && open(x.signum(), 0) || z != 0 && open(0, z.signum()))
            {
                continue;
            }
            return Some(dest * 64 + y - 1);
        }
        None
    }

    fn propose(&mut self, source: usize, stats: &mut Step) {
        stats.visited += 1;
        let Some(dest) = self.destination(source) else {
            return;
        };
        let slot = &mut self.winners[dest];
        if *slot == 0 {
            self.targets.push(dest);
        } else {
            stats.conflicts += 1;
            let key = |i: usize| (i != dest + 1, mix(i as u32 ^ self.seed ^ mix(self.tick)), i);
            if key((*slot - 1) as usize) < key(source) {
                return;
            }
        }
        *slot = source as u32 + 1;
    }

    /// Once every source fails, a different tie-break cannot create
    /// a destination. Advance time so the next edit sees the same seed.
    pub fn step(&mut self) -> Step {
        if self.settled && self.active.is_none() {
            self.tick = self.tick.wrapping_add(1);
            return Step::default();
        }
        self.step_awake()
    }

    /// Run the configured schedule even when the dense bed is at rest.
    pub fn step_awake(&mut self) -> Step {
        let mut stats = Step::default();
        if let Some(queue) = &mut self.active {
            queue.wake(self.side, &self.cells);
            stats.blocks = queue.awake.len();
            while let Some(src) = self.active.as_mut().and_then(Frontier::pop) {
                self.propose(src, &mut stats);
            }
        } else {
            stats.blocks = self.cells.len() / 64;
            for i in 0..self.cells.len() {
                let mut bits = self.cells[i].grains();
                while bits != 0 {
                    let y = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    self.propose(i * 64 + y, &mut stats);
                }
            }
        }
        stats.moved = self.targets.len();
        self.settled = stats.moved == 0;
        for dest in self.targets.drain(..) {
            let src = (std::mem::take(&mut self.winners[dest]) - 1) as usize;
            let from = 1u64 << (src % 64);
            let to = from >> 1;
            if self.cells[src / 64].sand & from != 0 {
                self.cells[src / 64].sand &= !from;
                self.cells[dest / 64].sand |= to;
            } else {
                self.cells[src / 64].gravel &= !from;
                self.cells[dest / 64].gravel |= to;
            }
            if let Some(queue) = &mut self.active {
                queue.mark(src / 64, from);
                queue.mark(dest / 64, to);
            }
        }
        self.tick = self.tick.wrapping_add(1);
        stats
    }
}
