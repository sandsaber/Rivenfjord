//! Clipbox and coverage preparation. The worker only owns immutable inputs.
//! The live terrain validates and publishes the resulting plan on its owner thread.

use super::*;
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread::JoinHandle;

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

    pub(super) fn next_variable_plan(
        &mut self,
        viewers: Vec<ClipboxViewerUpdate>,
    ) -> Result<Option<Plan>, VoxelTerrainRuntimeError> {
        let mut conflict = false;
        if let Some(worker) = self.planner.as_mut().filter(|worker| worker.pending) {
            match worker.result() {
                Ok(None) => return Ok(None),
                Ok(Some(result)) => {
                    let plan = result?;
                    if self.plan_still_current(&plan, &viewers) {
                        return Ok(Some(plan));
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
            return Ok(None);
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
                    Ok(None)
                }
                Err(error) => {
                    self.planner = None;
                    error.0.prepare().map(Some)
                }
            }
        } else {
            request.prepare().map(Some)
        }
    }
}
