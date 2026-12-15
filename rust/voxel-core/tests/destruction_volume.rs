#[path = "destruction/fixture.rs"]
mod fixture;

use fixture::{cube, face, X, Y, Z};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use voxel_core::destruction::{
    archive::{delta_mode, fingerprint},
    mesh::{Slot, Tile},
    service::{Templates, Workers},
    source::{SourceMesh, SourceTriangle},
    support::SupportConfig,
    volume::{Blueprint, Brush, Mode, Operation, Volume},
};
use voxel_core::math::{vector3::math as v, Vector3f as V, Vector3i};

fn base() -> Arc<Blueprint> {
    let triangles = cube(V::new(2., 1.5, 0.5));
    let identity = fingerprint(&triangles);
    let mesh = Arc::new(SourceMesh::new(triangles).unwrap());
    Arc::new(Blueprint::prepare(mesh, 0.125, 3, false, identity).unwrap())
}

/// Turn every vertex by `yaw` about Y and then by `roll` about X.
fn turned(mut faces: Vec<SourceTriangle>, yaw: f32, roll: f32) -> Vec<SourceTriangle> {
    let (cy, sy) = (yaw.cos(), yaw.sin());
    let (cx, sx) = (roll.cos(), roll.sin());
    for face in &mut faces {
        for p in &mut face.vertices {
            let q = V::new(p.x * cy + p.z * sy, p.y, -p.x * sy + p.z * cy);
            *p = V::new(q.x, q.y * cx - q.z * sx, q.y * sx + q.z * cx);
        }
    }
    faces
}

/// A ramp a quarter unit long along X, half a unit high along Y and half a
/// unit deep along Z, its low edge on the Z axis: above a point of the bottom
/// face the ramp is twice as high as that point is far from the low edge.
fn ramp() -> Vec<SourceTriangle> {
    let (p0, p1, p2) = (V::zero(), X * 0.25, X * 0.25 + Y * 0.5);
    let (q0, q1, q2) = (p0 + Z * 0.5, p1 + Z * 0.5, p2 + Z * 0.5);
    [
        [p0, q0, q1],
        [p0, q1, p1],
        [p1, q1, q2],
        [p1, q2, p2],
        [p0, p2, q2],
        [p0, q2, q0],
        [p0, p1, p2],
        [q0, q2, q1],
    ]
    .into_iter()
    .map(|vertices| face(vertices, [[0.; 2]; 3], 2))
    .collect()
}

fn tiles(v: &mut Volume) -> BTreeMap<[i32; 3], Tile> {
    v.rebuild()
        .unwrap()
        .into_iter()
        .map(|t| ([t.coordinate.x, t.coordinate.y, t.coordinate.z], t))
        .collect()
}

#[test]
fn shared_template_and_worker_shutdown_are_isolated() {
    let cache = Arc::new(Templates::default());
    let pool = Workers::new(3).unwrap();
    let mut tickets = Vec::new();
    for _ in 0..6 {
        let cache = cache.clone();
        tickets.push(
            pool.submit(move || cache.prepare(cube(V::splat(1.)), 0.1, 1, false).unwrap())
                .unwrap(),
        );
    }
    drop(pool);
    let results: Vec<_> = tickets.into_iter().map(|t| t.recv().unwrap()).collect();
    assert_eq!(results.iter().filter(|(_, hit)| !*hit).count(), 1);
    let (a, _) = &results[0];
    assert!(results.iter().all(|(b, _)| Arc::ptr_eq(a, b)));
    let mut edited = a.instance(Mode::Smooth);
    let intact = edited.clone();
    edited
        .edit(V::zero(), Brush::Sphere(0.7), Operation::Cut)
        .unwrap();
    assert!(edited.solid_count() < intact.solid_count());
    assert_eq!(intact.delta(), a.instance(Mode::Smooth).delta());
}

