//! Godot adapter for a closed voxel water domain.
use godot::prelude::*;
use voxel_core::destruction::cave::Cave;

#[derive(GodotClass)]
#[class(base=RefCounted,init,rename=RivenCaveWater)]
pub struct RivenCaveWaterGD {
    #[init(val = Cave::quarry())]
    world: Cave,
}

fn point(p: Vector3i) -> [usize; 3] {
    [p.x as usize, p.y as usize, p.z as usize]
}

#[godot_api]
impl RivenCaveWaterGD {
    #[func]
    fn configure(&mut self, size: Vector3i, cells: PackedInt32Array) -> bool {
        let Some(world) = Cave::from_cells(point(size), cells.as_slice()) else {
            return false;
        };
        self.world = world;
        true
    }

    #[func]
    fn dimensions(&self) -> Vector3i {
        let [x, y, z] = self.world.size();
        Vector3i::new(x as i32, y as i32, z as i32)
    }

    #[func]
    fn edit(&mut self, lo: Vector3i, hi: Vector3i, rock: bool) -> i32 {
        self.world
            .edit(point(lo), point(hi), rock)
            .map_or(-1, |n| n as i32)
    }

    #[func]
    fn advance(&mut self, expected: i64) -> i64 {
        u32::try_from(expected)
            .ok()
            .and_then(|t| self.world.advance(t))
            .map_or(-1, i64::from)
    }

    #[func]
    fn region(&self, cell: Vector3i) -> i32 {
        self.world.region(point(cell)).map_or(-1, |v| v as i32)
    }

    #[func]
    fn regions(&self) -> i32 {
        self.world.regions() as i32
    }

    #[func]
    fn measure(&self, lo: Vector3i, hi: Vector3i) -> PackedInt64Array {
        self.world
            .measure(point(lo), point(hi))
            .map(|a| PackedInt64Array::from(&a[..]))
            .unwrap_or_default()
    }

    #[func]
    fn page(&self, id: i32) -> PackedByteArray {
        self.world
            .page(id as usize)
            .map(|a| PackedByteArray::from(a.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn columns(&self, start: i32, end: i32) -> PackedFloat32Array {
        PackedFloat32Array::from(self.world.columns(start as usize, end as usize).as_slice())
    }

    #[func]
    fn snapshot(&self) -> PackedByteArray {
        PackedByteArray::from(self.world.snapshot().as_slice())
    }

    #[func]
    fn restore(&mut self, bytes: PackedByteArray) -> i64 {
        let Some(world) = Cave::restore(bytes.as_slice()) else {
            return -1;
        };
        self.world = world;
        self.world.tick().into()
    }
}
