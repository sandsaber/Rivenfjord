use godot::prelude::*;
use riven_crowd::CrowdGrid;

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
    fn configure_routes(
        &mut self,
        width: i32,
        directions: PackedByteArray,
        goals: PackedByteArray,
    ) -> bool {
        width > 0
            && self
                .field
                .configure_routes(width as usize, directions.as_slice(), goals.as_slice())
    }

    #[func]
    fn advance_assigned(
        &mut self,
        starts: PackedInt32Array,
        goals: PackedByteArray,
    ) -> PackedInt32Array {
        match self
            .field
            .advance_assigned(starts.as_slice(), goals.as_slice())
        {
            Some(targets) => PackedInt32Array::from(targets.as_slice()),
            None => PackedInt32Array::new(),
        }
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
