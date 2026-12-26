//! Compression of a standing volume under gravity along local -Y.

use super::volume::{index, position, Volume, MAX_AXIS};
use super::{damage::Material, stress::Load};
use crate::math::{Box3i, Vector3f, Vector3i};

/// Local position and direction of the highest demand. Positive moments
/// identify the side carrying extra compression. The neutral point is
/// the centroid of the remaining cross-section.
#[derive(Clone, Copy, Debug, Default)]
pub struct Stress {
    pub ratio: f32,
    pub compression: f32,
    pub moment_nm: f32,
    pub above_kg: f32,
    pub center: Vector3f,
    pub direction: Vector3f,
    pub row: i32,
}

/// Grid moments of occupied square cells, shared by every fork of a template.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Moments {
    n: f64,
    x: f64,
    z: f64,
    xx: f64,
    zz: f64,
    xz: f64,
}

impl Moments {
    fn add(&mut self, x: f64, z: f64, delta: f64) {
        self.n += delta;
        self.x += delta * x;
        self.z += delta * z;
        self.xx += delta * x * x;
        self.zz += delta * z * z;
        self.xz += delta * x * z;
    }

    /// Approximate the extreme fibre at sqrt(3) RMS radii. For a solid
    /// rectangular neck loaded on one axis this gives 6 * offset / width.
    /// Include each cell's own inertia so a one-cell ligament is finite.
    fn bending(&self, dx: f64, dz: f64) -> f64 {
        let x = self.x / self.n;
        let z = self.z / self.n;
        let xx = self.xx / self.n - x * x + 1. / 12.;
        let zz = self.zz / self.n - z * z + 1. / 12.;
        let xz = self.xz / self.n - x * z;
        let q = (zz * dx * dx - 2. * xz * dx * dz + xx * dz * dz) / (xx * zz - xz * xz);
        (3. * q.max(0.)).sqrt()
    }
}

struct Row {
    area: Moments,
    capacity: f64,
    weight: f64,
    mx: f64,
    mz: f64,
    weakened: bool,
    /// A cell the original filled is empty. Matter built elsewhere in the
    /// row does not put it back, so counting the cells would hide the cut.
    cut: bool,
}

impl Row {
    fn change(&mut self, p: Vector3i, profile: Material, delta: f64) {
        let x = f64::from(p.x);
        let z = f64::from(p.z);
        self.area.add(x, z, delta);
        let w = delta * f64::from(profile.density_kg_m3);
        self.mx += x * w;
        self.mz += z * w;
        self.weight += w;
        self.capacity += delta * f64::from(profile.capacity_pa);
    }
}

