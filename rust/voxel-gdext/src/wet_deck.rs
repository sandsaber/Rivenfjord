//! Synchronous adapter for a local coupled deck. Godot retains the rigid bodies.
use crate::destruction::RivenVolumeGD;
use godot::prelude::*;
use voxel_core::destruction::{
    catalogue::Catalogue,
    wet_deck::{Checkpoint, Deck, Support},
};

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename = RivenWetDeck)]
pub struct RivenWetDeckGD {
    deck: Option<Deck>,
    saved: Option<Checkpoint>,
}

#[godot_api]
impl RivenWetDeckGD {
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn configure(
        &mut self,
        source: Gd<RivenVolumeGD>,
        json: GString,
        key: GString,
        wet: bool,
        support: i32,
        braced: bool,
        active: bool,
    ) -> bool {
        let Some(base) = source.bind().stock_blueprint() else {
            return false;
        };
        let Ok(pack) = Catalogue::compile(&json.to_string()) else {
            return false;
        };
        let support = match support {
            0 => Support::Loaded,
            1 => Support::Intact,
            2 => Support::Repaired,
            _ => return false,
        };
        let Some(deck) = Deck::new(&base, pack, &key.to_string(), wet, support, braced, active)
        else {
            return false;
        };
        self.deck = Some(deck);
        self.saved = None;
        true
    }

    #[func]
    fn step(&mut self, samples: PackedFloat32Array) -> PackedInt64Array {
        self.deck
            .as_mut()
            .and_then(|d| d.step(samples.as_slice()))
            .map(|r| PackedInt64Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn capture(&mut self) -> bool {
        self.saved = self.deck.as_ref().and_then(Deck::checkpoint);
        self.saved.is_some()
    }

    #[func]
    fn restore(&mut self) -> bool {
        let Some(d) = self.saved.as_ref().and_then(Checkpoint::resume) else {
            return false;
        };
        self.deck = Some(d);
        true
    }

    #[func]
    fn surface(&self) -> PackedFloat32Array {
        self.deck
            .as_ref()
            .map(|d| PackedFloat32Array::from(d.surface()))
            .unwrap_or_default()
    }

    #[func]
    fn bed(&self) -> PackedFloat32Array {
        self.deck
            .as_ref()
            .map(|d| PackedFloat32Array::from(d.bed().as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn particles(&self) -> PackedInt32Array {
        self.deck
            .as_ref()
            .map(|d| PackedInt32Array::from(d.particles().as_flattened()))
            .unwrap_or_default()
    }

    #[func]
    fn forces(&self) -> PackedFloat32Array {
        self.deck
            .as_ref()
            .map(|d| PackedFloat32Array::from(d.forces()))
            .unwrap_or_default()
    }

    #[func]
    fn same_state(&self, other: Gd<RivenWetDeckGD>) -> bool {
        self.deck
            .as_ref()
            .is_some_and(|a| other.bind().deck.as_ref().is_some_and(|b| a.same_state(b)))
    }
}
