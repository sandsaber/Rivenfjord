//! Versioned little-endian records for immutable fields and editable instances.
//! Validate the complete record before publishing any part of a restored object.
use super::catalogue::{Catalogue, ElementState};
use super::field::Field;
use super::source::{SourceMesh, SourceTriangle};
use super::volume::MAX_ELEMENTS;
use super::volume::{count, position, Blueprint, Mode, Volume, GUARD, MAX_MATERIAL, MAX_SAMPLES};
use crate::math::{conv::vec3i_to_vec3f as float, Vector3f, Vector3i};
use std::sync::Arc;

const DELTA: &[u8; 4] = b"RVD1";
const EXTENDED: &[u8; 4] = b"RVD2";
const TEMPLATE: &[u8; 4] = b"RVT1";
const INVALID: &str = "corrupt or incompatible destruction record";
const SEED: u64 = 0xcbf29ce484222325;

fn hash(mut state: u64, bytes: &[u8]) -> u64 {
    for b in bytes {
        state = (state ^ u64::from(*b)).wrapping_mul(0x100000001b3);
    }
    state
}

/// Content key for cache lookup and accidental source mismatch detection.
/// Includes seams, materials and scale baked into vertex positions.
pub fn fingerprint(triangles: &[SourceTriangle]) -> u64 {
    let mut key = SEED;
    for t in triangles {
        key = hash(key, &t.surface.to_le_bytes());
        for v in t.vertices {
            for c in [v.x, v.y, v.z] {
                key = hash(key, &c.to_le_bytes());
            }
        }
        for f in t.uv.iter().flatten().chain(t.colors.iter().flatten()) {
            key = hash(key, &f.to_le_bytes());
        }
    }
    key
}

/// Secondary UVs affect rendering. Keep their key separate from the
/// original RVT1/RVD1 fingerprint so old fields and saves still load.
pub(super) fn secondary_uv_key(triangles: &[SourceTriangle]) -> u64 {
    let mut key = SEED;
    for (i, face) in triangles.iter().enumerate() {
        if let Some(uv) = face.uv2 {
            key = hash(key, &(i as u64).to_le_bytes());
            for value in uv.into_iter().flatten() {
                key = hash(key, &value.to_le_bytes());
            }
        }
    }
    key
}

fn write_size(raw: &mut Vec<u8>, p: Vector3i) {
    for v in [p.x, p.y, p.z] {
        raw.extend((v as u16).to_le_bytes());
    }
}

pub(crate) fn pack(magic: &[u8; 4], raw: &[u8]) -> Vec<u8> {
    let mut bytes = magic.to_vec();
    bytes.extend(hash(SEED, raw).to_le_bytes());
    bytes.extend(lz4_flex::compress_prepend_size(raw));
    bytes
}

pub(crate) fn unpack(magic: &[u8; 4], data: &[u8], limit: usize) -> Result<Vec<u8>, &'static str> {
    if data.len() < 16 || data.len() > limit + limit / 255 + 64 || !data.starts_with(magic) {
        return Err(INVALID);
    }
    let checksum = u64::from_le_bytes(data[4..12].try_into().map_err(|_| INVALID)?);
    let len = u32::from_le_bytes(data[12..16].try_into().map_err(|_| INVALID)?) as usize;
    if len > limit {
        return Err(INVALID);
    }
    let mut raw = vec![0; len];
    let actual = lz4_flex::decompress_into(&data[16..], &mut raw).map_err(|_| INVALID)?;
    if actual != len || hash(SEED, &raw) != checksum {
        return Err(INVALID);
    }
    Ok(raw)
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], &'static str> {
        let (first, rest) = self.0.split_at_checked(N).ok_or(INVALID)?;
        self.0 = rest;
        first.try_into().map_err(|_| INVALID)
    }
    fn size(&mut self) -> Result<Vector3i, &'static str> {
        let mut next = || self.take().map(|b| i32::from(u16::from_le_bytes(b)));
        Ok(Vector3i::new(next()?, next()?, next()?))
    }
    fn identity(&mut self) -> Result<u64, &'static str> {
        Ok(u64::from_le_bytes(self.take()?))
    }
}

