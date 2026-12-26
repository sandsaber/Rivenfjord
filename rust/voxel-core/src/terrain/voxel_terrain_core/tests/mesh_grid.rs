use super::threaded_update::{hold_pool, wait_name, PLAN_FLIGHT_WAITS};
use super::*;

fn make_terrain(lods: u8, stream: Arc<MemoryStream>) -> VoxelTerrainCore {
    let generator = Arc::new(Flat {
        height: 7.0,
        ..Flat::default()
    });
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::new(Vector3i::splat(-256), Vector3i::splat(512)));
    data.set_generator(Some(generator.clone()));
    let dependency = MeshingDependency::new(Arc::new(TransvoxelMesher::new()), Some(generator));
    if lods == 1 {
        return VoxelTerrainCore::new_fixed_lod(data, Some(stream), dependency, 32).unwrap();
    }
    VoxelTerrainCore::new_variable_lod(
        data,
        stream,
        dependency,
        LodClipboxSettings {
            data_block_size: 16,
            mesh_block_size: 32,
            lod_count: lods,
            lod0_distance_voxels: 32,
            secondary_distance_voxels: 32,
            unload_hysteresis_blocks: 1,
        },
    )
    .unwrap()
}

fn viewer() -> ViewerUpdate {
    ViewerUpdate {
        id: 1,
        world_position_voxels: Vector3i::zero(),
        horizontal_view_distance_voxels: 32,
        vertical_view_distance_voxels: 32,
        demand: MeshDemand {
            visuals: true,
            collisions: true,
        },
    }
}

fn settle(core: &mut VoxelTerrainCore, viewers: &[ViewerUpdate]) {
    for _ in 0..12 {
        core.try_process(viewers).unwrap();
        core.wait_for_pending_tasks();
    }
    assert_eq!(core.pending_task_count(), 0);
}

#[test]
fn larger_mesh_uses_storage_coordinates_for_loads_edits_and_saves() {
    for lods in [1, 3] {
        let stream = Arc::new(MemoryStream::new());
        let mut core = make_terrain(lods, stream.clone());
        core.set_threaded_update_enabled(true).unwrap();
        let viewer = viewer();
        settle(&mut core, &[viewer]);
        let mesh = Vector3i::new(-1, 0, 0);
        let location = MeshBlockLocation::new(mesh, 0);
        assert_eq!(core.mesh_block_size(), 32);
        assert_eq!(
            core.meshing_data_box(location).unwrap(),
            Box3i::new(Vector3i::new(-3, -1, -1), Vector3i::splat(4))
        );
        if lods == 1 {
            assert_eq!(core.mesh_blocks().len(), 8);
            assert_eq!(core.data().block_positions(0).len(), 216);
        }
        let upload = core.mesh_blocks()[&mesh].accepted_upload().unwrap();
        assert_eq!(upload.visual_state(), PayloadState::NonEmpty);
        assert_eq!(upload.collision_state(), PayloadState::NonEmpty);
        let initial = upload.key().revision;
        let pos = Vector3i::new(-24, 7, 24);
        core.take_edited_surface_blocks();
        core.try_edit_voxel(42, pos, ChannelId::Type.index())
            .unwrap()
            .unwrap();
        let storage = Vector3i::new(-2, 0, 1);
        assert_eq!(core.take_edited_surface_blocks(), HashSet::from([storage]));
        settle(&mut core, &[viewer]);
        assert!(core.mesh_blocks()[&mesh].applied_revision.unwrap() > initial);
        assert!(core.data().block_is_edited(storage, 0));
        settle(&mut core, &[]);
        core.shutdown_and_flush().unwrap();
        let mut saved = VoxelBuffer::with_size(Vector3i::splat(16));
        assert_eq!(stream.load_block(storage, 0, &mut saved), LoadResult::Found);
        assert_eq!(saved.get_voxel(8, 7, 8, ChannelId::Type.index()), 42);
    }
}

#[test]
fn larger_mesh_rebuilds_both_sides_of_a_seam_and_preserves_a_data_only_view() {
    let mut core = make_terrain(1, Arc::new(MemoryStream::new()));
    let mut viewer = viewer();
    settle(&mut core, &[viewer]);
    let sides = [Vector3i::new(-1, 0, 0), Vector3i::zero()];
    let before = sides.map(|p| core.mesh_blocks()[&p].applied_revision.unwrap());
    core.try_edit_voxel(1, Vector3i::new(0, 7, 8), ChannelId::Sdf.index())
        .unwrap()
        .unwrap();
    settle(&mut core, &[viewer]);
    for (side, old) in sides.into_iter().zip(before) {
        assert!(core.mesh_blocks()[&side].applied_revision.unwrap() > old);
    }
    viewer.demand = MeshDemand::default();
    settle(&mut core, &[viewer]);
    assert!(core.mesh_blocks().is_empty());
    assert_eq!(core.data().block_positions(0).len(), 64);
}

