//! Deep Shift's sparse world owns edits. The host owns only resident chunk data.
use crate::{
    checkpoint,
    wall::{palette_mesh, rectangles, Quad},
};
use glam::{vec3, Vec3};
use std::{collections::BTreeMap, fs, io, path::Path};
use voxel_core::{
    destruction::mine::{Mine, STEP},
    math::Vector3i,
    meshers::cubes::arrays::CubesArrays,
    storage::{ChannelId, VoxelBuffer},
};

pub const RESTART: u32 = 240;
pub const LENGTH: u32 = 270;
const EVENTS: [(u32, u32); 10] = [
    (0, 27),
    (20, 29),
    (40, 30),
    (64, 42),
    (79, 43),
    (106, 44),
    (125, 45),
    (225, 45),
    (RESTART, 45),
    (255, 46),
];
const COLORS: [u32; 8] = [
    0x575365, 0x50485c, 0x66536b, 0x796377, 0x595769, 0x756477, 0xd08541, 0xa05a2e,
];

fn invalid() -> io::Error {
    io::Error::other("invalid mine state or unloaded cut")
}

pub struct Chunk {
    cells: Vec<u8>,
    pub mesh: CubesArrays,
    pub origin: Vec3,
    faces: Vec<Quad>,
}

impl Chunk {
    fn new(id: usize, cells: Vec<u8>) -> io::Result<Self> {
        let mut buffer = VoxelBuffer::with_size(Vector3i::new(18, 18, 18));
        buffer
            .channel_bytes_mut(ChannelId::Color.index())
            .copy_from_slice(&cells);
        let mesh = palette_mesh(&buffer, &COLORS)?;
        let origin = vec3((id % 2 * 16) as f32, -1., (id / 2 * 16) as f32) * STEP;
        let faces = rectangles(&mesh, STEP, origin)?;
        Ok(Self {
            cells,
            mesh,
            origin,
            faces,
        })
    }
}

pub struct Gallery {
    mine: Mine,
    slot: usize,
    pub chunks: BTreeMap<usize, Chunk>,
    pub full: bool,
    pub centre: usize,
    pub resident: u16,
    pub changed: u16,
    pub rebuilt: usize,
    pub evicted: usize,
}

fn step(m: &mut Mine) -> io::Result<()> {
    let t = m.tick() + 1;
    let brush = match t {
        12 => Some(([7, 1, 22], [9, 7, 24])),
        21 => Some(([6, 1, 22], [10, 7, 24])),
        29 => Some(([7, 1, 31], [9, 7, 32])),
        30 => Some(([7, 1, 31], [9, 7, 33])),
        42 | 43 => Some(([6, 1, 31], [10, 7, 33])),
        44 => Some(([15, 1, 36], [16, 8, 44])),
        45 => Some(([15, 1, 36], [17, 8, 44])),
        46 => Some(([5, 7, 31], [11, 9, 33])),
        _ => None,
    };
    if let Some((lo, hi)) = brush {
        m.dig(lo, hi).ok_or_else(invalid)?;
    }
    m.advance_play(t - 1).ok_or_else(invalid)?;
    Ok(())
}

