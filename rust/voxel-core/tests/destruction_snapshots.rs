#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::cube;
use std::collections::BTreeMap;
use std::sync::Arc;
use voxel_core::destruction::{
    archive::fingerprint,
    mesh::{Slot, Tile},
    source::SourceMesh,
    support::SupportConfig,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::{conv::vec3i_to_vec3f as float, Box3i, Vector3f as V, Vector3i as I};

// Unit pitch and odd dimensions put samples at integer coordinates. The
// painted band crosses a tile boundary in a 35 x 25 x 21 sample grid.
const EXTENT: V = V::new(11.5, 6.5, 4.5);
const BAND: V = V::new(-2., 0., 0.);

fn source() -> Arc<Blueprint> {
    let faces = cube(EXTENT);
    let id = fingerprint(&faces);
    let mesh = Arc::new(SourceMesh::new(faces).unwrap());
    Arc::new(Blueprint::prepare(mesh, 1., 3, false, id).unwrap())
}

fn paint_band(volume: &mut Volume) {
    let cut = Brush::Box(V::new(1.5, 12., 12.));
    volume.edit(BAND, cut, Operation::Cut).unwrap();
    assert_eq!(volume.solid_count(), 20 * 13 * 9);
    volume
        .edit(V::zero(), Brush::Box(EXTENT), Operation::Build(4))
        .unwrap();
    assert_eq!(volume.solid_count(), 23 * 13 * 9);
}

type Tiles = BTreeMap<[i32; 3], Tile>;

fn update(active: &mut Tiles, volume: &mut Volume) {
    let count = volume.dirty_count();
    let tiles = volume.rebuild().unwrap();
    assert_eq!(tiles.len(), count);
    assert_eq!(volume.dirty_count(), 0);
    for tile in tiles {
        let p = tile.coordinate;
        active.insert([p.x, p.y, p.z], tile);
    }
}

// Cropping changes the tile origins and traversal order. Compare vertices
// in model coordinates, retaining the multiplicity at material seams.
fn upper_slab(tiles: &Tiles) -> Vec<(Slot, [u32; 3])> {
    let mut result = Vec::new();
    for tile in tiles.values() {
        for (&slot, vertices) in &tile.surfaces {
            for vertex in vertices {
                let p = vertex.position;
                if p.y > 0. {
                    result.push((slot, [p.x, p.y, p.z].map(f32::to_bits)));
                }
            }
        }
    }
    result.sort_unstable();
    result
}

fn check_replay(active: &Tiles, volume: &Volume) {
    let bytes = volume.delta();
    let mut replay = volume
        .blueprint()
        .instance(volume.mode())
        .fork_delta(&bytes)
        .unwrap();
    assert_eq!(replay.delta(), bytes);
    assert_eq!(replay.origin(), volume.origin());
    assert_eq!(replay.size(), volume.size());
    assert_eq!(replay.solid_count(), volume.solid_count());
    let full = replay.rebuild().unwrap();
    assert_eq!(full.len(), active.len());
    for tile in full {
        let p = tile.coordinate;
        let cached = &active[&[p.x, p.y, p.z]];
        assert_tile_eq(cached, &tile);
    }
}

fn assert_tile_eq(a: &Tile, b: &Tile) {
    assert_eq!(a.coordinate, b.coordinate);
    assert_eq!(a.secondary_uv, b.secondary_uv);
    assert_eq!(a.surfaces.len(), b.surfaces.len());
    for (slot, vertices) in &a.surfaces {
        let output = &b.surfaces[slot];
        assert_eq!(vertices.len(), output.len());
        for (left, right) in vertices.iter().zip(output) {
            assert_eq!(left.position, right.position);
            assert_eq!(left.normal, right.normal);
            assert_eq!(left.uv, right.uv);
            assert_eq!(left.color, right.color);
            assert_eq!(left.tangent, right.tangent);
        }
    }
}

#[test]
fn paint_only_changes_survive_replay_and_snapshot_rollback() {
    let base = source();
    for mode in [Mode::Smooth, Mode::Cubes] {
        let clean = base.instance(mode);
        let mut edited = clean.clone();
        let mut active = Tiles::new();
        edited.invalidate_all();
        update(&mut active, &mut edited);
        paint_band(&mut edited);
        update(&mut active, &mut edited);
        check_replay(&active, &edited);
        assert!(active
            .values()
            .any(|tile| tile.surfaces.contains_key(&Slot::Built(4))));

        // RVD1 stores one Z-X-Y index, distance and material per change.
        // Rebuilding the exact box brings every distance back to its source.
        let bytes = edited.delta();
        assert_eq!(&bytes[..4], b"RVD1");
        let raw = lz4_flex::decompress_size_prepended(&bytes[12..]).unwrap();
        let mut changes = raw[32..].chunks_exact(7);
        let grid = Box3i::new(I::zero(), base.size());
        for (i, p) in grid.iter_cells_zxy().enumerate() {
            let d = clean.signed_sample(p).unwrap();
            assert_eq!(edited.signed_sample(p), Some(d), "{p:?}");
            let world = base.origin() + float(p);
            if d < 0 && (world.x - BAND.x).abs() < 1.5 {
                let record = changes.next().unwrap();
                assert_eq!(record[..4], (i as u32).to_le_bytes());
                assert_eq!(record[4..6], d.to_le_bytes());
                assert_eq!(record[6], 4);
            }
        }
        assert!(changes.next().is_none());
        assert!(changes.remainder().is_empty());

        let revision = edited.revision();
        assert_eq!(
            edited.edit(V::zero(), Brush::Box(EXTENT), Operation::Build(5)),
            Ok(0)
        );
        assert_eq!(edited.revision(), revision);
        assert_eq!(edited.dirty_count(), 0);
        let snapshot = edited.clone();
        let band = Brush::Box(V::new(1.5, 7., 5.));
        assert_eq!(edited.edit(BAND, band, Operation::Restore), Ok(3 * 13 * 9));
        assert_eq!(edited.delta(), clean.delta());
        assert!(edited.dirty_count() > 0 && edited.dirty_count() < active.len());
        let dirty = edited.dirty_count();
        assert!(edited.rebuild_with_budget(&mut 0).is_err());
        assert_eq!(edited.dirty_count(), dirty);
        assert_eq!(snapshot.delta(), bytes);
        assert_eq!(snapshot.revision(), revision);
        assert_eq!(snapshot.dirty_count(), 0);
        check_replay(&active, &snapshot);
        update(&mut active, &mut edited);
        check_replay(&active, &edited);
    }
}

#[test]
fn translated_fragment_keeps_paint_mass_and_air_baseline() {
    let base = source();
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut parent = base.instance(mode);
        paint_band(&mut parent);
        parent
            .edit(V::zero(), Brush::Box(V::new(14., 1.5, 9.)), Operation::Cut)
            .unwrap();
        parent.invalidate_all();
        let mut parent_tiles = Tiles::new();
        update(&mut parent_tiles, &mut parent);
        let upper = upper_slab(&parent_tiles);
        assert!(upper.iter().any(|(slot, _)| *slot == Slot::Built(4)));
        let split = parent.clone();
        let before = split.delta();
        let mut pieces = parent.detach(&[], SupportConfig::default()).unwrap();
        assert_eq!(pieces.len(), 1);
        let mut child = pieces.pop().unwrap();
        assert_eq!(split.delta(), before);
        assert_eq!(
            parent.solid_count() + child.solid_count(),
            split.solid_count()
        );
        update(&mut parent_tiles, &mut parent);
        check_replay(&parent_tiles, &parent);
        assert!(upper_slab(&parent_tiles).is_empty());

        // The upper slab occupies x = -11..11, y = 2..6, z = -4..4.
        let lo = V::new(-11.5, 1.5, -4.5);
        let hi = V::new(11.5, 6.5, 4.5);
        assert_eq!(child.solid_count(), 23 * 5 * 9);
        let mass = child.mass_boxes(1);
        assert_eq!(mass.boxes, [(lo, hi)]);
        assert_eq!(mass.center, (lo + hi) * 0.5);
        let expected = V::new(5. * 5. + 9. * 9., 23. * 23. + 9. * 9., 23. * 23. + 5. * 5.) / 12.;
        for axis in 0..3 {
            assert!((mass.inertia[axis] - expected[axis]).abs() < 1e-5);
        }

        let mut active = Tiles::new();
        update(&mut active, &mut child);
        let cropped = upper_slab(&active);
        assert_eq!(cropped.len(), upper.len());
        for (actual, original) in cropped.iter().zip(upper) {
            assert_eq!(*actual, original);
        }
        check_replay(&active, &child);
        let snapshot = child.clone();
        let point = V::new(-2., 4., 0.);
        let spot = || Brush::Sphere(0.5);
        assert_eq!(child.edit(point, spot(), Operation::Restore), Ok(1));
        assert_eq!(child.edit(point, spot(), Operation::Restore), Ok(0));
        let local = voxel_core::math::conv::round_to_int(point - child.origin());
        assert!(snapshot.signed_sample(local).unwrap() < 0);
        assert_eq!(child.signed_sample(local), Some(i16::MAX));
        assert_eq!(child.solid_count() + 1, snapshot.solid_count());
        update(&mut active, &mut child);
        check_replay(&active, &child);

        // Roll back the cavity from a saved fragment on the edited object.
        let mut restored = child.fork_delta(&snapshot.delta()).unwrap();
        assert_eq!(restored.signed_sample(local), snapshot.signed_sample(local));
        assert_eq!(restored.mass_boxes(1).boxes, mass.boxes);
        update(&mut active, &mut restored);
        check_replay(&active, &snapshot);
    }
}

