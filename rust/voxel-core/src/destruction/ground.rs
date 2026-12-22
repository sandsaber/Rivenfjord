//! Terrain contact at the instant a structural island loses support.
//! Copy only the signed field under the actor. Workers get no scene objects,
//! map guards or mutable references to the paging terrain.
use super::volume::{index, Volume};
use crate::edition::voxel_tool::get_sdf_interpolated;
use crate::math::{
    conv::{floor_to_int, vec3i_to_vec3f as float},
    vector3::math as v,
    Box3i, Transform3f, Vector3f, Vector3i,
};
use crate::storage::ChannelId;
use crate::terrain::VoxelTerrainDataView;

// At most 1 MiB of input per worker job, independent of the world's size.
const MAX_CONTACT_SAMPLES: usize = 1 << 18;

/// Retain this on the owner thread and check it before accepting a
/// worker result. Unrelated terrain edits do not invalidate this job.
pub struct GroundRevision {
    view: VoxelTerrainDataView,
    lod: usize,
    blocks: Vec<(Vector3i, u64)>,
    area: Box3i,
}

impl GroundRevision {
    /// Half-open sample bounds in the selected level's own voxel coordinates.
    pub fn region(&self) -> (Box3i, u8) {
        (self.area, self.lod as u8)
    }

    pub fn belongs_to(&self, terrain: &VoxelTerrainDataView) -> bool {
        self.view.same_storage(terrain)
    }

    pub fn is_current(&self) -> bool {
        self.blocks.iter().all(|&(block, revision)| {
            self.view
                .with_resident_payload(block, self.lod, |_, current| current)
                == Some(revision)
        })
    }
}

#[derive(Debug)]
pub struct GroundContact {
    samples: Vec<f32>,
    size: Vector3i,
    // Grid coordinates in the model -> coordinates in the copied SDF.
    grid: Transform3f,
    volume_size: Vector3i,
    volume_origin: Vector3f,
    pitch: f32,
    lod: usize,
}

