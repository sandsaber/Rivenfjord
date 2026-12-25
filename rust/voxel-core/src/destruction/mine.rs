//! Two connected galleries. Only the camera's working set owns dense terrain.
//! The sparse cut list, roof owners and hydraulic grid stay authoritative
//! across eviction. A missing render page never opens a water route.
use super::{archive, flood};
use crate::math::Vector3i;
use crate::meshers::{CubesMesher, MesherInput, MesherOutput, VoxelMesher};
use crate::storage::{Allocator, ChannelId, VoxelBuffer};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::sync::{
    atomic::{AtomicI64, Ordering},
    mpsc,
};
use std::thread;

const WIDTH: usize = 32;
const LENGTH: usize = 128;
const N: usize = WIDTH * LENGTH;
const PAGES: usize = 16;
const ROOFS: [usize; 2] = [48, 80];
const TOTAL: i64 = 14 * 10 * 384_000;
pub const STEP: f32 = 0.4;

fn address(x: usize, y: usize, z: usize) -> (usize, u16) {
    (
        z / 16 * 2 + x / 16,
        (((z % 16) * 16 + x % 16) * 16 + y) as u16,
    )
}

fn original(x: usize, y: usize, z: usize) -> u8 {
    if y == 0 {
        return 1;
    }
    if (3..13).contains(&x) {
        if matches!(z, 15 | 16 | 22 | 23 | 31 | 32) && y <= 8 {
            return 7;
        }
        if matches!(x, 3 | 4 | 11 | 12) && y <= 8 && ROOFS.iter().any(|&r| z == r - 1 || z == r) {
            return 8;
        }
        return 0;
    }
    if (19..29).contains(&x) && (36..96).contains(&z) {
        return 0;
    }
    if (13..19).contains(&x) && matches!(z,36..=43|68..=75|88..=95) {
        return if matches!(x, 15 | 16) && z < 88 && y <= 9 {
            7
        } else {
            0
        };
    }
    if y <= 3 + (x * 19 + z * 13 + z / 2) % 4 {
        2 + ((x * 13 + y * 3 + z / 2) % 5) as u8
    } else {
        0
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    tick: u32,
    released: [u32; 2],
    water: Vec<i64>,
    field: Vec<u32>,
    pages: Vec<u64>,
}

pub struct Mine {
    tick: u32,
    cuts: Cuts,
    tickets: [i64; PAGES],
    worker: Option<Worker>,
    released: [u32; 2],
    water: Vec<i64>,
    field: Vec<f32>,
    surface: Vec<f32>,
    resident: u16,
    dirty: u16,
}

impl Default for Mine {
    fn default() -> Self {
        let mut mine = Self {
            tick: 0,
            cuts: Default::default(),
            tickets: [0; PAGES],
            worker: None,
            released: [0; 2],
            water: vec![0; N],
            field: vec![0.; N * 4],
            surface: vec![0.; N * 4],
            resident: 0,
            dirty: 0,
        };
        for z in 1..15 {
            for x in 3..13 {
                mine.water[z * WIDTH + x] = 384_000;
            }
        }
        mine.refresh();
        mine
    }
}

fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, &v| {
        (h ^ u64::from(v)).wrapping_mul(0x100000001b3)
    })
}

impl Mine {
    pub fn tick(&self) -> u32 {
        self.tick
    }
    pub fn surface(&self) -> &[f32] {
        &self.surface
    }

    fn cell(&self, x: usize, y: usize, z: usize) -> u8 {
        cell(&self.cuts, x, y, z)
    }

    /// One in-flight page per mine. Prediction never grants editing rights.
    pub fn prefetch(&mut self, id: usize, mesher: CubesMesher) -> bool {
        if id >= PAGES || self.resident & (1 << id) != 0 {
            return false;
        }
        if self.worker.is_none() {
            self.worker = Worker::start();
        }
        let Some(worker) = self.worker.as_mut() else {
            return false;
        };
        if worker.busy {
            return false;
        }
        let ticket = NEXT.fetch_add(1, Ordering::Relaxed);
        if worker
            .jobs
            .try_send(Job {
                id,
                ticket,
                cuts: self.cuts.clone(),
                mesher,
            })
            .is_err()
        {
            return false;
        }
        worker.busy = true;
        self.tickets[id] = ticket;
        true
    }

