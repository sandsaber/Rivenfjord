//! Dormant lots have no Jolt objects. A moving host brings nearby lots into
//! the castle world. Only a measured contact can release the wall panels.
use super::*;
use std::collections::HashMap;
use voxel_core::streams::region::checksum::crc32c;

const PLAN: &str = include_str!("town_sites.json");
const LIFE: u64 = 210;
const MAX_HOT: usize = 24;
const MAX_LIVE: usize = 8;

pub fn layout_crc() -> u32 {
    crc32c(PLAN.trim().as_bytes())
}

struct Site {
    origin: Vec3,
    yaw: Quat,
    w: f32,
    d: f32,
    rise: f32,
    floors: usize,
}

struct Panel {
    center: Vec3,
    rotation: Quat,
    half: Vec3,
}
impl Site {
    fn plan() -> Result<Vec<Self>> {
        let data: Vec<i32> = serde_json::from_str(PLAN)?;
        if data.len() != 126 * 5 {
            return Err("invalid harbour plan".into());
        }
        Ok(data
            .chunks_exact(5)
            .map(|p| {
                let k = p[4];
                Self {
                    origin: Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32) * 0.01,
                    yaw: Quat::from_rotation_y(
                        (p[3] as f32 / 157.).round() * std::f32::consts::FRAC_PI_2,
                    ),
                    w: 2.45 + 0.18 * (k % 4) as f32,
                    d: 2.8 + 0.17 * (k % 3) as f32,
                    rise: 2.3 + 0.28 * (k % 5) as f32,
                    floors: 2 + usize::from(k % 3 == 1),
                }
            })
            .collect())
    }

    fn height(&self) -> f32 {
        self.floors as f32 * 2.35 + 0.3
    }

    // Local +Z faces the street. Four walls per floor, then the two slopes.
    fn panels(&self) -> Vec<Panel> {
        let mut out = Vec::new();
        for level in 0..self.floors {
            let y = 0.3 + (level as f32 + 0.5) * 2.35;
            for side in [-1., 1.] {
                out.push(Panel {
                    center: Vec3::new(0., y, side * (self.d - 0.16)),
                    rotation: Quat::IDENTITY,
                    half: Vec3::new(self.w, 1.16, 0.15),
                });
                out.push(Panel {
                    center: Vec3::new(side * (self.w - 0.16), y, 0.),
                    rotation: Quat::IDENTITY,
                    half: Vec3::new(0.15, 1.16, self.d - 0.33),
                });
            }
        }
        let run = self.w + 0.32;
        for side in [-1., 1.] {
            out.push(Panel {
                center: Vec3::new(side * run * 0.5, self.height() + self.rise * 0.5, 0.),
                rotation: Quat::from_rotation_z(-side * self.rise.atan2(run)),
                half: Vec3::new(run.hypot(self.rise) * 0.5 - 0.13, 0.14, self.d + 0.39),
            });
        }
        out
    }

    fn proxy(&self, world: &mut PhysicsWorld) -> Result<BodyId> {
        let h = self.height() * 0.5;
        let mut parts = self.panels().split_off(self.floors * 4);
        parts.push(Panel {
            center: Vec3::Y * h,
            rotation: Quat::IDENTITY,
            half: Vec3::new(self.w, h, self.d),
        });
        let boxes = parts
            .iter()
            .map(|p| Shape::new_box(p.half.to_array().into()))
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let children: Vec<_> = parts
            .iter()
            .zip(&boxes)
            .map(|(p, shape)| CompoundChild {
                shape,
                position: p.center.to_array().into(),
                rotation: p.rotation.to_array().into(),
                user_data: 0,
            })
            .collect();
        Ok(world.create_body(
            &Shape::new_compound(&children)?,
            &BodySettings::new_static()
                .position(self.origin.to_array().into())
                .rotation(self.yaw.to_array().into()),
        )?)
    }
}

