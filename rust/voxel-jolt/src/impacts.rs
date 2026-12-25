//! Contact episodes are keyed by persistent member and terrain identities.
//! A cold Jolt world reports existing contacts as new. Restoring this ledger
//! prevents those callbacks from striking the same member twice.
use super::{Active, Result, Server};
use glam::{Quat, Vec3};
use oxijolt::{BodyId, ContactEvent, EventSettings, SubShapeId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use voxel_core::destruction::{
    catalogue::Catalogue,
    rigid::{Hit, Key, Owner, Point, State},
};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Damage {
    pub member: Key,
    pub strikes: u64,
    pub energy_j: f64,
    pub last: Hit,
    pub radius: f32,
    pub pieces: i32,
    pub local_point: Point,
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Ledger {
    pub enabled: bool,
    touching: BTreeSet<(Owner, Owner)>,
    pub damage: BTreeMap<u64, Damage>,
}

impl Ledger {
    pub fn retire(&mut self, key: Key) {
        self.damage.remove(&key.id);
        self.touching
            .retain(|&(a, b)| a != Owner::Member(key) && b != Owner::Member(key));
    }

    pub fn unload(&mut self, id: u64) {
        let retired = |owner| matches!(owner,Owner::Terrain{id:old,..} if old==id);
        self.touching.retain(|&(a, b)| !retired(a) && !retired(b));
    }

    pub fn validate(&self, server: &Server) -> Result<()> {
        let mut valid = BTreeSet::new();
        for a in server.bodies.values() {
            valid.extend(a.spec.members.iter().map(|m| Owner::Member(m.key)));
        }
        for (&id, g) in &server.ground {
            if g.handle.is_some() {
                valid.insert(Owner::Terrain {
                    id,
                    revision: g.revision,
                });
            }
        }
        for (&id, d) in &self.damage {
            let member = Owner::Member(d.member);
            if id != d.member.id
                || !valid.contains(&member)
                || d.last.tick > server.tick
                || d.strikes == 0
                || d.energy_j <= 0.
                || d.radius <= 0.
                || !(1..=16).contains(&d.pieces)
                || (d.last.a != member && d.last.b != member)
            {
                return Err("invalid member damage".into());
            }
        }
        if self
            .touching
            .iter()
            .any(|(a, b)| a >= b || !valid.contains(a) || !valid.contains(b))
        {
            return Err("obsolete contact pair".into());
        }
        Ok(())
    }
}

struct Motion<'a> {
    active: &'a Active,
    state: &'a State,
    center: Vec3,
}

impl Motion<'_> {
    fn velocity(&self, p: Vec3) -> Vec3 {
        Vec3::from(self.state.linear) + Vec3::from(self.state.angular).cross(p - self.center)
    }
}

impl Server {
    /// Opt in before the first gameplay step. Benchmarks leave callbacks off.
    pub fn enable_damage(&mut self) {
        self.world.set_event_settings(
            EventSettings::default()
                .persisted_contacts(true)
                .collision_estimates(true),
        );
        self.impacts.enabled = true;
    }

