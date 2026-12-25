//! Fixed E4 crossing. The baked geometry belongs to the server binary.
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;
use voxel_core::{
    destruction::{
        damage::Material,
        rigid::{Body, Key, Point, Shape},
        stress::{span_response, Load, Seat},
    },
    generators::fjord::Fjord,
    math::Vector3f,
    streams::region::checksum::crc32c,
};
use voxel_jolt::{fit_compound_mass, Checkpoint, Result, Server};

pub const END: u64 = 299;
pub const SAVE: u64 = 204;
pub const BASE: u64 = 158;
const CART: f32 = 10000.;
const GEOMETRY: &[u8] = include_bytes!("geometry.json");

#[derive(Deserialize)]
struct Block {
    center: Point,
    half: Point,
}

#[derive(Deserialize)]
struct Section {
    position: Point,
    mass: f32,
    hull: Vec<Point>,
    rails: Vec<Block>,
}

#[derive(Deserialize)]
struct Bridge {
    fixed: Vec<Block>,
    sections: Vec<Section>,
    seats: [[f32; 3]; 2],
    loads: [[f32; 3]; 2],
    cart: Point,
}

impl Bridge {
    fn ground(&self) -> Vec<Point> {
        let mut faces = Vec::new();
        // Wind every side outward. The failed ledge is absent from the bake.
        for block in &self.fixed {
            for axis in 0..3 {
                for sign in [-1., 1.] {
                    for [u, v] in [
                        [-1., -1.],
                        [1., -1.],
                        [1., 1.],
                        [-1., -1.],
                        [1., 1.],
                        [-1., 1.],
                    ] {
                        let mut p = block.center;
                        for (i, s) in [sign, u * sign, v].into_iter().enumerate() {
                            let j = (axis + i) % 3;
                            p[j] += s * block.half[j];
                        }
                        faces.push(p);
                    }
                }
            }
        }
        let terrain = Fjord::new(731);
        for x in (-104..-66).step_by(2) {
            for z in (-78..-42).step_by(2) {
                for (i, j) in [(0, 0), (0, 2), (2, 0), (2, 0), (0, 2), (2, 2)] {
                    let (x, z) = ((x + i) as f32, (z + j) as f32);
                    faces.push([x, terrain.height(x, z), z]);
                }
            }
        }
        faces
    }

    fn demands(&self, x: f32, kg: f32) -> Result<(f64, bool)> {
        let capacity_pa = Material::from_id(1).ok_or("stone")?.capacity_pa;
        let beds = self.seats.map(|[x, z, area]| Seat {
            point: Vector3f::new(x, 23.25, z),
            area,
            capacity_pa,
        });
        let [deck, rails] = self.loads.map(|[x, z, kg]| Load {
            point: Vector3f::new(x, 28., z),
            kg,
        });
        let truck = Load {
            kg,
            point: Vector3f::new(x, 29.12, -60.),
        };
        let load = span_response(beds, &[deck, rails, truck])?;
        Ok((
            load.pressure_pa[1],
            load.overloaded == [false, true] && load.unbalanced_nm > 0.,
        ))
    }

    fn release(&self, server: &mut Server, x: f32) -> Result<()> {
        let tick = server.tick();
        let key = |id| Key { id, generation: 1 };
        let mut bodies = Vec::new();
        for (i, section) in self.sections.iter().enumerate() {
            let mut body = Body::cuboid(
                key(i as u64 + 1),
                tick,
                section.position,
                [1.; 3],
                section.mass,
            );
            let shapes = &mut body.members[0].shapes;
            shapes[0] = Shape::Hull(section.hull.clone());
            shapes.extend(section.rails.iter().map(|b| Shape::Box {
                center: b.center,
                half: b.half,
            }));
            fit_compound_mass(&mut body)?;
            bodies.push(body);
        }
        let mut cart = Body::cuboid(key(19), tick, [x, 29.12, -60.], self.cart, CART);
        cart.linear[0] = 8.5 / 3.;
        bodies.push(cart);
        server.replace_terrain(1, 1, [0.; 3], self.ground())?;
        server.replace(&[], bodies)
    }
}

