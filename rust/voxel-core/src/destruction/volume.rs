//! An immutable source field shared by instances, with copy-on-write edits.
//! Distances use 1/256 of a cell so smooth and cube meshing share one grid.
use super::catalogue::{Catalogue, ElementState};
use super::field::Field;
use super::ground::GroundContact;
use super::samples::Samples;
use super::source::{SourceMesh, SHEET_THICKNESS};
use super::support::{
    analyze_occupancy_impl, analyze_occupancy_separate_macro_islands, SupportConfig, SupportError,
};
use crate::math::{
    conv::{ceil_to_int, floor_to_int, vec3i_to_vec3f as float},
    vector3::math as v,
    Box3i, Vector3f, Vector3i,
};
use std::collections::BTreeSet;
use std::sync::Arc;

pub const MAX_SAMPLES: usize = 1 << 22;
pub const TILE: i32 = 16;
pub const MAX_AXIS: i32 = 512;
pub const GUARD: i32 = 2;
/// The original RVD1 palette. Extended IDs require a manifest.
pub const MAX_MATERIAL: u8 = 6;
pub(super) const MAX_ELEMENTS: usize = 65536;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exposure {
    Heat,
    Water,
}
pub(super) const AIR: i16 = i16::MAX;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Smooth,
    Cubes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operation {
    Cut,
    Build(u8),
    Restore,
    /// Consume only the product of the wood heat reaction.
    BurnChar(u8),
}

pub enum Brush<'a> {
    Sphere(f32),
    Box(Vector3f),
    Capsule {
        end: Vector3f,
        radius: f32,
    },
    /// A closed, oriented model in brush-local metres.
    Stamp(&'a SourceMesh),
}

fn finite(p: Vector3f) -> bool {
    p.x.is_finite() && p.y.is_finite() && p.z.is_finite()
}

impl Brush<'_> {
    pub(super) fn bounds(&self, center: Vector3f) -> Result<(Vector3f, Vector3f), &'static str> {
        let (lo, hi) = match *self {
            Self::Sphere(r) => (center - Vector3f::splat(r), center + Vector3f::splat(r)),
            Self::Box(e) => (center - e, center + e),
            Self::Capsule { end, radius } => {
                if !finite(end) || radius <= 0.0 {
                    return Err("invalid capsule");
                }
                (
                    v::min(center, end) - Vector3f::splat(radius),
                    v::max(center, end) + Vector3f::splat(radius),
                )
            }
            Self::Stamp(mesh) => {
                if mesh.is_sheet() {
                    return Err("brush needs a solid: thicken the sheet for a pitch first");
                }
                let (a, b) = mesh.bounds();
                (center + a, center + b)
            }
        };
        if !finite(center)
            || !finite(lo)
            || !finite(hi)
            || lo.x >= hi.x
            || lo.y >= hi.y
            || lo.z >= hi.z
            || v::length_squared(hi - lo) > 1.0e16
        {
            return Err("brush needs finite positive dimensions");
        }
        Ok((lo, hi))
    }

    /// Signed distance in metres. A stamp keeps a feature thinner than the
    /// `pitch` of the field, as the bake of its source does.
    pub(super) fn distance(&self, p: Vector3f, center: Vector3f, pitch: f32) -> f32 {
        let q = p - center;
        match *self {
            Self::Sphere(radius) => v::length(q) - radius,
            Self::Box(extent) => {
                let d = v::abs(q) - extent;
                v::length(v::max(d, Vector3f::zero())) + d.x.max(d.y).max(d.z).min(0.0)
            }
            Self::Capsule { end, radius } => {
                let ab = end - center;
                let t =
                    (v::dot(q, ab) / v::length_squared(ab).max(f32::MIN_POSITIVE)).clamp(0.0, 1.0);
                v::length(q - ab * t) - radius
            }
            Self::Stamp(mesh) => mesh.baked_distance(q, pitch),
        }
    }
}

pub(super) fn count(size: Vector3i) -> Result<usize, &'static str> {
    if [size.x, size.y, size.z]
        .iter()
        .any(|d| !(1..=MAX_AXIS).contains(d))
    {
        return Err("invalid destruction grid extent");
    }
    let n = (size.x * size.y * size.z) as usize;
    if n > MAX_SAMPLES {
        return Err("destruction grid exceeds sample budget");
    }
    Ok(n)
}

#[inline]
pub(super) fn index(p: Vector3i, size: Vector3i) -> usize {
    (p.y + size.y * (p.x + size.x * p.z)) as usize
}

