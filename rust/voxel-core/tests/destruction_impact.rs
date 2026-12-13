#[path = "destruction/fixture.rs"]
mod fixture;

use std::collections::{BTreeSet, HashSet};
use voxel_core::destruction::{
    mesh::Slot,
    service::Templates,
    volume::{Brush, Mode, Operation, Volume},
};
use voxel_core::math::{conv::round_to_int, Box3i, Vector3f as V, Vector3i};

fn slab(mode: Mode) -> Volume {
    Templates::default()
        .prepare(fixture::cube(V::new(1.5, 1., 0.5)), 0.125, 3, false)
        .unwrap()
        .0
        .instance(mode)
}

// Compare crops in the original model grid, including fragments of fragments.
fn solids(volume: &Volume) -> HashSet<Vector3i> {
    let base = volume.blueprint();
    let offset = round_to_int((volume.origin() - base.origin()) / base.pitch());
    let points: HashSet<_> = Box3i::new(Vector3i::zero(), volume.size())
        .iter_cells_zxy()
        .filter(|&p| volume.signed_sample(p).unwrap() < 0)
        .map(|p| offset + p)
        .collect();
    assert_eq!(points.len(), volume.solid_count());
    points
}

fn check_partition(before: &Volume, parent: &Volume, children: &[Volume]) {
    assert!(parent.revision() > before.revision());
    assert!(parent.dirty_count() > 0);
    assert_eq!(parent.is_fragment(), before.is_fragment());
    assert!(children
        .iter()
        .all(|c| c.is_fragment() && c.solid_count() > 0));
    let mut unclaimed = solids(before);
    for part in std::iter::once(parent).chain(children) {
        assert_eq!(part.mode(), before.mode());
        let delta = part.delta();
        let copy = before.fork_delta(&delta).unwrap();
        assert_eq!(copy.delta(), delta);
        let points = solids(part);
        assert_eq!(solids(&copy), points);
        for p in points {
            assert!(
                unclaimed.remove(&p),
                "duplicate or unexpected solid at {p:?}"
            );
        }
    }
    assert!(unclaimed.is_empty(), "lost {} solids", unclaimed.len());
}

#[test]
fn capsule_transfers_each_solid_once_and_preserves_materials() {
    // Both endpoints lie on the front layer of solid samples.
    let a = V::new(-0.9375, 0.3125, 0.4375);
    let b = V::new(0.8125, 0.3125, 0.4375);
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut before = slab(mode);
        before
            .edit(a, Brush::Sphere(0.3), Operation::Build(4))
            .unwrap();
        before.rebuild().unwrap();
        let mut parent = before.clone();
        let mut chips = parent.impact(a, b, 0.45, 6, 8).unwrap();
        assert!((2..=6).contains(&chips.len()));
        check_partition(&before, &parent, &chips);

        let mut replay = before.clone();
        let repeated = replay.impact(a, b, 0.45, 6, 8).unwrap();
        assert_eq!(parent.delta(), replay.delta());
        assert!(chips
            .iter()
            .map(Volume::delta)
            .eq(repeated.iter().map(Volume::delta)));

        let mut slots = BTreeSet::new();
        for chip in &mut chips {
            for tile in chip.rebuild().unwrap() {
                slots.extend(tile.surfaces.into_keys());
            }
        }
        for slot in [Slot::Original(4), Slot::Interior, Slot::Built(4)] {
            assert!(slots.contains(&slot), "missing {slot:?} in {mode:?}");
        }

        let occupied = |v: &Volume, p: V| {
            let index = round_to_int((p - v.origin()) / v.blueprint().pitch());
            v.signed_sample(index).is_some_and(|d| d < 0)
        };
        for p in [a, (a + b) * 0.5, b] {
            assert!(!occupied(&parent, p));
        }
        assert!(occupied(&parent, V::new(0., -0.8, 0.)));
        let chip = chips.iter().find(|v| occupied(v, b)).unwrap();
        let mut loaded = before.fork_delta(&chip.delta()).unwrap();
        loaded.rebuild().unwrap();
        let saved = loaded.clone();
        let smaller = loaded.impact(b, b, 0.2, 1, 1).unwrap();
        assert_eq!(smaller.len(), 1);
        check_partition(&saved, &loaded, &smaller);
    }
}

#[test]
fn invalid_requests_and_misses_leave_the_field_and_revision_untouched() {
    let mut volume = slab(Mode::Smooth);
    let p = V::zero();
    volume.edit(p, Brush::Sphere(0.5), Operation::Cut).unwrap();
    volume.rebuild().unwrap();
    let state = |v: &Volume| (v.revision(), v.dirty_count(), v.delta());
    let before = state(&volume);
    for (a, b, radius, pieces, minimum) in [
        (V::splat(f32::NAN), p, 1., 2, 1),
        (p, V::splat(f32::INFINITY), 1., 2, 1),
        (p, p, f32::NAN, 2, 1),
        (p, p, 0., 2, 1),
        (p, p, -1., 2, 1),
        (p, p, 1., 0, 1),
        (p, p, 1., 17, 1),
        (p, p, 1., 2, 0),
    ] {
        assert!(volume.impact(a, b, radius, pieces, minimum).is_err());
        assert_eq!(state(&volume), before);
    }
    for miss in [p, V::splat(10.)] {
        assert!(volume.impact(miss, miss, 0.15, 16, 1).unwrap().is_empty());
        assert_eq!(state(&volume), before);
    }
}

