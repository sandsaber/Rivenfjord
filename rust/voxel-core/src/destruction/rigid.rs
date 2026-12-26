//! Solver-independent rigid handoff. Positions are metres, rotations xyzw
//! unit quaternions, angular velocity world radians/s and mass kilograms.
use super::{catalogue::Catalogue, damage::Response, volume::Volume};
use crate::math::Vector3f;
use serde::{Deserialize, Serialize};

pub type Point = [f32; 3];
pub type Quaternion = [f32; 4];
pub const IDENTITY: Quaternion = [0., 0., 0., 1.];

#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct Key {
    pub id: u64,
    pub generation: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Shape {
    Box { center: Point, half: Point },
    Hull(Vec<Point>),
}

fn wall_pitch() -> f32 {
    0.25
}

/// Geometry is in member model space. The member pose maps it to body space.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Member {
    pub key: Key,
    pub material: u8,
    pub samples: usize,
    /// Edge of one sample in metres. The members of a host can differ in it.
    /// Records from before furniture had its own grid do not name it.
    #[serde(default = "wall_pitch")]
    pub pitch: f32,
    pub offset: Point,
    pub rotation: Quaternion,
    pub shapes: Vec<Shape>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Body {
    pub key: Key,
    pub activation_tick: u64,
    pub position: Point,
    pub rotation: Quaternion,
    /// Velocity of the mass centre, not the model origin.
    pub linear: Point,
    pub angular: Point,
    pub mass: f32,
    /// Centre and diagonal inertia about it, in the body's principal axes.
    pub center: Point,
    pub inertia: Point,
    pub layer: u32,
    pub mask: u32,
    pub ccd: bool,
    pub sleeping: bool,
    pub members: Vec<Member>,
}

fn xyz(p: Vector3f) -> Point {
    [p.x, p.y, p.z]
}

impl Body {
    /// One member in its original model frame. Aggregates supply their
    /// principal frame and each member's transform explicitly.
    pub fn from_volume(
        key: Key,
        tick: u64,
        position: Point,
        volume: &Volume,
        material: u8,
        density: f32,
        budget: usize,
    ) -> Option<Self> {
        let skin = 0.08_f32.min(volume.blueprint().pitch() * 0.32);
        let shape = volume.body_shape(budget, false, material.into(), density, skin);
        let mass = shape.mass?;
        let shapes = if shape.source_hull.is_empty() {
            shape
                .props
                .boxes
                .into_iter()
                .map(|(lo, hi)| Shape::Box {
                    center: xyz((lo + hi) * 0.5),
                    half: xyz((hi - lo) * 0.5),
                })
                .collect()
        } else {
            vec![Shape::Hull(
                shape.source_hull.into_iter().map(xyz).collect(),
            )]
        };
        let member = Member {
            key,
            material,
            samples: volume.solid_count(),
            pitch: volume.blueprint().pitch(),
            offset: [0.; 3],
            rotation: IDENTITY,
            shapes,
        };
        Some(Self::single(
            member,
            tick,
            position,
            mass.mass_kg,
            xyz(mass.center),
            xyz(mass.inertia),
        ))
    }

    pub fn cuboid(key: Key, activation_tick: u64, position: Point, half: Point, mass: f32) -> Self {
        let [a, b, c] = half.map(|v| v * v * mass / 3.);
        let member = Member {
            key,
            material: 1,
            samples: 1,
            pitch: wall_pitch(),
            offset: [0.; 3],
            rotation: IDENTITY,
            shapes: vec![Shape::Box {
                center: [0.; 3],
                half,
            }],
        };
        Self::single(
            member,
            activation_tick,
            position,
            mass,
            [0.; 3],
            [b + c, a + c, a + b],
        )
    }

    fn single(
        member: Member,
        activation_tick: u64,
        position: Point,
        mass: f32,
        center: Point,
        inertia: Point,
    ) -> Self {
        Self {
            key: member.key,
            activation_tick,
            position,
            rotation: IDENTITY,
            linear: [0.; 3],
            angular: [0.; 3],
            mass,
            center,
            inertia,
            layer: 8,
            mask: u32::MAX,
            ccd: true,
            sleeping: false,
            members: vec![member],
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
    pub key: Key,
    pub tick: u64,
    pub position: Point,
    pub rotation: Quaternion,
    pub linear: Point,
    pub angular: Point,
    pub sleeping: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Owner {
    Member(Key),
    Terrain { id: u64, revision: u64 },
}

/// One contact per pair per tick. The strongest normal impulse supplies
/// the representative point, direction (a to b) and approach speed.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hit {
    pub tick: u64,
    pub a: Owner,
    pub b: Owner,
    pub point: Point,
    pub normal: Point,
    pub closing_speed: f32,
    pub impulse: f32,
}

impl Hit {
    /// Limit transferred momentum to both the solver impulse and the
    /// incoming mass. Tangential motion cannot cause a second strike.
    pub fn response(
        &self,
        catalogue: &Catalogue,
        target: u8,
        incoming_kg: f32,
        radius: f32,
    ) -> Option<Response> {
        if self.closing_speed <= 0. || !incoming_kg.is_finite() || !self.impulse.is_finite() {
            return None;
        }
        let delivered_kg = incoming_kg.min(self.impulse / self.closing_speed);
        catalogue
            .material(target.into())?
            .response(delivered_kg, self.closing_speed, radius)
    }
}