#[test]
fn local_remesh_equals_full_mesh_and_preserves_surfaces() {
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut v = base().instance(mode);
        v.invalidate_all();
        let mut active = tiles(&mut v);
        let original_slots: BTreeSet<_> = active
            .values()
            .flat_map(|t| t.surfaces.keys().copied())
            .collect();
        for id in 0..6 {
            assert!(original_slots.contains(&Slot::Original(id)));
        }
        let total = active.len();
        let center = V::new(-1., 0.4, 0.);
        let shape = Brush::Capsule {
            end: V::new(-1., 0.4, -1.),
            radius: 0.41,
        };
        v.edit(center, shape, Operation::Cut).unwrap();
        assert!(v.dirty_count() > 0 && v.dirty_count() < total);
        active.extend(tiles(&mut v));
        assert!(active
            .values()
            .any(|t| t.surfaces.contains_key(&Slot::Interior)));
        v.invalidate_all();
        let rebuilt = tiles(&mut v);
        for (k, tile) in &active {
            let other = &rebuilt[k];
            assert_eq!(tile.surfaces.len(), other.surfaces.len());
            for (mat, vertices) in &tile.surfaces {
                let b = &other.surfaces[mat];
                assert_eq!(vertices.len(), b.len());
                for (a, b) in vertices.iter().zip(b) {
                    assert_eq!(a.position, b.position);
                    assert_eq!(a.normal, b.normal);
                    assert_eq!(a.uv, b.uv);
                    assert_eq!(a.color, b.color);
                    assert!((v::length(a.normal) - 1.).abs() < 1e-4);
                    assert!(a.tangent.iter().all(|f| f.is_finite()));
                }
            }
        }
        let count = v.solid_count();
        v.edit(center, Brush::Box(V::splat(0.35)), Operation::Build(4))
            .unwrap();
        assert!(v.solid_count() > count);
        assert!(v
            .rebuild()
            .unwrap()
            .iter()
            .any(|t| t.surfaces.contains_key(&Slot::Built(4))));
        v.edit(V::zero(), Brush::Sphere(10.), Operation::Restore)
            .unwrap();
        assert_eq!(v.delta(), base().instance(mode).delta());
    }
}

#[test]
fn fragments_survive_roundtrip_and_can_split_again() {
    let base = base();
    let mut v = base.instance(Mode::Smooth);
    let p = base.prepared_data();
    let reloaded = Arc::new(
        Blueprint::load_prepared(
            Arc::new(SourceMesh::new(cube(V::new(2., 1.5, 0.5))).unwrap()),
            base.identity(),
            &p,
        )
        .unwrap(),
    );
    let fresh = reloaded.instance(Mode::Smooth);
    v.edit(V::zero(), Brush::Box(V::new(3., 0.20, 1.)), Operation::Cut)
        .unwrap();
    let before = v.solid_count();
    let mut children = v.detach(&[], SupportConfig::default()).unwrap();
    assert_eq!(children.len(), 1);
    let mut child = children.pop().unwrap();
    assert_eq!(v.solid_count() + child.solid_count(), before);
    for part in [&v, &child] {
        let delta = part.delta();
        assert_eq!(delta_mode(&delta, part.is_fragment()), Ok(part.mode()));
        assert!(delta_mode(&delta, !part.is_fragment()).is_err());
        let copy = fresh.fork_delta(&delta).unwrap();
        assert_eq!(part.is_fragment(), copy.is_fragment());
        assert_eq!(part.solid_count(), copy.solid_count());
        assert_eq!(copy.delta(), delta);
    }
    child
        .edit(
            V::new(0., 1., 0.),
            Brush::Box(V::new(0.25, 2., 1.)),
            Operation::Cut,
        )
        .unwrap();
    assert_eq!(
        child.detach(&[], SupportConfig::default()).unwrap().len(),
        1
    );
}

