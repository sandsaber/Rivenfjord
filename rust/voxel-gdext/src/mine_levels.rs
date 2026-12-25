//! Host conversion for the stacked water experiment.
use godot::prelude::*;
use voxel_core::destruction::mine_levels::MineLevels;

#[derive(GodotClass)]
#[class(base=RefCounted,init,rename=RivenMineLevels)]
pub struct RivenMineLevelsGD {
    world: MineLevels,
}

#[godot_api]
impl RivenMineLevelsGD {
    #[func]
    fn strike(&mut self, level: i32, cell: Vector2i, size: Vector2i) -> i32 {
        self.world
            .strike(
                level as usize,
                cell.x as usize,
                cell.y as usize,
                size.x as usize,
                size.y as usize,
            )
            .map_or(-1, |v| v as i32)
    }

    #[func]
    fn advance(
        &mut self,
        expected: i64,
        #[opt(default = false)] reference: bool,
    ) -> PackedInt64Array {
        u32::try_from(expected)
            .ok()
            .and_then(|t| {
                if reference {
                    self.world.advance_reference(t)
                } else {
                    self.world.advance(t)
                }
            })
            .map(|a| PackedInt64Array::from(&a[..]))
            .unwrap_or_default()
    }

    #[func]
    fn slab(&self, level: i32) -> PackedByteArray {
        self.world
            .slab(level as usize)
            .map(|a| PackedByteArray::from(a.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn water_surface(&self, level: i32) -> PackedFloat32Array {
        self.world
            .surface(level as usize)
            .map(|a| PackedFloat32Array::from(a.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn parcels(&self) -> PackedInt64Array {
        PackedInt64Array::from(self.world.parcels().as_slice())
    }

    #[func]
    fn snapshot(&self) -> PackedByteArray {
        self.world
            .snapshot()
            .map(|a| PackedByteArray::from(a.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn restore(&mut self, bytes: PackedByteArray) -> i64 {
        let Some(world) = MineLevels::restore(bytes.as_slice()) else {
            return -1;
        };
        self.world = world;
        self.world.tick().into()
    }
}