#[test]
fn fixed_mesh_growth_preserves_ground_and_colliders_through_boundaries() {
    let mut core = make_terrain(1, Arc::new(MemoryStream::new()));
    let mut moving = viewer();
    for x in [0, 15, 16, 31, 32, -1, -17, -33] {
        moving.world_position_voxels.x = x;
        settle(&mut core, &[moving]);
        let storage = fixed_viewer_block_box(moving.world_position_voxels, 32, 32, 16);
        for data in storage.iter_cells_zxy().filter(|pos| pos.y == 0) {
            let mesh = data >> 1;
            let upload = core.mesh_blocks()[&mesh].accepted_upload().unwrap();
            assert_eq!(upload.visual_state(), PayloadState::NonEmpty);
            assert_eq!(upload.collision_state(), PayloadState::NonEmpty);
        }
    }
}

#[test]
fn rounding_zero_reach_does_not_create_mesh_demand() {
    let mut core = make_terrain(1, Arc::new(MemoryStream::new()));
    let mut empty = viewer();
    empty.world_position_voxels = Vector3i::splat(-1);
    empty.horizontal_view_distance_voxels = 0;
    empty.vertical_view_distance_voxels = 0;
    settle(&mut core, &[empty]);
    assert!(core.mesh_blocks().is_empty());
    assert_eq!(core.data().block_positions(0).len(), 8);
}

#[test]
fn live_grid_change_keeps_dirty_data_and_rejects_late_meshes() {
    for lods in [1, 3] {
        let mut core = make_terrain(lods, Arc::new(MemoryStream::new()));
        core.set_threaded_update_enabled(true).unwrap();
        let viewer = viewer();
        settle(&mut core, &[viewer]);
        let pos = Vector3i::new(-24, 7, 24);
        let storage = Vector3i::new(-2, 0, 1);
        for size in [16, 32, 16] {
            core.try_edit_voxel(size as u64, pos, ChannelId::Type.index())
                .unwrap()
                .unwrap();
            core.try_process(&[viewer]).unwrap();
            let count = core.data_block_count();
            let revision = core.next_mesh_revision;
            let held = core.stats.resident_mesh_bytes;
            assert!(held > 0, "lods {lods}: the meshes of the grid are held");
            core.try_set_mesh_block_size(size).unwrap();
            assert!(core.mesh_maps.iter().all(HashMap::is_empty));
            // No block holds a mesh on either grid, so none is counted: the
            // old grid leaves without a publication of its entries.
            assert_eq!(
                core.stats.resident_mesh_bytes, 0,
                "lods {lods}, grid {size}"
            );
            assert_eq!(core.data_block_count(), count);
            assert!(core
                .data()
                .block_snapshot(storage, 0)
                .unwrap()
                .is_modified());
            settle(&mut core, &[viewer]);
            let mesh = pos.floordiv_scalar(size);
            let block = &core.mesh_blocks()[&mesh];
            assert!(block
                .applied_revision
                .is_some_and(|value| value >= revision));
            assert_eq!(
                core.data()
                    .block_snapshot(storage, 0)
                    .unwrap()
                    .voxels()
                    .get_voxel(8, 7, 8, ChannelId::Type.index()),
                size as u64
            );
            assert_eq!(core.mesh_block_size(), size);
        }
    }
}

#[test]
fn resize_while_worker_owns_demand_cannot_publish_the_old_grid() {
    for wait_usec in PLAN_FLIGHT_WAITS {
        let mut core = make_terrain(3, Arc::new(MemoryStream::new()));
        core.set_threaded_update_enabled(true).unwrap();
        if let Some(wait_usec) = wait_usec {
            core.set_idle_pool_plan_wait_usec(wait_usec);
        }
        // The pool is busy as the viewer arrives: the plan is asked for and
        // left in flight, as it is without a wait, so the worker owns the
        // demand.
        let pool = hold_pool(&mut core);
        core.try_process(&[viewer()]).unwrap();
        assert!(core.pending_task_count() > 0, "{}", wait_name(wait_usec));
        pool.release(&mut core);
        core.try_set_mesh_block_size(16).unwrap();
        settle(&mut core, &[viewer()]);
        assert_eq!(
            core.variable_lod_settings().unwrap().mesh_block_size,
            16,
            "{}",
            wait_name(wait_usec)
        );
        assert!(
            core.mesh_blocks().contains_key(&Vector3i::new(-2, 0, 1)),
            "{}: the old grid was not published",
            wait_name(wait_usec)
        );
        assert!(core.try_set_mesh_block_size(48).is_err());
        assert_eq!(core.mesh_block_size(), 16);
    }
}

