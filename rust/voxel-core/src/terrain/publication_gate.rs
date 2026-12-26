//! The time budget of what an update of a terrain publishes to a scene.
//!
//! An update reports its events in one [`Vec`] and the binding applies them:
//! a mesh costs an array mesh, a node and maybe a collider on the main thread,
//! and an update that brings hundreds of them takes tens of milliseconds.
//! [`PublicationGate`] stands between the report and the scene.
//!
//! Data events pass at once. Topology changes wait behind the mesh events
//! they depend on so a split keeps the parent active until the children are
//! uploaded. Mesh events wait in a queue, the oldest first, and a
//! [`batch`](PublicationGate::batch) hands out its front: the first event of a
//! batch always, so that the queue empties on any machine, and one more for as
//! long as the budget lasts. The time between two events is the publisher's,
//! spent applying the first. What the budget leaves stays in the queue, ahead
//! of what the next update reports, so the events of a block reach the scene
//! in the order the terrain reported them.
//!
//! The mesh of an edit is what a player made, and no one waits for what the
//! stream brings: a batch gives the meshes edits asked for ahead of the
//! others, which keep their order behind them. None of them passes another, nor
//! an event of its own block that waits before it but an older mesh of it: the
//! scene keeps a mesh by its revision and drops an older one that comes after,
//! so the mesh of an edit takes the place of the meshes of its block the
//! stream had waiting, and a stroke shows though the stream had reported the
//! block again just before. Topology keeps an edit in place when it changes
//! activity or masks of a payload the edit does not preserve. Where the
//! budget leaves the stream an event, that
//! costs an edit nothing: the meshes of edits take the first events and the
//! stream the rest. Where edits fill the budget batch after batch, the stream
//! waits for as long as they do: what a player made is not made to wait for
//! the world around, which catches up right after. The gate counts the
//! batches that gave the stream nothing while one of its events waited, see
//! [`PublicationGate::stream_starvation`].

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::variable_lod_coverage::CoverageFeature;
use super::voxel_terrain_core::VoxelTerrainEvent;
use crate::meshers::{MeshBlockLocation, PayloadState};

/// How often a publication gate gave the stream nothing while an event of
/// the stream waited. [`PublicationGate::stream_starvation`] gives it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StreamStarvation {
    /// How many batches in all published no event of the stream while one
    /// waited.
    pub updates: usize,
    /// How many of them came in a row, at most; a run that goes on counts.
    pub longest_run: usize,
}

#[derive(Debug)]
pub struct PublicationGate {
    /// The mesh events waiting, the oldest first. Each holds an [`Arc`], so
    /// waiting costs no copy of a mesh.
    ///
    /// [`Arc`]: std::sync::Arc
    deferred: VecDeque<VoxelTerrainEvent>,
    /// How many of those an edit asked for. None, and a batch takes the front
    /// without looking for one.
    edited: usize,
    /// How many batches in a row published no event of the stream while one
    /// waited. One that publishes one ends the run.
    without_stream: usize,
    /// How many batches in all published no event of the stream while one
    /// waited, the batch being given out counted until it gives one.
    stream_starved_batches: usize,
    /// The longest run of such batches that ended.
    longest_stream_starved_run: usize,
    /// The clock, which a test can hold still.
    now: fn() -> Instant,
}

impl Default for PublicationGate {
    fn default() -> Self {
        Self::new()
    }
}

impl PublicationGate {
    pub const fn new() -> Self {
        Self {
            deferred: VecDeque::new(),
            edited: 0,
            without_stream: 0,
            stream_starved_batches: 0,
            longest_stream_starved_run: 0,
            now: Instant::now,
        }
    }

    /// Data notifications pass through immediately. A topology batch must
    /// follow earlier uploads and exits, including those from previous ticks.
    pub fn push(&mut self, event: VoxelTerrainEvent) -> Option<VoxelTerrainEvent> {
        if matches!(
            event,
            VoxelTerrainEvent::DataBlockLoaded(_) | VoxelTerrainEvent::DataBlockUnloaded(_)
        ) {
            return Some(event);
        }
        if comes_of_an_edit(&event) {
            self.edited += 1;
        }
        self.deferred.push_back(event);
        None
    }

    /// The mesh events to publish now, the oldest first, and the meshes an
    /// edit asked for ahead of them, in their order. One of them passes the
    /// older meshes of its own block, and nothing else of its block: a mesh of
    /// an edit comes out in the batch it was reported in where the budget
    /// lasts for it, unless an event of its block that it may not pass waits
    /// before it. Where the edits fill the budget, the stream waits, and the
    /// batch counts as one that gave the stream nothing unless it gives one.
    /// The first comes whatever the budget, and each next one while `budget`
    /// lasts from the one before it. `None` is no budget. What does not come
    /// waits.
    pub fn batch(&mut self, budget: Option<Duration>) -> Batch<'_> {
        let now = self.now;
        let until = budget.and_then(|budget| now().checked_add(budget));
        if self.deferred.len() > self.edited {
            // An event of the stream waits: this batch may be one more that
            // gives the stream nothing. It takes that back if it gives one.
            self.without_stream += 1;
            self.stream_starved_batches += 1;
        } else {
            self.end_the_run();
        }
        Batch {
            queue: &mut self.deferred,
            edited: &mut self.edited,
            without_stream: &mut self.without_stream,
            starved_batches: &mut self.stream_starved_batches,
            longest_run: &mut self.longest_stream_starved_run,
            until,
            given: 0,
            searched: 0,
            lift: Lift::Unlooked,
            now,
        }
    }

    /// How often the stream waited and nothing of it came out: the batches
    /// that gave the stream no event while one of its events waited, in all,
    /// and the most of them in a row. A run that goes on counts as the
    /// longest.
    pub fn stream_starvation(&self) -> StreamStarvation {
        StreamStarvation {
            updates: self.stream_starved_batches,
            longest_run: self.longest_stream_starved_run.max(self.without_stream),
        }
    }

    /// No event of the stream waits: the run of batches without it is over,
    /// and the longest one keeps its length.
    fn end_the_run(&mut self) {
        self.longest_stream_starved_run = self.longest_stream_starved_run.max(self.without_stream);
        self.without_stream = 0;
    }

    /// The mesh events still waiting.
    pub fn deferred_len(&self) -> usize {
        self.deferred.len()
    }

    /// Forgets what waits, for a scene that is gone. The run that goes on
    /// ends with what waited; what the stream waited so far is kept, and
    /// [`Self::stream_starvation`] still tells it.
    pub fn clear(&mut self) {
        self.deferred.clear();
        self.edited = 0;
        self.end_the_run();
    }

    /// Puts the events waiting in `newer` behind those waiting here, and
    /// leaves `newer` empty: for what an update reported while a batch was
    /// being given out of here. What the stream waited in `newer` is waited
    /// all the same: it counts here, and a run of it that goes on there goes
    /// on here.
    pub fn append(&mut self, newer: &mut Self) {
        self.deferred.append(&mut newer.deferred);
        self.edited += newer.edited;
        newer.edited = 0;
        self.stream_starved_batches += newer.stream_starved_batches;
        self.longest_stream_starved_run = self
            .longest_stream_starved_run
            .max(newer.longest_stream_starved_run);
        self.without_stream = self.without_stream.max(newer.without_stream);
        newer.stream_starved_batches = 0;
        newer.longest_stream_starved_run = 0;
        newer.without_stream = 0;
    }
}

/// Whether an edit asked for the mesh of an event. Only a mesh an upload
/// brings can be one; a block that leaves does so because of the stream.
fn comes_of_an_edit(event: &VoxelTerrainEvent) -> bool {
    match event {
        VoxelTerrainEvent::MeshBlockEntered(mesh)
        | VoxelTerrainEvent::MeshBlockUpdated(mesh)
        | VoxelTerrainEvent::MeshBlockBecameEmpty(mesh) => mesh.edited(),
        VoxelTerrainEvent::MeshBlockExited(_)
        | VoxelTerrainEvent::DataBlockLoaded(_)
        | VoxelTerrainEvent::DataBlockUnloaded(_)
        | VoxelTerrainEvent::RenderTopologyChanged(_) => false,
    }
}

/// The mesh block an event tells of.
fn block_of_event(event: &VoxelTerrainEvent) -> Option<MeshBlockLocation> {
    match event {
        VoxelTerrainEvent::MeshBlockEntered(mesh)
        | VoxelTerrainEvent::MeshBlockUpdated(mesh)
        | VoxelTerrainEvent::MeshBlockBecameEmpty(mesh) => Some(mesh.key().location),
        VoxelTerrainEvent::MeshBlockExited(location) => Some(*location),
        VoxelTerrainEvent::DataBlockLoaded(_)
        | VoxelTerrainEvent::DataBlockUnloaded(_)
        | VoxelTerrainEvent::RenderTopologyChanged(_) => None,
    }
}