pub struct Session {
    pub server: Server,
    world: u32,
    bridge: Bridge,
    released: Option<u64>,
    pressure: f64,
    cart_x: f32,
}

impl Session {
    pub fn new(world: u32) -> Result<Self> {
        let mut server = Server::new(64, 1)?;
        server.enable_damage();
        let mut s = Self {
            server,
            world,
            bridge: serde_json::from_slice(GEOMETRY)?,
            released: None,
            pressure: 0.,
            cart_x: 0.,
        };
        s.evaluate()?;
        Ok(s)
    }

    fn evaluate(&mut self) -> Result<()> {
        if self.released.is_some() {
            return Ok(());
        }
        let tick = self.server.tick();
        self.cart_x = -89.25 + (tick.saturating_sub(24).min(180) as f32 * 8.5 / 180.);
        let (pressure, failed) = self.bridge.demands(self.cart_x, CART)?;
        self.pressure = pressure;
        if failed {
            self.bridge.release(&mut self.server, self.cart_x)?;
            self.released = Some(tick);
        }
        Ok(())
    }

    pub fn step(&mut self) -> Result<()> {
        self.server.step()?;
        self.evaluate()
    }

    fn payload(&self) -> Value {
        json!({"world":self.world,"geometry":crc32c(GEOMETRY),"cargo_kg":CART,
               "released":self.released,"cart_x":self.cart_x,"pressure":self.pressure})
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let name = match (self.server.tick(), self.released) {
            (BASE, None) => "base.jolt",
            (SAVE, Some(_)) => "fall.jolt",
            _ => return Err("invalid checkpoint boundary".into()),
        };
        self.server.save(&dir.join(name), &self.payload())
    }

    pub fn recover(dir: &Path, world: u32, cold: bool) -> Result<Self> {
        let target = Checkpoint::read(&dir.join("fall.jolt"))?;
        let (server, base) = Server::load(&dir.join("base.jolt"), 1)?;
        let mut s = Self {
            server,
            world,
            bridge: serde_json::from_slice(GEOMETRY)?,
            released: None,
            pressure: 0.,
            cart_x: 0.,
        };
        if s.server.tick() != BASE
            || s.server.terrain_count() != 0
            || !s.server.states()?.is_empty()
        {
            return Err("invalid replay base".into());
        }
        s.evaluate()?;
        if base != s.payload() || s.released.is_some() {
            return Err("wrong bridge world or inputs".into());
        }
        if cold {
            let (server, data) = target.restore(1)?;
            if server.tick() != SAVE
                || data["world"] != world
                || data["geometry"] != crc32c(GEOMETRY)
            {
                return Err("invalid cold control".into());
            }
            s.server = server;
            s.released = Some(serde_json::from_value(data["released"].clone())?);
            s.pressure = serde_json::from_value(data["pressure"].clone())?;
            s.cart_x = serde_json::from_value(data["cart_x"].clone())?;
            return Ok(s);
        }
        target.replay_verified(
            s,
            SAVE,
            SAVE - BASE,
            |w| &w.server,
            |w, _| w.step(),
            |w| Ok(w.payload()),
        )
    }

    pub fn frame(&self) -> Result<Vec<u8>> {
        let mut frame = self.payload();
        frame["tick"] = json!(self.server.tick());
        frame["bodies"] = serde_json::to_value(self.server.states()?)?;
        frame["contacts"] = serde_json::to_value(self.server.contacts().collect::<Vec<_>>())?;
        frame["damage"] = serde_json::to_value(self.server.damage().collect::<Vec<_>>())?;
        Ok(serde_json::to_vec(&frame)?)
    }
}
