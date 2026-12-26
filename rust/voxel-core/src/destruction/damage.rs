//! Gameplay calibration for the six actor materials. All distances use metres.
//! Use normal closing speed so tangential sliding cannot power a fracture.
use super::support::{MAX_SUPPORT_LINKS, MAX_SUPPORT_NODES};
use super::volume::{position, Volume, MAX_MATERIAL};
use crate::math::Vector3f;

#[derive(Clone, Copy, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Material {
    pub(super) onset_j: f32,
    pub(super) work_j_m3: f32,
    pub(super) penetration: f32,
    pub(super) pieces_per_m: f32,
    pub capacity_pa: f32,
    pub(super) density_kg_m3: u32,
}

pub(super) const REFERENCE_DENSITY: u32 = 1600;

// Gameplay calibration, including relative mass. The IDs are shared with the
// persisted construction paint. Index zero in this table corresponds to ID 1.
pub(super) static MATERIALS: [Material; MAX_MATERIAL as usize] = [
    Material {
        // stone
        onset_j: 1400.,
        work_j_m3: 160_000.,
        penetration: 1.65,
        pieces_per_m: 2.4,
        capacity_pa: 1_600_000.,
        density_kg_m3: REFERENCE_DENSITY,
    },
    Material {
        // timber
        onset_j: 340.,
        work_j_m3: 65_000.,
        penetration: 2.0,
        pieces_per_m: 3.2,
        capacity_pa: 700_000.,
        density_kg_m3: 650,
    },
    Material {
        // brick
        onset_j: 850.,
        work_j_m3: 100_000.,
        penetration: 1.5,
        pieces_per_m: 3.8,
        capacity_pa: 950_000.,
        density_kg_m3: 1750,
    },
    Material {
        // concrete
        onset_j: 2500.,
        work_j_m3: 240_000.,
        penetration: 1.4,
        pieces_per_m: 2.2,
        capacity_pa: 2_500_000.,
        density_kg_m3: 2300,
    },
    Material {
        // metal
        onset_j: 8000.,
        work_j_m3: 600_000.,
        penetration: 0.8,
        pieces_per_m: 1.0,
        capacity_pa: 5_000_000.,
        density_kg_m3: 5500,
    },
    Material {
        // glass
        onset_j: 35.,
        work_j_m3: 20_000.,
        penetration: 1.0,
        pieces_per_m: 7.0,
        capacity_pa: 220_000.,
        density_kg_m3: 2200,
    },
];

impl Material {
    /// These are tunable gameplay values for a damaged section, not rated
    /// strengths of real construction materials.
    pub fn from_id(id: i32) -> Option<Self> {
        let index = usize::try_from(id).ok()?.checked_sub(1)?;
        MATERIALS.get(index).copied()
    }

    /// Scale an actor's reference density for the material of a sample.
    pub fn density_scale(id: i32) -> Option<f32> {
        Self::from_id(id).map(|p| p.density_kg_m3 as f32 / REFERENCE_DENSITY as f32)
    }

    pub fn response(&self, mass_kg: f32, closing_m_s: f32, limit_m: f32) -> Option<Response> {
        if [mass_kg, closing_m_s, limit_m]
            .iter()
            .any(|v| !v.is_finite() || *v <= 0.)
        {
            return None;
        }
        let momentum = mass_kg * closing_m_s;
        let energy_j = 0.5 * momentum * closing_m_s;
        if !energy_j.is_finite() || energy_j <= self.onset_j {
            return None;
        }
        let radius = ((energy_j - self.onset_j) / self.work_j_m3)
            .cbrt()
            .min(limit_m);
        Some(Response {
            energy_j,
            momentum,
            radius,
            depth: radius * self.penetration,
            pieces: (2. + self.pieces_per_m * radius).ceil().min(16.) as i32,
        })
    }
}

#[derive(Debug)]
pub struct MaterialMass {
    pub mass_kg: f32,
    /// Mass center in model-local metres.
    pub center: Vector3f,
    /// Diagonal of the inertia tensor about the mass center in kg·m².
    pub inertia: Vector3f,
}

