//! Immutable, world-local physical profiles. Mesh slots are presentation data.
//! IDs 1–6 belong to the legacy format. Extension IDs are explicit and dense.
use super::damage::{Material, MATERIALS, REFERENCE_DENSITY};
use serde::Deserialize;
use std::sync::{Arc, LazyLock};

const KEYS: [&str; 6] = [
    "core:stone",
    "core:wood",
    "core:brick",
    "core:concrete",
    "core:metal",
    "core:glass",
];
const LIMIT: usize = 64;
/// Directional bending limits at the pack's dry reference condition.
#[derive(Clone, Copy, Debug, serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timber {
    pub parallel_pa: u32,
    pub transverse_pa: u32,
    pub wet_strength_pct: u8,
    pub wet_mass_pct: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pack {
    schema: u8,
    materials: Vec<Entry>,
    reactions: Vec<Reaction>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: u8,
    key: String,
    physics: Material,
    timber: Option<Timber>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reaction {
    input: String,
    heat_threshold: u8,
    output: String,
}

#[derive(Debug)]
pub struct Catalogue {
    keys: Vec<String>,
    profiles: Vec<Material>,
    timber: Vec<Option<Timber>>,
    legacy_bonds: bool,
    // At most one deterministic heat rule per input. Water absorbs a pulse.
    rules: Vec<Option<(u8, u8)>>,
    manifest: Vec<u8>,
}

impl Catalogue {
    pub fn legacy() -> Arc<Self> {
        static LEGACY: LazyLock<Arc<Catalogue>> = LazyLock::new(|| Arc::new(Catalogue::base()));
        LEGACY.clone()
    }

    fn base() -> Self {
        Self {
            keys: KEYS.map(str::to_owned).into(),
            profiles: MATERIALS.to_vec(),
            timber: vec![None; KEYS.len()],
            legacy_bonds: true,
            rules: vec![None; KEYS.len()],
            manifest: Vec::new(),
        }
    }

    /// The demo pack is also available to standalone hosts.
    pub fn coast() -> Result<Arc<Self>, &'static str> {
        static COAST: LazyLock<Result<Arc<Catalogue>, &'static str>> =
            LazyLock::new(|| Catalogue::compile(include_str!("coast.json")));
        COAST.clone()
    }

    pub fn compile(json: &str) -> Result<Arc<Self>, &'static str> {
        if json.len() > 65536 {
            return Err("material pack too large");
        }
        let mut pack: Pack = serde_json::from_str(json).map_err(|_| "invalid material pack")?;
        if !matches!(pack.schema, 1 | 2)
            || pack.materials.len() + KEYS.len() > LIMIT
            || pack.reactions.len() > LIMIT
        {
            return Err("unsupported pack schema or size");
        }
        let mut result = Self::base();
        pack.materials.sort_unstable_by_key(|m| m.id);
        for entry in pack.materials {
            let m = entry.physics;
            let valid = |word: &str| {
                !word.is_empty()
                    && word
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            };
            if entry.id as usize != result.keys.len() + 1
                || entry.key.len() > 64
                || !entry
                    .key
                    .split_once(':')
                    .is_some_and(|(ns, key)| ns != "core" && valid(ns) && valid(key))
                || result.keys.contains(&entry.key)
            {
                return Err("invalid or duplicate material ID or key");
            }
            if !(1..=100_000).contains(&m.density_kg_m3)
                || !(1.0..=1.0e10).contains(&m.capacity_pa)
                || !(0.0..=1.0e9).contains(&m.onset_j)
                || !(1.0..=1.0e10).contains(&m.work_j_m3)
                || !(0.01..=100.0).contains(&m.penetration)
                || !(0.01..=100.0).contains(&m.pieces_per_m)
            {
                return Err("material parameter out of range");
            }
            if let Some(t) = entry.timber {
                if pack.schema != 2
                    || t.transverse_pa == 0
                    || t.transverse_pa > t.parallel_pa
                    || !(1..=100).contains(&t.wet_strength_pct)
                    || t.wet_mass_pct < 100
                {
                    return Err("invalid timber profile");
                }
            }
            result.timber.push(entry.timber);
            result.keys.push(entry.key);
            result.profiles.push(m);
            result.rules.push(None);
        }
        for rule in pack.reactions {
            let input = result.id(&rule.input).ok_or("unknown reaction input")?;
            let output = result.id(&rule.output).ok_or("unknown reaction output")?;
            let slot = &mut result.rules[input as usize - 1];
            if input == output || rule.heat_threshold == 0 || slot.is_some() {
                return Err("ambiguous or invalid heat rule");
            }
            *slot = Some((rule.heat_threshold, output));
        }
        // Canonical table in ID order, including the built-in physical profiles.
        // Compare the actual bytes at connection and load, without hash collisions.
        result.legacy_bonds = pack.schema == 1;
        result.manifest = if result.legacy_bonds {
            serde_json::to_vec(&(pack.schema, &result.keys, &result.profiles, &result.rules))
        } else {
            if result.timber.iter().all(Option::is_none) {
                return Err("schema 2 requires timber profiles");
            }
            serde_json::to_vec(&(
                pack.schema,
                &result.keys,
                &result.profiles,
                &result.rules,
                &result.timber,
            ))
        }
        .map_err(|_| "invalid material manifest")?;
        Ok(Arc::new(result))
    }

    pub fn manifest(&self) -> &[u8] {
        &self.manifest
    }
    pub fn id(&self, key: &str) -> Option<u8> {
        self.keys
            .iter()
            .position(|v| v == key)
            .map(|i| (i + 1) as u8)
    }
    pub fn key(&self, id: u8) -> Option<&str> {
        self.keys
            .get(usize::from(id.checked_sub(1)?))
            .map(String::as_str)
    }
    pub fn material(&self, id: i32) -> Option<Material> {
        self.profiles
            .get(usize::try_from(id).ok()?.checked_sub(1)?)
            .copied()
    }
    pub fn timber(&self, id: u8) -> Option<Timber> {
        *self.timber.get(usize::from(id.checked_sub(1)?))?
    }
    pub(super) fn has_grain(&self, id: u8) -> bool {
        // Schema 1 treated extension slot 7 as charred wood in every pack.
        id == 2 || (self.legacy_bonds && id == 7) || self.timber(id).is_some()
    }
    pub fn density_scale(&self, id: i32) -> Option<f32> {
        Some(self.material(id)?.density_kg_m3 as f32 / REFERENCE_DENSITY as f32)
    }
    pub(super) fn rule(&self, id: u8) -> Option<(u8, u8)> {
        *self.rules.get(usize::from(id.checked_sub(1)?))?
    }
    pub(super) fn max_id(&self) -> u8 {
        self.profiles.len() as u8
    }
}

/// Only modified solids have entries. No timer, global scan or random stream.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct ElementState {
    pub material: u8,
    pub heat: u8,
    pub moisture: u8,
    pub damage: u8,
}

impl ElementState {
    /// Damage survives cooling until repair. A completed reaction creates a
    /// new material with its own strength and no inherited heat.
    pub(super) fn pulse(&mut self, water: bool, threshold: u8) -> bool {
        if water {
            self.heat = 0;
            self.moisture = 1;
        } else if self.moisture != 0 {
            self.moisture = 0;
        } else {
            self.heat = self.heat.saturating_add(1);
            if self.heat >= threshold {
                *self = Self::default();
                return true;
            }
            self.damage = self.damage.max(self.heat);
        }
        if self.heat == 0 && self.moisture == 0 && self.damage == 0 {
            *self = Self::default();
        }
        false
    }
}
