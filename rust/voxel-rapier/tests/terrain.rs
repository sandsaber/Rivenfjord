use std::sync::Arc;
use voxel_core::edition::EditMode;
use voxel_core::engine::MeshingDependency;
use voxel_core::generators::simple::Flat;
use voxel_core::math::{Box3i, Vector3i};
use voxel_core::meshers::TransvoxelMesher;
use voxel_core::storage::{ChannelId, VoxelData};
use voxel_core::streams::MemoryStream;
use voxel_core::terrain::{MeshDemand, ViewerUpdate, VoxelTerrainCore};
use voxel_rapier::terrain::TerrainSync;
use voxel_rapier::{Body, Key, Server};

fn flat_terrain(bounds: Box3i) -> VoxelTerrainCore {
    let generator = Arc::new(Flat {
        height: 3.5,
        ..Flat::default()
    });
    let mut data = VoxelData::new();
    data.set_bounds(bounds);
    data.set_generator(Some(generator.clone()));
    let dependency = MeshingDependency::new(Arc::new(TransvoxelMesher::new()), Some(generator));
    VoxelTerrainCore::new(data, Arc::new(MemoryStream::new()), dependency)
}

fn settle_terrain(
    terrain: &mut VoxelTerrainCore,
    sync: &mut TerrainSync,
    server: &mut Server,
    viewers: &[ViewerUpdate],
) {
    for _ in 0..200 {
        let events = terrain.try_process(viewers).unwrap();
        sync.sync(server, terrain).unwrap();
        if events.is_empty()
            && terrain.pending_task_count() == 0
            && terrain
                .mesh_blocks()
                .values()
                .all(|block| block.applied_revision == block.requested_revision && block.is_loaded)
        {
            return;
        }
        terrain.wait_for_pending_tasks();
    }
    panic!("terrain did not settle");
}

fn step_for(server: &mut Server, ticks: usize) {
    for _ in 0..ticks {
        server.step();
    }
}

#[test]
fn paged_terrain_collisions_survive_edits_and_reentry() {
    let mut terrain = flat_terrain(Box3i::new(
        Vector3i::new(0, -32, -32),
        Vector3i::new(48, 64, 48),
    ));
    let mut server = Server::new(64);
    let mut sync = TerrainSync::default();
    let viewer = ViewerUpdate {
        id: 1,
        // Off-origin block on both horizontal axes exercises the local-to-world offset.
        world_position_voxels: Vector3i::new(24, 3, -8),
        horizontal_view_distance_voxels: 16,
        vertical_view_distance_voxels: 16,
        demand: MeshDemand {
            visuals: true,
            collisions: true,
        },
    };

    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    let initial_count = server.terrain_count();
    assert!(initial_count > 0);
    // Unchanged snapshots must be skipped despite their revision already being registered.
    sync.sync(&mut server, &terrain).unwrap();
    assert_eq!(server.terrain_count(), initial_count);

    let key = Key {
        id: 1,
        generation: 1,
    };
    let cube = Body::cuboid(key, server.tick(), [24.0, 9.0, -8.0], [0.5; 3], 1.0);
    server.replace(&[], vec![cube]).unwrap();
    step_for(&mut server, 300);
    let floor = server.state(key).unwrap().position[1];
    assert!((floor - 4.0).abs() < 0.2, "initial floor: {floor}");

    // The visual viewer still retains the same blocks when collision demand drops.
    let mut visual_only = viewer;
    visual_only.demand.collisions = false;
    settle_terrain(&mut terrain, &mut sync, &mut server, &[visual_only]);
    assert!(!terrain.mesh_blocks().is_empty());
    assert_eq!(server.terrain_count(), 0);
    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    assert_eq!(server.terrain_count(), initial_count);
    step_for(&mut server, 240);
    assert!(server.state(key).unwrap().sleeping);

    let edited = terrain
        .try_edit_box(
            Vector3i::new(20, -4, -12),
            Vector3i::new(28, 8, -4),
            ChannelId::Sdf.index(),
            EditMode::Remove,
            0,
        )
        .unwrap();
    assert!(edited > 0);
    assert!(terrain
        .mesh_blocks()
        .values()
        .any(|block| block.applied_revision != block.requested_revision));
    sync.sync(&mut server, &terrain).unwrap();
    assert_eq!(server.terrain_count(), initial_count);
    step_for(&mut server, 30);
    assert!((server.state(key).unwrap().position[1] - floor).abs() < 0.2);

    // Publishing the edited terrain wakes the sleeping cube. It falls into the pit.
    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    step_for(&mut server, 300);
    let pit_floor = server.state(key).unwrap().position[1];
    assert!((-7.0..-1.0).contains(&pit_floor), "pit floor: {pit_floor}");

    // Leaving the viewer removes every old collision, even the edited blocks.
    settle_terrain(&mut terrain, &mut sync, &mut server, &[]);
    assert!(terrain.mesh_blocks().is_empty());
    assert_eq!(server.terrain_count(), 0);
    step_for(&mut server, 180);
    assert!(server.state(key).unwrap().position[1] < pit_floor - 20.0);

    // The same viewer re-enters. The saved edit must be meshed and published again.
    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    assert!(server.terrain_count() > 0);
    let new_key = Key {
        id: 2,
        generation: 1,
    };
    let cube = Body::cuboid(new_key, server.tick(), [24.0, 9.0, -8.0], [0.5; 3], 1.0);
    server.replace(&[key], vec![cube]).unwrap();
    step_for(&mut server, 300);
    let restored_floor = server.state(new_key).unwrap().position[1];
    assert!(
        (restored_floor - pit_floor).abs() < 0.2,
        "pit floor after re-entry: {restored_floor}, expected {pit_floor}"
    );

    settle_terrain(&mut terrain, &mut sync, &mut server, &[]);
    assert_eq!(server.terrain_count(), 0);
    terrain.shutdown_and_flush().unwrap();
}