fn valid_sample(d: i16, i: usize, size: Vector3i) -> bool {
    if d == i16::MIN {
        return false;
    }
    if d >= 0 {
        return true;
    }
    let p = position(i, size);
    (0..3).all(|axis| p[axis] >= GUARD && p[axis] < size[axis] - GUARD)
}

impl Blueprint {
    pub fn prepared_data(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity(32 + self.samples.len() * 2);
        raw.extend(self.identity.to_le_bytes());
        write_size(&mut raw, self.size);
        raw.push(self.padding as u8);
        for f in [self.pitch, self.origin.x, self.origin.y, self.origin.z] {
            raw.extend(f.to_le_bytes());
        }
        for v in self.samples.iter() {
            raw.extend(v.to_le_bytes());
        }
        pack(TEMPLATE, &raw)
    }

    pub fn load_prepared(
        source: Arc<SourceMesh>,
        identity: u64,
        data: &[u8],
    ) -> Result<Self, &'static str> {
        let raw = unpack(TEMPLATE, data, 32 + MAX_SAMPLES * 2)?;
        let mut r = Reader(&raw);
        if r.identity()? != identity {
            return Err("mesh does not match the prepared template");
        }
        let size = r.size()?;
        let n = count(size)?;
        let padding = i32::from(r.take::<1>()?[0]);
        let mut next = || r.take().map(f32::from_le_bytes);
        let pitch = next()?;
        let origin = Vector3f::new(next()?, next()?, next()?);
        if !(3..=35).contains(&padding) || !pitch.is_finite() || !(1.0e-5..=1.0e5).contains(&pitch)
        {
            return Err(INVALID);
        }
        // A sheet was thickened for this pitch when the record was written.
        let source = source.solid_for(pitch)?;
        let (lo, hi) = source.bounds();
        let expected = lo + (hi - lo - float(size - Vector3i::splat(1)) * pitch) * 0.5;
        if origin != expected
            || r.0.len() != n * 2
            || (0..3).any(|axis| {
                let cells = size[axis] - 2 * padding;
                cells <= 0 || ((hi[axis] - lo[axis]) / pitch).ceil() != cells as f32
            })
        {
            return Err(INVALID);
        }
        let mut samples = Vec::with_capacity(n);
        for i in 0..n {
            let d = i16::from_le_bytes(r.take()?);
            if !valid_sample(d, i, size) {
                return Err(INVALID);
            }
            samples.push(d);
        }
        let solids = samples.iter().filter(|d| **d < 0).count();
        if solids == 0 {
            return Err(INVALID);
        }
        let mass_scale = super::volume::mass_scale(&source, solids, pitch);
        Ok(Self {
            source,
            origin,
            size,
            pitch,
            padding,
            identity,
            samples: Arc::new(samples.into()),
            solids,
            mass_scale,
            sections: Default::default(),
        })
    }
}

impl Volume {
    /// Store stable Z-X-Y indices, distances and material overrides only
    /// where they differ from the source (or from air for fragment crops).
    pub fn delta(&self) -> Vec<u8> {
        let manifest = self.catalogue.manifest();
        let mut raw = Vec::with_capacity(
            manifest.len() + 36 + 8 * self.elements.len() + 7 * self.field.change_count(),
        );
        let magic = if manifest.is_empty() {
            DELTA
        } else {
            raw.extend(manifest);
            raw.extend((self.elements.len() as u32).to_le_bytes());
            for (&i, cell) in &self.elements {
                raw.extend((i as u32).to_le_bytes());
                raw.extend([cell.material, cell.heat, cell.moisture, cell.damage]);
            }
            EXTENDED
        };
        raw.extend(self.base.identity.to_le_bytes());
        raw.extend(self.base.pitch.to_le_bytes());
        write_size(&mut raw, self.base.size);
        write_size(&mut raw, self.offset);
        write_size(&mut raw, self.size);
        raw.push(u8::from(self.fragment));
        raw.push(u8::from(self.mode == Mode::Cubes));
        self.field.visit_changes(|i, d, ink| {
            raw.extend((i as u32).to_le_bytes());
            raw.extend(d.to_le_bytes());
            raw.push(ink);
        });
        pack(magic, &raw)
    }

