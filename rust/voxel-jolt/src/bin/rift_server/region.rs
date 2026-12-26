//! A single writer owns both seam pages, their debris and the hydraulic graph.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use voxel_core::{
    destruction::{
        cave::Cave,
        rigid::{Body, Key, Owner},
    },
    math::Vector3i,
    meshers::{CubesColorMode, CubesMesher, MesherInput, MesherOutput, SurfaceArrays, VoxelMesher},
    storage::{ChannelId, VoxelBuffer},
    terrain::collision_sync::TerrainCollisionSink,
};
use voxel_jolt::{Checkpoint, Result, Server};

pub const COMMANDS: [u64; 3] = [48, 210, 264];
pub const RETURN: u64 = 156;
pub const SECOND: u64 = COMMANDS[1] + 1;
pub const END: u64 = 360;
pub const DELAY: u64 = 12;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Impact {
    pub tick: u64,
    pub pair: [u64; 2],
    pub impulse: f32,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Journal {
    pub world: u32,
    pub hit: Option<Impact>,
    // Each sequence names one immutable cut or plug in this fixture.
    accepted: Vec<u64>,
}

impl Journal {
    pub fn applied(&self) -> u32 {
        self.accepted.len() as u32
    }

    pub fn ack(&self) -> u32 {
        if self.hit.is_some() {
            self.applied()
        } else {
            0
        }
    }

    pub fn away(&self, tick: u64) -> bool {
        self.hit
            .is_some_and(|hit| (hit.tick..RETURN).contains(&tick))
    }

    pub fn accept(&mut self, seq: u32, tick: u64) -> Result<bool> {
        if seq == 0 || seq > COMMANDS.len() as u32 {
            return Err("unknown input".into());
        }
        if seq <= self.applied() {
            return Ok(false);
        }
        if seq != self.applied() + 1 || COMMANDS[self.accepted.len()] != tick {
            return Err("wrong command or tick".into());
        }
        self.accepted.push(tick);
        Ok(true)
    }
}

pub struct Region {
    pub server: Server,
    cave: Cave,
}

impl Region {
    pub fn new() -> Result<Self> {
        let mut server = Server::new(32, 1)?;
        server.enable_damage();
        let mut region = Self {
            server,
            cave: Cave::quarry(),
        };
        region.terrain(1)?;
        let mut beams = Vec::new();
        for i in 0..4 {
            let mut beam = Body::cuboid(
                Key {
                    id: i + 1,
                    generation: 1,
                },
                0,
                [16., 1.24, 1.22 + i as f32 * 0.49],
                [1.32, 0.17, 0.2],
                315.,
            );
            beam.members[0].material = 2;
            beams.push(beam);
        }
        region.server.replace(&[], beams)?;
        Ok(region)
    }

    // Use the same padding, palette mesher and winding conversion as the terrain bridge.
    fn terrain(&mut self, revision: u64) -> Result<()> {
        for page in [1, 2] {
            let mut buffer = VoxelBuffer::with_size(Vector3i::new(18, 26, 8));
            buffer
                .channel_bytes_mut(ChannelId::Color.index())
                .copy_from_slice(&self.cave.page(page).ok_or("missing cave page")?);
            let mut output = MesherOutput::default();
            CubesMesher::new()
                .with_color_mode(CubesColorMode::Palette)
                .build(&mut output, &MesherInput::new(&buffer, Vector3i::zero(), 0));
            let mut faces = Vec::new();
            for surface in output.surfaces {
                let SurfaceArrays::Cubes(a) = surface.arrays else {
                    return Err("wrong mesher".into());
                };
                for index in a.indices {
                    let p = a.positions[index as usize];
                    faces.push([p.x * 0.5, p.y * 0.5, p.z * 0.5]);
                }
            }
            TerrainCollisionSink::replace_terrain(
                &mut self.server,
                page as u64,
                revision,
                [page as f32 * 8., 0., 0.],
                faces,
            )?;
        }
        if self.server.terrain_count() != 2 {
            return Err("empty terrain".into());
        }
        Ok(())
    }

    pub fn command(&mut self, journal: &mut Journal, seq: u32) -> Result<bool> {
        let t = self.server.tick();
        let mut next = journal.clone();
        if !next.accept(seq, t)? {
            return Ok(false);
        }
        let low = if seq == 1 { 8 } else { 14 };
        if self.cave.edit([31, low, 2], [33, 15, 6], seq == 2) != Some(8 * (15 - low)) {
            return Err("incorrect shaft".into());
        }
        self.terrain(1 + u64::from(seq))?;
        if seq != 2 {
            let mut rocks = Vec::new();
            let first = if seq == 1 { 5 } else { 13 };
            for i in 0..8 {
                let mut rock = Body::cuboid(
                    Key {
                        id: first + i,
                        generation: 1,
                    },
                    t,
                    [
                        15.75 + 0.5 * (i % 2) as f32,
                        7.23,
                        1.25 + 0.5 * (i / 2) as f32,
                    ],
                    [0.207; 3],
                    245.,
                );
                rock.linear = [0., -0.45, 0.];
                rocks.push(rock);
            }
            self.server.replace(&[], rocks)?;
        }
        *journal = next;
        Ok(true)
    }

    pub fn step(&mut self, journal: &mut Journal) -> Result<()> {
        self.server.step()?;
        let t = self.server.tick();
        if t.is_multiple_of(2) {
            self.cave.advance(self.cave.tick()).ok_or("water step")?;
        }
        if journal.hit.is_none() && journal.applied() == 1 {
            for event in self.server.damage() {
                let h = &event.last;
                if let (Owner::Member(a), Owner::Member(b)) = (h.a, h.b) {
                    if a.id <= 4
                        && b.id > 4
                        && h.tick == t
                        && h.impulse > 20.
                        && self.server.contacts().any(|pair| pair == (h.a, h.b))
                    {
                        journal.hit = Some(Impact {
                            tick: t,
                            pair: [a.id, b.id],
                            impulse: h.impulse,
                        });
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    fn district(&self, journal: &Journal) -> Value {
        json!({"journal":journal,"tick":self.server.tick(),"fluid":STANDARD.encode(self.cave.snapshot())})
    }

    pub fn frame(&self, journal: &Journal) -> Result<Vec<u8>> {
        let mut data = self.district(journal);
        data["bodies"] = serde_json::to_value(self.server.states()?)?;
        data["contacts"] = serde_json::to_value(self.server.contacts().collect::<Vec<_>>())?;
        data["damage"] = serde_json::to_value(self.server.damage().collect::<Vec<_>>())?;
        data["terrain"] = json!(self.server.terrain_crc()?);
        data["ack"] = json!(journal.ack());
        data["path"] = json!(self.cave.region([31, 16, 5]) == self.cave.region([31, 3, 5]));
        data["ml"] = json!([
            self.cave
                .measure([0, 15, 0], self.cave.size())
                .ok_or("upper")?[0],
            self.cave.measure([31, 8, 2], [33, 15, 6]).ok_or("shaft")?[0],
            self.cave.measure([20, 0, 0], [43, 8, 6]).ok_or("lower")?[0],
            self.cave.measure([48, 0, 0], [64, 12, 6]).ok_or("side")?[0],
        ]);
        Ok(serde_json::to_vec(&data)?)
    }

    pub fn save(&self, journal: &Journal, path: &Path) -> Result<()> {
        self.server.save(path, &self.district(journal))
    }

    // Rebuild from the immutable initial layout and the accepted command prefix.
    // The verified solver itself becomes live, retaining ongoing contact episodes.
    pub fn recover(path: &Path, world: u32, commit: u32) -> Result<(Self, Journal)> {
        let checkpoint = Checkpoint::read(path)?;
        let data = checkpoint.district();
        let saved: Journal = serde_json::from_value(data["journal"].clone())?;
        let hit = saved.hit.ok_or("no contact")?;
        let until = match commit {
            1 => hit.tick,
            2 => SECOND,
            _ => return Err("unknown commit".into()),
        };
        if saved.world != world
            || saved.applied() != commit
            || saved.accepted != COMMANDS[..commit as usize]
            || !(COMMANDS[0] + 1..RETURN - DELAY).contains(&hit.tick)
            || data["tick"] != until
        {
            return Err("wrong region, command history or tick".into());
        }
        checkpoint.replay_verified(
            (Self::new()?, Journal::new(world)),
            until,
            SECOND,
            |pair| &pair.0.server,
            |(live, journal), t| {
                if saved.accepted.get(journal.applied() as usize) == Some(&t) {
                    let seq = journal.applied() + 1;
                    live.command(journal, seq)?;
                }
                live.step(journal)
            },
            |(live, journal)| Ok(live.district(journal)),
        )
    }
}

impl Journal {
    pub fn new(world: u32) -> Self {
        Self {
            world,
            hit: None,
            accepted: Vec::new(),
        }
    }
}
