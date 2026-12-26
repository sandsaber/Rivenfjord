//! Clipbox and coverage preparation. The worker only owns immutable inputs.
//! The live terrain validates and publishes the resulting plan on its owner thread.

use super::*;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

struct Request {
    settings: LodClipboxSettings,
    bounds: Box3i,
    coordinator: ClipboxCoordinator,
    coverage: VariableLodCoverage,
    holds: CoverageHoldLedger,
    viewers: Vec<ClipboxViewerUpdate>,
    acceptances: Vec<CoverageInput>,
    deferred: Vec<MeshBlockLocation>,
    consumed: usize,
    /// How long the planner thread waits before it prepares the request.
    #[cfg(test)]
    slow_down: Duration,
}

pub(super) struct CoveragePlan {
    pub preview: ValidatedCoveragePreview,
    pub inputs: Vec<CoverageInput>,
    pub holds: PreparedCoverageHoldResolution,
}

pub(super) struct Plan {
    pub coordinator: ValidatedCoordinatorUpdate,
    pub coverage: Option<CoveragePlan>,
    pub viewers: Vec<ClipboxViewerUpdate>,
    pub consumed: usize,
    pub deferred: Vec<MeshBlockLocation>,
    #[cfg(test)]
    pub prepared_on: std::thread::ThreadId,
}

type ResultPlan = Result<Plan, VoxelTerrainRuntimeError>;

/// What one ask for a plan gives: the plan to commit when one is ready, and
/// whether the ask sent a request to the planner thread. A struct, not an
/// enum: `Plan` is by far the larger part.
pub(super) struct SoughtPlan {
    pub plan: Option<Plan>,
    pub asked: bool,
}

impl Request {
    fn prepare(self) -> ResultPlan {
        let update = self.coordinator.prepare_update(&self.viewers)?;
        self.prepare_update(update)
    }

    fn prepare_update(
        self,
        update: super::super::clipbox_coordinator::PreparedCoordinatorUpdate,
    ) -> ResultPlan {
        let coordinator = update.validate_for(&self.coordinator)?;
        let coverage = if self.consumed == 0 && coordinator.delta().changes.is_empty() {
            None
        } else {
            let mut inputs = self.acceptances;
            let changes = &coordinator.delta().changes;
            let mesh_count = changes
                .iter()
                .filter(|change| change.key.kind == ResidentBlockKind::Mesh)
                .count();
            inputs
                .try_reserve_exact(mesh_count)
                .map_err(|_| VoxelTerrainRuntimeError::CompletionDrainCapacityFailed)?;
            inputs.extend(changes.iter().filter_map(|change| {
                (change.key.kind == ResidentBlockKind::Mesh).then_some(CoverageInput::SetDemand {
                    location: change.key.location,
                    counts: change.new_counts,
                })
            }));
            // SetDemand must precede Accept at the same address.
            inputs.sort_unstable_by_key(|input| match input {
                CoverageInput::SetDemand { location, .. } => {
                    (canonical_mesh_location_key(*location), 0)
                }
                CoverageInput::Accept { location, .. } => {
                    (canonical_mesh_location_key(*location), 1)
                }
                _ => unreachable!("only demand and acceptance enter the terrain planner"),
            });
            inputs.dedup();
            let preview = self.coverage.preview_reconcile(&inputs)?;
            let holds = self
                .holds
                .prepare_resolution(&preview.result().hold_deltas, self.settings, self.bounds)
                .map_err(VoxelTerrainRuntimeError::from)?;
            Some(CoveragePlan {
                preview: preview.validate_for(&self.coverage)?,
                inputs,
                holds,
            })
        };
        let mut deferred = self.deferred;
        deferred.sort_unstable_by_key(|location| canonical_mesh_location_key(*location));
        deferred.dedup();
        Ok(Plan {
            coordinator,
            coverage,
            viewers: self.viewers,
            consumed: self.consumed,
            deferred,
            #[cfg(test)]
            prepared_on: std::thread::current().id(),
        })
    }
}