#[test]
fn rejection_is_atomic_and_stamps_are_local() {
    let a = base();
    let mut v = a.instance(Mode::Smooth);
    let before = v.delta();
    assert!(v
        .edit(V::zero(), Brush::Sphere(f32::NAN), Operation::Cut)
        .is_err());
    assert!(v
        .edit(V::zero(), Brush::Sphere(0.25), Operation::Build(8))
        .is_err());
    assert_eq!(before, v.delta());
    let shape = SourceMesh::new(cube(V::new(0.5, 0.25, 1.))).unwrap();
    assert!(
        v.edit(V::zero(), Brush::Stamp(&shape), Operation::Cut)
            .unwrap()
            > 0
    );
    // A sheet has no inside to stamp. Thickened for the pitch of the field,
    // it is a walled shape behind its drawn sides.
    let sheet = Arc::new(SourceMesh::new(cube(V::splat(1.))[..11].to_vec()).unwrap());
    let before = v.delta();
    assert_eq!(
        v.edit(V::zero(), Brush::Stamp(&sheet), Operation::Cut),
        Err("brush needs a solid: thicken the sheet for a pitch first")
    );
    assert_eq!(before, v.delta());
    let walls = sheet.solid_for(v.blueprint().pitch()).unwrap();
    let after = v.solid_count();
    assert!(
        v.edit(V::zero(), Brush::Stamp(&walls), Operation::Cut)
            .unwrap()
            > 0
    );
    assert!(v.solid_count() < after);
    // A blade thinner than the pitch builds what a bake of it would hold,
    // wherever it lies between the rows of the grid.
    let hole = SourceMesh::new(cube(V::new(0.5, 0.25, 1.))).unwrap();
    let blade = cube(V::new(0.5, 0.005, 0.5));
    let offsets: Vec<V> = (0..6)
        .map(|i| V::new(0., 0.0371 + 0.0397 * i as f32, 0.0131 * i as f32))
        .collect();
    for (faces, centres) in [
        (blade.clone(), offsets.clone()),
        (turned(blade.clone(), 0.6, 0.05), offsets),
    ] {
        let blade = Arc::new(SourceMesh::new(faces).unwrap());
        for centre in centres {
            let mut field = a.instance(Mode::Smooth);
            field
                .edit(V::zero(), Brush::Stamp(&hole), Operation::Cut)
                .unwrap();
            let before = field.solid_count();
            assert!(
                field
                    .edit(centre, Brush::Stamp(&blade), Operation::Build(2))
                    .unwrap()
                    > 0
            );
            let built = field.solid_count() - before;
            // The cells the blade passes through inside the hole: at least
            // eight samples by eight of the one that lies along the axes.
            assert!(built >= 40, "{centre:?}: {built} samples built");
        }
    }
    // A face of the blade exactly on a row of samples: that row is material.
    // A thickness and a position that single precision holds exactly.
    let blade = Arc::new(SourceMesh::new(cube(V::new(0.5, 1. / 256., 0.5))).unwrap());
    let mut field = a.instance(Mode::Smooth);
    field
        .edit(V::zero(), Brush::Stamp(&hole), Operation::Cut)
        .unwrap();
    let sample = V::new(0.0625, 0.0625, 0.);
    let centre = sample + Y * (1. / 256.);
    assert!(
        field
            .edit(centre, Brush::Stamp(&blade), Operation::Build(2))
            .unwrap()
            > 0
    );
    let at = (sample - field.origin()) / a.pitch();
    let at = Vector3i::new(
        at.x.round() as i32,
        at.y.round() as i32,
        at.z.round() as i32,
    );
    assert_eq!(field.signed_sample(at), Some(-1), "{at:?}");
    let delta = v.delta();
    assert_eq!(delta_mode(&delta, false), Ok(Mode::Smooth));
    for i in [0, 1, 6, 12, 16, delta.len() - 1] {
        let mut broken = delta.clone();
        broken[i] ^= 0x40;
        assert!(delta_mode(&broken, false).is_err());
        assert!(delta_mode(&delta[..i], false).is_err());
        assert!(v.fork_delta(&broken).is_err());
        assert!(v.fork_delta(&delta[..i]).is_err());
    }
    assert!(v.fork_delta(&delta).is_ok());
    assert_eq!(delta, v.delta());
    let wrong = Templates::default()
        .prepare(cube(V::splat(0.5)), 0.125, 3, false)
        .unwrap()
        .0;
    assert!(wrong.instance(Mode::Cubes).fork_delta(&delta).is_err());
}

