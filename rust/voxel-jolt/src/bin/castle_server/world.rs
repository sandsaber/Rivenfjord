//! Two complete local generations. Only the two published names are loadable.
//! The client art describes source geometry. Jolt owns live group membership.
use super::{inventory, live, Server};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use voxel_core::streams::region::checksum::crc32c;
use voxel_jolt::Result;

const SLOTS: [&str; 2] = ["a.rvj", "b.rvj"];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Metadata {
    format: u32,
    world: u64,
    tick: u64,
    revision: u32,
    initial_hosts: usize,
    visual_crc: u32,
    terrain_crc: u32,
    // Preserve the exact bytes that clients use to identify their art.
    visual: String,
    owners: Vec<live::Owner>,
}

pub(super) struct World {
    directory: PathBuf,
    next: usize,
    data: Metadata,
}

impl World {
    pub fn create(directory: &Path, server: &Server, visual: String) -> Result<Self> {
        let owners = live::ownership(server)?;
        let data = Metadata {
            format: 1,
            world: u64::try_from(SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros())?,
            tick: 0,
            revision: 0,
            initial_hosts: owners.len(),
            visual_crc: crc32c(visual.as_bytes()),
            terrain_crc: server.terrain_crc()?,
            visual,
            owners,
        };
        // Creation must never take over a previous session.
        std::fs::create_dir(directory)?;
        Ok(Self {
            directory: directory.to_owned(),
            next: 0,
            data,
        })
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

    pub fn save(&mut self, server: &Server, revision: u32, owners: &[live::Owner]) -> Result<()> {
        let started = Instant::now();
        self.data.tick = server.tick();
        self.data.revision = revision;
        self.data.owners = owners.to_vec();
        // Live castle edits replace groups only. A changed ground revision
        // must never be published with stale district metadata.
        self.data.terrain_crc = server.terrain_crc()?;
        let path = self.directory.join(SLOTS[self.next]);
        server.save(&path, &serde_json::to_value(&self.data)?)?;
        self.next ^= 1;
        println!(
            "COMMIT tick={} slot={} write_ms={:.2}",
            server.tick(),
            self.next ^ 1,
            started.elapsed().as_secs_f64() * 1000.
        );
        self.audit(server)
    }

    fn audit(&self, server: &Server) -> Result<()> {
        let state = crc32c(&serde_json::to_vec(&server.states()?)?);
        let damage = crc32c(&serde_json::to_vec(&server.damage().collect::<Vec<_>>())?);
        let layout = crc32c(&serde_json::to_vec(&self.data.owners)?);
        println!("WORLD pid={} world={} tick={} revision={} bodies={} terrain={} terrain_crc={:08x} visual_crc={:08x} layout={layout:08x} state={state:08x} damage={damage:08x} strikes={}",
            std::process::id(), self.id(), server.tick(), self.revision(), self.data.owners.len(),
            server.terrain_count(), self.data.terrain_crc, self.visual_crc(), server.damage().map(|d| d.strikes).sum::<u64>());
        Ok(())
    }

    fn read(path: &Path) -> Result<(Server, Metadata)> {
        let (server, value) = Server::load(path, 4)?;
        let data: Metadata = serde_json::from_value(value)?;
        if data.format != 1
            || data.world == 0
            || data.tick != server.tick()
            || data.visual_crc != crc32c(data.visual.as_bytes())
            || data.terrain_crc != server.terrain_crc()?
            || data.initial_hosts.checked_add(data.revision as usize) != Some(data.owners.len())
            || !live::matches_ownership(&server, &data.owners)?
        {
            return Err("mismatched castle generation".into());
        }
        let district: Value = serde_json::from_str(&data.visual)?;
        inventory(&server, &district)?;
        Ok((server, data))
    }

    pub fn recover(directory: &Path) -> Result<(Server, Self)> {
        let start = Instant::now();
        let mut selected: Option<(Server, Metadata, usize)> = None;
        for (i, slot) in SLOTS.iter().enumerate() {
            let path = directory.join(slot);
            if !path.try_exists()? {
                continue;
            }
            let (server, data) = match Self::read(&path) {
                Ok(pair) => pair,
                Err(e) => {
                    eprintln!("INVALID slot={i} reason={e}");
                    continue;
                }
            };
            if let Some((_, prior, _)) = &selected {
                if prior.world != data.world
                    || prior.visual_crc != data.visual_crc
                    || prior.initial_hosts != data.initial_hosts
                    || prior.tick == data.tick
                {
                    return Err("conflicting castle checkpoints".into());
                }
                if prior.tick > data.tick {
                    continue;
                }
            }
            selected = Some((server, data, i));
        }
        let (server, data, i) = selected.ok_or("no valid castle generation")?;
        let world = Self {
            directory: directory.to_owned(),
            next: i ^ 1,
            data,
        };
        println!(
            "RESTORE tick={} slot={i} load_ms={:.2}",
            server.tick(),
            start.elapsed().as_secs_f64() * 1000.
        );
        world.audit(&server)?;
        Ok((server, world))
    }
}