    /// Contact episodes observed during the last completed damage-enabled step.
    pub fn contacts(&self) -> impl Iterator<Item = (Owner, Owner)> + '_ {
        self.impacts.touching.iter().copied()
    }

    pub fn damage(&self) -> impl Iterator<Item = &Damage> {
        self.impacts.damage.values()
    }

    pub(super) fn collect_impacts(
        &mut self,
        prior: &[State],
        mut town: Option<&mut super::town::Town>,
    ) -> Result<()> {
        let events = self.world.take_events();
        let catalogue = Catalogue::coast()?;
        let mut motion = HashMap::new();
        let mut members = HashMap::new();
        for (active, state) in self.bodies.values().zip(prior) {
            let center = Vec3::from(state.position)
                + Quat::from_array(state.rotation) * Vec3::from(active.spec.center);
            motion.insert(
                active.handle,
                Motion {
                    active,
                    state,
                    center,
                },
            );
            for m in &active.spec.members {
                members.insert(m.key, (active.handle, m));
            }
        }
        let terrain: HashMap<_, _> = self
            .ground
            .iter()
            .filter_map(|(&id, g)| {
                Some((
                    g.handle?,
                    Owner::Terrain {
                        id,
                        revision: g.revision,
                    },
                ))
            })
            .collect();
        let owner = |id: BodyId, sub: SubShapeId| -> Result<Owner> {
            if let Some(&o) = terrain.get(&id) {
                return Ok(o);
            }
            let a = motion.get(&id).ok_or("unknown body in contact")?.active;
            let child = a
                .compound
                .compound_sub_shape(sub)
                .ok_or("missing contact member")?;
            Ok(Owner::Member(
                a.spec
                    .members
                    .get(child.user_data as usize)
                    .ok_or("invalid child")?
                    .key,
            ))
        };
        let mut touching = BTreeSet::new();
        let mut strongest: BTreeMap<_, Hit> = BTreeMap::new();
        for event in events.contacts {
            let (m, estimate) = match event {
                ContactEvent::Added {
                    manifold, estimate, ..
                } => (manifold, estimate),
                ContactEvent::Persisted { manifold, .. } => (manifold, None),
                ContactEvent::Removed(_) => continue,
            };
            let pair = m.pair;
            if let Some(city) = town.as_deref_mut() {
                let left = city.lookup(pair.body1);
                let right = city.lookup(pair.body2);
                if left.is_some() || right.is_some() {
                    use super::town::Collider::{House, Piece};
                    let (lot, id, sub, sign, other) = match (left, right) {
                        (Some(House(i)), other) => (i, pair.body2, pair.sub_shape2, -1., other),
                        (other, Some(House(i))) => (i, pair.body1, pair.sub_shape1, 1., other),
                        _ => continue,
                    };
                    if let Some(Piece(source)) = other {
                        if let Some(est) = estimate {
                            let normal = Vec3::from(<Point>::from(m.normal)) * sign;
                            for (p, impulse) in m.points.iter().zip(est.contact_impulses) {
                                city.panel_hit(
                                    lot,
                                    source,
                                    Vec3::from(<Point>::from(p.point_on1)),
                                    normal,
                                    impulse,
                                );
                            }
                        }
                        continue;
                    }
                    let (Some(estimate), Some(source)) = (estimate, motion.get(&id)) else {
                        continue;
                    };
                    let Owner::Member(member) = owner(id, sub)? else {
                        continue;
                    };
                    let normal = Vec3::from(<Point>::from(m.normal)) * sign;
                    for (p, impulse) in m.points.iter().zip(estimate.contact_impulses) {
                        let point = Vec3::from(<Point>::from(p.point_on1));
                        let velocity = source.velocity(point);
                        city.hit(
                            lot,
                            super::town::Strike {
                                member: member.id,
                                parent: None,
                                speed: velocity.dot(normal),
                                impulse,
                                point,
                                velocity,
                            },
                        );
                    }
                    continue;
                }
            }
            let a = owner(pair.body1, pair.sub_shape1)?;
            let b = owner(pair.body2, pair.sub_shape2)?;
            let key = (a.min(b), a.max(b));
            touching.insert(key);
            if self.impacts.touching.contains(&key) {
                continue;
            }
            let Some(estimate) = estimate else { continue };
            let n = Vec3::from(<Point>::from(m.normal));
            for (p, impulse) in m.points.iter().zip(estimate.contact_impulses) {
                if impulse <= 0. || !impulse.is_finite() {
                    continue;
                }
                let point = (Vec3::from(<Point>::from(p.point_on1))
                    + Vec3::from(<Point>::from(p.point_on2)))
                    * 0.5;
                let velocity = |id| motion.get(&id).map_or(Vec3::ZERO, |m| m.velocity(point));
                let speed = (velocity(pair.body1) - velocity(pair.body2)).dot(n);
                if speed <= 0. || strongest.get(&key).is_some_and(|h| h.impulse >= impulse) {
                    continue;
                }
                strongest.insert(
                    key,
                    Hit {
                        tick: self.tick,
                        a: key.0,
                        b: key.1,
                        point: point.to_array(),
                        normal: if a < b { n } else { -n }.to_array(),
                        closing_speed: speed,
                        impulse,
                    },
                );
            }
        }
        self.impacts.touching = touching;
        for ((a, b), hit) in strongest {
            for (target, source) in [(a, b), (b, a)] {
                let Owner::Member(k) = target else { continue };
                let (handle, member) = members[&k];
                let body = &motion[&handle];
                let mass = match source {
                    Owner::Member(other) => motion[&members[&other].0].active.spec.mass,
                    Owner::Terrain { .. } => body.active.spec.mass,
                };
                let Some(response) = hit.response(&catalogue, member.material, mass, 0.75) else {
                    continue;
                };
                let local = Quat::from_array(body.state.rotation).conjugate()
                    * (Vec3::from(hit.point) - Vec3::from(body.state.position));
                let point = Quat::from_array(member.rotation).conjugate()
                    * (local - Vec3::from(member.offset));
                let old = self.impacts.damage.get(&k.id);
                self.impacts.damage.insert(
                    k.id,
                    Damage {
                        member: k,
                        strikes: old.map_or(1, |d| d.strikes.saturating_add(1)),
                        energy_j: old.map_or(0., |d| d.energy_j) + f64::from(response.energy_j),
                        last: hit.clone(),
                        radius: response.radius,
                        pieces: response.pieces,
                        local_point: point.to_array(),
                    },
                );
            }
        }
        Ok(())
    }
}