#[test]
fn legacy_forest_splits_switches_and_releases_without_orphaning_data() {
    for threaded in [false, true] {
        let mut core = make_terrain(3, Arc::new(MemoryStream::new()));
        core.set_threaded_update_enabled(threaded).unwrap();
        core.try_set_octree_view_distance(Some(48)).unwrap();
        let mut view = viewer();
        settle(&mut core, &[view]);
        let roots = core.debug_octrees();
        assert_eq!(roots.len(), 8);
        for (_, root) in roots {
            assert_eq!(root.state, 2);
            let children = root.children.unwrap();
            assert!(children.iter().all(|node| node.state == 2));
        }
        let pos = Vector3i::new(8, 7, 8);
        core.try_edit_voxel(42, pos, ChannelId::Type.index())
            .unwrap()
            .unwrap();
        core.try_set_mesh_block_size(16).unwrap();
        settle(&mut core, &[view]);
        assert_eq!(
            core.data()
                .block_snapshot(Vector3i::zero(), 0)
                .unwrap()
                .voxels()
                .get_voxel(8, 7, 8, ChannelId::Type.index()),
            42
        );
        core.try_set_octree_view_distance(None).unwrap();
        settle(&mut core, &[view]);
        assert!(core.debug_octrees().is_empty());
        assert!(core.mesh_blocks()[&Vector3i::zero()].visual_active);
        core.try_set_octree_view_distance(Some(48)).unwrap();
        view.world_position_voxels.x = -192;
        settle(&mut core, &[view]);
        assert!(!core.mesh_blocks().contains_key(&Vector3i::zero()));
        assert!(core.mesh_blocks()[&Vector3i::new(-12, 0, 0)].visual_active);
        settle(&mut core, &[]);
        assert!(core.mesh_maps.iter().all(HashMap::is_empty));
        assert_eq!(core.data_block_count(), 0);
    }
}

#[test]
fn over_budget_live_octree_resize_keeps_the_old_grid_and_edit() {
    let generator = Arc::new(Flat {
        height: 7.0,
        ..Flat::default()
    });
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::new(Vector3i::splat(-2048), Vector3i::splat(4096)));
    data.set_generator(Some(generator.clone()));
    let settings = LodClipboxSettings {
        data_block_size: 16,
        mesh_block_size: 16,
        lod_count: 5,
        lod0_distance_voxels: 16,
        secondary_distance_voxels: 16,
        unload_hysteresis_blocks: 1,
    };
    let mut core = VoxelTerrainCore::new_variable_lod(
        data,
        Arc::new(MemoryStream::new()),
        MeshingDependency::new(Arc::new(TransvoxelMesher::new()), Some(generator)),
        settings,
    )
    .unwrap();
    core.try_set_octree_view_distance(Some(192)).unwrap();
    settle(&mut core, &[viewer()]);
    let position = Vector3i::new(4, 7, 5);
    core.try_edit_voxel(42, position, ChannelId::Type.index())
        .unwrap()
        .unwrap();
    let old_count = core.mesh_node_count();
    assert!(old_count > 0);
    core.try_reconfigure_variable_clipboxes(LodClipboxSettings {
        lod0_distance_voxels: 120,
        ..settings
    })
    .unwrap();
    assert_eq!(
        core.try_set_mesh_block_size(32),
        Err(VoxelTerrainRuntimeError::Coordinator(
            CoordinatorError::OctreeDemandTooLarge
        ))
    );
    assert_eq!(core.mesh_block_size(), 16);
    assert_eq!(core.mesh_node_count(), old_count);
    assert!(core.mesh_blocks()[&Vector3i::zero()].visual_active);
    assert!(core
        .data()
        .block_snapshot(Vector3i::zero(), 0)
        .unwrap()
        .is_modified());
}