impl Volume {
    /// Peak demand / capacity across partially cut horizontal sections.
    /// Each remaining section shares the weight of all solid samples above
    /// it (density in kg/m³) and the additional mass carried at the top.
    /// Original tapers are trusted. A complete gap belongs to island detachment.
    /// Cache by volume revision and load parameters between edits.
    pub fn load_ratio(
        &self,
        density: f32,
        capacity_pa: f32,
        carried_kg: f32,
    ) -> Result<f32, &'static str> {
        self.weakest_section(density, capacity_pa, carried_kg)
            .map(|p| p.0)
    }

    /// Transfer the most overloaded horizontal layer into up to three chips.
    /// The caller then checks support on the surviving material. Check the
    /// actual field again after any delay so a repaired neck cannot fail.
    pub fn crush_overload(
        &mut self,
        density: f32,
        capacity_pa: f32,
        carried_kg: f32,
        min_samples: usize,
    ) -> Result<Vec<Volume>, &'static str> {
        self.crush_overload_with_ground(density, capacity_pa, carried_kg, min_samples, None)
    }

    /// Preserve material embedded in the current terrain when making chips.
    pub fn crush_overload_with_ground(
        &mut self,
        density: f32,
        capacity_pa: f32,
        carried_kg: f32,
        min_samples: usize,
        ground: Option<&super::ground::GroundContact>,
    ) -> Result<Vec<Volume>, &'static str> {
        let section = self.weakest_section(density, capacity_pa, carried_kg)?;
        self.crush_section(section, min_samples, ground)
    }

    /// Density is the substrate density, already scaled by the host.
    pub fn material_load_ratio(
        &self,
        substrate: i32,
        density: f32,
        carried_kg: f32,
    ) -> Result<f32, &'static str> {
        self.material_section(substrate, density, carried_kg)
            .map(|s| s.0)
    }

    pub fn crush_material_with_ground(
        &mut self,
        substrate: i32,
        density: f32,
        carried_kg: f32,
        min_samples: usize,
        ground: Option<&super::ground::GroundContact>,
    ) -> Result<Vec<Volume>, &'static str> {
        let section = self.material_section(substrate, density, carried_kg)?;
        self.crush_section(section, min_samples, ground)
    }

    fn crush_section(
        &mut self,
        (ratio, y): (f32, i32),
        min_samples: usize,
        ground: Option<&super::ground::GroundContact>,
    ) -> Result<Vec<Volume>, &'static str> {
        if let Some(ground) = ground {
            ground.check(self)?;
        }
        if min_samples == 0 {
            return Err("invalid fragment size");
        }
        if ratio <= 1.0 {
            return Ok(Vec::new());
        }
        let section = Box3i::from_coords(0, y, 0, self.size.x, 1, self.size.z);
        let hit = section
            .iter_cells_zxy()
            .filter(|&p| ground.is_none_or(|g| !g.embedded(p)))
            .map(|p| index(p, self.size))
            .filter(|&i| self.field[i] < 0)
            .map(|i| i as u32)
            .collect();
        self.split_samples(hit, 3, min_samples)
    }

    fn material_section(
        &self,
        substrate: i32,
        density: f32,
        carried_kg: f32,
    ) -> Result<(f32, i32), &'static str> {
        if !self.has_paint() && self.elements.is_empty() {
            let profile = self
                .catalogue
                .material(substrate)
                .ok_or("invalid substrate")?;
            return self.weakest_section(density, profile.capacity_pa, carried_kg);
        }
        let s = self.evaluate(substrate, density, carried_kg, None)?;
        Ok((s.ratio, s.row))
    }

    /// Read only the changed pages after building the template's moments.
    /// The external load point is in the same model frame as the brush.
    pub fn section_stress(
        &self,
        substrate: i32,
        density: f32,
        load: Load,
    ) -> Result<Stress, &'static str> {
        self.evaluate(substrate, density, load.kg, Some(load.point))
    }

    fn evaluate(
        &self,
        substrate: i32,
        density: f32,
        carried_kg: f32,
        point: Option<Vector3f>,
    ) -> Result<Stress, &'static str> {
        let original = self
            .catalogue
            .material(substrate)
            .ok_or("invalid substrate")?;
        if !density.is_finite()
            || density <= 0.0
            || !carried_kg.is_finite()
            || carried_kg < 0.
            || point.is_some_and(|p| (0..3).any(|axis| !p[axis].is_finite()))
        {
            return Err("invalid section load");
        }
        if self.fragment
            || self.solid_count() == 0
            || (self.field.change_count() == 0 && self.elements.is_empty())
        {
            return Ok(Stress::default());
        }
        let height = self.size.y as usize;
        let base = self.base.sections.get_or_init(|| {
            let mut rows = vec![Moments::default(); height];
            for (i, &sample) in self.base.samples.iter().enumerate() {
                if sample < 0 {
                    let p = position(i, self.size);
                    rows[p.y as usize].add(f64::from(p.x), f64::from(p.z), 1.);
                }
            }
            rows
        });
        let rho = f64::from(original.density_kg_m3);
        let mut sections: Vec<_> = base
            .iter()
            .map(|&m| Row {
                area: m,
                capacity: m.n * f64::from(original.capacity_pa),
                weight: m.n * rho,
                mx: m.x * rho,
                mz: m.z * rho,
                weakened: false,
                cut: false,
            })
            .collect();
        self.field.visit_changes(|i, value, ink| {
            let p = position(i, self.size);
            let section = &mut sections[p.y as usize];
            if self.base.samples[i] < 0 {
                section.change(p, original, -1.);
                section.cut |= value >= 0;
            }
            if value < 0 {
                let profile = self.catalogue.material(i32::from(ink)).unwrap_or(original);
                section.change(p, profile, 1.);
                section.weakened |= profile.capacity_pa < original.capacity_pa;
            }
        });
        for (&i, state) in &self.elements {
            if state.damage == 0 {
                continue;
            }
            let ink = self.field.paint(i);
            let id = if ink == 0 { substrate as u8 } else { ink };
            if state.material != id {
                continue;
            }
            if let Some((threshold, _)) = self.catalogue.rule(id) {
                let profile = self
                    .catalogue
                    .material(i32::from(id))
                    .ok_or("unknown damaged material")?;
                let row = &mut sections[i % height];
                row.weakened = true;
                row.capacity -= f64::from(profile.capacity_pa) * 0.5 * f64::from(state.damage)
                    / f64::from(threshold);
            }
        }
        let origin = self.origin();
        let pitch = f64::from(self.base.pitch);
        let scale = pitch.powi(3) * f64::from(density) / rho;
        let mut above = f64::from(carried_kg);
        let at = point.unwrap_or(origin);
        let mut mx = (f64::from(at.x) - f64::from(origin.x)) * above / pitch;
        let mut mz = (f64::from(at.z) - f64::from(origin.z)) * above / pitch;
        let mut peak = Stress::default();
        for (y, r) in sections.iter().enumerate().rev() {
            let m = r.area;
            let cut = r.cut;
            if above > 0. && m.n > 0. && (cut || r.weakened) {
                let x = m.x / m.n;
                let z = m.z / m.n;
                let dx = mx / above - x;
                let dz = mz / above - z;
                let eccentricity = dx.hypot(dz);
                let compression = 9.81 * above / (pitch * pitch * r.capacity);
                // Only a geometrically reduced bearing gains a bending term.
                // Keep original tapers and material-only edits calibrated.
                let bending = if point.is_some() && cut {
                    m.bending(dx, dz)
                } else {
                    0.
                };
                let ratio = (compression * (1. + bending)).min(f64::from(f32::MAX)) as f32;
                if ratio > peak.ratio {
                    let direction = if eccentricity > 1e-6 {
                        Vector3f::new((dx / eccentricity) as f32, 0., (dz / eccentricity) as f32)
                    } else {
                        Vector3f::zero()
                    };
                    peak = Stress {
                        ratio,
                        compression: compression.min(f64::from(f32::MAX)) as f32,
                        moment_nm: (9.81 * above * pitch * eccentricity).min(f64::from(f32::MAX))
                            as f32,
                        above_kg: above.min(f64::from(f32::MAX)) as f32,
                        center: origin
                            + Vector3f::new(x as f32, y as f32, z as f32) * self.base.pitch,
                        direction,
                        row: y as i32,
                    };
                }
            }
            above += scale * r.weight;
            mx += scale * r.mx;
            mz += scale * r.mz;
        }
        Ok(peak)
    }

    /// Re-evaluate the neck on the worker. Use two neighbouring rows so
    /// the fault is face-connected across columns without skipping a bond.
    /// Select exactly one occupied sample per surviving column. Fresh holes
    /// and embedded ground are never filled by the fracture path.
    pub fn fracture_section(
        &mut self,
        substrate: i32,
        density: f32,
        load: Load,
        seed: u32,
        min_samples: usize,
        ground: Option<&super::ground::GroundContact>,
    ) -> Result<Vec<Volume>, &'static str> {
        if let Some(g) = ground {
            g.check(self)?;
        }
        if min_samples == 0 {
            return Err("invalid fragment size");
        }
        let stress = self.section_stress(substrate, density, load)?;
        if stress.ratio <= 1. {
            return Ok(Vec::new());
        }
        let y = stress.row;
        let center = (stress.center - self.origin()) / self.base.pitch;
        let mut hit = Vec::new();
        for z in 0..self.size.z {
            for x in 0..self.size.x {
                let mut p = Vector3i::new(x, y, z);
                let i = index(p, self.size);
                if self.field[i] >= 0 || ground.is_some_and(|g| g.embedded(p)) {
                    continue;
                }
                let ink = self.field.paint(i);
                let id = if ink == 0 { substrate as u8 } else { ink };
                let lever = (x as f32 - center.x) * stress.direction.x
                    + (z as f32 - center.z) * stress.direction.z;
                let above = p + Vector3i::new(0, 1, 0);
                let bond = self.bond(seed, p + self.offset, id);
                if above.y < self.size.y
                    && self.field[index(above, self.size)] < 0
                    && ground.is_none_or(|g| !g.embedded(above))
                    && lever + bond < 0.
                {
                    p = above;
                }
                hit.push(index(p, self.size) as u32);
            }
        }
        self.split_samples(hit, 3, min_samples)
    }

    fn weakest_section(
        &self,
        density: f32,
        capacity_pa: f32,
        carried_kg: f32,
    ) -> Result<(f32, i32), &'static str> {
        if !density.is_finite() || density <= 0.0 || !capacity_pa.is_finite() || capacity_pa <= 0.0
        {
            return Err("density and compressive capacity must be finite and positive");
        }
        if !carried_kg.is_finite() || carried_kg < 0.0 {
            return Err("carried mass must be finite and nonnegative");
        }
        if self.fragment || self.solid_count() == 0 || self.matches_source() {
            return Ok((0.0, 0));
        }

        // Y runs fastest, including across page boundaries. Count both
        // fields in one pass without allocating an occupancy grid.
        let mut sections = [(0u32, false); MAX_AXIS as usize];
        let sections = &mut sections[..self.size.y as usize];
        let samples = self.field.iter().zip(self.base.samples.iter());
        for ((&now, &source), y) in samples.zip((0..sections.len()).cycle()) {
            sections[y].0 += u32::from(now < 0);
            sections[y].1 |= source < 0 && now >= 0;
        }

        let pitch = f64::from(self.base.pitch);
        let area = pitch * pitch;
        let sample_kg = area * pitch * f64::from(density);
        let sample_capacity = area * f64::from(capacity_pa);
        let mut above = 0u32;
        let mut peak = (0.0_f64, 0);
        for (y, &(remaining, cut)) in sections.iter().enumerate().rev() {
            if remaining > 0 && cut {
                let weight = 9.81 * (f64::from(above) * sample_kg + f64::from(carried_kg));
                let ratio = weight / (f64::from(remaining) * sample_capacity);
                if ratio > peak.0 {
                    peak = (ratio, y as i32);
                }
            }
            above += remaining;
        }
        Ok((peak.0.min(f64::from(f32::MAX)) as f32, peak.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destruction::{
        source::SourceMesh,
        support::SupportConfig,
        volume::{Blueprint, Brush, Mode, Operation},
    };
    use crate::math::Vector3f as V;
    use std::sync::Arc;

    mod fixture {
        use crate as voxel_core;
        include!("../../tests/destruction/fixture.rs");
    }

    fn pillar(top_scale: f32) -> Volume {
        let mut faces = fixture::cube(V::new(1.25, 1.75, 0.75));
        for p in faces.iter_mut().flat_map(|face| &mut face.vertices) {
            if p.y > 0. {
                p.x *= top_scale;
                p.z *= top_scale;
            }
        }
        let source = Arc::new(SourceMesh::new(faces).unwrap());
        let base = Arc::new(Blueprint::prepare(source, 0.5, 0, false, 1).unwrap());
        base.instance(Mode::Smooth)
    }

    fn narrow(volume: &mut Volume, y: f32) {
        let cut = Brush::Box(V::new(1., 0.2, 1.));
        volume
            .edit(V::new(0.25, y, 0.), cut, Operation::Cut)
            .unwrap();
    }

    #[test]
    fn loaded_waist_recovers_after_repair_in_either_mesh_mode() {
        let mut volume = pillar(1.);
        let ratio = |v: &Volume, kg| v.load_ratio(1600., 150_000., kg).unwrap();
        assert_eq!(volume.solid_count(), 5 * 7 * 3);
        assert_eq!(ratio(&volume, 100_000.), 0.);
        narrow(&mut volume, 0.);
        // 45 samples above weigh 9,000 kg. Three remain over 0.75 m².
        assert!((ratio(&volume, 0.) - 0.7848).abs() < 1e-6);
        let loaded = ratio(&volume, 3000.);
        assert!((loaded - 1.0464).abs() < 1e-6);
        volume.set_mode(Mode::Cubes);
        assert_eq!(ratio(&volume, 3000.), loaded);
        volume
            .edit(V::zero(), Brush::Sphere(5.), Operation::Restore)
            .unwrap();
        assert_eq!(ratio(&volume, 3000.), 0.);
    }

    #[test]
    fn a_small_chip_at_the_base_does_not_fail_an_intact_tapered_tip() {
        let mut volume = pillar(0.2);
        volume
            .edit(V::new(1., -1.5, 0.), Brush::Sphere(0.1), Operation::Cut)
            .unwrap();
        // One solid sample at the tip could carry only 37.5 kN.
        let ratio = volume.load_ratio(1600., 150_000., 10_000.).unwrap();
        assert!(ratio > 0. && ratio < 1.);
    }

    #[test]
    fn lowest_waist_carries_the_remaining_mass_above_it() {
        let mut volume = pillar(1.);
        let ratio = |v: &Volume| v.load_ratio(1600., 150_000., 0.).unwrap();
        narrow(&mut volume, -1.);
        assert!((ratio(&volume) - 1.308).abs() < 1e-6);
        narrow(&mut volume, 1.);
        // Removing 12 of the 75 upper samples relieves the lower section.
        assert!((ratio(&volume) - 1.308 * 63. / 75.).abs() < 1e-6);
    }

    #[test]
    fn gaps_fragments_and_empty_fields_are_left_to_connectivity() {
        let mut volume = pillar(1.);
        let ratio = |v: &Volume| v.load_ratio(1600., 1., 1000.).unwrap();
        volume
            .edit(V::zero(), Brush::Box(V::new(2., 0.2, 2.)), Operation::Cut)
            .unwrap();
        assert_eq!(ratio(&volume), 0.);
        let parts = volume.detach(&[], SupportConfig::default()).unwrap();
        assert_eq!(parts.len(), 1);
        assert_eq!(ratio(&parts[0]), 0.);
        volume
            .edit(V::zero(), Brush::Sphere(5.), Operation::Cut)
            .unwrap();
        assert_eq!(volume.solid_count(), 0);
        assert_eq!(ratio(&volume), 0.);
    }

    #[test]
    fn overloaded_layer_and_falling_top_are_disjoint() {
        let mut v = pillar(1.);
        narrow(&mut v, 0.);
        let before = v.solid_count();
        assert!(v.crush_overload(1600., 150_000., 0., 1).unwrap().is_empty());
        assert_eq!(v.solid_count(), before);
        let chips = v.crush_overload(1600., 150_000., 3000., 1).unwrap();
        assert_eq!(chips.len(), 3);
        let top = v.detach(&[], SupportConfig::default()).unwrap();
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].solid_count(), 45);
        assert_eq!(
            v.solid_count()
                + chips
                    .iter()
                    .chain(&top)
                    .map(Volume::solid_count)
                    .sum::<usize>(),
            before
        );
    }

    #[test]
    fn rejects_invalid_inputs_even_when_intact() {
        let volume = pillar(1.);
        for bad in [0., -1., f32::NAN, f32::INFINITY] {
            assert!(volume.load_ratio(bad, 1., 0.).is_err());
            assert!(volume.load_ratio(1., bad, 0.).is_err());
            if bad != 0. {
                assert!(volume.load_ratio(1., 1., bad).is_err());
            }
        }
    }
}
