//! Compression of a standing volume under gravity along local -Y.

use super::volume::{index, Volume, MAX_AXIS};
use crate::math::Box3i;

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
        if let Some(ground) = ground {
            ground.check(self)?;
        }
        if min_samples == 0 {
            return Err("invalid fragment size");
        }
        let (ratio, y) = self.weakest_section(density, capacity_pa, carried_kg)?;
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
        let mut sections = [(0u32, 0u32); MAX_AXIS as usize];
        let sections = &mut sections[..self.size.y as usize];
        let samples = self.field.iter().zip(self.base.samples.iter());
        for ((&now, &source), y) in samples.zip((0..sections.len()).cycle()) {
            sections[y].0 += u32::from(now < 0);
            sections[y].1 += u32::from(source < 0);
        }

        let pitch = f64::from(self.base.pitch);
        let area = pitch * pitch;
        let sample_kg = area * pitch * f64::from(density);
        let sample_capacity = area * f64::from(capacity_pa);
        let mut above = 0u32;
        let mut peak = (0.0_f64, 0);
        for (y, &(remaining, original)) in sections.iter().enumerate().rev() {
            if remaining > 0 && remaining < original {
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
