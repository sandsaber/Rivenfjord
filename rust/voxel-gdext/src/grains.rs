use godot::prelude::*;
use voxel_core::{destruction::grains::Grid, math::Box3i};

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename = RivenGrains)]
pub struct RivenGrainsGD {
    grid: Option<Grid>,
}

#[godot_api]
impl RivenGrainsGD {
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn release_pile(
        &mut self,
        side: i32,
        seed: u32,
        active: bool,
        material: u8,
        radius: i32,
        height: i32,
        deck: i32,
    ) -> bool {
        let Some(grid) = Grid::pile(side as usize, seed, active, material, radius, height, deck)
        else {
            return false;
        };
        self.grid = Some(grid);
        true
    }

    #[func]
    fn set_rock(&mut self, origin: Vector3i, size: Vector3i, present: bool) -> bool {
        self.grid.as_mut().is_some_and(|grid| {
            grid.fill(
                Box3i::from_coords(origin.x, origin.y, origin.z, size.x, size.y, size.z),
                if present {
                    voxel_core::destruction::grains::ROCK
                } else {
                    0
                },
            )
        })
    }

    #[func]
    fn step(&mut self, #[opt(default = true)] allow_sleep: bool) -> PackedInt32Array {
        let Some(g) = self.grid.as_mut() else {
            return PackedInt32Array::new();
        };
        let s = if allow_sleep {
            g.step()
        } else {
            g.step_awake()
        };
        PackedInt32Array::from(
            [s.moved, s.visited, s.blocks, s.conflicts]
                .map(|n| n as i32)
                .as_slice(),
        )
    }

    #[func]
    fn same_cells(&self, other: Gd<RivenGrainsGD>) -> bool {
        self.grid
            .as_ref()
            .is_some_and(|g| other.bind().grid.as_ref().is_some_and(|b| g.same_cells(b)))
    }

    #[func]
    fn inventory(&self) -> PackedInt64Array {
        self.grid
            .as_ref()
            .map(|g| PackedInt64Array::from(g.inventory().as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn profile(&self) -> PackedInt32Array {
        self.grid
            .as_ref()
            .map(|g| PackedInt32Array::from(g.profile().as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn instance_buffer(&self) -> PackedFloat32Array {
        let Some(g) = self.grid.as_ref() else {
            return PackedFloat32Array::new();
        };
        let points = g.particles();
        let mut out = Vec::with_capacity(points.len() * 12);
        for [x, y, z, _] in points {
            out.extend([
                1.,
                0.,
                0.,
                x as f32 + 0.5,
                0.,
                1.,
                0.,
                y as f32 + 0.5,
                0.,
                0.,
                1.,
                z as f32 + 0.5,
            ]);
        }
        PackedFloat32Array::from(out.as_slice())
    }
}
