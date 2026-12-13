use super::*;

fn generated_core() -> VoxelTerrainCore {
    let core = dormant_variable_core();
    core.data
        .set_generator(Some(Arc::new(Flat {
            channel: ChannelId::Sdf,
            ..Flat::default()
        })))
        .unwrap();
    core
}

fn viewer() -> ViewerUpdate {
    ViewerUpdate {
        id: 1,
        world_position_voxels: Vector3i::zero(),
        horizontal_view_distance_voxels: 64,
        vertical_view_distance_voxels: 64,
        demand: MeshDemand {
            visuals: true,
            collisions: false,
        },
    }
}

fn tick(core: &mut VoxelTerrainCore) {
    core.try_process(&[viewer()]).unwrap();
    core.wait_for_pending_tasks();
}

#[test]
fn plans_on_worker_and_joins_without_publishing_abandoned_work() {
    let mut core = generated_core();
    let views = vec![dormant_clipbox_viewer(1, Vector3i::zero())];
    core.set_threaded_update_enabled(true).unwrap();
    assert!(core.next_variable_plan(views.clone()).unwrap().is_none());
    assert_eq!(core.pending_task_count(), 1);
    core.wait_for_pending_tasks();
    let plan = core.next_variable_plan(views).unwrap().unwrap();
    assert_ne!(plan.prepared_on, thread::current().id());
    assert!(core.paired_viewers.is_empty());
    tick(&mut core);
    core.try_process(&[]).unwrap();
    assert_eq!(core.pending_task_count(), 0);
    assert!(core.paired_viewers.is_empty());
    core.try_process(&[viewer()]).unwrap();
    core.set_threaded_update_enabled(false).unwrap();
    assert!(!core.threaded_update_enabled());
    assert_eq!(core.pending_task_count(), 0);
    core.set_threaded_update_enabled(true).unwrap();
    core.try_process(&[viewer()]).unwrap();
    core.shutdown_and_flush().unwrap();
    assert!(!core.threaded_update_enabled());
}

#[test]
fn reconfiguration_invalidates_a_ready_job_and_idle_ticks_do_not_queue_work() {
    let mut core = generated_core();
    core.set_threaded_update_enabled(true).unwrap();
    tick(&mut core);
    let mut settings = core.variable_lod_settings().unwrap();
    settings.secondary_distance_voxels = 48;
    core.try_reconfigure_variable_clipboxes(settings).unwrap();
    for _ in 0..12 {
        tick(&mut core);
    }
    let runtime = core.variable_lod.as_ref().unwrap();
    assert!(runtime
        .coordinator
        .matches_viewers(&[dormant_clipbox_viewer(1, Vector3i::zero())]));
    assert!(runtime.pending_mesh_acceptances.is_empty());
    assert_eq!(core.pending_task_count(), 0);
    assert!(core.mesh_maps[0][&Vector3i::zero()]
        .accepted_upload
        .is_some());
}

#[test]
fn acceptance_prepared_before_an_edit_cannot_cancel_its_remesh() {
    let mut core = generated_core();
    core.set_threaded_update_enabled(true).unwrap();
    // Initial demand, physical loads, meshes, then a pending acceptance plan.
    for _ in 0..4 {
        tick(&mut core);
    }
    let pos = Vector3i::zero();
    let before = core.mesh_maps[0][&pos].applied_revision.unwrap();
    assert!(core
        .variable_lod
        .as_ref()
        .unwrap()
        .pending_mesh_acceptances
        .iter()
        .any(|loc| loc.lod_index == 0 && loc.position_in_blocks == pos));
    core.try_edit_voxel(42, Vector3i::splat(8), ChannelId::Type.index())
        .unwrap()
        .unwrap();
    let requested = core.mesh_maps[0][&pos].requested_revision.unwrap();
    assert!(requested > before);
    for _ in 0..8 {
        tick(&mut core);
    }
    assert_eq!(core.mesh_maps[0][&pos].applied_revision, Some(requested));
}

#[test]
fn stationary_viewer_retries_transient_load_failures_after_loading_resumes() {
    for threaded in [false, true] {
        let mut core = generated_core();
        core.stream = Arc::new(FailOnceLoadStream::new());
        core.set_threaded_update_enabled(threaded).unwrap();
        core.automatic_loading_enabled = false;
        tick(&mut core);
        tick(&mut core);
        assert!(core.loading_blocks.iter().all(|map| map.is_empty()));
        core.automatic_loading_enabled = true;
        for _ in 0..12 {
            tick(&mut core);
        }
        assert!(core.loading_blocks.iter().all(|map| map.is_empty()));
        assert!(core.mesh_maps[0][&Vector3i::zero()]
            .accepted_upload
            .is_some());
    }
}

#[test]
fn limited_ticks_keep_fifo_ownership_and_finish_the_same_frontier() {
    let mut core = generated_core();
    core.set_mesh_upload_budget(2);
    let mut total = 0;
    for _ in 0..200 {
        let events = core.try_process(&[viewer()]).unwrap();
        let uploads = events
            .iter()
            .filter(|e| {
                matches!(
                    e,
                    VoxelTerrainEvent::MeshBlockEntered(_) | VoxelTerrainEvent::MeshBlockUpdated(_)
                )
            })
            .count();
        assert!(uploads <= 2);
        total += uploads;
        core.wait_for_pending_tasks();
        // Idle workers can still have unpublished results. Demand is
        // settled only after the owner received the last mesh as well.
        if core.pending_task_count() == 0
            && core
                .mesh_maps
                .iter()
                .flatten()
                .all(|(_, entry)| entry.accepted_upload.is_some())
            && events.is_empty()
        {
            break;
        }
    }
    assert!(total > 2);
    assert!(core
        .mesh_maps
        .iter()
        .flatten()
        .all(|(_, entry)| entry.accepted_upload.is_some()));
    assert_eq!(core.pending_task_count(), 0);
    assert!(core.mesh_maps[0][&Vector3i::zero()].visual_active);
    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}
