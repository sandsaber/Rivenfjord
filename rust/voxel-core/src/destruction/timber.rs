//! Simply supported rectangular stock. The midspan joint carries a point load.
//! The beam owns its physical identity, finish and damage across both crops.
use super::{
    catalogue::Catalogue,
    deck_dispatch::{Dispatch, Kernel},
    volume::{position, Blueprint, Mode, Volume},
};
use crate::math::{Box3i, Vector3i};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition {
    pub finish: u8,
    pub wet: bool,
    /// Permanent loss of bending strength at the centre, in percent.
    pub damage_pct: u8,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capacity {
    pub mass_kg: f64,
    pub strength_pa: f64,
    pub failure_n: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    version: u8,
    key: String,
    axis: u8,
    state: Condition,
    deltas: Vec<Vec<u8>>,
}

pub struct Beam {
    key: String,
    id: u8,
    axis: u8,
    state: Condition,
    stock: Volume,
    bounds: Box3i,
    parts: Vec<Volume>,
}

impl Beam {
    /// The stock runs along local X. Grain may follow X, Y or Z.
    pub fn new(
        base: &Arc<Blueprint>,
        pack: Arc<Catalogue>,
        key: &str,
        axis: u8,
    ) -> Result<Self, &'static str> {
        let id = pack.id(key).ok_or("unknown timber key")?;
        if axis > 2 || pack.timber(id).is_none() || base.sample_count() > 262_144 {
            return Err("invalid timber or stock");
        }
        let mut stock = base.instance_with_catalogue(Mode::Cubes, pack);
        stock.grain_axis = Some(axis as usize);
        let mut lo = stock.size;
        let mut hi = Vector3i::zero();
        for (i, &sample) in stock.field.iter().enumerate() {
            if sample < 0 {
                let p = position(i, stock.size);
                lo = lo.min(p);
                hi = hi.max(p + Vector3i::splat(1));
            }
        }
        let bounds = Box3i::from_min_max(lo, hi);
        if bounds.size.x < 2
            || bounds.size.x % 2 != 0
            || bounds.size.volume_u64() != stock.solid_count() as u64
        {
            return Err("expected full rectangular stock with even span");
        }
        Ok(Self {
            key: key.to_owned(),
            id,
            axis,
            state: Condition::default(),
            stock,
            bounds,
            parts: Vec::new(),
        })
    }

    pub fn condition(&self) -> Condition {
        self.state
    }
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn axis(&self) -> u8 {
        self.axis
    }
    pub fn parts(&self) -> &[Volume] {
        if self.parts.is_empty() {
            std::slice::from_ref(&self.stock)
        } else {
            &self.parts
        }
    }

    pub fn set_condition(&mut self, state: Condition) -> Result<(), &'static str> {
        if !self.parts.is_empty() || state.damage_pct > 100 {
            return Err("invalid condition or already split");
        }
        self.state = state;
        Ok(())
    }

    /// Critical external force from M = F L / 4 + m g L / 8.
    pub fn capacity(&self, gravity: bool) -> Result<Capacity, &'static str> {
        let table = self.stock.catalogue();
        let timber = table.timber(self.id).ok_or("missing timber profile")?;
        let density = table
            .material(self.id.into())
            .ok_or("missing material")?
            .density_kg_m3;
        let size = self.bounds.size;
        let pitch = f64::from(self.stock.blueprint().pitch());
        let span = f64::from(size.x) * pitch;
        let height = f64::from(size.y) * pitch;
        let width = f64::from(size.z) * pitch;
        let mut mass_kg = span * height * width * f64::from(density);
        let mut strength_pa = f64::from(if self.axis == 0 {
            timber.parallel_pa
        } else {
            timber.transverse_pa
        });
        if self.state.wet {
            strength_pa *= f64::from(timber.wet_strength_pct) / 100.;
            mass_kg *= f64::from(timber.wet_mass_pct) / 100.;
        }
        strength_pa *= f64::from(100 - self.state.damage_pct) / 100.;
        let section = width * height.powi(2) / 6.;
        let weight = if gravity { mass_kg * 9.81 } else { 0. };
        let failure_n = (4. * section * strength_pa / span - weight / 2.).max(0.);
        Ok(Capacity {
            mass_kg,
            strength_pa,
            failure_n,
        })
    }

    /// Only a new split returns true. Transfer every sample exactly once.
    pub fn apply_load(&mut self, force_n: f64, gravity: bool) -> Result<bool, &'static str> {
        if !force_n.is_finite() || force_n < 0. {
            return Err("invalid load");
        }
        self.apply_routed(force_n, gravity, None)
    }

    pub(super) fn apply_routed(
        &mut self,
        force_n: f64,
        gravity: bool,
        route: Option<&mut Dispatch<'_>>,
    ) -> Result<bool, &'static str> {
        if !self.parts.is_empty() || force_n < self.capacity(gravity)?.failure_n {
            return Ok(false);
        }
        self.split(route)?;
        Ok(true)
    }

    fn split(&mut self, route: Option<&mut Dispatch<'_>>) -> Result<(), &'static str> {
        let mut halves = [Vec::new(), Vec::new()];
        let mid = self.bounds.position.x + self.bounds.size.x / 2;
        if let Some(worker) = route.filter(|r| r.routed()) {
            let mut field = vec![self.stock.size.x, self.stock.size.y, mid];
            field.extend(self.stock.field.iter().map(|&s| i32::from(s)));
            let labels = worker
                .run(Kernel::Fracture, field)
                .ok_or("split dispatch failed")?;
            for (i, label) in labels.into_iter().enumerate() {
                if label != 0 {
                    halves[(label - 1) as usize].push(i as u32);
                }
            }
        } else {
            for (i, &sample) in self.stock.field.iter().enumerate() {
                if sample < 0 {
                    halves[usize::from(position(i, self.stock.size).x >= mid)].push(i as u32);
                }
            }
        }
        let mut left = self.bounds;
        left.size.x /= 2;
        let mut right = left;
        right.position.x = mid;
        let mut owners = vec![0; self.stock.blueprint().sample_count()];
        self.parts = self.stock.extract(
            &[(left, &halves[0]), (right, &halves[1])],
            &mut owners,
            true,
        )?;
        Ok(())
    }

    pub fn save(&self) -> Result<Vec<u8>, &'static str> {
        let snapshot = Snapshot {
            version: 1,
            key: self.key.clone(),
            axis: self.axis,
            state: self.state,
            deltas: self.parts().iter().map(Volume::delta).collect(),
        };
        serde_json::to_vec(&snapshot)
            .map(|raw| super::archive::pack(b"RVB1", &raw))
            .map_err(|_| "invalid timber snapshot")
    }

    /// Rebuild the legal partition so a duplicated or reversed crop is rejected.
    pub fn restore(
        base: &Arc<Blueprint>,
        pack: Arc<Catalogue>,
        data: &[u8],
    ) -> Result<Self, &'static str> {
        let raw = super::archive::unpack(b"RVB1", data, 16 * 1024 * 1024)?;
        let s: Snapshot = serde_json::from_slice(&raw).map_err(|_| "invalid timber snapshot")?;
        if s.version != 1 || !(1..=2).contains(&s.deltas.len()) {
            return Err("invalid timber header");
        }
        let mut beam = Self::new(base, pack, &s.key, s.axis)?;
        beam.set_condition(s.state)?;
        if s.deltas.len() == 2 {
            beam.split(None)?;
        }
        for (expected, bytes) in beam.parts().iter().zip(&s.deltas) {
            let actual = expected.fork_delta(bytes)?;
            if actual.delta() != expected.delta() {
                return Err("unexpected timber partition");
            }
        }
        Ok(beam)
    }
}
