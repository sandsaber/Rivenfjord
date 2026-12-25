//! Synchronous adapter for a local coupled deck. Godot retains the rigid bodies.
use crate::destruction::RivenVolumeGD;
use godot::prelude::*;
use voxel_core::destruction::{
    catalogue::Catalogue,
    deck_dispatch::{Backend, Dispatch, Kernel, Pair},
    wet_deck::{Checkpoint, Deck, Support},
};

#[derive(GodotClass)]
#[class(base=RefCounted, init, rename = RivenWetDeck)]
pub struct RivenWetDeckGD {
    deck: Option<Deck>,
    saved: Option<Checkpoint>,
    pair: Option<Pair>,
    busy: bool,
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
        #[opt(default = false)] active: bool,
    ) -> bool {
        if self.busy {
            return false;
        }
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

    /// Start the single helper outside the timed replay.
    #[func]
    fn start_helper(&mut self) -> bool {
        if self.busy {
            return false;
        }
        if self.pair.is_none() {
            self.pair = Pair::start().ok();
        }
        self.pair.is_some()
    }

    /// The callback is a trusted synchronous compute backend for this
    /// experiment. Never keep a Godot borrow across its invocation.
    #[func(gd_self)]
    fn dispatch_step(
        mut this: Gd<Self>,
        samples: PackedFloat32Array,
        mode: i32,
        compute: Callable,
        audit: bool,
    ) -> PackedInt64Array {
        let (mut deck, mut pair) = {
            let mut owner = this.bind_mut();
            if owner.busy
                || !(0..=3).contains(&mode)
                || (mode == 1 && owner.pair.is_none())
                || (mode == 2 && !compute.is_valid())
            {
                return PackedInt64Array::new();
            }
            let Some(deck) = owner.deck.take() else {
                return PackedInt64Array::new();
            };
            owner.busy = true;
            (deck, owner.pair.take())
        };
        let mut call = |kernel: Kernel, input: &[i32], n: usize| {
            let packet = PackedInt32Array::from(input);
            let args = Array::from_iter([
                (kernel as i32).to_variant(),
                packet.to_variant(),
                (n as i64).to_variant(),
            ]);
            compute
                .callv(&args)
                .try_to::<PackedInt32Array>()
                .ok()
                .map(|r| r.as_slice().to_vec())
        };
        let backend = match (mode, pair.as_mut()) {
            (1, Some(p)) => Backend::Two(p),
            (2, _) => Backend::Compute(&mut call),
            (3, _) => Backend::Packed,
            _ => Backend::Direct,
        };
        let mut route = Dispatch::new(backend, audit);
        let result = deck
            .step_with(samples.as_slice(), &mut route)
            .map(|mut row| {
                row.push(route.rejected as i64);
                row.extend(route.calls.map(|v| v as i64));
                row.extend(route.ns.map(|v| v as i64));
                row.extend(route.bytes.map(|v| v as i64));
                PackedInt64Array::from(row.as_slice())
            })
            .unwrap_or_default();
        let mut owner = this.bind_mut();
        owner.pair = pair;
        owner.deck = Some(deck);
        owner.busy = false;
        result
    }

    #[func]
    fn save_field(&self) -> PackedByteArray {
        self.deck
            .as_ref()
            .and_then(Deck::save_field)
            .map(|data| PackedByteArray::from(data.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn load_field(&mut self, bytes: PackedByteArray) -> i32 {
        self.deck
            .as_mut()
            .and_then(|d| d.load_field(bytes.as_slice()))
            .unwrap_or(-1)
    }

    #[func]
    fn capture(&mut self) -> bool {
        if self.busy {
            return false;
        }
        self.saved = self.deck.as_ref().and_then(Deck::checkpoint);
        self.saved.is_some()
    }

    #[func]
    fn restore(&mut self) -> bool {
        if self.busy {
            return false;
        }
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
