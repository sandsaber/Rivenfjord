use super::*;

fn viewer() -> ViewerUpdate {
    ViewerUpdate {
        id: 1,
        world_position_voxels: Vector3i::zero(),
        horizontal_view_distance_voxels: 48,
        vertical_view_distance_voxels: 48,
        demand: MeshDemand {
            visuals: true,
            collisions: false,
        },
    }
}

fn variable_core() -> VoxelTerrainCore {
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::new(Vector3i::splat(-256), Vector3i::splat(512)));
    data.set_generator(Some(Arc::new(Flat {
        channel: ChannelId::Sdf,
        ..Flat::default()
    })));
    VoxelTerrainCore::new_variable_lod(
        data,
        Arc::new(crate::streams::MemoryStream::new()),
        MeshingDependency::new(Arc::new(TransvoxelMesher::new()), None),
        LodClipboxSettings {
            data_block_size: 16,
            mesh_block_size: 16,
            lod_count: 3,
            lod0_distance_voxels: 16,
            secondary_distance_voxels: 16,
            unload_hysteresis_blocks: 2,
        },
    )
    .expect("variable LOD terrain constructs")
}

/// The five phases of `from` added to those of `into`.
fn add_phases(into: &mut TickTimings, from: &TickTimings) {
    into.detect_required_blocks += from.detect_required_blocks;
    into.request_blocks_to_load += from.request_blocks_to_load;
    into.process_load_responses += from.process_load_responses;
    into.request_blocks_to_update += from.request_blocks_to_update;
    into.process_update_responses += from.process_update_responses;
}

/// Pages the terrain to calm around one viewer, timing every update. Every
/// update keeps its phases within itself and itself within its call. Gives
/// the time of each phase over them all, and of their calls.
fn page_with_timings(core: &mut VoxelTerrainCore) -> (TickTimings, Duration) {
    core.set_timings_enabled(true);
    let mut all = TickTimings::default();
    let mut all_calls = Duration::ZERO;
    for _ in 0..64 {
        let call_started = Instant::now();
        let TickReport { events, timings } = core
            .try_process_timed(&[viewer()])
            .expect("a timed update succeeds");
        let call = call_started.elapsed();
        assert!(
            timings.sum() <= timings.total && timings.total <= call,
            "the phases take {:?}, the update {:?} and its call {:?}",
            timings.sum(),
            timings.total,
            call
        );
        add_phases(&mut all, &timings);
        all.total += timings.total;
        all_calls += call;
        core.wait_for_pending_tasks();
        if events.is_empty() && core.pending_task_count() == 0 {
            break;
        }
    }
    assert_eq!(core.pending_task_count(), 0, "the terrain calms down");
    (all, all_calls)
}

#[test]
fn try_process_reports_phase_times() {
    // Off, which a terrain is by default, an update reads no clock, whatever
    // it does: every time is zero.
    for mut core in [build_core(), variable_core()] {
        let TickReport { timings, .. } = core
            .try_process_timed(&[viewer()])
            .expect("an untimed update succeeds");
        assert_eq!(timings, TickTimings::default());
    }

    // On, a terrain paging a viewer in spends time in each of the four
    // phases of that work: what the viewer requires, the blocks to load,
    // what came back loaded, and the blocks to mesh then. The fifth is the
    // meshes of edits, and no edit was made.
    for (name, mut core) in [
        ("fixed LOD", build_core()),
        ("variable LOD", variable_core()),
    ] {
        let (all, calls) = page_with_timings(&mut core);
        for (phase, spent) in [
            ("detect_required_blocks", all.detect_required_blocks),
            ("request_blocks_to_load", all.request_blocks_to_load),
            ("process_load_responses", all.process_load_responses),
            ("request_blocks_to_update", all.request_blocks_to_update),
        ] {
            assert!(spent > Duration::ZERO, "{name}: {phase} is never timed");
        }
        assert!(all.sum() <= all.total && all.total <= calls);
    }
}

/// Where the first update of a viewer makes its tasks is timed as the request
/// of them: on a terrain of several levels each task apart, where the planner
/// makes it, and on one of a single level the two runs of tasks as a whole.
#[test]
fn try_process_times_the_making_of_tasks_as_their_request() {
    let mut variable = variable_core();
    variable.set_timings_enabled(true);
    variable
        .try_process_timed(&[viewer()])
        .expect("a timed update succeeds");
    let made: u32 = variable
        .pending_task_count()
        .try_into()
        .expect("the tasks of one update fit a u32");
    let timed = |phase: Phase| variable.timed_phases[phase as usize];
    assert!(made > 0, "the first update of a viewer makes tasks");
    assert!(
        timed(Phase::RequestBlocksToLoad) + timed(Phase::RequestBlocksToUpdate) >= made,
        "{made} tasks made, {} timed in the phases of their request",
        timed(Phase::RequestBlocksToLoad) + timed(Phase::RequestBlocksToUpdate)
    );

    let mut fixed = build_core();
    fixed.set_timings_enabled(true);
    fixed
        .try_process_timed(&[viewer()])
        .expect("a timed update succeeds");
    assert!(
        fixed.pending_task_count() > 0,
        "the first update of a viewer makes tasks"
    );
    let timed = |phase: Phase| fixed.timed_phases[phase as usize];
    assert!(
        timed(Phase::RequestBlocksToLoad) >= 1 && timed(Phase::RequestBlocksToUpdate) >= 1,
        "the runs of tasks to load ({}) and to mesh ({}) are timed",
        timed(Phase::RequestBlocksToLoad),
        timed(Phase::RequestBlocksToUpdate)
    );
}