pub(super) fn position(i: usize, size: Vector3i) -> Vector3i {
    let n = i as i32;
    Vector3i::new(n / size.y % size.x, n % size.y, n / size.y / size.x)
}

#[derive(Debug)]
pub struct Blueprint {
    pub(super) source: Arc<SourceMesh>,
    pub(super) origin: Vector3f,
    pub(super) size: Vector3i,
    pub(super) pitch: f32,
    pub(super) padding: i32,
    pub(super) samples: Arc<Samples>,
    pub(super) solids: usize,
    /// What the original solid holds over what its samples do. A piece as
    /// thin as a cell can fill three times its volume in samples, and would
    /// weigh three times as much from the first cut on.
    pub(super) mass_scale: f32,
    pub(super) sections: std::sync::OnceLock<Vec<super::load::Moments>>,
    pub(super) identity: u64,
}

/// A validated dispatch layout, consumed exactly once on CPU or GPU.
pub struct BakePlan {
    source: Arc<SourceMesh>,
    origin: Vector3f,
    size: Vector3i,
    pitch: f32,
    padding: i32,
    identity: u64,
}

impl BakePlan {
    pub fn origin(&self) -> Vector3f {
        self.origin
    }
    pub fn size(&self) -> Vector3i {
        self.size
    }
    pub fn pitch(&self) -> f32 {
        self.pitch
    }
    pub fn source(&self) -> &SourceMesh {
        &self.source
    }
    pub fn fits_device(&self) -> bool {
        let n = self.size.x as usize * self.size.y as usize * self.size.z as usize;
        let faces = self.source.triangles().len();
        // The device measures the plain nearest face. Covered faces need the
        // winding test of the CPU path.
        !self.source.has_covered_faces() && n <= 65_536 && faces <= 640 && n * faces <= 26_127_360
    }

    /// Pick the smallest coarser pitch that fits the requested budget. If
    /// adaptive sampling is disabled, refuse the bake before allocating. An
    /// open sheet is thickened for the pitch that is left.
    pub fn prepare(
        source: Arc<SourceMesh>,
        requested: f32,
        margin: i32,
        adaptive: bool,
        identity: u64,
    ) -> Result<Self, &'static str> {
        if !requested.is_finite()
            || !(1.0e-5..=1.0e5).contains(&requested)
            || !(0..=32).contains(&margin)
        {
            return Err("invalid voxel pitch or build margin");
        }
        let (min, max) = source.bounds();
        let extent = max - min;
        let padding = GUARD + 1 + margin;
        let grid = |pitch: f32, extent: Vector3f| {
            let raw = ceil_to_int(extent / pitch);
            if raw.x.max(raw.y).max(raw.z) > MAX_AXIS {
                return None;
            }
            let size = raw + Vector3i::splat(2 * padding);
            count(size).ok().map(|_| size)
        };
        // What thickening can add to the bounds of a sheet at `pitch`. The
        // search for a pitch uses them, and does not rebuild the solid per step.
        // A vertex of a sharp crease moves up to four thicknesses, and either
        // side of the bounds can grow by that much.
        let searched = |pitch: f32| {
            if source.is_sheet() {
                extent + Vector3f::splat(8.0 * SHEET_THICKNESS * pitch)
            } else {
                extent
            }
        };
        let mut pitch = requested;
        if grid(pitch, searched(pitch)).is_none() && adaptive {
            let mut low = pitch;
            let mut high = extent.x.max(extent.y).max(extent.z);
            for _ in 0..28 {
                let mid = (low + high) * 0.5;
                if grid(mid, searched(mid)).is_some() {
                    high = mid
                } else {
                    low = mid
                }
            }
            pitch = high;
        }
        if !pitch.is_finite() || pitch > 1.0e5 {
            return Err("adaptive pitch exceeds supported range");
        }
        // The pitch is settled, so a sheet gets the thickness that goes with it.
        let source = source.solid_for(pitch)?;
        let (min, max) = source.bounds();
        let extent = max - min;
        let size = grid(pitch, extent)
            .ok_or("model exceeds sample budget, increase pitch or enable adaptive sampling")?;
        let origin = min + (extent - float(size - Vector3i::splat(1)) * pitch) * 0.5;
        Ok(Self {
            source,
            origin,
            size,
            pitch,
            padding,
            identity,
        })
    }

    pub fn finish(self, device: Option<&[f32]>) -> Result<Blueprint, &'static str> {
        self.finish_with_storage(device, true)
    }

    pub(super) fn finish_with_storage(
        self,
        device: Option<&[f32]>,
        compact: bool,
    ) -> Result<Blueprint, &'static str> {
        if let Some(data) = device {
            if !self.fits_device() || data.len() != count(self.size)? {
                return Err("unsupported device workload or field size");
            }
        }
        let Self {
            source,
            origin,
            size,
            pitch,
            padding,
            identity,
        } = self;
        let samples = source.grid_with_distances(origin, pitch, size, device)?;
        let solids = samples.iter().filter(|d| **d < 0).count();
        if solids == 0 {
            return Err("mesh contains no solid samples at this pitch");
        }
        let mass_scale = mass_scale(&source, solids, pitch);
        Ok(Blueprint {
            source,
            origin,
            size,
            pitch,
            padding,
            samples: Arc::new(Samples::new(samples, compact)),
            solids,
            mass_scale,
            sections: Default::default(),
            identity,
        })
    }
}

