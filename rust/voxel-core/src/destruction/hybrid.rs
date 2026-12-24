//! Cell-aligned room assemblies. Intact cuboids contract to one graph
//! vertex. A cut expands only its intersected members. Face contacts use
//! immutable pairs of border samples, including across member boundaries.
use crate::edition::journal::{Change, Journal, STATE};
use std::sync::Arc;

type Point = [i32; 3];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Brick {
    lo: Point,
    hi: Point,
}

impl Brick {
    fn new(row: &[i32]) -> Option<Self> {
        let [x, y, z, u, v, w]: [i32; 6] = row.try_into().ok()?;
        let b = Self {
            lo: [x, y, z],
            hi: [u, v, w],
        };
        (0..3)
            .all(|i| b.lo[i] >= -4096 && b.hi[i] <= 4096 && b.lo[i] < b.hi[i])
            .then_some(b)
    }
    fn volume(self) -> usize {
        (0..3).map(|i| (self.hi[i] - self.lo[i]) as usize).product()
    }
    fn intersection(self, b: Self) -> Option<Self> {
        let lo = std::array::from_fn(|i| self.lo[i].max(b.lo[i]));
        let hi = std::array::from_fn(|i| self.hi[i].min(b.hi[i]));
        (0..3).all(|i| lo[i] < hi[i]).then_some(Self { lo, hi })
    }
    fn cells(self) -> impl Iterator<Item = Point> {
        (self.lo[2]..self.hi[2]).flat_map(move |z| {
            (self.lo[0]..self.hi[0])
                .flat_map(move |x| (self.lo[1]..self.hi[1]).map(move |y| [x, y, z]))
        })
    }
    fn index(self, [x, y, z]: Point) -> usize {
        (((z - self.lo[2]) * (self.hi[0] - self.lo[0]) + x - self.lo[0])
            * (self.hi[1] - self.lo[1])
            + y
            - self.lo[1]) as usize
    }
}

struct Contact {
    a: usize,
    b: usize,
    pairs: Vec<[u32; 2]>,
}

pub struct Template {
    members: Vec<Brick>,
    contacts: Vec<Contact>,
}

