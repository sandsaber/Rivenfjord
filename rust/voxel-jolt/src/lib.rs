//! Optional native Jolt adapter for trusted rigid snapshots. Jolt handles
//! stay in the server. Inputs use metres, kilograms and xyzw quaternions.
#![forbid(unsafe_code)]
mod checkpoint;
mod fracture;
mod impacts;
pub mod terrain;
pub mod town;
pub use checkpoint::{Checkpoint, StaticCheckpoint};
use glam::{Quat, Vec3};
pub use impacts::Damage;
use oxijolt::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use voxel_core::destruction::rigid::{Body, Key, Member, Point, Shape as Geometry, State};

pub const HZ: u32 = 60;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Active {
    handle: BodyId,
    spec: Body,
    // The centre-of-mass decorator hides compound child IDs. Keep the
    // undecorated shape for mapping contacts to persistent members.
    compound: Shape,
    shapes: usize,
}

#[derive(Clone, Serialize, Deserialize)]
struct Ground {
    revision: u64,
    origin: Point,
    faces: Vec<Point>,
    #[serde(skip)]
    handle: Option<BodyId>,
}

pub struct Server {
    world: PhysicsWorld,
    tick: u64,
    capacity: usize,
    bodies: BTreeMap<u64, Active>,
    generations: BTreeMap<u64, u32>,
    members: BTreeMap<u64, u32>,
    ground: BTreeMap<u64, Ground>,
    terrain_epoch: u64,
    impacts: impacts::Ledger,
    faulted: bool,
    dropped_triangles: usize,
}

fn cook_compound(members: &[Member]) -> Result<(Shape, usize)> {
    let mut parts = Vec::new();
    for (index, member) in members.iter().enumerate() {
        if member.shapes.is_empty() || member.samples == 0 || member.material == 0 {
            return Err("missing member geometry or material".into());
        }
        if !member.pitch.is_finite() || member.pitch <= 0. {
            return Err("invalid member sample size".into());
        }
        let rotation = Quat::from_array(member.rotation);
        let offset = Vec3::from_array(member.offset);
        // Box centers are rotated here before Oxijolt can validate the child pose.
        if !offset.is_finite() || !rotation.is_normalized() {
            return Err("invalid member pose".into());
        }
        for piece in &member.shapes {
            let (shape, position) = match piece {
                Geometry::Box { center, half } => (
                    Shape::new_box_with_convex_radius((*half).into(), 0.001)?,
                    offset + rotation * Vec3::from_array(*center),
                ),
                Geometry::Hull(points) => {
                    let vertices: Vec<_> = points.iter().copied().map(Into::into).collect();
                    (
                        Shape::new_convex_hull_with_convex_radius(&vertices, 0.001)?,
                        offset,
                    )
                }
            };
            parts.push((shape, position, member.rotation, u32::try_from(index)?));
        }
    }
    let children: Vec<_> = parts
        .iter()
        .map(|(shape, p, q, id)| CompoundChild {
            shape,
            position: p.to_array().into(),
            rotation: (*q).into(),
            user_data: *id,
        })
        .collect();
    Ok((Shape::new_compound(&children)?, parts.len()))
}

/// Match a uniform compound's centre and model-axis moments to its collision
/// geometry. The portable Body format stores only the diagonal inertia.
pub fn fit_compound_mass(body: &mut Body) -> Result<()> {
    if !body.mass.is_finite() || body.mass <= 0. {
        return Err("invalid compound mass".into());
    }
    let (shape, _) = cook_compound(&body.members)?;
    let props = shape.mass_properties();
    if !props.mass.is_finite() || props.mass <= 0. {
        return Err("invalid compound mass".into());
    }
    let inertia = [0, 1, 2].map(|i| props.inertia[i][i] * (body.mass / props.mass));
    if inertia.iter().any(|v| !v.is_finite() || *v <= 0.) {
        return Err("invalid compound inertia".into());
    }
    body.center = shape.center_of_mass().into();
    body.inertia = inertia;
    Ok(())
}