    pub fn fork_delta(&self, bytes: &[u8]) -> Result<Self, &'static str> {
        let (raw, max_id) = unpack_delta(bytes, self.base.sample_count(), &self.catalogue)?;
        let mut r = Reader(&raw);
        let elements = read_elements(&mut r, bytes, &self.catalogue)?;
        let header = DeltaHeader::read(&mut r)?;
        if header.identity != self.base.identity
            || header.pitch != self.base.pitch
            || header.base_size != self.base.size
        {
            return Err("wrong mesh or resolution for saved edits");
        }
        let DeltaHeader {
            size,
            offset,
            fragment,
            mode,
            n,
            ..
        } = header;
        let mut result = Self {
            catalogue: self.catalogue.clone(),
            grain_axis: self.grain_axis,
            elements,
            base: self.base.clone(),
            offset,
            size,
            fragment,
            support_mode: super::volume::SupportMode::Fresh,
            simplify_cuts: false,
            mode,
            dirty: Default::default(),
            field: if fragment {
                Field::air(n)
            } else {
                Field::from_source(&self.base.samples, self.base.solids)
            },
            revision: self.revision.saturating_add(1),
        };
        let mut writes = result.field.writer();
        header.visit_changes(&mut r, max_id, |i, d, ink| writes.set(i, d, ink))?;
        drop(writes);
        for (&i, state) in &result.elements {
            if i >= n
                || result.field[i] >= 0
                || (result.field.paint(i) != 0 && result.field.paint(i) != state.material)
            {
                return Err(INVALID);
            }
        }
        result.invalidate_all();
        Ok(result)
    }
}

fn unpack_delta(
    bytes: &[u8],
    samples: usize,
    catalogue: &Catalogue,
) -> Result<(Vec<u8>, u8), &'static str> {
    if bytes.starts_with(DELTA) {
        return Ok((unpack(DELTA, bytes, 32 + 7 * samples)?, MAX_MATERIAL));
    }
    let manifest = catalogue.manifest();
    if manifest.is_empty() {
        return Err(INVALID);
    }
    let raw = unpack(
        EXTENDED,
        bytes,
        manifest.len() + 36 + 7 * samples + 8 * MAX_ELEMENTS,
    )?;
    if !raw.starts_with(manifest) {
        return Err("material manifest mismatch");
    }
    Ok((raw, catalogue.max_id()))
}

fn read_elements(
    r: &mut Reader<'_>,
    bytes: &[u8],
    catalogue: &Catalogue,
) -> Result<imbl::OrdMap<usize, ElementState>, &'static str> {
    let mut cells = imbl::OrdMap::new();
    if bytes.starts_with(EXTENDED) {
        r.0 = r.0.get(catalogue.manifest().len()..).ok_or(INVALID)?;
        let count = u32::from_le_bytes(r.take()?) as usize;
        if count > MAX_ELEMENTS {
            return Err(INVALID);
        }
        let mut next = 0;
        for _ in 0..count {
            let i = u32::from_le_bytes(r.take()?) as usize;
            let [material, heat, moisture, damage] = r.take()?;
            if i < next
                || i >= MAX_SAMPLES
                || moisture > 1
                || heat > damage
                || catalogue
                    .rule(material)
                    .is_none_or(|(threshold, _)| damage >= threshold)
                || (moisture != 0 && heat != 0)
                || (damage == 0 && moisture == 0)
            {
                return Err(INVALID);
            }
            cells.insert(
                i,
                ElementState {
                    material,
                    heat,
                    moisture,
                    damage,
                },
            );
            next = i + 1;
        }
    }
    Ok(cells)
}

struct DeltaHeader {
    identity: u64,
    pitch: f32,
    base_size: Vector3i,
    size: Vector3i,
    offset: Vector3i,
    fragment: bool,
    mode: Mode,
    n: usize,
}