impl Template {
    /// First four members are the grounded bearings, then the deck and
    /// upper members. Each six-tuple gives min and exclusive max corners.
    pub fn bake(bounds: &[i32]) -> Option<Arc<Self>> {
        if !bounds.len().is_multiple_of(6) || !(5..=24).contains(&(bounds.len() / 6)) {
            return None;
        }
        let members: Vec<_> = bounds
            .chunks_exact(6)
            .map(Brick::new)
            .collect::<Option<_>>()?;
        if members.iter().map(|m| m.volume()).sum::<usize>() > 65536
            || members
                .iter()
                .enumerate()
                .any(|(i, m)| m.lo[1] < 0 || (i < 4) != (m.lo[1] == 0))
        {
            return None;
        }
        let mut contacts = Vec::new();
        for (i, &a) in members.iter().enumerate() {
            for (j, &b) in members.iter().enumerate().skip(i + 1) {
                if a.intersection(b).is_some() {
                    return None;
                }
                for axis in 0..3 {
                    let dir = if a.hi[axis] == b.lo[axis] {
                        1
                    } else if a.lo[axis] == b.hi[axis] {
                        -1
                    } else {
                        continue;
                    };
                    let mut shifted = b;
                    shifted.lo[axis] -= dir;
                    shifted.hi[axis] -= dir;
                    if let Some(border) = a.intersection(shifted) {
                        let pairs = border
                            .cells()
                            .map(|mut p| {
                                let ai = a.index(p);
                                p[axis] += dir;
                                [ai as u32, b.index(p) as u32]
                            })
                            .collect();
                        contacts.push(Contact { a: i, b: j, pairs });
                    }
                }
            }
        }
        Some(Arc::new(Self { members, contacts }))
    }
    pub fn payload_bytes(&self) -> usize {
        std::mem::size_of_val(self.members.as_slice())
            + self
                .contacts
                .iter()
                .map(|c| std::mem::size_of_val(c.pairs.as_slice()))
                .sum::<usize>()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Path {
    Authored,
    Voxel,
    Hybrid,
}

#[derive(Default)]
struct Part {
    // None is an intact, contracted member. An expanded empty part is distinct.
    cells: Option<Vec<u8>>,
    boxes: Vec<Brick>,
}

impl Part {
    fn solid(&self, i: usize) -> bool {
        self.cells.as_ref().is_none_or(|v| v[i] != 0)
    }
    fn rebuild(&mut self, bounds: Brick) {
        self.boxes.clear();
        let Some(mut pending) = self.cells.clone() else {
            self.boxes.push(bounds);
            return;
        };
        for p in bounds.cells() {
            if pending[bounds.index(p)] == 0 {
                continue;
            }
            let mut block = Brick {
                lo: p,
                hi: p.map(|v| v + 1),
            };
            for axis in [1, 0, 2] {
                while block.hi[axis] < bounds.hi[axis] {
                    let mut layer = block;
                    layer.lo[axis] = block.hi[axis];
                    layer.hi[axis] += 1;
                    if !layer.cells().all(|q| pending[bounds.index(q)] != 0) {
                        break;
                    }
                    block.hi[axis] += 1;
                }
            }
            for q in block.cells() {
                pending[bounds.index(q)] = 0;
            }
            self.boxes.push(block);
        }
    }
}

struct Forest(Vec<usize>);
impl Forest {
    fn root(&mut self, mut a: usize) -> usize {
        while self.0[a] != a {
            self.0[a] = self.0[self.0[a]];
            a = self.0[a];
        }
        a
    }
    fn join(&mut self, a: usize, b: usize) {
        let a = self.root(a);
        let b = self.root(b);
        self.0[a.max(b)] = a.min(b);
    }
}

pub struct Assembly {
    template: Arc<Template>,
    path: Path,
    parts: Vec<Part>,
    seams: u32,
    ground: u32,
    journal: Journal,
    unpublished: u32,
    // Prefix offsets assign one node to each intact member, or one per cell.
    offset: Vec<usize>,
    forest: Forest,
    grounded: Vec<bool>,
    sections: [usize; 4],
}

impl Assembly {
    pub fn new(template: Arc<Template>, path: Path) -> Self {
        let parts = template
            .members
            .iter()
            .map(|&m| {
                let mut p = Part {
                    cells: (path == Path::Voxel).then(|| vec![1; m.volume()]),
                    ..Part::default()
                };
                p.rebuild(m);
                p
            })
            .collect();
        let mut a = Self {
            template,
            path,
            parts,
            seams: 0,
            ground: 15,
            journal: Journal::default(),
            unpublished: 0,
            offset: vec![],
            forest: Forest(vec![]),
            grounded: vec![],
            sections: [0; 4],
        };
        a.solve();
        a
    }

    fn node(&self, i: usize, k: usize) -> usize {
        self.offset[i] + if self.parts[i].cells.is_some() { k } else { 0 }
    }

    fn solve(&mut self) {
        let mut n = 0;
        self.offset.clear();
        for p in &self.parts {
            self.offset.push(n);
            n += p.cells.as_ref().map_or(1, Vec::len);
        }
        self.forest = Forest((0..n).collect());
        for (i, (&b, p)) in self.template.members.iter().zip(&self.parts).enumerate() {
            if let Some(cells) = &p.cells {
                let base = self.offset[i];
                for pos in b.cells() {
                    let k = b.index(pos);
                    if cells[k] == 0 {
                        continue;
                    }
                    for axis in 0..3 {
                        if pos[axis] == b.lo[axis] {
                            continue;
                        }
                        let mut q = pos;
                        q[axis] -= 1;
                        let j = b.index(q);
                        if cells[j] != 0 {
                            self.forest.join(base + k, base + j);
                        }
                    }
                }
            }
        }
        self.sections = [0; 4];
        for edge in &self.template.contacts {
            let (i, j) = (edge.a, edge.b);
            if self.seams & ((1 << i) | (1 << j)) != 0 {
                continue;
            }
            let mut area = 0;
            if self.parts[i].cells.is_none() && self.parts[j].cells.is_none() {
                area = edge.pairs.len();
                self.forest.join(self.offset[i], self.offset[j]);
            } else {
                for &[u, v] in &edge.pairs {
                    let (u, v) = (u as usize, v as usize);
                    if self.parts[i].solid(u) && self.parts[j].solid(v) {
                        area += 1;
                        self.forest.join(self.node(i, u), self.node(j, v));
                    }
                }
            }
            if i < 4 && j == 4 {
                self.sections[i] = area;
            }
        }
        self.grounded = vec![false; n];
        for i in 0..4 {
            if self.ground & !self.seams & (1 << i) == 0 {
                continue;
            }
            let mut foot = self.template.members[i];
            foot.hi[1] = 1;
            for p in foot.cells() {
                let k = self.template.members[i].index(p);
                if self.parts[i].solid(k) {
                    let root = self.forest.root(self.node(i, k));
                    self.grounded[root] = true;
                }
            }
        }
        for i in 0..n {
            self.forest.root(i);
        }
    }

    /// Commands: 0 sever bearing, 1 box removal, 2 restore stock in box,
    /// 3 set live ground mask, 4 sphere removal, 5 rejoin before motion.
    /// A rejected command never supersedes a pending publication.
    pub fn apply(&mut self, expected: i64, cmd: &[i32]) -> Option<Vec<i64>> {
        if expected != self.journal.sequence() || expected >= i32::MAX as i64 {
            return None;
        }
        let mut dirty = 0u32;
        let mut misses = 0;
        match cmd {
            [0, id @ 0..=3] => self.seams |= 1 << id,
            [5, id @ 0..=3] => self.seams &= !(1 << id),
            [3, mask @ 0..=15] => self.ground = *mask as u32,
            [op @ (1 | 2 | 4), tail @ ..] => {
                let sphere = if *op == 4 {
                    let [x, y, z, r @ 1..=128] = *tail else {
                        return None;
                    };
                    if [x, y, z].iter().any(|q| !(-4096..=4096).contains(q)) {
                        return None;
                    }
                    Some(([x, y, z], r))
                } else {
                    None
                };
                let brush = if let Some((c, r)) = sphere {
                    Brick {
                        lo: c.map(|v| v - r),
                        hi: c.map(|v| v + r + 1),
                    }
                } else {
                    Brick::new(tail)?
                };
                if self.path == Path::Authored {
                    misses = 1;
                } else {
                    for (i, (&b, p)) in self
                        .template
                        .members
                        .iter()
                        .zip(&mut self.parts)
                        .enumerate()
                    {
                        let Some(clip) = b.intersection(brush) else {
                            continue;
                        };
                        let fill = u8::from(*op == 2);
                        for point in clip.cells() {
                            if let Some((c, r)) = sphere {
                                if (0..3).map(|a| (c[a] - point[a]).pow(2)).sum::<i32>() > r * r {
                                    continue;
                                }
                            }
                            let k = b.index(point);
                            if p.solid(k) == (fill != 0) {
                                continue;
                            }
                            p.cells.get_or_insert_with(|| vec![1; b.volume()])[k] = fill;
                            dirty |= 1 << i;
                        }
                        if self.path == Path::Hybrid
                            && dirty & (1 << i) != 0
                            && p.cells.as_ref().is_some_and(|v| v.iter().all(|&x| x != 0))
                        {
                            p.cells = None;
                        }
                    }
                }
            }
            _ => return None,
        }
        for (i, part) in self.parts.iter_mut().enumerate() {
            if dirty & (1 << i) != 0 {
                part.rebuild(self.template.members[i]);
            }
        }
        self.solve();
        // One assembly-wide state stamp also invalidates a distant support read.
        self.journal.record(
            expected + 1,
            vec![Change {
                cell: [0; 3],
                mask: STATE,
                before: expected as i32,
                after: expected as i32 + 1,
            }],
        )?;
        let token = self.journal.request(0, &[([0; 3], STATE)])?;
        let mut total = 0;
        let mut held = 0;
        let mut dynamic = 0;
        let mut bytes = 0;
        for (i, p) in self.parts.iter().enumerate() {
            bytes += p.cells.as_ref().map_or(0, Vec::len);
            for b in &p.boxes {
                let root = self.forest.0[self.node(i, self.template.members[i].index(b.lo))];
                total += b.volume();
                if self.grounded[root] {
                    held += b.volume();
                } else {
                    dynamic |= 1 << i;
                }
            }
        }
        // Later jobs must rebuild every shape the installed snapshot lacks.
        self.unpublished |= dirty;
        let mut out = vec![
            token,
            misses,
            self.unpublished as i64,
            total as i64,
            held as i64,
            dynamic,
            bytes as i64,
            self.forest.0.len() as i64,
        ];
        out.extend(self.sections.map(|s| s as i64));
        Some(out)
    }

    pub fn accept(&mut self, token: i64) -> bool {
        if !self.journal.accept(0, token) {
            return false;
        }
        self.unpublished = 0;
        true
    }

    /// Six cell coordinates per disjoint collider. The host can build
    /// replacements off-tree before accepting the publication ticket.
    pub fn boxes(&self, i: usize) -> Option<Vec<i32>> {
        Some(
            self.parts
                .get(i)?
                .boxes
                .iter()
                .flat_map(|b| b.lo.into_iter().chain(b.hi))
                .collect(),
        )
    }

    /// Exact material ownership and partition comparison outside timers.
    /// Use the first surviving sample in each component as its stable ID.
    pub fn partition(&self) -> Vec<i32> {
        let mut ids = vec![0; self.forest.0.len()];
        let mut out = Vec::new();
        for (i, b) in self.template.members.iter().enumerate() {
            for k in 0..b.volume() {
                let root = self.forest.0[self.node(i, k)];
                if self.parts[i].solid(k) {
                    if ids[root] == 0 {
                        ids[root] =
                            (out.len() as i32 + 1) * if self.grounded[root] { 1 } else { -1 };
                    }
                    out.push(ids[root]);
                } else {
                    out.push(0);
                }
            }
        }
        out
    }
}