#[test]
fn adjacent_fragment_crops_share_air_but_never_steal_each_others_solids() {
    let base = source();
    let mut parent = base.instance(Mode::Smooth);
    paint_band(&mut parent);
    for y in [-2., 2.] {
        parent
            .edit(
                V::new(0., y, 0.),
                Brush::Box(V::new(14., 0.5, 6.)),
                Operation::Cut,
            )
            .unwrap();
    }
    parent
        .edit(V::zero(), Brush::Box(V::new(0.5, 9., 7.)), Operation::Cut)
        .unwrap();
    let before = parent.clone();
    let pieces = parent
        .detach(
            &[],
            SupportConfig {
                faces: 0,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(pieces.len(), 6);
    assert_eq!(parent.solid_count(), 0);
    let mut owners = vec![0u8; base.sample_count()];
    let mut overlapping_solids = 0;
    for piece in pieces {
        let offset = voxel_core::math::conv::round_to_int(piece.origin() - base.origin());
        for p in Box3i::new(I::zero(), piece.size()).iter_cells_zxy() {
            let at = p + offset;
            let source = before.signed_sample(at).unwrap();
            let d = piece.signed_sample(p).unwrap();
            if source >= 0 {
                assert_eq!(d, source);
            } else if d < 0 {
                assert_eq!(d, source);
                owners[at.zxy_index(base.size()) as usize] += 1;
            } else {
                assert_eq!(d, i16::MAX);
                overlapping_solids += 1;
            }
        }
        let bytes = piece.delta();
        assert_eq!(parent.fork_delta(&bytes).unwrap().delta(), bytes);
    }
    assert!(overlapping_solids > 0);
    for (i, p) in Box3i::new(I::zero(), base.size())
        .iter_cells_zxy()
        .enumerate()
    {
        let d = before.signed_sample(p).unwrap();
        assert_eq!(owners[i], u8::from(d < 0));
        assert_eq!(
            parent.signed_sample(p).unwrap(),
            if d < 0 { i16::MAX } else { d }
        );
    }
}

#[test]
fn oversized_crops_leave_all_parent_pages_and_pending_tiles_intact() {
    // Each thin, disconnected path touches opposite corners of its own
    // cube. Their combined crop sizes exceed the limit despite few solids.
    let faces = cube(V::splat(75.5));
    let identity = fingerprint(&faces);
    let mesh = Arc::new(SourceMesh::new(faces).unwrap());
    let base = Arc::new(Blueprint::prepare(mesh, 1., 0, false, identity).unwrap());
    let mut object = base.instance(Mode::Smooth);
    object
        .edit(V::zero(), Brush::Box(V::splat(160.)), Operation::Cut)
        .unwrap();
    assert_eq!(object.solid_count(), 0);
    for r in [75., 73., 71., 69., 67., 65., 63.] {
        let corners = [
            V::splat(-r),
            V::new(r, -r, -r),
            V::new(r, r, -r),
            V::splat(r),
        ];
        for pair in corners.windows(2) {
            object
                .edit(
                    pair[0],
                    Brush::Capsule {
                        end: pair[1],
                        radius: 0.45,
                    },
                    Operation::Build(4),
                )
                .unwrap();
        }
    }
    let snapshot = object.clone();
    let config = SupportConfig {
        faces: 0,
        ..Default::default()
    };
    assert_eq!(
        object.detach(&[], config).unwrap_err(),
        "fragment grid budget exceeded"
    );
    assert_eq!(object.revision(), snapshot.revision());
    assert_eq!(object.dirty_count(), snapshot.dirty_count());
    assert_eq!(object.solid_count(), snapshot.solid_count());
    for r in [75, 73, 71, 69, 67, 65, 63] {
        let at = I::splat(78 + r);
        assert!(object.signed_sample(at).unwrap() < 0);
    }
}

#[test]
fn the_last_vertex_is_charged_before_a_tile_batch_commits() {
    let faces = cube(V::new(4.0, 3.0, 1.5));
    let identity = fingerprint(&faces);
    let mesh = Arc::new(SourceMesh::new(faces).unwrap());
    let base = Arc::new(Blueprint::prepare(mesh, 0.125, 1, false, identity).unwrap());
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut field = base.instance(mode);
        field
            .edit(V::zero(), Brush::Sphere(1.7), Operation::Cut)
            .unwrap();
        field.invalidate_all();
        let dirty = field.dirty_count();
        assert!(dirty > 24);
        let reference = field.clone().rebuild().unwrap();
        let needed = reference
            .iter()
            .flat_map(|t| t.surfaces.values())
            .map(Vec::len)
            .sum::<usize>();
        let mut budget = needed - 1;
        assert!(field.rebuild_with_budget(&mut budget).is_err());
        assert_eq!(field.dirty_count(), dirty);
        assert_eq!(budget, needed - 1);
        budget += 1;
        let rebuilt = field.rebuild_with_budget(&mut budget).unwrap();
        assert_eq!(budget, 0);
        assert_eq!(field.dirty_count(), 0);
        assert_eq!(rebuilt.len(), dirty);
        for (a, b) in reference.iter().zip(rebuilt) {
            assert_tile_eq(a, &b);
        }
    }
}
