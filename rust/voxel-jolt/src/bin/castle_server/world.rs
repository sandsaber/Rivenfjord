//! Two complete local generations. Each published compact slot has its own
//! immutable terrain and art. Only the two published slot names are loadable.
//! The client art describes source geometry. Jolt owns live group membership.
use super::cellar::{Flood, Panel};
use super::drift::{Cargo, Room};
use super::{inventory, live, Server};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use voxel_core::destruction::rigid::State;
use voxel_core::streams::region::checksum::crc32c;
use voxel_jolt::{Checkpoint, Damage, Result, StaticCheckpoint};

const SLOTS: [&str; 2] = ["a.rvj", "b.rvj"];
const BASELINES: [&str; 2] = ["a.static.rvj", "b.static.rvj"];

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    town: Option<voxel_jolt::town::TownSave>,
    format: u32,
    world: u64,
    tick: u64,
    revision: u32,
    initial_hosts: usize,
    visual_crc: u32,
    terrain_crc: u32,
    // Legacy slots embed the exact art bytes. Compact slots keep them
    // in the immutable baseline and leave this field empty.
    visual: String,
    owners: Vec<live::Owner>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    flood: Option<Flood>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commands: Option<Vec<live::Accepted>>,
}

pub(super) struct World {
    pub town: Option<voxel_jolt::town::Town>,
    directory: PathBuf,
    next: usize,
    data: Metadata,
    panel: Option<Panel>,
    room: Option<Room>,
    baseline_ready: [bool; 2],
    rejected: [bool; 2],
    terrain_epoch: u64,
    writer: Option<Writer>,
}

struct Save {
    path: PathBuf,
    slot: usize,
    checkpoint: Checkpoint,
    data: Metadata,
    states: Vec<State>,
    damage: Vec<Damage>,
    terrain_count: usize,
}

impl Save {
    fn write(self) -> Result<()> {
        let started = Instant::now();
        // Compute the audit from the captured tick, while the owner steps
        // subsequent frames. Log a commit only after the directory sync.
        self.checkpoint
            .publish(&self.path, serde_json::to_value(&self.data)?)?;
        println!(
            "COMMIT tick={} slot={} write_ms={:.2}",
            self.data.tick,
            self.slot,
            started.elapsed().as_secs_f64() * 1000.
        );
        audit(&self.data, self.terrain_count, &self.states, &self.damage)
    }
}

struct Writer {
    send: Option<SyncSender<Save>>,
    complete: Receiver<std::result::Result<(), String>>,
    thread: Option<JoinHandle<()>>,
    pending: bool,
}

impl Writer {
    fn start() -> Result<Self> {
        let (send, receive) = mpsc::sync_channel::<Save>(1);
        let (done, complete) = mpsc::sync_channel(1);
        let thread = thread::Builder::new()
            .name("castle-save".into())
            .spawn(move || {
                while let Ok(save) = receive.recv() {
                    let result = save.write().map_err(|error| error.to_string());
                    let failed = result.is_err();
                    if done.send(result).is_err() || failed {
                        break;
                    }
                }
            })?;
        Ok(Self {
            send: Some(send),
            complete,
            thread: Some(thread),
            pending: false,
        })
    }

    fn poll(&mut self) -> Result<()> {
        if self.pending {
            match self.complete.try_recv() {
                Ok(result) => {
                    self.pending = false;
                    result?;
                }
                Err(TryRecvError::Empty) => (),
                Err(TryRecvError::Disconnected) => return Err("castle writer stopped".into()),
            }
        }
        Ok(())
    }

    fn wait(&mut self) -> Result<()> {
        if self.pending {
            self.pending = false;
            self.complete.recv()??;
        }
        Ok(())
    }

    fn submit(&mut self, save: Save) -> Result<()> {
        if self.pending {
            return Err("castle writer already has a pending checkpoint".into());
        }
        self.send
            .as_ref()
            .ok_or("castle writer closed")?
            .send(save)
            .map_err(|_| "castle writer stopped")?;
        self.pending = true;
        Ok(())
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        self.send.take();
        if let Some(thread) = self.thread.take() {
            // At most one outstanding save, so its completion always fits.
            let _ = thread.join();
        }
    }
}

fn audit(data: &Metadata, terrain_count: usize, states: &[State], damage: &[Damage]) -> Result<()> {
    let state = crc32c(&serde_json::to_vec(states)?);
    let damage_crc = crc32c(&serde_json::to_vec(damage)?);
    let layout = crc32c(&serde_json::to_vec(&data.owners)?);
    println!("WORLD pid={} world={} tick={} revision={} bodies={} terrain={} terrain_crc={:08x} visual_crc={:08x} layout={layout:08x} state={state:08x} damage={damage_crc:08x} strikes={}",
        std::process::id(), data.world, data.tick, data.revision, data.owners.len(),
        terrain_count, data.terrain_crc, data.visual_crc, damage.iter().map(|d| d.strikes).sum::<u64>());
    Ok(())
}