/// The mesh an event shows, where it shows one: the key of it, which tells
/// its block and its revision. A block that leaves or becomes empty shows
/// none.
fn shown_mesh_key(event: &VoxelTerrainEvent) -> Option<crate::meshers::MeshBlockKey> {
    match event {
        VoxelTerrainEvent::MeshBlockEntered(mesh) | VoxelTerrainEvent::MeshBlockUpdated(mesh) => {
            Some(mesh.key())
        }
        VoxelTerrainEvent::MeshBlockBecameEmpty(_)
        | VoxelTerrainEvent::MeshBlockExited(_)
        | VoxelTerrainEvent::DataBlockLoaded(_)
        | VoxelTerrainEvent::DataBlockUnloaded(_)
        | VoxelTerrainEvent::RenderTopologyChanged(_) => None,
    }
}

/// Whether `event`, which waits before the mesh `edit` an edit asked for,
/// keeps that mesh in its place. An edit waits for topology that uses a
/// payload it would remove or introduce. For the other events of its block,
/// the scene keeps a mesh by its revision and drops an older one that comes
/// after, so the mesh of the edit takes its place.
fn holds_back(event: &VoxelTerrainEvent, edit: &VoxelTerrainEvent) -> bool {
    let Some(block) = block_of_event(edit) else {
        return false;
    };
    if let VoxelTerrainEvent::RenderTopologyChanged(batch) = event {
        // The renderer applies topology to the current geometry of a block,
        // independently of its revision. An updated mesh can fill that same
        // role before the topology arrives if it still supplies the payload.
        let (keeps_visual, keeps_collision) = match edit {
            VoxelTerrainEvent::MeshBlockUpdated(upload) => (
                upload.visual_state() == PayloadState::NonEmpty,
                upload.collision_state() == PayloadState::NonEmpty,
            ),
            _ => (false, false),
        };
        return batch.groups.iter().any(|group| {
            let keeps_payload = match group.feature {
                CoverageFeature::Visual => keeps_visual,
                CoverageFeature::Collision => keeps_collision,
            };
            !keeps_payload && (group.activate.contains(&block) || group.deactivate.contains(&block))
        }) || (!keeps_visual
            && batch
                .transition_masks
                .iter()
                .any(|(location, _)| *location == block));
    }
    if block_of_event(event) != Some(block) {
        return false;
    }
    match (shown_mesh_key(event), shown_mesh_key(edit)) {
        (Some(shown), Some(asked_for)) => shown.revision >= asked_for.revision,
        _ => true,
    }
}

/// What one call of [`PublicationGate::batch`] gives out. See there.
#[derive(Debug)]
pub struct Batch<'a> {
    queue: &'a mut VecDeque<VoxelTerrainEvent>,
    /// How many in the queue an edit asked for, of the gate.
    edited: &'a mut usize,
    /// The run of batches without the stream, of the gate.
    without_stream: &'a mut usize,
    /// How many batches in all gave the stream nothing, the one being given
    /// out counted.
    starved_batches: &'a mut usize,
    /// The longest run of those that ended.
    longest_run: &'a mut usize,
    /// When the budget is spent.
    until: Option<Instant>,
    given: usize,
    /// How many events at the front of the queue are known to be no mesh an
    /// edit asked for: the next one is looked for behind them.
    searched: usize,
    /// The first mesh an edit asked for, when one may go ahead of the stream.
    lift: Lift,
    now: fn() -> Instant,
}

/// Where the batch is about the next mesh an edit asked for that may go
/// ahead of the stream.
#[derive(Debug)]
enum Lift {
    /// Not looked for yet.
    Unlooked,
    /// The first in the queue, at `index` of it. `waits` while an event
    /// before it keeps it there.
    Found { index: usize, waits: bool },
    /// There is none in the queue.
    None,
}

impl Iterator for Batch<'_> {
    type Item = VoxelTerrainEvent;

    fn next(&mut self) -> Option<VoxelTerrainEvent> {
        if self.queue.is_empty() {
            return None;
        }
        // The first is never asked for the time: the queue must empty on a
        // machine slower than any budget.
        if self.given > 0 && self.until.is_some_and(|until| (self.now)() >= until) {
            return None;
        }
        self.given += 1;
        self.take_next()
    }
}