impl Volume {
    /// Mass in kg at a reference density of one kg/m³. Cache this when a
    /// static structure changes, so a load update only scales cached values.
    pub fn relative_mass(&self, substrate: i32) -> Option<f32> {
        let scale = self.catalogue.density_scale(substrate)?;
        if self.solid_count() == 0 {
            return Some(0.0);
        }
        if self.has_paint() {
            return self
                .material_mass_properties(substrate, 1.0)
                .map(|p| p.mass_kg);
        }
        Some(self.solid_count() as f32 * self.base.pitch.powi(3) * scale * self.base.mass_scale)
    }

    /// Mass properties over all occupied cells, using the actor's substrate
    /// for unpainted samples and the construction material for painted ones.
    /// `base_density` is the stone-equivalent density in kg/m³. The samples of
    /// the untouched piece weigh what its original solid does.
    pub fn material_mass_properties(
        &self,
        substrate: i32,
        base_density: f32,
    ) -> Option<MaterialMass> {
        let original = self.catalogue.material(substrate)?;
        if !base_density.is_finite() || base_density <= 0.0 || self.solid_count() == 0 {
            return None;
        }
        // Integer moments in grid coordinates match the uniform-mass moments
        // exactly. Even at MAX_SAMPLES and MAX_AXIS the sums fit in u64.
        let mut weight = 0u64;
        let mut sums = [0u64; 3];
        let mut squares = [0u64; 3];
        for (i, &distance) in self.field.iter().enumerate() {
            if distance >= 0 {
                continue;
            }
            let id = self.field.paint(i);
            let density = u64::from(
                if id == 0 {
                    original
                } else {
                    self.catalogue.material(i32::from(id))?
                }
                .density_kg_m3,
            );
            let point = position(i, self.size);
            weight += density;
            for axis in 0..3 {
                let coordinate = point[axis] as u64;
                sums[axis] += density * coordinate;
                squares[axis] += density * coordinate * coordinate;
            }
        }

        let pitch = self.base.pitch;
        let mass_kg = (weight as f64
            * f64::from(pitch).powi(3)
            * f64::from(self.base.mass_scale)
            * f64::from(base_density)
            / f64::from(REFERENCE_DENSITY)) as f32;
        let mean = sums.map(|v| v as f64 / weight as f64);
        let center =
            self.origin() + Vector3f::new(mean[0] as f32, mean[1] as f32, mean[2] as f32) * pitch;
        // Each occupied sample is a uniform cube, with its own pitch²/12
        // variance around the sample center.
        let [xx, yy, zz] = [0, 1, 2].map(|i| {
            ((squares[i] as f64 / weight as f64 - mean[i] * mean[i] + 1.0 / 12.0)
                * f64::from(pitch).powi(2)) as f32
        });
        let inertia = Vector3f::new(yy + zz, xx + zz, xx + yy) * mass_kg;
        if !mass_kg.is_finite()
            || mass_kg <= 0.0
            || (0..3).any(|axis| {
                !center[axis].is_finite() || !inertia[axis].is_finite() || inertia[axis] <= 0.0
            })
        {
            return None;
        }
        Some(MaterialMass {
            mass_kg,
            center,
            inertia,
        })
    }
}

#[derive(Debug)]
pub struct Response {
    pub energy_j: f32,
    pub momentum: f32,
    pub radius: f32,
    pub depth: f32,
    pub pieces: i32,
}

