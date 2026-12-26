//! A loopback-only live session. Jolt, command validation and socket pumping
//! share one owner. Nonblocking I/O cannot hold up the physics clock.
use super::world::World;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use voxel_core::destruction::rigid::{Body, Key, Point, Quaternion, State};
use voxel_core::streams::region::checksum::crc32c;
use voxel_jolt::{Result, Server, HZ};

#[path = "packed.rs"]
mod packed;
use packed::Snapshot;

const ROUND_TICKS: u64 = 780;
// A peer may consume frames indefinitely without acknowledging them.
const MAX_RECEIPTS: usize = 128;
const MAX_PEERS: usize = 8;
const MAX_COMMAND: usize = 1024;
// Bound parsing work per poll and disconnect peers that repeatedly send
// rejected commands. Valid receipts do not use the rejection budget.
const MAX_COMMANDS_PER_POLL: usize = 64;
const MAX_REJECTIONS: usize = 16;
const REJECTION_WINDOW: Duration = Duration::from_secs(1);
const MAX_PENDING: usize = 256 * 1024;
const JOIN_TIMEOUT: Duration = Duration::from_secs(5);
const LOBBY_TIMEOUT: Duration = Duration::from_secs(300);
const FINAL_GRACE: Duration = Duration::from_secs(2);

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Member {
    id: u64,
    generation: u32,
    offset: Point,
    rotation: Quaternion,
}

#[derive(Serialize, Deserialize, Clone)]
pub(super) struct Owner {
    key: Key,
    position: Point,
    rotation: Quaternion,
    members: Vec<Member>,
}

#[derive(Serialize)]
struct Frame<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    epoch: u64,
    tick: u64,
    peers: usize,
    states: &'a [State],
    damage: usize,
    hash: &'a str,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    Join {
        name: String,
        codec: Option<String>,
    },
    Collapse {
        seq: u64,
    },
    Push {
        seq: u64,
        id: u64,
        generation: u32,
    },
    Split {
        epoch: Option<u64>,
        seq: u64,
        id: u64,
        generation: u32,
        member: u64,
    },
    Wall {
        epoch: u64,
        seq: u64,
        lot: usize,
        wall: u8,
        at: Option<u64>,
    },
    Deck {
        epoch: u64,
        seq: u64,
        lot: usize,
        side: u8,
        at: Option<u64>,
    },
    Pierce {
        epoch: u64,
        seq: u64,
        target: usize,
    },
    Ack {
        tick: u64,
        hash: String,
    },
}

fn line(value: &impl Serialize) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(value)?;
    bytes.push(b'\n');
    Ok(bytes)
}

struct Message {
    bytes: Rc<[u8]>,
    tick: Option<u64>,
}

#[derive(Default)]
struct Output {
    messages: VecDeque<Message>,
    pending: usize,
    offset: usize,
    down_bytes: usize,
    frame_bytes: usize,
    frames: usize,
    superseded: usize,
    peak_bytes: usize,
}

impl Output {
    fn queue(&mut self, bytes: Rc<[u8]>, tick: Option<u64>) -> bool {
        if self.pending + bytes.len() > MAX_PENDING {
            return false;
        }
        self.pending += bytes.len();
        self.peak_bytes = self.peak_bytes.max(self.pending);
        self.messages.push_back(Message { bytes, tick });
        true
    }

    // Keep an incomplete line and every control message. A replacement
    // must subsequently be a keyframe to break the discarded delta chain.
    fn discard_unsent_frames(&mut self) -> Vec<u64> {
        let mut first = true;
        let mut removed = Vec::new();
        self.messages.retain(|message| {
            let partial = first && self.offset != 0;
            first = false;
            if let Some(tick) = message.tick.filter(|_| !partial) {
                self.pending -= message.bytes.len();
                removed.push(tick);
                return false;
            }
            true
        });
        self.superseded += removed.len();
        removed
    }

    fn flush(&mut self, writer: &mut impl Write) -> io::Result<Vec<u64>> {
        let mut completed = Vec::new();
        while let Some(front) = self.messages.front() {
            match writer.write(&front.bytes[self.offset..]) {
                Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    self.pending -= n;
                    self.offset += n;
                    self.down_bytes += n;
                    if front.tick.is_some() {
                        self.frame_bytes += n;
                    }
                    if self.offset == front.bytes.len() {
                        if let Some(tick) = front.tick {
                            completed.push(tick);
                            self.frames += 1;
                        }
                        self.offset = 0;
                        self.messages.pop_front();
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(e),
            }
        }
        Ok(completed)
    }
}

struct Receipt {
    hash: String,
    queued: Instant,
    bytes: usize,
    sent: bool,
}

struct Peer {
    stream: TcpStream,
    id: u64,
    connected: Instant,
    name: Option<String>,
    seq: u64,
    input: Vec<u8>,
    output: Output,
    receipts: BTreeMap<u64, Receipt>,
    packed: bool,
    editable: bool,
    flood: bool,
    multi: bool,
    drift: bool,
    impact: bool,
    chain: bool,
    district: bool,
    support_trial: bool,
    repeat: bool,
    rooms: bool,
    previous: Option<Rc<Snapshot>>,
    up_bytes: usize,
    expired: usize,
    rejections: usize,
    rejection_window: Instant,
}

impl Peer {
    fn new(stream: TcpStream, id: u64) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        let connected = Instant::now();
        Ok(Self {
            stream,
            id,
            connected,
            name: None,
            seq: 0,
            input: Vec::new(),
            output: Output::default(),
            receipts: BTreeMap::new(),
            packed: false,
            editable: false,
            flood: false,
            multi: false,
            drift: false,
            impact: false,
            chain: false,
            district: false,
            support_trial: false,
            repeat: false,
            rooms: false,
            previous: None,
            up_bytes: 0,
            expired: 0,
            rejections: 0,
            rejection_window: connected,
        })
    }