type Loaded = (
    Server,
    Metadata,
    Option<Room>,
    Option<voxel_jolt::town::Town>,
);

impl Metadata {
    fn valid_layout(&self) -> bool {
        self.world != 0
            && self.initial_hosts.checked_add(self.revision as usize) == Some(self.owners.len())
    }

    fn same_history(&self, other: &Self) -> bool {
        let (early, late) = if self.tick <= other.tick {
            (self, other)
        } else {
            (other, self)
        };
        match (&early.commands, &late.commands) {
            (None, None) => true,
            (Some(prefix), Some(all)) => {
                let count = all.partition_point(|entry| entry.tick < early.tick);
                prefix == &all[..count]
            }
            _ => false,
        }
    }
}

struct Slot {
    index: usize,
    target: Checkpoint,
    data: Metadata,
    initial: Option<Checkpoint>,
    read_time: Duration,
}

impl Slot {
    fn read(directory: &Path, index: usize) -> Result<Self> {
        let start = Instant::now();
        let (target, data, initial) = World::read_checkpoint(directory, index)?;
        Ok(Self {
            index,
            target,
            data,
            initial,
            read_time: start.elapsed(),
        })
    }

    // Only the first replay reconstructs the solver. Both slots must describe
    // that exact starting point, including the initial bodies and terrain.
    fn follows(&self, older: &Self) -> Result<bool> {
        let (Some(a), Some(b)) = (&older.initial, &self.initial) else {
            return Ok(false);
        };
        Ok(older.data.tick < self.data.tick
            && older.data.world == self.data.world
            && older.data.format == self.data.format
            && older.data.visual_crc == self.data.visual_crc
            && older.data.terrain_crc == self.data.terrain_crc
            && older.data.same_history(&self.data)
            && serde_json::to_vec(a)? == serde_json::to_vec(b)?)
    }

    fn restore(mut self, directory: &Path) -> Result<(Server, World)> {
        let Some(initial) = self.initial.take() else {
            return self.direct(directory);
        };
        let start = Instant::now();
        let mut seed: Metadata = serde_json::from_value(initial.district().clone())?;
        if seed.commands.as_deref().is_none_or(|v| !v.is_empty())
            || !seed.visual.is_empty()
            || seed.visual_crc != self.data.visual_crc
            || seed.world != self.data.world
            || seed.tick != 0
        {
            return Err("invalid castle replay base".into());
        }
        seed.visual = std::mem::take(&mut self.data.visual);
        let (server, seed, room, town) = World::decode(initial, seed)?;
        let mut world = World::loaded(directory, seed, room, town, server.terrain_epoch())?;
        self.data.visual = std::mem::take(&mut world.data.visual);
        self.advance(server, world, start.elapsed())
    }

    // Pre-F2 worlds lack the inputs needed to recover contacts. The cold
    // diagnostic also uses this path, but never serves its result.
    fn direct(self, directory: &Path) -> Result<(Server, World)> {
        let (server, data, room, town) = World::decode(self.target, self.data)?;
        let world = World::loaded(directory, data, room, town, server.terrain_epoch())?;
        Ok((server, world))
    }

    fn advance(self, server: Server, mut world: World, setup: Duration) -> Result<(Server, World)> {
        let prefix = world
            .data
            .commands
            .as_deref()
            .ok_or("missing replay history")?;
        let commands = self
            .data
            .commands
            .as_deref()
            .ok_or("missing castle journal")?;
        let suffix = commands
            .strip_prefix(prefix)
            .ok_or("conflicting castle journal")?;
        let from = server.tick();
        world.data.visual.clear();
        let (server, mut world) =
            live::replay(server, world, &self.target, self.data.tick, suffix)?;
        world.data.visual = self.data.visual;
        world.data.tick = self.data.tick;
        world.data.owners = self.data.owners;
        world.data.revision = self.data.revision;
        println!(
            "VERIFIED slot={} tick={} commands={} read_us={} setup_us={} from={from}",
            self.index,
            server.tick(),
            commands.len(),
            self.read_time.as_micros(),
            setup.as_micros()
        );
        Ok((server, world))
    }
}

