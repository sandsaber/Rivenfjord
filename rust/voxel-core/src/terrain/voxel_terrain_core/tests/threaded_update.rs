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

/// The wait for a plan on an idle pool at ten seconds, for the tests of it:
/// the planner answers within that on any machine, so an update that stands
/// waiting gets its plan.
pub(super) const LONG_WAIT_USEC: u64 = 10_000_000;

/// The waits a test of a plan in flight runs its scenario with: the default,
/// `None`, where an update that asked for a plan leaves it for the next one,
/// and [`LONG_WAIT_USEC`], where it leaves one in flight only while the pool
/// is busy.
pub(super) const PLAN_FLIGHT_WAITS: [Option<u64>; 2] = [None, Some(LONG_WAIT_USEC)];

/// How a test names the wait of [`PLAN_FLIGHT_WAITS`] it runs with.
pub(super) fn wait_name(wait_usec: Option<u64>) -> &'static str {
    match wait_usec {
        None => "the default",
        Some(_) => "the wait on",
    }
}

/// How long a test holds the planner back: a second, far longer than the
/// updates of the small cores here take even on a loaded machine, and far
/// less than [`LONG_WAIT_USEC`]. A test that needs the planner to answer
/// waits it out.
const SLOW_PLANNER: Duration = Duration::from_secs(1);

/// A core with its planner thread on and the wait for a plan on an idle pool
/// at `wait_usec`; `None` leaves the default.
fn waiting_core(wait_usec: Option<u64>) -> VoxelTerrainCore {
    let mut core = generated_core();
    core.set_threaded_update_enabled(true).unwrap();
    if let Some(wait_usec) = wait_usec {
        core.set_idle_pool_plan_wait_usec(wait_usec);
    }
    core
}

/// A task of the test's own. It holds a thread of the pool until its gate
/// is released, as a load or a mesh the workers have not finished does.
struct PoolHolder {
    gate: Arc<BlockingWorkerGate>,
}

impl ThreadedTask for PoolHolder {
    fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
        self.gate.enter_and_wait();
        TaskRunStatus::Complete {
            follow_up_tasks: Vec::new(),
        }
    }

    fn debug_name(&self) -> &'static str {
        "PoolHolder"
    }
}

/// A hold on the pool of a core: a task of the test's own runs in a thread
/// of the pool until the hold is released.
pub(super) struct HeldPool {
    gate: Arc<BlockingWorkerGate>,
}

impl HeldPool {
    /// Ends the hold, and takes the holder out of the pool and of what the
    /// core counts, without asking the planner for anything.
    pub(super) fn release(self, core: &mut VoxelTerrainCore) {
        self.gate.release();
        core.task_runner.wait_for_all_tasks();
        core.try_drain_completed_tasks().unwrap();
    }
}

impl Drop for HeldPool {
    // A test that fails while it holds the pool lets the holder go here,
    // before its core is dropped, which waits for the pool to empty.
    fn drop(&mut self) {
        self.gate.release();
    }
}

/// Makes the pool of the core busy, for as long as the hold is kept: an
/// update that asks the planner thread for a plan meanwhile leaves it in
/// flight, as every update does without a wait. Drop the hold after the
/// core, or release it: the core cannot be dropped on a busy pool.
pub(super) fn hold_pool(core: &mut VoxelTerrainCore) -> HeldPool {
    let gate = Arc::new(BlockingWorkerGate::default());
    core.task_runner.enqueue(ScheduledTask::new(
        Box::new(PoolHolder {
            gate: Arc::clone(&gate),
        }),
        TaskLane::Parallel,
    ));
    gate.wait_until_entered();
    HeldPool { gate }
}

/// Releases a gate of workers as it is dropped, so that a test which fails
/// before it released the gate does not hang in the drop of its core, which
/// waits for the workers the gate holds.
struct ReleasedOnDrop(Arc<BlockingWorkerGate>);

impl Drop for ReleasedOnDrop {
    fn drop(&mut self) {
        self.0.release();
    }
}

