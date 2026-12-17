//! The time budget of what an update of a terrain publishes to a scene.
//!
//! An update reports its events in one [`Vec`] and the binding applies them:
//! a mesh costs an array mesh, a node and maybe a collider on the main thread,
//! and an update that brings hundreds of them takes tens of milliseconds.
//! [`PublicationGate`] stands between the report and the scene.
//!
//! Data and topology events pass at once: they come to a signal or to an entry
//! of bookkeeping. Mesh events wait in a queue, the oldest first, and a
//! [`batch`](PublicationGate::batch) hands out its front: the first event of a
//! batch always, so that the queue empties on any machine, and one more for as
//! long as the budget lasts. The time between two events is the publisher's,
//! spent applying the first. What the budget leaves stays in the queue, ahead
//! of what the next update reports, so the events of a block reach the scene
//! in the order the terrain reported them.
//!
//! The mesh of an edit is what a player made, and no one waits for what the
//! stream brings: a batch gives the first mesh an edit asked for ahead of the
//! others, which keep their order behind it. It does not pass an event of its
//! own block that waits before it, so that order holds.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::voxel_terrain_core::VoxelTerrainEvent;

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
            now: Instant::now,
        }
    }

    /// An event of an update. Data and topology pass at once and come back
    /// here; a mesh event joins the queue and comes back from [`Self::batch`].
    pub fn push(&mut self, event: VoxelTerrainEvent) -> Option<VoxelTerrainEvent> {
        let passes_at_once = !matches!(
            event,
            VoxelTerrainEvent::MeshBlockEntered(_)
                | VoxelTerrainEvent::MeshBlockUpdated(_)
                | VoxelTerrainEvent::MeshBlockBecameEmpty(_)
                | VoxelTerrainEvent::MeshBlockExited(_)
        );
        if passes_at_once {
            return Some(event);
        }
        if comes_of_an_edit(&event) {
            self.edited += 1;
        }
        self.deferred.push_back(event);
        None
    }

    /// The mesh events to publish now, the oldest first, and the first an
    /// edit asked for ahead of them. The first comes whatever the budget,
    /// and each next one while `budget` lasts from the one before it.
    /// `None` is no budget. What does not come waits.
    pub fn batch(&mut self, budget: Option<Duration>) -> Batch<'_> {
        let now = self.now;
        let until = budget.and_then(|budget| now().checked_add(budget));
        Batch {
            queue: &mut self.deferred,
            edited: &mut self.edited,
            until,
            given: 0,
            now,
        }
    }

    /// The mesh events still waiting.
    pub fn deferred_len(&self) -> usize {
        self.deferred.len()
    }

    /// Forgets what waits, for a scene that is gone.
    pub fn clear(&mut self) {
        self.deferred.clear();
        self.edited = 0;
    }

    /// Puts the events waiting in `newer` behind those waiting here, and
    /// leaves `newer` empty: for what an update reported while a batch was
    /// being given out of here.
    pub fn append(&mut self, newer: &mut Self) {
        self.deferred.append(&mut newer.deferred);
        self.edited += newer.edited;
        newer.edited = 0;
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
fn block_of_event(event: &VoxelTerrainEvent) -> Option<crate::meshers::MeshBlockLocation> {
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

/// What one call of [`PublicationGate::batch`] gives out. See there.
#[derive(Debug)]
pub struct Batch<'a> {
    queue: &'a mut VecDeque<VoxelTerrainEvent>,
    /// How many in the queue an edit asked for, of the gate.
    edited: &'a mut usize,
    /// When the budget is spent.
    until: Option<Instant>,
    given: usize,
    now: fn() -> Instant,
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
    /// The front, or the first mesh an edit asked for when no event before
    /// it tells of the same block: its events keep the order the terrain
    /// reported them in, whatever asks for the mesh. `None` is an empty
    /// queue.
    fn take_next(&mut self) -> Option<VoxelTerrainEvent> {
        if *self.edited > 0 {
            let first_edit = self.queue.iter().position(comes_of_an_edit);
            if let Some(index) = first_edit {
                let block = self.queue.get(index).and_then(block_of_event);
                let block_waits = block.is_some_and(|block| {
                    self.queue
                        .iter()
                        .take(index)
                        .any(|event| block_of_event(event) == Some(block))
                });
                if block.is_some() && !block_waits {
                    *self.edited -= 1;
                    return self.queue.remove(index);
                }
            }
        }
        let event = self.queue.pop_front()?;
        if comes_of_an_edit(&event) {
            *self.edited -= 1;
        }
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::{Arc, OnceLock};

    use super::*;
    use crate::math::Vector3i;
    use crate::meshers::{
        BlockMeshOutput, MeshArraysPool, MeshBlockKey, MeshBlockLocation, MeshBuildFeatures,
        MeshUploadSnapshot, MesherOutput,
    };
    use crate::storage::BlockLocation;
    use crate::terrain::variable_lod_coverage::RenderTopologyBatch;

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
            MesherOutput::default(),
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
    fn data_and_topology_events_pass_at_once() {
        let mut gate = PublicationGate::new();

        for event in [loaded(1), topology(7)] {
            let passed = gate.push(event.clone());
            assert!(passed.is_some(), "{event:?} passes at once");
            assert_eq!(gate.deferred_len(), 0);
        }

        // A mesh event between them waits and does not hold the others.
        assert!(gate.push(entered(1)).is_none());
        let passed = gate.push(topology(8));
        assert!(
            matches!(passed, Some(VoxelTerrainEvent::RenderTopologyChanged(batch)) if batch.revision == 8)
        );
        assert_eq!(gate.deferred_len(), 1);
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
    fn an_edit_does_not_pass_an_event_of_its_own_block() {
        // Block 1 left and an edit brought it back, and block 2 got a mesh
        // of the stream and one of an edit after it. The edits of both wait
        // for what the terrain reported of their block first, and the second
        // still passes the exit of block 3.
        let mut gate = PublicationGate::new();
        push_all(
            &mut gate,
            &[exited(1), entered(2), edited(1), exited(3), edited(2)],
        );

        let batch: Vec<_> = gate.batch(None).map(|event| told_of(&event)).collect();
        assert_eq!(
            batch,
            [(1, false), (1, true), (2, false), (2, true), (3, false)]
        );
        assert_eq!(gate.deferred_len(), 0);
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
}