/// One bounded slot per enabled terrain. The caller never queues a second
/// request until the previous result has been consumed or discarded.
pub(super) struct Worker {
    sender: Option<SyncSender<Request>>,
    receiver: Receiver<ResultPlan>,
    thread: Option<JoinHandle<()>>,
    pending: bool,
    ready: Option<ResultPlan>,
}

impl Worker {
    fn start() -> std::io::Result<Self> {
        let (sender, requests) = mpsc::sync_channel::<Request>(1);
        let (results, receiver) = mpsc::sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("voxel-lod-plan".into())
            .spawn(move || {
                while let Ok(request) = requests.recv() {
                    // A test holds the planner back, to leave a request in
                    // flight or past the wait.
                    #[cfg(test)]
                    if !request.slow_down.is_zero() {
                        std::thread::sleep(request.slow_down);
                    }
                    if results.send(request.prepare()).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            sender: Some(sender),
            receiver,
            thread: Some(thread),
            pending: false,
            ready: None,
        })
    }

    pub(super) fn pending(&self) -> bool {
        self.pending
    }

    pub(super) fn wait(&mut self) {
        if self.pending && self.ready.is_none() {
            self.ready = self.receiver.recv().ok();
        }
    }

    /// Blocks up to `timeout` for the reply to the request in flight, and
    /// keeps it for [`Self::result`]. Whether a plan came: a reply that is
    /// an error is no plan. It and a planner thread that is gone answer as a
    /// timeout does: the next `result` tells of them, as it does without the
    /// wait.
    fn wait_timeout(&mut self, timeout: Duration) -> bool {
        if !self.pending {
            return false;
        }
        if self.ready.is_none() {
            self.ready = self.receiver.recv_timeout(timeout).ok();
        }
        self.ready.as_ref().is_some_and(|plan| plan.is_ok())
    }

    fn result(&mut self) -> Result<Option<ResultPlan>, ()> {
        let result = if let Some(plan) = self.ready.take() {
            plan
        } else {
            match self.receiver.try_recv() {
                Ok(plan) => plan,
                Err(TryRecvError::Empty) => return Ok(None),
                Err(TryRecvError::Disconnected) => return Err(()),
            }
        };
        self.pending = false;
        Ok(Some(result))
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // The outstanding result always fits in the single reply slot.
        // No worker holds a core lock or can wait on a Godot callback.
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl VoxelTerrainCore {
    /// Move clipbox diffs, transition topology and coverage holds to a worker.
    /// The map transaction and all callbacks stay on the owner thread.
    pub fn set_threaded_update_enabled(&mut self, enabled: bool) -> std::io::Result<()> {
        if !enabled {
            self.planner = None;
        } else if self.planner.is_none() && self.variable_lod.is_some() && !self.shut_down {
            self.planner = Some(Worker::start()?);
        }
        Ok(())
    }

    pub fn threaded_update_enabled(&self) -> bool {
        self.planner.is_some()
    }

    /// The wait for a plan on an idle pool as it was measured on K, in
    /// microseconds: headless, on one x86 core. There the update that
    /// planned, committed and gave out the arrival took 2.06–2.08 ms as a
    /// whole (`research/rd05-new-math/facts/round-4/trace-K-arm-B-{1,2,3}.txt`,
    /// `TRACE arrival f=2`: 2081, 2057 and 2068 µs) and the planner alone
    /// 0.5–2.7 ms, so 4000 covers a plan there and is a quarter of a frame.
    ///
    /// What it cost there, with the planner thread on
    /// (`research/rd05-new-math/facts/round-4.md`, "The prototype, second
    /// attempt"): a moving viewer asks for a plan in every update, so in a
    /// flight the wait was taken in 268–301 frames of 300 and the main thread
    /// stood 0.5–1.8 ms a frame, 6.7–6.9 % of the run; the worst frame of a
    /// fast step of the ladder came to 47 ms, from 31–41; at the teleport one
    /// of the three waits was a miss in every run. A planner that does not
    /// answer within the wait costs the whole of it, 4.07 ms, and gains
    /// nothing. The value is fitted to that machine: on a slower core a plan
    /// costs more than the wait and every wait is a miss, by estimates made
    /// for other code (`research/rd05-new-math/survey/measures.md`), not
    /// measured, and nothing is measured with a render on the main thread.
    /// On K the plan made on the owner, the planner thread off, gave the same
    /// time to calm at the arrival and at the teleport: with the pool empty
    /// the wait is that same work on another thread, waited for.
    pub const IDLE_POOL_PLAN_WAIT_USEC: u64 = 4000;

    /// How long an update waits for the plan it has just asked the planner
    /// thread for when the pool is empty, in microseconds. Zero by default,
    /// which is today's behaviour: the plan is committed by the next update.
    pub fn idle_pool_plan_wait_usec(&self) -> u64 {
        self.idle_pool_plan_wait_usec
    }

    /// See [`Self::idle_pool_plan_wait_usec`]. An update that has just sent
    /// a request to the planner thread, and whose pool has nothing queued or
    /// running, waits up to `microseconds` for the plan and commits it, when
    /// it comes and is still current, in the same update: its loads and
    /// meshes are given out a frame sooner. The owner holds no lock of the
    /// core and calls nothing of the engine while it waits. A busy pool, a
    /// plan asked for by an earlier update and a paused or a shutting-down
    /// terrain are as without it.
    ///
    /// The price is the owner's time, and a moving viewer asks for a plan in
    /// every update: in a flight the wait is taken nearly every update, the
    /// plan in every update where without the wait it is in every other, and
    /// a planner that does not answer within the wait costs the whole of it,
    /// for nothing. What that came to on K is in [`Self::IDLE_POOL_PLAN_WAIT_USEC`].
    ///
    /// # Examples
    ///
    /// A terrain of several levels, its planner thread on, given the wait as
    /// it was measured on K:
    ///
    /// ```
    /// use std::sync::Arc;
    /// use voxel_core::engine::MeshingDependency;
    /// use voxel_core::math::{Box3i, Vector3i};
    /// use voxel_core::meshers::TransvoxelMesher;
    /// use voxel_core::storage::VoxelData;
    /// use voxel_core::streams::MemoryStream;
    /// use voxel_core::terrain::lod_clipbox::LodClipboxSettings;
    /// use voxel_core::terrain::VoxelTerrainCore;
    ///
    /// let mut data = VoxelData::new();
    /// data.set_bounds(Box3i::new(Vector3i::splat(-256), Vector3i::splat(512)));
    /// let mesher = Arc::new(TransvoxelMesher::new());
    /// let mut core = VoxelTerrainCore::new_variable_lod(
    ///     data,
    ///     Arc::new(MemoryStream::new()),
    ///     MeshingDependency::new(mesher, None),
    ///     LodClipboxSettings {
    ///         data_block_size: 16,
    ///         mesh_block_size: 16,
    ///         lod_count: 3,
    ///         lod0_distance_voxels: 16,
    ///         secondary_distance_voxels: 16,
    ///         unload_hysteresis_blocks: 2,
    ///     },
    /// )
    /// .unwrap();
    /// core.set_threaded_update_enabled(true).unwrap();
    /// core.set_idle_pool_plan_wait_usec(VoxelTerrainCore::IDLE_POOL_PLAN_WAIT_USEC);
    /// assert_eq!(core.idle_pool_plan_wait_usec(), VoxelTerrainCore::IDLE_POOL_PLAN_WAIT_USEC);
    /// ```
    pub fn set_idle_pool_plan_wait_usec(&mut self, microseconds: u64) {
        self.idle_pool_plan_wait_usec = microseconds;
    }

    /// Test only: how long the planner thread waits before it prepares each
    /// request it is sent.
    #[cfg(test)]
    pub(super) fn slow_down_planner_for_test(&mut self, delay: Duration) {
        self.planner_slow_down_for_test = delay;
    }

    fn committed_viewers(&self) -> Result<Vec<ClipboxViewerUpdate>, VoxelTerrainRuntimeError> {
        let mut viewers = Vec::new();
        viewers
            .try_reserve_exact(self.paired_viewers.len())
            .map_err(|_| VoxelTerrainRuntimeError::CompletionDrainCapacityFailed)?;
        for viewer in &self.paired_viewers {
            let state = &viewer.state;
            viewers.push(ClipboxViewerUpdate {
                id: viewer.id,
                position_voxels: state.local_position_voxels,
                view_distance_voxels: Vector3i::new(
                    state.horizontal_view_distance_voxels,
                    state.vertical_view_distance_voxels,
                    state.horizontal_view_distance_voxels,
                ),
                demand: state.demand,
            });
        }
        Ok(viewers)
    }

    /// During a pause the owner may publish completed meshes, but cannot
    /// adopt a worker's pending viewer movement or changed distances.
    pub(super) fn paused_upload_plan(&mut self) -> Result<Option<Plan>, VoxelTerrainRuntimeError> {
        // A ready worker result describes the pre-pause viewer snapshot.
        // Its inputs remain on the owner until commit. Discard the result
        // without blocking and let resume plan from the current demand.
        if let Some(worker) = self.planner.as_mut().filter(|worker| worker.pending) {
            if worker.result().is_err() {
                self.planner = None;
            }
        }
        let Some(runtime) = &self.variable_lod else {
            return Ok(None);
        };
        if runtime.pending_mesh_acceptances.is_empty() {
            return Ok(None);
        }
        let request = self.plan_request(self.committed_viewers()?)?;
        let update = request.coordinator.prepare_unchanged();
        request.prepare_update(update).map(Some)
    }

    /// Reconcile all mesh exits and release existing coverage holds against
    /// the old grid. Storage residency is independent from this reset.
    pub(super) fn mesh_reset_plan(&self) -> ResultPlan {
        let viewers = self.committed_viewers()?;
        let runtime = self.variable_lod.as_ref().expect("variable mesh grid");
        let update = runtime.coordinator.prepare_mesh_reset()?;
        // Never install a pending upload while retiring its grid. The queue
        // is consumed only if the physical publication succeeds.
        Request {
            settings: runtime.settings,
            bounds: self.data.bounds(),
            coordinator: runtime.coordinator.clone(),
            coverage: runtime.coverage.clone(),
            holds: runtime.coverage_holds.clone(),
            viewers,
            acceptances: Vec::new(),
            deferred: Vec::new(),
            consumed: runtime.pending_mesh_acceptances.len(),
            // Prepared here, by the owner.
            #[cfg(test)]
            slow_down: Duration::ZERO,
        }
        .prepare_update(update)
    }

    fn plan_request(
        &self,
        viewers: Vec<ClipboxViewerUpdate>,
    ) -> Result<Request, VoxelTerrainRuntimeError> {
        let runtime = self
            .variable_lod
            .as_ref()
            .expect("variable planner requires variable LOD");
        let consumed = runtime.pending_mesh_acceptances.len();
        let mut acceptances = Vec::new();
        let mut deferred = Vec::new();
        acceptances
            .try_reserve_exact(consumed)
            .map_err(|_| VoxelTerrainRuntimeError::CompletionDrainCapacityFailed)?;
        deferred
            .try_reserve_exact(consumed)
            .map_err(|_| VoxelTerrainRuntimeError::CompletionDrainCapacityFailed)?;
        for &location in &runtime.pending_mesh_acceptances {
            let Some(upload) = self.mesh_maps[usize::from(location.lod_index)]
                .get(&location.position_in_blocks)
                .and_then(|entry| entry.accepted_upload.as_ref())
            else {
                continue;
            };
            let root_lod = self.lod_count - 1;
            if location.lod_index < root_lod {
                let root_position =
                    location.position_in_blocks >> u32::from(root_lod - location.lod_index);
                let root_ready = self.mesh_maps[usize::from(root_lod)]
                    .get(&root_position)
                    .and_then(|entry| entry.accepted_upload.as_ref())
                    .is_some_and(|root| root.features().contains(upload.features()));
                if !root_ready {
                    deferred.push(location);
                    continue;
                }
            }
            acceptances.push(CoverageInput::Accept {
                location,
                snapshot: AcceptedFeatureSnapshot {
                    revision: upload.key().revision,
                    visuals: upload.features().visuals,
                    collisions: upload.features().collisions,
                },
            });
        }
        Ok(Request {
            settings: runtime.settings,
            bounds: self.data.bounds(),
            coordinator: runtime.coordinator.clone(),
            coverage: runtime.coverage.clone(),
            holds: runtime.coverage_holds.clone(),
            viewers,
            acceptances,
            deferred,
            consumed,
            #[cfg(test)]
            slow_down: self.planner_slow_down_for_test,
        })
    }

    fn plan_still_current(&self, plan: &Plan, viewers: &[ClipboxViewerUpdate]) -> bool {
        let runtime = self.variable_lod.as_ref().expect("variable LOD");
        // Motion can be one plan behind. Dropped viewers and changed feature
        // demands must not start a batch of obsolete loads.
        if plan.viewers.len() != viewers.len()
            || plan.viewers.iter().zip(viewers).any(|(old, new)| {
                old.id != new.id
                    || old.demand != new.demand
                    || old.view_distance_voxels != new.view_distance_voxels
                    || old.position_voxels.x.abs_diff(new.position_voxels.x)
                        > new.view_distance_voxels.x as u32
                    || old.position_voxels.y.abs_diff(new.position_voxels.y)
                        > new.view_distance_voxels.y as u32
                    || old.position_voxels.z.abs_diff(new.position_voxels.z)
                        > new.view_distance_voxels.z as u32
            })
            || plan
                .coordinator
                .revalidate_for(&runtime.coordinator)
                .is_err()
        {
            return false;
        }
        let Some(coverage) = &plan.coverage else {
            return true;
        };
        if plan.consumed > runtime.pending_mesh_acceptances.len()
            || coverage.preview.revalidate_for(&runtime.coverage).is_err()
        {
            return false;
        }
        // New mesh completions append to the queue. A newer upload can
        // replace a previously accepted mesh while the worker is planning.
        // Keep the entire prefix and retry in that case.
        runtime.pending_mesh_acceptances[plan.consumed..]
            .iter()
            .all(|&location| {
                let Some(previous) = coverage.preview.next_accepted_snapshot(location) else {
                    return true;
                };
                self.mesh_maps[usize::from(location.lod_index)]
                    .get(&location.position_in_blocks)
                    .and_then(|entry| entry.accepted_upload.as_ref())
                    .is_some_and(|upload| upload.key().revision == previous.revision)
            })
    }

    /// The plan to commit now: `None` while the planner thread has one in
    /// flight and when there is nothing to do. Never waits for the planner.
    /// The updates ask through [`Self::plan_or_ask`]; this is the ask of the
    /// tests that need no wait.
    #[cfg(test)]
    pub(super) fn next_variable_plan(
        &mut self,
        viewers: Vec<ClipboxViewerUpdate>,
    ) -> Result<Option<Plan>, VoxelTerrainRuntimeError> {
        Ok(self.plan_or_ask(viewers, Duration::ZERO)?.plan)
    }

    /// [`Self::next_variable_plan`], and whether the ask sent a request to
    /// the planner thread. With a wait, an update that has just sent one
    /// while its pool had nothing queued or running stands waiting for the
    /// plan, up to `wait`: no task can be waiting on this thread then, and
    /// the plan's tasks would else wait a whole update for it. A plan that
    /// comes is taken as the next update would have taken it, checked
    /// against the live state; one that is still current is returned, and
    /// committed and given out in this update. A request sent by an earlier
    /// update, a busy pool, a planner that does not answer in the wait and
    /// one that answers with an error are as without it: the next update
    /// takes that answer.
    pub(super) fn plan_or_ask(
        &mut self,
        viewers: Vec<ClipboxViewerUpdate>,
        wait: Duration,
    ) -> Result<SoughtPlan, VoxelTerrainRuntimeError> {
        // The request takes the viewers; the answer is checked against them.
        let wait = if wait.is_zero() {
            None
        } else {
            Some((wait, viewers_again(&viewers)?))
        };
        let sought = self.seek_plan(viewers)?;
        let Some((wait, viewers)) = wait else {
            return Ok(sought);
        };
        if sought.plan.is_some() || !sought.asked || self.task_runner.remaining_task_count() != 0 {
            return Ok(sought);
        }
        self.stats.plan_wait_count = self.stats.plan_wait_count.saturating_add(1);
        let started = Instant::now();
        let plan_came = self
            .planner
            .as_mut()
            .is_some_and(|worker| worker.wait_timeout(wait));
        let waited = micros(started.elapsed());
        self.stats.plan_wait_usec_sum = self.stats.plan_wait_usec_sum.saturating_add(waited);
        self.stats.plan_wait_usec_max = self.stats.plan_wait_usec_max.max(waited);
        if !plan_came {
            // As without a wait: the next update takes the answer, a plan or
            // an error.
            return Ok(sought);
        }
        self.stats.plan_wait_hits = self.stats.plan_wait_hits.saturating_add(1);
        self.seek_plan(viewers)
    }

    /// The plan ready to commit, or a request sent to the planner thread.
    fn seek_plan(
        &mut self,
        viewers: Vec<ClipboxViewerUpdate>,
    ) -> Result<SoughtPlan, VoxelTerrainRuntimeError> {
        let mut conflict = false;
        if let Some(worker) = self.planner.as_mut().filter(|worker| worker.pending) {
            match worker.result() {
                Ok(None) => {
                    return Ok(SoughtPlan {
                        plan: None,
                        asked: false,
                    })
                }
                Ok(Some(result)) => {
                    let plan = result?;
                    if self.plan_still_current(&plan, &viewers) {
                        return Ok(SoughtPlan {
                            plan: Some(plan),
                            asked: false,
                        });
                    }
                    conflict = true;
                }
                Err(()) => self.planner = None,
            }
        }
        let runtime = self.variable_lod.as_ref().expect("variable LOD");
        if runtime.pending_mesh_acceptances.is_empty()
            && runtime.coordinator.matches_viewers(&viewers)
        {
            // Match the history a no-op transaction would publish. Otherwise
            // the first stationary tick still reports the last move as new.
            for paired in &mut self.paired_viewers {
                if paired.prev_state != paired.state {
                    paired.prev_state.clone_from(&paired.state);
                }
            }
            return Ok(SoughtPlan {
                plan: None,
                asked: false,
            });
        }
        let request = self.plan_request(viewers)?;
        // A stream of edits replacing accepted revisions must not starve
        // viewer movement. Resolve conflicts against this tick's live state.
        if let Some(worker) = self.planner.as_mut().filter(|_| !conflict) {
            match worker
                .sender
                .as_ref()
                .expect("active planner")
                .send(request)
            {
                Ok(()) => {
                    worker.pending = true;
                    Ok(SoughtPlan {
                        plan: None,
                        asked: true,
                    })
                }
                Err(error) => {
                    self.planner = None;
                    Ok(SoughtPlan {
                        plan: Some(error.0.prepare()?),
                        asked: false,
                    })
                }
            }
        } else {
            Ok(SoughtPlan {
                plan: Some(request.prepare()?),
                asked: false,
            })
        }
    }
}

/// A copy of the viewers a request is built from, which the request takes.
fn viewers_again(
    viewers: &[ClipboxViewerUpdate],
) -> Result<Vec<ClipboxViewerUpdate>, VoxelTerrainRuntimeError> {
    let mut copy = Vec::new();
    copy.try_reserve_exact(viewers.len())
        .map_err(|_| VoxelTerrainRuntimeError::CompletionDrainCapacityFailed)?;
    copy.extend_from_slice(viewers);
    Ok(copy)
}

/// The microseconds of a time the owner stood waiting.
fn micros(waited: Duration) -> u64 {
    u64::try_from(waited.as_micros()).unwrap_or(u64::MAX)
}