fn prepare(body: &Body) -> Result<(Shape, Shape, BodySettings, usize)> {
    // The pilot has the two collision classes used by the castle. Refuse
    // other masks instead of silently turning their collisions back on.
    if body.layer != 8 || body.mask != u32::MAX {
        return Err("unsupported collision filter".into());
    }
    let (compound, count) = cook_compound(&body.members)?;
    // Jolt normally derives the centre from the collision envelope. Match
    // the occupied voxel field even on inset or asymmetric compounds.
    let generated: Point = compound.center_of_mass().into();
    let delta = Vec3::from_array(body.center) - Vec3::from_array(generated);
    let shape = Shape::new_offset_center_of_mass(&compound, delta.to_array().into())?;
    let settings = BodySettings::new_dynamic()
        .position(body.position.into())
        .rotation(body.rotation.into())
        .mass_and_inertia(body.mass, Inertia::Principal(body.inertia.into()))
        .linear_velocity(body.linear.into())
        .angular_velocity(body.angular.into())
        .linear_damping(0.12)
        .angular_damping(0.5)
        .friction(0.6)
        .motion_quality(if body.ccd {
            MotionQuality::LinearCast
        } else {
            MotionQuality::Discrete
        })
        .user_data(body.key.id);
    Ok((shape, compound, settings, count))
}