#[test]
fn a_stamp_weighs_how_thin_a_face_is_at_the_sample_it_answers() {
    let a = base();
    let hole = SourceMesh::new(cube(V::new(0.5, 0.25, 1.))).unwrap();
    let ramp = Arc::new(SourceMesh::new(ramp()).unwrap());
    // The centre of the stroke lies off the rows of samples, as one does.
    let centre = V::new(0.05, -0.01, -0.25);
    let mut field = a.instance(Mode::Smooth);
    field
        .edit(V::zero(), Brush::Stamp(&hole), Operation::Cut)
        .unwrap();
    assert!(
        field
            .edit(centre, Brush::Stamp(&ramp), Operation::Build(2))
            .unwrap()
            > 0
    );
    // The row of samples under the bottom face of the ramp is material where
    // the cell's point of that face has less than a pitch above it, and is
    // not further along the ramp.
    for (x, thin) in [(0.0625, true), (0.1875, false)] {
        let target = V::new(x, -0.0625, 0.0625);
        let at = (target - field.origin()) / a.pitch();
        let at = Vector3i::new(
            at.x.round() as i32,
            at.y.round() as i32,
            at.z.round() as i32,
        );
        let sample = field.signed_sample(at);
        assert_eq!(sample.is_some_and(|d| d < 0), thin, "{at:?}: {sample:?}");
        assert!(
            v::length(
                field.origin() + V::new(at.x as f32, at.y as f32, at.z as f32) * a.pitch() - target,
            ) < 1e-5,
            "the sample is not where the ramp was aimed"
        );
    }
}

#[test]
fn exactly_zero_samples_open_a_real_gap_in_both_meshers() {
    for mode in [Mode::Smooth, Mode::Cubes] {
        let mut v = base().instance(mode);
        v.edit(
            V::zero(),
            Brush::Box(V::new(4.0, 0.0625, 2.0)),
            Operation::Cut,
        )
        .unwrap();
        v.invalidate_all();
        let mut top = false;
        let mut bottom = false;
        for tile in v.rebuild().unwrap() {
            for vertices in tile.surfaces.values() {
                for tri in vertices.chunks_exact(3) {
                    assert!(
                        !tri.iter().any(|a| a.position.y < 0.)
                            || !tri.iter().any(|a| a.position.y > 0.),
                        "face bridges the cut"
                    );
                    if tri.iter().all(|a| a.position.y.abs() < 0.2) {
                        top |= tri[0].normal.y < -0.5;
                        bottom |= tri[0].normal.y > 0.5;
                    }
                }
            }
        }
        assert!(top && bottom);
        assert_eq!(v.detach(&[], SupportConfig::default()).unwrap().len(), 1);
    }
}

