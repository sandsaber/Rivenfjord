//! Cellar-local Jolt scene. The foundation isolates these six bodies from
//! the exterior. Only the server releases rubble or applies fluid impulses.
use glam::{Quat, Vec3};
use oxijolt::{BodyId, BodySettings, BuoyancySettings, PhysicsWorld, Shape, WorldSettings};
use serde::{Deserialize, Serialize};
use voxel_jolt::{Result, HZ};

const G: [f32; 3] = [0., -9.8, 0.];
const DT: f32 = 1. / HZ as f32;
const LOOSE: usize = 3;

struct Item {
    size: [f32; 3],
    start: [f32; 3],
    density: f32,
}

// Wire order: cargo, chest, loose board, snapped lintel, two stone blocks.
const ITEMS: [Item; 6] = [
    Item {
        size: [1.12; 3],
        start: [-1.94, 0.56, 1.08],
        density: 425. / (1.12 * 1.12 * 1.12),
    },
    Item {
        size: [0.88, 0.72, 0.76],
        start: [2.64, 0.36, 1.34],
        density: 480.,
    },
    Item {
        size: [1.55, 0.16, 0.39],
        start: [-0.42, 0.08, 2.1],
        density: 540.,
    },
    Item {
        size: [1.52, 0.24, 0.34],
        start: [1.55, 3.54, 0.68],
        density: 540.,
    },
    Item {
        size: [0.55, 0.44, 0.48],
        start: [1.05, 2.8, 0.60],
        density: 2450.,
    },
    Item {
        size: [0.50, 0.36, 0.49],
        start: [2.03, 2.46, 0.64],
        density: 2450.,
    },
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Cargo {
    pub displaced_ml: i64,
    pub poses: [[f32; 7]; 6],
}

impl Cargo {
    pub fn initial() -> Self {
        Self {
            displaced_ml: 0,
            poses: std::array::from_fn(|i| {
                let [x, y, z] = ITEMS[i].start;
                [x, y, z, 0., 0., 0., 1.]
            }),
        }
    }

    pub fn wire(&self, out: &mut Vec<u8>) {
        out.extend((self.displaced_ml as u32).to_le_bytes());
        for v in self.poses.iter().flatten() {
            out.extend(v.to_le_bytes());
        }
    }
}

pub(super) struct Room {
    world: PhysicsWorld,
    ids: Vec<BodyId>,
}

impl Room {
    pub fn new() -> Result<Self> {
        let mut world =
            PhysicsWorld::new(WorldSettings::default().single_threaded().gravity(G.into()))?;
        for (center, half) in [
            ([0., -0.1, 1.65], [4.2, 0.1, 1.8]),
            ([-4.1, 2.3, 1.65], [0.1, 2.3, 1.8]),
            ([4.1, 2.3, 1.65], [0.1, 2.3, 1.8]),
            ([0., 2.3, 0.05], [4., 2.3, 0.1]),
            ([0., 2.3, 3.25], [4., 2.3, 0.1]),
        ] {
            world.create_body(
                &Shape::new_box(half.into())?,
                &BodySettings::new_static().position(center.into()),
            )?;
        }
        let mut room = Self {
            world,
            ids: Vec::new(),
        };
        for _ in 0..LOOSE {
            room.spawn()?;
        }
        Ok(room)
    }

    fn spawn(&mut self) -> Result<()> {
        let index = self.ids.len();
        let item = &ITEMS[index];
        let size = Vec3::from_array(item.size);
        let mut settings = BodySettings::new_dynamic()
            .position(item.start.into())
            .mass(size.element_product() * item.density)
            .friction(0.52)
            .angular_damping(0.45);
        if index >= LOOSE {
            let velocity = [[-0.86, 0., 1.65], [-0.4, 0., 1.35], [0.45, 0., 1.15]][index - LOOSE];
            settings = settings
                .linear_velocity(velocity.into())
                .angular_velocity([0.75, 1.35, -0.5].into());
        }
        self.ids.push(
            self.world
                .create_body(&Shape::new_box((size * 0.5).to_array().into())?, &settings)?,
        );
        Ok(())
    }

    pub fn step(
        &mut self,
        cargo: &mut Cargo,
        water_ml: i64,
        flow_ml: i64,
        broken: bool,
    ) -> Result<()> {
        while broken && self.ids.len() < ITEMS.len() {
            self.spawn()?;
        }
        let level = (water_ml + cargo.displaced_ml) as f32 / 24e6;
        // A bounded spreading current from the sill, fading at the front
        // wall. Only wetted bodies receive drag. Jolt integrates the lift
        // at the actual submerged centre of each oriented box.
        let strength = (flow_ml as f32 * HZ as f32 / 3_000_000.).clamp(0., 2.4);
        for (i, &id) in self.ids.iter().enumerate() {
            let [x, _, z, ..] = cargo.poses[i];
            let spread = ((x - 0.35) * 0.72).clamp(-1., 1.);
            let current = [
                strength * 0.7 * spread,
                0.,
                strength * (1. - z / 3.15).max(0.),
            ];
            let settings = BuoyancySettings::default()
                .surface([0., level, 0.].into(), [0., 1., 0.].into())
                .buoyancy(1000. / ITEMS[i].density)
                .fluid_velocity(current.into())
                .linear_drag(1.35)
                .angular_drag(0.18);
            self.world
                .body_mut(id)?
                .apply_buoyancy_impulse(&settings, G.into(), DT)?;
        }
        if !self.world.step(DT)?.is_complete() {
            return Err("incomplete cellar step".into());
        }
        for (i, &id) in self.ids.iter().enumerate() {
            let body = self.world.body(id)?;
            let [x, y, z]: [f32; 3] = body.position().into();
            let [a, b, c, d]: [f32; 4] = body.rotation().into();
            cargo.poses[i] = [x, y, z, a, b, c, d];
        }
        // Solve area * depth = liquid + submerged solids. Three fixed-point
        // passes suffice for the small fraction of floor these boxes cover.
        for _ in 0..3 {
            let surface = (water_ml + cargo.displaced_ml) as f32 / 24e6;
            let volume: f32 = self
                .ids
                .iter()
                .enumerate()
                .map(|(i, _)| submerged(ITEMS[i].size, cargo.poses[i], surface))
                .sum();
            cargo.displaced_ml = (volume * 1e6).round() as i64;
        }
        Ok(())
    }
}

// Integrate 4x4 columns along the most vertical local axis. Clipping both
// ends at the floor excludes any small penetration allowed by the solver.
fn submerged(size: [f32; 3], pose: [f32; 7], surface: f32) -> f32 {
    let [_, y, _, a, b, c, d] = pose;
    let rise = (Quat::from_xyzw(a, b, c, d).conjugate() * Vec3::Y).abs();
    let axis = rise.max_position();
    let h = rise * Vec3::from_array(size);
    let mut total = 0.;
    for u in [-0.375, -0.125, 0.125, 0.375] {
        for v in [-0.375, -0.125, 0.125, 0.375] {
            let bottom = y + u * h[(axis + 1) % 3] + v * h[(axis + 2) % 3] - h[axis] * 0.5;
            total += (surface.min(bottom + h[axis]) - bottom.max(0.)).max(0.);
        }
    }
    Vec3::from_array(size).element_product() * total / (16. * h[axis])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cargo_rides_current_while_stone_sinks() -> Result<()> {
        let mut room = Room::new()?;
        let mut cargo = Cargo::initial();
        for i in 0..300 {
            room.step(
                &mut cargo,
                24_000_000,
                if i < 160 { 95_000 } else { 0 },
                true,
            )?;
        }
        let [crate_pose, chest, board, beam, stone, brick] = cargo.poses;
        assert!(
            crate_pose[1] > 1. && chest[1] > 0.85 && board[1] > 0.9 && beam[1] > 0.9,
            "{cargo:?}"
        );
        assert!(stone[1] < 0.45 && brick[1] < 0.45);
        assert!(crate_pose[0] < ITEMS[0].start[0] - 0.3);
        assert!((500_000..1_500_000).contains(&cargo.displaced_ml));
        Ok(())
    }
    #[test]
    fn half_submerged_even_after_rotation() {
        let mut p = [0., 1., 0., 0., 0., 0., 1.];
        for i in 0..10 {
            p[3..].copy_from_slice(&Quat::from_rotation_z(i as f32 * 0.25).to_array());
            assert!((submerged([1., 0.4, 0.5], p, 1.) - 0.1).abs() < 0.00001);
        }
    }
}