/// Split each supported mass equally between its surviving supports. The
/// returned load excludes each node's own mass. Closed cycles have no unique
/// load split here, so reject them without changing connectivity semantics.
/// A support listed twice is one support.
pub fn carried_masses(masses: &[f32], links: &[(usize, usize)]) -> Option<Vec<f32>> {
    let n = masses.len();
    if n > MAX_SUPPORT_NODES
        || links.len() > MAX_SUPPORT_LINKS
        || masses.iter().any(|v| !v.is_finite() || *v < 0.)
    {
        return None;
    }
    let mut parents = vec![Vec::new(); n];
    let mut children = vec![0usize; n];
    let mut listed = std::collections::HashSet::with_capacity(links.len());
    for &(parent, child) in links {
        // One piece can list the same support more than once.
        if !listed.insert((parent, child)) {
            continue;
        }
        parents.get_mut(child)?.push(parent);
        *children.get_mut(parent)? += 1;
    }
    let mut queue: Vec<_> = (0..n).filter(|&i| children[i] == 0).collect();
    let mut loads = vec![0f32; n];
    for i in 0..n {
        let node = *queue.get(i)?;
        if parents[node].is_empty() {
            continue;
        }
        let share = (masses[node] + loads[node]) / parents[node].len() as f32;
        for &parent in &parents[node] {
            loads[parent] += share;
            if !loads[parent].is_finite() {
                return None;
            }
            children[parent] -= 1;
            if children[parent] == 0 {
                queue.push(parent);
            }
        }
    }
    Some(loads)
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

    fn block(extent: V) -> Volume {
        let source = Arc::new(SourceMesh::new(fixture::cube(extent)).unwrap());
        let base = Arc::new(Blueprint::prepare(source, 0.5, 2, false, 1).unwrap());
        base.instance(Mode::Smooth)
    }

    #[test]
    fn material_density_scales_the_reference_mass() {
        for (i, density) in [1600., 650., 1750., 2300., 5500., 2200.]
            .into_iter()
            .enumerate()
        {
            assert_eq!(Material::density_scale(i as i32 + 1), Some(density / 1600.));
        }
        for invalid in [i32::MIN, -1, 0, 7, i32::MAX] {
            assert!(Material::from_id(invalid).is_none());
            assert!(Material::density_scale(invalid).is_none());
        }
    }

    #[test]
    fn uniform_density_keeps_analytic_voxel_moments() {
        let volume = block(V::new(0.75, 1.25, 0.25));
        let props = volume.mass_boxes(32);
        for id in 1..=6 {
            let weighted = volume.material_mass_properties(id, 1600.).unwrap();
            let expected =
                1600. * Material::density_scale(id).unwrap() * 0.125 * volume.solid_count() as f32;
            assert_eq!(weighted.mass_kg, expected);
            assert_eq!(weighted.center, props.center);
            assert_eq!(weighted.inertia, props.inertia * weighted.mass_kg);
        }
    }

    /// Boxes a cell wide or less, whose samples say more than they hold.
    #[test]
    fn a_thin_piece_weighs_its_solid_and_not_its_samples() {
        for half in [
            V::new(2.0, 0.45, 0.17),
            V::new(0.12, 0.4, 0.12),
            V::new(1.1, 0.9, 1.3),
        ] {
            let source = Arc::new(SourceMesh::new(fixture::cube(half)).unwrap());
            let base = Arc::new(Blueprint::prepare(source, 0.25, 2, false, 1).unwrap());
            let mut volume = base.instance(Mode::Smooth);
            let expected = 8.0 * half.x * half.y * half.z * 1600.0;
            let close = |a: f32, b: f32| assert!((a - b).abs() < b * 1e-4, "{a} is not {b}");
            let whole = volume.material_mass_properties(1, 1600.0).unwrap();
            close(whole.mass_kg, expected);
            close(volume.relative_mass(1).unwrap() * 1600.0, expected);
            let boxes = volume.mass_boxes(32);
            close(
                volume.body_mass(&boxes, 1, 1600.0).unwrap().mass_kg,
                expected,
            );
            close(
                volume.mass_frame(1, 1600.0, false).unwrap().mass_kg,
                expected,
            );
            // What a cut releases and what it leaves still weigh the whole.
            let parts = volume
                .impact(V::zero(), V::new(0.0, 0.1, 0.0), 0.3, 1, 1)
                .unwrap();
            let left = volume.relative_mass(1).unwrap()
                + parts
                    .iter()
                    .map(|p| p.relative_mass(1).unwrap())
                    .sum::<f32>();
            close(left * 1600.0, expected);
        }
    }

    #[test]
    fn mixed_construction_uses_weighted_center_and_inertia() {
        let mut volume = block(V::splat(0.25));
        let stone = 200.;
        let wood = 81.25;
        let center = V::new(0.5, 0., 0.);
        assert_eq!(volume.solid_count(), 1);
        volume
            .edit(center, Brush::Sphere(0.1), Operation::Build(2))
            .unwrap();
        assert_eq!(volume.solid_count(), 2);

        let weighted = volume.material_mass_properties(1, 1600.).unwrap();
        let mass = stone + wood;
        let cube_inertia = mass * 0.25 / 6.;
        let transverse = cube_inertia + stone * wood / mass * 0.25;
        assert_eq!(weighted.mass_kg, mass);
        assert!((weighted.center.x - 0.5 * wood / mass).abs() < 1e-6);
        assert_eq!(weighted.center.y, 0.);
        assert_eq!(weighted.center.z, 0.);
        assert!((weighted.inertia.x - cube_inertia).abs() < 1e-5);
        assert!((weighted.inertia.y - transverse).abs() < 1e-5);
        assert!((weighted.inertia.z - transverse).abs() < 1e-5);
        let half_density = volume.material_mass_properties(1, 800.).unwrap();
        assert_eq!(half_density.mass_kg, mass * 0.5);
        assert_eq!(half_density.center, weighted.center);
        assert_eq!(half_density.inertia, weighted.inertia * 0.5);

        volume
            .edit(center, Brush::Sphere(0.1), Operation::Restore)
            .unwrap();
        let restored = volume.material_mass_properties(1, 1600.).unwrap();
        assert_eq!(restored.mass_kg, stone);
        assert_eq!(restored.center, V::zero());
    }

    #[test]
    fn detached_construction_keeps_paint_and_model_space_center() {
        let mut volume = block(V::splat(0.25));
        let center = V::new(1., 0., 0.);
        volume
            .edit(center, Brush::Sphere(0.1), Operation::Build(2))
            .unwrap();
        let mass = volume.material_mass_properties(1, 1600.).unwrap().mass_kg;
        let parts = volume
            .detach(
                &[],
                SupportConfig {
                    keep_largest: true,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(parts.len(), 1);
        let child = parts[0].material_mass_properties(1, 1600.).unwrap();
        let parent = volume.material_mass_properties(1, 1600.).unwrap();
        assert_eq!(child.mass_kg, 81.25);
        assert_eq!(child.center, center);
        assert_eq!(child.mass_kg + parent.mass_kg, mass);
    }

    #[test]
    fn material_mass_rejects_empty_or_invalid_properties() {
        let mut volume = block(V::splat(0.25));
        for density in [0., -1., f32::NAN, f32::INFINITY] {
            assert!(volume.material_mass_properties(1, density).is_none());
        }
        assert!(volume.material_mass_properties(0, 1600.).is_none());
        volume
            .edit(V::zero(), Brush::Sphere(2.), Operation::Cut)
            .unwrap();
        assert!(volume.material_mass_properties(1, 1600.).is_none());
    }

    #[test]
    fn material_thresholds_and_energy_control_breakup() {
        let hit = |id, speed| Material::from_id(id).unwrap().response(100., speed, 10.);
        let radii = [6, 2, 3, 1, 4, 5].map(|id| hit(id, 20.).unwrap().radius);
        assert!(radii.windows(2).all(|pair| pair[0] > pair[1]));
        assert!(hit(6, 1.).is_some() && hit(1, 1.).is_none());
        assert_eq!(hit(1, 10.).unwrap().energy_j, 5000.);
        assert!(hit(1, 20.).unwrap().radius > hit(1, 10.).unwrap().radius);
        assert!(hit(5, 20.).unwrap().pieces < hit(6, 20.).unwrap().pieces);
        let glass = Material::from_id(6).unwrap();
        let capped = glass.response(1e6, 50., 3.).unwrap();
        assert_eq!((capped.pieces, capped.radius), (16, 3.));
        for v in [-1., 0., f32::NAN, f32::INFINITY] {
            assert!(glass.response(v, 20., 2.).is_none());
            assert!(glass.response(100., v, 2.).is_none());
            assert!(glass.response(100., 20., v).is_none());
        }
        assert!(glass.response(f32::MAX, 10., 1.).is_none());
        assert!(Material::from_id(0).is_none());
    }

    #[test]
    fn a_lost_support_redistributes_the_full_load() {
        let masses = [10., 10., 100., 50.];
        assert_eq!(
            carried_masses(&masses, &[(2, 3), (0, 2), (1, 2)]).unwrap(),
            [75., 75., 50., 0.]
        );
        assert_eq!(
            carried_masses(&masses, &[(2, 3), (1, 2)]).unwrap(),
            [0., 150., 50., 0.]
        );
        assert!(carried_masses(&masses, &[(2, 3), (3, 2)]).is_none());
        assert!(carried_masses(&masses, &[(4, 3)]).is_none());
        assert!(carried_masses(&[f32::NAN], &[]).is_none());
        // A support listed twice still takes one share.
        assert_eq!(
            carried_masses(&masses, &[(2, 3), (0, 2), (1, 2), (1, 2)]).unwrap(),
            [75., 75., 50., 0.]
        );
    }
}
