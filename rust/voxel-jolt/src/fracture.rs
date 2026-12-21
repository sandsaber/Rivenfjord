//! Split a compound along authored members at a completed simulation tick.
use super::{cook_compound, Result, Server};
use glam::{Quat, Vec3};
use std::collections::BTreeMap;
use voxel_core::destruction::{
    catalogue::Catalogue,
    rigid::{Body, Key, Member, Owner, Point},
};

const KICK: f32 = 5.;
const HEIGHT_TOLERANCE: f32 = 0.001;

struct Part {
    member: Member,
    center: Vec3,
    unit_inertia: Vec3,
    weight: f32,
}

impl Part {
    fn new(member: &Member, catalogue: &Catalogue) -> Result<Self> {
        let (shape, _) = cook_compound(std::slice::from_ref(member))?;
        let props = shape.mass_properties();
        let density = catalogue
            .density_scale(member.material.into())
            .ok_or("unknown member material")?;
        // The authored members of a host share a voxel pitch. Use their
        // solid samples and material density for the relative masses.
        let weight = member.samples as f32 * density;
        if !weight.is_finite() || weight <= 0. || !props.mass.is_finite() || props.mass <= 0. {
            return Err("invalid member mass".into());
        }
        let center = Vec3::from(<Point>::from(shape.center_of_mass()));
        // The rigid handoff stores diagonal inertia. Keep the host frame so
        // that subsequent cuts can use the same local vertical axis.
        let [a, b, c] = props.inertia;
        let unit_inertia = Vec3::new(a[0], b[1], c[2]) / props.mass;
        let mut member = member.clone();
        member.key.generation = member
            .key
            .generation
            .checked_add(1)
            .ok_or("member generation overflow")?;
        Ok(Self {
            member,
            center,
            unit_inertia,
            weight,
        })
    }
}

fn piece(source: &Body, key: Key, parts: Vec<Part>, mass: f32, kick: Vec3) -> Body {
    let weight = parts.iter().map(|p| p.weight).sum::<f32>();
    let center = parts
        .iter()
        .map(|p| p.center * (p.weight / weight))
        .sum::<Vec3>();
    let inertia = parts
        .iter()
        .map(|p| {
            let d = p.center - center;
            (p.unit_inertia + Vec3::splat(d.length_squared()) - d * d) * (mass * p.weight / weight)
        })
        .sum::<Vec3>();
    let arm = Quat::from_array(source.rotation) * (center - Vec3::from(source.center));
    let linear = Vec3::from(source.linear) + Vec3::from(source.angular).cross(arm) + kick;
    Body {
        key,
        mass,
        center: center.to_array(),
        inertia: inertia.to_array(),
        linear: linear.to_array(),
        sleeping: false,
        members: parts.into_iter().map(|p| p.member).collect(),
        ..source.clone()
    }
}

impl Server {
    /// Break immediately below the selected member in host-local space.
    /// The lower piece retains the host ID; the upper piece gets a new ID.
    pub fn split_host(&mut self, host: Key, member: u64) -> Result<bool> {
        let Some(active) = self.bodies.get(&host.id) else {
            return Ok(false);
        };
        if self.faulted
            || active.spec.key != host
            || active.spec.members.len() < 2
            || !active.spec.members.iter().any(|m| m.key.id == member)
        {
            return Ok(false);
        }
        let catalogue = Catalogue::coast()?;
        let parts = active
            .spec
            .members
            .iter()
            .map(|m| Part::new(m, &catalogue))
            .collect::<Result<Vec<_>>>()?;
        let selected = parts
            .iter()
            .find(|p| p.member.key.id == member)
            .ok_or("missing hit member")?;
        let height = selected.center.y - HEIGHT_TOLERANCE;
        // A hit on the lowest member (or a horizontal compound) still
        // separates that member, rather than producing an empty piece.
        let has_lower = parts.iter().any(|p| p.center.y < height);
        let mut source = active.spec.clone();
        let body = self.world.body(active.handle)?;
        source.position = body.position().into();
        source.rotation = body.rotation().into();
        source.linear = body.linear_velocity().into();
        source.angular = body.angular_velocity().into();
        source.activation_tick = self.tick;
        let remap: BTreeMap<_, _> = source
            .members
            .iter()
            .zip(&parts)
            .map(|(old, part)| (old.key, part.member.key))
            .collect();
        let (upper, lower): (Vec<_>, Vec<_>) = parts.into_iter().partition(|p| {
            if has_lower {
                p.center.y >= height
            } else {
                p.member.key.id == member
            }
        });
        let upper_weight = upper.iter().map(|p| p.weight).sum::<f32>();
        let lower_weight = lower.iter().map(|p| p.weight).sum::<f32>();
        let upper_mass = source.mass * (upper_weight / (upper_weight + lower_weight));
        let lower_key = Key {
            id: host.id,
            generation: host
                .generation
                .checked_add(1)
                .ok_or("host generation overflow")?,
        };
        let upper_key = Key {
            id: self
                .generations
                .keys()
                .chain(self.members.keys())
                .copied()
                .max()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or("host ID overflow")?,
            generation: 1,
        };
        let births = vec![
            piece(
                &source,
                lower_key,
                lower,
                source.mass - upper_mass,
                Vec3::ZERO,
            ),
            piece(&source, upper_key, upper, upper_mass, Vec3::X * KICK),
        ];
        let retained_damage: Vec<_> = source
            .members
            .iter()
            .filter_map(|m| self.impacts.damage.get(&m.key.id).cloned())
            .collect();
        self.replace(&[host], births)?;
        self.impacts
            .damage
            .extend(retained_damage.into_iter().map(|d| (d.member.id, d)));
        // Keep accumulated damage with its member, including recorded hits
        // on other bodies that refer to the split members.
        let update_owner = |owner: &mut Owner| {
            if let Owner::Member(key) = owner {
                if let Some(new) = remap.get(key) {
                    *key = *new;
                }
            }
        };
        for damage in self.impacts.damage.values_mut() {
            if let Some(new) = remap.get(&damage.member) {
                damage.member = *new;
            }
            update_owner(&mut damage.last.a);
            update_owner(&mut damage.last.b);
        }
        Ok(true)
    }
}
