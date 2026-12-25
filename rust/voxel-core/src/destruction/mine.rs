//! Two connected galleries. Only the camera's working set owns dense terrain.
//! The sparse cut list, roof owners and hydraulic grid stay authoritative
//! across eviction. A missing render page never opens a water route.
use super::{archive, flood};
pub mod drift;
pub mod timber;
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
use timber::Rack;

const WIDTH: usize = 32;
const LENGTH: usize = 128;
const N: usize = WIDTH * LENGTH;
const PAGES: usize = 16;
pub const ROOFS: [usize; 2] = [48, 80];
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rack: Option<Rack>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    drift: Option<drift::Drift>,
}

/// Update policy for one accepted brush. Mesh and collision share a padded page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MineUpdate {
    Full,
    Independent,
    Shared,
}

#[derive(Clone, Copy)]
struct CutColumn {
    x: u8,
    z: u8,
    levels: u16,
}

/// Independent save generation, without resident pages or worker tickets.
pub struct MineSnapshot {
    header: Header,
    cuts: Cuts,
}

impl MineSnapshot {
    pub fn encode(self) -> Option<Vec<Vec<u8>>> {
        Self::encode_parts(self.header, &self.cuts)
    }

    fn encode_parts(mut header: Header, cuts: &Cuts) -> Option<Vec<Vec<u8>>> {
        let mut parts = Vec::new();
        for (page, cuts) in cuts.iter().enumerate() {
            let mut raw = header.tick.to_le_bytes().to_vec();
            raw.push(page as u8);
            for &i in cuts {
                raw.extend(i.to_le_bytes());
            }
            // Preserve legacy bytes for pages that contain only scripted materials.
            let rock = cuts.iter().any(|&i| original_at(page, i as usize) < 7);
            parts.push(archive::pack(if rock { b"RMP2" } else { b"RMP1" }, &raw));
        }
        header.pages = parts.iter().map(|p| fingerprint(p)).collect();
        parts.push(archive::pack(
            if header.drift.is_some() {
                b"RMH3"
            } else if header.rack.is_some() {
                b"RMH2"
            } else {
                b"RMH1"
            },
            &serde_json::to_vec(&header).ok()?,
        ));
        Some(parts)
    }
}

/// The lower face of a supported or falling span. Zero release means intact.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoofState {
    pub release: u32,
    pub bottom_mm: i64,
}

impl RoofState {
    pub fn falling(self) -> bool {
        self.release != 0 && self.bottom_mm != 0
    }
}

pub struct Mine {
    drift: Option<drift::Drift>,
    rack: Option<Rack>,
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
    pending_support: u8,
}

