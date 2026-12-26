//! Dormant lots have no Jolt objects. A moving host brings nearby lots into
//! the castle world. Only a measured contact can release the wall panels.
use super::*;
// Reconstructing solver contacts must not emit a second live event.
macro_rules! report {
    ($town:expr, $($args:tt)*) => {
        if !$town.replaying { println!($($args)*); }
    };
}

mod rooms;
mod support;
use std::collections::HashMap;
use support::{Repeat, SupportEdit};
use voxel_core::streams::region::checksum::crc32c;

const PLAN: &str = include_str!("town_sites.json");
const LIFE: u64 = 210;
// The district benchmark removes the remaining pier after the first impact.
const CUT_DELAY: u64 = 105;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) struct PanelKey {
    lot: usize,
    index: usize,
}

#[derive(Clone, Copy)]
pub(super) enum Collider {
    Deck,
    House(usize),
    Piece(PanelKey),
}

#[derive(Clone)]
struct Panel {
    center: Vec3,
    rotation: Quat,
    half: Vec3,
}
impl Panel {
    fn mass(&self) -> f32 {
        self.half.element_product() * 8. * 475.
    }
}
impl Site {
    fn wall_mass(&self, index: usize) -> f32 {
        if index >= 4 * self.floors {
            return 0.;
        }
        let span = if index.is_multiple_of(2) {
            self.w
        } else {
            self.d - 0.33
        };
        Vec3::new(span, 1.16, 0.15).element_product() * 8. * 475.
    }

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

