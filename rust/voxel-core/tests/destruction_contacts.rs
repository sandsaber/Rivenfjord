#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::{cube, X, Y, Z};
use std::sync::Arc;
use voxel_core::destruction::{
    contact::{contact_patches, ContactGeometry, ContactPatch, ContactPose, ContactSolid},
    source::SourceMesh,
    support::SupportConfig,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::{vector3::math as v, Box3i, Vector3f as V, Vector3i};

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

/// Two cuts leave three parts. The bottom plane of the bar runs under all of
/// them, and only the ends lie on something.
#[test]
fn a_part_between_two_cuts_touches_no_seat() {
    let source = Arc::new(SourceMesh::new(cube(V::new(4.0, 0.25, 0.25))).unwrap());
    let base = Arc::new(Blueprint::prepare(source, PITCH, 2, false, 1).unwrap());
    let mut bar = base.instance(Mode::Smooth);
    let ends = [-3.9_f32, 3.9].map(|x| {
        let at = (V::new(x, -0.25, 0.0) - bar.origin()) / PITCH;
        let cell = Vector3i::new(at.x as i32, at.y as i32, at.z as i32);
        Box3i::new(cell - Vector3i::splat(1), Vector3i::splat(3))
    });
    assert_eq!(bar.loose_samples(&ends), Ok(0));
    for x in [-1.5, 1.5] {
        cut(&mut bar, V::new(x, 0.0, 0.0), V::new(0.3, 1.0, 1.0));
    }
    let middle = bar.loose_samples(&ends).unwrap();
    assert!(middle > 0 && middle < bar.solid_count(), "{middle}");
    // Without its seat the end is loose too, and with none there is nothing
    // to say of a field that something else holds.
    assert!(bar.loose_samples(&ends[..1]).unwrap() > middle);
    assert_eq!(bar.loose_samples(&[]), Ok(0));

    let config = SupportConfig {
        faces: 0,
        ..SupportConfig::default()
    };
    let before = bar.solid_count();
    let parts = bar.detach(&ends, config).unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].solid_count(), middle);
    assert_eq!(bar.solid_count(), before - middle);
    assert_eq!(bar.loose_samples(&ends), Ok(0));
}

#[test]
fn a_patch_tells_the_box_its_faces_lie_in() {
    let base = base();
    let mut lower = base.instance(Mode::Smooth);
    let upper = base.instance(Mode::Smooth);
    cut(&mut lower, V::new(0.0, 1.0, 0.0), V::new(0.25, 0.6, 2.0));
    let patches = contact(&lower, &upper);
    assert_eq!(patches.len(), 2);
    for patch in patches {
        let side = patch.centroid.x.signum();
        assert!((patch.lo.y - patch.hi.y).abs() < 1e-3);
        assert!(patch.lo.x * side > 0.2 && patch.hi.x * side > 0.2);
        assert!((patch.hi.z - patch.lo.z - 2.0).abs() < 2.0 * PITCH);
    }
}

/// A bar with a knob a cell away from it. The field never joined them.
#[test]
fn a_detail_the_field_never_joined_goes_with_the_wall_next_to_it() {
    let mut faces = cube(V::new(2.0, 0.25, 0.25));
    for mut knob in cube(V::splat(0.15)) {
        knob.vertices = knob.vertices.map(|p| p + V::new(1.0, 0.52, 0.0));
        faces.push(knob);
    }
    let source = Arc::new(SourceMesh::new(faces).unwrap());
    let base = Arc::new(Blueprint::prepare(source, PITCH, 2, false, 1).unwrap());
    let mut bar = base.instance(Mode::Smooth);
    let end = (V::new(-1.9, -0.25, 0.0) - bar.origin()) / PITCH;
    let cell = Vector3i::new(end.x as i32, end.y as i32, end.z as i32);
    let mut held = vec![Box3i::new(cell - Vector3i::splat(1), Vector3i::splat(3))];
    let knob = bar.loose_samples(&held).unwrap();
    assert!(knob > 0 && knob < 64, "{knob}");
    let apart = bar.unjoined(&held).unwrap();
    assert_eq!(apart.len(), 1);
    held.extend(apart);
    assert_eq!(bar.loose_samples(&held), Ok(0));

    // A cut elsewhere leaves it, a cut of the bar under it does not.
    cut(&mut bar, V::new(-0.5, 0.25, 0.0), V::splat(0.1));
    assert_eq!(bar.unjoined(&held[..1]).unwrap().len(), 1);
    cut(&mut bar, V::new(1.0, 0.0, 0.0), V::new(0.5, 0.26, 1.0));
    assert!(bar.unjoined(&held[..1]).unwrap().is_empty());
    assert!(bar.loose_samples(&held[..1]).unwrap() >= knob);
}