pub fn route(frame: u32) -> f32 {
    let ramp = |start: f32, end: f32| {
        let t = ((frame as f32 - start) / (end - start)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    32. + 8. * ramp(78., 100.) + 76. * ramp(131., 172.) - 84. * ramp(178., 222.)
}

impl Gallery {
    pub fn open(dir: &Path, full: bool, resume: bool) -> io::Result<Self> {
        let saved = checkpoint::load(dir)?;
        if saved.is_none() && !resume {
            let mut m = Mine::default();
            m.focus(32, false).ok_or_else(invalid)?;
            for _ in 0..27 {
                step(&mut m)?;
            }
            checkpoint::save(dir, &m, 0)?;
        }
        let (mine, slot) = if saved.is_none() {
            checkpoint::load(dir)?
        } else {
            saved
        }
        .ok_or_else(invalid)?;
        if !(27..=46).contains(&mine.tick()) {
            return Err(invalid());
        }
        let mut world = Self {
            mine,
            slot,
            chunks: BTreeMap::new(),
            full,
            centre: 32,
            resident: 0,
            changed: 0,
            rebuilt: 0,
            evicted: 0,
        };
        world.focus(32)?;
        Ok(world)
    }

    pub fn tick(&self) -> u32 {
        self.mine.tick()
    }

    pub fn travel(&mut self, step: i32) -> io::Result<()> {
        // Keep the stride aligned so reversing at an end reaches the same crossings.
        let next = self.centre as i32 + step;
        if (0..128).contains(&next) {
            self.focus(next as usize)?;
        }
        Ok(())
    }

    fn focus(&mut self, centre: usize) -> io::Result<()> {
        let [drop, _, resident] = self.mine.focus(centre, self.full).ok_or_else(invalid)?;
        self.centre = centre;
        self.resident = resident as u16;
        self.evicted += drop.count_ones() as usize;
        self.chunks.retain(|id, _| drop & (1 << id) == 0);
        self.changed |= drop as u16;
        self.publish()
    }

    fn publish(&mut self) -> io::Result<()> {
        let dirty = self.mine.dirty();
        // Mesh and collision use the very same halo. Install both before the next draw.
        for id in 0..16 {
            if dirty & (1 << id) != 0 {
                let chunk = Chunk::new(id, self.mine.page(id).ok_or_else(invalid)?)?;
                self.chunks.insert(id, chunk);
                self.rebuilt += 1;
            }
        }
        self.changed |= dirty;
        Ok(())
    }

    fn advance(&mut self, tick: u32, dir: &Path) -> io::Result<()> {
        if tick < self.tick() {
            return Err(invalid());
        }
        while self.tick() < tick {
            step(&mut self.mine)?;
        }
        self.publish()?;
        checkpoint::save(dir, &self.mine, 1 - self.slot)?;
        self.slot = 1 - self.slot;
        Ok(())
    }

    pub fn next_cut(&mut self, dir: &Path) -> io::Result<()> {
        let Some((_, t)) = EVENTS.iter().find(|(_, t)| *t > self.tick()) else {
            return Ok(());
        };
        self.focus(if matches!(t, 44 | 45) { 40 } else { 32 })?;
        self.advance(*t, dir)
    }

    pub fn replay(&mut self, i: u32, dir: &Path, record: bool) -> io::Result<()> {
        self.focus(route(i).round() as usize)?;
        if let Some(&(_, tick)) = EVENTS.iter().find(|&&(frame, _)| frame == i) {
            if self.tick() != tick {
                self.advance(tick, dir)?;
            }
            if record {
                self.audit(dir, i)?;
            }
        }
        Ok(())
    }

    // Sweeping a vertical capsule along one horizontal axis sweeps its spine
    // into a rectangle. Its distance to an axis-aligned face is exact.
    pub fn passage(&self, side: bool, cart: bool) -> Option<bool> {
        let required = if side {
            (1 << 4) | (1 << 5)
        } else {
            (1 << 2) | (1 << 4)
        };
        if self.resident & required != required {
            return None;
        }
        let centre = if side {
            vec3(6.4, 1.02, 16.)
        } else {
            vec3(3.2, 1.02, 12.8)
        };
        let travel = if side { Vec3::X * 2.4 } else { Vec3::Z * 2.2 };
        let extent = travel
            + match (cart, side) {
                (true, true) => vec3(0.97, 0.9, 0.725),
                (true, false) => vec3(0.725, 0.9, 0.97),
                _ => Vec3::Y * 0.56,
            };
        let radius = if cart { 0.005 } else { 0.345 };
        let blocked = self.chunks.values().flat_map(|p| &p.faces).any(|q| {
            let gap = (q.lo - centre - extent)
                .max(centre - extent - q.hi)
                .max(Vec3::ZERO);
            gap.length_squared() <= radius * radius
        });
        Some(!blocked)
    }

    fn audit(&self, dir: &Path, frame: u32) -> io::Result<()> {
        let mut bytes = Vec::new();
        for id in [2, 4, 5] {
            let page = self.chunks.get(&id).ok_or_else(invalid)?;
            bytes.extend_from_slice(&page.cells);
            for &i in &page.mesh.indices {
                let p = page.mesh.positions[i as usize];
                for v in [p.x, p.y, p.z] {
                    bytes.extend(v.to_le_bytes());
                }
            }
        }
        fs::write(dir.join(format!("{frame}.mesh")), bytes)?;
        let records = self.mine.snapshot().ok_or_else(invalid)?;
        fs::write(dir.join(format!("{frame}.world")), records.concat())?;
        let mut result = Vec::new();
        for side in [false, true] {
            for cart in [false, true] {
                result.push(u8::from(self.passage(side, cart).ok_or_else(invalid)?));
            }
        }
        fs::write(dir.join(format!("{frame}.probe")), result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_seams_keep_halos_and_collision_after_reentry_and_restart() {
        let root = std::env::temp_dir().join(format!("riven-reentry-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let mut m = Gallery::open(&root, false, false).unwrap();
        assert_eq!(m.resident, 252);
        let before = m.chunks[&4].cells.clone();
        let stable = m.chunks[&5].mesh.positions.as_ptr();
        m.changed = 0;
        m.advance(29, &root).unwrap();
        assert_eq!(m.changed, 20);
        assert_eq!(stable, m.chunks[&5].mesh.positions.as_ptr());
        let next = &m.chunks[&4].cells;
        assert_ne!(&before[..324], &next[..324]);
        assert_eq!(&before[324..], &next[324..]);
        assert_eq!(&m.chunks[&2].cells[16 * 324..], &next[..648]);
        for (tick, foot, cart) in [(29, false, false), (30, true, false), (42, true, true)] {
            m.advance(tick, &root).unwrap();
            assert_eq!(m.passage(false, false), Some(foot));
            assert_eq!(m.passage(false, true), Some(cart));
        }
        m.changed = 0;
        m.advance(43, &root).unwrap();
        assert_eq!(m.changed, 0);
        for tick in [44, 45] {
            m.changed = 0;
            m.advance(tick, &root).unwrap();
            assert_eq!(m.changed, 48);
            assert_eq!(m.passage(true, true), Some(tick == 45));
            for z in 0..18 {
                let row = z * 324;
                assert_eq!(
                    &m.chunks[&4].cells[row + 288..row + 324],
                    &m.chunks[&5].cells[row..row + 36]
                );
            }
        }
        let world = m.mine.snapshot().unwrap();
        m.focus(116).unwrap();
        assert_eq!(m.chunks.len(), 4);
        assert_eq!(m.passage(false, true), None);
        assert_eq!(m.passage(true, false), None);
        assert_eq!(m.mine.dig([6, 1, 31], [10, 7, 33]), None);
        assert_eq!(m.mine.snapshot().unwrap(), world);
        m.focus(32).unwrap();
        let restored = Gallery::open(&root, false, true).unwrap();
        assert_eq!(world, restored.mine.snapshot().unwrap());
        for (&id, p) in &m.chunks {
            assert_eq!(p.cells, restored.chunks[&id].cells);
            assert_eq!(p.mesh.indices, restored.chunks[&id].mesh.indices);
            assert_eq!(p.mesh.positions, restored.chunks[&id].mesh.positions);
        }
        for side in [true, false] {
            assert_eq!(m.passage(side, true), Some(true));
            assert_eq!(restored.passage(side, true), Some(true));
        }
        for (start, stride) in [(32, 4), (40, 16)] {
            m.focus(start).unwrap();
            for _ in 0..32 {
                m.travel(stride).unwrap();
            }
            assert_eq!(m.resident, 0xf000);
            for _ in 0..32 {
                if m.centre == start {
                    break;
                }
                m.travel(-stride).unwrap();
            }
            assert_eq!(m.centre, start);
            assert_eq!(m.mine.snapshot().unwrap(), world);
        }
        fs::remove_dir_all(root).unwrap();
    }
}