/// A core of [`waiting_core`] with the wait `wait_usec` gives it, brought to
/// where the meshes of its viewer are taken in and not accepted yet, and the
/// worker has the plan that accepts them in flight or ready, not applied by
/// the owner: with a wait, the plan was asked for while the pool was busy;
/// with none, by the update before.
fn core_with_an_acceptance_plan_in_flight(wait_usec: Option<u64>) -> VoxelTerrainCore {
    let mut core = waiting_core(wait_usec);
    // Updates until the loads are in and the meshes they are made for are
    // made, which is the update that dispatches them: with the wait on each
    // plan is committed in the update that asked for it, so it takes two;
    // without it, three. The update after takes the meshes in, and asks for
    // the plan that accepts them.
    let mut updates = 0;
    while core.stats.blocks_loaded == 0 {
        tick(&mut core);
        updates += 1;
        assert!(
            updates < 8,
            "{}: the loads never came in",
            wait_name(wait_usec)
        );
    }
    // The pool is busy as the meshes are taken in: the plan that accepts
    // them is asked for and left in flight, as it is without a wait.
    let pool = hold_pool(&mut core);
    core.try_process(&[viewer()]).unwrap();
    let taken_in = core
        .mesh_maps
        .iter()
        .flatten()
        .filter(|(_, entry)| entry.applied_revision.is_some())
        .count();
    let in_flight = core.planner.as_ref().unwrap().pending();
    pool.release(&mut core);
    assert!(
        taken_in > 0,
        "{}: the meshes are taken in",
        wait_name(wait_usec)
    );
    assert!(in_flight, "{}: the plan is in flight", wait_name(wait_usec));
    core.wait_for_pending_tasks();
    assert!(core.planner.as_ref().unwrap().pending());
    assert!(!core
        .variable_lod
        .as_ref()
        .unwrap()
        .pending_mesh_acceptances
        .is_empty());
    core
}