impl Default for Mine {
    fn default() -> Self {
        let mut mine = Self {
            rack: None,
            drift: None,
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
            pending_support: 0,
        };
        for z in 1..15 {
            for x in 3..13 {
                mine.water[z * WIDTH + x] = 384_000;
            }
        }
        mine.refresh();
        mine.project_water();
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
    fn clear_chute(&self) -> bool {
        (17..46).all(|z| (6..10).all(|x| (1..=8).all(|y| self.cell(x, y, z) == 0)))
    }

    /// Install the four guided ties in an empty, dry channel.
    /// Fixed pins give a control with the same moving timber and water.
    pub fn install_rack(&mut self, fixed: bool) -> bool {
        if self.rack.is_some() || self.drift.is_some() || self.has_outflow() || !self.clear_chute()
        {
            return false;
        }
        self.rack = Some(Rack::new(fixed));
        true
    }

    pub fn rack(&self) -> Option<&Rack> {
        self.rack.as_ref()
    }

    fn project_water(&mut self) {
        flood::project_surface(STEP, &self.water, &self.field, &mut self.surface);
    }

    /// Integer millilitres in row-major XZ order, including unloaded cells.
    pub fn water_ml(&self) -> &[i64] {
        &self.water
    }

    /// A wet cell outside the initial pool keeps the flow clock active.
    pub fn has_outflow(&self) -> bool {
        self.water
            .iter()
            .enumerate()
            .any(|(i, &ml)| ml > 0 && (i / WIDTH >= 15 || !(3..13).contains(&(i % WIDTH))))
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
        self.cut(lo, hi, None, 7)
    }

    /// Compare rebuilding every resident page with independent or fused
    /// readers of the same column changes. The regular dig API stays direct.
    pub fn dig_tracked(
        &mut self,
        lo: [usize; 3],
        hi: [usize; 3],
        policy: MineUpdate,
    ) -> Option<usize> {
        self.cut(lo, hi, Some(policy), 7)
    }

    /// First diggable cell along a ray in grid coordinates. The bed and
    /// absent pages stop the ray. A camera inside a solid cannot dig through it.
    pub fn pick(&self, origin: [f32; 3], direction: [f32; 3], range: f32) -> Option<[usize; 3]> {
        use crate::{edition::raycast::voxel_raycast, math::Vector3f};
        if !range.is_finite() || range <= 0. || !origin.iter().all(|v| v.is_finite()) {
            return None;
        }
        let length = direction.iter().map(|d| d * d).sum::<f32>().sqrt();
        if !length.is_finite() || length == 0. {
            return None;
        }
        let [x, y, z] = origin;
        let [dx, dy, dz] = direction.map(|d| d / length);
        let sample = |x: usize, y: usize, z: usize| {
            (x < WIDTH && y < 16 && z < LENGTH && self.resident & (1 << address(x, y, z).0) != 0)
                .then(|| self.cell(x, y, z))
        };
        // At an integer boundary DDA starts in the cell on the travel side.
        let start = std::array::from_fn::<_, 3, _>(|i| {
            let v = origin[i];
            (v.floor() as i32).saturating_sub(i32::from(v.fract() == 0. && direction[i] < 0.))
                as usize
        });
        if sample(start[0], start[1], start[2])? != 0 {
            return None;
        }
        let hit = voxel_raycast(
            Vector3f::new(x, y, z),
            Vector3f::new(dx, dy, dz),
            range,
            |state| {
                let p = state.position;
                sample(p.x as usize, p.y as usize, p.z as usize) != Some(0)
            },
        )?
        .position;
        let [x, y, z] = [hit.x as usize, hit.y as usize, hit.z as usize];
        (sample(x, y, z)? > 1).then_some([x, y, z])
    }

    /// The free brush can remove natural rock as well as gates and supports.
    /// Reject the whole stroke if any part lies outside resident terrain.
    pub fn excavate(&mut self, at: [usize; 3], precision: bool) -> Option<usize> {
        let [x, y, z] = at;
        if x >= WIDTH || y >= 16 || z >= LENGTH || self.cell(x, y, z) <= 1 {
            return None;
        }
        let r = usize::from(!precision);
        let lo = at.map(|v| v.saturating_sub(r));
        let hi = [
            (x + r + 1).min(WIDTH),
            (y + r + 1).min(16),
            (z + r + 1).min(LENGTH),
        ];
        self.cut(lo, hi, None, 2)
    }

    fn cut(
        &mut self,
        lo: [usize; 3],
        hi: [usize; 3],
        policy: Option<MineUpdate>,
        minimum: u8,
    ) -> Option<usize> {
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
        let mut changes = Vec::new();
        for z in lo[2]..hi[2] {
            for x in lo[0]..hi[0] {
                let mut levels = 0u16;
                for y in lo[1]..hi[1] {
                    let (p, i) = address(x, y, z);
                    if original(x, y, z) >= minimum && self.cuts[p].insert(i) {
                        levels |= 1 << y;
                        removed += 1;
                    }
                }
                if levels == 0 {
                    continue;
                }
                let column = CutColumn {
                    x: x as u8,
                    z: z as u8,
                    levels,
                };
                match policy {
                    None => {
                        self.invalidate_page(column);
                        self.open_bed(column);
                        self.check_post(column);
                    }
                    Some(MineUpdate::Full) => (),
                    Some(_) => changes.push(column),
                }
            }
        }
        if removed == 0 {
            return Some(0);
        }
        match policy {
            Some(MineUpdate::Full) => {
                self.tickets.fill(0);
                self.dirty = self.resident;
                self.refresh();
                self.pending_support = 0b11;
            }
            Some(MineUpdate::Independent) => {
                for &c in &changes {
                    self.invalidate_page(c);
                }
                for &c in &changes {
                    self.check_post(c);
                }
                for &c in &changes {
                    self.open_bed(c);
                }
            }
            Some(MineUpdate::Shared) => {
                for c in changes {
                    self.invalidate_page(c);
                    self.check_post(c);
                    self.open_bed(c);
                }
            }
            None => (),
        }
        self.dirty &= self.resident;
        if self.drift.is_some() && lo[2] < 24 && hi[2] > 22 {
            self.detach()?;
        }
        Some(removed)
    }

    fn invalidate_page(&mut self, c: CutColumn) {
        let (x, z) = (usize::from(c.x), usize::from(c.z));
        // Include non-resident halo neighbours with preparation in flight.
        for zz in z.saturating_sub(1)..=(z + 1).min(LENGTH - 1) {
            for xx in x.saturating_sub(1)..=(x + 1).min(WIDTH - 1) {
                let neighbor = address(xx, 0, zz).0;
                self.tickets[neighbor] = 0;
                self.dirty |= 1 << neighbor;
            }
        }
    }

    fn open_bed(&mut self, c: CutColumn) {
        if c.levels & (1 << 1) != 0 {
            self.field[4 * (usize::from(c.z) * WIDTH + usize::from(c.x))] = 0.;
        }
    }

    fn check_post(&mut self, c: CutColumn) {
        if matches!(c.x, 3 | 4 | 11 | 12) {
            for (id, z) in ROOFS.into_iter().enumerate() {
                if (z - 1..=z).contains(&usize::from(c.z)) {
                    self.pending_support |= 1 << id;
                }
            }
        }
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

    /// Derive the pose directly from the saved simulation clock, even before
    /// the first step after a reload or when both span pages are absent.
    pub fn roofs(&self) -> [RoofState; 2] {
        std::array::from_fn(|id| RoofState {
            release: self.released[id],
            bottom_mm: self.height(id),
        })
    }

    /// Free Dig treats the two broken posts as crushed when their roof
    /// releases. Retire even the unloaded half and invalidate its halo.
    pub fn advance_free(&mut self, expected: u32) -> Option<()> {
        self.advance_play(expected)?;
        for (i, z) in ROOFS.into_iter().enumerate() {
            if self.released[i] != self.tick {
                continue;
            }
            for x in [3, 4, 11, 12] {
                for zz in [z - 1, z] {
                    let mut levels = 0;
                    for y in 1..=8 {
                        let (page, index) = address(x, y, zz);
                        if self.cuts[page].insert(index) {
                            levels |= 1 << y;
                        }
                    }
                    if levels != 0 {
                        let col = CutColumn {
                            x: x as u8,
                            z: zz as u8,
                            levels,
                        };
                        self.invalidate_page(col);
                        self.open_bed(col);
                    }
                }
            }
        }
        self.dirty &= self.resident;
        Some(())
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

    /// Advance the playable mine and return tick, removed count and both
    /// roof release times and heights. The surface remains available.
    pub fn advance_play(&mut self, expected: u32) -> Option<[i64; 6]> {
        self.integrate(expected, false).map(|(events, _)| events)
    }

    /// Include flux, fingerprints and regional volumes for audit replays.
    pub fn advance(&mut self, expected: u32) -> Option<Vec<i64>> {
        let (events, flux) = self.integrate(expected, true)?;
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
        let signed: i64 = (0..WIDTH).map(|x| flux[4 * (47 * WIDTH + x) + 1]).sum();
        let bypass: i64 = (36..44).map(|z| flux[4 * (z * WIDTH + 15)]).sum();
        let h = |v: &[u8]| (fingerprint(v) & 0xffff_ffff) as i64;
        let mut result = Vec::with_capacity(14);
        result.extend(events);
        result.extend([
            signed,
            bypass,
            h(bytemuck::cast_slice(&self.water)),
            h(bytemuck::cast_slice(&self.field)),
        ]);
        result.extend(volumes);
        Some(result)
    }

    fn integrate(&mut self, expected: u32, diagnostics: bool) -> Option<([i64; 6], Vec<i64>)> {
        if self.tick != expected {
            return None;
        }
        self.tick = self.tick.checked_add(1)?;
        // Edits can change support only once, but motion and flow continue
        // through quiet ticks. A restored checkpoint already validated both spans.
        if self.drift.is_some() {
            let roof = self.roofs().map(|r| r.bottom_mm as f32 * 0.001);
            self.drift
                .as_mut()?
                .step(&self.cuts, roof, &self.water, &mut self.field)?;
        }
        let pending = std::mem::take(&mut self.pending_support);
        for (id, z) in ROOFS.into_iter().enumerate() {
            if pending & (1 << id) != 0 && self.released[id] == 0 && !self.supported(z) {
                self.released[id] = self.tick;
            }
            let crest = (2000 - self.height(id)).max(0) as f32 * 0.001;
            for k in z - 2..z + 2 {
                for x in 3..13 {
                    self.field[4 * (k * WIDTH + x) + 1] = crest;
                }
            }
        }
        if let Some(rack) = &mut self.rack {
            rack.step(self.tick, &self.water, &mut self.field)?;
        }
        let solve = if diagnostics {
            flood::grid_step
        } else {
            flood::grid_surface_step
        };
        let next = solve(WIDTH, STEP, &self.water, &self.field, 1. / 30.)?;
        self.water = next.water;
        self.field = next.field;
        self.surface = next.surface;
        if self.water.iter().sum::<i64>() != TOTAL {
            return None;
        }
        let events = [
            self.tick as i64,
            self.cuts.iter().map(|p| p.len() as i64).sum(),
            self.released[0].into(),
            self.height(0),
            self.released[1].into(),
            self.height(1),
        ];
        Some((events, next.flux))
    }

    fn save_header(&self) -> Header {
        Header {
            tick: self.tick,
            released: self.released,
            water: self.water.clone(),
            field: self.field.iter().map(|v| v.to_bits()).collect(),
            pages: Vec::new(),
            rack: self.rack,
            drift: self.drift.clone(),
        }
    }

    /// Copy only authoritative state. The owner can keep editing while another
    /// thread serializes, compresses and writes this generation.
    pub fn freeze(&self) -> MineSnapshot {
        MineSnapshot {
            header: self.save_header(),
            cuts: self.cuts.clone(),
        }
    }

    pub fn snapshot(&self) -> Option<Vec<Vec<u8>>> {
        MineSnapshot::encode_parts(self.save_header(), &self.cuts)
    }

    /// Read a slot ordering hint from one page. Restore still validates
    /// every page against the header before the host accepts a candidate.
    pub fn saved_page_tick(page: &[u8]) -> Option<u32> {
        let magic = if page.starts_with(b"RMP2") {
            b"RMP2"
        } else {
            b"RMP1"
        };
        let raw = archive::unpack(magic, page, 8197).ok()?;
        Some(u32::from_le_bytes(raw.get(..4)?.try_into().ok()?))
    }

    pub fn restore(parts: &[Vec<u8>]) -> Option<Self> {
        if parts.len() != PAGES + 1 {
            return None;
        }
        let drift = parts[PAGES].starts_with(b"RMH3");
        let timber = parts[PAGES].starts_with(b"RMH2");
        let data = archive::unpack(
            if drift {
                b"RMH3"
            } else if timber {
                b"RMH2"
            } else {
                b"RMH1"
            },
            &parts[PAGES],
            512 * 1024,
        )
        .ok()?;
        let header: Header = serde_json::from_slice(&data).ok()?;
        if header.drift.is_some() != drift
            || header.rack.is_some() != timber
            || header.rack.is_some_and(|r| !r.valid(header.tick))
            || header.pages.len() != PAGES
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
        mine.rack = header.rack;
        mine.drift = header.drift;
        mine.tick = header.tick;
        mine.released = header.released;
        mine.water = header.water;
        for (id, page) in parts[..PAGES].iter().enumerate() {
            if fingerprint(page) != header.pages[id] {
                return None;
            }
            let rock = page.starts_with(b"RMP2");
            let raw = archive::unpack(if rock { b"RMP2" } else { b"RMP1" }, page, 8197).ok()?;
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
                    || original_at(id, i) < if rock { 2 } else { 7 }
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
        if mine.drift.as_ref().is_some_and(|d| !d.valid(&mine)) {
            return None;
        }
        if let Some(rack) = mine.rack {
            if !mine.clear_chute()
                || (6..10).any(|x| mine.field[4 * (timber::FACE * WIDTH + x) + 1] != rack.crest())
            {
                return None;
            }
        }
        mine.project_water();
        Some(mine)
    }
}

type Cuts = [BTreeSet<u16>; PAGES];
// Never serialize tickets. A restored world cannot adopt an old host node.
static NEXT: AtomicI64 = AtomicI64::new(1);

fn original_at(id: usize, i: usize) -> u8 {
    original(id % 2 * 16 + i / 16 % 16, i % 16, id / 2 * 16 + i / 256)
}

fn cell(cuts: &Cuts, x: usize, y: usize, z: usize) -> u8 {
    let id = original(x, y, z);
    if id > 1 {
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

#[test]
fn direct_cuts_accumulate_only_touched_spans() {
    let mut mine = Mine::default();
    mine.focus(48, false).unwrap();
    assert_eq!(mine.dig([4, 1, 31], [10, 8, 33]), None);
    assert_eq!(mine.pending_support, 0);
    mine.focus(48, true).unwrap();
    mine.dig([6, 1, 22], [10, 7, 24]).unwrap();
    assert_eq!(mine.pending_support, 0);
    for x in [3, 11] {
        assert_eq!(mine.dig([x, 4, 47], [x + 2, 5, 49]), Some(4));
        assert_eq!(mine.pending_support, 1);
    }
    mine.dig([3, 1, 79], [5, 9, 81]).unwrap();
    assert_eq!(mine.pending_support, 3);
    assert!(mine.advance_play(1).is_none());
    assert_eq!(mine.advance_play(0).unwrap()[2], 1);
    assert_eq!(mine.dig([3, 1, 79], [5, 9, 81]), Some(0));
    assert_eq!(mine.pending_support, 0);
    assert_eq!(mine.advance(1).unwrap().len(), 14);
}