impl DeltaHeader {
    fn read(r: &mut Reader<'_>) -> Result<Self, &'static str> {
        let identity = r.identity()?;
        let pitch = f32::from_le_bytes(r.take()?);
        let base_size = r.size()?;
        count(base_size)?;
        let offset = r.size()?;
        let size = r.size()?;
        let n = count(size)?;
        let fragment = match r.take::<1>()?[0] {
            0 => false,
            1 => true,
            _ => return Err(INVALID),
        };
        let mode = match r.take::<1>()?[0] {
            0 => Mode::Smooth,
            1 => Mode::Cubes,
            _ => return Err(INVALID),
        };
        if !(1.0e-5..=1.0e5).contains(&pitch)
            || (0..3).any(|a| size[a] <= 2 * GUARD || offset[a] + size[a] > base_size[a])
            || (!fragment && size != base_size)
            || r.0.len() > n * 7
            || !r.0.len().is_multiple_of(7)
        {
            return Err(INVALID);
        }
        Ok(Self {
            identity,
            pitch,
            base_size,
            size,
            offset,
            fragment,
            mode,
            n,
        })
    }

    fn visit_changes(
        &self,
        r: &mut Reader<'_>,
        max_id: u8,
        mut visit: impl FnMut(usize, i16, u8),
    ) -> Result<(), &'static str> {
        let mut next = 0;
        while !r.0.is_empty() {
            let i = u32::from_le_bytes(r.take()?) as usize;
            let d = i16::from_le_bytes(r.take()?);
            let ink = r.take::<1>()?[0];
            if i < next
                || i >= self.n
                || ink > max_id
                || (ink != 0 && d >= 0)
                || !valid_sample(d, i, self.size)
            {
                return Err(INVALID);
            }
            visit(i, d, ink);
            next = i + 1;
        }
        Ok(())
    }
}

/// Check an on-disk edit record before selecting a world generation, without
/// allocating its grid. The source fingerprint is still checked at restore.
pub fn delta_mode(bytes: &[u8], fragment: bool) -> Result<Mode, &'static str> {
    delta_mode_with_catalogue(bytes, fragment, &Catalogue::legacy())
}

pub fn delta_mode_with_catalogue(
    bytes: &[u8],
    fragment: bool,
    catalogue: &Catalogue,
) -> Result<Mode, &'static str> {
    let (raw, max_id) = unpack_delta(bytes, MAX_SAMPLES, catalogue)?;
    let mut r = Reader(&raw);
    let elements = read_elements(&mut r, bytes, catalogue)?;
    let header = DeltaHeader::read(&mut r)?;
    if header.fragment != fragment {
        return Err(INVALID);
    }
    let mut solid = false;
    let mut bad = elements.keys().any(|&i| i >= header.n);
    let mut covered = 0;
    header.visit_changes(&mut r, max_id, |i, d, ink| {
        solid |= d < 0;
        if let Some(state) = elements.get(&i) {
            bad |= d >= 0 || (ink != 0 && ink != state.material);
            covered += 1;
        }
    })?;
    if bad || (fragment && covered != elements.len()) {
        return Err(INVALID);
    }
    if fragment && !solid {
        return Err(INVALID);
    }
    Ok(header.mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_checks_changes_even_with_valid_container_checksums() {
        let size = Vector3i::splat(8);
        let mut raw = 1u64.to_le_bytes().to_vec();
        raw.extend(0.125_f32.to_le_bytes());
        for v in [size, Vector3i::zero(), size] {
            write_size(&mut raw, v);
        }
        raw.extend([1, 1]);
        assert!(delta_mode(&pack(DELTA, &raw), true).is_err());
        let index = super::super::volume::index(Vector3i::splat(4), size) as u32;
        raw.extend(index.to_le_bytes());
        raw.extend((-1i16).to_le_bytes());
        raw.push(MAX_MATERIAL);
        assert_eq!(delta_mode(&pack(DELTA, &raw), true), Ok(Mode::Cubes));
        for (byte, value) in [
            (12, 0),
            (18, 1),
            (30, 2),
            (31, 2),
            (35, 255),
            (38, MAX_MATERIAL + 1),
        ] {
            let mut corrupted = raw.clone();
            corrupted[byte] = value;
            assert!(delta_mode(&pack(DELTA, &corrupted), true).is_err());
        }
        raw.extend_from_within(32..);
        assert!(delta_mode(&pack(DELTA, &raw), true).is_err());
    }
}