#[test]
fn discarded_accepted_geometry_removes_old_collision() {
    let mut terrain = flat_terrain(Box3i::new(Vector3i::zero(), Vector3i::splat(16)));
    let viewer = ViewerUpdate {
        id: 1,
        world_position_voxels: Vector3i::splat(8),
        horizontal_view_distance_voxels: 16,
        vertical_view_distance_voxels: 16,
        demand: MeshDemand {
            visuals: true,
            collisions: true,
        },
    };
    let mut server = Server::new(64);
    let mut sync = TerrainSync::default();
    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    assert_eq!(server.terrain_count(), 1);
    terrain.set_retain_mesh_geometry(false);
    let edited = terrain
        .try_edit_box(
            Vector3i::new(4, 1, 4),
            Vector3i::new(8, 8, 8),
            ChannelId::Sdf.index(),
            EditMode::Remove,
            0,
        )
        .unwrap();
    assert!(edited > 0);

    let mut rejected = false;
    for _ in 0..200 {
        terrain.try_process(&[viewer]).unwrap();
        if let Err(error) = sync.sync(&mut server, &terrain) {
            assert!(error.contains("accepted collision geometry was discarded"));
            rejected = true;
            break;
        }
        terrain.wait_for_pending_tasks();
    }
    assert!(rejected);
    assert_eq!(
        server.terrain_count(),
        0,
        "discarded geometry must not leave the old collider"
    );

    terrain.set_retain_mesh_geometry(true);
    // A subsequent edit publishes a new retained revision, recovering the bridge.
    let edited = terrain
        .try_edit_box(
            Vector3i::new(10, 1, 10),
            Vector3i::new(12, 8, 12),
            ChannelId::Sdf.index(),
            EditMode::Remove,
            0,
        )
        .unwrap();
    assert!(edited > 0);
    // The failed revision is still current until the new edit is accepted.
    for _ in 0..200 {
        terrain.try_process(&[viewer]).unwrap();
        if sync.sync(&mut server, &terrain).is_ok() {
            break;
        }
        terrain.wait_for_pending_tasks();
    }
    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    assert_eq!(server.terrain_count(), 1);

    // An empty accepted revision also removes the old collider while the
    // viewer continues to retain the block.
    let edited = terrain
        .try_edit_box(
            Vector3i::zero(),
            Vector3i::splat(15),
            ChannelId::Sdf.index(),
            EditMode::Remove,
            0,
        )
        .unwrap();
    assert!(edited > 0);
    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    assert_eq!(terrain.mesh_blocks().len(), 1);
    assert_eq!(server.terrain_count(), 0);

    settle_terrain(&mut terrain, &mut sync, &mut server, &[]);
    terrain.shutdown_and_flush().unwrap();
}