#[test]
fn whole_free_object_retains_surface_normals_and_appearance() {
    let mut v = base().instance(Mode::Smooth);
    v.edit(V::new(0.5, 0., 0.4), Brush::Sphere(0.56), Operation::Cut)
        .unwrap();
    let samples = |v: &mut Volume| {
        v.invalidate_all();
        let mut output = BTreeMap::new();
        for tile in v.rebuild().unwrap() {
            for vertices in tile.surfaces.values() {
                for vertex in vertices {
                    let p = vertex.position;
                    let key = [p.x, p.y, p.z].map(|c| (c * 10_000.0).round() as i32);
                    output.insert(key, vertex.normal);
                }
            }
        }
        output
    };
    let before = samples(&mut v);
    let mut whole = v
        .detach(
            &[],
            SupportConfig {
                faces: 0,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(whole.len(), 1);
    assert_eq!(v.solid_count(), 0);
    let after = samples(&mut whole[0]);
    assert_eq!(before.len(), after.len());
    for (p, n) in before {
        assert!(v::distance(n, after[&p]) < 0.0001);
    }
}

#[test]
fn queue_budget_and_bad_template_are_rejected() {
    let workers = Workers::new(1).unwrap();
    assert!(workers.submit_sized(usize::MAX, || {}).is_err());
    let original = base();
    let mut data = original.prepared_data();
    data[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(Blueprint::load_prepared(
        Arc::new(SourceMesh::new(cube(V::new(2., 1.5, 0.5))).unwrap()),
        original.identity(),
        &data
    )
    .is_err());
}

#[test]
fn material_contact_checks_a_local_patch_on_the_bearing_surface() {
    let mut v = base().instance(Mode::Smooth);
    let lo = V::new(-1.5, 1.3, -0.25);
    let hi = V::new(-1., 1.7, 0.25);
    assert!(!v.contact_lost(lo, hi));
    v.edit(V::new(-1.25, 1.5, 0.), Brush::Sphere(0.65), Operation::Cut)
        .unwrap();
    assert!(v.contact_lost(lo, hi));
    assert!(!v.contact_lost(-hi, -lo));
    assert!(!v.contact_lost(V::splat(2.), V::splat(30.)));
    v.edit(
        V::new(-1.25, 1.5, 0.),
        Brush::Sphere(0.8),
        Operation::Restore,
    )
    .unwrap();
    assert!(!v.contact_lost(lo, hi));
}

#[test]
fn checked_device_distances_keep_cpu_occupancy_and_reject_a_bad_field() {
    use voxel_core::destruction::volume::BakePlan;
    // The supplied distances come from the CPU path of the same mesh. So
    // this pins the merge of what a device gives with the CPU winding, and
    // not the arithmetic of either path: a wrong winding would pass here.
    // The compute probe cross-checks the two against each other.
    let triangles = cube(V::splat(1.));
    let identity = fingerprint(&triangles);
    let mesh = Arc::new(SourceMesh::new(triangles).unwrap());
    let plan = || BakePlan::prepare(mesh.clone(), 0.125, 0, false, identity).unwrap();
    let p = plan();
    assert!(p.fits_device());
    let cpu = p.finish(None).unwrap();
    let data: Vec<_> = mesh
        .sample_grid(cpu.origin(), cpu.pitch(), cpu.size())
        .unwrap()
        .into_iter()
        .map(|n| f32::from(n) / 256.0)
        .collect();
    let gpu = plan().finish(Some(&data)).unwrap();
    assert_eq!(gpu.prepared_data(), cpu.prepared_data());
    assert!(plan().finish(Some(&data[1..])).is_err());
    let mut invalid = data.clone();
    invalid[1] = f32::NAN;
    assert!(plan().finish(Some(&invalid)).is_err());
    invalid[1] = -data[1];
    assert!(plan().finish(Some(&invalid)).is_err());
    invalid[1] = data[1];
    invalid[257] += 1.0;
    assert!(plan().finish(Some(&invalid)).is_err());
}

#[test]
fn adaptive_resolution_keeps_a_large_beam_bounded_and_round_trips() {
    use voxel_core::destruction::volume::{MAX_AXIS, MAX_SAMPLES};
    let triangles = cube(V::new(64., 1., 1.));
    let identity = fingerprint(&triangles);
    let source = Arc::new(SourceMesh::new(triangles).unwrap());
    assert!(Blueprint::prepare(source.clone(), 0.125, 2, false, identity).is_err());
    let grid = Blueprint::prepare(source.clone(), 0.125, 2, true, identity).unwrap();
    assert!(grid.pitch() > 0.125);
    assert!(grid.size().x <= MAX_AXIS && grid.sample_count() <= MAX_SAMPLES);
    let read = Blueprint::load_prepared(source, identity, &grid.prepared_data()).unwrap();
    assert_eq!(read.pitch(), grid.pitch());
    assert_eq!(read.size(), grid.size());
}

#[test]
#[ignore = "local versus whole-object sampling on a 128 metre beam"]
fn measure_local_sampling_with_a_transvoxel_halo() {
    use std::time::Instant;
    use voxel_core::math::Vector3i;
    let triangles = cube(V::new(64., 1., 1.));
    let mesh = SourceMesh::new(triangles).unwrap();
    let pitch = 0.125;
    // A tile has 16 cells plus the Transvoxel lower and upper padding.
    let origin = V::new(-64.375, -1.375, -1.375);
    let offset = V::new(512. * pitch, 0., 0.);
    let mut full_times = Vec::new();
    let mut local_times = Vec::new();
    for _ in 0..5 {
        let start = Instant::now();
        let full = mesh
            .sample_grid(origin, pitch, Vector3i::new(1030, 22, 22))
            .unwrap();
        full_times.push(start.elapsed().as_micros());
        let start = Instant::now();
        let local = mesh
            .sample_grid(origin + offset, pitch, Vector3i::new(19, 22, 22))
            .unwrap();
        local_times.push(start.elapsed().as_micros());
        for z in 0..22 {
            let i = z * 1030 * 22 + 512 * 22;
            let j = z * 19 * 22;
            assert_eq!(local[j..j + 19 * 22], full[i..i + 19 * 22]);
        }
    }
    full_times.sort_unstable();
    local_times.sort_unstable();
    eprintln!(
        "beam, median us: full {}, local {}",
        full_times[2], local_times[2]
    );
}