#[derive(Clone, Serialize, Deserialize)]
struct Piece {
    position: Point,
    rotation: [f32; 4],
    linear: Point,
    angular: Point,
    #[serde(skip)]
    handle: Option<BodyId>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Ruin {
    tick: u64,
    member: u64,
    pieces: Vec<Piece>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TownSave {
    hot: Vec<usize>,
    layout: u32,
    ruins: BTreeMap<usize, Ruin>,
}

struct Lot {
    deck: BodyId,
    house: Option<BodyId>,
}
pub(super) struct Strike {
    pub member: u64,
    pub speed: f32,
    pub impulse: f32,
    pub point: Vec3,
    pub velocity: Vec3,
}

pub struct Town {
    sites: Vec<Site>,
    hot: BTreeMap<usize, Lot>,
    // Only the intact shell can break. Decks and loose panels are filtered
    // out of the castle's persistent structural contact ledger as well.
    handles: HashMap<BodyId, Option<usize>>,
    strikes: BTreeMap<usize, Strike>,
    save: TownSave,
}

impl Town {
    pub fn new() -> Result<Self> {
        Ok(Self {
            sites: Site::plan()?,
            hot: BTreeMap::new(),
            handles: HashMap::new(),
            strikes: BTreeMap::new(),
            save: TownSave {
                layout: layout_crc(),
                hot: Vec::new(),
                ruins: BTreeMap::new(),
            },
        })
    }
    pub fn snapshot(&self) -> TownSave {
        let mut save = self.save.clone();
        save.hot = self.hot.keys().copied().collect();
        save
    }
    pub fn broken(&self) -> usize {
        self.save.ruins.len()
    }
    fn live(&self, tick: u64) -> usize {
        self.save
            .ruins
            .values()
            .filter(|r| tick < r.tick + LIFE)
            .count()
    }

    pub fn restore(server: &mut Server, save: TownSave) -> Result<Self> {
        let mut town = Self::new()?;
        if save.layout != layout_crc() {
            return Err("stale town layout".into());
        }
        town.save = save;
        let hot = std::mem::take(&mut town.save.hot);
        if hot.len() > MAX_HOT
            || hot.iter().any(|&i| i >= town.sites.len())
            || hot.windows(2).any(|p| p[0] >= p[1])
        {
            return Err("invalid active lots".into());
        }
        for (&i, r) in &town.save.ruins {
            let site = town.sites.get(i).ok_or("unknown lot")?;
            if r.tick == 0
                || r.tick > server.tick
                || !server.members.contains_key(&r.member)
                || r.pieces.len() != 4 * site.floors + 2
                || r.pieces.iter().any(|p| {
                    !Vec3::from(p.position).is_finite()
                        || !Vec3::from(p.linear).is_finite()
                        || !Vec3::from(p.angular).is_finite()
                        || !Quat::from_array(p.rotation).is_normalized()
                })
            {
                return Err("invalid town rubble".into());
            }
        }
        if town.live(server.tick) > MAX_LIVE {
            return Err("too many live ruins".into());
        }
        for i in hot {
            town.arm(&mut server.world, i)?;
        }
        for i in 0..town.sites.len() {
            if town
                .save
                .ruins
                .get(&i)
                .is_some_and(|r| server.tick < r.tick + LIFE)
            {
                if !town.hot.contains_key(&i) {
                    return Err("unarmed rubble".into());
                }
                town.spawn(&mut server.world, i)?;
            }
        }
        Ok(town)
    }

    fn arm(&mut self, world: &mut PhysicsWorld, i: usize) -> Result<()> {
        if self.hot.contains_key(&i) {
            return Ok(());
        }
        let site = &self.sites[i];
        // The long wharves are eleven metres wide, with lots every eight metres.
        let width = if site.origin.x >= -20. && site.origin.z >= -66. && site.origin.z <= -42. {
            5.5
        } else {
            4.
        };
        let deck = world.create_body(
            &Shape::new_box([width, 3., 4.].into())?,
            &BodySettings::new_static().position((site.origin - Vec3::Y * 3.).to_array().into()),
        )?;
        self.handles.insert(deck, None);
        let mut house = None;
        if !self.save.ruins.contains_key(&i) {
            let id = site.proxy(world)?;
            self.handles.insert(id, Some(i));
            house = Some(id);
        }
        self.hot.insert(i, Lot { deck, house });
        Ok(())
    }

    pub(super) fn prepare(&mut self, server: &mut Server, prior: &[State]) -> Result<()> {
        let mut near = BTreeMap::new();
        for (body, state) in server.bodies.values().zip(prior) {
            let v = Vec3::from(state.linear);
            let q = Quat::from_array(state.rotation);
            let (lo, hi) = body.compound.local_bounds();
            let lo = Vec3::from(<Point>::from(lo));
            let hi = Vec3::from(<Point>::from(hi));
            let half = (hi - lo) * 0.5;
            let spin = Vec3::from(state.angular).length() * half.length();
            // Slow or sleeping bodies retain existing supports, but cannot wake a district.
            let moving = !state.sleeping && v.length() + spin >= 0.7;
            // Compound bounds are relative to the shape's natural mass centre.
            // State.position is the host origin, even after a split.
            let local = Vec3::from(<Point>::from(body.compound.center_of_mass())) + (lo + hi) * 0.5;
            let center = Vec3::from(state.position) + q * local;
            let extent =
                glam::Mat3::from_quat(q).abs() * half + (v.abs() + Vec3::splat(spin)) / HZ as f32;
            for (i, s) in self.sites.iter().enumerate() {
                let delta = (s.origin + Vec3::Y * 5. - center).abs() - extent;
                if (moving || self.hot.contains_key(&i)) && delta.cmple(Vec3::new(6., 7., 5.)).all()
                {
                    let distance = delta.max(Vec3::ZERO).length_squared();
                    let entry = near.entry(i).or_insert(distance);
                    *entry = entry.min(distance);
                }
            }
        }
        for (&i, r) in &self.save.ruins {
            if server.tick < r.tick + LIFE {
                near.insert(i, -1.);
            }
        }
        let mut order: Vec<_> = near.into_iter().collect();
        order.sort_by(|a, b| a.1.total_cmp(&b.1));
        order.truncate(MAX_HOT);
        let obsolete: Vec<_> = self
            .hot
            .keys()
            .filter(|&&i| !order.iter().any(|p| p.0 == i))
            .copied()
            .collect();
        for i in obsolete {
            let lot = self.hot.remove(&i).ok_or("missing hot lot")?;
            for id in lot.house.into_iter().chain([lot.deck]) {
                self.handles.remove(&id);
                server.world.remove_body(id)?;
            }
        }
        for (i, _) in order {
            self.arm(&mut server.world, i)?;
        }
        Ok(())
    }

    pub(super) fn lookup(&self, id: BodyId) -> Option<Option<usize>> {
        self.handles.get(&id).copied()
    }
    pub(super) fn hit(&mut self, i: usize, hit: Strike) {
        if hit.speed > 1.5
            && hit.impulse > 1000.
            && self
                .strikes
                .get(&i)
                .is_none_or(|old| old.impulse < hit.impulse)
        {
            self.strikes.insert(i, hit);
        }
    }

    fn spawn(&mut self, world: &mut PhysicsWorld, i: usize) -> Result<()> {
        let ruin = self.save.ruins.get_mut(&i).ok_or("missing ruin")?;
        for (piece, p) in ruin.pieces.iter_mut().zip(self.sites[i].panels()) {
            let settings = BodySettings::new_dynamic()
                .position(piece.position.into())
                .rotation(piece.rotation.into())
                .linear_velocity(piece.linear.into())
                .angular_velocity(piece.angular.into())
                .mass(p.half.element_product() * 8. * 475.)
                .friction(0.68)
                .angular_damping(0.55);
            let id = world.create_body(&Shape::new_box(p.half.to_array().into())?, &settings)?;
            piece.handle = Some(id);
            self.handles.insert(id, None);
        }
        Ok(())
    }

    pub(super) fn finish(&mut self, world: &mut PhysicsWorld, tick: u64) -> Result<()> {
        for (&i, r) in &mut self.save.ruins {
            if tick > r.tick + LIFE {
                continue;
            }
            for p in &mut r.pieces {
                let id = p.handle.ok_or("lost panel")?;
                let body = world.body(id)?;
                p.position = body.position().into();
                p.rotation = body.rotation().into();
                p.linear = body.linear_velocity().into();
                p.angular = body.angular_velocity().into();
                if tick == r.tick + LIFE {
                    world.remove_body(id)?;
                    self.handles.remove(&id);
                    p.handle = None;
                }
            }
            if tick == r.tick + LIFE {
                println!("SETTLED tick={tick} lot={i}");
            }
        }
        for (i, hit) in std::mem::take(&mut self.strikes) {
            if self.live(tick) >= MAX_LIVE {
                break;
            }
            let lot = self.hot.get_mut(&i).ok_or("cold impact")?;
            let id = lot.house.take().ok_or("repeated impact")?;
            world.remove_body(id)?;
            self.handles.remove(&id);
            let s = &self.sites[i];
            let pieces = s
                .panels()
                .iter()
                .map(|panel| {
                    let center = s.origin + s.yaw * panel.center;
                    let arm = center - hit.point;
                    let outward = (arm * Vec3::new(1., 0., 1.)).normalize_or_zero();
                    let kick = hit.speed.min(20.) * 0.25;
                    Piece {
                        position: center.to_array(),
                        rotation: (s.yaw * panel.rotation).to_array(),
                        linear: (hit.velocity.clamp_length_max(20.) * 0.22 + outward * kick)
                            .to_array(),
                        angular: (arm
                            .normalize_or_zero()
                            .cross(hit.velocity.normalize_or_zero())
                            * kick)
                            .to_array(),
                        handle: None,
                    }
                })
                .collect();
            println!(
                "BREAK tick={tick} lot={i} member={} speed={:.2} impulse={:.1}",
                hit.member, hit.speed, hit.impulse
            );
            self.save.ruins.insert(
                i,
                Ruin {
                    tick,
                    member: hit.member,
                    pieces,
                },
            );
            self.spawn(world, i)?;
        }
        Ok(())
    }

    pub fn wire(&self, tick: u64) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend((tick as u32).to_le_bytes());
        out.extend([
            self.hot.len() as u8,
            self.live(tick) as u8,
            self.broken() as u8,
        ]);
        for (&i, r) in &self.save.ruins {
            out.extend([i as u8, r.pieces.len() as u8]);
            out.extend((r.tick as u32).to_le_bytes());
            for p in &r.pieces {
                for f in p.position.into_iter().chain(p.rotation) {
                    out.extend(f.to_le_bytes());
                }
            }
        }
        out
    }
}
