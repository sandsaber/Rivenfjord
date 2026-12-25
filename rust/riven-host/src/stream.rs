//! Deep Shift's sparse world owns edits. The host owns only resident chunk data.
use crate::{
    checkpoint,
    wall::{cube_arrays, palette_mesh, palette_mesher, rectangles, Quad},
};
use glam::{vec3, Vec3};
use std::{collections::BTreeMap, fs, io, path::Path};
use voxel_core::{
    destruction::mine::{Mine, RoofState, ROOFS, STEP},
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
    pub ticket: i64,
}

impl Chunk {
    fn new(id: usize, cells: Vec<u8>) -> io::Result<Self> {
        let mut buffer = VoxelBuffer::with_size(Vector3i::new(18, 18, 18));
        buffer
            .channel_bytes_mut(ChannelId::Color.index())
            .copy_from_slice(&cells);
        let mesh = palette_mesh(&buffer, &COLORS)?;
        Self::from_mesh(id, cells, mesh, 0)
    }

    fn from_mesh(id: usize, cells: Vec<u8>, mesh: CubesArrays, ticket: i64) -> io::Result<Self> {
        let origin = vec3((id % 2 * 16) as f32, -1., (id / 2 * 16) as f32) * STEP;
        let faces = rectangles(&mesh, STEP, origin)?;
        Ok(Self {
            cells,
            mesh,
            origin,
            faces,
            ticket,
        })
    }
}

#[derive(Default)]
pub struct Lookahead {
    direction: i32,
    pub ready: BTreeMap<usize, Chunk>,
    pub submitted: usize,
    pub accepted: usize,
    pub rejected: usize,
}

