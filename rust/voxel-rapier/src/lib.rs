//! Server-owned 60 Hz simulation. All input is trusted, local game data.
//! Keep handles private: only persistent member identities cross the boundary.
#![forbid(unsafe_code)]
use rapier3d::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
pub use voxel_core::destruction::rigid::{
    Body, Hit, Key, Member, Owner, Point, Quaternion, Shape, State,
};

pub mod terrain;

pub const HZ: u32 = 60;

struct Active {
    body: Body,
    handle: RigidBodyHandle,
}

/// Dynamic state only. Restore accepted terrain separately before stepping.
/// Generation counters outlive retirement. Solver handles and warm starts do not.
#[derive(Serialize, Deserialize)]
pub struct Checkpoint {
    tick: u64,
    bodies: Vec<Body>,
    generations: BTreeMap<u64, u32>,
    members: BTreeMap<u64, u32>,
    touching: BTreeSet<(Owner, Owner)>,
}

pub struct Server {
    world: PhysicsWorld,
    tick: u64,
    capacity: usize,
    active: BTreeMap<u64, Active>,
    generations: BTreeMap<u64, u32>,
    members: BTreeMap<u64, u32>,
    touching: BTreeSet<(Owner, Owner)>,
    terrain: HashMap<u64, (u64, Option<ColliderHandle>)>,
    owners: HashMap<ColliderHandle, Owner>,
}

fn pose(position: Point, rotation: Quaternion) -> Result<Pose, String> {
    let v = Vector::from(position);
    let q = Rotation::from_array(rotation);
    if !v.is_finite() || !q.is_finite() || (q.length_squared() - 1.).abs() > 0.001 {
        return Err("invalid pose".into());
    }
    Ok(Pose::from_parts(v, q.normalize()))
}

fn prepare(body: &Body) -> Result<(RigidBody, Vec<(Key, Collider)>), String> {
    let inertia = Vector::from(body.inertia);
    if !body.mass.is_finite()
        || body.mass <= 0.
        || !inertia.is_finite()
        || inertia.min_element() <= 0.
        || ![body.center, body.linear, body.angular]
            .into_iter()
            .all(|v| Vector::from(v).is_finite())
        || body.members.is_empty()
    {
        return Err("invalid body mass, velocity or members".into());
    }
    let rigid = RigidBodyBuilder::dynamic()
        .pose(pose(body.position, body.rotation)?)
        .additional_mass_properties(MassProperties::new(body.center.into(), body.mass, inertia))
        .linvel(body.linear.into())
        .angvel(body.angular.into())
        .linear_damping(0.12)
        .angular_damping(0.5)
        .ccd_enabled(body.ccd)
        .sleeping(body.sleeping)
        .build();
    let groups = InteractionGroups::new(
        Group::from_bits_retain(body.layer),
        Group::from_bits_retain(body.mask),
        InteractionTestMode::And,
    );
    let mut colliders = Vec::new();
    for member in &body.members {
        if member.shapes.is_empty() || member.material == 0 || member.samples == 0 {
            return Err("empty or untyped member".into());
        }
        let local = pose(member.offset, member.rotation)?;
        for shape in &member.shapes {
            let (builder, transform) = match shape {
                Shape::Box { center, half } => {
                    let h = Vector::from(*half);
                    if !h.is_finite() || h.min_element() <= 0. || !Vector::from(*center).is_finite()
                    {
                        return Err("invalid box".into());
                    }
                    (
                        ColliderBuilder::cuboid(h.x, h.y, h.z),
                        local * Pose::from_translation((*center).into()),
                    )
                }
                Shape::Hull(points) => {
                    let v: Vec<_> = points.iter().copied().map(Vector::from).collect();
                    if v.len() < 4 || v.iter().any(|p| !p.is_finite()) {
                        return Err("invalid hull".into());
                    }
                    (
                        ColliderBuilder::convex_hull(&v).ok_or("degenerate hull")?,
                        local,
                    )
                }
            };
            // The voxel field owns all mass, including samples outside an inset hull.
            colliders.push((
                member.key,
                builder
                    .position(transform)
                    .density(0.)
                    .friction(0.6)
                    .collision_groups(groups)
                    .build(),
            ));
        }
    }
    Ok((rigid, colliders))
}