    fn deck_width(&self) -> f32 {
        // The long wharves are eleven metres wide, with lots every eight metres.
        if self.origin.x >= -20. && self.origin.z >= -66. && self.origin.z <= -42. {
            5.5
        } else {
            4.
        }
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

    // Three walls per storey and a roof slope share one bearing.
    // Keep each room contiguous so the wire order also identifies its pier.
    fn sections(&self, split: bool) -> Vec<Panel> {
        let mut panels = self.panels();
        if !split {
            return panels;
        }
        let roofs = panels.split_off(4 * self.floors);
        let mut out = Vec::new();
        for (side, roof) in roofs.into_iter().enumerate() {
            for storey in panels.chunks_exact(4) {
                for index in [0, 2, 1 + side * 2] {
                    let mut panel = storey[index].clone();
                    if index != 1 + side * 2 {
                        panel.half.x *= 0.5;
                        panel.center.x = if side == 0 {
                            -panel.half.x
                        } else {
                            panel.half.x
                        };
                    }
                    out.push(panel);
                }
            }
            out.push(roof);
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
    #[serde(default)]
    resting: bool,
    #[serde(skip)]
    handle: Option<BodyId>,
}

#[derive(Clone, Serialize, Deserialize)]
struct Ruin {
    #[serde(default)]
    room: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent: Option<PanelKey>,
    #[serde(default)]
    bearing: u8,
    #[serde(default)]
    retired: bool,
    tick: u64,
    member: u64,
    pieces: Vec<Piece>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct TownSave {
    #[serde(default)]
    chain: bool,
    #[serde(default)]
    district: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    edit: Option<SupportEdit>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    repeat: Option<Repeat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rooms: Option<rooms::Rooms>,
    hot: Vec<usize>,
    layout: u32,
    ruins: BTreeMap<usize, Ruin>,
}

impl TownSave {
    pub fn migrate_timed_sections(&mut self, tick: u64) {
        for r in self.ruins.values_mut() {
            if tick.saturating_sub(r.tick) >= LIFE + if r.parent.is_some() { CUT_DELAY } else { 0 }
            {
                r.retired = true;
                for p in &mut r.pieces {
                    p.resting = true;
                    p.linear = [0.; 3];
                    p.angular = [0.; 3];
                }
            }
        }
    }
}

impl Ruin {
    fn end(&self, district: bool) -> u64 {
        if district {
            u64::MAX
        } else {
            self.tick + LIFE
        }
    }
}

fn held(bearing: u8, index: usize, count: usize) -> bool {
    bearing & (1 << (index / (count / 2))) != 0
}

struct Lot {
    deck: Option<BodyId>,
    house: Option<BodyId>,
}
pub(super) struct Strike {
    pub parent: Option<PanelKey>,
    pub member: u64,
    pub speed: f32,
    pub impulse: f32,
    pub point: Vec3,
    pub velocity: Vec3,
}

impl Strike {
    fn rank(&self, old: &Self) -> std::cmp::Ordering {
        self.parent
            .is_none()
            .cmp(&old.parent.is_none())
            .then(self.impulse.total_cmp(&old.impulse))
            .then(old.parent.cmp(&self.parent))
    }
}

pub struct Town {
    replaying: bool,
    sites: Vec<Site>,
    hot: BTreeMap<usize, Lot>,
    // Only the intact shell can break. Decks and loose panels are filtered
    // out of the castle's persistent structural contact ledger as well.
    handles: HashMap<BodyId, Collider>,
    strikes: BTreeMap<usize, Strike>,
    save: TownSave,
}

impl Town {
    pub fn set_replaying(&mut self, replaying: bool) {
        self.replaying = replaying;
    }

    pub fn new() -> Result<Self> {
        Ok(Self {
            sites: Site::plan()?,
            replaying: false,
            hot: BTreeMap::new(),
            handles: HashMap::new(),
            strikes: BTreeMap::new(),
            save: TownSave {
                chain: false,
                district: false,
                edit: None,
                repeat: None,
                rooms: None,
                layout: layout_crc(),
                hot: Vec::new(),
                ruins: BTreeMap::new(),
            },
        })
    }
    pub fn chain() -> Result<Self> {
        let mut town = Self::new()?;
        town.save.chain = true;
        Ok(town)
    }
    pub fn district() -> Result<Self> {
        let mut town = Self::chain()?;
        town.save.district = true;
        Ok(town)
    }
    pub fn has_sections(&self) -> bool {
        self.save.district
    }
    pub fn changes(&self) -> usize {
        self.broken()
            + self
                .save
                .ruins
                .values()
                .filter(|r| r.room)
                .map(|r| 4 - r.bearing.count_ones() as usize)
                .sum::<usize>()
            + self.applied_cuts()
            + usize::from(self.save.edit.is_some_and(|e| e.applied))
            + self
                .save
                .ruins
                .values()
                .filter(|r| self.save.district && r.parent.is_some() && r.bearing == 0)
                .count()
    }
    pub fn chains_enabled(&self) -> bool {
        self.save.chain
    }
    pub fn snapshot(&self) -> TownSave {
        let mut save = self.save.clone();
        // Native IDs belong to one PhysicsWorld, even on an in-memory restore.
        for ruin in save.ruins.values_mut() {
            for piece in &mut ruin.pieces {
                piece.handle = None;
            }
        }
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
            .filter(|r| !r.retired && tick < r.end(self.save.district))
            .count()
    }

    pub fn restore(server: &mut Server, save: TownSave) -> Result<Self> {
        let mut town = Self::new()?;
        if save.layout != layout_crc() || (save.district && !save.chain) {
            return Err("stale town layout".into());
        }
        town.save = save;
        town.validate_cuts(server.tick)?;
        town.validate_rooms()?;
        if let Some(edit) = town.save.edit {
            if !town.has_sections()
                || edit.lot >= town.sites.len()
                || edit.tick == 0
                || (edit.applied
                    && (edit.tick > server.tick || !town.save.ruins.contains_key(&edit.lot)))
            {
                return Err("invalid support edit".into());
            }
        }
        let hot = std::mem::take(&mut town.save.hot);
        if hot.len() > MAX_HOT
            || hot.iter().any(|&i| i >= town.sites.len())
            || hot.windows(2).any(|p| p[0] >= p[1])
        {
            return Err("invalid active lots".into());
        }
        let mut spent = HashSet::new();
        for (&i, r) in &town.save.ruins {
            let site = town.sites.get(i).ok_or("unknown lot")?;
            if let Some(key) = r.parent {
                let source = town.save.ruins.get(&key.lot).ok_or("missing source lot")?;
                if !town.save.chain
                    || source.room
                    || source.parent.is_some()
                    || source.member != r.member
                    || source.tick >= r.tick
                    || r.tick - source.tick > LIFE
                    || key.lot >= town.sites.len()
                    || !town.neighbors(key.lot, i)
                    || town.sites[key.lot].wall_mass(key.index) < 1200.
                    || !spent.insert(key.lot)
                {
                    return Err("invalid panel source".into());
                }
            }
            let split = town.save.district && r.parent.is_some();
            let panels = site.sections(split);
            let partial = split && server.tick.saturating_sub(r.tick) < CUT_DELAY;
            if r.retired && (!town.save.district || partial || server.tick <= r.tick) {
                return Err("invalid retired lot".into());
            }
            if r.room {
                town.validate_room(i, r)?;
            } else if (partial && !matches!(r.bearing, 1 | 2)) || (!partial && r.bearing != 0) {
                return Err("invalid harbour bearing".into());
            }
            if r.tick == 0
                || r.tick > server.tick
                || (!r.room
                    && (!server.members.contains_key(&r.member) || r.pieces.len() != panels.len()))
                || r.pieces.iter().any(|p| {
                    (p.resting
                        && (!town.save.district || p.linear != [0.; 3] || p.angular != [0.; 3]))
                        || (r.retired && !p.resting)
                        || !Vec3::from(p.position).is_finite()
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
                .is_some_and(|r| !r.retired && server.tick < r.end(town.save.district))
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
        let deck = self.make_deck(world, i)?;
        let site = &self.sites[i];
        let mut house = None;
        if !self.save.ruins.contains_key(&i) {
            let id = site.proxy(world)?;
            self.handles.insert(id, Collider::House(i));
            house = Some(id);
        }
        self.hot.insert(i, Lot { deck, house });
        if (self.save.edit.is_some() || self.save.repeat.is_some() || self.save.rooms.is_some())
            && self.save.ruins.get(&i).is_some_and(|r| r.retired)
        {
            self.spawn(world, i)?;
        }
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
            if !r.retired && server.tick < r.end(self.save.district) {
                near.insert(i, -1.);
                if self.save.chain
                    && !r.room
                    && server.tick < r.tick + LIFE
                    && r.parent.is_none()
                    && !self.spent(i)
                {
                    for j in 0..self.sites.len() {
                        if self.neighbors(i, j) && !self.save.ruins.contains_key(&j) {
                            near.entry(j).or_insert(1.);
                        }
                    }
                }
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
            if let Some(ruin) = self.save.ruins.get_mut(&i) {
                for piece in &mut ruin.pieces {
                    if let Some(id) = piece.handle.take() {
                        self.handles.remove(&id);
                        server.world.remove_body(id)?;
                    }
                }
            }
            for id in lot.house.into_iter().chain(lot.deck) {
                self.handles.remove(&id);
                server.world.remove_body(id)?;
            }
        }
        for (i, _) in order {
            self.arm(&mut server.world, i)?;
        }
        Ok(())
    }

    pub(super) fn lookup(&self, id: BodyId) -> Option<Collider> {
        self.handles.get(&id).copied()
    }

    pub(super) fn panel_hit(
        &mut self,
        lot: usize,
        source: PanelKey,
        point: Vec3,
        normal: Vec3,
        impulse: f32,
    ) {
        if !self.save.chain || !self.neighbors(source.lot, lot) {
            return;
        }
        let ruin = &self.save.ruins[&source.lot];
        if ruin.parent.is_some() || self.spent(source.lot) {
            return;
        }
        let panel = &ruin.pieces[source.index];
        // Use the pre-step point velocity, including the angular contribution.
        let velocity = Vec3::from(panel.linear)
            + Vec3::from(panel.angular).cross(point - Vec3::from(panel.position));
        self.hit(
            lot,
            Strike {
                member: ruin.member,
                parent: Some(source),
                speed: velocity.dot(normal),
                impulse,
                point,
                velocity,
            },
        );
    }

    fn spent(&self, lot: usize) -> bool {
        self.save
            .ruins
            .values()
            .any(|r| r.parent.is_some_and(|p| p.lot == lot))
    }

    fn neighbors(&self, a: usize, b: usize) -> bool {
        a != b && self.sites[a].origin.distance_squared(self.sites[b].origin) <= 10. * 10.
    }

    pub(super) fn hit(&mut self, i: usize, hit: Strike) {
        if !hit.speed.is_finite() || !hit.impulse.is_finite() {
            return;
        }
        if let Some(key) = hit.parent {
            if hit.speed <= 3.5
                || hit.impulse <= 2000.
                || self.sites[key.lot].wall_mass(key.index) < 1200.
            {
                return;
            }
        } else if hit.speed <= 1.5 || hit.impulse <= 1000. {
            return;
        }
        // Direct hits take precedence, then rank by impulse and stable panel ID.
        if self.strikes.get(&i).is_none_or(|old| hit.rank(old).is_gt()) {
            self.strikes.insert(i, hit);
        }
    }

    fn spawn(&mut self, world: &mut PhysicsWorld, i: usize) -> Result<()> {
        if self.save.ruins.get(&i).is_some_and(|r| r.room) {
            return self.spawn_room(world, i);
        }
        let ruin = self.save.ruins.get_mut(&i).ok_or("missing ruin")?;
        let count = ruin.pieces.len();
        for (index, (piece, p)) in ruin
            .pieces
            .iter_mut()
            .zip(self.sites[i].sections(self.save.district && ruin.parent.is_some()))
            .enumerate()
        {
            if piece.handle.is_some() {
                continue;
            }
            let settings = if piece.resting || held(ruin.bearing, index, count) {
                BodySettings::new_static()
                    .position(piece.position.into())
                    .rotation(piece.rotation.into())
            } else {
                BodySettings::new_dynamic()
                    .position(piece.position.into())
                    .rotation(piece.rotation.into())
                    .linear_velocity(piece.linear.into())
                    .angular_velocity(piece.angular.into())
                    .mass(p.mass())
                    .friction(0.68)
                    .angular_damping(0.55)
            };
            let id = world.create_body(&Shape::new_box(p.half.to_array().into())?, &settings)?;
            piece.handle = Some(id);
            self.handles
                .insert(id, Collider::Piece(PanelKey { lot: i, index }));
        }
        Ok(())
    }

    pub(super) fn finish(&mut self, world: &mut PhysicsWorld, tick: u64) -> Result<()> {
        let mut cuts = Vec::new();
        for (&i, r) in &mut self.save.ruins {
            let end = r.end(self.save.district);
            if r.retired || tick > end {
                continue;
            }
            let mut asleep = self.save.district && (r.room || r.bearing == 0);
            let mut replace = false;
            let mut speed = 0_f32;
            let cut = !r.room && r.bearing != 0 && tick == r.tick + CUT_DELAY;
            let count = r.pieces.len();
            for (index, p) in r.pieces.iter_mut().enumerate() {
                if r.room && p.resting {
                    continue;
                }
                let id = p.handle.ok_or("lost panel")?;
                let body = world.body(id)?;
                p.position = body.position().into();
                p.rotation = body.rotation().into();
                p.linear = body.linear_velocity().into();
                p.angular = body.angular_velocity().into();
                // Replace a naturally sleeping panel with a fixed box. Its neighbours
                // retain collision until the last moving panel in the lot rests.
                let sleep = self.save.district
                    && !p.resting
                    && (r.room || !held(r.bearing, index, count))
                    && body.is_sleeping();
                if sleep {
                    p.resting = true;
                    replace = true;
                    p.linear = [0.; 3];
                    p.angular = [0.; 3];
                }
                asleep &= p.resting;
                speed = speed.max(Vec3::from(p.linear).length());
                let release = cut && held(r.bearing, index, count);
                if release {
                    // The pry acts only on the bottom course. Gravity takes the roof.
                    if index % (count / 2) < 3 {
                        let direction = if r.bearing == 1 { -1. } else { 1. };
                        p.linear = (self.sites[i].yaw * Vec3::X * direction * 3.).to_array();
                    }
                }
                if tick == end || release || sleep {
                    world.remove_body(id)?;
                    self.handles.remove(&id);
                    p.handle = None;
                }
            }
            if cut {
                report!(self, "CUT tick={tick} lot={i} bearing={}", r.bearing);
                r.bearing = 0;
                replace = true;
            }
            if replace
                && (!asleep || self.save.edit.is_some() || self.save.repeat.is_some() || r.room)
            {
                cuts.push(i);
            }
            if asleep || tick == end {
                // In the support trial keep fixed collision until the lot leaves
                // the hot set. Rebuild those boxes when it returns.
                if asleep
                    && !r.room
                    && tick < end
                    && self.save.edit.is_none()
                    && self.save.repeat.is_none()
                {
                    for piece in &mut r.pieces {
                        let Some(id) = piece.handle.take() else {
                            continue;
                        };
                        world.remove_body(id)?;
                        self.handles.remove(&id);
                    }
                }
                r.retired = self.save.district;
                report!(
                    self,
                    "SETTLED tick={tick} lot={i} sleep={asleep} max_mps={speed:.2}"
                );
            }
        }
        for i in cuts {
            self.spawn(world, i)?;
        }
        if self.save.district && tick.is_multiple_of(60) {
            let pieces = self.save.ruins.values().flat_map(|r| &r.pieces);
            let resting = pieces.clone().filter(|p| p.resting).count();
            report!(
                self,
                "PANELS tick={tick} resting={resting} total={} live={}",
                pieces.count(),
                self.live(tick)
            );
        }
        let mut strikes: Vec<_> = std::mem::take(&mut self.strikes).into_iter().collect();
        if self.save.chain {
            strikes.sort_by(|a, b| b.1.rank(&a.1));
        }
        for (i, hit) in strikes {
            if hit
                .parent
                .is_some_and(|p| self.spent(p.lot) || tick > self.save.ruins[&p.lot].tick + LIFE)
            {
                continue;
            }
            if self.live(tick) >= MAX_LIVE {
                break;
            }
            let lot = self.hot.get_mut(&i).ok_or("cold impact")?;
            let id = lot.house.take().ok_or("repeated impact")?;
            world.remove_body(id)?;
            self.handles.remove(&id);
            let s = &self.sites[i];
            let split = self.save.district && hit.parent.is_some();
            let bearing = if !split {
                0
            } else if (s.yaw.inverse() * (hit.point - s.origin)).x < 0. {
                2
            } else {
                1
            };
            let panels = s.sections(split);
            let pieces = panels
                .iter()
                .enumerate()
                .map(|(index, panel)| {
                    let center = s.origin + s.yaw * panel.center;
                    let arm = center - hit.point;
                    let outward = (arm * Vec3::new(1., 0., 1.)).normalize_or_zero();
                    let kick = hit.speed.min(20.) * 0.25;
                    if held(bearing, index, panels.len()) {
                        return Piece {
                            position: center.to_array(),
                            rotation: (s.yaw * panel.rotation).to_array(),
                            linear: [0.; 3],
                            angular: [0.; 3],
                            resting: false,
                            handle: None,
                        };
                    }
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
                        resting: false,
                        handle: None,
                    }
                })
                .collect();
            report!(
                self,
                "BREAK tick={tick} lot={i} member={} speed={:.2} impulse={:.1}",
                hit.member,
                hit.speed,
                hit.impulse
            );
            if let Some(key) = hit.parent {
                report!(self, "CHAIN tick={tick} source={} panel={} target={i} mass={:.1} speed={:.2} impulse={:.1}",key.lot,key.index,self.sites[key.lot].wall_mass(key.index),hit.speed,hit.impulse);
            }
            self.save.ruins.insert(
                i,
                Ruin {
                    room: false,
                    tick,
                    member: hit.member,
                    parent: hit.parent,
                    bearing,
                    retired: false,
                    pieces,
                },
            );
            self.spawn(world, i)?;
        }
        self.apply_support_edit(world, tick)?;
        self.apply_walls(world, tick)?;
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
            if r.room {
                out.extend([254, u8::from(self.room_mode() == Some(true))]);
            } else if self.save.chain {
                out.extend(
                    r.parent
                        .map_or([255, 255], |key| [key.lot as u8, key.index as u8]),
                );
            }
            if self.save.district {
                out.push(
                    r.bearing
                        | (self.removed_mask(i) << 4)
                        | (u8::from(self.deck_removed(i)) << 6)
                        | (u8::from(r.retired) << 7),
                );
            }
            for p in &r.pieces {
                for f in p.position.into_iter().chain(p.rotation) {
                    out.extend(f.to_le_bytes());
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn strike(parent: Option<PanelKey>, speed: f32, impulse: f32) -> Strike {
        Strike {
            parent,
            member: 1,
            speed,
            impulse,
            point: Vec3::ZERO,
            velocity: Vec3::X * speed,
        }
    }

    #[test]
    fn crowded_quay_limits_live_lots_and_keeps_moving_panels() -> Result<()> {
        let mut town = Town::district()?;
        let mut server = Server::new(1, 1)?;
        for i in 0..MAX_HOT {
            town.arm(&mut server.world, i)?;
            town.hit(i, strike(None, 7., 10000.));
        }
        town.finish(&mut server.world, 1)?;
        assert_eq!(town.live(1), MAX_LIVE);
        town.finish(&mut server.world, 1 + LIFE)?;
        assert_eq!(town.live(1 + LIFE), MAX_LIVE);
        assert!(town
            .save
            .ruins
            .values()
            .all(|r| r.pieces.iter().all(|p| p.handle.is_some())));
        Ok(())
    }

    #[test]
    fn two_piers_share_no_panels_and_repair_restores_both() -> Result<()> {
        for site in Site::plan()? {
            let count = site.sections(true).len();
            let supported = |mask| (0..count).filter(|&i| held(mask, i, count)).count();
            assert_eq!(supported(3), count);
            assert_eq!(supported(1), count / 2);
            assert_eq!(supported(2), count / 2);
            assert_eq!(supported(0), 0);
            let intact: f32 = site.panels().iter().map(Panel::mass).sum();
            let split: f32 = site.sections(true).iter().map(Panel::mass).sum();
            assert!((intact - split).abs() < 0.01);
        }
        Ok(())
    }

    #[test]
    fn one_neighbor_only_and_no_grandchildren() -> Result<()> {
        let mut town = Town::chain()?;
        let mut server = Server::new(1, 1)?;
        for i in [107, 108, 109, 110] {
            town.arm(&mut server.world, i)?;
        }
        town.hit(109, strike(None, 7., 10000.));
        town.finish(&mut server.world, 1)?;
        let key = PanelKey { lot: 109, index: 7 };
        let piece = &mut town.save.ruins.get_mut(&109).unwrap().pieces[7];
        piece.linear = [5., 0., 0.];
        piece.angular = [0.; 3];
        town.panel_hit(107, key, Vec3::ZERO, Vec3::X, 5000.);
        town.panel_hit(108, key, Vec3::ZERO, -Vec3::X, 5000.);
        town.panel_hit(108, key, Vec3::ZERO, Vec3::X, 500.);
        assert!(town.strikes.is_empty());
        town.panel_hit(110, key, Vec3::ZERO, Vec3::X, 3000.);
        town.panel_hit(108, key, Vec3::ZERO, Vec3::X, 5000.);
        town.finish(&mut server.world, 2)?;
        assert_eq!(town.broken(), 2);
        assert_eq!(town.save.ruins[&108].parent, Some(key));
        town.panel_hit(110, key, Vec3::ZERO, Vec3::X, 5000.);
        town.panel_hit(
            107,
            PanelKey { lot: 108, index: 1 },
            Vec3::ZERO,
            Vec3::X,
            5000.,
        );
        assert!(town.strikes.is_empty());
        Ok(())
    }

    #[test]
    fn light_wall_and_roof_cannot_trigger_a_break_and_direct_wins() -> Result<()> {
        let mut town = Town::chain()?;
        let wall = Some(PanelKey { lot: 109, index: 7 });
        town.sites[109].d = 1.;
        town.hit(108, strike(wall, 12., 6000.));
        town.hit(
            108,
            strike(Some(PanelKey { lot: 109, index: 8 }), 12., 6000.),
        );
        assert!(town.strikes.is_empty());
        town.sites[109].d = 3.;
        town.hit(108, strike(wall, 12., 6000.));
        assert_eq!(town.strikes[&108].parent, wall);
        town.hit(108, strike(None, 4., 1200.));
        assert_eq!(town.strikes[&108].parent, None);
        Ok(())
    }
}
