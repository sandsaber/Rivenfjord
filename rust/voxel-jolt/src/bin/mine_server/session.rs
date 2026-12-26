//! Underflow contact lab. One local writer, one ordered command stream.
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use voxel_core::destruction::{
    mine_levels::MineLevels,
    rigid::{Body, Key, Owner, Point},
};
use voxel_jolt::{Checkpoint, Result, Server};

pub const START: u64 = 120;
pub const END: u64 = 600;
pub const CUTS: [u64; 2] = [180, 360];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Save {
    world: u32,
    fluid: String,
    applied: u32,
    contact: Option<Impact>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Impact {
    pub tick: u64,
    pub pair: [u64; 2],
    pub impulse: f32,
}

pub struct Session {
    pub id: u32,
    pub server: Server,
    water: MineLevels,
    pub applied: u32,
    pub contact: Option<Impact>,
}

fn slab(y: f32, hole: bool) -> Vec<Point> {
    let mut faces = Vec::new();
    let mut rect = |a, b, c, d| {
        faces.extend([
            [a, y, c],
            [a, y, d],
            [b, y, d],
            [a, y, c],
            [b, y, d],
            [b, y, c],
        ]);
    };
    if hole {
        rect(0., 11.5, 0., 6.);
        rect(13., 16., 0., 6.);
        rect(11.5, 13., 0., 4.);
        rect(11.5, 13., 5., 6.);
    } else {
        rect(0., 16., 0., 6.);
    }
    faces
}

fn block(id: u64, t: u64, position: Point, half: Point, mass: f32) -> Body {
    Body::cuboid(Key { id, generation: 1 }, t, position, half, mass)
}

impl Session {
    pub fn new(id: u32, dir: &Path) -> Result<Self> {
        let mut server = Server::new(40, 1)?;
        server.enable_damage();
        let mut water = MineLevels::default();
        for t in 0..START {
            server.step()?;
            if t % 2 == 1 {
                water.advance((t / 2) as u32).ok_or("water clock")?;
            }
        }
        let mut this = Self {
            id,
            server,
            water,
            applied: 0,
            contact: None,
        };
        // The base has no native contacts. Build both live worlds in the same order.
        this.server.save(&dir.join("base.jolt"), &this.payload()?)?;
        this.install()?;
        Ok(this)
    }

    fn install(&mut self) -> Result<()> {
        self.server
            .replace_terrain(1, 1, [0.; 3], slab(5., false))?;
        self.server
            .replace_terrain(2, 1, [0.; 3], slab(0., false))?;
        let mut beams = Vec::new();
        for i in 0..4 {
            let mut beam = block(
                i + 1,
                START,
                [6.7, 5.25, 2.85 + i as f32 * 0.55],
                [1.45, 0.19, 0.22],
                315.,
            );
            beam.members[0].material = 2;
            beam.rotation = glam::Quat::from_rotation_y((i as f32 - 1.5) * 0.022).to_array();
            beams.push(beam);
        }
        self.server.replace(&[], beams)
    }

    fn payload(&self) -> Result<Value> {
        Ok(serde_json::to_value(Save {
            world: self.id,
            applied: self.applied,
            contact: self.contact,
            fluid: STANDARD.encode(self.water.snapshot().ok_or("water snapshot")?),
        })?)
    }

    fn load(path: &Path) -> Result<Self> {
        let (server, data) = Server::load(path, 1)?;
        let saved: Save = serde_json::from_value(data)?;
        let water = MineLevels::restore(&STANDARD.decode(saved.fluid)?).ok_or("invalid water")?;
        if u64::from(water.tick()) != server.tick() / 2 {
            return Err("mixed clocks".into());
        }
        Ok(Self {
            id: saved.world,
            server,
            water,
            applied: saved.applied,
            contact: saved.contact,
        })
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        if self.contact.is_none() || self.applied != 1 {
            return Err("no contact to save".into());
        }
        self.server.save(&dir.join("impact.jolt"), &self.payload()?)
    }

    pub fn recover(dir: &Path, cold: bool) -> Result<Self> {
        let path = dir.join("impact.jolt");
        if cold {
            return Self::load(&path);
        }
        let target = Checkpoint::read(&path)?;
        let saved: Save = serde_json::from_value(target.district().clone())?;
        let hit = saved.contact.ok_or("no impact")?;
        let mut base = Self::load(&dir.join("base.jolt"))?;
        if base.id != saved.world
            || base.server.tick() != START
            || base.applied != 0
            || base.contact.is_some()
            || saved.applied != 1
            || !(CUTS[0] + 1..CUTS[1]).contains(&hit.tick)
        {
            return Err("unrelated replay base or invalid action".into());
        }
        base.install()?;
        target.replay_verified(
            base,
            hit.tick,
            CUTS[1] - START,
            |s| &s.server,
            |s, tick| {
                if tick == CUTS[0] && !s.command(1)? {
                    return Err("missing mine command".into());
                }
                s.step()
            },
            Self::payload,
        )
    }

    /// The two sequence numbers each name a fixed, immutable brush operation.
    pub fn command(&mut self, seq: u32) -> Result<bool> {
        if seq == 0 || seq > 2 {
            return Err("unknown input".into());
        }
        if seq <= self.applied {
            return Ok(false);
        }
        let t = self.server.tick();
        if seq != self.applied + 1 || CUTS[(seq - 1) as usize] != t {
            return Err("out of order input".into());
        }
        let (x, z) = if seq == 1 { (12, 6) } else { (23, 8) };
        let mut pieces = Vec::new();
        for y in 0..2 {
            if self.water.strike((seq - 1) as usize, x, z, 3, 2) != Some(6) {
                return Err("incorrect opening".into());
            }
            for k in 0..6 {
                let id = 5 + 12 * u64::from(seq - 1) + 6 * y + k;
                let mut piece = block(
                    id,
                    t,
                    [
                        (x as f32 + (k % 3) as f32 + 0.5) * 0.5,
                        if seq == 1 { 9.25 } else { 4.25 } + 0.5 * y as f32,
                        (z as f32 + (k / 3) as f32 + 0.5) * 0.5,
                    ],
                    [0.238; 3],
                    245.,
                );
                piece.linear = [
                    (k as f32 % 3. - 1.) * 0.47,
                    -0.45,
                    if k < 3 { -0.21 } else { 0.21 },
                ];
                piece.angular = [0.13 * k as f32, 0.2, 0.12 * (id % 5) as f32];
                pieces.push(piece);
            }
        }
        if seq == 2 {
            self.server.replace_terrain(1, 2, [0.; 3], slab(5., true))?;
        }
        self.server.replace(&[], pieces)?;
        self.applied = seq;
        Ok(true)
    }

    pub fn step(&mut self) -> Result<()> {
        self.server.step()?;
        let t = self.server.tick();
        if t.is_multiple_of(2) {
            self.water
                .advance(self.water.tick())
                .ok_or("water update failed")?;
        }
        if self.contact.is_none() && self.applied == 1 {
            for d in self.server.damage() {
                let hit = &d.last;
                if let (Owner::Member(a), Owner::Member(b)) = (hit.a, hit.b) {
                    if a.id <= 4
                        && b.id > 4
                        && hit.tick == t
                        && hit.impulse > 20.
                        && self.server.contacts().any(|pair| pair == (hit.a, hit.b))
                    {
                        self.contact = Some(Impact {
                            tick: t,
                            pair: [a.id, b.id],
                            impulse: hit.impulse,
                        });
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn frame(&self) -> Result<Vec<u8>> {
        let t = self.server.tick();
        let mut data = self.payload()?;
        data["tick"] = json!(t);
        data["ack"] = json!(if self.contact.is_some() {
            self.applied
        } else {
            0
        });
        data["bodies"] = serde_json::to_value(self.server.states()?)?;
        data["contacts"] = serde_json::to_value(self.server.contacts().collect::<Vec<_>>())?;
        data["damage"] = serde_json::to_value(self.server.damage().collect::<Vec<_>>())?;
        data["terrain"] = json!(self.server.terrain_crc()?);
        Ok(serde_json::to_vec(&data)?)
    }
}