impl Batch<'_> {
    /// The front of the queue, or ahead of it the first mesh an edit asked
    /// for, and so the next: their events keep the order the terrain reported
    /// them in, whatever asks for the mesh. `None` is an empty queue.
    fn take_next(&mut self) -> Option<VoxelTerrainEvent> {
        if matches!(self.lift, Lift::Unlooked) && *self.edited > 0 {
            self.look_for_an_edit();
        }
        let lifted = match self.lift {
            Lift::Found {
                index: index @ 1..,
                waits: false,
                ..
            } => {
                self.lift = Lift::Unlooked;
                // What stood behind it is one closer to the front, and
                // nothing before its place is a mesh an edit asked for.
                self.searched = index;
                self.queue.remove(index)
            }
            _ => None,
        };
        let event = match lifted {
            Some(event) => event,
            None => {
                let event = self.queue.pop_front()?;
                self.the_front_came_out(&event);
                event
            }
        };
        if comes_of_an_edit(&event) {
            *self.edited -= 1;
        } else if *self.without_stream > 0 {
            // The batch was counted as one more without the stream, and it
            // gives the stream one: it is none, and the run is one shorter.
            *self.starved_batches -= 1;
            *self.without_stream -= 1;
            *self.longest_run = (*self.longest_run).max(*self.without_stream);
            *self.without_stream = 0;
        }
        Some(event)
    }

    /// Looks for the first mesh an edit asked for behind what was searched,
    /// and whether an event before it keeps it in its place. [`Lift::None`]
    /// is that there is none.
    fn look_for_an_edit(&mut self) {
        let Some(offset) = self
            .queue
            .iter()
            .skip(self.searched)
            .position(comes_of_an_edit)
        else {
            self.lift = Lift::None;
            return;
        };
        let index = self.searched + offset;
        let waits = self.waits_behind(index);
        self.lift = Lift::Found { index, waits };
    }

    /// Whether an event before the mesh an edit asked for, at `index` of the
    /// queue, keeps it in its place. [`holds_back`] says which do.
    fn waits_behind(&self, index: usize) -> bool {
        let Some(edit) = self.queue.get(index) else {
            return false;
        };
        self.queue
            .iter()
            .take(index)
            .any(|event| holds_back(event, edit))
    }

    /// The front of the queue came out, and it was not lifted: what was
    /// searched is one event shorter, what was found is one closer to the
    /// front, and is asked again what holds it when the event that came out
    /// was holding it. What was found was at the front: it came out in its
    /// turn, and the batch looks for the next behind it.
    fn the_front_came_out(&mut self, event: &VoxelTerrainEvent) {
        self.searched = self.searched.saturating_sub(1);
        let Lift::Found { index, waits } = self.lift else {
            return;
        };
        if index == 0 {
            self.lift = Lift::Unlooked;
            return;
        }
        let waits = if waits && holds_back(event, &self.queue[index - 1]) {
            self.waits_behind(index - 1)
        } else {
            waits
        };
        self.lift = Lift::Found {
            index: index - 1,
            waits,
        };
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::{Arc, OnceLock};

    use super::*;
    use crate::math::{Vector3f, Vector3i};
    use crate::meshers::{
        transvoxel::MeshArrays, BlockMeshOutput, MeshArraysPool, MeshBlockKey, MeshBlockLocation,
        MeshBuildFeatures, MeshUploadSnapshot, MesherOutput, Surface, SurfaceArrays,
    };
    use crate::storage::BlockLocation;
    use crate::terrain::variable_lod_coverage::{
        FeatureTopologyGroup, RenderTopologyBatch, TopologyOperation, TransitionMask,
    };

    thread_local! {
        /// The next reading of the clock of a test, from when it began.
        static NEXT: Cell<Duration> = const { Cell::new(Duration::ZERO) };
        /// How far the clock moves after a reading.
        static STEP: Cell<Duration> = const { Cell::new(Duration::ZERO) };
        /// The last reading, which is what the gate was told.
        static READ: Cell<Duration> = const { Cell::new(Duration::ZERO) };
    }

    static BASE: OnceLock<Instant> = OnceLock::new();

    /// A clock a test moves: the first reading is zero and each next one a
    /// `STEP` further. Its base is real, so that no `Instant` is out of range.
    fn stepped_now() -> Instant {
        let read = NEXT.get();
        READ.set(read);
        NEXT.set(read + STEP.get());
        *BASE.get_or_init(Instant::now) + read
    }

    fn stepped_gate(step: Duration) -> PublicationGate {
        NEXT.set(Duration::ZERO);
        READ.set(Duration::ZERO);
        STEP.set(step);
        let mut gate = PublicationGate::new();
        gate.now = stepped_now;
        gate
    }

    /// What the clock of a stepped gate last told the gate.
    fn clock() -> Duration {
        READ.get()
    }

    fn block(n: i32) -> Vector3i {
        Vector3i::new(n, 0, 0)
    }

    fn upload(n: i32, revision: u64) -> Arc<MeshUploadSnapshot> {
        upload_with_geometry(n, revision, MesherOutput::default())
    }

    fn upload_with_geometry(
        n: i32,
        revision: u64,
        geometry: MesherOutput,
    ) -> Arc<MeshUploadSnapshot> {
        let key = MeshBlockKey {
            location: MeshBlockLocation::new(block(n), 0),
            revision,
        };
        let features = MeshBuildFeatures {
            visuals: true,
            collisions: false,
            variable_lod: false,
        };
        let output = BlockMeshOutput::new(
            key,
            features,
            geometry,
            Arc::new(MeshArraysPool::new()),
            false,
        );
        let (upload, dropped) = output.into_upload().into_parts();
        assert!(!dropped);
        upload
    }

    /// The event of a mesh block `n` receiving its first mesh.
    fn entered(n: i32) -> VoxelTerrainEvent {
        VoxelTerrainEvent::MeshBlockEntered(upload(n, 1))
    }

    fn updated(n: i32) -> VoxelTerrainEvent {
        VoxelTerrainEvent::MeshBlockUpdated(upload(n, 2))
    }

    /// The mesh of block `n` that an edit asked for.
    fn edited(n: i32) -> VoxelTerrainEvent {
        let mut mesh = upload(n, 2);
        Arc::get_mut(&mut mesh)
            .expect("an upload just made is owned once")
            .set_edited_for_test();
        VoxelTerrainEvent::MeshBlockUpdated(mesh)
    }

    /// The block an event tells of, and whether an edit asked for it.
    fn told_of(event: &VoxelTerrainEvent) -> (i32, bool) {
        (block_of(event), comes_of_an_edit(event))
    }

    fn exited(n: i32) -> VoxelTerrainEvent {
        VoxelTerrainEvent::MeshBlockExited(MeshBlockLocation::new(block(n), 0))
    }

    fn loaded(n: i32) -> VoxelTerrainEvent {
        VoxelTerrainEvent::DataBlockLoaded(BlockLocation {
            position: block(n),
            lod_index: 0,
        })
    }

    fn topology(revision: u64) -> VoxelTerrainEvent {
        VoxelTerrainEvent::RenderTopologyChanged(RenderTopologyBatch {
            revision,
            ..RenderTopologyBatch::default()
        })
    }

    fn topology_activating_visual(n: i32) -> VoxelTerrainEvent {
        let location = MeshBlockLocation::new(block(n), 0);
        VoxelTerrainEvent::RenderTopologyChanged(RenderTopologyBatch {
            revision: 1,
            groups: vec![FeatureTopologyGroup {
                feature: CoverageFeature::Visual,
                operation: TopologyOperation::RootActivate,
                anchor: location,
                activate: vec![location],
                deactivate: vec![],
            }],
            transition_masks: vec![(location, TransitionMask::from_bits(1))],
        })
    }

    /// The block each event tells of, for the order.
    fn block_of(event: &VoxelTerrainEvent) -> i32 {
        match event {
            VoxelTerrainEvent::MeshBlockEntered(mesh)
            | VoxelTerrainEvent::MeshBlockUpdated(mesh)
            | VoxelTerrainEvent::MeshBlockBecameEmpty(mesh) => {
                mesh.key().location.position_in_blocks.x
            }
            VoxelTerrainEvent::MeshBlockExited(location) => location.position_in_blocks.x,
            VoxelTerrainEvent::DataBlockLoaded(location) => location.position.x,
            VoxelTerrainEvent::DataBlockUnloaded(location) => location.position.x,
            VoxelTerrainEvent::RenderTopologyChanged(_) => -1,
        }
    }

    fn push_all(gate: &mut PublicationGate, events: &[VoxelTerrainEvent]) {
        let waiting = gate.deferred_len();
        for event in events {
            assert!(gate.push(event.clone()).is_none());
        }
        assert_eq!(gate.deferred_len(), waiting + events.len());
    }

    #[test]
    fn without_a_budget_every_waiting_event_comes_in_order() {
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[entered(1), exited(2), updated(3), entered(4), exited(5)],
        );

        let batch: Vec<_> = gate.batch(None).map(|event| block_of(&event)).collect();
        assert_eq!(batch, [1, 2, 3, 4, 5]);
        assert_eq!(gate.deferred_len(), 0);
        assert!(gate.batch(None).next().is_none());
    }

    #[test]
    fn a_zero_budget_gives_exactly_one_event_a_batch() {
        // With the real clock: no reading is early enough for a zero budget.
        let mut gate = PublicationGate::new();
        push_all(&mut gate, &[entered(1), entered(2), entered(3), entered(4)]);

        for n in 1..=4 {
            let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
            assert_eq!(
                batch.len(),
                1,
                "a batch gives one event, not {}",
                batch.len()
            );
            assert_eq!(block_of(&batch[0]), n);
            assert_eq!(gate.deferred_len(), 4 - n as usize);
        }
        assert!(gate.batch(Some(Duration::ZERO)).next().is_none());
    }

    #[test]
    fn a_slow_machine_still_gets_one_event_of_a_zero_budget() {
        // The clock is far past the budget before the second is asked for.
        let mut gate = stepped_gate(Duration::ZERO);
        push_all(&mut gate, &[entered(1), entered(2)]);

        let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
        assert_eq!(batch.len(), 1);
        STEP.set(Duration::from_secs(3600));
        let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
        assert_eq!(batch.len(), 1);
        assert_eq!(gate.deferred_len(), 0);
    }

    #[test]
    fn a_batch_goes_on_while_the_budget_lasts() {
        // Four milliseconds a reading: the batch begins at 0, and asks at 4,
        // 8 and 12 ms. Ten last for two more events.
        let mut gate = stepped_gate(Duration::from_millis(4));
        push_all(&mut gate, &[entered(1), entered(2), entered(3), entered(4)]);

        let batch: Vec<_> = gate.batch(Some(Duration::from_millis(10))).collect();
        assert_eq!(batch.len(), 3);
        assert_eq!(clock(), Duration::from_millis(12));
        assert_eq!(gate.deferred_len(), 1);
    }

    #[test]
    fn the_time_spent_applying_an_event_counts_against_the_budget() {
        // The publisher has the first event, and spends most of a budget of
        // 10 ms applying it: the next is asked for when 9 ms are gone, and
        // comes.
        let mut gate = stepped_gate(Duration::from_millis(9));
        push_all(&mut gate, &[entered(1), entered(2)]);

        let mut batch = gate.batch(Some(Duration::from_millis(10)));
        assert_eq!(batch.next().map(|event| block_of(&event)), Some(1));
        assert_eq!(
            clock(),
            Duration::ZERO,
            "the first is not asked for the time"
        );
        assert_eq!(batch.next().map(|event| block_of(&event)), Some(2));
        assert_eq!(clock(), Duration::from_millis(9));
        // The queue is empty: no third is asked for at any time.
        assert!(batch.next().is_none());
        assert_eq!(clock(), Duration::from_millis(9));
        assert_eq!(gate.deferred_len(), 0);

        // The same, with the first event applied for 11 ms: the budget is
        // gone before the second is asked for, and the second waits.
        let mut gate = stepped_gate(Duration::from_millis(11));
        push_all(&mut gate, &[entered(1), entered(2)]);

        let batch: Vec<_> = gate.batch(Some(Duration::from_millis(10))).collect();
        assert_eq!(batch.len(), 1);
        assert_eq!(block_of(&batch[0]), 1);
        assert_eq!(gate.deferred_len(), 1);
    }

    #[test]
    fn what_the_budget_leaves_waits_and_comes_first() {
        // The events 1 to 4 wait. A batch of 3 ms begins at 0, gives the
        // first, and asks for the next at 2 ms, which lasts, and at 4, which
        // does not: two come and two wait.
        let mut gate = stepped_gate(Duration::from_millis(2));
        push_all(&mut gate, &[entered(1), exited(2), updated(3), entered(4)]);

        let batch: Vec<_> = gate.batch(Some(Duration::from_millis(3))).collect();
        assert_eq!(batch.len(), 2);
        assert_eq!(gate.deferred_len(), 2);

        // The next update reports two more: they line up behind the two left.
        push_all(&mut gate, &[exited(5), entered(6)]);
        assert_eq!(gate.deferred_len(), 4);
        let batch: Vec<_> = gate.batch(None).map(|event| block_of(&event)).collect();
        assert_eq!(batch, [3, 4, 5, 6]);
        assert_eq!(gate.deferred_len(), 0);
    }

    #[test]
    fn a_budget_spent_to_its_end_is_spent() {
        // The batch begins at 0 and the next is asked for at exactly 2 ms.
        let mut gate = stepped_gate(Duration::from_millis(2));
        push_all(&mut gate, &[entered(1), entered(2)]);

        let batch: Vec<_> = gate.batch(Some(Duration::from_millis(2))).collect();
        assert_eq!(batch.len(), 1);
        assert_eq!(gate.deferred_len(), 1);
    }

    #[test]
    fn topology_waits_for_child_uploads_and_previous_lifetimes() {
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[exited(1), entered(1), entered(2), topology(8), exited(3)],
        );
        assert!(gate.push(loaded(4)).is_some());
        // One event per tick. The old exit cannot erase the new activation,
        // and the parent stays active until both children have arrived.
        for expected in [exited(1), entered(1), entered(2), topology(8), exited(3)] {
            let mut batch = gate.batch(Some(Duration::ZERO));
            let event = batch.next().unwrap();
            assert_eq!(
                std::mem::discriminant(&event),
                std::mem::discriminant(&expected)
            );
            assert_eq!(block_of(&event), block_of(&expected));
            assert!(batch.next().is_none());
        }
    }

    #[test]
    fn an_edit_waits_for_its_topology_and_then_passes_unrelated_stream_events() {
        let mut gate = PublicationGate::new();
        let topology = topology_activating_visual(1);
        let VoxelTerrainEvent::MeshBlockUpdated(removed) = edited(1) else {
            unreachable!();
        };
        push_all(
            &mut gate,
            &[
                entered(8),
                topology,
                entered(9),
                edited(2),
                VoxelTerrainEvent::MeshBlockBecameEmpty(removed),
            ],
        );
        let batch: Vec<_> = gate.batch(None).map(|event| told_of(&event)).collect();
        assert_eq!(
            batch,
            [(2, true), (8, false), (-1, false), (1, true), (9, false)]
        );
    }

    #[test]
    fn an_edit_that_replaces_visual_geometry_can_show_before_its_topology() {
        let mut gate = PublicationGate::new();
        let topology = topology_activating_visual(1);
        let triangle = MeshArrays {
            vertices: vec![
                Vector3f::new(0.0, 0.0, 0.0),
                Vector3f::new(1.0, 0.0, 0.0),
                Vector3f::new(0.0, 1.0, 0.0),
            ],
            indices: vec![0, 1, 2],
            ..MeshArrays::default()
        };
        let mut mesh = upload_with_geometry(
            1,
            2,
            MesherOutput {
                surfaces: vec![Surface::new(SurfaceArrays::Transvoxel(triangle), 0)],
                ..MesherOutput::default()
            },
        );
        Arc::get_mut(&mut mesh).unwrap().set_edited_for_test();
        push_all(
            &mut gate,
            &[
                entered(8),
                topology,
                VoxelTerrainEvent::MeshBlockUpdated(mesh),
            ],
        );
        let batch: Vec<_> = gate.batch(None).map(|event| told_of(&event)).collect();
        assert_eq!(batch, [(1, true), (8, false), (-1, false)]);
    }

    #[test]
    fn a_cleared_gate_gives_nothing() {
        let mut gate = PublicationGate::new();
        push_all(&mut gate, &[entered(1), exited(2)]);
        gate.clear();
        assert_eq!(gate.deferred_len(), 0);
        assert!(gate.batch(None).next().is_none());
    }

    #[test]
    fn the_mesh_an_edit_asked_for_comes_ahead_of_the_stream() {
        // Blocks 1, 2, 4 and 5 come and go with the stream, and an edit
        // changed block 3 after them: its mesh is published first and the
        // others follow in their order.
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[entered(1), exited(2), edited(3), entered(4), updated(5)],
        );

        let batch: Vec<_> = gate.batch(None).map(|event| block_of(&event)).collect();
        assert_eq!(batch, [3, 1, 2, 4, 5]);
        assert_eq!(gate.deferred_len(), 0);
        assert!(gate.batch(None).next().is_none());
    }

    #[test]
    fn the_mesh_of_an_edit_passes_the_older_meshes_of_its_block_and_nothing_else_of_it() {
        // Block 1 left and an edit brought it back, and block 2 got a mesh of
        // the stream and one of an edit after it. The edit of block 1 waits
        // for the exit of its block, which it may not pass. The edit of
        // block 2 takes the place of the older mesh of its block, which the
        // scene drops when it comes after, and passes the exit of block 3.
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[exited(1), entered(2), edited(1), exited(3), edited(2)],
        );

        let batch: Vec<_> = gate.batch(None).map(|event| told_of(&event)).collect();
        assert_eq!(
            batch,
            [(1, false), (1, true), (2, true), (2, false), (3, false)]
        );
        assert_eq!(gate.deferred_len(), 0);
    }

    /// An upload of block `n` at `revision`, which an edit asked for when
    /// `edited`.
    fn upload_at(n: i32, revision: u64, edited: bool) -> Arc<MeshUploadSnapshot> {
        let mut mesh = upload(n, revision);
        if edited {
            Arc::get_mut(&mut mesh)
                .expect("an upload just made is owned once")
                .set_edited_for_test();
        }
        mesh
    }

    /// The mesh of block `n` of revision `revision`: entering with the block,
    /// or updating it.
    fn mesh_at(n: i32, revision: u64, entering: bool, edited: bool) -> VoxelTerrainEvent {
        let mesh = upload_at(n, revision, edited);
        if entering {
            VoxelTerrainEvent::MeshBlockEntered(mesh)
        } else {
            VoxelTerrainEvent::MeshBlockUpdated(mesh)
        }
    }

    /// Block `n` becoming empty at revision `revision`.
    fn emptied_at(n: i32, revision: u64, edited: bool) -> VoxelTerrainEvent {
        VoxelTerrainEvent::MeshBlockBecameEmpty(upload_at(n, revision, edited))
    }

    /// The block an event tells of, the revision of the mesh it shows where it
    /// shows one, and whether an edit asked for it.
    fn told_at(event: &VoxelTerrainEvent) -> (i32, Option<u64>, bool) {
        (
            block_of(event),
            shown_mesh_key(event).map(|key| key.revision),
            comes_of_an_edit(event),
        )
    }

    #[test]
    fn the_mesh_of_an_edit_takes_the_place_of_the_meshes_of_its_block_the_stream_had_waiting() {
        // The stream reported block 3 entering, and its mesh again, and both
        // wait behind other blocks; an edit changed block 3 after them. Its
        // mesh is published first, though the stream had the block reported
        // twice before: the scene drops an older mesh that comes after it.
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[
                entered(1),
                mesh_at(3, 2, true, false),
                entered(2),
                mesh_at(3, 5, false, false),
                mesh_at(3, 9, false, true),
                entered(4),
            ],
        );

        let batch: Vec<_> = gate.batch(None).map(|event| told_at(&event)).collect();
        assert_eq!(
            batch,
            [
                (3, Some(9), true),
                (1, Some(1), false),
                (3, Some(2), false),
                (2, Some(1), false),
                (3, Some(5), false),
                (4, Some(1), false),
            ]
        );
        assert_eq!(gate.deferred_len(), 0);
    }

    #[test]
    fn the_mesh_of_an_edit_passes_no_exit_of_its_block() {
        // Block 3 left and an edit brought it back: the exit comes first, and
        // the mesh of the edit goes ahead of the stream behind it.
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[
                exited(3),
                entered(1),
                mesh_at(3, 9, false, true),
                entered(2),
            ],
        );

        let batch: Vec<_> = gate.batch(None).map(|event| told_of(&event)).collect();
        assert_eq!(batch, [(3, false), (3, true), (1, false), (2, false)]);
        assert_eq!(gate.deferred_len(), 0);
    }

    #[test]
    fn the_mesh_of_an_edit_passes_no_mesh_of_its_block_that_is_not_older() {
        // The stream reported a mesh of block 3 of revision 10, and the mesh
        // an edit asked for is of revision 9, behind it: the edit does not
        // pass it.
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[
                mesh_at(3, 10, true, false),
                entered(1),
                mesh_at(3, 9, false, true),
                entered(2),
            ],
        );

        let batch: Vec<_> = gate.batch(None).map(|event| told_of(&event)).collect();
        assert_eq!(batch, [(3, false), (3, true), (1, false), (2, false)]);
        assert_eq!(gate.deferred_len(), 0);
    }

    #[test]
    fn a_block_an_edit_empties_passes_nothing_of_its_block() {
        // Block 3 entered, and an edit made it empty. Were the emptying to
        // come first, the scene would show the block after it as it entered.
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[
                mesh_at(3, 2, true, false),
                entered(1),
                emptied_at(3, 9, true),
                entered(2),
            ],
        );

        let batch: Vec<_> = gate.batch(None).map(|event| told_at(&event)).collect();
        assert_eq!(
            batch,
            [
                (3, Some(2), false),
                (3, None, true),
                (1, Some(1), false),
                (2, Some(1), false),
            ]
        );
        assert_eq!(gate.deferred_len(), 0);
    }

    #[test]
    fn what_an_appended_gate_counted_is_waited_here() {
        // A gate whose stream waited once, and one that waited twice in a
        // row while a batch of the first was out: appended, the stream waited
        // three times, two in a row, and the next batch says the same.
        let mut gate = stepped_gate(Duration::ZERO);
        push_all(&mut gate, &[edited(1), entered(2), entered(3)]);
        let batch: Vec<_> = gate
            .batch(Some(Duration::ZERO))
            .map(|event| block_of(&event))
            .collect();
        assert_eq!(batch, [1]);

        let mut newer = stepped_gate(Duration::ZERO);
        push_all(&mut newer, &[edited(4), entered(5)]);
        let batch: Vec<_> = newer
            .batch(Some(Duration::ZERO))
            .map(|event| block_of(&event))
            .collect();
        assert_eq!(batch, [4]);
        push_all(&mut newer, &[mesh_at(6, 1, false, true)]);
        let batch: Vec<_> = newer
            .batch(Some(Duration::ZERO))
            .map(|event| block_of(&event))
            .collect();
        assert_eq!(batch, [6]);
        assert_eq!(
            newer.stream_starvation(),
            StreamStarvation {
                updates: 2,
                longest_run: 2
            }
        );

        gate.append(&mut newer);
        assert_eq!(
            newer.stream_starvation(),
            StreamStarvation {
                updates: 0,
                longest_run: 0
            }
        );
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 3,
                longest_run: 2
            }
        );
        let batch: Vec<_> = gate.batch(None).map(|event| block_of(&event)).collect();
        assert_eq!(batch, [2, 3, 5]);
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 3,
                longest_run: 2
            }
        );
    }

    #[test]
    fn the_mesh_of_an_edit_is_what_a_budgeted_batch_begins_with() {
        // A zero budget gives one event a batch: the two edits come first,
        // each in its own batch, then the stream in its order.
        let mut gate = stepped_gate(Duration::ZERO);
        push_all(&mut gate, &[entered(1), entered(2), edited(3), edited(4)]);

        for expected in [3, 4, 1, 2] {
            let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
            assert_eq!(batch.len(), 1);
            assert_eq!(block_of(&batch[0]), expected);
        }
        assert_eq!(gate.deferred_len(), 0);
        assert!(gate.batch(Some(Duration::ZERO)).next().is_none());
    }

    #[test]
    fn the_budget_ends_a_batch_after_an_edit_as_after_any_event() {
        // Four milliseconds a reading: the batch begins at 0, gives the
        // edit, and asks for the next at 4 ms, past a budget of 3 ms.
        let mut gate = stepped_gate(Duration::from_millis(4));
        push_all(&mut gate, &[entered(1), entered(2), edited(3)]);

        let batch: Vec<_> = gate.batch(Some(Duration::from_millis(3))).collect();
        assert_eq!(batch.len(), 1);
        assert_eq!(block_of(&batch[0]), 3);
        assert_eq!(gate.deferred_len(), 2);
    }

    #[test]
    fn edits_keep_their_order_and_what_came_later_is_counted() {
        // The edits of blocks 1 and 4 are the first two of the queue however
        // the stream reported them.
        let mut gate = stepped_gate(Duration::from_millis(2));
        push_all(&mut gate, &[edited(1), entered(2), entered(3), edited(4)]);
        let batch: Vec<_> = gate
            .batch(Some(Duration::from_millis(3)))
            .map(|event| told_of(&event))
            .collect();
        assert_eq!(batch, [(1, true), (4, true)]);
        assert_eq!(gate.deferred_len(), 2);

        // An update reports two more while the batch is out, one of an edit:
        // that edit is counted with the gate, and passes what was left and
        // what came with it.
        let mut newer = PublicationGate::new();
        push_all(&mut newer, &[entered(5), edited(6)]);
        gate.append(&mut newer);
        assert_eq!(newer.deferred_len(), 0);
        assert_eq!(gate.deferred_len(), 4);

        let batch: Vec<_> = gate.batch(None).map(|event| block_of(&event)).collect();
        assert_eq!(batch, [6, 2, 3, 5]);
        assert_eq!(gate.deferred_len(), 0);
    }

    #[test]
    fn a_cleared_gate_forgets_its_edits() {
        let mut gate = PublicationGate::new();
        push_all(&mut gate, &[edited(1), exited(2)]);
        gate.clear();
        assert_eq!(gate.deferred_len(), 0);
        assert!(gate.batch(None).next().is_none());

        push_all(&mut gate, &[entered(3)]);
        let batch: Vec<_> = gate.batch(None).map(|event| block_of(&event)).collect();
        assert_eq!(batch, [3]);
    }

    #[test]
    fn what_came_while_a_batch_was_out_lines_up_behind_what_is_left() {
        // A gate gave two of four, and holds the two left. Another took what
        // an update reported meanwhile.
        let mut gate = stepped_gate(Duration::from_millis(2));
        push_all(&mut gate, &[entered(1), exited(2), updated(3), entered(4)]);
        let batch: Vec<_> = gate.batch(Some(Duration::from_millis(3))).collect();
        assert_eq!(batch.len(), 2);

        let mut newer = PublicationGate::new();
        push_all(&mut newer, &[exited(5), entered(6)]);
        gate.append(&mut newer);
        assert_eq!(newer.deferred_len(), 0);
        assert_eq!(gate.deferred_len(), 4);

        let batch: Vec<_> = gate.batch(None).map(|event| block_of(&event)).collect();
        assert_eq!(batch, [3, 4, 5, 6]);
    }

    /// The pace the budget cannot keep up with: an edit in every update under
    /// a budget of one event. Every edit comes out in the update that
    /// reported it, however long this goes on, and the stream waits for as
    /// long: none of its events comes out, and each update counts as one the
    /// stream waited, all in one run.
    #[test]
    fn edits_in_every_update_never_wait_and_the_stream_waits_for_them() {
        let mut gate = stepped_gate(Duration::ZERO);
        push_all(&mut gate, &[entered(100)]);
        for update in 0..50i32 {
            push_all(&mut gate, &[edited(update), entered(200 + update)]);
            let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
            assert_eq!(batch.len(), 1);
            assert_eq!(told_of(&batch[0]), (update, true), "update {update}");
            assert_eq!(
                gate.stream_starvation(),
                StreamStarvation {
                    updates: update as usize + 1,
                    longest_run: update as usize + 1
                },
                "after update {update}"
            );
        }
        // The 51 events of the stream of the 51 updates, none published.
        assert_eq!(gate.deferred_len(), 51);

        // The budget gone: what waits comes in its order, and is none of
        // what the stream waited.
        let batch: Vec<_> = gate.batch(None).map(|event| block_of(&event)).collect();
        let expected: Vec<i32> = std::iter::once(100).chain(200..250).collect();
        assert_eq!(batch, expected);
        assert_eq!(gate.deferred_len(), 0);
        assert!(gate.batch(None).next().is_none());
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 50,
                longest_run: 50
            }
        );
    }

    /// The gate counts how long the stream waited: the batches that gave it
    /// nothing while one of its events waited, and the longest run of them.
    #[test]
    fn the_gate_counts_the_batches_the_stream_waited() {
        // Nothing waits, then only edits: the stream never waited.
        let mut gate = stepped_gate(Duration::ZERO);
        assert_eq!(gate.stream_starvation(), StreamStarvation::default());
        push_all(&mut gate, &[edited(1), edited(2)]);
        for _ in 0..2 {
            let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
            assert_eq!(batch.len(), 1);
        }
        assert_eq!(gate.stream_starvation(), StreamStarvation::default());

        // Two edits ahead of the stream, one event a batch: two batches give
        // the stream nothing while its event waits, and the third gives it.
        push_all(&mut gate, &[edited(3), edited(4), entered(5)]);
        let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
        assert_eq!(batch.len(), 1);
        // The run that goes on counts as the longest one.
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 1,
                longest_run: 1
            }
        );
        let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
        assert_eq!(batch.len(), 1);
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 2,
                longest_run: 2
            }
        );
        let batch: Vec<_> = gate
            .batch(Some(Duration::ZERO))
            .map(|event| block_of(&event))
            .collect();
        assert_eq!(batch, [5]);
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 2,
                longest_run: 2
            }
        );

        // A longer run, then the stream: the counts keep the first run.
        push_all(
            &mut gate,
            &[edited(6), edited(7), edited(8), edited(9), entered(10)],
        );
        for n in 6..=9 {
            let batch: Vec<_> = gate
                .batch(Some(Duration::ZERO))
                .map(|event| block_of(&event))
                .collect();
            assert_eq!(batch, [n]);
        }
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 6,
                longest_run: 4
            }
        );
        // One more batch without the stream, the sixth of this run.
        push_all(&mut gate, &[edited(11)]);
        let batch: Vec<_> = gate
            .batch(Some(Duration::ZERO))
            .map(|event| block_of(&event))
            .collect();
        assert_eq!(batch, [11]);
        let batch: Vec<_> = gate
            .batch(Some(Duration::ZERO))
            .map(|event| block_of(&event))
            .collect();
        assert_eq!(batch, [10]);
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 7,
                longest_run: 5
            }
        );
        // The run is over: the stream goes on, and nothing is counted.
        push_all(&mut gate, &[entered(12), entered(13)]);
        for n in [12, 13] {
            let batch: Vec<_> = gate
                .batch(Some(Duration::ZERO))
                .map(|event| block_of(&event))
                .collect();
            assert_eq!(batch, [n]);
        }
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 7,
                longest_run: 5
            }
        );
    }

    /// A cleared gate ends the run that goes on, so that the batches without
    /// the stream after it are a run of their own, and keeps what the stream
    /// waited.
    #[test]
    fn a_cleared_gate_ends_the_run_and_keeps_what_the_stream_waited() {
        let mut gate = stepped_gate(Duration::ZERO);
        push_all(&mut gate, &[entered(8)]);
        for n in 1..=7 {
            push_all(&mut gate, &[edited(n)]);
            let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
            assert_eq!(batch.len(), 1);
        }
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 7,
                longest_run: 7
            }
        );
        gate.clear();

        // One batch more without the stream: it counts, as the first of a
        // new run, and the edit goes ahead of the stream as before.
        push_all(&mut gate, &[edited(9), entered(10)]);
        let batch: Vec<_> = gate
            .batch(Some(Duration::ZERO))
            .map(|event| told_of(&event))
            .collect();
        assert_eq!(batch, [(9, true)]);
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 8,
                longest_run: 7
            }
        );
        let batch: Vec<_> = gate.batch(None).map(|event| told_of(&event)).collect();
        assert_eq!(batch, [(10, false)]);
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 8,
                longest_run: 7
            }
        );
    }

    /// Four edits and eight of the stream in every update, under a budget of
    /// eight events. The budget leaves the stream four events, so every mesh
    /// of an edit is published in the update it was reported in, however long
    /// this goes on, and the stream has the oldest four of what waits.
    #[test]
    fn no_edit_waits_while_the_budget_leaves_the_stream_an_event() {
        // One millisecond a reading and a budget of 8 ms give eight events.
        let mut gate = stepped_gate(Duration::from_millis(1));
        let mut reported_stream = 0;
        for update in 0..200i32 {
            let edits: Vec<_> = (0..4).map(|n| edited(4 * update + n)).collect();
            let stream: Vec<_> = (0..8)
                .map(|_| {
                    reported_stream += 1;
                    entered(1000 + reported_stream)
                })
                .collect();
            push_all(&mut gate, &edits);
            push_all(&mut gate, &stream);
            let batch: Vec<_> = gate
                .batch(Some(Duration::from_millis(8)))
                .map(|event| told_of(&event))
                .collect();
            assert_eq!(batch.len(), 8, "update {update}");
            assert_eq!(
                &batch[..4],
                &[
                    (4 * update, true),
                    (4 * update + 1, true),
                    (4 * update + 2, true),
                    (4 * update + 3, true)
                ],
                "the four edits of update {update} come out in it"
            );
            assert_eq!(
                &batch[4..],
                &[
                    (1001 + 4 * update, false),
                    (1002 + 4 * update, false),
                    (1003 + 4 * update, false),
                    (1004 + 4 * update, false)
                ],
                "the oldest four of the stream come out in update {update}"
            );
        }
        // The 1600 stream events reported less the 800 published, and the
        // stream waited for none of them.
        assert_eq!(gate.deferred_len(), 800);
        assert_eq!(gate.stream_starvation(), StreamStarvation::default());
    }

    /// What comes out for `updates` that report `edits` meshes of edits and
    /// `stream` of the stream, under a budget of `events`: the update each
    /// event came out in, with its block and whether it is the mesh of an
    /// edit. From the gate with `the_gate`, and otherwise from a queue that
    /// gives every mesh of an edit the first place and keeps the rest in its
    /// order. The blocks of the stream are apart from those of the edits, so
    /// that no edit waits for an event of its own block.
    fn published(
        updates: i32,
        edits: i32,
        stream: i32,
        events: u64,
        the_gate: bool,
    ) -> Vec<(usize, i32, bool)> {
        let mut reported_stream = 0;
        let mut make_report = |update: i32| -> Vec<VoxelTerrainEvent> {
            let mut report: Vec<_> = (0..edits).map(|n| edited(update * edits + n)).collect();
            for _ in 0..stream {
                reported_stream += 1;
                report.push(entered(100_000 + reported_stream));
            }
            report
        };
        let mut out = Vec::new();
        if the_gate {
            // One millisecond a reading: a budget of `events` ms fits as many.
            let mut gate = stepped_gate(Duration::from_millis(1));
            for update in 0..updates {
                let report = make_report(update);
                push_all(&mut gate, &report);
                out.extend(
                    gate.batch(Some(Duration::from_millis(events)))
                        .map(|event| {
                            let (block, edit) = told_of(&event);
                            (update as usize, block, edit)
                        }),
                );
            }
            return out;
        }
        // Every mesh of an edit first, in its order, then the front of the
        // queue, as many as `events`.
        let mut queue = VecDeque::new();
        for update in 0..updates {
            queue.extend(make_report(update));
            for _ in 0..events {
                let next = queue.iter().position(comes_of_an_edit).unwrap_or(0);
                if let Some(event) = queue.remove(next) {
                    let (block, edit) = told_of(&event);
                    out.push((update as usize, block, edit));
                }
            }
        }
        out
    }

    /// How long each mesh of an edit waited, in updates, and how many events
    /// of the stream came out, of what `published` gives.
    fn waits_and_stream(out: &[(usize, i32, bool)], edits: i32) -> (Vec<i32>, usize) {
        let waits = out
            .iter()
            .filter(|(_, _, edit)| *edit)
            .map(|&(update, block, _)| update as i32 - block / edits)
            .collect();
        let stream = out.iter().filter(|(_, _, edit)| !*edit).count();
        (waits, stream)
    }

    /// What the stream waited on `updates` that report `edits` meshes of
    /// edits and `stream` of the stream, under a budget of `events`.
    fn published_starvation(
        updates: i32,
        edits: i32,
        stream: i32,
        events: u64,
    ) -> StreamStarvation {
        let mut reported_stream = 0;
        let mut gate = stepped_gate(Duration::from_millis(1));
        for update in 0..updates {
            let mut report: Vec<_> = (0..edits).map(|n| edited(update * edits + n)).collect();
            for _ in 0..stream {
                reported_stream += 1;
                report.push(entered(100_000 + reported_stream));
            }
            push_all(&mut gate, &report);
            gate.batch(Some(Duration::from_millis(events)))
                .for_each(|_| ());
        }
        gate.stream_starvation()
    }

    /// Whether each mesh of an edit came out in the update the budget gives
    /// it: the `n`th of the edits in all comes out in update `n / events`,
    /// as long as every update reports at least `events` of them.
    fn each_edit_comes_out_in_its_update(out: &[(usize, i32, bool)], edits: i32, events: u64) {
        for &(update, block, edit) in out {
            if edit {
                assert_eq!(
                    update,
                    (block / events as i32) as usize,
                    "the mesh of edit {block}, reported in update {}, came out in update {update}",
                    block / edits
                );
            }
        }
    }

    /// Edits fill the budget: as many an update as it fits, and some of the
    /// stream behind them. No mesh of an edit waits for the stream, and each
    /// comes out in the update that reported it, however long this goes on.
    /// The stream waits as long as they do: none of its events comes out,
    /// and each update counts as one the stream waited, all in one run.
    #[test]
    fn edits_that_fill_the_budget_wait_for_no_event_of_the_stream() {
        // One millisecond a reading: a budget of `events` ms fits as many.
        for (edits, stream, events) in [(1, 1, 1), (2, 2, 2), (4, 4, 4), (8, 8, 8), (8, 1, 8)] {
            let out = published(400, edits, stream, events, true);
            assert_eq!(
                out,
                published(400, edits, stream, events, false),
                "{edits} edits and {stream} of the stream an update under {events}: the order of the queue"
            );
            each_edit_comes_out_in_its_update(&out, edits, events);
            let (waits, stream_out) = waits_and_stream(&out, edits);
            assert_eq!(
                waits.iter().max(),
                Some(&0),
                "{edits} edits an update under {events}: the longest an edit waited, in updates"
            );
            assert_eq!(
                stream_out, 0,
                "{edits} edits an update under {events}: events of the stream"
            );
            assert_eq!(
                published_starvation(400, edits, stream, events),
                StreamStarvation {
                    updates: 400,
                    longest_run: 400
                },
                "{edits} edits an update under {events}: what the stream waited"
            );
        }

        // The same edits where the budget leaves the stream room: no edit
        // waits, the stream has four events an update, and it waited for none.
        for (edits, stream, events) in [(8, 8, 12), (4, 8, 8)] {
            let out = published(400, edits, stream, events, true);
            assert_eq!(
                out,
                published(400, edits, stream, events, false),
                "{edits} edits and {stream} of the stream an update under {events}: the order of the queue"
            );
            for &(update, block, edit) in &out {
                if edit {
                    assert_eq!(update as i32, block / edits, "the mesh of edit {block}");
                }
            }
            let (waits, stream_out) = waits_and_stream(&out, edits);
            assert_eq!(waits.iter().max(), Some(&0));
            assert_eq!(stream_out, 400 * (events as usize - edits as usize));
            assert_eq!(
                published_starvation(400, edits, stream, events),
                StreamStarvation::default(),
                "{edits} edits and {stream} of the stream an update under {events}: what the stream waited"
            );
        }

        // However long the edits fill the budget, the stream waits for them:
        // over 6400 updates of one edit and one of the stream under one event
        // it gets nothing, and both counts are 6400.
        let (waits, stream_out) = waits_and_stream(&published(6400, 1, 1, 1, true), 1);
        assert_eq!(waits.iter().max(), Some(&0));
        assert_eq!(stream_out, 0);
        assert_eq!(
            published_starvation(6400, 1, 1, 1),
            StreamStarvation {
                updates: 6400,
                longest_run: 6400
            }
        );
    }

    /// More meshes of edits an update than the budget fits. They wait for one
    /// another, each no longer than the budget makes them: the oldest first,
    /// as many an update as it fits, so that a stroke shows over as many
    /// updates as it has batches of meshes. The stream gets none of the
    /// budget, and each update counts as one the stream waited.
    #[test]
    fn more_edits_than_the_budget_fits_wait_as_the_budget_makes_them() {
        for (edits, stream, events) in [(2, 1, 1), (4, 4, 2), (3, 8, 2), (9, 4, 4)] {
            let out = published(200, edits, stream, events, true);
            assert_eq!(
                out,
                published(200, edits, stream, events, false),
                "{edits} edits and {stream} of the stream an update under {events}: the order of the queue"
            );
            each_edit_comes_out_in_its_update(&out, edits, events);
            let (waits, stream_out) = waits_and_stream(&out, edits);
            // The mesh that came out last is the `200 * events`th of the
            // `200 * edits`: the last update published it, in the update
            // the budget gives it, and how long it waited is what the
            // stroke of the last update waits at its end.
            assert_eq!(
                waits.last(),
                Some(&(199 - (200 * events as i32 - 1) / edits)),
                "{edits} edits an update under {events}: how long the mesh that came out last waited"
            );
            assert_eq!(
                stream_out, 0,
                "{edits} edits an update under {events}: events of the stream"
            );
            assert_eq!(
                published_starvation(200, edits, stream, events),
                StreamStarvation {
                    updates: 200,
                    longest_run: 200
                },
                "{edits} edits an update under {events}: what the stream waited"
            );
        }
    }

    /// A stroke of `blocks` meshes of edits behind three events of the stream
    /// that wait, under a budget of `events` an update: how many meshes of the
    /// stroke each update published, until the last of them, and how many
    /// events of the stream in all.
    fn stroke(blocks: i32, events: u64) -> (Vec<usize>, usize) {
        // One millisecond a reading: a budget of `events` ms fits as many.
        let mut gate = stepped_gate(Duration::from_millis(1));
        let stream: Vec<_> = (0..3).map(|n| entered(1000 + n)).collect();
        push_all(&mut gate, &stream);
        let edits: Vec<_> = (0..blocks).map(edited).collect();
        push_all(&mut gate, &edits);
        let mut per_update = Vec::new();
        let (mut meshes, mut stream_published) = (0, 0);
        while meshes < blocks as usize {
            let batch: Vec<_> = gate
                .batch(Some(Duration::from_millis(events)))
                .map(|event| comes_of_an_edit(&event))
                .collect();
            assert!(!batch.is_empty());
            let shown = batch.iter().filter(|edit| **edit).count();
            meshes += shown;
            stream_published += batch.len() - shown;
            per_update.push(shown);
        }
        (per_update, stream_published)
    }

    /// A stroke shows as many of its meshes as the budget fits in an update,
    /// and takes as many updates as it has batches of them, however long it
    /// is: the meshes of a stroke are not left behind for the stream, which
    /// no one waits for and comes behind it, in what the last meshes of the
    /// stroke leave of the budget.
    #[test]
    fn a_stroke_shows_as_many_of_its_meshes_as_the_budget_fits() {
        assert_eq!(stroke(8, 8), (vec![8], 0));
        assert_eq!(stroke(27, 8), (vec![8, 8, 8, 3], 3));
        assert_eq!(stroke(8, 4), (vec![4, 4], 0));
        assert_eq!(stroke(27, 4), (vec![4, 4, 4, 4, 4, 4, 3], 1));
        assert_eq!(stroke(8, 2), (vec![2, 2, 2, 2], 0));
        assert_eq!(stroke(14, 2), (vec![2; 7], 0));
        assert_eq!(
            stroke(27, 2),
            ((0..13).map(|_| 2).chain([1]).collect::<Vec<_>>(), 1)
        );
        assert_eq!(stroke(64, 1), (vec![1; 64], 0));
    }

    /// The stream stands as long as the edits fill the budget, however many
    /// batches go by, and goes on in the update after the last of them: no
    /// batch begins with the front of the queue while a mesh an edit asked
    /// for waits.
    #[test]
    fn the_stream_goes_on_right_after_the_edits() {
        let mut gate = stepped_gate(Duration::ZERO);
        push_all(&mut gate, &[entered(500)]);
        for n in 1..=30 {
            push_all(&mut gate, &[edited(n)]);
            let batch: Vec<_> = gate
                .batch(Some(Duration::ZERO))
                .map(|event| told_of(&event))
                .collect();
            assert_eq!(batch, [(n, true)], "batch {n}");
        }
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 30,
                longest_run: 30
            }
        );
        // The update after reports no edit: the stream has its event, and
        // the run is over.
        let batch: Vec<_> = gate
            .batch(Some(Duration::ZERO))
            .map(|event| told_of(&event))
            .collect();
        assert_eq!(batch, [(500, false)]);
        assert_eq!(gate.deferred_len(), 0);
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 30,
                longest_run: 30
            }
        );
    }

    /// An edit in every other update, under a budget of one event: the stream
    /// has the updates between, and every edit is published in the update
    /// it was reported in.
    #[test]
    fn an_edit_in_every_other_update_is_published_in_its_update() {
        // Every update reports one of the stream, and every other an edit
        // after it, of a block apart from those of the stream. A zero budget
        // gives one event a batch.
        let mut gate = stepped_gate(Duration::ZERO);
        let mut last_stream = 100;
        for update in 0..400i32 {
            push_all(&mut gate, &[entered(200 + update)]);
            let reports_edit = update % 2 == 0;
            if reports_edit {
                push_all(&mut gate, &[edited(100_000 + update)]);
            }
            let batch: Vec<_> = gate.batch(Some(Duration::ZERO)).collect();
            assert_eq!(batch.len(), 1);
            let (block, edit) = told_of(&batch[0]);
            if reports_edit {
                assert_eq!(
                    (block, edit),
                    (100_000 + update, true),
                    "the edit of update {update}"
                );
            } else {
                assert!(!edit, "update {update} gives the stream its event");
                assert!(block > last_stream, "the oldest of the stream comes first");
                last_stream = block;
            }
        }
        // The 200 edits are published, and 200 of the 400 stream events.
        assert_eq!(gate.deferred_len(), 200);
        // The 200 updates that gave the stream an edit and nothing else count
        // as ones it waited, each the only one of its run.
        assert_eq!(
            gate.stream_starvation(),
            StreamStarvation {
                updates: 200,
                longest_run: 1
            }
        );
        let batch: Vec<_> = gate.batch(None).map(|event| told_of(&event)).collect();
        assert_eq!(batch.len(), 200);
        assert!(batch.iter().all(|(_, edited)| !*edited));
        assert_eq!(gate.deferred_len(), 0);
    }

    /// The gate against the order of a queue that gives every mesh of an
    /// edit the first place, on random queues under random budgets: no event
    /// of the stream passes another, no event passes one of its block that
    /// came before it but the mesh of an edit an older mesh of its block, no
    /// mesh of an edit passes another, a mesh of an edit waits for no event
    /// of the stream unless the exit of its block waits before it, and the
    /// gate counts what waits and what the stream waited.
    #[test]
    fn random_queues_keep_the_order_and_the_edits_ahead_of_the_stream() {
        /// What waits: `kind` is 0 an entrance, 1 an update, 2 an exit and 3
        /// the mesh of an edit.
        struct Waiting {
            block: i32,
            kind: u8,
            came: u64,
        }
        let mut x: u32 = 0x1234_5678;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x
        };
        let is_edit_of = |event: &VoxelTerrainEvent, came: u64| match event {
            VoxelTerrainEvent::MeshBlockEntered(mesh)
            | VoxelTerrainEvent::MeshBlockUpdated(mesh)
            | VoxelTerrainEvent::MeshBlockBecameEmpty(mesh) => mesh.key().revision == came,
            _ => false,
        };

        // One millisecond a reading: a budget of 3 ms gives three events.
        let mut gate = stepped_gate(Duration::from_millis(1));
        let mut waiting = VecDeque::<Waiting>::new();
        let mut model = StreamStarvation::default();
        let mut without_stream = 0;
        let mut came: u64 = 0;
        for update in 0..1000 {
            // An update reports nothing to six events, an edit as often as
            // the three kinds of the stream together. The first forty draw:
            // an edit of one of the blocks 0 to 4 in each, with another event
            // of the blocks 5 to 9 after it, under a budget of one event.
            let drawing = update < 40;
            let reported = if drawing { 2 } else { next() % 7 };
            for first in 0..reported {
                let n = if drawing {
                    if first == 0 {
                        (next() % 5) as i32
                    } else {
                        5 + (next() % 5) as i32
                    }
                } else {
                    (next() % 5) as i32
                };
                let kind = if drawing && first == 0 {
                    3
                } else {
                    match next() % 5 {
                        0 => 0,
                        1 => 1,
                        2 => 2,
                        _ => 3,
                    }
                };
                let event = if kind == 2 {
                    exited(n)
                } else {
                    let mut mesh = upload(n, came);
                    if kind == 3 {
                        Arc::get_mut(&mut mesh)
                            .expect("an upload just made is owned once")
                            .set_edited_for_test();
                    }
                    if kind == 0 {
                        VoxelTerrainEvent::MeshBlockEntered(mesh)
                    } else {
                        VoxelTerrainEvent::MeshBlockUpdated(mesh)
                    }
                };
                assert!(gate.push(event).is_none());
                waiting.push_back(Waiting {
                    block: n,
                    kind,
                    came,
                });
                came += 1;
            }
            // The queue as the batch begins, in its order.
            let before: Vec<(u8, i32, u64)> = waiting
                .iter()
                .map(|waiting| (waiting.kind, waiting.block, waiting.came))
                .collect();
            let stream_waits = before.iter().any(|(kind, _, _)| *kind != 3);
            // A batch that finds an event of the stream waiting counts as one
            // without it until it gives one.
            if stream_waits {
                without_stream += 1;
                model.updates += 1;
            } else {
                model.longest_run = model.longest_run.max(without_stream);
                without_stream = 0;
            }
            // A batch of one event while drawing, and in three of five after.
            let budget = if drawing {
                Some(Duration::ZERO)
            } else {
                match next() % 5 {
                    0..=2 => Some(Duration::ZERO),
                    3 => Some(Duration::from_millis(3)),
                    _ => None,
                }
            };
            // What came out, with whether it is the mesh of an edit.
            let mut out: Vec<(u64, bool)> = Vec::new();
            for event in gate.batch(budget) {
                let block = block_of(&event);
                let edit = comes_of_an_edit(&event);
                let exit = matches!(event, VoxelTerrainEvent::MeshBlockExited(_));
                let index = waiting
                    .iter()
                    .position(|waiting| {
                        waiting.block == block
                            && (waiting.kind == 2) == exit
                            && (exit || is_edit_of(&event, waiting.came))
                    })
                    .expect("what comes out waited");
                let taken = waiting.remove(index).expect("found above");
                out.push((taken.came, edit));
                // Nothing that came before keeps waiting behind it: of the
                // stream among the stream, of an edit among the edits, and of
                // a block among its events, which only the mesh of an edit
                // leaves behind it, being an older mesh of the block.
                for other in &waiting {
                    let older_mesh_of_its_block =
                        edit && other.kind != 2 && other.came < taken.came;
                    assert!(
                        other.block != taken.block
                            || other.came > taken.came
                            || older_mesh_of_its_block,
                        "the event of block {} that came at {} waits behind the one that came at {}",
                        taken.block,
                        other.came,
                        taken.came
                    );
                    assert!(
                        other.came > taken.came || (edit && other.kind != 3),
                        "the {} event that came at {} waits behind the {} event that came at {}",
                        if other.kind == 3 { "edit" } else { "stream" },
                        other.came,
                        if edit { "edit" } else { "stream" },
                        taken.came
                    );
                }
            }
            // The first event of the stream ends the run; the batch is none
            // of it.
            if out.iter().any(|(_, edit)| !edit) {
                assert!(stream_waits && without_stream > 0);
                model.updates -= 1;
                without_stream -= 1;
                model.longest_run = model.longest_run.max(without_stream);
                without_stream = 0;
            }
            model.longest_run = model.longest_run.max(without_stream);
            assert_eq!(
                gate.stream_starvation(),
                model,
                "what the gate counts the stream waited, after update {update}"
            );
            assert!(
                gate.edited == waiting.iter().filter(|waiting| waiting.kind == 3).count(),
                "the gate miscounts the meshes of edits that wait"
            );
            assert!(!out.is_empty() || waiting.is_empty());
            let first_stream = out.iter().position(|(_, edit)| !edit);
            let out_before = |position: usize| out[..position].iter().map(|(came, _)| *came);
            if let Some(position) = first_stream {
                let first = out[position].0;
                // The meshes of edits go first: no mesh of an edit that came
                // after the first event of the stream waits behind it, unless
                // the exit of its block waits before it, which it must not
                // pass. The older meshes of its block it passes.
                let first_waiting = before
                    .iter()
                    .filter(|&&(kind, _, came)| kind == 3 && came > first)
                    .map(|&(_, _, came)| came)
                    .find(|came| !out_before(position).any(|out| out == *came));
                if let Some(came) = first_waiting {
                    let &(_, block, _) = before
                        .iter()
                        .find(|&&(_, _, other)| other == came)
                        .expect("it waited at the start of the batch");
                    assert!(
                        before.iter().any(
                            |&(kind, other_block, other)| {
                                kind == 2
                                    && other_block == block
                                    && other < came
                                    && !out_before(position).any(|out| out == other)
                            },
                        ),
                        "the edit of block {block} that came at {came} waits behind the stream event that came at {first} though the exit of its block does not wait before it"
                    );
                }
            }
        }
    }
}
