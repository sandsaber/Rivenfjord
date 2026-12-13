//! An immutable source field shared by instances, with copy-on-write edits.
//! Distances use 1/256 of a cell so smooth and cube meshing share one grid.
use super::source::SourceMesh;
use super::support::{analyze_support, SupportConfig};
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
pub const MAX_MATERIAL: u8 = 6;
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
    fn bounds(&self, center: Vector3f) -> Result<(Vector3f, Vector3f), &'static str> {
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

    fn distance(&self, p: Vector3f, center: Vector3f) -> f32 {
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
            Self::Stamp(mesh) => mesh.signed_distance(q),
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
    pub(super) samples: Arc<Vec<i16>>,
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
        n <= 65_536 && faces <= 640 && n * faces <= 26_127_360
    }

    /// Pick the smallest coarser pitch that fits the requested budget. If
    /// adaptive sampling is disabled, refuse the bake before allocating.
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
        let grid = |pitch: f32| {
            let raw = ceil_to_int(extent / pitch);
            if raw.x.max(raw.y).max(raw.z) > MAX_AXIS {
                return None;
            }
            let size = raw + Vector3i::splat(2 * padding);
            count(size).ok().map(|_| size)
        };
        let mut pitch = requested;
        if grid(pitch).is_none() && adaptive {
            let mut low = pitch;
            let mut high = extent.x.max(extent.y).max(extent.z);
            for _ in 0..28 {
                let mid = (low + high) * 0.5;
                if grid(mid).is_some() {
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
        let size = grid(pitch)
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
        if !samples.iter().any(|d| *d < 0) {
            return Err("mesh contains no solid samples at this pitch");
        }
        Ok(Blueprint {
            source,
            origin,
            size,
            pitch,
            padding,
            samples: Arc::new(samples),
            identity,
        })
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
        Volume {
            base: self.clone(),
            offset: Vector3i::zero(),
            size: self.size,
            sdf: self.samples.clone(),
            paint: Arc::new(vec![0; self.samples.len()]),
            fragment: false,
            mode,
            dirty: BTreeSet::new(),
            revision: 0,
        }
    }
}

/// A worker can hold an immutable snapshot while the main thread applies
/// another stroke. Each modified channel detaches on its first write.
#[derive(Clone, Debug)]
pub struct Volume {
    pub(super) base: Arc<Blueprint>,
    pub(super) offset: Vector3i,
    pub(super) size: Vector3i,
    pub(super) sdf: Arc<Vec<i16>>,
    pub(super) paint: Arc<Vec<u8>>,
    pub(super) fragment: bool,
    pub(super) mode: Mode,
    pub(super) dirty: BTreeSet<[i32; 3]>,
    pub(super) revision: u64,
}

impl Volume {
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
    pub fn is_fragment(&self) -> bool {
        self.fragment
    }
    pub fn solid_count(&self) -> usize {
        self.sdf.iter().filter(|d| **d < 0).count()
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
            if self.sdf[i] < 0 {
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
            .then(|| self.sdf[index(p, self.size)])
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
    pub fn edit(
        &mut self,
        center: Vector3f,
        shape: Brush<'_>,
        op: Operation,
    ) -> Result<usize, &'static str> {
        if matches!(op,Operation::Build(m) if !(1..=MAX_MATERIAL).contains(&m)) {
            return Err("invalid construction material");
        }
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
        for p in Box3i::from_min_max(lo, hi).iter_cells_zxy() {
            let i = index(p, self.size);
            let d = shape.distance(origin + float(p) * pitch, center) / pitch;
            let q = (d * 256.0).round().clamp(-32767.0, 32767.0) as i16;
            let q = if d < 0.0 {
                q.min(-1)
            } else if d > 0.0 {
                q.max(1)
            } else {
                0
            };
            let old = self.sdf[i];
            let (new, paint) = match op {
                Operation::Cut if d < 2.0 && -q > old => {
                    (-q, if q > 0 { self.paint[i] } else { 0 })
                }
                Operation::Build(m) if d < 2.0 && q < old => {
                    (q, if old >= 0 && q < 0 { m } else { self.paint[i] })
                }
                Operation::Restore if d <= 0.0 => (self.baseline(i), 0),
                _ => continue,
            };
            if old == new && self.paint[i] == paint {
                continue;
            }
            Arc::make_mut(&mut self.sdf)[i] = new;
            if self.paint[i] != paint {
                Arc::make_mut(&mut self.paint)[i] = paint;
            }
            first = first.min(p);
            last = last.max(p);
            changed += 1;
        }
        if changed > 0 {
            self.mark(Box3i::from_min_max(first, last + Vector3i::splat(1)));
            self.revision += 1;
        }
        Ok(changed)
    }
    pub(super) fn baseline(&self, i: usize) -> i16 {
        if self.fragment {
            AIR
        } else {
            self.base.samples[i]
        }
    }
    /// Extract unsupported islands into tight grids in the same model frame.
    /// Each child preserves source UV projection and can be edited again.
    pub fn detach(
        &mut self,
        anchors: &[Box3i],
        mut config: SupportConfig,
    ) -> Result<Vec<Volume>, &'static str> {
        config.padding = if self.fragment {
            GUARD
        } else {
            self.base.padding
        };
        config.keep_largest |= self.fragment;
        let report = analyze_support(self.size, &self.sdf, anchors, config)
            .map_err(|_| "invalid support parameters")?;
        let mut fragments = Vec::new();
        let mut total = 0usize;
        for part in &report.fragments {
            let area = part.bounds.padded(GUARD).clipped_to_size(self.size);
            let len = count(area.size)?;
            total += len;
            if total > MAX_SAMPLES * 4 {
                return Err("fragment grid budget exceeded");
            }
            // Keep two layers of positive distances. Both endpoints of the
            // interpolated edge need central differences for their normals.
            let mut sdf = Vec::with_capacity(len);
            for p in area.iter_cells_zxy() {
                let d = self.sdf[index(p, self.size)];
                sdf.push(if d < 0 { AIR } else { d });
            }
            let mut paint = vec![0; len];
            for &n in &part.indices {
                let p = position(n as usize, self.size);
                let j = index(p - area.position, area.size);
                sdf[j] = self.sdf[n as usize];
                paint[j] = self.paint[n as usize];
            }
            let mut child = Volume {
                base: self.base.clone(),
                offset: self.offset + area.position,
                size: area.size,
                sdf: Arc::new(sdf),
                paint: Arc::new(paint),
                fragment: true,
                mode: self.mode,
                dirty: BTreeSet::new(),
                revision: 1,
            };
            child.invalidate_all();
            fragments.push(child);
        }
        if !fragments.is_empty() {
            for part in report.fragments {
                self.mark(part.bounds);
                let field = Arc::make_mut(&mut self.sdf);
                let paints = Arc::make_mut(&mut self.paint);
                for i in part.indices {
                    field[i as usize] = AIR;
                    paints[i as usize] = 0;
                }
            }
            self.revision += 1;
        }
        Ok(fragments)
    }
}
