//! Optional native Jolt adapter for trusted rigid snapshots. Jolt handles
//! stay in the server. Inputs use metres, kilograms and xyzw quaternions.
#![forbid(unsafe_code)]
use glam::{Quat, Vec3};
use oxijolt::prelude::*;
use std::collections::{BTreeMap, HashSet};
use voxel_core::destruction::rigid::{Body, Key, Point, Shape as Geometry, State};

pub const HZ: u32 = 60;
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Active {
    handle: BodyId,
    key: Key,
    members: Vec<Key>,
    shapes: usize,
}

pub struct Server {
    world: PhysicsWorld,
    tick: u64,
    capacity: usize,
    bodies: BTreeMap<u64, Active>,
    generations: BTreeMap<u64, u32>,
    members: BTreeMap<u64, u32>,
    ground: BTreeMap<u64, (u64, Option<BodyId>)>,
    dropped_triangles: usize,
}

fn prepare(body: &Body) -> Result<(Shape, BodySettings, usize)> {
    // The pilot has the two collision classes used by the castle. Refuse
    // other masks instead of silently turning their collisions back on.
    if body.layer != 8 || body.mask != u32::MAX {
        return Err("unsupported collision filter".into());
    }
    let mut parts = Vec::new();
    for (index, member) in body.members.iter().enumerate() {
        if member.shapes.is_empty() || member.samples == 0 || member.material == 0 {
            return Err("missing member geometry or material".into());
        }
        let rotation = Quat::from_array(member.rotation);
        let offset = Vec3::from_array(member.offset);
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
    let shape = Shape::new_compound(&children)?;
    // Jolt normally derives the centre from the collision envelope. Match
    // the occupied voxel field even on inset or asymmetric compounds.
    let generated: Point = shape.center_of_mass().into();
    let delta = Vec3::from_array(body.center) - Vec3::from_array(generated);
    let shape = Shape::new_offset_center_of_mass(&shape, delta.to_array().into())?;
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
    Ok((shape, settings, parts.len()))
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
            if !removed.insert(key.id) || old.key != *key {
                return Err("stale removal".into());
            }
            retired.push(old.handle);
        }
        let retained = self
            .bodies
            .values()
            .filter(|a| !removed.contains(&a.key.id));
        let mut ids = HashSet::new();
        let mut members = HashSet::new();
        for a in retained {
            ids.insert(a.key.id);
            members.extend(a.members.iter().map(|k| k.id));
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
        for ((shape, settings, shapes), body) in prepared {
            let handle = match self.world.create_body_detached(&shape, &settings) {
                Ok(h) => h,
                Err(err) => {
                    for (a, _) in staged.drain(..) {
                        self.world.destroy_body(a.handle)?;
                    }
                    return Err(err.into());
                }
            };
            let active = Active {
                handle,
                key: body.key,
                shapes,
                members: body.members.iter().map(|m| m.key).collect(),
            };
            staged.push((
                active,
                if body.sleeping {
                    Activation::DontActivate
                } else {
                    Activation::Activate
                },
            ));
        }
        self.world.remove_bodies(&retired)?;
        for key in remove {
            self.bodies.remove(&key.id);
        }
        for (a, activation) in staged {
            self.world.add_body(a.handle, activation)?;
            self.generations.insert(a.key.id, a.key.generation);
            for k in &a.members {
                self.members.insert(k.id, k.generation);
            }
            self.bodies.insert(a.key.id, a);
        }
        Ok(())
    }

    /// Faces use counter-clockwise front faces. Empty revisions retire a mesh.
    pub fn replace_terrain(
        &mut self,
        id: u64,
        revision: u64,
        origin: Point,
        faces: Vec<Point>,
    ) -> Result<()> {
        if self.ground.get(&id).is_some_and(|(r, _)| *r >= revision) {
            return Err("obsolete terrain revision".into());
        }
        let next = if faces.is_empty() {
            None
        } else {
            let (shape, dropped) = cook_mesh(&faces)?;
            let settings = BodySettings::new_static()
                .position(origin.into())
                .friction(0.6);
            let handle = self.world.create_body(&shape, &settings)?;
            self.dropped_triangles += dropped.count();
            Some(handle)
        };
        if let Some((_, Some(old))) = self.ground.insert(id, (revision, next)) {
            self.world.remove_body(old)?;
        }
        Ok(())
    }

    pub fn dropped_triangles(&self) -> usize {
        self.dropped_triangles
    }

    pub fn collider_count(&self) -> usize {
        self.bodies.values().map(|b| b.shapes).sum::<usize>()
            + self
                .ground
                .values()
                .filter(|(_, handle)| handle.is_some())
                .count()
    }

    pub fn step(&mut self) -> Result<()> {
        let report = self.world.step(1. / HZ as f32)?;
        self.tick += 1;
        if !report.is_complete() {
            return Err(format!("incomplete step {}: {report:?}", self.tick).into());
        }
        Ok(())
    }

    pub fn states(&self) -> Result<Vec<State>> {
        self.bodies
            .values()
            .map(|a| {
                let body = self.world.body(a.handle)?;
                Ok(State {
                    key: a.key,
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