impl Server {
    /// Apply a recorded strike once to a standalone member created from
    /// this source volume. All crops share its original model coordinates.
    /// The caller saves the returned volume deltas in its district payload.
    pub fn fracture(
        &mut self,
        key: Key,
        source: &voxel_core::destruction::volume::Volume,
        density: f32,
        first_id: u64,
    ) -> Result<Vec<(Key, voxel_core::destruction::volume::Volume)>> {
        use voxel_core::destruction::rigid::{Body, IDENTITY};
        use voxel_core::math::Vector3f;
        let active = self.bodies.get(&key.id).ok_or("missing fracture target")?;
        let [member] = active.spec.members.as_slice() else {
            return Err("detach a compound member before voxel fracture".into());
        };
        if active.spec.key != key
            || member.key != key
            || member.samples != source.solid_count()
            || member.offset != [0.; 3]
            || member.rotation != IDENTITY
        {
            return Err("fracture source mismatch".into());
        }
        let damage = self
            .impacts
            .damage
            .get(&key.id)
            .ok_or("no damaging strike")?;
        let [x, y, z] = damage.local_point;
        let point = Vector3f::new(x, y, z);
        let mut remainder = source.clone();
        let mut parts = remainder.impact(point, point, damage.radius, damage.pieces as usize, 2)?;
        if parts.is_empty() {
            return Err("strike missed solid material".into());
        }
        if remainder.solid_count() > 0 {
            parts.push(remainder);
        }
        let body = self.world.body(active.handle)?;
        let position = body.position().into();
        let rotation: [f32; 4] = body.rotation().into();
        let linear = Vec3::from(<Point>::from(body.linear_velocity()));
        let angular = Vec3::from(<Point>::from(body.angular_velocity()));
        let mut births = Vec::new();
        let mut volumes = Vec::new();
        for (i, part) in parts.into_iter().enumerate() {
            let child = Key {
                id: first_id
                    .checked_add(i as u64)
                    .ok_or("fragment ID overflow")?,
                generation: 1,
            };
            let mut spec = Body::from_volume(
                child,
                self.tick,
                position,
                &part,
                member.material,
                density,
                64,
            )
            .ok_or("invalid fragment mass")?;
            let arm = Quat::from_array(rotation)
                * (Vec3::from(spec.center) - Vec3::from(active.spec.center));
            spec.rotation = rotation;
            spec.angular = angular.to_array();
            spec.linear = (linear + angular.cross(arm)).to_array();
            births.push(spec);
            volumes.push((child, part));
        }
        let mass = births.iter().map(|b| b.mass).sum::<f32>();
        if (mass - active.spec.mass).abs() > 0.0001 * active.spec.mass
            || volumes.iter().map(|(_, v)| v.solid_count()).sum::<usize>() != member.samples
        {
            return Err("fracture changed mass or sample count".into());
        }
        self.replace(&[key], births)?;
        Ok(volumes)
    }
}