impl Server {
    /// Concurrency includes the caller, which also runs Jolt jobs.
    pub fn new(capacity: usize, threads: u32) -> Result<Self> {
        let settings = WorldSettings::default()
            .velocity_steps(24)
            .position_steps(1)
            .gravity([0., -9.8, 0.].into());
        let settings = match threads {
            0 => return Err("concurrency must be positive".into()),
            1 => settings.single_threaded(),
            n => settings.worker_threads(n - 1),
        };
        Ok(Self {
            world: PhysicsWorld::new(settings)?,
            tick: 0,
            capacity,
            bodies: BTreeMap::new(),
            generations: BTreeMap::new(),
            members: BTreeMap::new(),
            ground: BTreeMap::new(),
            terrain_epoch: 0,
            impacts: Default::default(),
            faulted: false,
            dropped_triangles: 0,
        })
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Stage new bodies outside the broad phase. A failed stage leaves
    /// ownership, sleep state and all live colliders unchanged.
    pub fn replace(&mut self, remove: &[Key], add: Vec<Body>) -> Result<()> {
        let mut removed = HashSet::new();
        let mut retired = Vec::new();
        for key in remove {
            let old = self.bodies.get(&key.id).ok_or("missing body")?;
            if !removed.insert(key.id) || old.spec.key != *key {
                return Err("stale removal".into());
            }
            retired.push(old.handle);
        }
        let retained = self
            .bodies
            .values()
            .filter(|a| !removed.contains(&a.spec.key.id));
        let mut ids = HashSet::new();
        let mut members = HashSet::new();
        for a in retained {
            ids.insert(a.spec.key.id);
            members.extend(a.spec.members.iter().map(|m| m.key.id));
        }
        let mut prepared = Vec::new();
        for body in add {
            let key = body.key;
            if body.activation_tick != self.tick
                || !ids.insert(key.id)
                || self
                    .generations
                    .get(&key.id)
                    .is_some_and(|&last| last >= key.generation)
            {
                return Err("stale or duplicate body".into());
            }
            for m in &body.members {
                if !members.insert(m.key.id)
                    || members.len() > self.capacity
                    || self
                        .members
                        .get(&m.key.id)
                        .is_some_and(|&last| last >= m.key.generation)
                {
                    return Err("duplicate or stale member, or full pool".into());
                }
            }
            prepared.push((prepare(&body)?, body));
        }
        let mut staged: Vec<(Active, Activation)> = Vec::new();
        for ((shape, compound, settings, shapes), body) in prepared {
            let handle = match self.world.create_body_detached(&shape, &settings) {
                Ok(h) => h,
                Err(err) => {
                    self.discard_staged(staged.into_iter().map(|(a, _)| a.handle));
                    return Err(err.into());
                }
            };
            let sleeping = body.sleeping;
            let active = Active {
                handle,
                spec: body,
                compound,
                shapes,
            };
            staged.push((
                active,
                if sleeping {
                    Activation::DontActivate
                } else {
                    Activation::Activate
                },
            ));
        }
        if let Err(err) = self.world.remove_bodies(&retired) {
            self.discard_staged(staged.into_iter().map(|(a, _)| a.handle));
            return Err(err.into());
        }
        for key in remove {
            if let Some(old) = self.bodies.remove(&key.id) {
                for member in old.spec.members {
                    self.impacts.retire(member.key);
                }
            }
        }
        for (a, activation) in &staged {
            // These IDs belong to this world and are still detached. Add the
            // bodies after retirement so it cannot wake fresh sleeping bodies.
            if let Err(err) = self.world.add_body(a.handle, *activation) {
                self.faulted = true;
                self.discard_staged(staged.into_iter().map(|(a, _)| a.handle));
                return Err(err.into());
            }
        }
        for (a, _) in staged {
            self.generations
                .insert(a.spec.key.id, a.spec.key.generation);
            for m in &a.spec.members {
                self.members.insert(m.key.id, m.key.generation);
            }
            self.bodies.insert(a.spec.key.id, a);
        }
        Ok(())
    }

    fn discard_staged(&mut self, handles: impl IntoIterator<Item = BodyId>) {
        for handle in handles {
            let result = if self.world.contains_body(handle) {
                self.world.remove_body(handle)
            } else {
                self.world.destroy_body(handle)
            };
            if result.is_err() {
                self.faulted = true;
            }
        }
    }

    /// Faces use counter-clockwise front faces. Empty revisions retire a mesh.
    pub fn replace_terrain(
        &mut self,
        id: u64,
        revision: u64,
        origin: Point,
        faces: Vec<Point>,
    ) -> Result<()> {
        if self.ground.get(&id).is_some_and(|g| g.revision >= revision) {
            return Err("obsolete terrain revision".into());
        }
        if !Vec3::from_array(origin).is_finite() {
            return Err("invalid terrain origin".into());
        }
        let (next, dropped) = if faces.is_empty() {
            (None, 0)
        } else {
            let (shape, dropped) = cook_mesh(&faces)?;
            let settings = BodySettings::new_static()
                .position(origin.into())
                .friction(0.6);
            let handle = self.world.create_body_detached(&shape, &settings)?;
            (Some(handle), dropped.count())
        };
        if let Some(old) = self.ground.get(&id).and_then(|g| g.handle) {
            if let Err(err) = self.world.remove_body(old) {
                self.discard_staged(next);
                return Err(err.into());
            }
        }
        if let Some(handle) = next {
            if let Err(err) = self.world.add_body(handle, Activation::DontActivate) {
                self.faulted = true;
                self.ground.remove(&id);
                self.impacts.unload(id);
                self.discard_staged(next);
                return Err(err.into());
            }
        }
        self.dropped_triangles += dropped;
        self.terrain_epoch += 1;
        if self
            .ground
            .insert(
                id,
                Ground {
                    revision,
                    origin,
                    faces,
                    handle: next,
                },
            )
            .is_some()
        {
            self.impacts.unload(id);
        }
        Ok(())
    }

    pub fn terrain_count(&self) -> usize {
        self.ground.values().filter(|g| g.handle.is_some()).count()
    }

    pub fn terrain_revision(&self, id: u64) -> Option<u64> {
        let g = self.ground.get(&id)?;
        g.handle.map(|_| g.revision)
    }

    pub fn remove_terrain(&mut self, id: u64) -> bool {
        let Some(g) = self.ground.get(&id) else {
            return false;
        };
        if let Some(handle) = g.handle {
            if self.world.remove_body(handle).is_err() {
                return false;
            }
        }
        self.ground.remove(&id);
        self.terrain_epoch += 1;
        self.impacts.unload(id);
        true
    }

    pub fn dropped_triangles(&self) -> usize {
        self.dropped_triangles
    }

    pub fn collider_count(&self) -> usize {
        self.bodies.values().map(|b| b.shapes).sum::<usize>()
            + self.ground.values().filter(|g| g.handle.is_some()).count()
    }

    pub fn step(&mut self) -> Result<()> {
        self.step_with_town(None)
    }

    pub fn step_with_town(&mut self, mut town: Option<&mut town::Town>) -> Result<()> {
        if self.faulted {
            return Err("failed physics operation, reload the last checkpoint".into());
        }
        let prior = self.impacts.enabled.then(|| self.states()).transpose()?;
        self.faulted = true;
        if let Some(t) = town.as_deref_mut() {
            t.prepare(
                self,
                prior.as_deref().ok_or("town needs contact estimates")?,
            )?;
        }
        let report = self.world.step(1. / HZ as f32)?;
        self.tick += 1;
        if !report.is_complete() {
            return Err(format!("incomplete step {}: {report:?}", self.tick).into());
        }
        if let Some(states) = prior {
            self.collect_impacts(&states, town.as_deref_mut())?;
            if let Some(t) = town {
                t.finish(&mut self.world, self.tick)?;
            }
        }
        self.faulted = false;
        Ok(())
    }

    pub fn states(&self) -> Result<Vec<State>> {
        self.bodies
            .values()
            .map(|a| {
                let body = self.world.body(a.handle)?;
                Ok(State {
                    key: a.spec.key,
                    tick: self.tick,
                    position: body.position().into(),
                    rotation: body.rotation().into(),
                    linear: body.linear_velocity().into(),
                    angular: body.angular_velocity().into(),
                    sleeping: body.is_sleeping(),
                })
            })
            .collect()
    }

    /// Apply a server-chosen horizontal impulse to a current host. The mass
    /// scaling limits the velocity change to 0.75 m/s regardless of host size.
    pub fn push_host(&mut self, key: Key) -> Result<bool> {
        let Some(active) = self.bodies.get(&key.id) else {
            return Ok(false);
        };
        if active.spec.key != key || self.faulted {
            return Ok(false);
        }
        self.world
            .body_mut(active.handle)?
            .add_impulse([active.spec.mass * 0.75, 0., 0.].into())?;
        Ok(true)
    }
}

fn cook_mesh(faces: &[Point]) -> Result<(Shape, oxijolt::DroppedTriangles)> {
    if !faces.len().is_multiple_of(3) {
        return Err("incomplete triangle".into());
    }
    let indices: Vec<_> = (0..u32::try_from(faces.len())?)
        .step_by(3)
        .map(|i| [i, i + 1, i + 2])
        .collect();
    let vertices: Vec<_> = faces.iter().copied().map(Into::into).collect();
    Ok(Shape::new_mesh(&vertices, &indices)?)
}

/// Remove only triangles rejected by the native mesh cooker, so that both
/// backends can replay the same surface. Run before timing either backend.
pub fn filter_mesh(faces: &mut Vec<Point>) -> Result<usize> {
    let (_, dropped) = cook_mesh(faces)?;
    let mut at = 0;
    faces.retain(|_| {
        let keep = dropped.indices().binary_search(&(at / 3)).is_err();
        at += 1;
        keep
    });
    Ok(dropped.count())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxijolt::{BodyError, PointConstraintSettings};

    #[test]
    fn refused_native_retirement_cleans_up_the_staged_replacements() -> Result<()> {
        let mut server = Server::new(1, 1)?;
        let key = Key {
            id: 1,
            generation: 1,
        };
        let body = Body::cuboid(key, 0, [0., 0.5, 0.], [0.5; 3], 10.);
        server.replace(&[], vec![body.clone()])?;
        let faces = vec![[-10., 0., -10.], [0., 0., 10.], [10., 0., -10.]];
        server.replace_terrain(1, 1, [0.; 3], faces.clone())?;
        let terrain_handle = server.ground[&1].handle.ok_or("missing ground body")?;
        let constraint = server.world.create_constraint(
            terrain_handle,
            server.bodies[&1].handle,
            &PointConstraintSettings::new([0.; 3].into()),
        )?;

        let mut replacement = body;
        replacement.key.generation += 1;
        replacement.members[0].key = replacement.key;
        let before = server.states()?.remove(0);
        let error = server
            .replace(&[key], vec![replacement.clone()])
            .expect_err("constraint must prevent replacing the body");
        assert!(matches!(
            error.downcast_ref::<BodyError>(),
            Some(BodyError::UsedByConstraint(_))
        ));
        assert_eq!(server.world.body_count(), 2);
        let after = server.states()?.remove(0);
        assert_eq!(after.key, before.key);
        assert_eq!(after.sleeping, before.sleeping);
        assert_eq!(after.position, before.position);

        let mut mesh = faces.clone();
        mesh.extend([[0.; 3]; 3]);
        let error = server
            .replace_terrain(1, 2, [0.; 3], mesh)
            .expect_err("constraint must prevent replacing the terrain");
        assert!(matches!(
            error.downcast_ref::<BodyError>(),
            Some(BodyError::UsedByConstraint(_))
        ));
        assert_eq!(server.world.body_count(), 2);
        assert_eq!(server.terrain_revision(1), Some(1));
        assert_eq!(server.terrain_epoch(), 1);
        assert_eq!(server.dropped_triangles(), 0);

        server.world.remove_constraint(constraint)?;
        server.replace(&[key], vec![replacement.clone()])?;
        server.replace_terrain(1, 2, [0.; 3], faces)?;
        assert_eq!(server.world.body_count(), 2);
        assert_eq!(server.states()?[0].key, replacement.key);
        assert_eq!(server.terrain_revision(1), Some(2));
        Ok(())
    }
}