    pub fn poll(&mut self) -> Option<PreparedPage> {
        let worker = self.worker.as_mut()?;
        match worker.done.try_recv() {
            Ok(page) => {
                worker.busy = false;
                (self.tickets[page.id] == page.ticket).then_some(page)
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.worker = None;
                None
            }
            Err(mpsc::TryRecvError::Empty) => None,
        }
    }

    /// Validate again when a detached Godot node actually enters the tree.
    pub fn claim(&mut self, id: usize, ticket: i64) -> bool {
        if id >= PAGES || ticket == 0 || self.tickets[id] != ticket || self.dirty & (1 << id) == 0 {
            return false;
        }
        self.tickets[id] = 0;
        self.dirty &= !(1 << id);
        true
    }

    /// The caller instantiates and drops dense meshes and shapes by these masks.
    /// The halo comes from immutable terrain plus edits, including absent pages.
    pub fn focus(&mut self, z: usize, all: bool) -> Option<[i32; 3]> {
        if z >= LENGTH {
            return None;
        }
        let centre = z / 16;
        let mut next = 0u16;
        for pair in 0..8 {
            if all || centre.abs_diff(pair) <= 1 {
                next |= 3 << (2 * pair);
            }
        }
        let drop = self.resident & !next;
        let load = next & !self.resident;
        self.resident = next;
        self.dirty = (self.dirty | load) & next;
        Some([drop.into(), load.into(), next.into()])
    }

    pub fn dirty(&self) -> u16 {
        self.dirty
    }

    pub fn page(&mut self, id: usize) -> Option<Vec<u8>> {
        if id >= PAGES || self.resident & (1 << id) == 0 {
            return None;
        }
        let mut data = vec![0; 18 * 18 * 18];
        fill_page(&self.cuts, id, &mut data);
        self.tickets[id] = 0;
        self.dirty &= !(1 << id);
        Some(data)
    }

