use super::*;

pub(super) fn generated_core() -> VoxelTerrainCore {
    let core = dormant_variable_core();
    core.data
        .set_generator(Some(Arc::new(Flat {
            channel: ChannelId::Sdf,
            ..Flat::default()
        })))
        .unwrap();
    core
}

pub(super) fn viewer() -> ViewerUpdate {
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

pub(super) fn tick(core: &mut VoxelTerrainCore) {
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

#[test]
fn an_upload_an_edit_superseded_takes_no_slot_of_the_upload_budget() {
    let mut core = generated_core();
    core.set_threaded_update_enabled(true).unwrap();
    for _ in 0..8 {
        tick(&mut core);
    }
    // Two blocks apart: an edit of the first leaves the mesh of the second
    // valid.
    let first = Vector3i::new(-1, 0, 0);
    let second = Vector3i::new(1, 0, 0);
    let applied = |core: &VoxelTerrainCore, pos: Vector3i| core.mesh_maps[0][&pos].applied_revision;
    let requested =
        |core: &VoxelTerrainCore, pos: Vector3i| core.mesh_maps[0][&pos].requested_revision;
    assert_eq!(applied(&core, first), requested(&core, first));
    assert_eq!(applied(&core, second), requested(&core, second));
    // Both blocks remesh, and both results wait for the owner.
    for pos in [first, second] {
        core.try_edit_voxel(42, pos * 16 + Vector3i::splat(8), ChannelId::Type.index())
            .unwrap()
            .unwrap();
    }
    core.try_process(&[viewer()]).unwrap();
    core.wait_for_pending_tasks();
    core.task_runner
        .try_drain_completed_into(&mut core.raw_completion_inbox)
        .unwrap();
    core.try_normalize_raw_completions().unwrap();
    // The meshes of level 0. Higher levels cover the first block as well.
    let block_of = |completion: &DurableCompletion| match completion {
        DurableCompletion::MeshFinished { output, .. } => {
            let location = output.upload().key().location;
            (location.lod_index == 0).then_some(location.position_in_blocks)
        }
        _ => None,
    };
    // The result of the first block comes ahead of the second one, and an
    // edit supersedes it before the owner applies anything.
    // The result of the first block comes first, the one of the second block
    // right after it, and an edit supersedes the first before the owner
    // applies anything.
    let mut inbox = std::mem::take(&mut core.durable_completion_inbox);
    let index = |inbox: &VecDeque<DurableCompletion>, pos: Vector3i| {
        inbox
            .iter()
            .position(|completion| block_of(completion) == Some(pos))
            .unwrap()
    };
    let (a, b) = (index(&inbox, first), index(&inbox, second));
    let first_done = inbox.remove(a).unwrap();
    let first_done_upload = match &first_done {
        DurableCompletion::MeshFinished { output, .. } => output.upload().key().revision,
        _ => unreachable!(),
    };
    let b = if b > a { b - 1 } else { b };
    let second_done = inbox.remove(b).unwrap();
    core.durable_completion_inbox = [first_done, second_done].into_iter().chain(inbox).collect();
    core.try_edit_voxel(43, first * 16 + Vector3i::splat(8), ChannelId::Type.index())
        .unwrap()
        .unwrap();
    assert!(requested(&core, first).unwrap() > first_done_upload);
    let awaited = requested(&core, second);
    core.set_mesh_upload_budget(1);
    // The superseded result uploads nothing, so the other takes the slot.
    core.try_process(&[viewer()]).unwrap();
    assert_eq!(applied(&core, second), awaited);
    assert_ne!(applied(&core, first), requested(&core, first));
    core.set_mesh_upload_budget(0);
    for _ in 0..8 {
        tick(&mut core);
    }
    assert_eq!(applied(&core, first), requested(&core, first));
    assert_eq!(applied(&core, second), requested(&core, second));
    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

/// A core whose generator has a surface where the viewer is: waves from four
/// voxels below it to four above, where the default is far below.
fn waved_core() -> VoxelTerrainCore {
    let core = dormant_variable_core();
    core.data
        .set_generator(Some(Arc::new(crate::generators::simple::Waves {
            heightmap: crate::generators::base::HeightmapParams {
                height_start: -4.0,
                height_range: 8.0,
                ..Default::default()
            },
            ..Default::default()
        })))
        .unwrap();
    core
}

/// Whether every mesh block the core holds has its mesh.
fn every_block_has_its_mesh(core: &VoxelTerrainCore) -> bool {
    core.mesh_maps
        .iter()
        .flatten()
        .all(|(_, entry)| entry.accepted_upload.is_some())
}

#[test]
fn resident_and_retained_mesh_bytes_follow_the_blocks_and_their_pool() {
    let mut core = waved_core();
    assert_eq!(core.stats.resident_mesh_bytes, 0);
    assert_eq!(core.retained_mesh_bytes(), 0);
    // The meshes of real blocks come through the pool: each is counted as it
    // is taken, and what is counted is what the blocks hold.
    let mut settled = false;
    for _ in 0..16 {
        tick(&mut core);
        assert_eq!(core.stats.resident_mesh_bytes, accepted_mesh_bytes(&core));
        if core.stats.resident_mesh_bytes > 0
            && core.pending_task_count() == 0
            && every_block_has_its_mesh(&core)
        {
            settled = true;
            break;
        }
    }
    assert!(settled, "the viewer's blocks got their meshes");
    // At rest every buffer is the mesh of a block the viewer holds.
    assert_eq!(core.retained_mesh_bytes(), 0);
    // The viewer leaves: no block holds a mesh, and the pool keeps theirs.
    for _ in 0..8 {
        core.try_process(&[]).unwrap();
        core.wait_for_pending_tasks();
        if core.stats.resident_mesh_bytes == 0 {
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    assert!(core.mesh_maps.iter().all(|map| map.is_empty()));
    assert_eq!(core.stats.resident_mesh_bytes, 0);
    let retained = core.retained_mesh_bytes();
    assert!(retained > 0);
    assert!(
        retained <= u64::try_from(8 << 20).unwrap(),
        "the pool keeps at most 8 MiB"
    );
    // What the statistics give is what the pool holds: its buffers, taken out
    // one by one and added up, come to the same. An empty pool hands out a
    // fresh buffer, which reserves nothing.
    let pool = core.mesh_arrays_pool.clone();
    let mut taken = 0usize;
    let mut buffers = 0usize;
    loop {
        let arrays = pool.acquire();
        let bytes = arrays.capacity_bytes();
        if bytes == 0 {
            break;
        }
        taken += bytes;
        buffers += 1;
    }
    assert!(buffers > 1);
    assert_eq!(retained, u64::try_from(taken).unwrap());
    assert_eq!(core.retained_mesh_bytes(), 0);
    core.shutdown_and_flush().unwrap();
}