#[test]
fn shared_edges_have_complementary_crossings_and_unique_attachment_owners() {
    let source = slab(Mode::Smooth);
    let mut parent = source.clone();
    let parts = parent
        .impact(V::new(0.1, 0., 0.6), V::new(-0.2, 0.1, -0.5), 0.82, 9, 20)
        .unwrap();
    assert_eq!(parts.len(), 9);
    assert!(parts.iter().all(|p| p.solid_count() >= 20));
    assert!(parts
        .iter()
        .any(|part| part.solid_count() != parts[0].solid_count()));
    let fields: Vec<_> = std::iter::once(&parent).chain(&parts).collect();
    let mut owners = std::collections::HashMap::new();
    for (id, field) in fields.iter().enumerate() {
        assert!(!field.matches_source());
        for p in solids(field) {
            assert!(owners.insert(p, id).is_none());
        }
    }
    let offsets: Vec<_> = fields
        .iter()
        .map(|field| round_to_int((field.origin() - source.origin()) / source.blueprint().pitch()))
        .collect();
    let mut shared = 0;
    for (&p, &owner) in &owners {
        for step in [
            Vector3i::new(1, 0, 0),
            Vector3i::new(0, 1, 0),
            Vector3i::new(0, 0, 1),
        ] {
            let Some(&next) = owners.get(&(p + step)) else {
                continue;
            };
            if owner == next {
                continue;
            }
            for q in [p, p + step] {
                let a = fields[owner].signed_sample(q - offsets[owner]).unwrap();
                let b = fields[next].signed_sample(q - offsets[next]).unwrap();
                assert_eq!(a, -b);
            }
            shared += 1;
        }
    }
    assert!(shared > 200);
    let at = V::new(0.0625, 0.0625, 0.4375);
    assert_eq!(
        parts
            .iter()
            .filter(|v| v.attachment_distance(at) == Some(0.))
            .count(),
        1
    );
    assert_eq!(parent.attachment_distance(at), None);
    assert_eq!(source.attachment_distance(V::splat(f32::NAN)), None);
    assert_eq!(source.attachment_distance(V::splat(f32::MAX)), None);
    let hulls: Vec<_> = parts
        .iter()
        .map(|p| p.impact_hull(&p.mass_boxes(32)))
        .collect();
    assert!(hulls.iter().any(|points| !points.is_empty()));
    for (part, hull) in parts.iter().zip(hulls) {
        assert!(hull.len() <= 32 * 8);
        let last = part.origin()
            + voxel_core::math::conv::vec3i_to_vec3f(part.size()) * part.blueprint().pitch();
        for corner in hull {
            assert!(
                (0..3).all(|axis| corner[axis] >= part.origin()[axis] && corner[axis] < last[axis])
            );
        }
    }
}

#[test]
fn entire_piece_survives_reload_and_tiny_hits_keep_their_sample() {
    let mut parent = slab(Mode::Cubes);
    assert!(parent.matches_source());
    let mut whole = parent
        .impact(V::zero(), V::zero(), 5., 1, 1)
        .unwrap()
        .remove(0);
    assert_eq!(parent.solid_count(), 0);
    assert!(whole.matches_source());
    assert!(parent.fork_delta(&whole.delta()).unwrap().matches_source());
    let p = V::splat(0.0625);
    let chip = whole.impact(p, p, 0.05, 16, usize::MAX).unwrap().remove(0);
    assert_eq!(chip.solid_count(), 1);
    assert!(!whole.matches_source());
    assert!(chip.impact_hull(&chip.mass_boxes(32)).is_empty());
}

#[test]
fn convex_approximation_preserves_doorways_and_separate_posts() {
    for h in [0.7, 2.] {
        let mut wall = slab(Mode::Cubes);
        wall.edit(
            V::new(0., -0.4, 0.),
            Brush::Box(V::new(0.5, h, 2.)),
            Operation::Cut,
        )
        .unwrap();
        let arch = wall
            .impact(V::zero(), V::zero(), 5., 1, 1)
            .unwrap()
            .remove(0);
        let props = arch.mass_boxes(32);
        assert!(props.boxes.len() >= 2);
        assert!(
            arch.impact_hull(&props).is_empty(),
            "a hull sealed the opening"
        );
    }
}

#[test]
fn smooth_source_detection_respects_edits_in_the_outer_halo() {
    let mut wall = slab(Mode::Smooth);
    let solids = wall.solid_count();
    wall.edit(
        V::new(1.59375, 0.0625, 0.0625),
        Brush::Sphere(0.02),
        Operation::Build(1),
    )
    .unwrap();
    assert_eq!(solids, wall.solid_count());
    assert!(!wall.matches_source());
    let part = wall
        .impact(V::zero(), V::zero(), 5., 1, 1)
        .unwrap()
        .remove(0);
    assert!(!part.matches_source());
}
