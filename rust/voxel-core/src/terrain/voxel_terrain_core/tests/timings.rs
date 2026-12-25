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

/// Pages the terrain to calm around `viewers`, each update timed while
/// `timed`. Every update keeps its phases within itself and itself within its
/// call. Gives the time of each phase over them all, and of their calls.
fn page(
    core: &mut VoxelTerrainCore,
    viewers: &[ViewerUpdate],
    timed: bool,
) -> (TickTimings, Duration) {
    core.set_timings_enabled(timed);
    let mut all = TickTimings::default();
    let mut all_calls = Duration::ZERO;
    for _ in 0..64 {
        let call_started = Instant::now();
        let TickReport { events, timings } = core
            .try_process_timed(viewers)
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

fn page_with_timings(core: &mut VoxelTerrainCore) -> (TickTimings, Duration) {
    page(core, &[viewer()], true)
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

/// A load task and a mesh task of a terrain each add the time of their run
/// to the terrain's sums where they run, while the timers are on, and add
/// nothing while they are off.
#[test]
fn a_task_adds_the_time_of_its_run_while_the_timers_are_on() {
    let times = Arc::new(TaskTimes::default());
    let data = Arc::new(SharedVoxelData::new(VoxelData::new()));
    let mut load = LoadBlockForTerrainTask::new(
        Vector3i::zero(),
        0,
        1,
        Arc::clone(&data),
        Arc::new(MemoryStream::new()),
    )
    .with_task_times(Arc::clone(&times));
    let mut mesh = MeshBlockTask::new(MeshBlockTaskParams {
        key: MeshBlockKey {
            location: MeshBlockLocation::new(Vector3i::zero(), 0),
            revision: 0,
        },
        data,
        meshing_dependency: MeshingDependency::new(Arc::new(AlwaysOneTriangleMesher), None),
        collision_hint: false,
        lod_hint: false,
        mesh_arrays_pool: None,
    })
    .with_task_times(Arc::clone(&times));
    // A round of the two tasks where they run, on a worker.
    let round = |load: &mut LoadBlockForTerrainTask, mesh: &mut MeshBlockTask| {
        load.run(ThreadedTaskContext::new(0, TaskPriority::max()));
        mesh.run(ThreadedTaskContext::new(0, TaskPriority::max()));
        (times.load_usec(), times.mesh_usec())
    };

    // Off, which the sums are until they are turned on, a task reads no clock.
    assert_eq!(round(&mut load, &mut mesh), (0, 0));

    times.set_enabled(true);
    let mut spent = (0, 0);
    for _ in 0..64 {
        let after = round(&mut load, &mut mesh);
        assert!(
            after.0 >= spent.0 && after.1 >= spent.1,
            "the sums fell from {spent:?} to {after:?}"
        );
        spent = after;
    }
    assert!(
        spent.0 > 0 && spent.1 > 0,
        "64 rounds of a load and a mesh task summed {spent:?}, in microseconds"
    );

    // Off again, the sums stay where the last timed round left them.
    times.set_enabled(false);
    assert_eq!(round(&mut load, &mut mesh), spent);
}

/// A terrain pages a viewer in on its workers: each of its load and mesh
/// tasks adds the time of its run to the sums while the timers are on, and
/// none does while they are off.
#[test]
fn the_tasks_of_a_terrain_add_their_time_while_the_timers_are_on() {
    fn at(position: Vector3i) -> ViewerUpdate {
        ViewerUpdate {
            world_position_voxels: position,
            ..viewer()
        }
    }
    // Three places far enough apart that a viewer at each loads and meshes
    // blocks none of the others brought in, and inside the bounds of both
    // terrains, the smaller of which is the cube of ±256 voxels.
    let east = [at(Vector3i::new(224, 0, 0))];
    let west = [at(Vector3i::new(-224, 0, 0))];
    let south = [at(Vector3i::new(0, 0, 224))];
    let sums = |core: &VoxelTerrainCore| (core.load_task_usec(), core.mesh_task_usec());

    for (name, mut core) in [
        ("fixed LOD", build_core()),
        ("variable LOD", variable_core()),
    ] {
        // Off, which a terrain is by default, no task is timed, whatever the
        // workers do.
        page(&mut core, &[viewer()], false);
        assert_eq!(sums(&core), (0, 0), "{name}: with the timers off");

        // On, each load and each mesh task adds the time of its run.
        page(&mut core, &east, true);
        let timed = sums(&core);
        assert!(
            timed.0 > 0 && timed.1 > 0,
            "{name}: a viewer paged in loads and meshes blocks on the workers, \
             which summed {timed:?}, in microseconds"
        );

        // Off again, the sums stay where the last timed task left them.
        page(&mut core, &west, false);
        assert_eq!(sums(&core), timed, "{name}: with the timers off again");

        // On again, they grow with the tasks of the place the viewer came to.
        page(&mut core, &south, true);
        let more = sums(&core);
        assert!(
            more.0 > timed.0 && more.1 > timed.1,
            "{name}: a second arrival added to {timed:?} and gave {more:?}"
        );
    }
}

/// Where the time of the threads of the pool of a terrain goes: waiting for
/// work, dispatching and inside the tasks, summed while the timers are on and
/// none of them while they are off. The most that waited in the queue of the
/// pool at once is the peak of an update, counted the same way.
#[test]
fn the_threads_of_the_pool_of_a_terrain_are_summed_while_the_timers_are_on() {
    fn at(position: Vector3i) -> ViewerUpdate {
        ViewerUpdate {
            world_position_voxels: position,
            ..viewer()
        }
    }
    // The three places of the test above.
    let east = [at(Vector3i::new(224, 0, 0))];
    let west = [at(Vector3i::new(-224, 0, 0))];
    let south = [at(Vector3i::new(0, 0, 224))];
    let sums = |core: &VoxelTerrainCore| core.runner_times();

    for (name, mut core) in [
        ("fixed LOD", build_core()),
        ("variable LOD", variable_core()),
    ] {
        // Off, which a terrain is by default, no thread reads a clock,
        // whatever the workers do, and the queue is not watched.
        page(&mut core, &[viewer()], false);
        assert_eq!(sums(&core), ThreadTimes::default(), "{name}: off");
        assert_eq!(core.queue_peak(), 0, "{name}: off");

        // On. The first update of a viewer makes the tasks of the blocks it
        // wants at once, and they waited for the workers.
        core.set_timings_enabled(true);
        core.try_process_timed(&east)
            .expect("a timed update succeeds");
        assert!(
            core.queue_peak() > 0,
            "{name}: no task was seen waiting in the queue of the pool"
        );

        // The tasks run on the workers, and inside them is more than the load
        // and the mesh tasks summed within themselves.
        page(&mut core, &east, true);
        let timed = sums(&core);
        assert!(
            timed.task_usec > 0,
            "{name}: a viewer paged in ran tasks on the workers, which summed {timed:?}, in microseconds"
        );
        let within = core.load_task_usec() + core.mesh_task_usec();
        assert!(
            timed.task_usec + 2 >= within,
            "{name}: inside the tasks {timed:?}, within the load and mesh tasks {within}"
        );

        // The workers that ran them wait again, and a wait is summed as it
        // grows: 20 ms with nothing to do count before any task ends them.
        std::thread::sleep(Duration::from_millis(20));
        let waiting = sums(&core);
        assert!(
            waiting.parked_usec - timed.parked_usec >= 15_000,
            "{name}: 20 ms without work added {} µs of waiting to {timed:?}, giving {waiting:?}",
            waiting.parked_usec.saturating_sub(timed.parked_usec)
        );

        // The workers settle into waiting after the page. A read then is calm,
        // and the sums of the waits are whole: the next place adds its tasks
        // to them and takes nothing from the waiting.
        std::thread::sleep(Duration::from_millis(20));
        page(&mut core, &west, true);
        std::thread::sleep(Duration::from_millis(20));
        let more = sums(&core);
        assert!(
            more.task_usec > timed.task_usec && more.parked_usec >= waiting.parked_usec,
            "{name}: a second arrival took {timed:?} and {waiting:?} to {more:?}"
        );

        // Off again, no task is summed, whatever the workers do: none runs
        // when the timers go off, and one that begins after is not timed. The
        // waiting and the dispatching may still grow: a span a worker had
        // open when the timers went off is summed when it ends, and which
        // worker is where is not held here. The peak watched is forgotten.
        page(&mut core, &south, false);
        let off = sums(&core);
        assert_eq!(
            off.task_usec, more.task_usec,
            "{name}: with the timers off again, {more:?} became {off:?}"
        );
        assert_eq!(core.queue_peak(), 0, "{name}: off again");
    }

    // An update that queues nothing is no peak.
    let mut calm = build_core();
    calm.set_timings_enabled(true);
    calm.try_process_timed(&[])
        .expect("a timed update succeeds");
    assert_eq!(calm.queue_peak(), 0);
}