/// A terrain of two levels whose finest level covers the whole radius, so
/// that a radius of 576 voxels in blocks of 32 exceeds the node budget.
fn octree_core() -> VoxelTerrainCore {
    let generator = Arc::new(Flat {
        height: 7.0,
        ..Flat::default()
    });
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::new(Vector3i::splat(-2048), Vector3i::splat(4096)));
    data.set_generator(Some(generator.clone()));
    let settings = LodClipboxSettings {
        data_block_size: 16,
        mesh_block_size: 32,
        lod_count: 2,
        lod0_distance_voxels: 0,
        secondary_distance_voxels: 16,
        unload_hysteresis_blocks: 1,
    };
    VoxelTerrainCore::new_variable_lod(
        data,
        Arc::new(MemoryStream::new()),
        MeshingDependency::new(Arc::new(TransvoxelMesher::new()), Some(generator)),
        settings,
    )
    .unwrap()
}

fn octree_distance(core: &VoxelTerrainCore) -> Option<i32> {
    core.variable_lod
        .as_ref()
        .unwrap()
        .coordinator
        .octree_view_distance()
}

#[test]
fn an_oversized_octree_distance_is_refused_before_any_viewer_arrives() {
    let mut core = octree_core();
    core.max_view_distance_voxels = i32::MAX;
    // No viewer is paired yet.
    assert_eq!(
        core.try_set_octree_view_distance(Some(576)),
        Err(CoordinatorError::OctreeDemandTooLarge)
    );
    assert!(!core.uses_octrees());
    core.try_set_octree_view_distance(Some(48)).unwrap();
    assert!(core.uses_octrees());
}

#[test]
fn a_lower_maximum_view_distance_takes_the_octree_distance_down_with_it() {
    let mut core = octree_core();
    core.max_view_distance_voxels = i32::MAX;
    core.try_set_octree_view_distance(Some(48)).unwrap();
    assert_eq!(octree_distance(&core), Some(48));
    // A negative maximum counts as none, and a wider one raises nothing.
    core.set_max_view_distance_voxels(32);
    assert_eq!(
        (core.max_view_distance_voxels, octree_distance(&core)),
        (32, Some(32))
    );
    core.set_max_view_distance_voxels(-1);
    assert_eq!(
        (core.max_view_distance_voxels, octree_distance(&core)),
        (0, Some(0))
    );
    core.set_max_view_distance_voxels(1_000);
    assert_eq!(octree_distance(&core), Some(0));
    // The wider maximum lets the distance be set again.
    core.try_set_octree_view_distance(Some(48)).unwrap();
    assert_eq!(octree_distance(&core), Some(48));
}

#[test]
fn single_level_and_deep_lod_terrains_page_and_release_their_real_frontier() {
    for lod_count in [7, 23, 1] {
        let generator = Arc::new(Flat {
            height: 7.0,
            ..Flat::default()
        });
        let mut data = VoxelData::new();
        data.set_bounds(Box3i::new(
            Vector3i::splat(-(1 << 29)),
            Vector3i::splat(1 << 30),
        ));
        data.set_generator(Some(generator.clone()));
        let settings = LodClipboxSettings {
            data_block_size: 16,
            mesh_block_size: 16,
            lod_count,
            lod0_distance_voxels: 16,
            secondary_distance_voxels: 16,
            unload_hysteresis_blocks: 1,
        };
        let mut core = VoxelTerrainCore::new_variable_lod(
            data,
            Arc::new(MemoryStream::new()),
            MeshingDependency::new(Arc::new(TransvoxelMesher::new()), Some(generator)),
            settings,
        )
        .unwrap();
        core.set_threaded_update_enabled(true).unwrap();
        settle(&mut core, &[viewer()]);
        assert!(
            core.mesh_blocks()[&Vector3i::zero()].visual_active,
            "finest mesh for {lod_count}"
        );
        core.try_set_octree_view_distance(Some(32)).unwrap();
        settle(&mut core, &[viewer()]);
        assert!(!core.debug_octrees().is_empty(), "forest for {lod_count}");
        assert!(core.mesh_blocks()[&Vector3i::zero()].visual_active);
        core.try_edit_voxel(42, Vector3i::new(4, 7, 5), ChannelId::Type.index())
            .unwrap()
            .unwrap();
        core.flush_pending_saves().unwrap();
        settle(&mut core, &[]);
        assert_eq!(core.data_block_count(), 0);
        assert!(core.mesh_maps.iter().all(HashMap::is_empty));
        core.shutdown_and_flush().unwrap();
    }
}