    /// A cut is atomic across the loaded pages. Do not edit half a brush
    /// at an unloaded seam or count its rewards twice after a retry.
    pub fn dig(&mut self, lo: [usize; 3], hi: [usize; 3]) -> Option<usize> {
        if hi[0] > WIDTH || hi[1] > 16 || hi[2] > LENGTH || (0..3).any(|i| hi[i] <= lo[i]) {
            return None;
        }
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                if self.resident & (1 << address(x, 0, z).0) == 0 {
                    return None;
                }
            }
        }
        let mut removed = 0;
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                for y in lo[1]..hi[1] {
                    let (p, i) = address(x, y, z);
                    if original(x, y, z) < 7 || !self.cuts[p].insert(i) {
                        continue;
                    }
                    removed += 1;
                    // The hydraulic bed samples exactly y=1. A successful cut
                    // only opens this column, even at a shared mesh seam.
                    if y == 1 {
                        self.field[4 * (z * WIDTH + x)] = 0.;
                    }
                    for zz in z.saturating_sub(1)..=(z + 1).min(LENGTH - 1) {
                        for xx in x.saturating_sub(1)..=(x + 1).min(WIDTH - 1) {
                            let neighbor = address(xx, y, zz).0;
                            self.tickets[neighbor] = 0;
                            self.dirty |= 1 << neighbor;
                        }
                    }
                }
            }
        }
        self.dirty &= self.resident;
        Some(removed)
    }

    fn refresh(&mut self) {
        for z in 0..LENGTH {
            for x in 0..WIDTH {
                self.field[4 * (z * WIDTH + x)] = if self.cell(x, 1, z) == 0 { 0. } else { -1. };
            }
        }
    }

    // Test each 2x2 timber post for a six-connected path to its head.
    fn supported(&self, z: usize) -> bool {
        for x in [3, 11] {
            let mut seen = 0u32;
            let mut pending = 15u32;
            while pending != 0 {
                let b = pending.trailing_zeros();
                pending &= pending - 1;
                if seen & (1 << b) != 0 {
                    continue;
                }
                seen |= 1 << b;
                let i = b as usize;
                if self.cell(x + i % 2, 1 + i / 4, z - 1 + i / 2 % 2) != 8 {
                    continue;
                }
                if b >= 28 {
                    return true;
                }
                pending |= (1 << (b ^ 1)) | (1 << (b ^ 2)) | (1 << (b + 4));
                if b >= 4 {
                    pending |= 1 << (b - 4);
                }
            }
        }
        false
    }

    /// Vertical motion under gravity in millimetres at 30 Hz. No solver
    /// cache or ownership depends on the viewer's working set.
    fn height(&self, id: usize) -> i64 {
        let release = self.released[id];
        if release == 0 {
            return 3200;
        }
        let dt = i64::from((self.tick - release).min(30));
        (3200 - 9810 * dt * dt / 1800).max(0)
    }

    pub fn advance(&mut self, expected: u32) -> Option<Vec<i64>> {
        if self.tick != expected {
            return None;
        }
        self.tick = self.tick.checked_add(1)?;
        for (id, z) in ROOFS.into_iter().enumerate() {
            if self.released[id] == 0 && !self.supported(z) {
                self.released[id] = self.tick;
            }
            let crest = (2000 - self.height(id)).max(0) as f32 * 0.001;
            for k in z - 2..z + 2 {
                for x in 3..13 {
                    self.field[4 * (k * WIDTH + x) + 1] = crest;
                }
            }
        }
        let next = flood::grid_step(WIDTH, STEP, &self.water, &self.field, 1. / 30.)?;
        self.water = next.water;
        self.field = next.field;
        self.surface = next.surface;
        if self.water.iter().sum::<i64>() != TOTAL {
            return None;
        }
        let mut volumes = [0i64; 4];
        for (i, &ml) in self.water.iter().enumerate() {
            let z = i / WIDTH;
            volumes[if i % WIDTH >= 16 {
                3
            } else if z < 48 {
                0
            } else if z < 80 {
                1
            } else {
                2
            }] += ml;
        }
        let signed: i64 = (0..WIDTH)
            .map(|x| next.flux[4 * (47 * WIDTH + x) + 1])
            .sum();
        let bypass: i64 = (36..44).map(|z| next.flux[4 * (z * WIDTH + 15)]).sum();
        let h = |v: &[u8]| (fingerprint(v) & 0xffff_ffff) as i64;
        let mut result = vec![
            self.tick as i64,
            self.cuts.iter().map(|p| p.len() as i64).sum(),
            self.released[0].into(),
            self.height(0),
            self.released[1].into(),
            self.height(1),
            signed,
            bypass,
            h(bytemuck::cast_slice(&self.water)),
            h(bytemuck::cast_slice(&self.field)),
        ];
        result.extend(volumes);
        Some(result)
    }

    /// The common header binds all pages, including unchanged pages, to
    /// the same tick. The host writes it last in an unpublished generation.
    pub fn snapshot(&self) -> Option<Vec<Vec<u8>>> {
        let mut parts = Vec::new();
        for (page, cuts) in self.cuts.iter().enumerate() {
            let mut raw = self.tick.to_le_bytes().to_vec();
            raw.push(page as u8);
            for &i in cuts {
                raw.extend(i.to_le_bytes());
            }
            parts.push(archive::pack(b"RMP1", &raw));
        }
        let header = Header {
            tick: self.tick,
            released: self.released,
            water: self.water.clone(),
            field: self.field.iter().map(|v| v.to_bits()).collect(),
            pages: parts.iter().map(|p| fingerprint(p)).collect(),
        };
        parts.push(archive::pack(b"RMH1", &serde_json::to_vec(&header).ok()?));
        Some(parts)
    }

    pub fn restore(parts: &[Vec<u8>]) -> Option<Self> {
        if parts.len() != PAGES + 1 {
            return None;
        }
        let data = archive::unpack(b"RMH1", &parts[PAGES], 512 * 1024).ok()?;
        let header: Header = serde_json::from_slice(&data).ok()?;
        if header.pages.len() != PAGES
            || header.tick == u32::MAX
            || header.water.len() != N
            || header.field.len() != 4 * N
            || header.water.iter().any(|&v| !(0..=TOTAL).contains(&v))
            || header.water.iter().sum::<i64>() != TOTAL
            || header.released.iter().any(|&t| t > header.tick)
        {
            return None;
        }
        let mut mine = Self::default();
        mine.tick = header.tick;
        mine.released = header.released;
        mine.water = header.water;
        for (id, page) in parts[..PAGES].iter().enumerate() {
            if fingerprint(page) != header.pages[id] {
                return None;
            }
            let raw = archive::unpack(b"RMP1", page, 8197).ok()?;
            if raw.len() < 5
                || raw[..4] != mine.tick.to_le_bytes()
                || raw[4] as usize != id
                || raw.len().is_multiple_of(2)
            {
                return None;
            }
            for pair in raw[5..].chunks_exact(2) {
                let index = u16::from_le_bytes([pair[0], pair[1]]);
                let i = index as usize;
                if i >= 4096
                    || original(id % 2 * 16 + i / 16 % 16, i % 16, id / 2 * 16 + i / 256) < 7
                    || !mine.cuts[id].insert(index)
                {
                    return None;
                }
            }
        }
        mine.refresh();
        for (i, &bits) in header.field.iter().enumerate() {
            let v = f32::from_bits(bits);
            if !v.is_finite()
                || v.abs() > 10.
                || (i % 4 == 0 && (mine.field[i] != v || (v < 0. && mine.water[i / 4] != 0)))
            {
                return None;
            }
            mine.field[i] = v;
        }
        for (id, z) in ROOFS.into_iter().enumerate() {
            if (mine.released[id] == 0) != mine.supported(z) {
                return None;
            }
        }
        Some(mine)
    }
}

