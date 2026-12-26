use std::sync::Arc;
use voxel_core::destruction::rigid::{Body, Key, State};
use voxel_core::edition::EditMode;
use voxel_core::engine::MeshingDependency;
use voxel_core::generators::simple::Flat;
use voxel_core::math::{Box3i, Vector3i};
use voxel_core::meshers::TransvoxelMesher;
use voxel_core::storage::{ChannelId, VoxelData};
use voxel_core::streams::MemoryStream;
use voxel_core::terrain::{MeshDemand, ViewerUpdate, VoxelTerrainCore};
use voxel_jolt::terrain::{TerrainSync, TerrainSyncChunk, TerrainSyncState};
use voxel_jolt::Server;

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
        server.step().unwrap();
    }
}

fn body_state(server: &Server, key: Key) -> State {
    server
        .states()
        .unwrap()
        .into_iter()
        .find(|state| state.key == key)
        .unwrap()
}

#[test]
fn paged_terrain_collisions_survive_edits_and_reentry() {
    let mut terrain = flat_terrain(Box3i::new(
        Vector3i::new(0, -32, -32),
        Vector3i::new(48, 64, 48),
    ));
    let mut server = Server::new(64, 1).unwrap();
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
    let floor = body_state(&server, key).position[1];
    assert!((floor - 4.0).abs() < 0.2, "initial floor: {floor}");
    assert!(body_state(&server, key).sleeping);

    // Persist the bridge's logical IDs with the matching native checkpoint.
    let saved = sync.snapshot();
    let mut invalid = saved.clone();
    invalid.chunks[0].revision += 1;
    assert!(TerrainSync::from_state(&server, invalid).is_err());
    let mut invalid = saved.clone();
    invalid.last_id = 0;
    assert!(TerrainSync::from_state(&server, invalid).is_err());
    assert!(saved.chunks.len() >= 2);
    let mut invalid = saved.clone();
    invalid.chunks[1].position = invalid.chunks[0].position;
    assert!(TerrainSync::from_state(&server, invalid).is_err());
    let mut invalid = saved.clone();
    invalid.chunks[1].id = invalid.chunks[0].id;
    assert!(TerrainSync::from_state(&server, invalid).is_err());
    let mut invalid = saved.clone();
    invalid.chunks.pop();
    assert!(TerrainSync::from_state(&server, invalid).is_err());
    let directory = tempfile::tempdir().unwrap();
    let checkpoint = directory.path().join("terrain.checkpoint");
    let tick = server.tick();
    server
        .save(&checkpoint, &serde_json::to_value(&saved).unwrap())
        .unwrap();
    drop(server);
    let (mut server, sidecar) = Server::load(&checkpoint, 1).unwrap();
    assert_eq!(server.tick(), tick);
    assert_eq!(server.terrain_count(), initial_count);
    let restored: TerrainSyncState = serde_json::from_value(sidecar).unwrap();
    sync = TerrainSync::from_state(&server, restored).unwrap();
    sync.sync(&mut server, &terrain).unwrap();
    assert_eq!(sync.snapshot(), saved);
    assert!(body_state(&server, key).sleeping);

    // The visual viewer still retains the same blocks when collision demand drops.
    let mut visual_only = viewer;
    visual_only.demand.collisions = false;
    settle_terrain(&mut terrain, &mut sync, &mut server, &[visual_only]);
    assert!(!terrain.mesh_blocks().is_empty());
    assert_eq!(server.terrain_count(), 0);
    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    assert_eq!(server.terrain_count(), initial_count);
    step_for(&mut server, 240);
    assert!(body_state(&server, key).sleeping);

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
    assert!((body_state(&server, key).position[1] - floor).abs() < 0.2);

    // Publishing the edited terrain wakes the sleeping cube. It falls into the pit.
    settle_terrain(&mut terrain, &mut sync, &mut server, &[viewer]);
    step_for(&mut server, 300);
    let pit_floor = body_state(&server, key).position[1];
    assert!((-7.0..-1.0).contains(&pit_floor), "pit floor: {pit_floor}");

    // A replacement terrain owner starts a new revision namespace. Resetting
    // invalidates all saved collision mappings, then publishes from scratch.
    let before_reset = sync.snapshot();
    sync.reset(&mut server);
    assert_eq!(server.terrain_count(), 0);
    assert!(sync.snapshot().chunks.is_empty());
    assert_eq!(sync.snapshot().last_id, before_reset.last_id);
    sync.sync(&mut server, &terrain).unwrap();
    assert!(sync
        .snapshot()
        .chunks
        .iter()
        .all(|chunk| chunk.id > before_reset.last_id));
    step_for(&mut server, 240);
    assert!((body_state(&server, key).position[1] - pit_floor).abs() < 0.2);

    // Leaving the viewer removes every old collision, even the edited blocks.
    settle_terrain(&mut terrain, &mut sync, &mut server, &[]);
    assert!(terrain.mesh_blocks().is_empty());
    assert_eq!(server.terrain_count(), 0);
    step_for(&mut server, 180);
    assert!(body_state(&server, key).position[1] < pit_floor - 20.0);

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
    let restored_floor = body_state(&server, new_key).position[1];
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
    let mut server = Server::new(64, 1).unwrap();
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

#[test]
fn mesh_cooked_to_empty_retires_the_previous_revision() {
    use voxel_core::terrain::collision_sync::TerrainCollisionSink;
    let mut s = Server::new(1, 1).unwrap();
    let faces = vec![[-10., 0., -10.], [10., 0., -10.], [0., 0., 10.]];
    TerrainCollisionSink::replace_terrain(&mut s, 1, 1, [0.; 3], faces).unwrap();
    assert_eq!(s.collider_count(), 1);
    TerrainCollisionSink::replace_terrain(&mut s, 1, 2, [0.; 3], vec![[0.; 3]; 3]).unwrap();
    assert_eq!(s.collider_count(), 0);
    assert_eq!(s.dropped_triangles(), 1);
    assert_eq!(TerrainCollisionSink::terrain_revision(&s, 1), None);
    assert_eq!(TerrainCollisionSink::terrain_record_count(&s), 1);
    let mut saved = TerrainSyncState {
        last_id: 1,
        chunks: vec![TerrainSyncChunk {
            position: [0; 3],
            id: 1,
            revision: 2,
        }],
    };
    assert_eq!(
        TerrainSync::from_state(&s, saved.clone())
            .unwrap()
            .snapshot(),
        saved
    );
    saved.chunks[0].revision = 1;
    assert!(TerrainSync::from_state(&s, saved).is_err());
    assert!(s.replace_terrain(1, 1, [0.; 3], vec![]).is_err());
}
