use crate::destruction::RivenVolumeGD;
use godot::prelude::*;
use std::sync::Arc;
use voxel_core::destruction::{
    catalogue::Catalogue,
    timber::{Beam, Condition},
    volume::Blueprint,
};

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename = RivenTimberBeam)]
pub struct RivenTimberBeamGD {
    template: Option<(Arc<Blueprint>, Arc<Catalogue>)>,
    beam: Option<Beam>,
}

#[godot_api]
impl RivenTimberBeamGD {
    #[func]
    fn configure(&mut self, source: Gd<RivenVolumeGD>, json: GString) -> bool {
        let Some(base) = source.bind().stock_blueprint() else {
            return false;
        };
        let Ok(pack) = Catalogue::compile(&json.to_string()) else {
            return false;
        };
        self.template = Some((base, pack));
        self.beam = None;
        true
    }

    #[func]
    fn begin_beam(&mut self, key: GString, axis: u8) -> bool {
        let Some((base, pack)) = &self.template else {
            return false;
        };
        let Ok(beam) = Beam::new(base, pack.clone(), &key.to_string(), axis) else {
            return false;
        };
        self.beam = Some(beam);
        true
    }

    #[func]
    fn set_condition(&mut self, finish: u8, wet: bool, damage_pct: u8) -> bool {
        self.beam.as_mut().is_some_and(|b| {
            b.set_condition(Condition {
                finish,
                wet,
                damage_pct,
            })
            .is_ok()
        })
    }

    #[func]
    fn inspect_beam(&self, gravity: bool) -> VarDictionary {
        let mut out = VarDictionary::new();
        let Some(beam) = &self.beam else {
            return out;
        };
        let Ok(c) = beam.capacity(gravity) else {
            return out;
        };
        let state = beam.condition();
        out.set("key", beam.key());
        out.set("axis", beam.axis());
        out.set("finish", state.finish);
        out.set("wet", state.wet);
        out.set("damage", state.damage_pct);
        out.set("mass_kg", c.mass_kg);
        out.set("strength_pa", c.strength_pa);
        out.set("failure_n", c.failure_n);
        let counts: Vec<i32> = beam
            .parts()
            .iter()
            .map(|p| p.solid_count() as i32)
            .collect();
        out.set("cells", &PackedInt32Array::from(counts.as_slice()));
        out
    }

    #[func]
    fn apply_load(&mut self, force_n: f64, gravity: bool) -> i32 {
        self.beam
            .as_mut()
            .and_then(|b| b.apply_load(force_n, gravity).ok())
            .map_or(-1, i32::from)
    }

    #[func]
    fn save_beam(&self) -> PackedByteArray {
        self.beam
            .as_ref()
            .and_then(|b| b.save().ok())
            .map(|bytes| PackedByteArray::from(bytes.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn restore_beam(&mut self, bytes: PackedByteArray) -> bool {
        let Some((base, pack)) = &self.template else {
            return false;
        };
        let Ok(beam) = Beam::restore(base, pack.clone(), bytes.as_slice()) else {
            return false;
        };
        self.beam = Some(beam);
        true
    }
}