type Cuts = [BTreeSet<u16>; PAGES];
// Never serialize tickets. A restored world cannot adopt an old host node.
static NEXT: AtomicI64 = AtomicI64::new(1);

fn cell(cuts: &Cuts, x: usize, y: usize, z: usize) -> u8 {
    let id = original(x, y, z);
    if id >= 7 {
        let (page, index) = address(x, y, z);
        if cuts[page].contains(&index) {
            return 0;
        }
    }
    id
}

fn fill_page(cuts: &Cuts, id: usize, data: &mut [u8]) {
    for z in 0..18 {
        for x in 0..18 {
            let xx = (id % 2 * 16 + x).wrapping_sub(1);
            let zz = (id / 2 * 16 + z).wrapping_sub(1);
            if xx >= WIDTH || zz >= LENGTH {
                continue;
            }
            for y in 0..16 {
                data[(z * 18 + x) * 18 + y + 1] = cell(cuts, xx, y, zz);
            }
        }
    }
}

struct Job {
    id: usize,
    ticket: i64,
    cuts: Cuts,
    mesher: CubesMesher,
}

pub struct PreparedPage {
    pub id: usize,
    pub ticket: i64,
    pub cells: VoxelBuffer,
    pub mesh: MesherOutput,
}

struct Worker {
    jobs: mpsc::SyncSender<Job>,
    done: mpsc::Receiver<PreparedPage>,
    thread: thread::JoinHandle<()>,
    busy: bool,
}

impl Worker {
    fn start() -> Option<Self> {
        let (jobs, rx) = mpsc::sync_channel::<Job>(1);
        let (tx, done) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("mine-page".into())
            .spawn(move || {
                while let Ok(Job {
                    id,
                    ticket,
                    cuts,
                    mesher,
                }) = rx.recv()
                {
                    let mut cells = VoxelBuffer::new(Allocator::Default);
                    cells.create(Vector3i::new(18, 18, 18));
                    fill_page(&cuts, id, cells.channel_bytes_mut(ChannelId::Color.index()));
                    let mut mesh = MesherOutput::default();
                    mesher.build(&mut mesh, &MesherInput::new(&cells, Vector3i::zero(), 0));
                    if tx
                        .send(PreparedPage {
                            id,
                            ticket,
                            cells,
                            mesh,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            jobs,
            done,
            thread,
            busy: false,
        })
    }
}

impl Drop for Mine {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            drop(worker.jobs);
            let _ = worker.thread.join();
        }
    }
}