impl World {
    pub fn create(directory: &Path, server: &Server, visual: String) -> Result<Self> {
        let owners = live::ownership(server)?;
        let data = Metadata {
            format: 1,
            town: None,
            world: u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros())?,
            tick: 0,
            revision: 0,
            initial_hosts: owners.len(),
            visual_crc: crc32c(visual.as_bytes()),
            terrain_crc: server.terrain_crc()?,
            visual,
            owners,
            flood: None,
            commands: None,
        };
        // Creation must never take over a previous session.
        std::fs::create_dir(directory)?;
        Ok(Self {
            directory: directory.to_owned(),
            next: 0,
            town: None,
            panel: None,
            room: None,
            data,
            baseline_ready: [false; 2],
            rejected: [false; 2],
            terrain_epoch: server.terrain_epoch(),
            writer: None,
        })
    }

    pub fn enable_replay(&mut self) {
        self.data.commands = Some(Vec::new());
    }

    pub fn record(&mut self, input: live::Accepted) {
        if let Some(commands) = &mut self.data.commands {
            commands.push(input);
        }
    }

    pub fn enable_cellar(&mut self, play: bool, multi: bool, drift: bool) -> Result<()> {
        let panel = Panel::new(multi)?;
        let mut flood = Flood::new(&panel, play);
        if drift {
            flood.cargo = Some(Cargo::initial());
        }
        self.room = flood.validate(0, &self.data.owners, &panel)?;
        self.panel = Some(panel);
        self.data.flood = Some(flood);
        Ok(())
    }

    pub fn chain(&self) -> bool {
        self.town.as_ref().is_some_and(|t| t.chains_enabled())
    }

    pub fn interactive(&self) -> bool {
        self.data.flood.as_ref().is_some_and(|f| f.play)
    }

    pub fn has_cellar(&self) -> bool {
        self.data.flood.is_some()
    }

    pub fn drift(&self) -> bool {
        self.room.is_some()
    }

    pub fn strikes(&self) -> Option<[u64; 2]> {
        self.data.flood.as_ref()?.strikes
    }

    pub fn advance(&mut self, tick: u64, owners: &[live::Owner], hits: [bool; 2]) -> Result<()> {
        if let (Some(flood), Some(panel)) = (&mut self.data.flood, &self.panel) {
            if let Some(times) = &mut flood.strikes {
                for (time, hit) in times.iter_mut().zip(hits) {
                    if hit {
                        *time = tick;
                    }
                }
            }
            flood.step(tick, live::east_open(owners)?, panel, self.room.as_mut())?;
        }
        Ok(())
    }

    pub fn cellar(&self, tick: u64) -> Option<Vec<u8>> {
        Some(self.data.flood.as_ref()?.wire(tick, self.panel.as_ref()?))
    }

    pub fn id(&self) -> u64 {
        self.data.world
    }
    pub fn revision(&self) -> u32 {
        self.data.revision
    }
    pub fn visual_crc(&self) -> u32 {
        self.data.visual_crc
    }
    pub fn owners(&self) -> Vec<live::Owner> {
        self.data.owners.clone()
    }

    pub fn prepare(&mut self, server: &Server) -> Result<()> {
        if self.writer.is_some() || server.terrain_epoch() != self.terrain_epoch {
            return Err("castle baseline no longer matches the world".into());
        }
        self.data.format = if self.town.as_ref().and_then(|t| t.room_mode()).is_some() {
            12
        } else if self.town.as_ref().and_then(|t| t.repeat_mode()).is_some() {
            11
        } else if self
            .town
            .as_ref()
            .is_some_and(|t| t.support_schedule().is_some())
        {
            10
        } else if self.town.as_ref().is_some_and(|t| t.has_sections()) {
            9
        } else if self.chain() {
            7
        } else if self.town.is_some() {
            6
        } else if self.drift() {
            5
        } else if self.strikes().is_some() {
            4
        } else if self.has_cellar() {
            3
        } else {
            2
        };
        if self.baseline_ready.iter().any(|ready| !ready) {
            let visual = std::mem::take(&mut self.data.visual);
            let baseline = if self.data.commands.is_none() {
                StaticCheckpoint::capture(server, visual)
            } else if let Some(valid) = self.baseline_ready.iter().position(|&ok| ok) {
                // A repaired slot needs the same tick-zero seed, never a
                // snapshot of the moving bodies at the fallback tick.
                StaticCheckpoint::read(&self.directory.join(BASELINES[valid]))?
            } else {
                let payload = self.payload(0, 0, &self.data.owners)?;
                StaticCheckpoint::capture_initial(server, visual, payload)?
            };
            for (i, ready) in self.baseline_ready.iter_mut().enumerate() {
                if !*ready {
                    // A valid dynamic file paired with bad terrain must not
                    // reappear as a newer generation when we repair that
                    // terrain and crash before committing the next tick.
                    let slot = self.directory.join(SLOTS[i]);
                    if self.rejected[i] && slot.is_file() {
                        let backup = tempfile::Builder::new()
                            .prefix("rejected-")
                            .tempdir_in(&self.directory)?
                            .keep();
                        std::fs::rename(slot, backup.join(SLOTS[i]))?;
                        #[cfg(unix)]
                        std::fs::File::open(&self.directory)?.sync_all()?;
                    }
                    baseline.write(&self.directory.join(BASELINES[i]))?;
                    *ready = true;
                }
            }
        } else {
            self.data.visual.clear();
        }
        self.writer = Some(Writer::start()?);
        Ok(())
    }

    fn snapshot(&self, tick: u64, revision: u32, owners: &[live::Owner]) -> Metadata {
        Metadata {
            town: self.town.as_ref().map(|t| t.snapshot()),
            tick,
            revision,
            owners: owners.to_vec(),
            ..self.data.clone()
        }
    }

    pub fn payload(&self, tick: u64, revision: u32, owners: &[live::Owner]) -> Result<Value> {
        Ok(serde_json::to_value(self.snapshot(tick, revision, owners))?)
    }

    pub fn poll(&mut self) -> Result<()> {
        self.writer
            .as_mut()
            .ok_or("castle writer not started")?
            .poll()
    }

    /// Periodic snapshots may lag one write. Ownership changes and the end
    /// tick are barriers: the new state cannot be published before commit.
    pub fn save(
        &mut self,
        server: &Server,
        revision: u32,
        owners: &[live::Owner],
        required: bool,
    ) -> Result<Duration> {
        let started = Instant::now();
        if server.terrain_epoch() != self.terrain_epoch {
            return Err("castle terrain changed after static snapshot".into());
        }
        let data = self.snapshot(server.tick(), revision, owners);
        let writer = self.writer.as_mut().ok_or("castle writer not started")?;
        writer.poll()?;
        let mut wait_time = Duration::ZERO;
        if writer.pending {
            if !required {
                println!("SAVE_SKIP tick={} reason=writer_busy", server.tick());
                return Ok(Duration::ZERO);
            }
            let wait = Instant::now();
            writer.wait()?;
            wait_time += wait.elapsed();
        }
        writer.submit(Save {
            path: self.directory.join(SLOTS[self.next]),
            slot: self.next,
            checkpoint: server.capture_dynamic()?,
            data,
            states: server.states()?,
            damage: server.damage().cloned().collect(),
            terrain_count: server.terrain_count(),
        })?;
        self.next ^= 1;
        if required {
            let wait = Instant::now();
            writer.wait()?;
            wait_time += wait.elapsed();
        }
        println!(
            "SAVE tick={} main_ms={:.2} wait_ms={:.2} required={}",
            server.tick(),
            started.elapsed().as_secs_f64() * 1000.,
            wait_time.as_secs_f64() * 1000.,
            u8::from(required)
        );
        Ok(wait_time)
    }

    pub fn finish(&mut self) -> Result<()> {
        if let Some(mut writer) = self.writer.take() {
            writer.wait()?;
        }
        Ok(())
    }

    // Resolve the slot before choosing a solver. A replay must retain its
    // own contact history instead of constructing a cold world from the target.
    fn read_checkpoint(
        directory: &Path,
        slot: usize,
    ) -> Result<(Checkpoint, Metadata, Option<Checkpoint>)> {
        let checkpoint = Checkpoint::read(&directory.join(SLOTS[slot]))?;
        let mut data: Metadata = serde_json::from_value(checkpoint.district().clone())?;
        // Every split adds one owner. Reject an impossible revision before
        // loading terrain or consuming the other slot's verified solver.
        if !data.valid_layout() {
            return Err("inconsistent castle ownership revision".into());
        }
        let mut initial = None;
        let full = match data.format {
            1 => checkpoint,
            2..=12 if data.visual.is_empty() => {
                let mut baseline = StaticCheckpoint::read(&directory.join(BASELINES[slot]))?;
                initial = baseline.take_initial()?;
                let (full, art) = checkpoint.with_static(baseline)?;
                data.visual = art;
                full
            }
            _ => return Err("unknown castle generation format".into()),
        };
        if data.visual_crc != crc32c(data.visual.as_bytes()) {
            return Err("mismatched castle artwork".into());
        }
        if initial.is_some() != data.commands.is_some() {
            return Err("castle journal and replay origin must travel together".into());
        }
        Ok((full, data, initial))
    }

    fn decode(checkpoint: Checkpoint, mut data: Metadata) -> Result<Loaded> {
        let (mut server, _) = checkpoint.restore(4)?;
        if (data.format >= 3) != data.flood.is_some()
            || (data.format >= 6) != data.town.is_some()
            || (data.format >= 5) != data.flood.as_ref().is_some_and(|f| f.cargo.is_some())
            || (data.format >= 4) != data.flood.as_ref().is_some_and(|f| f.strikes.is_some())
            || !data.valid_layout()
            || data.tick != server.tick()
            || data.terrain_crc != server.terrain_crc()?
            || !live::matches_ownership(&server, &data.owners)?
        {
            return Err("mismatched castle generation".into());
        }
        let district: Value = serde_json::from_str(&data.visual)?;
        inventory(&server, &district)?;
        let room = if let Some(flood) = &data.flood {
            super::cellar::check_sources(&district)?;
            flood.validate(data.tick, &data.owners, &Panel::new(data.format >= 4)?)?
        } else {
            None
        };
        let town = data
            .town
            .take()
            .map(|mut s| {
                if data.format == 8 {
                    s.migrate_timed_sections(data.tick);
                }
                voxel_jolt::town::Town::restore(&mut server, s)
            })
            .transpose()?;
        if town
            .as_ref()
            .and_then(|t| t.support_schedule())
            .is_some_and(|(lot, tick, _)| (lot, tick) != super::SUPPORT_CUT)
        {
            return Err("unsupported deck schedule".into());
        }
        if (data.format == 12) != town.as_ref().and_then(|t| t.room_mode()).is_some()
            || (data.format == 11) != town.as_ref().and_then(|t| t.repeat_mode()).is_some()
            || (data.format == 10)
                != town
                    .as_ref()
                    .is_some_and(|t| t.support_schedule().is_some())
            || (data.format >= 8) != town.as_ref().is_some_and(|t| t.has_sections())
            || (data.format >= 7) != town.as_ref().is_some_and(|t| t.chains_enabled())
        {
            return Err("mismatched town mode".into());
        }
        Ok((server, data, room, town))
    }

    fn loaded(
        directory: &Path,
        data: Metadata,
        room: Option<Room>,
        town: Option<voxel_jolt::town::Town>,
        terrain_epoch: u64,
    ) -> Result<Self> {
        Ok(Self {
            directory: directory.to_owned(),
            next: 0,
            town,
            room,
            panel: data
                .flood
                .as_ref()
                .map(|_| Panel::new(data.format >= 4))
                .transpose()?,
            data,
            baseline_ready: [false; 2],
            rejected: [false; 2],
            terrain_epoch,
            writer: None,
        })
    }

    /// Compare a cold intermediate checkpoint with a single warm replay
    /// through both slots. Neither trial can serve clients or repair files.
    pub fn probe_replay(directory: &Path, shared: bool) -> Result<()> {
        let start = Instant::now();
        let mut a = Slot::read(directory, 0)?;
        let mut b = Slot::read(directory, 1)?;
        if a.data.tick > b.data.tick {
            std::mem::swap(&mut a, &mut b);
        }
        if !b.follows(&a)? {
            return Err("expected two related replay slots".into());
        }
        let from = a.data.tick;
        let tick = b.data.tick;
        let read = start.elapsed();
        let (server, world) = if shared {
            a.restore(directory)?
        } else {
            a.direct(directory)?
        };
        let resume = start.elapsed() - read;
        let result = b.advance(server, world, Duration::ZERO);
        println!(
            "PROBE from={from} tick={} read_us={} resume_us={} total_us={} matched={}",
            tick,
            read.as_micros(),
            resume.as_micros(),
            start.elapsed().as_micros(),
            result.is_ok()
        );
        result.map(|_| ())
    }

    fn compatible_legacy_slot(&self, other: &Self) -> bool {
        let flood = |world: &Self| {
            world
                .data
                .flood
                .as_ref()
                .map(|f| (f.play, f.strikes.is_some(), f.cargo.is_some()))
        };
        let town = |world: &Self| {
            world.town.as_ref().map(|t| {
                (
                    t.room_mode(),
                    t.repeat_mode(),
                    t.support_schedule(),
                    t.has_sections(),
                    t.chains_enabled(),
                )
            })
        };
        self.data.commands.is_none()
            && other.data.commands.is_none()
            && self.data.tick != other.data.tick
            && self.data.world == other.data.world
            && self.data.initial_hosts == other.data.initial_hosts
            && self.data.terrain_crc == other.data.terrain_crc
            && self.data.visual_crc == other.data.visual_crc
            && flood(self) == flood(other)
            && town(self) == town(other)
    }

    pub fn recover(directory: &Path) -> Result<(Server, Self)> {
        let start = Instant::now();
        let mut slots = Vec::with_capacity(2);
        let mut baseline_ready = [false; 2];
        let mut rejected = [false; 2];
        for (i, name) in SLOTS.iter().enumerate() {
            if directory.join(name).try_exists()? {
                match Slot::read(directory, i) {
                    Ok(slot) => slots.push(slot),
                    Err(e) => {
                        rejected[i] = true;
                        eprintln!("INVALID slot={i} reason={e}");
                    }
                }
            }
        }
        slots.sort_by_key(|s| s.data.tick);
        let shared = match slots.as_mut_slice() {
            [older, newer] => {
                let check = Instant::now();
                let compatible = newer.follows(older)?;
                newer.read_time += check.elapsed();
                compatible
            }
            _ => false,
        };
        let mut selected: Option<(Server, Self, usize)> = None;
        for slot in slots {
            let i = slot.index;
            let previous = if shared { selected.take() } else { None };
            let (attempt, fallback) = match previous {
                Some((server, world, index)) => {
                    (slot.advance(server, world, Duration::ZERO), Some(index))
                }
                None => (slot.restore(directory), None),
            };
            let (server, world) = match attempt {
                Ok(pair) => pair,
                Err(e) => {
                    rejected[i] = true;
                    eprintln!("INVALID slot={i} reason={e}");
                    if let Some(old) = fallback {
                        // The failed suffix consumed the warm solver. Rebuild
                        // the earlier verified tick before any client can join.
                        let (server, world) = Slot::read(directory, old)?.restore(directory)?;
                        selected = Some((server, world, old));
                    }
                    continue;
                }
            };
            baseline_ready[i] = world.data.format >= 2;
            if let Some((_, prior, _)) = &selected {
                // Incompatible slots are tried independently. Two good but
                // unrelated histories are a conflict, not a fallback.
                if !prior.compatible_legacy_slot(&world) {
                    return Err("conflicting castle checkpoints".into());
                }
            }
            selected = Some((server, world, i));
        }
        let (server, mut world, i) = selected.ok_or("no valid castle generation")?;
        world.next = i ^ 1;
        world.baseline_ready = baseline_ready;
        world.rejected = rejected;
        println!(
            "RESTORE tick={} slot={i} load_ms={:.2}",
            server.tick(),
            start.elapsed().as_secs_f64() * 1000.
        );
        audit(
            &world.data,
            server.terrain_count(),
            &server.states()?,
            &server.damage().cloned().collect::<Vec<_>>(),
        )?;
        Ok((server, world))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use voxel_core::destruction::rigid::{Body, Key};

    fn fixture() -> Result<(Server, String)> {
        let mut server = Server::new(4, 1)?;
        server.replace(
            &[],
            vec![Body::cuboid(
                Key {
                    id: 1,
                    generation: 1,
                },
                0,
                [0., 3., 0.],
                [1.; 3],
                100.,
            )],
        )?;
        server.replace_terrain(
            7,
            1,
            [0.; 3],
            vec![[0., 0., 0.], [0., 0., 2.], [2., 0., 0.]],
        )?;
        let visual = json!({
            "sources":{"1":"piece"},
            "save":{"bodies":[{"source_id":"piece","delta":""}],"objects":{"piece":{"delta":""}}}
        });
        Ok((server, visual.to_string()))
    }

    #[test]
    fn compact_castle_matches_the_replayed_world_before_publication() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("world");
        let (mut server, visual) = fixture()?;
        let mut world = World::create(&path, &server, visual.clone())?;
        world.prepare(&server)?;
        // Keep the original inputs, not a copy of the saved target metadata.
        let mut inputs = world.data.clone();
        let owners = world.owners();
        let key = Key {
            id: 1,
            generation: 1,
        };
        assert!(server.push_host(key)?);
        for _ in 0..12 {
            server.step()?;
        }
        world.save(&server, 0, &owners, true)?;
        world.finish()?;
        let mut replay = |target: &Checkpoint, push: bool| {
            let (base, _) = fixture()?;
            // Ownership stores the pose at the start of this layout revision.
            // Live poses are checked separately in the physics checkpoint.
            inputs.owners = live::ownership(&base)?;
            target.replay_verified(
                base,
                12,
                12,
                |s| s,
                |s, tick| {
                    if push && tick == 0 {
                        assert!(s.push_host(key)?);
                    }
                    s.step()
                },
                |s| {
                    inputs.tick = s.tick();
                    Ok(serde_json::to_value(&inputs)?)
                },
            )
        };
        let (target, data, _) = World::read_checkpoint(&path, 0)?;
        assert_eq!(data.visual, visual);
        assert!(replay(&target, false).is_err());
        let mut warm = replay(&target, true)?;
        for _ in 0..30 {
            server.step()?;
            warm.step()?;
            assert_eq!(
                serde_json::to_vec(&server.states()?)?,
                serde_json::to_vec(&warm.states()?)?
            );
        }
        // A valid but unrelated baseline must fail even if all poses agree.
        let (mut other, _) = fixture()?;
        assert!(other.remove_terrain(7));
        StaticCheckpoint::capture(&other, visual).write(&path.join(BASELINES[0]))?;
        let (wrong, _, _) = World::read_checkpoint(&path, 0)?;
        assert!(replay(&wrong, true).is_err());
        assert!(World::recover(&path).is_err());
        StaticCheckpoint::capture(&server, "other".into()).write(&path.join(BASELINES[0]))?;
        assert!(World::read_checkpoint(&path, 0).is_err());
        Ok(())
    }

    #[test]
    fn compact_replay_rejects_a_missing_future_wall_request() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("room.rvj");
        let (server, visual) = fixture()?;
        let baseline = StaticCheckpoint::capture(&server, visual);
        let mut room = voxel_jolt::town::Town::rooms(true)?;
        assert!(room.request_wall(117, 0, 60));
        server
            .capture_dynamic()?
            .publish(&path, serde_json::to_value(room.snapshot())?)?;
        let (target, _) = Checkpoint::read(&path)?.with_static(baseline)?;
        let verify = |queue: bool| {
            let (base, _) = fixture()?;
            let mut independent = voxel_jolt::town::Town::rooms(true)?;
            if queue {
                assert!(independent.request_wall(117, 0, 60));
            }
            target.replay_verified(
                base,
                0,
                0,
                |s| s,
                |_, _| unreachable!(),
                |_| Ok(serde_json::to_value(independent.snapshot())?),
            )
        };
        assert!(verify(false).is_err());
        verify(true)?;
        Ok(())
    }

    #[test]
    fn compact_slots_migrate_and_fall_back_independently() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let directory = dir.path().join("world");
        let (mut server, visual) = fixture()?;
        let mut legacy = World::create(&directory, &server, visual)?;
        server.step()?;
        legacy.data.tick = server.tick();
        server.save(
            &directory.join(SLOTS[0]),
            &serde_json::to_value(&legacy.data)?,
        )?;

        let (mut server, mut world) = World::recover(&directory)?;
        assert_eq!(server.tick(), 1);
        assert_eq!(world.baseline_ready, [false; 2]);
        world.prepare(&server)?;
        let owners = world.owners();
        server.step()?;
        world.save(&server, 0, &owners, false)?;
        server.step()?;
        world.save(&server, 0, &owners, true)?;
        world.finish()?;
        assert!(Server::load(&directory.join(SLOTS[0]), 1).is_err());
        let (current, _) = World::recover(&directory)?;
        assert_eq!(current.tick(), 3);
        assert_eq!(current.terrain_crc()?, server.terrain_crc()?);
        assert_eq!(
            serde_json::to_vec(&current.states()?)?,
            serde_json::to_vec(&server.states()?)?
        );

        // Only the matching checkpoint becomes invalid when the cached
        // geometry of one slot is corrupted.
        std::fs::write(directory.join(BASELINES[0]), b"damaged")?;
        let (mut fallback, mut world) = World::recover(&directory)?;
        assert_eq!(fallback.tick(), 2);
        assert_eq!(world.baseline_ready, [false, true]);
        world.prepare(&fallback)?;
        // Another process opening the directory at this exact boundary
        // must see the selected fallback, even after the static repair.
        assert_eq!(World::recover(&directory)?.0.tick(), 2);
        fallback.step()?;
        world.save(&fallback, 0, &owners, true)?;
        world.finish()?;
        assert_eq!(World::recover(&directory)?.0.tick(), 3);
        Ok(())
    }

    #[test]
    fn replay_probe_checks_both_slot_orders_without_repairing_corruption() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("probe");
        let (mut server, visual) = fixture()?;
        let mut world = World::create(&path, &server, visual)?;
        world.enable_replay();
        world.prepare(&server)?;
        let owners = world.owners();
        for tick in 1..=3 {
            server.step()?;
            world.save(&server, 0, &owners, true)?;
            if tick >= 2 {
                World::probe_replay(&path, true)?;
                World::probe_replay(&path, false)?;
            }
        }
        world.finish()?;
        let slot = path.join(SLOTS[0]);
        let target = Checkpoint::read(&slot)?;
        assert!(server.push_host(Key {
            id: 1,
            generation: 1
        })?);
        server
            .capture_dynamic()?
            .publish(&slot, target.district().clone())?;
        let before = std::fs::read(&slot)?;
        for shared in [true, false] {
            assert!(World::probe_replay(&path, shared).is_err());
            assert_eq!(std::fs::read(&slot)?, before);
        }
        assert_eq!(World::recover(&path)?.0.tick(), 2);
        Ok(())
    }

    #[test]
    fn bad_physics_in_either_generation_recovers_only_the_other_tick() -> Result<()> {
        for (damaged, file) in SLOTS.iter().enumerate() {
            let dir = tempfile::tempdir()?;
            let path = dir.path().join("castle");
            let (mut server, visual) = fixture()?;
            let mut store = World::create(&path, &server, visual)?;
            store.enable_replay();
            store.prepare(&server)?;
            let owners = store.owners();
            let mut expected = Vec::new();
            for _ in 0..2 {
                server.step()?;
                store.save(&server, 0, &owners, true)?;
                expected.push(serde_json::to_vec(&server.states()?)?);
            }
            store.finish()?;
            // Change the saved state without invalidating the file checksum.
            let slot = path.join(file);
            let (mut wrong, _) = fixture()?;
            for _ in 0..=damaged {
                wrong.step()?;
            }
            assert!(wrong.push_host(Key {
                id: 1,
                generation: 1
            })?);
            wrong
                .capture_dynamic()?
                .publish(&slot, Checkpoint::read(&slot)?.district().clone())?;
            let (mut recovered, mut world) = World::recover(&path)?;
            let valid = damaged ^ 1;
            assert_eq!(serde_json::to_vec(&recovered.states()?)?, expected[valid]);
            assert_eq!(world.next, damaged);
            assert!(world.rejected[damaged]);
            world.prepare(&recovered)?;
            assert_eq!(World::recover(&path)?.0.tick(), recovered.tick());
            recovered.step()?;
            world.save(&recovered, 0, &owners, true)?;
            world.finish()?;
            assert_eq!(World::recover(&path)?.0.tick(), recovered.tick());
        }
        Ok(())
    }

    #[test]
    fn replay_slots_require_their_journal_and_repair_the_original_seed() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("castle");
        let (mut server, visual) = fixture()?;
        let mut world = World::create(&path, &server, visual)?;
        world.enable_replay();
        world.prepare(&server)?;
        let owners = world.owners();
        for _ in 0..2 {
            server.step()?;
            world.save(&server, 0, &owners, true)?;
        }
        world.finish()?;
        let slot = path.join(SLOTS[1]);
        let target = Checkpoint::read(&slot)?;
        let mut metadata = target.district().clone();
        metadata
            .as_object_mut()
            .ok_or("missing metadata")?
            .remove("commands");
        target.publish(&slot, metadata)?;
        // A missing journal must never switch a new slot to direct loading.
        let (mut recovered, mut world) = World::recover(&path)?;
        assert_eq!(recovered.tick(), 1);
        world.prepare(&recovered)?;
        for _ in 0..10 {
            recovered.step()?;
        }
        world.save(&recovered, 0, &owners, true)?;
        world.finish()?;
        std::fs::write(path.join(BASELINES[0]), b"damaged")?;
        assert_eq!(World::recover(&path)?.0.tick(), 11);
        // Keep the CRC valid but publish a physically different target.
        let target = Checkpoint::read(&slot)?;
        assert!(recovered.push_host(Key {
            id: 1,
            generation: 1
        })?);
        recovered
            .capture_dynamic()?
            .publish(&slot, target.district().clone())?;
        assert!(World::recover(&path).is_err());
        Ok(())
    }

    #[test]
    fn rejects_changed_terrain_and_surfaces_write_failure() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let (mut server, visual) = fixture()?;
        let directory = dir.path().join("world");
        let mut world = World::create(&directory, &server, visual)?;
        world.prepare(&server)?;
        let owners = world.owners();
        server.step()?;
        world.save(&server, 0, &owners, true)?;
        server.step()?;
        // Simulate a destination that cannot be atomically replaced.
        std::fs::create_dir(directory.join(SLOTS[1]))?;
        world.save(&server, 0, &owners, false)?;
        assert!(world.finish().is_err());
        assert_eq!(World::recover(&directory)?.0.tick(), 1);

        let (mut server, mut world) = World::recover(&directory)?;
        world.prepare(&server)?;
        assert!(server.remove_terrain(7));
        assert!(world.save(&server, 0, &owners, true).is_err());
        world.finish()?;
        Ok(())
    }
}