impl Server {
    pub fn new(capacity: usize) -> Self {
        let mut world = PhysicsWorld::default();
        world.integration_parameters.dt = 1. / HZ as f32;
        // Limit penetration recovery at voxel seams. The default 3 m/s
        // launches light furniture wedged between heavy compound shapes.
        world
            .integration_parameters
            .normalized_max_corrective_velocity = 0.08;
        world.gravity = Vector::new(0., -9.8, 0.);
        Self {
            world,
            tick: 0,
            capacity,
            active: BTreeMap::new(),
            generations: BTreeMap::new(),
            members: BTreeMap::new(),
            touching: BTreeSet::new(),
            terrain: HashMap::new(),
            owners: HashMap::new(),
        }
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn terrain_count(&self) -> usize {
        self.terrain.values().filter(|v| v.1.is_some()).count()
    }
    pub fn collider_count(&self) -> usize {
        self.world.colliders.len()
    }

    /// Validate the complete change before detaching anything. The pool
    /// counts members, including those sharing a compound. No transient
    /// spare slots are required to replace a full group.
    pub fn replace(&mut self, remove: &[Key], add: Vec<Body>) -> Result<(), String> {
        let mut removed = HashSet::new();
        for &key in remove {
            if !removed.insert(key.id) || self.active.get(&key.id).is_none_or(|a| a.body.key != key)
            {
                return Err("stale or duplicate removal".into());
            }
        }
        let mut members = HashSet::new();
        for active in self
            .active
            .values()
            .filter(|a| !removed.contains(&a.body.key.id))
        {
            members.extend(active.body.members.iter().map(|m| m.key.id));
        }
        let mut staged = Vec::new();
        let mut ids = HashSet::new();
        for body in add {
            let key = body.key;
            if body.activation_tick != self.tick
                || !ids.insert(key.id)
                || (self.active.contains_key(&key.id) && !removed.contains(&key.id))
                || self
                    .generations
                    .get(&key.id)
                    .is_some_and(|&last| last >= key.generation)
            {
                return Err("wrong activation tick or stale body identity".into());
            }
            for member in &body.members {
                if self
                    .members
                    .get(&member.key.id)
                    .is_some_and(|&last| last >= member.key.generation)
                {
                    return Err("stale member generation".into());
                }
                if !members.insert(member.key.id) || members.len() > self.capacity {
                    return Err("duplicate member or capacity exceeded".into());
                }
            }
            let (rigid, shapes) = prepare(&body)?;
            staged.push((body, rigid, shapes));
        }
        for key in remove {
            if let Some(old) = self.active.remove(&key.id) {
                for handle in self.world.bodies[old.handle].colliders() {
                    self.owners.remove(handle);
                }
                self.world.remove_body(old.handle);
            }
        }
        for (body, rigid, shapes) in staged {
            let handle = self.world.insert_body(rigid);
            for (key, shape) in shapes {
                let collider = self.world.insert_collider(shape, Some(handle));
                self.owners.insert(collider, Owner::Member(key));
            }
            self.world.bodies[handle]
                .recompute_mass_properties_from_colliders(&self.world.colliders);
            for member in &body.members {
                self.members.insert(member.key.id, member.key.generation);
            }
            self.generations.insert(body.key.id, body.key.generation);
            self.active.insert(body.key.id, Active { body, handle });
        }
        Ok(())
    }

    /// Replace an accepted mesh in one operation. An empty revision still
    /// prevents a late publication from restoring excavated ground.
    pub fn replace_terrain(
        &mut self,
        id: u64,
        revision: u64,
        origin: Point,
        faces: Vec<Point>,
    ) -> Result<(), String> {
        if self.terrain.get(&id).is_some_and(|(r, _)| *r >= revision) {
            return Err("obsolete terrain revision".into());
        }
        let points: Vec<_> = faces.into_iter().map(Vector::from).collect();
        if !Vector::from(origin).is_finite()
            || points.iter().any(|v| !v.is_finite())
            || !points.len().is_multiple_of(3)
            || points.len() > u32::MAX as usize
        {
            return Err("invalid triangle data".into());
        }
        let next = if points.is_empty() {
            None
        } else {
            let indices = (0..points.len() as u32)
                .step_by(3)
                .map(|i| [i, i + 1, i + 2])
                .collect();
            let shape = ColliderBuilder::trimesh(points, indices)
                .map_err(|e| e.to_string())?
                .translation(origin.into())
                .friction(0.6)
                .collision_groups(InteractionGroups::new(
                    Group::GROUP_1,
                    Group::ALL,
                    InteractionTestMode::And,
                ));
            Some(shape)
        };
        self.remove_terrain(id);
        let handle = next.map(|shape| {
            let h = self.world.insert_collider(shape, None);
            self.owners.insert(h, Owner::Terrain { id, revision });
            h
        });
        self.terrain.insert(id, (revision, handle));
        Ok(())
    }

    /// An unload ends the revision namespace for this resident chunk.
    pub fn remove_terrain(&mut self, id: u64) -> bool {
        let Some((revision, handle)) = self.terrain.remove(&id) else {
            return false;
        };
        if let Some(h) = handle {
            let owner = Owner::Terrain { id, revision };
            self.touching.retain(|&(a, b)| a != owner && b != owner);
            self.owners.remove(&h);
            self.world.remove_collider(h);
        }
        true
    }

    pub fn state(&self, key: Key) -> Option<State> {
        let entry = self.active.get(&key.id).filter(|a| a.body.key == key)?;
        let b = &self.world.bodies[entry.handle];
        Some(State {
            key,
            tick: self.tick,
            position: b.translation().to_array(),
            rotation: b.rotation().to_array(),
            linear: b.linvel().to_array(),
            angular: b.angvel().to_array(),
            sleeping: b.is_sleeping(),
        })
    }

    pub fn states(&self) -> Vec<State> {
        self.active
            .values()
            .filter_map(|a| self.state(a.body.key))
            .collect()
    }

    pub fn checkpoint(&self) -> Checkpoint {
        let bodies = self
            .active
            .values()
            .map(|a| {
                let mut spec = a.body.clone();
                let b = &self.world.bodies[a.handle];
                spec.position = b.translation().to_array();
                spec.rotation = b.rotation().to_array();
                spec.linear = b.linvel().to_array();
                spec.angular = b.angvel().to_array();
                spec.sleeping = b.is_sleeping();
                spec
            })
            .collect();
        Checkpoint {
            tick: self.tick,
            bodies,
            generations: self.generations.clone(),
            members: self.members.clone(),
            touching: self.touching.clone(),
        }
    }

    pub fn restore(capacity: usize, saved: Checkpoint) -> Result<Self, String> {
        let mut server = Self::new(capacity);
        server.tick = saved.tick;
        let mut specs = saved.bodies;
        for body in &mut specs {
            if body.activation_tick > saved.tick
                || saved.generations.get(&body.key.id) != Some(&body.key.generation)
                || body
                    .members
                    .iter()
                    .any(|m| saved.members.get(&m.key.id) != Some(&m.key.generation))
            {
                return Err("inconsistent checkpoint".into());
            }
            // The new solver receives the saved pose at its current tick.
            body.activation_tick = saved.tick;
        }
        server.replace(&[], specs)?;
        server.generations = saved.generations;
        server.members = saved.members;
        server.touching = saved.touching;
        Ok(server)
    }

    /// Motion-only playback for hosts that never consume gameplay hits.
    /// Switching back to hit reporting starts fresh contact episodes.
    pub fn step_motion(&mut self) {
        self.world.step();
        self.tick += 1;
        self.touching.clear();
    }

    /// Take one fixed step. Capture pre-solve point velocities (including
    /// spin) before impulses change them. Fold all manifold and shape
    /// reports for an unordered pair of owners into one physical hit.
    pub fn step(&mut self) -> Vec<Hit> {
        let mut prior = HashMap::with_capacity(self.active.len());
        for a in self.active.values() {
            let b = &self.world.bodies[a.handle];
            prior.insert(a.handle, (b.center_of_mass(), b.linvel(), b.angvel()));
        }
        self.world.step();
        self.tick += 1;
        let mut hits: BTreeMap<(Owner, Owner), Hit> = BTreeMap::new();
        let mut touching = BTreeSet::new();
        for pair in self.world.narrow_phase.contact_pairs() {
            let (Some(&a), Some(&b)) = (
                self.owners.get(&pair.collider1),
                self.owners.get(&pair.collider2),
            ) else {
                continue;
            };
            let owners = (a.min(b), a.max(b));
            if !pair.has_any_active_contact() {
                continue;
            }
            if self.touching.contains(&owners) {
                touching.insert(owners);
                continue;
            }
            let first = &self.world.colliders[pair.collider1];
            let second = &self.world.colliders[pair.collider2];
            for m in pair.solver_manifolds() {
                let n = m.data.normal;
                for p in &m.points {
                    if p.data.impulse <= 0. {
                        continue;
                    }
                    let point =
                        (*first.position() * p.local_p1 + *second.position() * p.local_p2) * 0.5;
                    let velocity = |c: &Collider| {
                        c.parent()
                            .and_then(|h| prior.get(&h))
                            .map_or(Vector::ZERO, |&(center, linear, angular)| {
                                linear + angular.cross(point - center)
                            })
                    };
                    let speed = (velocity(first) - velocity(second)).dot(n);
                    if speed <= 0. {
                        continue;
                    }
                    let (a, b, normal) = if a < b { (a, b, n) } else { (b, a, -n) };
                    if hits
                        .get(&(a, b))
                        .is_some_and(|hit| hit.impulse >= p.data.impulse)
                    {
                        continue;
                    }
                    touching.insert(owners);
                    hits.insert(
                        (a, b),
                        Hit {
                            tick: self.tick,
                            a,
                            b,
                            point: point.to_array(),
                            normal: normal.to_array(),
                            closing_speed: speed,
                            impulse: p.data.impulse,
                        },
                    );
                }
            }
        }
        self.touching = touching;
        hits.into_values().collect()
    }
}
