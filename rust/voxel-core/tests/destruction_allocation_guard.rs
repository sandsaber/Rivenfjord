#[path = "common/allocations.rs"]
mod allocations;
#[path = "destruction/fixture.rs"]
mod fixture;

use std::sync::Arc;
use voxel_core::destruction::{
    archive::fingerprint,
    source::SourceMesh,
    support::SupportConfig,
    volume::{Blueprint, Brush, Mode, Operation},
};
use voxel_core::math::Vector3f as V;

#[test]
fn local_strokes_and_rollback_do_not_copy_the_whole_object() {
    // A one-million-sample grid. The brush crosses the central planes and
    // both old versions must stay readable until publication succeeds.
    let faces = fixture::cube(V::new(7.375, 7.375, 3.375));
    let identity = fingerprint(&faces);
    let source = Arc::new(SourceMesh::new(faces).unwrap());
    let base = Arc::new(Blueprint::prepare(source, 0.125, 2, false, identity).unwrap());
    assert_eq!(base.sample_count(), 1 << 20);
    let (mut object, _, instance) = allocations::measure(|| base.instance(Mode::Smooth));
    let pristine = object.clone();
    let (removed, _, cut) = allocations::measure(|| {
        object
            .edit(V::zero(), Brush::Sphere(0.375), Operation::Cut)
            .unwrap()
    });
    let hole = object.clone();
    let (added, _, build) = allocations::measure(|| {
        object
            .edit(V::zero(), Brush::Sphere(0.25), Operation::Build(4))
            .unwrap()
    });
    let saved = object.delta();
    let (restored, _, load) = allocations::measure(|| pristine.fork_delta(&saved).unwrap());
    assert!(removed > 0 && added > 0);
    assert!(hole.solid_count() < object.solid_count());
    assert!(object.solid_count() < pristine.solid_count());
    assert_eq!(restored.delta(), saved);
    assert_eq!(pristine.delta(), base.instance(Mode::Smooth).delta());
    eprintln!("requested bytes: instance {instance}, cut {cut}, build {build}, load {load}");
    for bytes in [instance, cut, build, load] {
        assert!(
            bytes < base.sample_count() / 2,
            "large allocation: {bytes} bytes"
        );
    }

    check_flood_allocations();
}

fn check_flood_allocations() {
    // At 16 samples high, a diagonal flood visits a different page in almost
    // every column. Revisiting a page must reuse its allocation.
    let faces = fixture::cube(V::new(61., 5., 61.));
    let identity = fingerprint(&faces);
    let source = Arc::new(SourceMesh::new(faces).unwrap());
    let base = Arc::new(Blueprint::prepare(source, 1., 0, false, identity).unwrap());
    let mut slab = base.instance(Mode::Smooth);
    let snapshot = slab.clone();
    let (pieces, calls, bytes) = allocations::measure(|| {
        slab.detach(
            &[],
            SupportConfig {
                faces: 0,
                ..Default::default()
            },
        )
        .unwrap()
    });
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].solid_count(), snapshot.solid_count());
    assert_eq!(slab.solid_count(), 0);
    eprintln!("detaching the slab: {calls} allocations, {bytes} requested bytes");
    assert!(calls < 2048, "repeated page allocations: {calls}");
}