    fn receive(&mut self) -> io::Result<Vec<Vec<u8>>> {
        let mut buffer = [0; 4096];
        match self.stream.read(&mut buffer) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => {
                self.up_bytes += n;
                self.input.extend_from_slice(&buffer[..n]);
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => return Err(e),
        }
        let mut commands = Vec::new();
        while let Some(end) = self.input.iter().position(|&b| b == b'\n') {
            if end > MAX_COMMAND || commands.len() == MAX_COMMANDS_PER_POLL {
                return Err(io::ErrorKind::InvalidData.into());
            }
            commands.push(self.input.drain(..=end).collect());
        }
        if self.input.len() > MAX_COMMAND {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(commands)
    }

    fn queue(&mut self, bytes: &[u8]) -> bool {
        self.output.queue(Rc::from(bytes), None)
    }

    fn queue_frame(&mut self, bytes: Rc<[u8]>, tick: u64, hash: &str) -> bool {
        let size = bytes.len();
        if !self.output.queue(bytes, Some(tick)) {
            return false;
        }
        if self.receipts.len() == MAX_RECEIPTS {
            self.receipts.pop_first();
            self.expired += 1;
        }
        self.receipts.insert(
            tick,
            Receipt {
                hash: hash.to_owned(),
                queued: Instant::now(),
                bytes: size,
                sent: false,
            },
        );
        true
    }

    fn discard_unsent_frames(&mut self) -> bool {
        let removed = self.output.discard_unsent_frames();
        for tick in &removed {
            self.receipts.remove(tick);
        }
        !removed.is_empty()
    }

    fn flush(&mut self) -> io::Result<()> {
        for tick in self.output.flush(&mut self.stream)? {
            if let Some(receipt) = self.receipts.get_mut(&tick) {
                receipt.sent = true;
            }
        }
        Ok(())
    }

    fn reject(&mut self, reason: &str) {
        let now = Instant::now();
        if now.duration_since(self.rejection_window) >= REJECTION_WINDOW {
            self.rejection_window = now;
            self.rejections = 0;
        }
        self.rejections += 1;
        println!("REJECT peer={} reason={reason}", self.id);
    }

    fn fresh(&mut self, seq: u64) -> bool {
        if self.name.is_none() || seq <= self.seq {
            self.reject("unjoined or stale sequence");
            return false;
        }
        self.seq = seq;
        true
    }
}

impl Drop for Peer {
    fn drop(&mut self) {
        if let Some(name) = &self.name {
            println!("PEER peer={} name={name:?} codec={} down_bytes={} up_bytes={} frame_bytes={} frames={} superseded={} peak_bytes={} expired={}",
                self.id, if self.rooms {"packed12"} else if self.repeat {"packed11"} else if self.support_trial {"packed10"} else if self.district {"packed9"} else if self.chain {"packed7"} else if self.impact {"packed6"} else if self.drift { "packed5" } else if self.multi { "packed4" } else if self.flood { "packed3" } else if self.editable { "packed2" } else if self.packed { "packed1" } else { "json" }, self.output.down_bytes,
                self.up_bytes, self.output.frame_bytes, self.output.frames, self.output.superseded, self.output.peak_bytes, self.expired);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    Fixed,
    Json,
    Editable,
    Soak(u64),
    Play,
}

impl Mode {
    fn editable(self) -> bool {
        matches!(self, Self::Editable | Self::Soak(_) | Self::Play)
    }

    fn end_tick(self) -> u64 {
        match self {
            Self::Soak(rounds) => rounds * ROUND_TICKS,
            Self::Play => 30 * ROUND_TICKS,
            _ => ROUND_TICKS,
        }
    }
}

// Only validated simulation inputs belong in a save. Socket identities,
// epochs and command sequence numbers expire with the connection.
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Accepted {
    pub(super) tick: u64,
    action: Action,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Split { host: Key, member: u64 },
    Wall { lot: usize, wall: u8, at: u64 },
    Deck { lot: usize, side: u8, at: u64 },
    Pierce { target: usize },
}

struct Cut {
    peer: Option<u64>,
    host: Key,
    member: u64,
}

struct Session {
    world: Option<World>,
    restored_at: u64,
    waiting_since: Option<Instant>,
    server: Server,
    peers: Vec<Peer>,
    epoch: u64,
    visual_crc: u32,
    mode: Mode,
    revision: u32,
    owners_crc: u32,
    cuts: Vec<Cut>,
    hits: [bool; 2],
    structure_dirty: bool,
    owners: Vec<Owner>,
    clock: Option<Instant>,
    pushed: bool,
    pending_push: Option<Key>,
    joins: u64,
    acks: u64,
}

impl Session {
    fn new(
        server: Server,
        world: Option<World>,
        mode: Mode,
        visual_crc: u32,
        epoch: u64,
    ) -> Result<Self> {
        let start_tick = server.tick();
        let owners = match &world {
            Some(store) => store.owners(),
            None => ownership(&server)?,
        };
        let owners_crc = crc32c(&serde_json::to_vec(&owners)?);
        Ok(Self {
            revision: world.as_ref().map_or(0, World::revision),
            world,
            restored_at: start_tick,
            waiting_since: None,
            server,
            peers: Vec::new(),
            epoch,
            visual_crc,
            mode,
            owners_crc,
            cuts: Vec::new(),
            hits: [false; 2],
            structure_dirty: false,
            owners,
            clock: None,
            pushed: false,
            pending_push: None,
            joins: 0,
            acks: 0,
        })
    }

    fn queue(&mut self, peer: Option<u64>, action: Action) -> bool {
        let tick = self.server.tick();
        let end = self.mode.end_tick();
        if tick >= end {
            return false;
        }
        match action {
            Action::Split { host, member } => {
                if self.cuts.iter().any(|c| c.host == host)
                    || !self.owners.iter().any(|o| {
                        o.key == host
                            && o.members.len() > 1
                            && o.members.iter().any(|m| m.id == member)
                    })
                {
                    return false;
                }
                self.cuts.push(Cut { peer, host, member });
            }
            Action::Pierce { target } => {
                let times = self.world.as_ref().and_then(World::strikes);
                if times.as_ref().and_then(|t| t.get(target)) != Some(&0) || self.hits[target] {
                    return false;
                }
                self.hits[target] = true;
            }
            Action::Wall { lot, wall, at } => {
                if at <= tick
                    || at > end
                    || !self
                        .world
                        .as_mut()
                        .and_then(|w| w.town.as_mut())
                        .is_some_and(|t| t.request_wall(lot, wall, at))
                {
                    return false;
                }
                self.structure_dirty = true;
            }
            Action::Deck { lot, side, at } => {
                if at <= tick
                    || at > end
                    || !self
                        .world
                        .as_mut()
                        .and_then(|w| w.town.as_mut())
                        .is_some_and(|t| t.request_cut(lot, side, at))
                {
                    return false;
                }
                self.structure_dirty = true;
            }
        }
        if let Some(world) = &mut self.world {
            world.record(Accepted { tick, action });
        }
        true
    }

    fn step(&mut self, scripted: bool) -> Result<(bool, Duration)> {
        let tick = self.server.tick();
        if let Some(key) = self.pending_push.take() {
            if !self.server.push_host(key)? {
                return Err("lost selected host".into());
            }
        }
        // Use the same input ticks for automated comparisons, independent
        // of USB capture latency. Interactive worlds use only player cuts.
        if scripted
            && self
                .world
                .as_ref()
                .is_some_and(|w| w.chain() && !w.interactive())
        {
            let split = match tick {
                102 => Some((91, 92)),
                438 => Some((127, 128)),
                _ => None,
            };
            if let Some((id, member)) = split {
                self.queue(
                    Some(0),
                    Action::Split {
                        host: Key { id, generation: 1 },
                        member,
                    },
                );
            }
        }
        let mut changed = std::mem::take(&mut self.structure_dirty)
            || !self.cuts.is_empty()
            || self.hits.contains(&true);
        self.apply_cuts()?;
        let physics_start = Instant::now();
        if let Some(city) = self.world.as_mut().and_then(|w| w.town.as_mut()) {
            let before = city.changes();
            self.server.step_with_town(Some(city))?;
            changed |= city.changes() != before;
        } else {
            self.server.step()?;
        }
        let physics_time = physics_start.elapsed();
        if let Some(store) = &mut self.world {
            store.advance(
                self.server.tick(),
                &self.owners,
                std::mem::take(&mut self.hits),
            )?;
        }
        Ok((changed, physics_time))
    }

    fn joined(&self) -> usize {
        self.peers.iter().filter(|p| p.name.is_some()).count()
    }

    fn broadcast(&mut self, bytes: &[u8]) {
        self.peers
            .retain_mut(|p| p.name.is_none() || p.queue(bytes));
    }

    fn lobby(&mut self) -> Result<()> {
        self.broadcast(&line(&json!({"type":"lobby", "epoch":self.epoch,
            "peers":self.joined(), "tick":0}))?);
        Ok(())
    }

    // Commands accepted between ticks refer to the same immutable ownership map.
    // Apply each host at most once before the next physics step.
    fn apply_cuts(&mut self) -> Result<()> {
        if self.cuts.is_empty() {
            return Ok(());
        }
        for cut in self.cuts.drain(..) {
            if !self.server.split_host(cut.host, cut.member)? {
                return Err("validated split lost its host".into());
            }
            self.revision += 1;
            if let Some(peer) = cut.peer {
                println!(
                    "SPLIT peer={peer} tick={} revision={} host={} generation={} member={}",
                    self.server.tick(),
                    self.revision,
                    cut.host.id,
                    cut.host.generation,
                    cut.member
                );
            }
        }
        self.owners = ownership(&self.server)?;
        self.owners_crc = crc32c(&serde_json::to_vec(&self.owners)?);
        Ok(())
    }

    // Retain the Jolt world, terrain, clients and clock across load cycles.
    // Replace the entire district in one operation with fresh generations.
    fn restart_district(&mut self, original: &[Body]) -> Result<()> {
        let tick = self.server.tick();
        let generation = u32::try_from(tick + 1)?;
        let retired: Vec<_> = self.owners.iter().map(|o| o.key).collect();
        let mut fresh = original.to_vec();
        for body in &mut fresh {
            body.activation_tick = tick;
            body.key.generation = generation;
            for member in &mut body.members {
                member.key.generation = generation;
            }
        }
        self.server.replace(&retired, fresh)?;
        self.revision += 1;
        self.owners = ownership(&self.server)?;
        self.owners_crc = crc32c(&serde_json::to_vec(&self.owners)?);
        Ok(())
    }

    fn frame(&mut self, only: Option<u64>) -> Result<()> {
        let states = self.server.states()?;
        let tick = self.server.tick();
        let peers = self.joined();
        let damage = self.server.damage().count();
        let selected = |p: &Peer| p.name.is_some() && only.is_none_or(|id| id == p.id);
        if self.peers.iter().any(|p| selected(p) && !p.packed) {
            let hash = format!("{:08x}", crc32c(&serde_json::to_vec(&states)?));
            let bytes: Rc<[u8]> = line(&Frame {
                kind: "frame",
                epoch: self.epoch,
                tick,
                peers,
                states: &states,
                damage,
                hash: &hash,
            })?
            .into();
            self.peers.retain_mut(|p| {
                !selected(p) || p.packed || p.queue_frame(bytes.clone(), tick, &hash)
            });
        }
        if self.peers.iter().any(|p| selected(p) && p.packed) {
            if states.len() != self.owners.len()
                || states.iter().zip(&self.owners).any(|(s, o)| s.key != o.key)
            {
                return Err("packed session ownership changed".into());
            }
            let cellar = self.world.as_ref().and_then(|store| store.cellar(tick));
            let snapshot = Rc::new(Snapshot::with_cellar(
                tick,
                &states,
                (self.mode.editable()).then_some((self.revision, self.owners_crc)),
                cellar,
                self.world
                    .as_ref()
                    .and_then(|w| w.town.as_ref())
                    .map(|t| t.wire(tick)),
            )?);
            if only.is_none() {
                if let Some(bytes) = &snapshot.town {
                    println!(
                        "TOWN tick={tick} hot={} active={} broken={} crc={:08x}",
                        bytes[4],
                        bytes[5],
                        bytes[6],
                        crc32c(bytes)
                    );
                }
                if let Some(data) = &snapshot.cellar {
                    use base64::{engine::general_purpose::STANDARD, Engine as _};
                    println!(
                        "FLOOD tick={tick} revision={} hash={} header={}",
                        self.revision,
                        snapshot.hash,
                        STANDARD.encode(&data[..super::cellar::header_len(data)])
                    );
                }
            }
            let keyframe = tick.is_multiple_of(60) || tick == self.mode.end_tick();
            let mut packets: BTreeMap<Option<u64>, Rc<[u8]>> = BTreeMap::new();
            let mut drop = Vec::new();
            for p in self.peers.iter_mut().filter(|p| selected(p) && p.packed) {
                let replaced = p.discard_unsent_frames();
                let base = p.previous.as_deref().filter(|_| !keyframe && !replaced);
                let bytes = match packets.entry(base.map(|s| s.tick)) {
                    std::collections::btree_map::Entry::Occupied(entry) => entry.get().clone(),
                    std::collections::btree_map::Entry::Vacant(entry) => entry
                        .insert(
                            snapshot
                                .packet(self.epoch, peers, damage, base, &self.owners, p.district)?
                                .into(),
                        )
                        .clone(),
                };
                if p.queue_frame(bytes, tick, &snapshot.hash) {
                    p.previous = Some(snapshot.clone());
                } else {
                    drop.push(p.id);
                }
            }
            self.peers.retain(|p| !drop.contains(&p.id));
        }
        Ok(())
    }

    fn join(&mut self, index: usize, name: String, codec: Option<String>) -> Result<()> {
        let p = &mut self.peers[index];
        if p.name.is_some()
            || name.trim().is_empty()
            || name.len() > 32
            || name.chars().any(|c| c.is_control())
        {
            p.reject("invalid join");
            return Ok(());
        }
        let editable = self.mode.editable();
        let flood = self.world.as_ref().is_some_and(World::has_cellar);
        let multi = self.world.as_ref().and_then(World::strikes).is_some();
        let drift = self.world.as_ref().is_some_and(World::drift);
        let impact = self.world.as_ref().is_some_and(|w| w.town.is_some());
        let chain = self.world.as_ref().is_some_and(World::chain);
        let district = self
            .world
            .as_ref()
            .and_then(|w| w.town.as_ref())
            .is_some_and(|t| t.has_sections());
        let support_trial = self
            .world
            .as_ref()
            .and_then(|w| w.town.as_ref())
            .is_some_and(|t| t.support_schedule().is_some());
        let repeat = self
            .world
            .as_ref()
            .and_then(|w| w.town.as_ref())
            .and_then(|t| t.repeat_mode())
            .is_some();
        let rooms = self
            .world
            .as_ref()
            .and_then(|w| w.town.as_ref())
            .and_then(|t| t.room_mode())
            .is_some();
        let expected = if rooms {
            "packed12"
        } else if repeat {
            "packed11"
        } else if support_trial {
            "packed10"
        } else if district {
            "packed9"
        } else if chain {
            "packed7"
        } else if impact {
            "packed6"
        } else if drift {
            "packed5"
        } else if multi {
            "packed4"
        } else if flood {
            "packed3"
        } else {
            "packed2"
        };
        if (editable && codec.as_deref() != Some(expected))
            || (!editable
                && matches!(
                    codec.as_deref(),
                    Some(
                        "packed2"
                            | "packed3"
                            | "packed4"
                            | "packed5"
                            | "packed6"
                            | "packed7"
                            | "packed8"
                            | "packed9"
                            | "packed10"
                            | "packed11"
                            | "packed12"
                    )
                ))
        {
            p.reject("incompatible castle codec");
            self.peers.remove(index);
            return Ok(());
        }
        let id = p.id;
        // A recovered world gives both peers a chance to see the same
        // checkpoint. A lone client resumes after one second.
        let restored = self.server.tick() > 0;
        if self.clock.is_none() && restored {
            if self.world.is_some() {
                self.waiting_since.get_or_insert_with(Instant::now);
            } else {
                self.clock = Some(Instant::now());
            }
        }
        p.editable = editable;
        p.flood = flood;
        p.multi = multi;
        p.drift = drift;
        p.impact = impact;
        p.chain = chain;
        p.district = district;
        p.support_trial = support_trial;
        p.repeat = repeat;
        p.rooms = rooms;
        p.packed = editable || (self.mode == Mode::Fixed && codec.as_deref() == Some("packed1"));
        let mut welcome = json!({"type":"welcome", "peer":id, "epoch":self.epoch,
            "tick":self.server.tick(), "running":restored || self.clock.is_some(), "visual_crc":self.visual_crc,
            "owners":self.owners});
        if let Some(world) = &self.world {
            if impact {
                welcome["town_crc"] = json!(voxel_jolt::town::layout_crc());
            }
            welcome["world"] = json!(world.id());
            welcome["restored_at"] = json!(self.restored_at);
            welcome["pid"] = json!(std::process::id());
        }
        if editable {
            welcome["codec"] = json!(expected);
            welcome["revision"] = json!(self.revision);
            if matches!(self.mode, Mode::Soak(_) | Mode::Play) {
                welcome["end_tick"] = json!(self.mode.end_tick());
            }
        } else if p.packed {
            welcome["codec"] = json!("packed1");
        }
        if !p.queue(&line(&welcome)?) {
            self.peers.remove(index);
            return Ok(());
        }
        println!("JOIN peer={id} name={name:?} tick={}", self.server.tick());
        p.name = Some(name);
        self.joins += 1;
        if restored || self.clock.is_some() {
            self.frame(Some(id))?;
        } else {
            self.lobby()?;
        }
        Ok(())
    }

    fn command(&mut self, id: u64, bytes: &[u8]) -> Result<()> {
        let Some(index) = self.peers.iter().position(|p| p.id == id) else {
            return Ok(());
        };
        let joined = self.joined();
        let p = &mut self.peers[index];
        let Ok(cmd) = serde_json::from_slice::<Command>(bytes) else {
            p.reject("malformed command");
            return Ok(());
        };
        match cmd {
            Command::Join { name, codec } => self.join(index, name, codec)?,
            Command::Collapse { seq } => {
                if p.fresh(seq) {
                    if joined < 2 || self.clock.is_some() || self.server.tick() != 0 {
                        p.reject("collapse requires two lobby peers and an unused session");
                    } else {
                        println!(
                            "COLLAPSE peer={id} name={:?} seq={seq}",
                            p.name.as_deref().unwrap_or("")
                        );
                        self.clock = Some(Instant::now());
                        self.frame(None)?;
                    }
                }
            }
            Command::Split {
                epoch,
                seq,
                id: body,
                generation,
                member,
            } => {
                let host = Key {
                    id: body,
                    generation,
                };
                // An old process must not consume the new connection's sequence.
                if epoch.map_or(self.world.is_some(), |epoch| epoch != self.epoch) {
                    p.reject("split from another session");
                } else if p.fresh(seq)
                    && (!p.editable
                        || self.clock.is_none()
                        || !self.queue(Some(id), Action::Split { host, member }))
                {
                    self.peers[index].reject("split requires a live compound and current member");
                }
            }
            Command::Push {
                seq,
                id: body,
                generation,
            } => {
                let key = Key {
                    id: body,
                    generation,
                };
                if p.fresh(seq) {
                    if self.clock.is_none()
                        || self.server.tick() == self.mode.end_tick()
                        || p.editable
                        || self.pushed
                        || !self.owners.iter().any(|owner| owner.key == key)
                    {
                        p.reject(
                            "push requires an unused command and current host in a running session",
                        );
                    } else {
                        self.pushed = true;
                        self.pending_push = Some(key);
                        println!("PUSH peer={id} name={:?} seq={seq} id={body} generation={generation} tick={}", p.name.as_deref().unwrap_or(""), self.server.tick());
                    }
                }
            }
            Command::Wall {
                epoch,
                seq,
                lot,
                wall,
                at,
            } => {
                if epoch != self.epoch {
                    p.reject("wall cut from another session");
                } else if p.fresh(seq) {
                    let tick = self.server.tick();
                    let at = at.unwrap_or(tick + 1);
                    if !p.rooms
                        || self.clock.is_none()
                        || !self.queue(Some(id), Action::Wall { lot, wall, at })
                    {
                        self.peers[index].reject("invalid or duplicate wall cut");
                    } else {
                        println!(
                            "WALL_REQUEST peer={id} tick={tick} lot={lot} wall={wall} at={at}"
                        );
                    }
                }
            }
            Command::Deck {
                epoch,
                seq,
                lot,
                side,
                at,
            } => {
                if epoch != self.epoch {
                    p.reject("deck cut from another session");
                } else if p.fresh(seq) {
                    let tick = self.server.tick();
                    let at = at.unwrap_or(tick + 1);
                    if !p.repeat
                        || self.clock.is_none()
                        || !self.queue(Some(id), Action::Deck { lot, side, at })
                    {
                        self.peers[index].reject("invalid or duplicate deck cut");
                    } else {
                        println!("REQUEST peer={id} tick={tick} lot={lot} side={side} at={at}");
                    }
                }
            }
            Command::Pierce { epoch, seq, target } => {
                if epoch != self.epoch {
                    p.reject("glass hit from another session");
                } else if p.fresh(seq) {
                    if !p.multi
                        || self.clock.is_none()
                        || !self.queue(Some(id), Action::Pierce { target })
                    {
                        self.peers[index].reject("glass hit requires an intact target");
                    } else {
                        println!(
                            "PIERCE peer={id} tick={} target={target}",
                            self.server.tick()
                        );
                    }
                }
            }
            Command::Ack { tick, hash } => {
                if let Some(receipt) = p.receipts.get(&tick).filter(|r| r.sent && r.hash == hash) {
                    self.acks += 1;
                    println!(
                        "ACK peer={id} name={:?} tick={tick} hash={hash} elapsed_us={} bytes={}",
                        p.name.as_deref().unwrap_or(""),
                        receipt.queued.elapsed().as_micros(),
                        receipt.bytes
                    );
                    p.receipts.remove(&tick);
                } else {
                    p.reject("unknown, duplicate or mismatched receipt");
                }
            }
        }
        Ok(())
    }

    fn poll(&mut self) -> Result<()> {
        let mut commands = Vec::new();
        self.peers.retain_mut(|p| {
            if p.name.is_none() && p.connected.elapsed() > JOIN_TIMEOUT {
                return false;
            }
            match p.receive() {
                Ok(lines) => {
                    commands.extend(lines.into_iter().map(|line| (p.id, line)));
                    true
                }
                Err(_) => {
                    println!("LEAVE peer={}", p.id);
                    false
                }
            }
        });
        for (id, command) in commands {
            self.command(id, &command)?;
            self.peers.retain(|p| p.rejections < MAX_REJECTIONS);
        }
        self.peers.retain_mut(|p| p.flush().is_ok());
        Ok(())
    }
}

pub(super) fn east_open(owners: &[Owner]) -> Result<bool> {
    let owner = |id| {
        owners
            .iter()
            .position(|o| o.members.iter().any(|m| m.id == id))
            .ok_or("missing gate member")
    };
    Ok(owner(127)? != owner(128)?)
}

pub(super) fn ownership(server: &Server) -> Result<Vec<Owner>> {
    let mut owners: Vec<_> = server
        .snapshot_bodies()?
        .into_iter()
        .map(|body| Owner {
            key: body.key,
            position: body.position,
            rotation: body.rotation,
            members: body
                .members
                .into_iter()
                .map(|m| Member {
                    id: m.key.id,
                    generation: m.key.generation,
                    offset: m.offset,
                    rotation: m.rotation,
                })
                .collect(),
        })
        .collect();
    owners.sort_by_key(|owner| owner.key);
    Ok(owners)
}

// The layout keeps the initial pose of the current revision, not the pose at
// checkpoint time. The latter is supplied independently by the full frame.
pub(super) fn matches_ownership(server: &Server, owners: &[Owner]) -> Result<bool> {
    let current = ownership(server)?;
    Ok(current.len() == owners.len()
        && current
            .iter()
            .zip(owners)
            .all(|(a, b)| a.key == b.key && a.members == b.members))
}

pub(super) fn replay(
    server: Server,
    mut world: World,
    checkpoint: &voxel_jolt::Checkpoint,
    tick: u64,
    commands: &[Accepted],
) -> Result<(Server, World)> {
    let mode = if world.interactive() {
        Mode::Play
    } else {
        Mode::Editable
    };
    if let Some(city) = &mut world.town {
        city.set_replaying(true);
    }
    let base = Session::new(server, Some(world), mode, 0, 0)?;
    if tick > mode.end_tick()
        || commands
            .first()
            .is_some_and(|c| c.tick < base.server.tick())
        || commands.last().is_some_and(|c| c.tick >= tick)
        || commands.windows(2).any(|c| c[0].tick > c[1].tick)
    {
        return Err("unordered or unconsumed castle commands".into());
    }
    let mut inputs = commands.iter().peekable();
    let start = Instant::now();
    let mut stepped = Duration::ZERO;
    let mut session = checkpoint.replay_verified(
        base,
        tick,
        mode.end_tick(),
        |s| &s.server,
        |s, now| {
            while let Some(input) = inputs.next_if(|item| item.tick == now) {
                if !s.queue(None, input.action) {
                    return Err("invalid replayed castle command".into());
                }
            }
            // Scripted splits already occupy their original journal positions.
            s.step(false)?;
            Ok(())
        },
        |s| {
            stepped = start.elapsed();
            s.world.as_ref().ok_or("lost castle world")?.payload(
                s.server.tick(),
                s.revision,
                &s.owners,
            )
        },
    )?;
    println!(
        "REPLAY tick={tick} step_us={} verify_us={}",
        stepped.as_micros(),
        (start.elapsed() - stepped).as_micros()
    );
    let mut world = session.world.take().ok_or("lost replayed castle")?;
    if let Some(city) = &mut world.town {
        city.set_replaying(false);
    }
    Ok((session.server, world))
}

pub(super) fn serve(
    server: Server,
    visual_crc: u32,
    port: u16,
    mode: Mode,
    mut world: Option<World>,
) -> Result<()> {
    let mode = if world.as_ref().is_some_and(World::interactive) {
        Mode::Play
    } else {
        mode
    };
    let start_tick = server.tick();
    let end_tick = mode.end_tick();
    let original = if matches!(mode, Mode::Soak(_)) {
        Some(server.snapshot_bodies()?)
    } else {
        None
    };
    if start_tick > end_tick || (start_tick == end_tick && world.is_none()) {
        return Err("castle session already ended".into());
    }
    let epoch = u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis())?;
    if let Some(store) = &mut world {
        store.prepare(&server)?;
    }
    let mut session = Session::new(server, world, mode, visual_crc, epoch)?;
    let members = session
        .owners
        .iter()
        .map(|owner| owner.members.len())
        .sum::<usize>();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    listener.set_nonblocking(true)?;
    println!(
        "LISTENING port={} epoch={epoch} owners={} members={members}",
        listener.local_addr()?.port(),
        session.owners.len()
    );
    let mut next_id = 1;
    let mut steps = Vec::new();
    let mut save_time = Duration::ZERO;
    let mut save_pauses = Duration::ZERO;
    let start = Instant::now();
    let mut next_lobby = start;
    let mut finished = None;
    loop {
        if let Some(store) = &mut session.world {
            store.poll()?;
        }
        for _ in 0..MAX_PEERS {
            match listener.accept() {
                Ok((stream, _)) => {
                    if session.peers.len() < MAX_PEERS {
                        if let Ok(peer) = Peer::new(stream, next_id) {
                            session.peers.push(peer);
                            next_id += 1;
                        }
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                // The peer that left the queue is gone, the others are not.
                Err(e)
                    if matches!(
                        e.kind(),
                        io::ErrorKind::ConnectionAborted
                            | io::ErrorKind::ConnectionReset
                            | io::ErrorKind::Interrupted
                    ) => {}
                Err(e) => return Err(e.into()),
            }
        }
        session.poll()?;
        let now = Instant::now();
        if let Some(wait) = session.waiting_since {
            if session.joined() >= 2 || wait.elapsed() >= Duration::from_secs(1) {
                session.waiting_since = None;
                session.clock = Some(now);
                if start_tick == end_tick {
                    finished = Some(now);
                }
            }
        }
        if let Some(clock) = session.clock {
            let tick = session.server.tick();
            if tick < end_tick {
                let deadline =
                    clock + Duration::from_secs_f64((tick + 1 - start_tick) as f64 / HZ as f64);
                if now >= deadline {
                    let (changed, physics_time) = session.step(true)?;
                    if let Some(store) = &mut session.world {
                        if store.town.as_ref().is_some_and(|t| t.has_sections()) {
                            steps.push(physics_time.as_micros());
                        }
                        let completed = session.server.tick();
                        if changed
                            || completed == 1
                            || completed.is_multiple_of(150)
                            || completed == end_tick
                        {
                            // The periodic writer owns its immutable snapshot.
                            // Ownership and final-state publications wait for a commit.
                            let required = changed || completed == 1 || completed == end_tick;
                            let write = Instant::now();
                            let pause = store.save(
                                &session.server,
                                session.revision,
                                &session.owners,
                                required,
                            )?;
                            save_time += write.elapsed();
                            save_pauses += pause;
                            session.clock = Some(clock + pause);
                        }
                    }
                    if let Some(bodies) = &original {
                        if session.server.tick() < end_tick
                            && session.server.tick().is_multiple_of(ROUND_TICKS)
                        {
                            session.restart_district(bodies)?;
                        }
                    }
                    if session.server.tick().is_multiple_of(3) {
                        session.frame(None)?;
                    }
                    if original.is_some() || session.world.is_some() {
                        let done = Instant::now();
                        println!(
                            "STEP tick={} work_us={} late_us={}",
                            tick + 1,
                            done.duration_since(now).as_micros(),
                            done.duration_since(deadline).as_micros()
                        );
                        if original.is_some() && (tick + 1).is_multiple_of(ROUND_TICKS) {
                            let peak = session
                                .peers
                                .iter()
                                .map(|p| p.output.peak_bytes)
                                .max()
                                .unwrap_or(0);
                            let outstanding = session
                                .peers
                                .iter()
                                .map(|p| p.receipts.len())
                                .max()
                                .unwrap_or(0);
                            println!("ROUND tick={} peers={} revision={} peak_bytes={peak} outstanding={outstanding}",tick+1,session.joined(),session.revision);
                        }
                    }
                    if session.server.tick() == end_tick {
                        finished = Some(Instant::now());
                    }
                    continue;
                }
            } else if let Some(end) = finished {
                if now.duration_since(end) >= FINAL_GRACE {
                    session.peers.clear();
                    if let Some(store) = &mut session.world {
                        store.finish()?;
                        println!(
                            "TIMING wall_ms={:.2} save_ms={:.2}",
                            (end.duration_since(clock) + save_pauses).as_secs_f64() * 1000.,
                            save_time.as_secs_f64() * 1000.
                        );
                    }
                    if !steps.is_empty() {
                        steps.sort_unstable();
                        let percentile = |p: usize| steps[(steps.len() * p).div_ceil(100) - 1];
                        println!(
                            "STEPS count={} p50_us={} p95_us={} p99_us={} max_us={}",
                            steps.len(),
                            percentile(50),
                            percentile(95),
                            percentile(99),
                            percentile(100)
                        );
                    }
                    println!("LIVE ticks={end_tick} elapsed_ms={:.2} joins={} acks={} damage={} pushed={}",
                        end.duration_since(clock).as_secs_f64() * 1000., session.joins,
                        session.acks, session.server.damage().count(), session.pushed);
                    return Ok(());
                }
            }
        } else {
            if now.duration_since(start) >= LOBBY_TIMEOUT {
                return Err("timed out waiting for collapse".into());
            }
            if now >= next_lobby && start_tick == 0 {
                session.lobby()?;
                next_lobby = now + Duration::from_millis(100);
            }
        }
        thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct QuotaWriter {
        sent: Vec<u8>,
        allowance: usize,
    }

    impl Write for QuotaWriter {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.allowance == 0 {
                return Err(io::ErrorKind::WouldBlock.into());
            }
            let len = self.allowance.min(bytes.len());
            self.sent.extend_from_slice(&bytes[..len]);
            self.allowance -= len;
            Ok(len)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn packed_backpressure_preserves_partial_lines_and_controls() -> Result<()> {
        let mut output = Output::default();
        assert!(output.queue(Rc::from(&b"welcome\n"[..]), None));
        assert!(output.queue(Rc::from(&b"frame0\n"[..]), Some(0)));
        assert!(output.queue(Rc::from(&b"delta3\n"[..]), Some(3)));
        assert!(output.queue(Rc::from(&b"control\n"[..]), None));
        assert!(output.queue(Rc::from(&b"delta6\n"[..]), Some(6)));
        let mut wire = QuotaWriter {
            allowance: 10,
            ..Default::default()
        };
        assert!(output.flush(&mut wire)?.is_empty());
        assert_eq!(wire.sent, b"welcome\nfr");
        assert_eq!(output.discard_unsent_frames(), [3, 6]);
        assert_eq!(output.superseded, 2);
        assert!(output.queue(Rc::from(&b"full9\n"[..]), Some(9)));
        wire.allowance = 100;
        assert_eq!(output.flush(&mut wire)?, [0, 9]);
        assert_eq!(wire.sent, b"welcome\nframe0\ncontrol\nfull9\n");
        assert_eq!(output.pending, 0);
        assert_eq!(output.offset, 0);
        assert_eq!(output.down_bytes, wire.sent.len());
        assert_eq!(output.frame_bytes, 13);
        assert_eq!(output.frames, 2);
        Ok(())
    }

    #[test]
    fn commands_do_not_accept_poses_or_client_impulses() {
        for invalid in [
            r#"{"type":"pose","position":[0,0,0]}"#,
            r#"{"type":"push","seq":2,"id":1,"generation":1,"impulse":[100,0,0]}"#,
            r#"{"type":"collapse","seq":-1}"#,
        ] {
            assert!(serde_json::from_str::<Command>(invalid).is_err());
        }
        assert!(serde_json::from_str::<Command>(r#"{"type":"collapse","seq":1}"#).is_ok());
        assert!(matches!(
            serde_json::from_str::<Command>(r#"{"type":"join","name":"Mac"}"#),
            Ok(Command::Join { codec: None, .. })
        ));
        assert!(
            matches!(serde_json::from_str::<Command>(r#"{"type":"join","name":"Mac","codec":"packed1"}"#), Ok(Command::Join { codec: Some(codec), .. }) if codec == "packed1")
        );
    }

    #[test]
    fn stale_split_epoch_does_not_consume_a_sequence() -> Result<()> {
        let mut server = Server::new(2, 1)?;
        let mut body = Body::cuboid(
            Key {
                id: 1,
                generation: 1,
            },
            0,
            [0.; 3],
            [0.5; 3],
            10.,
        );
        let mut other = body.members[0].clone();
        other.key.id = 2;
        other.offset = [1., 0., 0.];
        body.members.push(other);
        server.replace(&[], vec![body])?;
        let mut session = Session::new(server, None, Mode::Soak(2), 0, 100)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let _client = TcpStream::connect(listener.local_addr()?)?;
        session.peers.push(Peer::new(listener.accept()?.0, 1)?);
        session.join(0, "controller".into(), Some("packed2".into()))?;
        session.clock = Some(Instant::now());

        session.command(
            1,
            br#"{"type":"split","epoch":99,"seq":1,"id":1,"generation":1,"member":2}"#,
        )?;
        assert_eq!(session.peers[0].seq, 0);
        assert!(session.cuts.is_empty());
        // Existing transient clients omit the optional epoch.
        session.command(
            1,
            br#"{"type":"split","seq":1,"id":1,"generation":1,"member":2}"#,
        )?;
        assert_eq!(session.peers[0].seq, 1);
        assert_eq!(session.cuts.len(), 1);
        Ok(())
    }

    #[test]
    fn repeated_rejections_drop_only_the_offending_peer() -> Result<()> {
        let mut session = Session::new(Server::new(1, 1)?, None, Mode::Fixed, 0, 100)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let mut sender = TcpStream::connect(listener.local_addr()?)?;
        let _observer = TcpStream::connect(listener.local_addr()?)?;
        session.peers.push(Peer::new(listener.accept()?.0, 1)?);
        session.peers.push(Peer::new(listener.accept()?.0, 2)?);
        sender.write_all(&[b'\n'; MAX_REJECTIONS])?;
        let deadline = Instant::now() + Duration::from_secs(2);
        while session.peers.len() == 2 && Instant::now() < deadline {
            session.poll()?;
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(session.peers.len(), 1);
        assert_eq!(session.peers[0].id, 2);
        Ok(())
    }

    #[test]
    fn frame_hash_covers_the_exact_states_bytes() -> Result<()> {
        let states = [State {
            key: Key {
                id: 1,
                generation: 1,
            },
            tick: 3,
            position: [1.234567, -0.02, 0.],
            rotation: [0., 0., 0., 1.],
            linear: [0.; 3],
            angular: [0.; 3],
            sleeping: true,
        }];
        let hash = format!("{:08x}", crc32c(&serde_json::to_vec(&states)?));
        let wire = String::from_utf8(line(&Frame {
            kind: "frame",
            epoch: 1,
            tick: 3,
            peers: 2,
            states: &states,
            damage: 0,
            hash: &hash,
        })?)?;
        let start = wire.find('[').ok_or("missing states")?;
        let end = wire.rfind(']').ok_or("missing states")? + 1;
        assert_eq!(
            hash,
            format!("{:08x}", crc32c(&wire.as_bytes()[start..end]))
        );
        Ok(())
    }
}
