#[path = "common/allocations.rs"]
mod allocations;

use voxel_core::math::{Box3i, Vector3i};
use voxel_core::terrain::clipbox_coordinator::{
    ClipboxCoordinator, ClipboxViewerUpdate, MeshDemand,
};
use voxel_core::terrain::lod_clipbox::LodClipboxSettings;

#[test]
fn exact_identical_coordinator_update_allocates_nothing() {
    let settings = LodClipboxSettings {
        data_block_size: 16,
        mesh_block_size: 16,
        lod_count: 3,
        lod0_distance_voxels: 48,
        secondary_distance_voxels: 48,
        unload_hysteresis_blocks: 2,
    };
    let bounds = Box3i::new(Vector3i::splat(-2048), Vector3i::splat(4096));
    let viewers = [
        ClipboxViewerUpdate {
            id: 2,
            position_voxels: Vector3i::new(-81, 25, 7),
            view_distance_voxels: Vector3i::splat(160),
            demand: MeshDemand {
                visuals: false,
                collisions: true,
            },
        },
        ClipboxViewerUpdate {
            id: 1,
            position_voxels: Vector3i::new(17, -9, 33),
            view_distance_voxels: Vector3i::splat(192),
            demand: MeshDemand {
                visuals: true,
                collisions: true,
            },
        },
    ];
    let mut coordinator = ClipboxCoordinator::new(settings, bounds).unwrap();
    coordinator.update_viewers(&viewers).unwrap();

    let (delta, calls, bytes) =
        allocations::measure(|| coordinator.update_viewers(&viewers).unwrap());

    assert!(delta.changes.is_empty());
    assert_eq!((calls, bytes), (0, 0));
}
