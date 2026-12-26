#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::{cube, X, Y, Z};
use std::sync::Arc;
use voxel_core::destruction::{
    contact::{contact_patches, ContactGeometry, ContactPatch, ContactPose, ContactSolid},
    source::SourceMesh,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::{vector3::math as v, Vector3f as V};

const PITCH: f32 = 0.125;

fn base() -> Arc<Blueprint> {
    let source = Arc::new(SourceMesh::new(cube(V::splat(1.0))).unwrap());
    Arc::new(Blueprint::prepare(source, PITCH, 2, false, 1).unwrap())
}

fn solid(geometry: ContactGeometry<'_>, origin: V, material: u8) -> ContactSolid<'_> {
    ContactSolid {
        geometry,
        pose: ContactPose {
            axes: [X, Y, Z],
            origin,
        },
        substrate: material,
    }
}

fn contact(a: &Volume, b: &Volume) -> Vec<ContactPatch> {
    contact_patches(
        solid(ContactGeometry::Voxels(a), -Y, 1),
        solid(ContactGeometry::Voxels(b), Y, 2),
        V::new(-1.28, -0.28, -1.28),
        V::new(1.28, 0.28, 1.28),
        PITCH,
    )
    .unwrap()
}

fn cut(volume: &mut Volume, position: V, extent: V) {
    volume
        .edit(position, Brush::Box(extent), Operation::Cut)
        .unwrap();
}

#[test]
fn distant_bearings_keep_the_original_surface_only_outside_the_edit() {
    let base = base();
    let mut post = base.instance(Mode::Smooth);
    let lo = V::new(-1.0, -1.1, -1.0);
    let hi = V::new(1.0, -0.75, 1.0);
    assert!(post.matches_source_in(lo, hi));
    cut(&mut post, Y, V::new(1.5, 0.5, 1.5));
    assert!(!post.matches_source());
    assert!(post.matches_source_in(lo, hi));
    assert!(!post.matches_source_in(-hi, -lo));
    assert!(!post.matches_source_in(hi, lo));
    assert!(!post.matches_source_in(V::splat(f32::NAN), hi));
    cut(&mut post, -Y, V::new(1.5, 0.5, 1.5));
    assert!(!post.matches_source_in(lo, hi));
    post.edit(-Y, Brush::Box(V::splat(1.5)), Operation::Restore)
        .unwrap();
    assert!(post.matches_source_in(lo, hi));
}

#[test]
fn severing_and_restoring_the_same_interface_rebuilds_contact() {
    let base = base();
    let mut a = base.instance(Mode::Smooth);
    let b = base.instance(Mode::Smooth);
    let intact = contact(&a, &b);
    assert_eq!(intact.len(), 1, "{intact:?}");
    assert!((intact[0].area - 4.0).abs() < 0.7, "{intact:?}");
    assert!(v::length(intact[0].centroid) < PITCH, "{intact:?}");
    assert!(v::dot(intact[0].normal, Y) > 0.99);
    assert_eq!(intact[0].materials, [1, 2]);
    cut(&mut a, Y, V::new(1.5, 0.5, 1.5));
    assert!(a.solid_count() > 0);
    assert!(contact(&a, &b).is_empty());
    a.edit(Y, Brush::Box(V::splat(2.0)), Operation::Restore)
        .unwrap();
    assert_eq!(contact(&a, &b), intact);
}

#[test]
fn a_cut_strip_tears_the_contact_into_independent_patches() {
    let base = base();
    let mut a = base.instance(Mode::Smooth);
    let b = base.instance(Mode::Smooth);
    cut(&mut a, Y, V::new(0.35, 0.45, 1.5));
    let patches = contact(&a, &b);
    assert_eq!(patches.len(), 2, "{patches:?}");
    assert!(
        patches[0].centroid.x < -0.35 && patches[1].centroid.x > 0.35,
        "{patches:?}"
    );
    assert!(
        patches.iter().all(|p| p.area < 2.0 && p.area > 0.8),
        "{patches:?}"
    );
    assert_eq!(contact(&a, &b), patches);
}

#[test]
fn opposing_nonoverlapping_surviving_material_carries_nothing() {
    let base = base();
    let mut a = base.instance(Mode::Smooth);
    let mut b = base.instance(Mode::Smooth);
    cut(&mut a, Y - X * 0.5, V::new(0.8, 0.5, 1.5));
    cut(&mut b, -Y + X * 0.5, V::new(0.8, 0.5, 1.5));
    assert!(a.solid_count() > 0 && b.solid_count() > 0);
    assert!(contact(&a, &b).is_empty());
}

#[test]
fn cold_geometry_gap_and_edited_voxels_are_tested_on_the_same_interface() {
    let base = base();
    let mut a = base.instance(Mode::Smooth);
    let mesh = base.source();
    let probe = |a: ContactGeometry<'_>, gap: f32| {
        contact_patches(
            solid(a, -Y, 1),
            solid(ContactGeometry::Source(mesh), Y * (1.0 + gap), 2),
            V::new(-1.28, -0.28, -1.28),
            V::new(1.28, 0.28, 1.28),
            PITCH,
        )
        .unwrap()
    };
    assert_eq!(probe(ContactGeometry::Source(mesh), 0.0).len(), 1);
    assert_eq!(probe(ContactGeometry::Voxels(&a), 0.0).len(), 1);
    // Clearance smaller than one sample is still air between surfaces.
    assert!(probe(ContactGeometry::Source(mesh), 0.06).is_empty());
    assert!(probe(ContactGeometry::Voxels(&a), 0.06).is_empty());
    cut(&mut a, Y, V::new(1.5, 0.45, 1.5));
    assert!(probe(ContactGeometry::Voxels(&a), 0.0).is_empty());
}

#[test]
fn construction_material_is_measured_on_the_changed_side() {
    let base = base();
    let mut a = base.instance(Mode::Smooth);
    let b = base.instance(Mode::Smooth);
    cut(&mut a, Y, V::new(1.5, 0.45, 1.5));
    a.edit(
        Y * 0.75,
        Brush::Box(V::new(0.5, 0.25, 0.5)),
        Operation::Build(5),
    )
    .unwrap();
    let repaired = contact(&a, &b);
    assert_eq!(repaired.len(), 1, "{repaired:?}");
    assert_eq!(repaired[0].materials, [5, 2]);
    assert!(repaired[0].area < 1.5 && repaired[0].area > 0.5);
}

#[test]
fn world_pose_turns_the_contact_centroid_and_normal() {
    let base = base();
    let a = base.instance(Mode::Smooth);
    let b = base.instance(Mode::Smooth);
    let angle = 0.6_f32;
    let x = V::new(angle.cos(), angle.sin(), 0.0);
    let y = V::new(-angle.sin(), angle.cos(), 0.0);
    let center = V::new(10.3, 21.7, -5.2);
    let pose = |origin| ContactPose {
        origin,
        axes: [x, y, Z],
    };
    let patches = contact_patches(
        ContactSolid {
            geometry: ContactGeometry::Voxels(&a),
            pose: pose(center - y),
            substrate: 1,
        },
        ContactSolid {
            geometry: ContactGeometry::Voxels(&b),
            pose: pose(center + y),
            substrate: 2,
        },
        center - V::new(1.25, 1.25, 1.25),
        center + V::new(1.25, 1.25, 1.25),
        PITCH,
    )
    .unwrap();
    assert_eq!(patches.len(), 1, "{patches:?}");
    assert!(
        v::length(patches[0].centroid - center) < PITCH,
        "{patches:?}"
    );
    assert!(v::dot(patches[0].normal, y) > 0.98, "{patches:?}");
    assert!((patches[0].area - 4.0).abs() < 0.7, "{patches:?}");
}

#[test]
fn a_cropped_upper_fragment_carries_the_contact_not_its_static_parent() {
    use voxel_core::destruction::support::SupportConfig;

    let base = base();
    let mut a = base.instance(Mode::Smooth);
    let b = base.instance(Mode::Smooth);
    cut(&mut a, V::zero(), V::new(1.5, 0.2, 1.5));
    let fragments = a.detach(&[], SupportConfig::default()).unwrap();
    assert_eq!(fragments.len(), 1);
    assert!(a.solid_count() > 0);
    assert!(contact(&a, &b).is_empty());
    let patches = contact(&fragments[0], &b);
    assert_eq!(patches.len(), 1, "{patches:?}");
    assert!(patches[0].area > 3.0, "{patches:?}");
    assert!(v::length(patches[0].centroid) < PITCH);
}

#[test]
fn contact_on_a_lattice_node_is_measured_once() {
    let base = base();
    let mesh = base.source();
    let patches = contact_patches(
        solid(ContactGeometry::Source(mesh), -Y, 1),
        solid(ContactGeometry::Source(mesh), Y, 2),
        V::new(-1.28, -PITCH * 0.5, -1.28),
        V::new(1.28, PITCH * 0.5, 1.28),
        PITCH,
    )
    .unwrap();
    assert_eq!(patches.len(), 1, "{patches:?}");
    assert!((patches[0].area - 4.0).abs() < 0.7, "{patches:?}");
}

#[test]
fn mixed_exact_node_contact_and_empty_halo_work_in_both_roles() {
    let base = base();
    let mut field = base.instance(Mode::Smooth);
    let lo = V::new(-1.28, -PITCH * 0.5, -1.28);
    let hi = V::new(1.28, PITCH * 0.5, 1.28);
    let cold = solid(ContactGeometry::Source(base.source()), Y, 2);
    let probe = |field: &Volume| {
        let voxel = solid(ContactGeometry::Voxels(field), -Y, 1);
        for (first, second) in [(voxel, cold), (cold, voxel)] {
            let patches = contact_patches(first, second, lo, hi, PITCH).unwrap();
            if field.matches_source() {
                assert_eq!(patches.len(), 1, "{patches:?}");
                assert!((patches[0].area - 4.0).abs() < 0.7, "{patches:?}");
                assert_eq!(patches[0].materials, [first.substrate, second.substrate]);
            } else {
                assert!(patches.is_empty(), "{patches:?}");
            }
        }
    };
    probe(&field);
    cut(&mut field, Y, V::new(1.5, 0.6, 1.5));
    assert!(field.solid_count() > 0);
    probe(&field);
    let voxel = solid(ContactGeometry::Voxels(&field), -Y, 1);
    assert_eq!(
        contact_patches(voxel, cold, lo, V::splat(2_000.0), PITCH),
        Err("contact sample budget exceeded")
    );
}

/// A rail thinner than two cells on a floor whose top lies between two.
fn rail() -> (Arc<Blueprint>, Arc<SourceMesh>) {
    let source = Arc::new(SourceMesh::new(cube(V::new(2.0, 0.45, 0.17))).unwrap());
    (
        Arc::new(Blueprint::prepare(source.clone(), 0.25, 2, false, 1).unwrap()),
        source,
    )
}

fn on_floor(rail: ContactGeometry<'_>, floor: &SourceMesh) -> f32 {
    contact_patches(
        solid(ContactGeometry::Source(floor), V::new(0.0, -0.3, 0.0), 1),
        solid(rail, V::new(0.0, 0.45, 0.0), 2),
        V::new(-2.2, -0.28, -0.4),
        V::new(2.2, 0.28, 0.4),
        PITCH,
    )
    .unwrap()
    .iter()
    .map(|p| p.area)
    .sum()
}

#[test]
fn a_nick_away_from_the_joint_keeps_the_contact() {
    let (base, source) = rail();
    let floor = SourceMesh::new(cube(V::new(4.0, 0.3, 4.0))).unwrap();
    let cold = on_floor(ContactGeometry::Source(&source), &floor);
    assert!(cold > 1.0, "{cold}");
    // Nothing was cut: another representation is not another contact.
    let intact = base.instance(Mode::Smooth);
    assert_eq!(on_floor(ContactGeometry::Voxels(&intact), &floor), cold);
    // One corner of the top is gone.
    let mut nicked = base.instance(Mode::Smooth);
    cut(&mut nicked, V::new(2.0, 0.45, 0.0), V::splat(0.3));
    assert!(nicked.solid_count() < intact.solid_count());
    let left = on_floor(ContactGeometry::Voxels(&nicked), &floor);
    assert!((left - cold).abs() < cold * 0.02, "{left} of {cold}");
    // Half of the foot is gone, and half of the contact with it.
    let mut halved = base.instance(Mode::Smooth);
    cut(&mut halved, V::new(1.0, -0.45, 0.0), V::new(1.0, 0.3, 0.5));
    let left = on_floor(ContactGeometry::Voxels(&halved), &floor);
    assert!((left - cold * 0.5).abs() < cold * 0.1, "{left} of {cold}");
    // The whole foot is gone.
    let mut hung = base.instance(Mode::Smooth);
    cut(&mut hung, V::new(0.0, -0.45, 0.0), V::new(3.0, 0.3, 0.5));
    assert!(hung.solid_count() > 0);
    assert_eq!(on_floor(ContactGeometry::Voxels(&hung), &floor), 0.0);
}
