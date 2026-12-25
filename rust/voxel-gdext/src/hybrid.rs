//! Experimental member-level fracture. The caller owns Jolt publication.
use godot::prelude::*;
use std::sync::Arc;
use voxel_core::destruction::{
    bond_trial,
    hybrid::{Assembly, Path, Template},
};

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename=RivenHybridRoom)]
pub struct HybridRoom {
    asset: Option<Arc<Template>>,
    live: Option<Assembly>,
}

#[godot_api]
impl HybridRoom {
    #[func]
    fn bake_bounds(&mut self, bounds: PackedInt32Array) -> i64 {
        let Some(asset) = Template::bake(bounds.as_slice()) else {
            return -1;
        };
        let bytes = asset.payload_bytes();
        self.asset = Some(asset);
        self.live = None;
        bytes as i64
    }

    #[func]
    fn instance(&self, #[opt(default = 2)] mode: i32) -> Option<Gd<Self>> {
        let path = match mode {
            0 => Path::Authored,
            1 => Path::Voxel,
            2 => Path::Hybrid,
            _ => return None,
        };
        let asset = self.asset.clone()?;
        let live = Some(Assembly::new(asset.clone(), path));
        Some(Gd::from_object(Self {
            asset: Some(asset),
            live,
        }))
    }

    #[func]
    fn change(&mut self, revision: i64, command: PackedInt32Array) -> PackedInt64Array {
        self.live
            .as_mut()
            .and_then(|a| a.apply(revision, command.as_slice()))
            .map(|r| PackedInt64Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn accept(&mut self, token: i64) -> bool {
        self.live.as_mut().is_some_and(|a| a.accept(token))
    }

    #[func]
    fn member_boxes(&self, member: i32) -> PackedInt32Array {
        self.live
            .as_ref()
            .and_then(|a| a.boxes(member as usize))
            .map(|r| PackedInt32Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn partition(&self) -> PackedInt32Array {
        self.live
            .as_ref()
            .map(|a| PackedInt32Array::from(a.partition().as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn bond_controls() -> PackedFloat64Array {
        PackedFloat64Array::from(bond_trial::trial().as_slice())
    }
}