pub struct Gallery {
    pub ahead: Lookahead,
    pub camera_z: f32,
    mine: Mine,
    pub pending_cut: bool,
    clock: u128,
    pub queued_tick: u32,
    flooding: bool,
    pub writer: Option<crate::writer::Writer>,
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

fn route(frame: u32, reversals: bool) -> f32 {
    let ramp = |start: f32, end: f32| {
        let t = ((frame as f32 - start) / (end - start)).clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let outbound = if reversals {
        47. * ramp(131., 154.) - 29. * ramp(154., 165.) + 58. * ramp(165., 185.)
    } else {
        76. * ramp(131., 172.)
    };
    32. + 8. * ramp(78., 100.) + outbound - 84. * ramp(if reversals { 185. } else { 178. }, 222.)
}

impl Gallery {
    #[cfg(test)]
    pub fn open(dir: &Path, full: bool, resume: bool) -> io::Result<Self> {
        Self::load(dir, full, resume, false)
    }

    pub fn seed_frame(dir: &Path, wide: bool, twin: bool) -> io::Result<()> {
        if !dir.join("shift.0").try_exists()? && !dir.join("shift.1").try_exists()? {
            let m = if twin {
                Mine::twin_gallery()
            } else {
                Mine::timber_gallery(wide)
            };
            checkpoint::save(dir, &m.ok_or_else(invalid)?, 0)?;
        }
        Ok(())
    }
    pub fn drift(&self) -> Option<&voxel_core::destruction::mine::drift::Drift> {
        self.mine.drift()
    }
    pub fn frame_version(&self) -> io::Result<u64> {
        self.mine.frame_revision().ok_or_else(invalid)
    }

    // Only the restarted replay receives delayed commands. Check their
    // effect before the next physics step can change the saved world.
    pub fn probe_retry(&mut self, frame: u32, dir: &Path) -> io::Result<i32> {
        use voxel_core::destruction::support::CutError;
        let version = self.frame_version()?;
        if frame == 12 {
            fs::write(dir.join("request.bin"), version.to_le_bytes())?;
        }
        let (expected, at) = match frame {
            34 => {
                let bytes = fs::read(dir.join("request.bin"))?;
                (
                    u64::from_le_bytes(bytes.try_into().map_err(|_| invalid())?),
                    [11, 3, 22],
                )
            }
            38 => (version, [11, 3, 23]),
            74 => (version, [4, 3, 22]),
            _ => return Ok(0),
        };
        let before = self.records()?;
        let code = match self.mine.cut_frame(expected, at, true) {
            Err(CutError::StaleRevision) if frame == 34 => 1,
            Ok(0) if frame != 34 => 2,
            _ => return Err(invalid()),
        };
        if self.records()? != before {
            return Err(invalid());
        }
        Ok(code)
    }

    pub fn beyond_throat(&self) -> i64 {
        self.mine.water_ml()[33 * 32..].iter().sum()
    }

    pub fn seed_channel(dir: &Path, fixed: bool) -> io::Result<()> {
        if dir.join("shift.0").try_exists()? || dir.join("shift.1").try_exists()? {
            return Ok(());
        }
        let mut m = Mine::default();
        m.focus(32, false).ok_or_else(invalid)?;
        for _ in 0..27 {
            step(&mut m)?;
        }
        // The middle four columns form an open chute from the lake to the roof.
        m.dig([6, 1, 31], [10, 9, 33]).ok_or_else(invalid)?;
        m.dig([6, 7, 22], [10, 9, 24]).ok_or_else(invalid)?;
        if !m.install_rack(fixed) {
            return Err(invalid());
        }
        checkpoint::save(dir, &m, 0)
    }

    pub fn rack(&self) -> Option<&voxel_core::destruction::mine::timber::Rack> {
        self.mine.rack()
    }

    pub fn downstream_ml(&self) -> i64 {
        self.mine.water_ml()[23 * 32..].iter().sum()
    }

    pub fn load(dir: &Path, full: bool, resume: bool, free: bool) -> io::Result<Self> {
        let mut world = Self::read(dir, full, resume, free, true)?;
        world.focus(if free { 25 } else { 32 })?;
        Ok(world)
    }

    pub(super) fn read(
        dir: &Path,
        full: bool,
        resume: bool,
        free: bool,
        newest_first: bool,
    ) -> io::Result<Self> {
        let saved = checkpoint::load_slots(dir, newest_first)?;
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
        if (mine.tick() < 27 && mine.drift().is_none()) || (!free && mine.tick() > 46) {
            return Err(invalid());
        }
        let world = Self {
            queued_tick: mine.tick(),
            flooding: free && mine.has_outflow(),
            mine,
            pending_cut: false,
            clock: 0,
            writer: None,
            slot,
            ahead: Lookahead::default(),
            camera_z: 32.,
            chunks: BTreeMap::new(),
            full,
            centre: 32,
            resident: 0,
            changed: 0,
            rebuilt: 0,
            evicted: 0,
        };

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

    pub fn focus(&mut self, centre: usize) -> io::Result<()> {
        let [drop, _, resident] = self.mine.focus(centre, self.full).ok_or_else(invalid)?;
        if centre != self.centre {
            self.ahead.direction = (centre as i32 - self.centre as i32).signum();
        }
        self.centre = centre;
        self.resident = resident as u16;
        self.evicted += drop.count_ones() as usize;
        self.chunks.retain(|id, _| drop & (1 << id) == 0);
        self.changed |= drop as u16;
        self.publish()
    }

    // One core job in flight, one future band staged. Poll even at a dead end
    // so a late answer from the previous direction cannot stall the worker.
    pub fn prepare(&mut self) -> io::Result<()> {
        let band = (self.centre / 16) as i32 + 2 * self.ahead.direction;
        let wanted = |id: usize| (id / 2) as i32 == band;
        self.ahead.ready.retain(|&id, _| wanted(id));
        if let Some(page) = self.mine.poll() {
            if wanted(page.id) && self.resident & (1 << page.id) == 0 {
                let cells = page.cells.channel_bytes(ChannelId::Color.index()).to_vec();
                let chunk = Chunk::from_mesh(page.id, cells, cube_arrays(page.mesh)?, page.ticket)?;
                self.ahead.ready.insert(page.id, chunk);
            }
        }
        if self.ahead.direction != 0 && (0..8).contains(&band) {
            let first = 2 * band as usize;
            if let Some(id) = (first..first + 2).find(|id| !self.ahead.ready.contains_key(id)) {
                if self.mine.prefetch(id, palette_mesher(&COLORS)) {
                    self.ahead.submitted += 1;
                }
            }
        }
        Ok(())
    }

    fn publish(&mut self) -> io::Result<()> {
        let dirty = self.mine.dirty();
        // Mesh and collision use the very same halo. Install both before the next draw.
        for id in 0..16 {
            if dirty & (1 << id) != 0 {
                // A neighbouring cut can revoke a ticket after poll. Claim only
                // a complete mesh/collider pair and never wait for the worker.
                if let Some(chunk) = self.ahead.ready.remove(&id) {
                    if self.mine.claim(id, chunk.ticket) {
                        self.chunks.insert(id, chunk);
                        self.ahead.accepted += 1;
                        continue;
                    }
                    self.ahead.rejected += 1;
                }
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
        self.commit(dir).map(|_| ())
    }

    pub fn roofs(&self) -> [RoofState; 2] {
        self.mine.roofs()
    }

    pub fn falling(&self) -> bool {
        self.roofs().iter().any(|r| r.falling())
    }

    pub fn surface(&self) -> &[f32] {
        self.mine.surface()
    }

    pub fn water_regions(&self) -> [i64; 4] {
        let mut volumes = [0; 4];
        for (i, &ml) in self.mine.water_ml().iter().enumerate() {
            let z = i / 32;
            let region = if z < 15 {
                0
            } else if i % 32 >= 16 {
                3
            } else if z < 48 {
                1
            } else {
                2
            };
            volumes[region] += ml;
        }
        volumes
    }

    fn active(&self) -> bool {
        self.flooding || self.falling() || self.drift().is_some_and(|d| !d.beams.is_empty())
    }

    pub fn physics_step(&mut self, dir: &Path) -> io::Result<()> {
        if self.active() || self.pending_cut {
            let save = self.falling() || self.pending_cut;
            let phase = self.rack().map(|r| (r.caught, r.released));
            self.mine.advance_free(self.tick()).ok_or_else(invalid)?;
            if self.pending_cut {
                self.flooding |= self.mine.has_outflow();
            }
            self.pending_cut = false;
            // Keep the edit and roof guarantees, checkpoint water-only motion
            // once per simulated second and drain the remainder on close.
            if save
                || phase != self.rack().map(|r| (r.caught, r.released))
                || self.tick() - self.queued_tick >= 30
            {
                self.commit(dir)?;
            }
        }
        Ok(())
    }

    pub fn update_physics(&mut self, delta: std::time::Duration, dir: &Path) -> io::Result<()> {
        // Keep the fractional remainder. Input during motion belongs to
        // the next fixed step and cannot advance time a second time.
        self.clock += delta.as_nanos() * 30;
        while self.active() && self.clock >= 1_000_000_000 {
            self.clock -= 1_000_000_000;
            self.physics_step(dir)?;
        }
        if !self.active() {
            self.clock = 0;
        }
        Ok(())
    }

    pub fn roof_loaded(&self, id: usize) -> bool {
        let page = ROOFS[id] / 8;
        self.resident & ((1 << page) | (1 << (page - 2))) != 0
    }

    fn roof_box(&self, id: usize) -> Quad {
        let z = ROOFS[id] as f32 * STEP;
        let y = self.roofs()[id].bottom_mm as f32 * 0.001;
        Quad {
            lo: vec3(1.2, y, z - 0.8),
            hi: vec3(5.2, y + 2., z + 0.8),
        }
    }

    pub fn target(&self, eye: Vec3, look: Vec3) -> Option<[usize; 3]> {
        let start = (eye - Vec3::Y) * STEP;
        let mut range = 16. * STEP;
        for id in 0..2 {
            if !self.roof_loaded(id) {
                continue;
            }
            let bounds = self.roof_box(id);
            let mut near = 0f32;
            let mut far = range;
            for k in 0..3 {
                if look[k] == 0. {
                    if !(bounds.lo[k]..=bounds.hi[k]).contains(&start[k]) {
                        far = -1.;
                        break;
                    }
                } else {
                    let a = (bounds.lo[k] - start[k]) / look[k];
                    let b = (bounds.hi[k] - start[k]) / look[k];
                    near = near.max(a.min(b));
                    far = far.min(a.max(b));
                }
            }
            if near <= far {
                range = near;
            }
        }
        self.mine
            .pick(eye.to_array(), look.to_array(), range / STEP)
    }

    pub fn strike(
        &mut self,
        at: [usize; 3],
        precision: bool,
        dir: &Path,
    ) -> io::Result<(usize, u128)> {
        let active = self.active();
        let Some(count) = self.mine.excavate(at, precision) else {
            return Ok((0, 0));
        };
        if count > 0 {
            if active {
                self.pending_cut = true;
                return Ok((count, 0));
            }
            self.mine.advance_free(self.tick()).ok_or_else(invalid)?;
            self.flooding = self.mine.has_outflow();
            return Ok((count, self.commit(dir)?));
        }
        Ok((0, 0))
    }

    pub fn walkable(&self, p: Vec3) -> bool {
        if p.x < 0. || p.z < 0. || p.x >= 32. || p.z >= 128. {
            return false;
        }
        if let Some(d) = self.drift() {
            let at = p * STEP;
            for b in &d.beams {
                let c = vec3(b.centre.x, b.centre.y, b.centre.z);
                let a = vec3(b.axis.x, b.axis.y, b.axis.z);
                let reach = (b.len_m() - STEP) * 0.5;
                let near = c + a * (at - c).dot(a).clamp(-reach, reach);
                if near.y < 2.1 && (at - near).with_y(0.).length() < 0.21 {
                    return false;
                }
            }
        }
        if let Some(rack) = self.rack() {
            let at = p * STEP;
            if (at.x - 3.2).abs() < 0.76
                && ((rack.released == 0 && (at.z - 8.8).abs() < 0.1)
                    || rack
                        .ties
                        .iter()
                        .any(|tie| (at.z - tie.z as f32 * 0.001).abs() < 0.14 && tie.y < 2065))
            {
                return false;
            }
        }
        if self.under_low_roof(p).is_some() {
            return false;
        }
        let (x, z) = (p.x as usize, p.z as usize);
        let id = (z / 16) * 2 + x / 16;
        let base = ((z % 16 + 1) * 18 + x % 16 + 1) * 18;
        self.chunks
            .get(&id)
            .is_some_and(|c| c.cells[base + 2..=base + 6].iter().all(|v| *v == 0))
    }

    pub fn under_low_roof(&self, p: Vec3) -> Option<usize> {
        (0..2).find(|&id| {
            let b = self.roof_box(id);
            b.lo.y <= 1.925
                && (b.lo.x..=b.hi.x).contains(&(p.x * STEP))
                && (b.lo.z..=b.hi.z).contains(&(p.z * STEP))
        })
    }

    pub fn enable_writer(&mut self, dir: &Path, interrupt: bool) -> io::Result<()> {
        self.writer = Some(crate::writer::Writer::start(
            dir,
            self.slot,
            self.tick(),
            interrupt,
        )?);
        Ok(())
    }

    pub fn flush(&mut self, dir: &Path) -> io::Result<()> {
        if self.pending_cut {
            self.physics_step(dir)?;
        }
        if self.tick() != self.queued_tick {
            self.commit(dir)?;
        }
        if let Some(writer) = &mut self.writer {
            writer.flush(&self.mine)?;
        }
        Ok(())
    }

    pub fn reload(&mut self, dir: &Path, free: bool) -> io::Result<()> {
        self.flush(dir)?;
        let mut next = Self::read(dir, self.full, true, free, false)?;
        next.focus(if free { 25 } else { 32 })?;
        if self.writer.is_some() {
            next.enable_writer(dir, false)?;
        }
        *self = next;
        Ok(())
    }

    /// Reload the authoritative save and retain only identical terrain,
    /// including the full one-cell halo. GPU uploads can lag publication.
    pub fn restore_at(&mut self, dir: &Path, free: bool, centre: usize) -> io::Result<()> {
        self.flush(dir)?;
        let mut next = Self::read(dir, self.full, true, free, true)?;
        if self.writer.is_some() {
            next.enable_writer(dir, false)?;
        }
        let [_, _, resident] = next.mine.focus(centre, self.full).ok_or_else(invalid)?;
        next.centre = centre;
        next.resident = resident as u16;
        next.changed = self.changed & next.resident;
        for id in 0..16 {
            if next.resident & (1 << id) == 0 {
                continue;
            }
            let cells = next.mine.page(id).ok_or_else(invalid)?;
            if self.chunks.get(&id).is_some_and(|c| c.cells == cells) {
                continue;
            }
            next.chunks.insert(id, Chunk::new(id, cells)?);
            next.changed |= 1 << id;
            next.rebuilt += 1;
        }
        // Move only after all fallible work so a failed load keeps the old world.
        for (id, mut chunk) in std::mem::take(&mut self.chunks) {
            if next.resident & (1 << id) != 0 {
                chunk.ticket = 0;
                next.chunks.entry(id).or_insert(chunk);
            }
        }
        *self = next;
        Ok(())
    }

    pub fn records(&self) -> io::Result<Vec<Vec<u8>>> {
        self.mine.snapshot().ok_or_else(invalid)
    }
    pub fn past_bearings(&self) -> i64 {
        self.mine.water_ml()[49 * 32..].iter().sum()
    }

    fn commit(&mut self, dir: &Path) -> io::Result<u128> {
        self.publish()?;
        let start = std::time::Instant::now();
        if let Some(writer) = &mut self.writer {
            writer.submit(&self.mine)?;
        } else {
            checkpoint::save(dir, &self.mine, 1 - self.slot)?;
            self.slot = 1 - self.slot;
        }
        self.queued_tick = self.tick();
        Ok(start.elapsed().as_nanos())
    }

    pub fn next_cut(&mut self, dir: &Path) -> io::Result<()> {
        let Some((_, t)) = EVENTS.iter().find(|(_, t)| *t > self.tick()) else {
            return Ok(());
        };
        self.focus(if matches!(t, 44 | 45) { 40 } else { 32 })?;
        self.advance(*t, dir)
    }

    pub fn replay(&mut self, i: u32, dir: &Path, record: bool, reversals: bool) -> io::Result<()> {
        self.camera_z = route(i, reversals);
        // Keep the inspection camera on the intact wall while the streaming
        // observer retreats. Cut Z=31 with page 4 still outside the window.
        if reversals && i == 20 {
            self.advance(29, dir)?;
        }
        let observer = if reversals && (1..20).contains(&i) {
            8 + i as usize / 4
        } else {
            self.camera_z.round() as usize
        };
        self.focus(observer)?;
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
        Some(self.sweep(centre, side, cart))
    }

    pub fn roof_passage(&self, id: usize, cart: bool) -> Option<bool> {
        let page = ROOFS[id] / 8;
        let both = (1 << page) | (1 << (page - 2));
        if self.resident & both != both {
            return None;
        }
        Some(self.sweep(vec3(3.2, 1.02, ROOFS[id] as f32 * STEP), false, cart))
    }

    fn sweep(&self, centre: Vec3, side: bool, cart: bool) -> bool {
        let travel = if side { Vec3::X * 2.4 } else { Vec3::Z * 2.2 };
        let extent = travel
            + match (cart, side) {
                (true, true) => vec3(0.97, 0.9, 0.725),
                (true, false) => vec3(0.725, 0.9, 0.97),
                _ => Vec3::Y * 0.56,
            };
        let radius = if cart { 0.005 } else { 0.345 };
        let intersects = |q: &Quad| {
            let gap = (q.lo - centre - extent)
                .max(centre - extent - q.hi)
                .max(Vec3::ZERO);
            gap.length_squared() <= radius * radius
        };
        !self.chunks.values().flat_map(|p| &p.faces).any(intersects)
            && !(0..2).any(|id| self.roof_loaded(id) && intersects(&self.roof_box(id)))
    }

    // Capture only. Cover every resident chunk during travel, including
    // the collision rectangles and the exact vertex input to the renderer.
    pub fn fingerprint(&self) -> u32 {
        let mut digest = crc32fast::Hasher::new();
        for (&id, chunk) in &self.chunks {
            digest.update(&[id as u8]);
            digest.update(&chunk.cells);
            for face in &chunk.faces {
                digest.update(bytemuck::cast_slice(&face.lo.to_array()));
                digest.update(bytemuck::cast_slice(&face.hi.to_array()));
            }
            digest.update(bytemuck::cast_slice(&crate::scene::chunk(id, chunk)));
        }
        digest.finalize()
    }

    pub fn audit_roof(&self, dir: &Path, i: u32) -> io::Result<()> {
        let records = self.mine.snapshot().ok_or_else(invalid)?;
        fs::write(dir.join(format!("{i}.world")), records.concat())?;
        // Save the contents and triangle order of each available post pair.
        for (id, z) in ROOFS.iter().enumerate() {
            let page = z / 8;
            if let (Some(a), Some(b)) = (self.chunks.get(&(page - 2)), self.chunks.get(&page)) {
                let mut sum = crc32fast::Hasher::new();
                for (index, chunk) in [(page - 2, a), (page, b)] {
                    sum.update(&chunk.cells);
                    sum.update(bytemuck::cast_slice(&crate::scene::chunk(index, chunk)));
                }
                fs::write(
                    dir.join(format!("{i}.{id}.crc")),
                    sum.finalize().to_le_bytes(),
                )?;
            }
        }
        Ok(())
    }

    pub fn audit(&self, dir: &Path, frame: u32) -> io::Result<()> {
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
    fn retained_mesh_needs_an_upload_after_a_cut_and_a_new_halo_on_fallback() {
        let dir = std::env::temp_dir().join(format!("riven-reload-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Gallery::seed_frame(&dir, false, true).unwrap();
        let mut world = Gallery::load(&dir, false, true, true).unwrap();
        let original = world.fingerprint();
        let initial = fs::read(dir.join("shift.0")).unwrap();
        world.changed = 0;
        // The edit at z=31 changes only the halo of the z=32 page.
        world.strike([4, 2, 31], true, &dir).unwrap();
        let seam = (1 << 2) | (1 << 4);
        assert_eq!(world.changed, seam);
        let edited = world.fingerprint();
        assert_ne!(original, edited);
        world.restore_at(&dir, true, 25).unwrap();
        assert_eq!((world.changed, world.rebuilt), (seam, 0));
        assert_eq!(world.fingerprint(), edited);
        world.changed = 0;
        // Leave the ordering page valid, but corrupt the newer header.
        let mut bad = fs::read(dir.join("shift.1")).unwrap();
        bad.pop();
        fs::write(dir.join("shift.1"), bad).unwrap();
        world.restore_at(&dir, true, 25).unwrap();
        let cold = Gallery::load(&dir, false, true, true).unwrap();
        assert_eq!((world.tick(), world.changed, world.rebuilt), (0, seam, 2));
        assert_eq!(world.fingerprint(), original);
        assert_eq!(world.surface(), cold.surface());
        assert_eq!(world.records().unwrap(), cold.records().unwrap());
        for (&id, c) in &world.chunks {
            assert_eq!(c.ticket, 0);
            assert_eq!(c.cells, cold.chunks[&id].cells);
        }
        world.strike([4, 2, 23], false, &dir).unwrap();
        assert_eq!(fs::read(dir.join("shift.0")).unwrap(), initial);
        assert_eq!(checkpoint::load(&dir).unwrap().unwrap().1, 1);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn extra_hits_during_a_fall_share_the_next_step_and_reload_keeps_velocity() {
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("riven-roof-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut world = Gallery::load(&dir, false, false, true).unwrap();
        world.enable_writer(&dir, false).unwrap();
        world.focus(56).unwrap();
        let eye = vec3(7., 2.5, 41.);
        let ray = vec3(6.25, 0., 13.).normalize();
        world.strike([4, 4, 48], false, &dir).unwrap();
        assert!(!world.falling());
        world.strike([11, 4, 48], false, &dir).unwrap();
        assert_eq!(world.roofs()[0].release, 29);
        assert!(world.target(eye, ray).is_some());
        for x in 3..=6 {
            assert_eq!(world.strike([x, 7, 32], true, &dir).unwrap().0, 1);
        }
        assert!(world.pending_cut);
        assert_eq!(world.tick(), 29);
        world
            .update_physics(Duration::from_millis(32), &dir)
            .unwrap();
        assert_eq!(world.tick(), 29);
        world
            .update_physics(Duration::from_millis(468), &dir)
            .unwrap();
        assert_eq!(world.tick(), 44);
        assert_eq!(world.roofs()[0].bottom_mm, 1974);
        assert!(world.walkable(vec3(8., 4.8, 48.)));
        let saved = world.mine.snapshot();
        world.reload(&dir, true).unwrap();
        assert_eq!(world.mine.snapshot(), saved);
        world.focus(56).unwrap();
        for cart in [true, false] {
            assert_eq!(world.roof_passage(0, cart), Some(true));
        }
        world
            .update_physics(Duration::from_nanos(33_333_334), &dir)
            .unwrap();
        assert_eq!(world.roofs()[0].bottom_mm, 1805);
        for cart in [true, false] {
            assert_eq!(world.roof_passage(0, cart), Some(false));
        }
        assert!(!world.walkable(vec3(8., 4.8, 48.)));
        world.focus(116).unwrap();
        assert!(!world.roof_loaded(0));
        assert_eq!(world.roof_passage(0, false), None);
        world.update_physics(Duration::from_secs(2), &dir).unwrap();
        assert_eq!(world.tick(), 54);
        assert_eq!(world.roofs()[0].bottom_mm, 0);
        world.focus(56).unwrap();
        assert_eq!(world.target(eye, ray), None);
        assert_eq!(world.roofs()[1].bottom_mm, 3200);
        world.flush(&dir).unwrap();
        drop(world);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn idle_water_is_checkpointed_and_survives_reload_between_autosaves() {
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("riven-lake-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut world = Gallery::load(&dir, false, false, true).unwrap();
        world.enable_writer(&dir, false).unwrap();
        world.update_physics(Duration::from_secs(2), &dir).unwrap();
        assert_eq!(world.tick(), 27);
        world.strike([7, 2, 16], false, &dir).unwrap();
        assert_eq!(world.tick(), 28);
        world.focus(112).unwrap();
        world
            .update_physics(Duration::from_millis(1500), &dir)
            .unwrap();
        assert_eq!(world.queued_tick, 58);
        assert_eq!(world.tick(), 73);
        let before = world.mine.snapshot().unwrap();
        let wet = world.surface().to_vec();
        world.reload(&dir, true).unwrap();
        assert_eq!(world.tick(), 73);
        assert_eq!(world.mine.snapshot().unwrap(), before);
        assert_eq!(world.surface(), wet);
        world.update_physics(Duration::from_secs(1), &dir).unwrap();
        assert_eq!(world.tick(), 103);
        assert_ne!(world.surface(), wet);
        assert_eq!(world.water_regions().iter().sum::<i64>(), 53_760_000);
        world.flush(&dir).unwrap();
        drop(world);
        fs::remove_dir_all(&dir).unwrap();
    }

    fn wait_for_band(gallery: &mut Gallery) {
        use std::time::{Duration, Instant};
        let deadline = Instant::now() + Duration::from_secs(5);
        while gallery.ahead.ready.len() != 2 {
            gallery.prepare().unwrap();
            assert!(Instant::now() < deadline, "mine worker timeout");
            std::thread::yield_now();
        }
    }

    #[test]
    fn staged_neighbors_are_claimed_individually_after_a_cut() {
        let path = std::env::temp_dir().join(format!("riven-ahead-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let mut gallery = Gallery::open(&path, false, false).unwrap();
        let mut sync = Gallery::open(&path, false, true).unwrap();
        gallery.focus(8).unwrap();
        gallery.travel(4).unwrap();
        wait_for_band(&mut gallery);
        assert!(gallery.ahead.ready.contains_key(&4));
        assert_eq!(gallery.passage(false, false), None);
        gallery.advance(29, &path).unwrap();
        gallery.focus(32).unwrap();
        assert_eq!((gallery.ahead.accepted, gallery.ahead.rejected), (1, 1));
        assert_eq!(gallery.chunks[&4].ticket, 0);
        assert_ne!(gallery.chunks[&5].ticket, 0);
        sync.advance(29, &path).unwrap();
        for tick in [29, 30, 42, 43, 44, 45] {
            for world in [&mut gallery, &mut sync] {
                world.changed = 0;
                if world.tick() < tick {
                    world.advance(tick, &path).unwrap();
                }
            }
            assert_eq!(gallery.fingerprint(), sync.fingerprint());
            if tick == 43 {
                assert_eq!(gallery.changed, 0);
            }
        }
        // A reversal must retire the old pair. Its replacement crosses a
        // reload here to check that tickets never migrate into a new mine.
        gallery.prepare().unwrap();
        gallery.travel(4).unwrap();
        wait_for_band(&mut gallery);
        assert!(gallery.ahead.ready.contains_key(&8));
        gallery.travel(-4).unwrap();
        gallery.prepare().unwrap();
        wait_for_band(&mut gallery);
        assert!(gallery.ahead.ready.contains_key(&0));
        let mut restored = Gallery::open(&path, false, true).unwrap();
        assert!(restored.ahead.ready.is_empty());
        restored.ahead.ready = std::mem::take(&mut gallery.ahead.ready);
        restored.focus(16).unwrap();
        assert_eq!(restored.ahead.rejected, 2);
        sync.focus(16).unwrap();
        assert_eq!(restored.fingerprint(), sync.fingerprint());
        fs::remove_dir_all(path).unwrap();
    }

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
