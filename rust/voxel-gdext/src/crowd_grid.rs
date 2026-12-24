use godot::prelude::*;
use voxel_core::terrain::crowd_grid::CrowdGrid;

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename = RivenCrowdGrid)]
pub struct RivenCrowdGridGD {
    field: CrowdGrid,
}

#[godot_api]
impl RivenCrowdGridGD {
    #[func]
    fn configure(&mut self, width: i32, blocked: PackedByteArray, exits: PackedInt32Array) -> bool {
        width > 0
            && self
                .field
                .configure(width as usize, blocked.as_slice(), exits.as_slice())
    }

    #[func]
    fn advance_balanced(&mut self, starts: PackedInt32Array) -> PackedInt32Array {
        match self.field.advance_balanced(starts.as_slice()) {
            Some(targets) => PackedInt32Array::from(targets.as_slice()),
            None => PackedInt32Array::new(),
        }
    }

    #[func]
    fn advance(&mut self, starts: PackedInt32Array) -> PackedInt32Array {
        match self.field.advance(starts.as_slice()) {
            Some(targets) => PackedInt32Array::from(targets.as_slice()),
            None => PackedInt32Array::new(),
        }
    }
}