impl GroundContact {
    /// Capture the finest complete resident level. Missing blocks must never
    /// be read as air. A partial level cannot be mixed with a coarser one.
    pub fn capture(
        volume: &Volume,
        model_to_terrain: Transform3f,
        terrain: &VoxelTerrainDataView,
    ) -> Result<(Self, GroundRevision), &'static str> {
        let shift = terrain.block_size_po2() as u32;
        let side = Vector3i::splat(terrain.block_size() as i32);
        for lod in 0..terrain.lod_count().min(3) {
            let (mut contact, area) = Self::layout(volume, model_to_terrain, lod)?;
            let start = area.position >> shift;
            let end =
                ((area.position + area.size - Vector3i::splat(1)) >> shift) + Vector3i::splat(1);
            let mut complete = true;
            let mut blocks = Vec::new();
            for block in Box3i::from_min_max(start, end).iter_cells_zxy() {
                let origin = block << shift;
                let copied = terrain.with_resident_payload(block, lod, |buffer, revision| {
                    blocks.push((block, revision));
                    let part = Box3i::new(origin, side).clipped(area);
                    for p in part.iter_cells_zxy() {
                        let local = p - origin;
                        let sdf =
                            buffer.get_voxel_f(local.x, local.y, local.z, ChannelId::Sdf.index());
                        if !sdf.is_finite() {
                            return false;
                        }
                        contact.samples[index(p - area.position, area.size)] = sdf;
                    }
                    true
                });
                if copied != Some(true) {
                    complete = false;
                    break;
                }
            }
            if complete {
                let stamp = GroundRevision {
                    view: terrain.clone(),
                    lod,
                    blocks,
                    area,
                };
                if !stamp.is_current() {
                    return Err("terrain changed during contact capture");
                }
                return Ok((contact, stamp));
            }
        }
        Err("no complete resident terrain SDF for this volume")
    }

    fn layout(
        volume: &Volume,
        transform: Transform3f,
        lod: usize,
    ) -> Result<(Self, Box3i), &'static str> {
        let pitch = volume.blueprint().pitch();
        let stride = (1 << lod) as f32;
        let mut grid = transform;
        grid.origin = transform.xform(volume.origin()) / stride;
        for row in &mut grid.basis.rows {
            *row *= pitch / stride;
        }
        if grid.inverse().is_none() {
            return Err("invalid ground transform");
        }
        let mut lo = Vector3f::splat(f32::INFINITY);
        let mut hi = Vector3f::splat(f32::NEG_INFINITY);
        for offset in Box3i::new(Vector3i::zero(), Vector3i::splat(2)).iter_cells_zxy() {
            let p = grid.xform(float(volume.size() * offset) - Vector3f::splat(0.5));
            if (0..3).any(|axis| !p[axis].is_finite() || p[axis].abs() > 1e7) {
                return Err("ground coordinates out of range");
            }
            lo = v::min(lo, p);
            hi = v::max(hi, p);
        }
        // One sample beyond the maximum for interpolation and a rounding guard.
        let area = Box3i::from_min_max(
            floor_to_int(lo) - Vector3i::splat(1),
            floor_to_int(hi) + Vector3i::splat(3),
        );
        if (0..3).any(|a| area.size[a] > 512) || area.size.volume_u64() > MAX_CONTACT_SAMPLES as u64
        {
            return Err("terrain contact snapshot exceeds sample budget");
        }
        grid.origin -= float(area.position);
        Ok((
            Self {
                samples: vec![0.0; area.size.volume_u64() as usize],
                size: area.size,
                grid,
                volume_size: volume.size(),
                volume_origin: volume.origin(),
                pitch,
                lod,
            },
            area,
        ))
    }

    /// Count grounded solid cells without removing any exposed material.
    pub fn anchored_samples(&self, volume: &Volume) -> Option<usize> {
        self.check(volume).ok()?;
        Some(
            volume
                .field
                .iter()
                .enumerate()
                .filter(|(i, d)| {
                    **d < 0 && self.embedded(super::volume::position(*i, volume.size()))
                })
                .count(),
        )
    }

    pub fn lod(&self) -> usize {
        self.lod
    }

    pub fn bytes(&self) -> usize {
        self.samples.len() * size_of::<f32>()
    }

    pub(super) fn check(&self, volume: &Volume) -> Result<(), &'static str> {
        if volume.size() != self.volume_size
            || volume.origin() != self.volume_origin
            || volume.blueprint().pitch() != self.pitch
        {
            return Err("ground contact grid mismatch");
        }
        Ok(())
    }

    /// Check the cell's centre and corners. A free sample with one corner
    /// embedded in terrain would spawn an overlapping box collider.
    pub(super) fn embedded(&self, p: Vector3i) -> bool {
        let centre = self.grid.xform(float(p));
        let inside = |point: Vector3f| {
            get_sdf_interpolated(
                |q| {
                    if (0..3).any(|i| q[i] < 0 || q[i] >= self.size[i]) {
                        return -1.0;
                    }
                    self.samples[index(q, self.size)]
                },
                point,
            ) <= 0.0
        };
        if inside(centre) {
            return true;
        }
        for x in [-0.5, 0.5] {
            for y in [-0.5, 0.5] {
                for z in [-0.5, 0.5] {
                    if inside(centre + self.grid.basis.xform(Vector3f::new(x, y, z))) {
                        return true;
                    }
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::destruction::source::SourceMesh;
    use crate::destruction::support::SupportConfig;
    use crate::destruction::volume::{Blueprint, Brush, Mode, Operation};
    use crate::math::{Basis3f, Vector3f as V};
    use std::sync::Arc;
    mod fixture {
        use crate as voxel_core;
        include!("../../tests/destruction/fixture.rs");
    }

    fn pillar() -> Volume {
        let mesh = SourceMesh::new(fixture::cube(V::new(1.0, 3.0, 1.0))).unwrap();
        let base = Blueprint::prepare(Arc::new(mesh), 0.25, 0, false, 1).unwrap();
        Arc::new(base).instance(Mode::Smooth)
    }

    fn field(volume: &Volume, sdf: impl Fn(V) -> f32) -> GroundContact {
        let (mut contact, area) =
            GroundContact::layout(volume, Transform3f::identity(), 0).unwrap();
        for p in area.iter_cells_zxy() {
            contact.samples[index(p - area.position, area.size)] = sdf(float(p));
        }
        contact
    }

    fn solids(object: &Volume) -> std::collections::BTreeMap<[i32; 3], u8> {
        object
            .field
            .iter()
            .enumerate()
            .filter(|(_, s)| **s < 0)
            .map(|(i, _)| {
                let p = super::super::volume::position(i, object.size()) + object.offset;
                ([p.x, p.y, p.z], object.field.paint(i))
            })
            .collect()
    }

    #[test]
    fn only_a_detached_island_splits_at_the_ground_and_survives_reload() {
        for mode in [Mode::Smooth, Mode::Cubes] {
            let mut v = pillar();
            v.set_mode(mode);
            let ground = field(&v, |p| p.y);
            let original = v.delta();
            assert!(v
                .detach_with_ground(&[], SupportConfig::default(), Some(&ground))
                .unwrap()
                .0
                .is_empty());
            assert_eq!(v.delta(), original);
            v.edit(
                V::new(0., -1., 0.),
                Brush::Box(V::new(2., 0.3, 2.)),
                Operation::Cut,
            )
            .unwrap();
            v.edit(V::new(1., 1., 0.), Brush::Sphere(0.35), Operation::Build(5))
                .unwrap();
            let before = solids(&v);
            let (mut bodies, held) = v
                .detach_with_ground(&[], SupportConfig::default(), Some(&ground))
                .unwrap();
            assert!(held > 0);
            assert_eq!(bodies.len(), 1);
            let body = bodies.pop().unwrap();
            let mut combined = solids(&v);
            for (p, paint) in solids(&body) {
                assert!(combined.insert(p, paint).is_none());
                assert!(!ground.embedded(Vector3i::new(p[0], p[1], p[2])));
            }
            assert_eq!(combined, before);
            assert_eq!(solids(&v.fork_delta(&body.delta()).unwrap()), solids(&body));
            let mut restored = v.fork_delta(&v.delta()).unwrap();
            assert_eq!(solids(&restored), solids(&v));
            assert!(restored
                .detach_with_ground(&[], SupportConfig::default(), Some(&ground))
                .unwrap()
                .0
                .is_empty());
            let remaining = restored.solid_count();
            let dug = field(&restored, |_| 1.);
            let (released, held_again) = restored
                .detach_with_ground(&[], SupportConfig::default(), Some(&dug))
                .unwrap();
            assert_eq!(held_again, 0);
            assert_eq!(
                released.iter().map(Volume::solid_count).sum::<usize>(),
                remaining
            );
            assert_eq!(restored.solid_count(), 0);
        }
    }

    #[test]
    fn ridge_and_excavated_pocket_under_the_same_intact_footing() {
        let mut v = pillar();
        let initial = v.solid_count();
        let ridge = field(&v, |p| p.y + 2.4 + p.x.abs() * 1.5);
        let config = SupportConfig::default();
        assert!(v
            .detach_with_ground(&[], config, Some(&ridge))
            .unwrap()
            .0
            .is_empty());
        // A cave with the same ground height above it leaves an open gap.
        let pocket = field(&v, |p| (p.y + 4.0).min(4.0 - p.y));
        let (pieces, embedded) = v.detach_with_ground(&[], config, Some(&pocket)).unwrap();
        assert_eq!(embedded, 0);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].solid_count(), initial);
        assert_eq!(v.solid_count(), 0);
    }

    #[test]
    fn diagonal_cut_preserves_the_material_on_a_sloping_contact() {
        let mut v = pillar();
        v.edit(
            V::new(-1., -1.5, 0.),
            Brush::Capsule {
                end: V::new(1., -0.5, 0.),
                radius: 1.25,
            },
            Operation::Cut,
        )
        .unwrap();
        let ground = field(&v, |p| p.y - p.x * 0.6 - 0.4);
        let before = solids(&v);
        let (bodies, held) = v
            .detach_with_ground(&[], SupportConfig::default(), Some(&ground))
            .unwrap();
        assert!(!bodies.is_empty() && held > 0);
        let mut combined = solids(&v);
        for body in bodies {
            for (p, paint) in solids(&body) {
                assert!(combined.insert(p, paint).is_none());
                assert!(!ground.embedded(Vector3i::new(p[0], p[1], p[2])));
            }
        }
        assert_eq!(combined, before);
    }

    #[test]
    fn an_overhang_separates_two_free_regions_in_the_same_column() {
        let mut v = pillar();
        let ground = field(&v, |p| p.y.abs() - 0.5);
        let before = v.solid_count();
        let config = SupportConfig {
            faces: 0,
            ..Default::default()
        };
        let (bodies, held) = v.detach_with_ground(&[], config, Some(&ground)).unwrap();
        assert_eq!(bodies.len(), 2);
        assert!(held > 0);
        assert_eq!(held, v.solid_count());
        assert_eq!(
            held + bodies.iter().map(Volume::solid_count).sum::<usize>(),
            before
        );
        for b in bodies {
            let bounds = b.mass_boxes(32).boxes;
            assert!(bounds.iter().all(|(lo, hi)| hi.y < -0.5 || lo.y > 0.5));
        }
    }

    #[test]
    fn budget_failure_before_or_after_ground_partition_is_atomic() {
        for ridge in [false, true] {
            let mut v = pillar();
            if !ridge {
                v.edit(V::zero(), Brush::Box(V::new(2., 0.3, 2.)), Operation::Cut)
                    .unwrap();
            }
            let ground = field(&v, |p| if ridge { p.y.abs() - 0.5 } else { 1.0 });
            let before = v.delta();
            let config = SupportConfig {
                faces: 0,
                max_fragments: 1,
                ..Default::default()
            };
            assert_eq!(
                v.detach_with_ground(&[], config, Some(&ground)).err(),
                Some("independent islands exceed fragment budget")
            );
            assert_eq!(v.delta(), before);
        }
    }

    #[test]
    fn buried_material_cannot_be_launched_by_impact_or_gravity() {
        let mut v = pillar();
        let ground = field(&v, |_| -1.);
        let before = v.delta();
        let struck = v
            .impact_with_ground(V::zero(), V::zero(), 1., 4, 1, Some(&ground))
            .unwrap();
        assert!(struck.is_empty());
        let (pieces, count) = v
            .detach_with_ground(
                &[],
                SupportConfig {
                    faces: 0,
                    ..Default::default()
                },
                Some(&ground),
            )
            .unwrap();
        assert!(pieces.is_empty());
        assert_eq!(count, v.solid_count());
        assert_eq!(before, v.delta());
    }

    #[test]
    fn a_mismatched_or_unbounded_grid_cannot_edit_the_volume() {
        let mut v = pillar();
        for transform in [
            Transform3f::new(Basis3f::identity(), V::splat(f32::NAN)),
            Transform3f::new(
                Basis3f::from_axes(V::zero(), V::zero(), V::zero()),
                V::zero(),
            ),
            Transform3f::new(Basis3f::identity(), V::splat(1.0e9)),
        ] {
            assert!(GroundContact::layout(&v, transform, 0).is_err());
        }
        let mut ground = field(&v, |_| 1.);
        ground.pitch *= 2.;
        let before = v.delta();
        assert!(v
            .detach_with_ground(&[], SupportConfig::default(), Some(&ground))
            .is_err());
        assert_eq!(before, v.delta());
    }
}