pub(super) fn mass_scale(source: &SourceMesh, solids: usize, pitch: f32) -> f32 {
    let scale = source.enclosed_volume() / (solids as f64 * f64::from(pitch).powi(3));
    // Shells that overlap enclose more than the solid. Trust them only where
    // they enclose less than the samples.
    let scale = if source.has_covered_faces() {
        scale.min(1.0)
    } else {
        scale
    };
    if scale.is_finite() && scale > 0.0 {
        scale as f32
    } else {
        1.0
    }
}

impl Blueprint {
    pub fn prepare(
        source: Arc<SourceMesh>,
        requested: f32,
        margin: i32,
        adaptive: bool,
        identity: u64,
    ) -> Result<Self, &'static str> {
        BakePlan::prepare(source, requested, margin, adaptive, identity)?.finish(None)
    }

    pub fn pitch(&self) -> f32 {
        self.pitch
    }
    pub fn size(&self) -> Vector3i {
        self.size
    }
    pub fn origin(&self) -> Vector3f {
        self.origin
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn source(&self) -> &SourceMesh {
        &self.source
    }
    pub fn sample_count(&self) -> usize {
        self.samples.len()
    }
    pub fn instance(self: &Arc<Self>, mode: Mode) -> Volume {
        self.instance_with_catalogue(mode, Catalogue::legacy())
    }

    pub fn instance_with_catalogue(
        self: &Arc<Self>,
        mode: Mode,
        catalogue: Arc<Catalogue>,
    ) -> Volume {
        Volume {
            catalogue,
            grain_axis: None,
            elements: Default::default(),
            base: self.clone(),
            offset: Vector3i::zero(),
            size: self.size,
            field: Field::from_source(&self.samples, self.solids),
            fragment: false,
            support_mode: SupportMode::Fresh,
            simplify_cuts: false,
            mode,
            dirty: BTreeSet::new(),
            revision: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SupportMode {
    Fresh,
    Repeated,
    Explicit,
    Blocks,
}

/// A worker can hold an immutable snapshot while the main thread applies
/// another stroke. Only modified pages detach on the first write.
#[derive(Clone, Debug)]
pub struct Volume {
    pub(super) catalogue: Arc<Catalogue>,
    pub(super) grain_axis: Option<usize>,
    pub(super) elements: imbl::OrdMap<usize, ElementState>,
    pub(super) base: Arc<Blueprint>,
    pub(super) offset: Vector3i,
    pub(super) size: Vector3i,
    pub(super) field: Field,
    pub(super) fragment: bool,
    pub(super) support_mode: SupportMode,
    pub(super) simplify_cuts: bool,
    pub(super) mode: Mode,
    pub(super) dirty: BTreeSet<[i32; 3]>,
    pub(super) revision: u64,
}

impl Volume {
    pub fn catalogue(&self) -> &Catalogue {
        &self.catalogue
    }

    pub fn element_count(&self) -> usize {
        self.elements.len()
    }

    pub fn element_at(&self, cell: Vector3i) -> Option<ElementState> {
        self.signed_sample(cell)?;
        self.elements.get(&index(cell, self.size)).copied()
    }

    /// The nearest contributing solid determines the response at a painted seam.
    pub fn material_at(&self, point: Vector3f, substrate: u8) -> Option<u8> {
        if !finite(point) {
            return None;
        }
        self.catalogue.key(substrate)?;
        Some(super::contact::material_at(self, point, substrate))
    }

    pub fn blueprint(&self) -> &Arc<Blueprint> {
        &self.base
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn size(&self) -> Vector3i {
        self.size
    }
    pub fn origin(&self) -> Vector3f {
        self.base.origin + float(self.offset) * self.base.pitch
    }
    /// Whether a material override page exists. Unpainted fields can
    /// reuse the uniform mass moments without a second scan.
    pub fn has_paint(&self) -> bool {
        self.field.has_paint()
    }

    pub fn is_fragment(&self) -> bool {
        self.fragment
    }
    pub fn solid_count(&self) -> usize {
        self.field.solid_count()
    }
    /// An intact piece can keep the original visual, including thin details
    /// that fall between samples. Matching the count alone can hide a repair
    /// built somewhere else on a previously damaged object.
    pub fn matches_source(&self) -> bool {
        if self.solid_count() != self.base.solids {
            return false;
        }
        if !self.fragment {
            return self.field.change_count() == 0;
        }
        // The positive halo moves the interpolated surface even when
        // every negative sample still matches.
        self.field.iter().enumerate().all(|(i, &d)| {
            let p = self.offset + position(i, self.size);
            self.field.paint(i) == 0 && self.base.samples[index(p, self.base.size)] == d
        })
    }

    /// True if every sample that can interpolate into this local box still
    /// matches the original field, including positive distances and paint.
    /// A cut far from a bearing need not change its triangle contact.
    pub fn matches_source_in(&self, lo: Vector3f, hi: Vector3f) -> bool {
        if self.fragment || !finite(lo) || !finite(hi) || (0..3).any(|axis| lo[axis] >= hi[axis]) {
            return false;
        }
        let low = floor_to_int((lo - self.origin()) / self.base.pitch).max(Vector3i::zero());
        let high =
            ceil_to_int((hi - self.origin()) / self.base.pitch).min(self.size - Vector3i::splat(1));
        if (0..3).any(|axis| low[axis] > high[axis]) {
            return false;
        }
        for p in Box3i::from_min_max(low, high + Vector3i::splat(1)).iter_cells_zxy() {
            let i = index(p, self.size);
            if self.field[i] != self.base.samples[i] || self.field.paint(i) != 0 {
                return false;
            }
        }
        true
    }

    /// Distance in metres to the closest solid sample within four pitches.
    /// Use the same model-space point for the parent and each child to find
    /// the new owner of a surface attachment after a fracture.
    pub fn attachment_distance(&self, point: Vector3f) -> Option<f32> {
        let local = (point - self.origin()) / self.base.pitch;
        let radius = Vector3f::splat(4.0);
        if !finite(local) || self.solid_count() == 0 {
            return None;
        }
        let lo = ceil_to_int(local - radius).max(Vector3i::zero());
        let hi = floor_to_int(local + radius).min(self.size - Vector3i::splat(1));
        if (0..3).any(|axis| hi[axis] < lo[axis]) {
            return None;
        }
        let area = Box3i::from_min_max(lo, hi + Vector3i::splat(1));
        let mut closest = f32::INFINITY;
        for p in area.iter_cells_zxy() {
            if self.field[index(p, self.size)] < 0 {
                closest = closest.min(v::length_squared(local - float(p)));
            }
        }
        (closest <= 16.0).then(|| closest.sqrt() * self.base.pitch)
    }

    /// Test a load-bearing contact in model-local metres. Only contact
    /// regions occupied in the original model can lose support through edits.
    pub fn contact_lost(&self, lo: Vector3f, hi: Vector3f) -> bool {
        if self.fragment || !finite(lo) || !finite(hi) || (0..3).any(|axis| lo[axis] >= hi[axis]) {
            return false;
        }
        let low = ceil_to_int((lo - self.origin()) / self.base.pitch).max(Vector3i::zero());
        let high = floor_to_int((hi - self.origin()) / self.base.pitch)
            .min(self.size - Vector3i::splat(1));
        if (0..3).any(|axis| low[axis] > high[axis]) {
            return false;
        }
        let mut had_material = false;
        for p in Box3i::from_min_max(low, high + Vector3i::splat(1)).iter_cells_zxy() {
            let i = index(p, self.size);
            if self.field[i] < 0 {
                return false;
            }
            had_material |= self.base.samples[i] < 0;
        }
        had_material
    }

    pub fn dirty_count(&self) -> usize {
        self.dirty.len()
    }
    pub fn signed_sample(&self, p: Vector3i) -> Option<i16> {
        Box3i::new(Vector3i::zero(), self.size)
            .contains_point(p)
            .then(|| self.field[index(p, self.size)])
    }
    /// Retriangulate only flat, uniformly shaded cut interiors.
    pub fn set_simplify_cuts(&mut self, enabled: bool) {
        if enabled != self.simplify_cuts {
            self.simplify_cuts = enabled;
            self.revision += 1;
            self.invalidate_all();
        }
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.revision += 1;
            self.invalidate_all();
        }
    }
    pub fn invalidate_all(&mut self) {
        self.mark(Box3i::new(Vector3i::zero(), self.size));
    }
    pub(super) fn mark(&mut self, area: Box3i) {
        // A regular cell reads its corners and one central-difference neighbour.
        let lo = (area.position - Vector3i::splat(2)).max(Vector3i::zero()) / TILE;
        let hi = (area.position + area.size).min(self.size - Vector3i::splat(1)) / TILE;
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                for y in lo.y..=hi.y {
                    self.dirty.insert([x, y, z]);
                }
            }
        }
    }
    /// One local pulse, applied in stable grid order. The list is bounded
    /// before writing so an oversized request cannot leave a partial edit.
    pub fn expose(
        &mut self,
        center: Vector3f,
        shape: Brush<'_>,
        substrate: u8,
        pulse: Exposure,
    ) -> Result<usize, &'static str> {
        self.catalogue.key(substrate).ok_or("invalid substrate")?;
        let (min, max) = shape.bounds(center)?;
        let pitch = self.base.pitch;
        let origin = self.origin();
        let lo = floor_to_int((min - origin) / pitch).max(Vector3i::zero());
        let hi = ceil_to_int((max - origin) / pitch).min(self.size - Vector3i::splat(1));
        if (0..3).any(|axis| lo[axis] > hi[axis]) {
            return Ok(0);
        }
        let mut updates = Vec::new();
        let mut total = self.elements.len();
        for p in Box3i::from_min_max(lo, hi + Vector3i::splat(1)).iter_cells_zxy() {
            let i = index(p, self.size);
            if self.field[i] >= 0 {
                continue;
            }
            let ink = self.field.paint(i);
            let material = if ink == 0 { substrate } else { ink };
            let Some((threshold, output)) = self.catalogue.rule(material) else {
                continue;
            };
            if shape.distance(origin + float(p) * pitch, center, pitch) > 0.0 {
                continue;
            }
            let old = self.elements.get(&i).copied().unwrap_or_default();
            let mut next = if old.material == material {
                old
            } else {
                ElementState {
                    material,
                    ..Default::default()
                }
            };
            let convert = next.pulse(pulse == Exposure::Water, threshold);
            if !convert && next == old {
                continue;
            }
            if updates.len() >= MAX_ELEMENTS {
                return Err("element brush exceeds the active sample limit");
            }
            total += usize::from(next != ElementState::default());
            total -= usize::from(old != ElementState::default());
            updates.push((i, if convert { output } else { ink }, next));
        }
        if total > MAX_ELEMENTS {
            return Err("element state budget exceeded");
        }
        let changed = updates.len();
        if changed > 0 {
            let mut writer = self.field.writer();
            for (i, ink, next) in updates {
                let (sdf, previous) = writer.read(i);
                if previous != ink {
                    writer.set(i, sdf, ink);
                }
                if next == ElementState::default() {
                    self.elements.remove(&i);
                } else {
                    self.elements.insert(i, next);
                }
            }
            drop(writer);
            self.mark(Box3i::from_min_max(lo, hi + Vector3i::splat(1)));
            self.revision += 1;
        }
        Ok(changed)
    }

    pub fn edit(
        &mut self,
        center: Vector3f,
        shape: Brush<'_>,
        op: Operation,
    ) -> Result<usize, &'static str> {
        if matches!(op,Operation::Build(m) if self.catalogue.key(m).is_none()) {
            return Err("invalid construction material");
        }
        let charred = if let Operation::BurnChar(substrate) = op {
            self.catalogue.key(substrate).ok_or("invalid substrate")?;
            self.catalogue
                .id("coast:charred_wood")
                .ok_or("no charred wood in catalogue")?
        } else {
            0
        };
        let (min, max) = shape.bounds(center)?;
        let pitch = self.base.pitch;
        let origin = self.origin();
        let guard = Vector3i::splat(GUARD);
        let lo = floor_to_int((min - origin) / pitch - Vector3f::splat(2.0)).max(guard);
        let hi = ceil_to_int((max - origin) / pitch + Vector3f::splat(2.0)).min(self.size - guard);
        if hi.x <= lo.x || hi.y <= lo.y || hi.z <= lo.z {
            return Ok(0);
        }
        let mut first = hi;
        let mut last = lo;
        let mut changed = 0;
        let mut writes = self.field.writer();
        for p in Box3i::from_min_max(lo, hi).iter_cells_zxy() {
            let i = index(p, self.size);
            let d = shape.distance(origin + float(p) * pitch, center, pitch) / pitch;
            let q = (d * 256.0).round().clamp(-32767.0, 32767.0) as i16;
            let q = if d < 0.0 {
                q.min(-1)
            } else if d > 0.0 {
                q.max(1)
            } else {
                0
            };
            let (old, old_paint) = writes.read(i);
            let (new, paint) = match op {
                Operation::Cut if d < 2.0 && -q > old => (-q, if q > 0 { old_paint } else { 0 }),
                Operation::BurnChar(substrate)
                    if d <= 0.
                        && old < 0
                        && (if old_paint == 0 { substrate } else { old_paint }) == charred =>
                {
                    (-q, 0)
                }
                Operation::Build(m) if d < 2.0 && q < old => {
                    (q, if old >= 0 && q < 0 { m } else { old_paint })
                }
                Operation::Restore if d <= 0.0 => (writes.baseline(i), 0),
                _ => continue,
            };
            let cleared = (new >= 0 || matches!(op, Operation::Restore))
                && !self.elements.is_empty()
                && self.elements.remove(&i).is_some();
            if !cleared && old == new && old_paint == paint {
                continue;
            }
            writes.set(i, new, paint);
            first = first.min(p);
            last = last.max(p);
            changed += 1;
        }
        drop(writes);
        if changed > 0 {
            self.mark(Box3i::from_min_max(first, last + Vector3i::splat(1)));
            self.revision += 1;
        }
        Ok(changed)
    }
    /// Optional per-instance acceleration for repeated anchored edits.
    /// A snapshot shares its parent pages until either branch changes.
    pub fn set_incremental_support(&mut self, enabled: bool) {
        self.configure_support(enabled, false);
    }

    /// Select bounded repair or a full scan for each anchored support pass.
    /// Disabling either support cache returns to full scans.
    pub fn set_adaptive_support(&mut self, enabled: bool) {
        self.configure_support(enabled, true);
    }

    /// Re-label changed tiles and traverse their six-connected components.
    pub fn set_hierarchical_support(&mut self, enabled: bool) {
        self.configure_support(false, false);
        if enabled {
            self.field
                .support
                .get_or_insert_with(Default::default)
                .hierarchy = Some(Default::default());
        }
    }

    /// Use the same exact convex cells for support and box colliders.
    pub fn set_block_support(&mut self, enabled: bool) {
        self.field.support = None;
        self.support_mode = if enabled {
            SupportMode::Blocks
        } else {
            SupportMode::Explicit
        };
        if !enabled {
            self.field.blocks = None;
        }
    }

    /// Current exact decomposition, in this volume's sample coordinates.
    pub fn shared_blocks(&self) -> Option<&[Box3i]> {
        self.field.blocks.as_deref().map(Vec::as_slice)
    }

    fn configure_support(&mut self, enabled: bool, adaptive: bool) {
        self.support_mode = SupportMode::Explicit;
        self.field.blocks = None;
        if enabled {
            let tracker = self.field.support.get_or_insert_with(Default::default);
            if tracker.adaptive != adaptive || tracker.hierarchy.is_some() {
                tracker.hierarchy = None;
                tracker.reset();
                tracker.adaptive = adaptive;
            }
        } else {
            self.field.support = None;
        }
    }

    pub fn support_work(&self) -> Option<super::support::SupportWork> {
        self.field.support.as_ref().map(|t| t.work)
    }

    /// Solid samples in the parts that touch none of `anchors`. It is zero
    /// where no part touches one: what holds the field is not among them then.
    pub fn loose_samples(&self, anchors: &[Box3i]) -> Result<usize, &'static str> {
        let config = SupportConfig {
            faces: 0,
            max_fragments: 1,
            ..SupportConfig::default()
        };
        let (report, _) = analyze_occupancy_impl(
            self.size,
            self.size.volume_u64() as usize,
            anchors,
            config,
            false,
            None,
            || self.field.occupancy(),
        )
        .map_err(|_| "invalid support parameters")?;
        if report.retained_samples == 0 {
            return Ok(0);
        }
        Ok(report.fragments.iter().map(|part| part.indices.len()).sum())
    }

    /// Boxes of the parts that were apart from the start, as the field is too
    /// coarse for what joins them to the source: an ornament, the end of a
    /// bracket. Such a part belongs to the solid next to it and is listed
    /// while there is one no more than an empty cell away. `anchors` tell the
    /// body from them.
    pub fn unjoined(&self, anchors: &[Box3i]) -> Result<Vec<Box3i>, &'static str> {
        if self.fragment {
            return Ok(Vec::new());
        }
        let len = self.base.samples.len();
        let config = SupportConfig {
            faces: 0,
            max_fragments: super::support::MAX_FRAGMENTS,
            ..SupportConfig::default()
        };
        let (report, mut apart) =
            analyze_occupancy_impl(self.size, len, anchors, config, false, None, || {
                self.base.samples.iter().map(|&s| u8::from(s < 0)).collect()
            })
            .map_err(|_| "invalid support parameters")?;
        if report.retained_samples == 0 {
            return Ok(Vec::new());
        }
        for &i in report.fragments.iter().flat_map(|part| &part.indices) {
            apart[i as usize] = 1;
        }
        let joined = |p: Vector3i| {
            let i = index(p, self.size);
            self.field[i] < 0 && apart[i] == 0
        };
        Ok(report
            .fragments
            .iter()
            .map(|part| part.bounds)
            .filter(|bounds| {
                let near = bounds.padded(2).clipped_to_size(self.size);
                let end = near.position + near.size;
                (near.position.z..end.z).any(|z| {
                    (near.position.x..end.x)
                        .any(|x| (near.position.y..end.y).any(|y| joined(Vector3i::new(x, y, z))))
                })
            })
            .collect())
    }

    /// Extract unsupported islands into tight grids in the same model frame.
    /// Each child preserves source UV projection and can be edited again.
    pub fn detach(
        &mut self,
        anchors: &[Box3i],
        config: SupportConfig,
    ) -> Result<Vec<Volume>, &'static str> {
        self.detach_with_ground(anchors, config, None)
            .map(|(parts, _)| parts)
    }

    /// Resolve structural support first. Only the unsupported islands may
    /// split at the terrain interface. Removing embedded samples before the
    /// first flood would sever an otherwise intact footing from its anchor.
    /// Return the released volumes and number of otherwise detached solid
    /// samples retained by the terrain.
    pub fn detach_with_ground(
        &mut self,
        anchors: &[Box3i],
        mut config: SupportConfig,
        ground: Option<&GroundContact>,
    ) -> Result<(Vec<Volume>, usize), &'static str> {
        if let Some(ground) = ground {
            ground.check(self)?;
        }
        config.padding = if self.fragment {
            GUARD
        } else {
            self.base.padding
        };
        config.keep_largest |= self.fragment;
        let anchored = ground.is_none() && !config.keep_largest && config.max_fragments > 0;
        // A one-shot fracture never needs a persistent parent map. Admit
        // repeated queries only on bounded, sparse, anchored structures.
        if matches!(
            self.support_mode,
            SupportMode::Fresh | SupportMode::Repeated
        ) {
            let samples = self.size.volume_u64() as usize;
            if !anchored || (config.faces == 0 && anchors.is_empty()) || samples > 512 * 1024 {
                self.support_mode = SupportMode::Fresh;
                self.field.support = None;
            } else if self.support_mode == SupportMode::Fresh {
                self.support_mode = SupportMode::Repeated;
            } else if self.field.support.is_none() {
                // Let the tracker remember dense inputs even while it has no
                // parent pages. Otherwise a wide cut can bypass hysteresis.
                self.field
                    .support
                    .get_or_insert_with(Default::default)
                    .adaptive = true;
            }
        }
        if self.support_mode == SupportMode::Blocks && ground.is_none() && config.max_fragments > 0
        {
            if let Some(parts) = self.detach_blocks(anchors, config)? {
                return Ok((parts, 0));
            }
        }
        if let Some(mut tracker) = self.field.support.take() {
            if anchored {
                // Extraction mutates the field. The tracker has already removed
                // these islands, so keep it outside the writer until commit.
                let result = tracker.detach(self, anchors, config);
                if result.is_err() {
                    tracker.reset();
                }
                self.field.support = Some(tracker);
                if let Some(parts) = result? {
                    return Ok((parts, 0));
                }
            } else {
                tracker.reset();
                self.field.support = Some(tracker);
            }
        }
        let (mut report, mut membership) = analyze_occupancy_impl(
            self.size,
            self.size.volume_u64() as usize,
            anchors,
            config,
            false,
            ground,
            || self.field.occupancy(),
        )
        .map_err(|_| "invalid support parameters")?;
        let mut embedded = 0;
        if let Some(ground) = ground {
            for fragment in &report.fragments {
                for &i in &fragment.indices {
                    if ground.embedded(position(i as usize, self.size)) {
                        embedded += 1;
                    } else {
                        membership[i as usize] = 1;
                    }
                }
            }
            // The first pass resolves authored anchors. Reflood even in open
            // air, since budget merging may already have joined remote islands.
            drop(report);
            (report, membership) = analyze_occupancy_separate_macro_islands(
                self.size,
                membership.len(),
                &[],
                SupportConfig {
                    faces: 0,
                    keep_largest: false,
                    ..config
                },
                || membership,
            )
            .map_err(|error| match error {
                SupportError::FragmentBudgetExceeded => {
                    "independent islands exceed fragment budget"
                }
                _ => "invalid exposed support grid",
            })?;
        }
        let groups: Vec<_> = report
            .fragments
            .iter()
            .map(|part| (part.bounds, part.indices.as_slice()))
            .collect();
        self.extract(&groups, &mut membership, embedded > 0)
            .map(|parts| (parts, embedded))
    }

    /// Direct fractures cut across solid material. Unsupported islands already
    /// have air between them, so they keep the original outer halo unchanged.
    pub(super) fn extract(
        &mut self,
        groups: &[(Box3i, &[u32])],
        membership: &mut [u8],
        fracture: bool,
    ) -> Result<Vec<Volume>, &'static str> {
        // Validate every crop before touching the parent. Selected solids are
        // disjoint even if two fragments share the same bounding box.
        let mut remaining = MAX_SAMPLES * 4;
        let size = self.size;
        let crop = |bounds: Box3i| bounds.padded(GUARD).clipped_to_size(size);
        for &(bounds, _) in groups {
            remaining = remaining
                .checked_sub(count(crop(bounds).size)?)
                .ok_or("fragment grid budget exceeded")?;
        }
        let mut fragments = Vec::with_capacity(groups.len());
        for &(bounds, indices) in groups {
            let area = crop(bounds);
            let mut field = Field::air(area.size.volume_u64() as usize);
            // The flood visits adjacent columns in wave order. Transfer in
            // storage order instead, keeping the positive halo for normals.
            for &i in indices {
                membership[i as usize] = 1;
            }
            let mut elements = imbl::OrdMap::new();
            let mut child_samples = field.writer();
            let mut parent = self.field.writer();
            for (j, p) in area.iter_cells_zxy().enumerate() {
                let i = index(p, size);
                let (d, ink) = parent.read(i);
                if membership[i] != 0 {
                    membership[i] = 0;
                    child_samples.set(j, d, ink);
                    if !self.elements.is_empty() {
                        if let Some(state) = self.elements.remove(&i) {
                            elements.insert(j, state);
                        }
                    }
                    // Negating both endpoints across a new shared edge
                    // keeps the smooth zero crossing on the same point in
                    // either mesh. No air gap or displacement at handoff.
                    parent.set(i, if fracture { -d } else { AIR }, 0);
                } else if d != AIR && (d >= 0 || fracture) {
                    child_samples.set(j, d.abs(), 0);
                }
            }
            drop(parent);
            drop(child_samples);
            self.mark(bounds);
            let mut child = Volume {
                catalogue: self.catalogue.clone(),
                grain_axis: self.grain_axis,
                elements,
                base: self.base.clone(),
                offset: self.offset + area.position,
                size: area.size,
                field,
                fragment: true,
                support_mode: SupportMode::Fresh,
                simplify_cuts: self.simplify_cuts,
                mode: self.mode,
                dirty: BTreeSet::new(),
                revision: 1,
            };
            child.invalidate_all();
            fragments.push(child);
        }
        if !fragments.is_empty() {
            self.revision += 1;
        }
        Ok(fragments)
    }
}