#[test]
fn a_fresh_viewer_is_planned_in_the_update_it_arrives() {
    let mut core = waiting_core(Some(LONG_WAIT_USEC));
    core.try_process(&[viewer()]).unwrap();
    // The commit alone publishes the viewer, and the pool holds the tasks
    // of its blocks, finished or not.
    assert_eq!(core.paired_viewers.len(), 1);
    assert!(core.task_runner.undrained_task_count() > 0);
    assert!(!core.planner.as_ref().unwrap().pending());
    assert_eq!(core.stats.plan_wait_count, 1);
    assert_eq!(core.stats.plan_wait_hits, 1);
    assert_eq!(core.stats.plan_wait_usec_max, core.stats.plan_wait_usec_sum);
    core.wait_for_pending_tasks();
    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

#[test]
fn without_a_wait_the_plan_comes_in_the_next_update() {
    // The default.
    let mut core = generated_core();
    assert_eq!(core.idle_pool_plan_wait_usec(), 0);
    core.set_threaded_update_enabled(true).unwrap();
    core.try_process(&[viewer()]).unwrap();
    // The plan is in flight, and nothing is committed or given out.
    assert!(core.paired_viewers.is_empty());
    assert_eq!(core.task_runner.undrained_task_count(), 0);
    assert!(core.planner.as_ref().unwrap().pending());
    assert_eq!(core.pending_task_count(), 1);
    core.wait_for_pending_tasks();
    core.try_process(&[viewer()]).unwrap();
    assert_eq!(core.paired_viewers.len(), 1);
    assert!(core.task_runner.undrained_task_count() > 0);
    assert_eq!(core.stats.plan_wait_count, 0);
    assert_eq!(core.stats.plan_wait_hits, 0);
    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

/// An update whose plan fails still times the phase the plan was asked in:
/// the error leaves after the phase is written, with the planner thread off,
/// and on with the wait, where the planner's error is an answer the next
/// update takes, as it is without the wait.
#[test]
fn an_update_whose_plan_fails_still_times_its_phase() {
    for threaded in [false, true] {
        let mut core = generated_core();
        core.set_threaded_update_enabled(threaded).unwrap();
        // Without the planner thread the wait is never taken.
        core.set_idle_pool_plan_wait_usec(LONG_WAIT_USEC);
        core.set_timings_enabled(true);
        // Two viewers of one id: the planner refuses them. An update checks
        // its viewers before it times a phase, so the transaction is asked
        // for as the checked viewers would reach it.
        let twice = [
            ViewerUpdate { id: 4, ..viewer() },
            ViewerUpdate { id: 4, ..viewer() },
        ];
        let mut answered = 0;
        while core.try_run_variable_transaction(&twice, true).is_ok() {
            answered += 1;
            assert!(
                answered < 4,
                "the planner's refusal never reached the update"
            );
        }
        // Every ask timed the phase, the one that failed included.
        assert_eq!(
            core.timed_phases[Phase::DetectRequiredBlocks as usize],
            answered + 1
        );
        if threaded {
            // The wait stood once, for the planner's error, and got no plan.
            assert_eq!(core.stats.plan_wait_count, 1);
            assert_eq!(core.stats.plan_wait_hits, 0);
        } else {
            assert_eq!(core.stats.plan_wait_count, 0);
        }
    }
}

#[test]
fn the_owner_does_not_wait_for_the_planner_while_the_pool_is_busy() {
    let gate = Arc::new(BlockingWorkerGate::default());
    let mut core = waiting_core(Some(LONG_WAIT_USEC));
    core.slow_down_planner_for_test(SLOW_PLANNER);
    core.stream = Arc::new(BlockingNotFoundStream {
        gate: Arc::clone(&gate),
    });
    let _released = ReleasedOnDrop(Arc::clone(&gate));
    // The arrival finds the pool empty: its plan is waited for, and the
    // loads it gives out block in the stream.
    core.try_process(&[viewer()]).unwrap();
    assert_eq!(core.stats.plan_wait_hits, 1);
    gate.wait_until_entered();
    // The viewer moves while the pool is busy. The plan is asked for and
    // left in flight, and the update returns at once, not waiting out the
    // planner.
    let moved = ViewerUpdate {
        world_position_voxels: Vector3i::new(96, 0, 0),
        ..viewer()
    };
    let started = Instant::now();
    core.try_process(&[moved]).unwrap();
    assert!(
        started.elapsed() < SLOW_PLANNER / 2,
        "the owner waited for the planner"
    );
    assert!(core.planner.as_ref().unwrap().pending());
    assert_eq!(
        core.paired_viewers[0].state.local_position_voxels,
        Vector3i::zero()
    );
    assert_eq!(core.stats.plan_wait_count, 1);
    assert_eq!(core.stats.plan_wait_hits, 1);
    gate.release();
    core.wait_for_pending_tasks();
    core.try_process(&[moved]).unwrap();
    assert_eq!(
        core.paired_viewers[0].state.local_position_voxels,
        moved.world_position_voxels
    );
    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

#[test]
fn a_plan_the_planner_does_not_finish_within_the_wait_comes_in_the_next_update() {
    let mut core = waiting_core(Some(1));
    core.slow_down_planner_for_test(SLOW_PLANNER);
    core.try_process(&[viewer()]).unwrap();
    // The wait ended at its microsecond: nothing is committed or given out,
    // and the answer is left for the next update, as without a wait.
    assert!(core.paired_viewers.is_empty());
    assert_eq!(core.task_runner.undrained_task_count(), 0);
    assert!(core.planner.as_ref().unwrap().pending());
    assert_eq!(core.stats.plan_wait_count, 1);
    assert_eq!(core.stats.plan_wait_hits, 0);
    assert_eq!(core.stats.plan_wait_usec_max, core.stats.plan_wait_usec_sum);
    assert!(
        core.stats.plan_wait_usec_sum < u64::try_from(SLOW_PLANNER.as_micros()).unwrap(),
        "the wait lasted the planner's delay: {}",
        core.stats.plan_wait_usec_sum
    );
    core.wait_for_pending_tasks();
    core.try_process(&[viewer()]).unwrap();
    assert_eq!(core.paired_viewers.len(), 1);
    assert!(core.task_runner.undrained_task_count() > 0);
    assert_eq!(core.stats.plan_wait_count, 1);
    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

#[test]
fn a_plan_asked_for_by_an_earlier_update_is_not_waited_for() {
    let mut core = waiting_core(Some(LONG_WAIT_USEC));
    core.slow_down_planner_for_test(SLOW_PLANNER);
    // The pool is busy as the viewer arrives: the plan is asked for and
    // left in flight, as it is without a wait.
    let pool = hold_pool(&mut core);
    core.try_process(&[viewer()]).unwrap();
    assert_eq!(core.stats.plan_wait_count, 0);
    pool.release(&mut core);
    // The next update finds the request in flight, the planner still held
    // back: it does not stand waiting for the plan, and commits nothing.
    let started = Instant::now();
    core.try_process(&[viewer()]).unwrap();
    assert!(
        started.elapsed() < SLOW_PLANNER / 2,
        "the owner waited for a plan asked for by an earlier update"
    );
    assert!(core.paired_viewers.is_empty());
    assert!(core.planner.as_ref().unwrap().pending());
    assert_eq!(core.stats.plan_wait_count, 0);
    assert_eq!(core.stats.plan_wait_hits, 0);
    core.wait_for_pending_tasks();
    core.try_process(&[viewer()]).unwrap();
    assert_eq!(core.paired_viewers.len(), 1);
    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
}

#[test]
fn paused_loading_publishes_completed_meshes_without_moving_the_clipboxes() {
    for threaded in [false, true] {
        let mut core = generated_core();
        let mut view = viewer();
        view.demand.collisions = true;
        // Submit loads, then submit their meshes. Leave the uploads for the paused tick.
        for _ in 0..2 {
            core.try_process(&[view]).unwrap();
            core.wait_for_pending_tasks();
        }
        let boxes = core
            .variable_lod
            .as_ref()
            .unwrap()
            .coordinator
            .viewer_mesh_boxes();
        core.set_threaded_update_enabled(threaded).unwrap();
        core.automatic_loading_enabled = false;
        view.world_position_voxels = Vector3i::splat(96);
        let mut settings = core.variable_lod_settings().unwrap();
        settings.secondary_distance_voxels = 32;
        core.try_reconfigure_variable_clipboxes(settings).unwrap();
        let events = core.try_process(&[view]).unwrap();
        assert!(events.iter().any(|e| e.mesh_descriptor().is_some()));
        assert!(events
            .iter()
            .any(|e| matches!(e, VoxelTerrainEvent::RenderTopologyChanged(_))));
        let snap = core.debug_snapshot();
        assert!(snap.mesh_blocks.iter().any(|m| m.visual_active));
        assert!(snap.mesh_blocks.iter().any(|m| m.collision_active));
        assert_eq!(
            core.variable_lod
                .as_ref()
                .unwrap()
                .coordinator
                .viewer_mesh_boxes(),
            boxes
        );
        assert!(core.try_process(&[view]).unwrap().is_empty());
        assert_eq!(core.pending_task_count(), 0);
        core.automatic_loading_enabled = true;
        for _ in 0..12 {
            core.try_process(&[view]).unwrap();
            core.wait_for_pending_tasks();
        }
        assert_ne!(
            core.variable_lod
                .as_ref()
                .unwrap()
                .coordinator
                .viewer_mesh_boxes(),
            boxes
        );
        assert_eq!(core.pending_task_count(), 0);
    }
}

#[test]
fn pause_retires_a_ready_worker_plan_without_replaying_its_uploads() {
    for wait_usec in PLAN_FLIGHT_WAITS {
        // A worker has prepared the upload prefix, but the owner has not
        // applied it.
        let mut core = core_with_an_acceptance_plan_in_flight(wait_usec);
        core.automatic_loading_enabled = false;
        let events = core.try_process(&[]).unwrap();
        assert!(
            events
                .iter()
                .any(|e| matches!(e, VoxelTerrainEvent::RenderTopologyChanged(_))),
            "{}: the paused update publishes the meshes taken in",
            wait_name(wait_usec)
        );
        assert_eq!(core.pending_task_count(), 0, "{}", wait_name(wait_usec));
        core.automatic_loading_enabled = true;
        assert!(
            core.try_process(&[viewer()]).unwrap().is_empty(),
            "{}: the retired plan is not replayed",
            wait_name(wait_usec)
        );
        assert_eq!(core.pending_task_count(), 0, "{}", wait_name(wait_usec));
    }
}

#[test]
fn plans_on_worker_and_joins_without_publishing_abandoned_work() {
    for wait_usec in PLAN_FLIGHT_WAITS {
        // A plan is in flight on the default in every update that asked for
        // one; with the wait on an idle pool on, only while the pool is busy.
        let mut core = waiting_core(wait_usec);
        let views = vec![dormant_clipbox_viewer(1, Vector3i::zero())];
        assert!(core.next_variable_plan(views.clone()).unwrap().is_none());
        assert_eq!(core.pending_task_count(), 1);
        core.wait_for_pending_tasks();
        let plan = core.next_variable_plan(views).unwrap().unwrap();
        assert_ne!(plan.prepared_on, thread::current().id());
        assert!(core.paired_viewers.is_empty());
        tick(&mut core);
        core.try_process(&[]).unwrap();
        assert_eq!(core.pending_task_count(), 0, "{}", wait_name(wait_usec));
        assert!(core.paired_viewers.is_empty());
        let pool = hold_pool(&mut core);
        core.try_process(&[viewer()]).unwrap();
        pool.release(&mut core);
        assert!(
            core.planner.as_ref().unwrap().pending(),
            "{}: the plan of the arrival is in flight",
            wait_name(wait_usec)
        );
        core.set_threaded_update_enabled(false).unwrap();
        assert!(!core.threaded_update_enabled());
        assert_eq!(
            core.pending_task_count(),
            0,
            "{}: the abandoned plan published nothing",
            wait_name(wait_usec)
        );
        core.set_threaded_update_enabled(true).unwrap();
        core.try_process(&[viewer()]).unwrap();
        core.shutdown_and_flush().unwrap();
        assert!(!core.threaded_update_enabled());
    }
}

#[test]
fn reconfiguration_invalidates_a_ready_job_and_idle_ticks_do_not_queue_work() {
    for wait_usec in PLAN_FLIGHT_WAITS {
        let mut core = waiting_core(wait_usec);
        // The pool is busy as the viewer arrives: the plan is asked for and
        // left in flight, as it is without a wait. The worker gets it ready,
        // and the owner has not applied it.
        let pool = hold_pool(&mut core);
        core.try_process(&[viewer()]).unwrap();
        pool.release(&mut core);
        core.wait_for_pending_tasks();
        let mut settings = core.variable_lod_settings().unwrap();
        settings.secondary_distance_voxels = 48;
        core.try_reconfigure_variable_clipboxes(settings).unwrap();
        for _ in 0..12 {
            tick(&mut core);
        }
        let runtime = core.variable_lod.as_ref().unwrap();
        assert!(
            runtime
                .coordinator
                .matches_viewers(&[dormant_clipbox_viewer(1, Vector3i::zero())]),
            "{}: the ready job did not survive the reconfiguration",
            wait_name(wait_usec)
        );
        assert!(runtime.pending_mesh_acceptances.is_empty());
        assert_eq!(core.pending_task_count(), 0, "{}", wait_name(wait_usec));
        assert!(core.mesh_maps[0][&Vector3i::zero()]
            .accepted_upload
            .is_some());
    }
}

#[test]
fn acceptance_prepared_before_an_edit_cannot_cancel_its_remesh() {
    for wait_usec in PLAN_FLIGHT_WAITS {
        // Initial demand, physical loads and meshes, then a pending
        // acceptance plan.
        let mut core = core_with_an_acceptance_plan_in_flight(wait_usec);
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
        assert_eq!(
            core.mesh_maps[0][&pos].applied_revision,
            Some(requested),
            "{}: the edit's mesh is applied",
            wait_name(wait_usec)
        );
    }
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

#[test]
fn variable_lod_retention_switch_does_not_restore_released_arrays() {
    let look = |demand| ViewerUpdate { demand, ..viewer() };
    let shown = look(MeshDemand {
        visuals: true,
        collisions: true,
    });
    let hidden = look(MeshDemand {
        visuals: false,
        collisions: true,
    });
    let mut core = waved_core();
    core.set_retain_mesh_geometry(false);
    settle_collecting(&mut core, &[shown]);
    // The setting only applies to future uploads, including the rebuild.
    core.set_retain_mesh_geometry(true);
    settle_collecting(&mut core, &[hidden]);
    assert!(!meshes_given(&settle_collecting(&mut core, &[shown])).is_empty());
    assert!(core.stats.resident_mesh_bytes > 0);
    settle_collecting(&mut core, &[hidden]);
    assert!(meshes_given(&settle_collecting(&mut core, &[shown])).is_empty());
}

#[test]
fn variable_lod_block_shown_again_is_meshed_again_only_without_its_retained_geometry() {
    let shown = MeshDemand {
        visuals: true,
        collisions: true,
    };
    // The viewer still stands there and wants the colliders.
    let hidden = MeshDemand {
        visuals: false,
        collisions: true,
    };
    for retain in [true, false] {
        let look = |demand| ViewerUpdate { demand, ..viewer() };
        let mut core = waved_core();
        core.set_retain_mesh_geometry(retain);
        // Published: every mesh block the viewer needs gets its mesh by a task.
        let reported = settle_collecting(&mut core, &[look(shown)]);
        let given = meshes_given(&reported);
        let origin = MeshBlockLocation::new(Vector3i::zero(), 0);
        let first = given
            .iter()
            .find(|(location, _, _)| *location == origin)
            .unwrap_or_else(|| panic!("the origin got a mesh: {reported:?}"));
        assert_eq!(first.1, MeshLifecycleEventKind::Entered);
        let blocks = core.mesh_maps.iter().map(HashMap::len).sum::<usize>();
        let built = core.stats.meshes_built;
        let applied = core.mesh_maps[0][&Vector3i::zero()].applied_revision;
        assert_eq!(
            core.stats.resident_mesh_bytes > 0,
            retain,
            "only a terrain that retains holds the geometry of its meshes"
        );
        assert!(core
            .mesh_maps
            .iter()
            .flatten()
            .all(|(_, entry)| { entry.accepted_upload().unwrap().retains_geometry() == retain }));

        // Hidden, and shown again.
        let reported = settle_collecting(&mut core, &[look(hidden)]);
        assert!(reported
            .iter()
            .all(|event| matches!(event, VoxelTerrainEvent::RenderTopologyChanged(_))));
        let entry = &core.mesh_maps[0][&Vector3i::zero()];
        assert!(
            !entry.visual_active && entry.collision_active,
            "{reported:?}"
        );
        assert_eq!(entry.applied_revision, applied);
        assert_eq!(core.stats.meshes_built, built);
        assert_eq!(
            core.mesh_maps.iter().map(HashMap::len).sum::<usize>(),
            blocks
        );
        // Every block keeps its mesh and shows none: what is hidden is the
        // geometry, and no collider is wanted at a finer level than the one
        // the viewer collides with.
        assert!(core
            .mesh_maps
            .iter()
            .flatten()
            .all(|(_, entry)| !entry.visual_active));
        assert!(core
            .mesh_maps
            .iter()
            .flatten()
            .all(|(_, entry)| !entry.needs_visual()));
        // A block whose mesh has no geometry of a feature gave none out, and
        // has none to give again.
        let shown_blocks = core
            .mesh_maps
            .iter()
            .flatten()
            .filter(|(_, entry)| entry.has_geometry)
            .count();
        assert!(shown_blocks > 0 && shown_blocks <= blocks);
        let reported = settle_collecting(&mut core, &[look(shown)]);
        let entry = &core.mesh_maps[0][&Vector3i::zero()];
        assert!(
            entry.visual_active && entry.collision_active,
            "{reported:?}"
        );
        if retain {
            assert!(reported
                .iter()
                .all(|event| matches!(event, VoxelTerrainEvent::RenderTopologyChanged(_))));
            assert_eq!(entry.applied_revision, applied);
            assert_eq!(core.stats.meshes_built, built);
        } else {
            // Without retention every block was meshed again by a mesh task,
            // and each gave the same mesh it gave before.
            let again = meshes_given(&reported);
            assert_eq!(
                again.len(),
                shown_blocks,
                "{} meshes again of {shown_blocks} with geometry, of {blocks}",
                again.len()
            );
            for (location, kind, geometry) in &again {
                let first = given
                    .iter()
                    .find(|(first, _, _)| first == location)
                    .unwrap_or_else(|| {
                        panic!("a mesh came again for a block that had none: {location:?}")
                    });
                assert_eq!(*kind, MeshLifecycleEventKind::Updated);
                assert_eq!(*geometry, first.2, "the mesh of block {location:?} changed");
            }
            assert_ne!(entry.applied_revision, applied);
            assert!(core.mesh_maps.iter().flatten().all(|(_, entry)| {
                entry.applied_revision == entry.requested_revision
                    && !entry.accepted_upload().unwrap().retains_geometry()
            }));
            assert_eq!(core.stats.meshes_built, built + shown_blocks as u64);
            assert_eq!(core.stats.resident_mesh_bytes, 0);
            assert_eq!(accepted_mesh_bytes(&core), 0);
        }
        assert_eq!(
            core.mesh_maps.iter().map(HashMap::len).sum::<usize>(),
            blocks
        );
        assert_eq!(core.pending_task_count(), 0);
        // Settled and needed, the block is left alone.
        let reported = settle_collecting(&mut core, &[look(shown)]);
        assert!(reported.is_empty(), "{reported:?}");
        core.try_process(&[]).unwrap();
        core.shutdown_and_flush().unwrap();
    }
}

/// The meshes a viewer's walk builds at each of its steps, with the geometry
/// of the resident meshes retained and with it released: the walk sets out
/// from the origin, goes 16 voxels to the right three times and 16 back
/// three times, then 48 forward, 48 back and 48 forward. The core is one of
/// three levels and a surface around the viewer, and it settles after every
/// step.
fn meshes_of_a_walk_back(retain: bool) -> (u64, Vec<u64>) {
    let steps = [16, 16, 16, -16, -16, -16, 48, -48, 48];
    let mut core = waved_core();
    core.set_retain_mesh_geometry(retain);
    let walker = |x: i32| ViewerUpdate {
        world_position_voxels: Vector3i::new(x, 0, 0),
        ..viewer()
    };
    settle_collecting(&mut core, &[walker(0)]);
    let arrival = core.stats.meshes_built;
    let mut built = Vec::new();
    let mut position = 0;
    for step in steps {
        position += step;
        settle_collecting(&mut core, &[walker(position)]);
        let now = core.stats.meshes_built;
        built.push(now - arrival - built.iter().sum::<u64>());
    }
    core.try_process(&[]).unwrap();
    core.shutdown_and_flush().unwrap();
    (arrival, built)
}

#[test]
fn a_viewer_walking_back_meshes_the_blocks_again_only_without_retained_geometry() {
    let (arrival, retained) = meshes_of_a_walk_back(true);
    let (arrival_again, released) = meshes_of_a_walk_back(false);
    // The same 192 blocks got their mesh at the arrival, whichever it is.
    assert_eq!(arrival, 192);
    assert_eq!(arrival_again, arrival);
    // Away from where the viewer has been, the two build the same meshes:
    // what came into reach is meshed, and what left is meshed again when
    // the viewer comes back to it, with the geometry retained or without.
    assert_eq!(retained[..2], released[..2]);
    // The way back is where the release costs: a block that stayed resident
    // though the viewer stopped asking for its meshes is meshed again the
    // day it is asked again, as many times as it is asked again. The three
    // steps back and the two jumps home build 154 meshes more, 36 per cent
    // of the walk, and each is the mesh the block gave before. The first
    // step back costs nothing: the blocks it brings back had left.
    let extra: Vec<i64> = released
        .iter()
        .zip(&retained)
        .map(|(released, retained)| {
            i64::try_from(*released).unwrap() - i64::try_from(*retained).unwrap()
        })
        .collect();
    assert_eq!(retained, [80, 0, 32, 0, 0, 32, 32, 32, 32]);
    assert_eq!(released, [80, 0, 32, 39, 0, 32, 70, 71, 70]);
    assert_eq!(extra, [0, 0, 0, 39, 0, 0, 38, 39, 38]);
    assert_eq!(extra.iter().sum::<i64>(), 154);
    assert_eq!(
        retained.iter().sum::<u64>() + arrival,
        432,
        "the walk with the geometry retained"
    );
    assert_eq!(
        released.iter().sum::<u64>() + arrival,
        586,
        "the walk with the geometry released"
    );
}
