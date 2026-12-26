//! Minimal threaded task runner.
//!
//! Ported from `util/tasks/threaded_task_runner.{h,cpp}`. This implementation
//! keeps the core engine contract needed by stream tasks: priority picking,
//! serial-task gating, postponed requeueing, cooperative cancellation,
//! completed-task draining and idle waiting. Every runner alive reports what
//! it does to [`runners_stats`], for the engine. A runner also sums where the
//! time of its threads goes — waiting for work, dispatching, and inside tasks —
//! and watches the most its queue held at once, while the times are on, see
//! [`ThreadedTaskRunner::set_times_enabled`].

use super::{
    CompletedTask, ScheduledTask, TaskCompletionStatus, TaskLane, TaskPanicPhase, TaskPriority,
    TaskRunStatus, ThreadedTaskContext,
};
use std::cmp::Reverse;
use std::collections::TryReserveError;
use std::collections::VecDeque;
use std::error::Error;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// The name a task that meshes gives itself.
const MESHING_TASK_NAME: &str = "MeshBlockTask";
/// The names the tasks that load or save give themselves.
const STREAMING_TASK_NAMES: [&str; 4] = [
    "LoadBlockData",
    "LoadBlockForTerrain",
    "SaveBlockData",
    "FlushVoxelStream",
];

/// The name a task gives itself, never empty: `<unnamed>` when telling it
/// panics or it has none, so that telling it apart from a task that did not
/// run. Asked once per run, never on the paths that pick a task.
fn task_name(task: &ScheduledTask) -> &'static str {
    let name = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| task.task().debug_name()))
        .unwrap_or("");
    if name.is_empty() {
        "<unnamed>"
    } else {
        name
    }
}

/// Default priority-recompute period. Matches the C++ runner
/// (`_priority_update_period_ms = 32`): cached priorities and cancellation
/// drains for already queued tasks run at most every 32 ms. New tasks get
/// their priorities before their first pick.
const DEFAULT_PRIORITY_UPDATE_PERIOD: Duration = Duration::from_millis(32);

/// Generic thread pool for owned [`ThreadedTask`] objects.
pub struct ThreadedTaskRunner {
    shared: Arc<Shared>,
    handles: Vec<JoinHandle<()>>,
}

pub(crate) struct PreparedTaskBatch {
    node: Box<StagedTaskBatchNode>,
    remaining_capacity: usize,
}

pub(crate) struct FilledPreparedTaskBatch {
    node: Box<StagedTaskBatchNode>,
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RunnerTaskObservablePhase {
    StagedUnready,
    StagedReady,
    Pending,
    Postponed,
    Refreshing,
    Running,
    Completed,
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunnerTaskObservable {
    pub(crate) task_ptr: usize,
    pub(crate) lane: TaskLane,
    pub(crate) phase: RunnerTaskObservablePhase,
}

#[derive(Debug)]
pub(crate) enum PreparedTaskBatchError {
    Capacity(TryReserveError),
    #[cfg(test)]
    Injected,
}

#[must_use = "dropping the wake token publishes its already-linked task batch"]
pub(crate) struct PreparedTaskWake<'runner> {
    has_tasks: bool,
    ready: Arc<AtomicBool>,
    shared: &'runner Shared,
    published: bool,
}

struct StagedTaskBatchNode {
    tasks: Vec<TaskItem>,
    ready: Arc<AtomicBool>,
    next: Option<Box<StagedTaskBatchNode>>,
}

impl PreparedTaskBatch {
    pub(crate) fn push_reserved(&mut self, task: ScheduledTask) -> Result<(), ScheduledTask> {
        if self.remaining_capacity == 0 {
            return Err(task);
        }
        self.node.tasks.push(TaskItem {
            task,
            cached_priority: TaskPriority::min(),
            sequence: 0,
        });
        self.remaining_capacity -= 1;
        Ok(())
    }

    pub(crate) const fn is_full(&self) -> bool {
        self.remaining_capacity == 0
    }

    pub(crate) fn try_into_filled(self) -> Result<FilledPreparedTaskBatch, Self> {
        if !self.is_full() {
            return Err(self);
        }
        Ok(FilledPreparedTaskBatch { node: self.node })
    }

    /// Fill the complete reserved suffix without another allocation.
    pub(crate) fn try_fill_exact(
        mut self,
        tasks: Vec<ScheduledTask>,
    ) -> Result<FilledPreparedTaskBatch, (Self, Vec<ScheduledTask>)> {
        if tasks.len() != self.remaining_capacity {
            return Err((self, tasks));
        }
        self.node
            .tasks
            .extend(tasks.into_iter().map(|task| TaskItem {
                task,
                cached_priority: TaskPriority::min(),
                sequence: 0,
            }));
        self.remaining_capacity = 0;
        Ok(FilledPreparedTaskBatch { node: self.node })
    }
}

impl FilledPreparedTaskBatch {
    /// Recovers every exact task from an unlinked batch in FIFO order.
    ///
    /// The iterator owns and reuses the batch's existing `Vec` allocation, so
    /// rollback can route the task owners into already-reserved destinations
    /// without allocating or changing their `Box` identities. Once a batch is
    /// linked this method is no longer available because linking consumes the
    /// typestate.
    pub(crate) fn into_scheduled_tasks(
        self,
    ) -> impl ExactSizeIterator<Item = ScheduledTask> + DoubleEndedIterator {
        let StagedTaskBatchNode { tasks, ready, next } = *self.node;
        drop(ready);
        drop(next);
        tasks.into_iter().map(|item| item.task)
    }
}

impl fmt::Display for PreparedTaskBatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Capacity(error) => write!(formatter, "prepared task batch capacity: {error}"),
            #[cfg(test)]
            Self::Injected => formatter.write_str("injected prepared task batch failure"),
        }
    }
}

impl Error for PreparedTaskBatchError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Capacity(error) => Some(error),
            #[cfg(test)]
            Self::Injected => None,
        }
    }
}

impl PreparedTaskWake<'_> {
    fn publish(&mut self) {
        if self.published {
            return;
        }
        self.ready.store(true, Ordering::Release);
        if self.has_tasks {
            self.shared.work.notify();
        }
        self.published = true;
    }

    pub(crate) fn wake(mut self) {
        self.publish();
    }
}

impl Drop for PreparedTaskWake<'_> {
    fn drop(&mut self) {
        // Once linked, a batch must eventually become runnable. Making the
        // token source-bound and wake-on-drop ensures a forgotten token
        // cannot strand shutdown.
        self.publish();
    }
}

impl ThreadedTaskRunner {
    pub const MAX_THREADS: usize = 128;

    pub fn new(thread_count: usize) -> Self {
        let mut runner = Self {
            shared: Arc::new(Shared::default()),
            handles: Vec::new(),
        };
        // Default throttle matches C++ (`_priority_update_period_ms = 32`).
        runner.shared.lock_state().priority_update_period = DEFAULT_PRIORITY_UPDATE_PERIOD;
        register_runner(&runner.shared);
        runner.set_thread_count(thread_count);
        runner
    }

    /// Sets how often cached priorities are recomputed and cancelled tasks
    /// drained, mirroring `ThreadedTaskRunner::set_priority_update_period`.
    /// Smaller periods make the runner more responsive to priority changes
    /// (e.g. a moving viewer); larger periods reduce per-task virtual
    /// dispatches under heavy queue pressure. Setting to `Duration::ZERO`
    /// disables throttling and recomputes before each pick.
    pub fn set_priority_update_period(&self, period: Duration) {
        self.shared.lock_state().priority_update_period = period;
    }

    /// Turns the sums of the threads on or off, see [`Self::times`]. Off, which
    /// a runner is until a terrain turns them on, no thread reads a clock for
    /// them, and the queue is not watched: the peak it watched is forgotten.
    /// A span of a thread that began while they were on is summed whole, one
    /// that began while they were off is not. A wait is the exception: it is
    /// summed only while they are on, so one that is open when they go off is
    /// cut there, and counts again from when they come back on.
    pub fn set_times_enabled(&self, enabled: bool) {
        let times = &self.shared.times;
        if times.enabled.swap(enabled, Ordering::Relaxed) == enabled {
            return;
        }
        let now = nanos_between(times.base, Instant::now());
        if enabled {
            times.on_at.store(now, Ordering::Relaxed);
        } else {
            times.queue_peak.store(0, Ordering::Relaxed);
            times.off_at.store(now, Ordering::Relaxed);
        }
    }

    /// The time the threads of the runner spent on each of three things, in
    /// microseconds, while the times were on: waiting for work; in the loop of
    /// a worker, outside the wait and outside a task, which is taking a task
    /// from the queue, refreshing priorities and accounting for a task that
    /// ended; and inside the tasks, of every kind. The three cover the life of
    /// a thread between them. A wait is counted as it grows: one still open
    /// when the sums are read counts up to then, so a wait belongs to the time
    /// it was spent in and not only to the task that ends it.
    pub fn times(&self) -> ThreadTimes {
        ThreadTimes::of(&self.shared.times)
    }

    /// The most tasks that waited in the queue of the runner at once since
    /// [`Self::reset_queue_peak`] was last called, which a terrain does as
    /// each of its updates begins: the peak of that update, told the same by
    /// every read of it. Counted while the times are on, see
    /// [`Self::set_times_enabled`].
    pub fn queue_peak(&self) -> usize {
        self.shared.times.queue_peak.load(Ordering::Relaxed)
    }

    /// Forgets the peak, see [`Self::queue_peak`].
    pub fn reset_queue_peak(&self) {
        self.shared.times.queue_peak.store(0, Ordering::Relaxed);
    }

    /// Sets how many threads pick tasks. Where more are wanted, they start
    /// at once. Where fewer are, the ones too many leave as soon as the task
    /// they run is over: no task is waited for, and for a while more than
    /// `count` can be busy. Matches upstream's runner, which resizes without
    /// waiting either.
    pub fn set_thread_count(&mut self, count: usize) {
        let count = count.min(Self::MAX_THREADS);
        self.join_finished_threads();

        // A departure, the desired count, and matching worker starts are
        // observed under the same lock, including by global idle waiters.
        let mut state = self.shared.lock_state();
        let live = self.shared.live_workers.load(Ordering::SeqCst);
        self.shared.thread_count.store(count, Ordering::SeqCst);
        if count == 0 {
            self.shared.cvar.notify_all();
        } else {
            state.stopping = false;
        }
        if count > live {
            self.handles.reserve(count - live);
            for _ in live..count {
                let shared = self.shared.clone();
                let index = shared.next_thread_index.fetch_add(1, Ordering::Relaxed) as u8;
                self.handles.push(thread::spawn(move || {
                    worker_loop(
                        LiveWorker {
                            shared,
                            counted: true,
                        },
                        index,
                    );
                }));
                // A successfully spawned worker cannot pick or leave before
                // it acquires the state lock.
                self.shared.live_workers.fetch_add(1, Ordering::SeqCst);
            }
        }
        drop(state);
        if count != live {
            self.shared.work.notify();
        }
    }

    /// Threads wanted: those that left count for none.
    pub fn thread_count(&self) -> usize {
        self.shared.thread_count.load(Ordering::SeqCst)
    }

    pub fn enqueue(&self, task: ScheduledTask) {
        let mut batch = self
            .try_prepare_enqueue(1)
            .expect("failed to allocate task ingress");
        if batch.push_reserved(task).is_err() {
            panic!("prepared single-task batch overfilled");
        }
        let filled = batch
            .try_into_filled()
            .unwrap_or_else(|_| panic!("prepared single-task batch is not full"));
        let wake = self.link_prepared_immediate(filled);
        wake.wake();
    }

    pub fn enqueue_many<I>(&self, tasks: I)
    where
        I: IntoIterator<Item = ScheduledTask>,
    {
        let tasks = tasks.into_iter().collect::<Vec<_>>();
        if tasks.is_empty() {
            return;
        }
        let mut batch = self
            .try_prepare_enqueue(tasks.len())
            .expect("failed to allocate task ingress");
        for task in tasks {
            if batch.push_reserved(task).is_err() {
                panic!("prepared multi-task batch overfilled");
            }
        }
        let filled = batch
            .try_into_filled()
            .unwrap_or_else(|_| panic!("prepared multi-task batch is not full"));
        let wake = self.link_prepared_immediate(filled);
        wake.wake();
    }

    pub(crate) fn try_prepare_enqueue(
        &self,
        count: usize,
    ) -> Result<PreparedTaskBatch, PreparedTaskBatchError> {
        #[cfg(test)]
        if self
            .shared
            .fail_next_prepared_batch_reservation
            .swap(false, Ordering::SeqCst)
        {
            return Err(PreparedTaskBatchError::Injected);
        }
        let mut tasks = Vec::new();
        tasks
            .try_reserve_exact(count)
            .map_err(PreparedTaskBatchError::Capacity)?;
        let ready = Arc::new(AtomicBool::new(false));
        Ok(PreparedTaskBatch {
            node: Box::new(StagedTaskBatchNode {
                tasks,
                ready,
                next: None,
            }),
            remaining_capacity: count,
        })
    }

    pub(crate) fn link_prepared(&mut self, batch: FilledPreparedTaskBatch) -> PreparedTaskWake<'_> {
        self.link_prepared_immediate(batch)
    }

    fn link_prepared_immediate(&self, mut batch: FilledPreparedTaskBatch) -> PreparedTaskWake<'_> {
        let has_tasks = !batch.node.tasks.is_empty();
        let ready = batch.node.ready.clone();
        if has_tasks {
            let count = batch.node.tasks.len();
            let mut incoming = self.shared.lock_incoming_batches();
            batch.node.next = incoming.take();
            *incoming = Some(batch.node);
            // Linked is waiting: staged until its wake, then queued.
            self.shared.times.queued(count);
        }
        PreparedTaskWake {
            has_tasks,
            ready,
            shared: self.shared.as_ref(),
            published: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn fail_next_prepared_batch_reservation_for_test(&self) {
        self.shared
            .fail_next_prepared_batch_reservation
            .store(true, Ordering::SeqCst);
    }

    /// Stable task-owner identities across every runner-owned observable
    /// phase. The accessor takes runner locks in worker order and never calls
    /// a task virtual method.
    #[cfg(test)]
    pub(crate) fn observable_tasks_for_test(&self) -> Vec<RunnerTaskObservable> {
        let state = self.shared.lock_state();
        let incoming = self.shared.lock_incoming_batches();
        let mut observables = Vec::new();
        let mut node = incoming.as_deref();
        while let Some(batch) = node {
            let phase = if batch.ready.load(Ordering::Acquire) {
                RunnerTaskObservablePhase::StagedReady
            } else {
                RunnerTaskObservablePhase::StagedUnready
            };
            observables.extend(
                batch
                    .tasks
                    .iter()
                    .map(|item| runner_task_observable(&item.task, phase)),
            );
            node = batch.next.as_deref();
        }
        observables.extend(
            state
                .tasks
                .iter()
                .map(|item| runner_task_observable(&item.task, RunnerTaskObservablePhase::Pending)),
        );
        observables.extend(
            state.spinning_tasks.iter().map(|item| {
                runner_task_observable(&item.task, RunnerTaskObservablePhase::Postponed)
            }),
        );
        observables.extend(state.refreshing_tasks_for_test.iter().copied());
        observables.extend(state.running_tasks_for_test.iter().copied());
        observables.extend(
            state
                .completed_tasks
                .iter()
                .map(|completed| RunnerTaskObservable {
                    task_ptr: completed.task() as *const dyn super::ThreadedTask as *const ()
                        as usize,
                    lane: completed.lane(),
                    phase: RunnerTaskObservablePhase::Completed,
                }),
        );
        observables
            .sort_unstable_by_key(|observable| (observable.phase as u8, observable.task_ptr));
        observables
    }

    pub fn wait_for_all_tasks(&self) {
        self.shared.wait_until_idle();
    }

    pub fn try_drain_completed_into(
        &mut self,
        destination: &mut VecDeque<CompletedTask>,
    ) -> Result<usize, TryReserveError> {
        let count = self.shared.lock_state().completed_tasks.len();
        destination.try_reserve(count)?;

        let mut state = self.shared.lock_state();
        let count = count.min(state.completed_tasks.len());
        destination.extend(state.completed_tasks.drain(..count));
        Ok(count)
    }

    /// Queued, postponed or running tasks. Completed-but-undrained tasks are
    /// not counted, matching the C++ debug remaining counter.
    pub fn remaining_task_count(&self) -> usize {
        self.unfinished_count(&self.shared.lock_state())
    }

    /// Terrain publication must include the completed queue. Read both counts
    /// under one state lock so a concurrent finish cannot fall between them.
    pub(crate) fn undrained_task_count(&self) -> usize {
        let state = self.shared.lock_state();
        self.unfinished_count(&state)
            .saturating_add(state.completed_tasks.len())
    }

    fn unfinished_count(&self, state: &RunnerState) -> usize {
        self.shared
            .incoming_task_count()
            .saturating_add(state.tasks.len())
            .saturating_add(state.spinning_tasks.len())
            .saturating_add(state.running_count)
            .saturating_add(state.refreshing_count)
    }

    /// Waits for the queued tasks, then stops the threads. A pool paused with
    /// `set_thread_count(0)` runs nothing more: what is still queued is
    /// dropped with the threads.
    pub fn shutdown(&mut self) {
        if self.handles.is_empty() {
            return;
        }
        self.wait_for_all_tasks();
        self.stop_threads();
    }

    fn stop_threads(&mut self) {
        {
            let mut state = self.shared.lock_state();
            self.shared.thread_count.store(0, Ordering::SeqCst);
            state.stopping = true;
            self.shared.cvar.notify_all();
        }
        self.shared.work.notify();

        for handle in self.handles.drain(..) {
            join_worker(handle);
        }
    }

    fn join_finished_threads(&mut self) {
        let mut index = self.handles.len();
        while index > 0 {
            index -= 1;
            if self.handles[index].is_finished() {
                join_worker(self.handles.swap_remove(index));
            }
        }
    }
}

fn join_worker(handle: JoinHandle<()>) {
    if let Err(payload) = handle.join() {
        // The worker's panic hook already reported the error. Neither a
        // second panic nor a payload destructor belongs on the shutdown path.
        std::mem::forget(payload);
    }
}

impl Default for ThreadedTaskRunner {
    fn default() -> Self {
        Self::new(0)
    }
}

// ---------------------------------------------------------------------------
// Every runner of the process
// ---------------------------------------------------------------------------

/// The time the threads of a runner spent on each of three things, in
/// microseconds: what [`ThreadedTaskRunner::times`] gives, and what
/// [`RunnersStats`] adds up over the runners.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ThreadTimes {
    /// Waiting for work.
    pub parked_usec: u64,
    /// In the loop of a worker, outside the wait and outside a task: taking a
    /// task from the queue, refreshing priorities, and accounting for the end
    /// of a task.
    pub dispatch_usec: u64,
    /// Inside the tasks, of every kind.
    pub task_usec: u64,
}

impl ThreadTimes {
    /// The sums of one runner, with the waits open at the reading counted to
    /// then.
    fn of(times: &RunnerTimes) -> Self {
        Self {
            parked_usec: micros(times.parked()),
            dispatch_usec: micros(times.dispatch_nanos.load(Ordering::Relaxed)),
            task_usec: micros(times.task_nanos.load(Ordering::Relaxed)),
        }
    }
}

fn micros(nanos: u64) -> u64 {
    nanos / 1_000
}

/// The nanoseconds from `earlier` to `later`, none where `later` came first.
fn nanos_between(earlier: Instant, later: Instant) -> u64 {
    u64::try_from(later.saturating_duration_since(earlier).as_nanos()).unwrap_or(u64::MAX)
}

/// The runners alive in the process, added up: what a `VoxelEngine` reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RunnersStats {
    /// Runners alive, made and not dropped yet.
    pub runner_count: usize,
    /// Threads they have altogether.
    pub thread_count: usize,
    /// Threads running a task.
    pub active_threads: usize,
    /// Tasks waiting, running or refreshing their priority.
    pub tasks: usize,
    /// The running tasks that mesh.
    pub meshing_tasks: usize,
    /// The running tasks that load or save.
    pub streaming_tasks: usize,
    /// Names of the running tasks.
    pub running_task_names: Vec<&'static str>,
    /// The microseconds the threads of the runners spent waiting for work,
    /// added up over the runners, while the times were on of each: see
    /// [`ThreadedTaskRunner::times`].
    pub parked_usec: u64,
    /// The same, spent in the loop of a worker outside a task.
    pub dispatch_usec: u64,
    /// The same, spent inside the tasks.
    pub task_usec: u64,
}

static LIVE_RUNNERS: Mutex<Vec<std::sync::Weak<Shared>>> = Mutex::new(Vec::new());

fn register_runner(shared: &Arc<Shared>) {
    let mut runners = LIVE_RUNNERS.lock().unwrap_or_else(PoisonError::into_inner);
    runners.retain(|runner| runner.strong_count() > 0);
    runners.push(Arc::downgrade(shared));
}

fn live_runners() -> Vec<Arc<Shared>> {
    let mut weak = LIVE_RUNNERS.lock().unwrap_or_else(PoisonError::into_inner);
    weak.retain(|runner| runner.strong_count() > 0);
    weak.iter().filter_map(std::sync::Weak::upgrade).collect()
}

/// Every runner alive in the process, added up. A runner whose threads are
/// not started has none.
pub fn runners_stats() -> RunnersStats {
    let mut stats = RunnersStats::default();
    for shared in live_runners() {
        let state = shared.lock_state();
        stats.runner_count += 1;
        stats.thread_count += shared.thread_count.load(Ordering::Relaxed);
        stats.active_threads += state.running_count;
        stats.tasks += shared.incoming_task_count()
            + state.tasks.len()
            + state.spinning_tasks.len()
            + state.running_count
            + state.refreshing_count;
        stats.meshing_tasks += state
            .running_names
            .iter()
            .filter(|&&name| name == MESHING_TASK_NAME)
            .count();
        stats.streaming_tasks += state
            .running_names
            .iter()
            .filter(|&&name| STREAMING_TASK_NAMES.contains(&name))
            .count();
        let times = ThreadTimes::of(&shared.times);
        stats
            .running_task_names
            .extend(state.running_names.iter().copied());
        stats.parked_usec = stats.parked_usec.saturating_add(times.parked_usec);
        stats.dispatch_usec = stats.dispatch_usec.saturating_add(times.dispatch_usec);
        stats.task_usec = stats.task_usec.saturating_add(times.task_usec);
    }
    stats.running_task_names.sort_unstable();
    stats
}

/// Wait for active pools to drain. Paused pools keep their queues until
/// restarted, but any workers still finishing a task are included.
pub fn wait_for_all_runners() {
    for shared in live_runners() {
        shared.wait_until_idle();
    }
}

impl Drop for ThreadedTaskRunner {
    fn drop(&mut self) {
        self.stop_threads();
        let shared = Arc::downgrade(&self.shared);
        LIVE_RUNNERS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|runner| !runner.ptr_eq(&shared) && runner.strong_count() > 0);
    }
}

/// Wakes a worker to recheck its queue. A version closes the gap between
/// checking for work and waiting, without accumulating a credit per task.
/// The separate mutex keeps ingress publication off the worker queue lock.
#[derive(Default)]
struct WorkNotification {
    version: AtomicU64,
    wait_lock: Mutex<()>,
    changed: Condvar,
}

impl WorkNotification {
    fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        self.wait_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn notify(&self) {
        let _guard = self.lock();
        self.version.fetch_add(1, Ordering::Release);
        self.changed.notify_all();
    }

    fn wait_if_unchanged(&self, observed: u64) {
        drop(
            self.changed
                .wait_while(self.lock(), |_| self.version() == observed)
                .unwrap_or_else(PoisonError::into_inner),
        );
    }
}

struct Shared {
    state: Mutex<RunnerState>,
    incoming_batches: Mutex<Option<Box<StagedTaskBatchNode>>>,
    work: WorkNotification,
    cvar: Condvar,
    /// Threads wanted: what the runner last set.
    thread_count: AtomicUsize,
    /// Worker threads alive, the ones leaving until they left.
    live_workers: AtomicUsize,
    /// Where a worker's index starts, so that no two share one.
    next_thread_index: AtomicUsize,
    /// Where the time of the threads goes, and the most the queue held at
    /// once.
    times: RunnerTimes,
    #[cfg(test)]
    fail_next_prepared_batch_reservation: AtomicBool,
    #[cfg(test)]
    unready_batch_observations: std::sync::atomic::AtomicUsize,
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            state: Mutex::new(RunnerState::default()),
            incoming_batches: Mutex::new(None),
            work: WorkNotification::default(),
            cvar: Condvar::new(),
            thread_count: AtomicUsize::new(0),
            live_workers: AtomicUsize::new(0),
            next_thread_index: AtomicUsize::new(0),
            times: RunnerTimes::default(),
            #[cfg(test)]
            fail_next_prepared_batch_reservation: AtomicBool::new(false),
            #[cfg(test)]
            unready_batch_observations: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

/// Where the time of the threads of a runner goes, summed, and the most its
/// queue held at once. Off, which they are until
/// [`ThreadedTaskRunner::set_times_enabled`] turns them on, no thread reads a
/// clock for them, and the queue is not watched.
#[derive(Debug)]
struct RunnerTimes {
    enabled: AtomicBool,
    parked_nanos: AtomicU64,
    dispatch_nanos: AtomicU64,
    task_nanos: AtomicU64,
    /// Tasks linked to the runner that no worker picked yet: staged until
    /// their wake, queued, postponed, or having their priority refreshed.
    /// Kept whether the times are on or off, so that it holds from when they
    /// come on.
    queued: AtomicUsize,
    /// The most that waited at once since [`ThreadedTaskRunner::reset_queue_peak`]
    /// was last called.
    queue_peak: AtomicUsize,
    /// One stamp for each worker alive, see [`ParkStamp`]: when it began to
    /// wait, where it waits now and its wait is summed.
    waiting: Mutex<Vec<Arc<AtomicU64>>>,
    /// The zero the stamps and the turns of the times tell their instants from.
    base: Instant,
    /// When the times were last turned off and last turned on. A wait open
    /// across a pause of the times counts only what it spent while they were
    /// on, see [`Self::on_between`].
    off_at: AtomicU64,
    on_at: AtomicU64,
}

/// No instant: what a stamp holds whose worker does not wait, and a turning
/// of the times that never came.
const NO_INSTANT: u64 = u64::MAX;

impl Default for RunnerTimes {
    fn default() -> Self {
        Self {
            enabled: AtomicBool::new(false),
            parked_nanos: AtomicU64::new(0),
            dispatch_nanos: AtomicU64::new(0),
            task_nanos: AtomicU64::new(0),
            queued: AtomicUsize::new(0),
            queue_peak: AtomicUsize::new(0),
            waiting: Mutex::new(Vec::new()),
            base: Instant::now(),
            off_at: AtomicU64::new(NO_INSTANT),
            on_at: AtomicU64::new(NO_INSTANT),
        }
    }
}

impl RunnerTimes {
    /// The nanoseconds the threads waited: those of the waits that ended and
    /// those of the waits open now, each up to this moment and only while the
    /// times were on. A worker clears its stamp before the wait it told of
    /// goes to the sum, and the sum is read with [`Ordering::Acquire`]: a
    /// reading that sees the one sees the other, so no wait is counted twice.
    fn parked(&self) -> u64 {
        let ended = self.parked_nanos.load(Ordering::Acquire);
        let waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting
            .iter()
            .all(|stamp| stamp.load(Ordering::Relaxed) == NO_INSTANT)
        {
            return ended;
        }
        let now = nanos_between(self.base, Instant::now());
        let mut parked = ended;
        for stamp in waiting.iter() {
            let began = stamp.load(Ordering::Relaxed);
            if began != NO_INSTANT {
                parked = parked.saturating_add(self.on_between(began, now));
            }
        }
        parked
    }

    /// Of the nanoseconds from `began` to `ended`, those the times were on.
    /// A wait counts only while they are: one open when they go off is cut
    /// there. The last time they went off is the one known of, so a wait
    /// open across two pauses counts the first as its own.
    fn on_between(&self, began: u64, ended: u64) -> u64 {
        let whole = ended.saturating_sub(began);
        let off = self.off_at.load(Ordering::Relaxed);
        if off == NO_INSTANT {
            return whole;
        }
        let on = self.on_at.load(Ordering::Relaxed);
        // The pause runs from `off` until the times came back on, or until
        // `ended` where they are still off.
        let from = off.max(began);
        let until = match on {
            on if on > off => on.min(ended),
            _ => ended,
        };
        match until.checked_sub(from) {
            Some(paused) => whole.saturating_sub(paused),
            None => whole,
        }
    }

    /// When a span of a thread begins: [`None`] while the times are off.
    fn now(&self) -> Option<Instant> {
        self.enabled.load(Ordering::Relaxed).then(Instant::now)
    }

    /// `count` tasks joined the queue. The peak is noted while the times are
    /// on: whoever raises the queue sees every raise before its own, so the
    /// most it ever held at once is seen by the thread that made it the most.
    fn queued(&self, count: usize) {
        if count == 0 {
            return;
        }
        let waiting = self.queued.fetch_add(count, Ordering::Relaxed) + count;
        if self.enabled.load(Ordering::Relaxed) {
            self.queue_peak.fetch_max(waiting, Ordering::Relaxed);
        }
    }

    /// A worker picked a task: it runs now, and no longer waits.
    fn picked(&self) {
        self.queued.fetch_sub(1, Ordering::Relaxed);
    }

    /// `count` tasks left the queue without a worker picking them: cancelled,
    /// or panicked in a callback, while their priority was refreshed.
    fn dropped(&self, count: usize) {
        if count != 0 {
            self.queued.fetch_sub(count, Ordering::Relaxed);
        }
    }
}

/// Where a worker is, one at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WorkerSpan {
    /// Waiting for work.
    Parked,
    /// In the loop of the worker, outside the wait and outside a task.
    Dispatch,
    /// Inside the `run` of a task.
    Task,
}

impl WorkerSpan {
    fn nanos(self, times: &RunnerTimes) -> &AtomicU64 {
        match self {
            Self::Parked => &times.parked_nanos,
            Self::Dispatch => &times.dispatch_nanos,
            Self::Task => &times.task_nanos,
        }
    }
}

/// Where a worker that waits tells when it began, so that the sums count the
/// wait as it grows and before any task ends it, see [`RunnerTimes::parked`].
/// One atomic store tells a wait and one clears it; nothing is written while
/// the times are off. The stamp leaves the list when the worker ends.
struct ParkStamp<'a> {
    times: &'a RunnerTimes,
    cell: Arc<AtomicU64>,
}

impl<'a> ParkStamp<'a> {
    fn new(times: &'a RunnerTimes) -> Self {
        let cell = Arc::new(AtomicU64::new(NO_INSTANT));
        times
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Arc::clone(&cell));
        Self { times, cell }
    }

    /// The worker began to wait at `began`, in nanoseconds since the zero of
    /// the sums.
    fn publish(&self, began: u64) {
        self.cell.store(began, Ordering::Relaxed);
    }

    /// The worker no longer waits.
    fn clear(&self) {
        self.cell.store(NO_INSTANT, Ordering::Relaxed);
    }
}

impl Drop for ParkStamp<'_> {
    fn drop(&mut self) {
        self.times
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|other| !Arc::ptr_eq(other, &self.cell));
    }
}

/// The time a worker spends where it is: from one change of place to the
/// next, and to the end of the thread. Nothing is read or added while the
/// times are off.
struct SpanTimer<'a> {
    times: &'a RunnerTimes,
    stamp: &'a ParkStamp<'a>,
    span: WorkerSpan,
    /// When the current span began: [`None`] while the times are off.
    started: Option<Instant>,
    /// Whether the stamp tells of the wait now open.
    published: bool,
}

impl<'a> SpanTimer<'a> {
    /// A worker nowhere yet: the first change of place opens the first span.
    fn new(times: &'a RunnerTimes, stamp: &'a ParkStamp<'a>) -> Self {
        Self {
            times,
            stamp,
            span: WorkerSpan::Parked,
            started: None,
            published: false,
        }
    }

    /// The worker is now in `span`: the time since it came where it was goes
    /// to the sum of that place. A wait that begins and is summed is told to
    /// the stamp at once, in one store.
    fn switch_to(&mut self, span: WorkerSpan) {
        // One reading of the clock ends the span that was and begins the next.
        let now = self.times.now();
        let ended = now.or_else(|| self.started.map(|_| Instant::now()));
        let spent = match (self.started, ended) {
            (Some(started), Some(ended)) => {
                let began = nanos_between(self.times.base, started);
                let ended = nanos_between(self.times.base, ended);
                Some(match self.span {
                    // A wait counts only while the times are on.
                    WorkerSpan::Parked => self.times.on_between(began, ended),
                    _ => ended.saturating_sub(began),
                })
            }
            _ => None,
        };
        // The stamp is cleared, and right after it the wait it told of goes to
        // the sum, with a release: a reading of the sums that sees the one
        // sees the other, so it counts the wait once, open before and ended
        // after.
        if self.published {
            self.stamp.clear();
            self.published = false;
        }
        if let Some(spent) = spent {
            self.span
                .nanos(self.times)
                .fetch_add(spent, Ordering::Release);
        }
        self.span = span;
        self.started = now;
        self.published = match (now, span) {
            (Some(now), WorkerSpan::Parked) => {
                self.stamp.publish(nanos_between(self.times.base, now));
                true
            }
            _ => false,
        };
    }

    /// Gives the sum of the current span the time since it began, once, to
    /// the end of the thread.
    fn close(&mut self) {
        if let Some(started) = self.started.take() {
            let spent = u64::try_from(started.elapsed().as_nanos()).unwrap_or(u64::MAX);
            self.span
                .nanos(self.times)
                .fetch_add(spent, Ordering::Release);
        }
    }
}

impl Drop for SpanTimer<'_> {
    fn drop(&mut self) {
        if self.published {
            self.stamp.clear();
            self.published = false;
        }
        self.close();
    }
}

impl Shared {
    fn wait_until_idle(&self) {
        let mut state = self.lock_state();
        while self.live_workers.load(Ordering::SeqCst) != 0
            && (state.running_count != 0
                || state.refreshing_count != 0
                || (!state.stopping
                    && self.thread_count.load(Ordering::SeqCst) != 0
                    && (state.has_queued_tasks() || self.has_staged_tasks())))
        {
            state = self.wait(state);
        }
    }

    fn lock_state(&self) -> MutexGuard<'_, RunnerState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn has_staged_tasks(&self) -> bool {
        self.lock_incoming_batches().is_some()
    }

    fn lock_incoming_batches(&self) -> MutexGuard<'_, Option<Box<StagedTaskBatchNode>>> {
        self.incoming_batches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn incoming_task_count(&self) -> usize {
        let incoming = self.lock_incoming_batches();
        let mut count = 0usize;
        let mut node = incoming.as_deref();
        while let Some(current) = node {
            count = count.saturating_add(current.tasks.len());
            node = current.next.as_deref();
        }
        count
    }

    fn wait<'a>(&self, guard: MutexGuard<'a, RunnerState>) -> MutexGuard<'a, RunnerState> {
        self.cvar
            .wait(guard)
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Default)]
struct RunnerState {
    tasks: Vec<TaskItem>,
    spinning_tasks: VecDeque<TaskItem>,
    completed_tasks: VecDeque<CompletedTask>,
    stopping: bool,
    running_count: usize,
    refreshing_count: usize,
    /// Names of the tasks running, for the stats of the engine. Pushed once a
    /// task starts: the runner picks no name on its hot paths.
    running_names: Vec<&'static str>,
    serial_running: bool,
    prefer_postponed_next: bool,
    next_sequence: u64,
    #[cfg(test)]
    refreshing_tasks_for_test: Vec<RunnerTaskObservable>,
    #[cfg(test)]
    running_tasks_for_test: Vec<RunnerTaskObservable>,
    /// Last time priorities were recomputed and cancelled tasks were drained.
    /// Mirrors `_last_priority_update_time_ms` in the C++ runner.
    last_priority_update: Option<Instant>,
    /// Period of the priority/cancellation refresh. Defaults to 32 ms (matching
    /// C++); exposed via [`ThreadedTaskRunner::set_priority_update_period`].
    priority_update_period: Duration,
}

impl RunnerState {
    fn has_queued_tasks(&self) -> bool {
        !self.tasks.is_empty() || !self.spinning_tasks.is_empty()
    }

    fn has_runnable_prioritized_tasks(&self) -> bool {
        if self.serial_running {
            self.tasks
                .iter()
                .any(|item| item.task.lane() == TaskLane::Parallel)
        } else {
            !self.tasks.is_empty()
        }
    }

    /// Returns true when the throttle window has elapsed since the last
    /// priority refresh. Always true on the first refresh so initial picks
    /// don't run with stale `TaskPriority::min()` cache values.
    fn priority_refresh_due(&self, now: Instant) -> bool {
        match self.last_priority_update {
            None => true,
            Some(last) => now.duration_since(last) >= self.priority_update_period,
        }
    }
}

struct TaskItem {
    task: ScheduledTask,
    cached_priority: TaskPriority,
    sequence: u64,
}

#[cfg(test)]
fn runner_task_observable(
    task: &ScheduledTask,
    phase: RunnerTaskObservablePhase,
) -> RunnerTaskObservable {
    RunnerTaskObservable {
        task_ptr: task.task() as *const dyn super::ThreadedTask as *const () as usize,
        lane: task.lane(),
        phase,
    }
}

struct LiveWorker {
    shared: Arc<Shared>,
    counted: bool,
}

impl Drop for LiveWorker {
    fn drop(&mut self) {
        if self.counted {
            let _state = self.shared.lock_state();
            self.shared.live_workers.fetch_sub(1, Ordering::SeqCst);
            self.shared.cvar.notify_all();
        }
    }
}

fn worker_loop(mut worker: LiveWorker, thread_index: u8) {
    let shared = &worker.shared;
    // Where this worker spends its time, summed while the times are on, and
    // where it tells when it waits. The timer goes first, then its stamp.
    let stamp = ParkStamp::new(&shared.times);
    let mut span = SpanTimer::new(&shared.times, &stamp);
    // The worker begins in its loop, which is dispatch until it waits.
    span.switch_to(WorkerSpan::Dispatch);
    loop {
        let observed = shared.work.version();
        let mut state = shared.lock_state();
        if state.stopping || shared.worker_is_spare() {
            shared.live_workers.fetch_sub(1, Ordering::SeqCst);
            worker.counted = false;
            shared.cvar.notify_all();
            return;
        }

        // Only one worker detaches the queue. While it recalculates
        // priorities, other workers can pick postponed tasks and producers
        // can stage new batches independently.
        let priority_refresh_due = state.priority_refresh_due(Instant::now());
        let prioritized_count = state.tasks.len();
        if state.refreshing_count == 0
            && (drain_staged_tasks(shared, &mut state)
                || (priority_refresh_due && state.has_runnable_prioritized_tasks()))
        {
            let items = std::mem::take(&mut state.tasks);
            state.refreshing_count = items.len();
            #[cfg(test)]
            state
                .refreshing_tasks_for_test
                .extend(items.iter().map(|item| {
                    runner_task_observable(&item.task, RunnerTaskObservablePhase::Refreshing)
                }));
            drop(state);
            let refresh_from = if priority_refresh_due {
                0
            } else {
                prioritized_count
            };
            state = refresh_task_items(shared, items, refresh_from);
            // Take a task from the refreshed queue before admitting another
            // refresh, so continuous ingress or a zero period cannot starve
            // execution. A resize may have happened while we were sorting.
            if state.stopping || shared.worker_is_spare() {
                continue;
            }
        }

        if let Some(item) = pick_next_task(&mut state) {
            shared.times.picked();
            state.running_count += 1;
            #[cfg(test)]
            state.running_tasks_for_test.push(runner_task_observable(
                &item.task,
                RunnerTaskObservablePhase::Running,
            ));
            drop(state);
            run_task_item(shared, thread_index, item, &mut span);
        } else {
            drop(state);
            // The one wait of the loop is the worker's parked time; the loop
            // around it is dispatch.
            span.switch_to(WorkerSpan::Parked);
            shared.work.wait_if_unchanged(observed);
            span.switch_to(WorkerSpan::Dispatch);
        }
    }
}

impl Shared {
    /// Called while holding the state lock, which also guards changes to the
    /// desired count and decisions by other workers to give up their place.
    fn worker_is_spare(&self) -> bool {
        self.live_workers.load(Ordering::SeqCst) > self.thread_count.load(Ordering::SeqCst)
    }
}

fn drain_staged_tasks(shared: &Shared, state: &mut RunnerState) -> bool {
    let mut incoming_guard = shared.lock_incoming_batches();
    let mut incoming = incoming_guard.take();
    let mut ordered = None;
    while let Some(mut node) = incoming {
        incoming = node.next.take();
        node.next = ordered;
        ordered = Some(node);
    }

    let mut changed = false;
    let mut remaining = None;
    while let Some(mut node) = ordered {
        let next = node.next.take();
        if !node.ready.load(Ordering::Acquire) {
            #[cfg(test)]
            shared
                .unready_batch_observations
                .fetch_add(1, Ordering::SeqCst);
            node.next = next;
            remaining = Some(node);
            break;
        }
        ordered = next;
        for item in &mut node.tasks {
            item.sequence = state.next_sequence;
            state.next_sequence = state
                .next_sequence
                .checked_add(1)
                .expect("runner task sequence overflow");
        }
        changed = true;
        state.tasks.append(&mut node.tasks);
    }

    // Restore the unready FIFO suffix to the newest-first ingress stack.
    let mut newest_first = None;
    while let Some(mut node) = remaining {
        remaining = node.next.take();
        node.next = newest_first;
        newest_first = Some(node);
    }
    *incoming_guard = newest_first;

    changed
}

fn refresh_task_items(
    shared: &Shared,
    items: Vec<TaskItem>,
    refresh_from: usize,
) -> MutexGuard<'_, RunnerState> {
    let detached_count = items.len();
    let mut runnable = Vec::with_capacity(detached_count);
    let mut completed = Vec::new();

    let mut items = items.into_iter();
    runnable.extend(items.by_ref().take(refresh_from));
    for mut item in items {
        let priority = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            item.task.task_mut().priority()
        }));
        let Ok(priority) = priority else {
            completed.push(complete_item(
                item,
                TaskCompletionStatus::Panicked(TaskPanicPhase::Priority),
                Vec::new(),
            ));
            continue;
        };
        item.cached_priority = priority;

        let cancelled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            item.task.task_mut().is_cancelled()
        }));
        match cancelled {
            Ok(true) => completed.push(complete_item(
                item,
                TaskCompletionStatus::Cancelled,
                Vec::new(),
            )),
            Ok(false) => runnable.push(item),
            Err(_) => completed.push(complete_item(
                item,
                TaskCompletionStatus::Panicked(TaskPanicPhase::Cancellation),
                Vec::new(),
            )),
        }
    }

    // The others are done without a run: they no longer wait.
    shared.times.dropped(completed.len());
    runnable.sort_unstable_by_key(|item| (item.cached_priority, Reverse(item.sequence)));
    let mut state = shared.lock_state();
    #[cfg(test)]
    state.refreshing_tasks_for_test.clear();
    debug_assert_eq!(state.refreshing_count, detached_count);
    state.refreshing_count = 0;
    if refresh_from == 0 {
        state.last_priority_update = Some(Instant::now());
    }
    state.completed_tasks.extend(completed);
    debug_assert!(state.tasks.is_empty());
    state.tasks = runnable;
    shared.cvar.notify_all();
    // New ingress may have been published while the queue was detached.
    shared.work.notify();
    state
}

fn pick_next_task(state: &mut RunnerState) -> Option<TaskItem> {
    let prefer_postponed = state.prefer_postponed_next;
    let picked = if prefer_postponed {
        pick_postponed_task(state).or_else(|| pick_prioritized_task(state))
    } else {
        pick_prioritized_task(state).or_else(|| pick_postponed_task(state))
    };

    if let Some(item) = picked {
        state.prefer_postponed_next = !prefer_postponed;
        if item.task.lane() == TaskLane::Serial {
            debug_assert!(!state.serial_running);
            state.serial_running = true;
        }
        return Some(item);
    }

    None
}

fn pick_postponed_task(state: &mut RunnerState) -> Option<TaskItem> {
    for i in 0..state.spinning_tasks.len() {
        if state.spinning_tasks[i].task.lane() == TaskLane::Serial && state.serial_running {
            continue;
        }
        return state.spinning_tasks.remove(i);
    }
    None
}

fn pick_prioritized_task(state: &mut RunnerState) -> Option<TaskItem> {
    if !state.serial_running {
        return state.tasks.pop();
    }

    state
        .tasks
        .iter()
        .rposition(|item| item.task.lane() == TaskLane::Parallel)
        .map(|index| state.tasks.remove(index))
}

/// Runs one picked task. What comes before the run and after it is the
/// dispatch of the worker; only the run is time inside a task, which `span`
/// is told of.
fn run_task_item(shared: &Shared, thread_index: u8, mut item: TaskItem, span: &mut SpanTimer<'_>) {
    #[cfg(test)]
    let running_task_ptr = item.task.task() as *const dyn super::ThreadedTask as *const () as usize;
    let is_serial = item.task.lane() == TaskLane::Serial;
    let cached_priority = item.cached_priority;

    let cancelled = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        item.task.task_mut().is_cancelled()
    }));
    // The task's name is taken and told only if it is not cancelled.
    let name = if matches!(cancelled, Ok(false)) {
        task_name(&item.task)
    } else {
        ""
    };
    let outcome = match cancelled {
        Ok(true) => TaskExecutionOutcome::Completed(TaskCompletionStatus::Cancelled, Vec::new()),
        Err(_) => TaskExecutionOutcome::Completed(
            TaskCompletionStatus::Panicked(TaskPanicPhase::Cancellation),
            Vec::new(),
        ),
        Ok(false) => {
            shared.lock_state().running_names.push(name);
            span.switch_to(WorkerSpan::Task);
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                item.task
                    .task_mut()
                    .run(ThreadedTaskContext::new(thread_index, cached_priority))
            }));
            span.switch_to(WorkerSpan::Dispatch);
            match run {
                Ok(TaskRunStatus::Complete { follow_up_tasks }) => {
                    TaskExecutionOutcome::Completed(TaskCompletionStatus::Finished, follow_up_tasks)
                }
                Ok(TaskRunStatus::Postponed) => TaskExecutionOutcome::Postponed,
                Err(_) => TaskExecutionOutcome::Completed(
                    TaskCompletionStatus::Panicked(TaskPanicPhase::Run),
                    Vec::new(),
                ),
            }
        }
    };

    let mut state = shared.lock_state();
    #[cfg(test)]
    state
        .running_tasks_for_test
        .retain(|observable| observable.task_ptr != running_task_ptr);
    state.running_count = state
        .running_count
        .checked_sub(1)
        .expect("runner running count underflow");
    if !name.is_empty() {
        if let Some(position) = state.running_names.iter().position(|&other| other == name) {
            state.running_names.swap_remove(position);
        }
    }
    if is_serial {
        debug_assert!(state.serial_running);
        state.serial_running = false;
    }

    match outcome {
        TaskExecutionOutcome::Completed(status, follow_up_tasks) => {
            state
                .completed_tasks
                .push_back(complete_item(item, status, follow_up_tasks));
        }
        TaskExecutionOutcome::Postponed => {
            state.spinning_tasks.push_back(item);
            // It waits again, for another run.
            shared.times.queued(1);
        }
    }

    let serial_released_work = is_serial && state.has_queued_tasks();
    shared.cvar.notify_all();
    drop(state);

    if serial_released_work {
        shared.work.notify();
    }
}

enum TaskExecutionOutcome {
    Completed(TaskCompletionStatus, Vec<ScheduledTask>),
    Postponed,
}

fn complete_item(
    item: TaskItem,
    status: TaskCompletionStatus,
    follow_up_tasks: Vec<ScheduledTask>,
) -> CompletedTask {
    let (task, lane) = item.task.into_parts();
    CompletedTask::new(task, lane, status, follow_up_tasks)
}

#[cfg(test)]
mod tests {
    use super::{
        runners_stats, wait_for_all_runners, LiveWorker, PreparedTaskBatchError, RunnersStats,
        ThreadTimes, ThreadedTaskRunner,
    };
    use crate::tasks::{
        CompletedTask, ScheduledTask, TaskCompletionStatus, TaskLane, TaskPanicPhase, TaskPriority,
        TaskRunStatus, ThreadedTask, ThreadedTaskContext,
    };
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::{Duration, Instant};

    #[derive(Default)]
    struct Counter {
        current: AtomicUsize,
        max: AtomicUsize,
        completed: AtomicUsize,
        applied: AtomicUsize,
    }

    impl Counter {
        fn enter(&self) {
            let current = self.current.fetch_add(1, Ordering::SeqCst) + 1;
            let mut previous = self.max.load(Ordering::SeqCst);
            while previous < current {
                match self.max.compare_exchange_weak(
                    previous,
                    current,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                ) {
                    Ok(_) => break,
                    Err(next) => previous = next,
                }
            }
        }

        fn leave(&self) {
            self.current.fetch_sub(1, Ordering::SeqCst);
            self.completed.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct CountingTask {
        counter: Arc<Counter>,
        sleep: Duration,
        completed: bool,
    }

    impl CountingTask {
        fn new(counter: Arc<Counter>, sleep: Duration) -> Self {
            Self {
                counter,
                sleep,
                completed: false,
            }
        }
    }

    impl ThreadedTask for CountingTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            self.counter.enter();
            thread::sleep(self.sleep);
            self.counter.leave();
            self.completed = true;
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }

        fn apply_result(self: Box<Self>) {
            assert!(self.completed);
            self.counter.applied.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct PriorityTask {
        priority: TaskPriority,
        id: usize,
        order: Arc<Mutex<Vec<usize>>>,
    }

    impl ThreadedTask for PriorityTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            self.order.lock().unwrap().push(self.id);
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }

        fn priority(&mut self) -> TaskPriority {
            self.priority
        }
    }

    struct CancelledTask {
        ran: Arc<AtomicBool>,
        applied: Arc<AtomicBool>,
    }

    impl ThreadedTask for CancelledTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            self.ran.store(true, Ordering::SeqCst);
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }

        fn apply_result(self: Box<Self>) {
            self.applied.store(true, Ordering::SeqCst);
        }

        fn is_cancelled(&mut self) -> bool {
            true
        }
    }

    struct PostponedTask {
        attempts: Arc<AtomicUsize>,
    }

    impl ThreadedTask for PostponedTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            let attempt = self.attempts.fetch_add(1, Ordering::SeqCst);
            if attempt == 0 {
                TaskRunStatus::Postponed
            } else {
                TaskRunStatus::Complete {
                    follow_up_tasks: Vec::new(),
                }
            }
        }
    }

    struct EmptyTask;

    impl ThreadedTask for EmptyTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }
    }

    struct RunPanicTask {
        drop_count: Arc<AtomicUsize>,
    }

    struct FinishedMarkerTask {
        ran: Arc<AtomicBool>,
    }

    struct BlockingRunTask {
        entered: mpsc::Sender<()>,
        release: mpsc::Receiver<()>,
    }

    impl ThreadedTask for BlockingRunTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            self.entered.send(()).unwrap();
            self.release.recv().unwrap();
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }
    }

    struct SignalTask {
        finished: Option<mpsc::Sender<()>>,
        ran: Option<Arc<AtomicBool>>,
    }

    impl ThreadedTask for SignalTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            if let Some(ran) = &self.ran {
                ran.store(true, Ordering::SeqCst);
            }
            if let Some(finished) = self.finished.take() {
                finished.send(()).unwrap();
            }
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }

        fn priority(&mut self) -> TaskPriority {
            TaskPriority::min()
        }
    }

    impl ThreadedTask for FinishedMarkerTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            self.ran.store(true, Ordering::SeqCst);
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }

        fn priority(&mut self) -> TaskPriority {
            TaskPriority::min()
        }
    }

    impl Drop for RunPanicTask {
        fn drop(&mut self) {
            self.drop_count.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl ThreadedTask for RunPanicTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            panic!("injected run panic");
        }
    }

    #[derive(Clone, Copy)]
    enum BlockingCallbackPhase {
        Priority,
        Cancellation,
    }

    struct BlockingCallbackTask {
        phase: BlockingCallbackPhase,
        entered: mpsc::Sender<()>,
        release: mpsc::Receiver<()>,
        blocked_once: bool,
    }

    impl BlockingCallbackTask {
        fn block(&self) {
            self.entered.send(()).unwrap();
            self.release.recv().unwrap();
        }
    }

    impl ThreadedTask for BlockingCallbackTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }

        fn priority(&mut self) -> TaskPriority {
            if !self.blocked_once && matches!(self.phase, BlockingCallbackPhase::Priority) {
                self.block();
                self.blocked_once = true;
            }
            TaskPriority::max()
        }

        fn is_cancelled(&mut self) -> bool {
            if !self.blocked_once && matches!(self.phase, BlockingCallbackPhase::Cancellation) {
                self.block();
                self.blocked_once = true;
            }
            false
        }
    }

    struct PanicCallbackTask {
        phase: TaskPanicPhase,
    }

    impl ThreadedTask for PanicCallbackTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            panic!("run must not be reached after callback panic");
        }

        fn priority(&mut self) -> TaskPriority {
            if self.phase == TaskPanicPhase::Priority {
                panic!("injected priority panic");
            }
            TaskPriority::max()
        }

        fn is_cancelled(&mut self) -> bool {
            if self.phase == TaskPanicPhase::Cancellation {
                panic!("injected cancellation panic");
            }
            false
        }
    }

    struct FollowUpParentTask {
        order: Arc<Mutex<Vec<&'static str>>>,
        follow_up_tasks: Vec<ScheduledTask>,
    }

    impl ThreadedTask for FollowUpParentTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            self.order.lock().unwrap().push("parent");
            TaskRunStatus::Complete {
                follow_up_tasks: std::mem::take(&mut self.follow_up_tasks),
            }
        }
    }

    struct OrderedTask {
        name: &'static str,
        order: Arc<Mutex<Vec<&'static str>>>,
    }

    impl ThreadedTask for OrderedTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            self.order.lock().unwrap().push(self.name);
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }
    }

    fn scheduled(task: Box<dyn ThreadedTask>, lane: TaskLane) -> ScheduledTask {
        ScheduledTask::new(task, lane)
    }

    fn drain(runner: &mut ThreadedTaskRunner) -> VecDeque<CompletedTask> {
        let mut completed = VecDeque::new();
        runner.try_drain_completed_into(&mut completed).unwrap();
        completed
    }

    fn apply_all(runner: &mut ThreadedTaskRunner) {
        for completed in drain(runner) {
            let (task, status, follow_up_tasks) = completed.into_generic_parts();
            runner.enqueue_many(follow_up_tasks);
            if status == TaskCompletionStatus::Finished {
                task.apply_result();
            }
        }
    }

    #[test]
    fn parallel_tasks_run_and_completed_tasks_are_drained_explicitly() {
        let mut runner = ThreadedTaskRunner::new(4);
        let counter = Arc::new(Counter::default());

        for _ in 0..8 {
            runner.enqueue(scheduled(
                Box::new(CountingTask::new(
                    counter.clone(),
                    Duration::from_millis(10),
                )),
                TaskLane::Parallel,
            ));
        }

        runner.wait_for_all_tasks();
        assert_eq!(counter.completed.load(Ordering::SeqCst), 8);
        assert!(counter.max.load(Ordering::SeqCst) <= 4);
        assert_eq!(counter.applied.load(Ordering::SeqCst), 0);

        assert_eq!(runner.remaining_task_count(), 0);
        assert_eq!(runner.undrained_task_count(), 8);
        apply_all(&mut runner);
        assert_eq!(runner.undrained_task_count(), 0);
        assert_eq!(counter.applied.load(Ordering::SeqCst), 8);
        assert!(drain(&mut runner).is_empty());
    }

    #[test]
    fn serial_tasks_do_not_overlap_even_with_multiple_threads() {
        let mut runner = ThreadedTaskRunner::new(4);
        let counter = Arc::new(Counter::default());

        for _ in 0..8 {
            runner.enqueue(scheduled(
                Box::new(CountingTask::new(counter.clone(), Duration::from_millis(5))),
                TaskLane::Serial,
            ));
        }

        runner.wait_for_all_tasks();
        apply_all(&mut runner);

        assert_eq!(counter.completed.load(Ordering::SeqCst), 8);
        assert_eq!(counter.max.load(Ordering::SeqCst), 1);
        assert_eq!(counter.current.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn highest_priority_task_runs_first_when_worker_starts_after_enqueue() {
        let mut runner = ThreadedTaskRunner::new(0);
        let order = Arc::new(Mutex::new(Vec::new()));

        runner.enqueue(scheduled(
            Box::new(PriorityTask {
                priority: TaskPriority::new(1, 0, 0, 0),
                id: 1,
                order: order.clone(),
            }),
            TaskLane::Parallel,
        ));
        runner.enqueue(scheduled(
            Box::new(PriorityTask {
                priority: TaskPriority::new(0, 0, 1, 0),
                id: 2,
                order: order.clone(),
            }),
            TaskLane::Parallel,
        ));

        runner.set_thread_count(1);
        runner.wait_for_all_tasks();

        assert_eq!(*order.lock().unwrap(), vec![2, 1]);
    }

    #[test]
    fn cancelled_tasks_are_completed_without_running() {
        let mut runner = ThreadedTaskRunner::new(1);
        let ran = Arc::new(AtomicBool::new(false));
        let applied = Arc::new(AtomicBool::new(false));

        runner.enqueue(scheduled(
            Box::new(CancelledTask {
                ran: ran.clone(),
                applied: applied.clone(),
            }),
            TaskLane::Parallel,
        ));

        runner.wait_for_all_tasks();
        let completed = drain(&mut runner);
        assert_eq!(
            completed.front().unwrap().status(),
            TaskCompletionStatus::Cancelled
        );
        drop(completed);

        assert!(!ran.load(Ordering::SeqCst));
        assert!(!applied.load(Ordering::SeqCst));
    }

    #[test]
    fn postponed_tasks_are_requeued_until_complete() {
        let mut runner = ThreadedTaskRunner::new(1);
        let attempts = Arc::new(AtomicUsize::new(0));

        runner.enqueue(scheduled(
            Box::new(PostponedTask {
                attempts: attempts.clone(),
            }),
            TaskLane::Parallel,
        ));

        runner.wait_for_all_tasks();
        apply_all(&mut runner);

        assert_eq!(attempts.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn task_box_is_retained_when_run_panics() {
        let mut runner = ThreadedTaskRunner::new(1);
        let drop_count = Arc::new(AtomicUsize::new(0));

        runner.enqueue(scheduled(
            Box::new(RunPanicTask {
                drop_count: drop_count.clone(),
            }),
            TaskLane::Parallel,
        ));
        runner.wait_for_all_tasks();

        let completed = drain(&mut runner);
        assert_eq!(completed.len(), 1);
        assert_eq!(
            completed.front().unwrap().status(),
            TaskCompletionStatus::Panicked(TaskPanicPhase::Run)
        );
        assert_eq!(drop_count.load(Ordering::SeqCst), 0);
        drop(completed);
        assert_eq!(drop_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn panicked_front_completion_does_not_block_later_valid_completion() {
        let mut runner = ThreadedTaskRunner::new(0);
        let drop_count = Arc::new(AtomicUsize::new(0));
        let later_ran = Arc::new(AtomicBool::new(false));
        runner.enqueue(scheduled(
            Box::new(RunPanicTask {
                drop_count: drop_count.clone(),
            }),
            TaskLane::Parallel,
        ));
        runner.enqueue(scheduled(
            Box::new(FinishedMarkerTask {
                ran: later_ran.clone(),
            }),
            TaskLane::Parallel,
        ));

        runner.set_thread_count(1);
        runner.wait_for_all_tasks();
        let completed = drain(&mut runner);

        assert_eq!(completed.len(), 2);
        assert_eq!(
            completed[0].status(),
            TaskCompletionStatus::Panicked(TaskPanicPhase::Run)
        );
        assert_eq!(completed[1].status(), TaskCompletionStatus::Finished);
        assert!(later_ran.load(Ordering::SeqCst));
        assert_eq!(drop_count.load(Ordering::SeqCst), 0);
        drop(completed);
        assert_eq!(drop_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn blocked_callbacks_leave_runner_queries_responsive_and_remain_counted() {
        for phase in [
            BlockingCallbackPhase::Priority,
            BlockingCallbackPhase::Cancellation,
        ] {
            let mut runner = ThreadedTaskRunner::new(1);
            let (entered_tx, entered_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            runner.enqueue(scheduled(
                Box::new(BlockingCallbackTask {
                    phase,
                    entered: entered_tx,
                    release: release_rx,
                    blocked_once: false,
                }),
                TaskLane::Parallel,
            ));
            entered_rx.recv_timeout(Duration::from_secs(1)).unwrap();

            let (remaining_tx, remaining_rx) = mpsc::channel();
            thread::scope(|scope| {
                scope.spawn(|| {
                    remaining_tx.send(runner.remaining_task_count()).unwrap();
                });
                runner.enqueue(scheduled(Box::new(EmptyTask), TaskLane::Parallel));
                let remaining = remaining_rx.recv_timeout(Duration::from_millis(100));
                release_tx.send(()).unwrap();
                assert!(
                    remaining.expect("runner query blocked behind task callback") >= 1,
                    "detached callback batch must remain counted"
                );
            });

            runner.wait_for_all_tasks();
            assert_eq!(drain(&mut runner).len(), 2);
            runner.shutdown();
        }
    }

    #[test]
    fn blocked_callback_keeps_wait_and_shutdown_blocked_until_release() {
        for shutdown in [false, true] {
            let mut runner = ThreadedTaskRunner::new(1);
            let (entered_tx, entered_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            runner.enqueue(scheduled(
                Box::new(BlockingCallbackTask {
                    phase: BlockingCallbackPhase::Priority,
                    entered: entered_tx,
                    release: release_rx,
                    blocked_once: false,
                }),
                TaskLane::Parallel,
            ));
            entered_rx.recv_timeout(Duration::from_secs(1)).unwrap();

            let (finished_tx, finished_rx) = mpsc::channel();
            thread::scope(|scope| {
                let runner_ref = &mut runner;
                scope.spawn(move || {
                    if shutdown {
                        runner_ref.shutdown();
                    } else {
                        runner_ref.wait_for_all_tasks();
                    }
                    finished_tx.send(()).unwrap();
                });
                assert!(finished_rx.recv_timeout(Duration::from_millis(50)).is_err());
                release_tx.send(()).unwrap();
                finished_rx.recv_timeout(Duration::from_secs(1)).unwrap();
            });

            if !shutdown {
                runner.shutdown();
            }
            assert_eq!(runner.thread_count(), 0);
        }
    }

    #[test]
    fn priority_and_cancellation_panics_keep_task_ownership_and_phase() {
        for phase in [TaskPanicPhase::Priority, TaskPanicPhase::Cancellation] {
            let mut runner = ThreadedTaskRunner::new(1);
            runner.enqueue(scheduled(
                Box::new(PanicCallbackTask { phase }),
                TaskLane::Parallel,
            ));
            runner.wait_for_all_tasks();

            let completed = drain(&mut runner);
            assert_eq!(completed.len(), 1);
            assert_eq!(
                completed.front().unwrap().status(),
                TaskCompletionStatus::Panicked(phase)
            );
        }
    }

    #[test]
    fn enqueue_does_not_block_on_worker_queue_lock() {
        let runner = ThreadedTaskRunner::new(0);
        let state_guard = runner.shared.lock_state();
        let enqueued = Arc::new(AtomicBool::new(false));

        thread::scope(|scope| {
            let thread_enqueued = enqueued.clone();
            let runner_ref = &runner;
            scope.spawn(move || {
                runner_ref.enqueue(scheduled(Box::new(EmptyTask), TaskLane::Parallel));
                thread_enqueued.store(true, Ordering::SeqCst);
            });

            thread::sleep(Duration::from_millis(50));
            let completed_while_state_was_locked = enqueued.load(Ordering::SeqCst);
            drop(state_guard);

            assert!(
                completed_while_state_was_locked,
                "enqueue should use a staging queue instead of blocking on the worker queue lock"
            );
        });
    }

    #[test]
    fn follow_up_tasks_are_enqueued_when_completed_tasks_are_drained() {
        let mut runner = ThreadedTaskRunner::new(1);
        let order = Arc::new(Mutex::new(Vec::new()));

        runner.enqueue(scheduled(
            Box::new(FollowUpParentTask {
                order: order.clone(),
                follow_up_tasks: vec![scheduled(
                    Box::new(OrderedTask {
                        name: "child",
                        order: order.clone(),
                    }),
                    TaskLane::Parallel,
                )],
            }),
            TaskLane::Parallel,
        ));
        runner.wait_for_all_tasks();

        apply_all(&mut runner);
        runner.wait_for_all_tasks();
        apply_all(&mut runner);

        assert_eq!(*order.lock().unwrap(), vec!["parent", "child"]);
    }

    #[test]
    fn completed_task_preserves_each_follow_up_lane_and_order() {
        let mut runner = ThreadedTaskRunner::new(1);
        let order = Arc::new(Mutex::new(Vec::new()));
        runner.enqueue(scheduled(
            Box::new(FollowUpParentTask {
                order: order.clone(),
                follow_up_tasks: vec![
                    scheduled(
                        Box::new(OrderedTask {
                            name: "serial",
                            order: order.clone(),
                        }),
                        TaskLane::Serial,
                    ),
                    scheduled(
                        Box::new(OrderedTask {
                            name: "parallel",
                            order,
                        }),
                        TaskLane::Parallel,
                    ),
                ],
            }),
            TaskLane::Parallel,
        ));
        runner.wait_for_all_tasks();

        let mut completed = drain(&mut runner).pop_front().unwrap();
        let follow_ups = completed.take_follow_up_tasks();
        assert_eq!(
            follow_ups
                .iter()
                .map(ScheduledTask::lane)
                .collect::<Vec<_>>(),
            vec![TaskLane::Serial, TaskLane::Parallel]
        );
    }

    #[test]
    fn prepared_batch_preserves_fifo_mixed_lanes_and_follow_up_lane() {
        let mut runner = ThreadedTaskRunner::new(1);
        let order = Arc::new(Mutex::new(Vec::new()));
        let mut batch = runner.try_prepare_enqueue(3).unwrap();
        assert!(batch
            .push_reserved(scheduled(
                Box::new(OrderedTask {
                    name: "a",
                    order: order.clone(),
                }),
                TaskLane::Serial,
            ))
            .is_ok());
        assert!(batch
            .push_reserved(scheduled(
                Box::new(FollowUpParentTask {
                    order: order.clone(),
                    follow_up_tasks: vec![scheduled(
                        Box::new(OrderedTask {
                            name: "follow-up",
                            order: order.clone(),
                        }),
                        TaskLane::Serial,
                    )],
                }),
                TaskLane::Parallel,
            ))
            .is_ok());
        assert!(batch
            .push_reserved(scheduled(
                Box::new(OrderedTask {
                    name: "c",
                    order: order.clone(),
                }),
                TaskLane::Serial,
            ))
            .is_ok());

        let wake = runner.link_prepared(batch.try_into_filled().ok().unwrap());
        wake.wake();
        runner.wait_for_all_tasks();
        let mut completed = drain(&mut runner);

        assert_eq!(*order.lock().unwrap(), vec!["a", "parent", "c"]);
        assert_eq!(
            completed
                .iter()
                .map(CompletedTask::lane)
                .collect::<Vec<_>>(),
            vec![TaskLane::Serial, TaskLane::Parallel, TaskLane::Serial]
        );
        let follow_ups = completed[1].take_follow_up_tasks();
        assert_eq!(follow_ups.len(), 1);
        assert_eq!(follow_ups[0].lane(), TaskLane::Serial);
    }

    #[test]
    fn prepared_batch_stays_hidden_until_exact_wake() {
        let mut runner = ThreadedTaskRunner::new(1);
        let counter = Arc::new(Counter::default());
        let mut batch = runner.try_prepare_enqueue(1).unwrap();
        assert!(batch
            .push_reserved(scheduled(
                Box::new(CountingTask::new(counter.clone(), Duration::ZERO)),
                TaskLane::Parallel,
            ))
            .is_ok());
        assert!(batch.is_full());

        let wake = runner.link_prepared(batch.try_into_filled().ok().unwrap());
        thread::sleep(Duration::from_millis(20));
        assert_eq!(counter.completed.load(Ordering::SeqCst), 0);

        wake.wake();
        runner.wait_for_all_tasks();
        assert_eq!(counter.completed.load(Ordering::SeqCst), 1);
        assert_eq!(drain(&mut runner).len(), 1);
    }

    #[test]
    fn prepared_batch_zero_count_links_and_completes_without_waking_workers() {
        let mut runner = ThreadedTaskRunner::new(0);
        let shared = runner.shared.clone();
        let version = shared.work.version();
        let batch = runner.try_prepare_enqueue(0).unwrap();
        let wake = runner.link_prepared(batch.try_into_filled().ok().unwrap());
        assert!(!shared.has_staged_tasks());
        wake.wake();
        assert_eq!(shared.work.version(), version);
        runner.wait_for_all_tasks();
        assert_eq!(runner.remaining_task_count(), 0);
    }

    #[test]
    fn prepared_batch_underfill_returns_the_exact_batch() {
        let runner = ThreadedTaskRunner::new(0);
        let counter = Arc::new(Counter::default());
        let mut batch = runner.try_prepare_enqueue(2).unwrap();
        let first_counter = counter.clone();
        assert!(batch
            .push_reserved(scheduled(
                Box::new(CountingTask::new(first_counter, Duration::ZERO)),
                TaskLane::Parallel,
            ))
            .is_ok());
        let expected = batch.node.tasks[0].task.task() as *const dyn ThreadedTask as *const ();
        let mut batch = batch.try_into_filled().err().unwrap();
        assert!(!batch.is_full());
        assert_eq!(batch.node.tasks.len(), 1);
        assert_eq!(batch.node.tasks[0].task.lane(), TaskLane::Parallel);
        assert_eq!(
            batch.node.tasks[0].task.task() as *const dyn ThreadedTask as *const (),
            expected
        );
        assert!(batch
            .push_reserved(scheduled(
                Box::new(CountingTask::new(counter, Duration::ZERO)),
                TaskLane::Serial,
            ))
            .is_ok());
        assert!(batch.try_into_filled().is_ok());
    }

    #[test]
    fn prepared_batch_overfill_returns_the_exact_task() {
        let runner = ThreadedTaskRunner::new(0);
        let mut batch = runner.try_prepare_enqueue(0).unwrap();
        let task = scheduled(
            Box::new(CountingTask::new(
                Arc::new(Counter::default()),
                Duration::ZERO,
            )),
            TaskLane::Serial,
        );
        let expected = task.task() as *const dyn ThreadedTask as *const ();
        let returned = batch.push_reserved(task).err().unwrap();
        assert_eq!(
            returned.task() as *const dyn ThreadedTask as *const (),
            expected
        );
        assert_eq!(returned.lane(), TaskLane::Serial);
    }

    #[test]
    fn filled_prepared_batch_can_restore_exact_tasks_before_link_without_reordering() {
        let runner = ThreadedTaskRunner::new(0);
        let counter = Arc::new(Counter::default());
        let first = scheduled(
            Box::new(CountingTask::new(counter.clone(), Duration::ZERO)),
            TaskLane::Serial,
        );
        let second = scheduled(
            Box::new(CountingTask::new(counter, Duration::ZERO)),
            TaskLane::Parallel,
        );
        let first_identity = first.task() as *const dyn ThreadedTask as *const ();
        let second_identity = second.task() as *const dyn ThreadedTask as *const ();
        let mut batch = runner.try_prepare_enqueue(2).unwrap();
        assert!(batch.push_reserved(first).is_ok());
        assert!(batch.push_reserved(second).is_ok());
        let filled = batch.try_into_filled().ok().unwrap();

        let mut restored = filled.into_scheduled_tasks();
        assert_eq!(restored.len(), 2);
        let first = restored.next().unwrap();
        assert_eq!(first.lane(), TaskLane::Serial);
        assert_eq!(
            first.task() as *const dyn ThreadedTask as *const (),
            first_identity
        );
        assert_eq!(restored.len(), 1);
        let second = restored.next().unwrap();
        assert_eq!(second.lane(), TaskLane::Parallel);
        assert_eq!(
            second.task() as *const dyn ThreadedTask as *const (),
            second_identity
        );
        assert_eq!(restored.len(), 0);
        assert!(restored.next().is_none());
    }

    #[test]
    fn prepared_batch_injected_failure_is_one_shot_before_ownership() {
        let runner = ThreadedTaskRunner::new(0);
        let version_before = runner.shared.work.version();
        runner.fail_next_prepared_batch_reservation_for_test();
        assert!(matches!(
            runner.try_prepare_enqueue(1),
            Err(PreparedTaskBatchError::Injected)
        ));
        assert!(!runner.shared.has_staged_tasks());
        assert_eq!(runner.remaining_task_count(), 0);
        assert_eq!(runner.shared.work.version(), version_before);
        assert!(runner.try_prepare_enqueue(1).is_ok());
    }

    #[test]
    fn prepared_batch_dropped_wake_cannot_strand_shutdown() {
        let mut runner = ThreadedTaskRunner::new(1);
        let counter = Arc::new(Counter::default());
        let mut batch = runner.try_prepare_enqueue(1).unwrap();
        assert!(batch
            .push_reserved(scheduled(
                Box::new(CountingTask::new(counter.clone(), Duration::ZERO)),
                TaskLane::Parallel,
            ))
            .is_ok());
        let wake = runner.link_prepared(batch.try_into_filled().ok().unwrap());
        drop(wake);
        runner.shutdown();
        assert_eq!(counter.completed.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn worker_checking_the_queue_respects_the_prepared_wake_gate() {
        let mut runner = ThreadedTaskRunner::new(1);
        let shared = runner.shared.clone();
        let (blocker_entered_tx, blocker_entered_rx) = mpsc::channel();
        let (blocker_release_tx, blocker_release_rx) = mpsc::channel();
        let (ordinary_finished_tx, ordinary_finished_rx) = mpsc::channel();
        runner.enqueue(scheduled(
            Box::new(BlockingRunTask {
                entered: blocker_entered_tx,
                release: blocker_release_rx,
            }),
            TaskLane::Parallel,
        ));
        runner.enqueue(scheduled(
            Box::new(SignalTask {
                finished: Some(ordinary_finished_tx),
                ran: None,
            }),
            TaskLane::Parallel,
        ));
        blocker_entered_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();

        let prepared_ran = Arc::new(AtomicBool::new(false));
        let mut batch = runner.try_prepare_enqueue(1).unwrap();
        assert!(batch
            .push_reserved(scheduled(
                Box::new(SignalTask {
                    finished: None,
                    ran: Some(prepared_ran.clone()),
                }),
                TaskLane::Parallel,
            ))
            .is_ok());
        let wake = runner.link_prepared(batch.try_into_filled().ok().unwrap());

        blocker_release_tx.send(()).unwrap();
        ordinary_finished_rx
            .recv_timeout(Duration::from_secs(1))
            .unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while shared.unready_batch_observations.load(Ordering::SeqCst) == 0 {
            assert!(
                std::time::Instant::now() < deadline,
                "worker never observed the linked unready batch"
            );
            thread::yield_now();
        }
        assert!(!prepared_ran.load(Ordering::SeqCst));

        wake.wake();
        runner.wait_for_all_tasks();
        assert!(prepared_ran.load(Ordering::SeqCst));
    }

    #[test]
    fn shutdown_waits_for_running_tasks_and_joins_workers() {
        let mut runner = ThreadedTaskRunner::new(1);
        let counter = Arc::new(Counter::default());

        runner.enqueue(scheduled(
            Box::new(CountingTask::new(
                counter.clone(),
                Duration::from_millis(10),
            )),
            TaskLane::Parallel,
        ));

        runner.shutdown();
        assert_eq!(runner.thread_count(), 0);
        assert_eq!(counter.completed.load(Ordering::SeqCst), 1);
        apply_all(&mut runner);
        assert_eq!(counter.applied.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn priority_recompute_is_throttle_within_the_update_period_single_worker() {
        // With a long priority-update period, the runner must NOT call
        // `priority()` on every worker wake: cached priorities are reused
        // across wakes until the period elapses. This mirrors the C++
        // `_priority_update_period_ms` throttle.
        //
        // Uses a single worker so the count is deterministic: the worker
        // wakes, runs the initial refresh (one priority() per task), picks a
        // task, runs it, returns to the loop. Without throttling it would
        // re-run the refresh on every wake (16+ priority() calls across
        // iterations); with throttling only the initial 16 happen.
        struct PriorityCountTask {
            priority_calls: Arc<AtomicUsize>,
        }
        impl ThreadedTask for PriorityCountTask {
            fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
                TaskRunStatus::Complete {
                    follow_up_tasks: Vec::new(),
                }
            }
            fn priority(&mut self) -> TaskPriority {
                self.priority_calls.fetch_add(1, Ordering::SeqCst);
                TaskPriority::max()
            }
        }

        let mut runner = ThreadedTaskRunner::new(1);
        runner.set_priority_update_period(Duration::from_secs(60));

        let priority_calls = Arc::new(AtomicUsize::new(0));
        let tasks = (0..16)
            .map(|_| {
                scheduled(
                    Box::new(PriorityCountTask {
                        priority_calls: priority_calls.clone(),
                    }),
                    TaskLane::Parallel,
                )
            })
            .collect::<Vec<_>>();
        // Publish one complete batch. Enqueuing one task at a time races the
        // live worker and legitimately creates additional sort epochs, making
        // an exact single-refresh assertion nondeterministic.
        runner.enqueue_many(tasks);

        runner.wait_for_all_tasks();
        apply_all(&mut runner);

        // Single worker + 60 s window ⇒ exactly one priority() per task.
        assert_eq!(
            priority_calls.load(Ordering::SeqCst),
            16,
            "throttled runner should call priority() exactly once per task"
        );
    }

    #[test]
    fn a_zero_priority_update_period_still_runs_tasks() {
        let runner = ThreadedTaskRunner::new(1);
        runner.set_priority_update_period(Duration::ZERO);
        let (finished_tx, finished_rx) = mpsc::channel();
        runner.enqueue(scheduled(
            Box::new(SignalTask {
                finished: Some(finished_tx),
                ran: None,
            }),
            TaskLane::Parallel,
        ));
        assert!(finished_rx.recv_timeout(Duration::from_secs(2)).is_ok());
    }

    #[test]
    fn dropping_a_runner_unregisters_it_without_a_stats_poll() {
        let runner = ThreadedTaskRunner::new(0);
        let shared = runner.shared.clone();
        assert_eq!(Arc::weak_count(&shared), 1);
        drop(runner);
        assert_eq!(Arc::weak_count(&shared), 0);
    }

    #[test]
    fn a_panicked_worker_retires_and_does_not_panic_again_during_unwind() {
        let mut runner = ThreadedTaskRunner::new(0);
        runner.shared.live_workers.store(1, Ordering::SeqCst);
        let worker = LiveWorker {
            shared: runner.shared.clone(),
            counted: true,
        };
        let (unwound_tx, unwound_rx) = mpsc::channel::<()>();
        runner.handles.push(thread::spawn(move || {
            // Locals unwind in reverse order, so the count is already fixed
            // when the signal channel closes.
            let _unwound = unwound_tx;
            let _worker = worker;
            panic!("test worker failed outside a task callback");
        }));
        assert!(matches!(
            unwound_rx.recv_timeout(Duration::from_secs(2)),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
        assert_eq!(runner.shared.live_workers.load(Ordering::SeqCst), 0);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _runner = runner;
            panic!("test caller failed");
        }));
        assert!(result.is_err());
    }

    /// A task of the name it is given, which waits until it is told to end.
    struct StatsProbeTask {
        name: &'static str,
        entered: mpsc::Sender<()>,
        release: mpsc::Receiver<()>,
    }

    impl ThreadedTask for StatsProbeTask {
        fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
            self.entered.send(()).unwrap();
            self.release.recv().unwrap();
            TaskRunStatus::Complete {
                follow_up_tasks: Vec::new(),
            }
        }

        fn debug_name(&self) -> &'static str {
            self.name
        }
    }

    /// The stats once `done` holds for them, or the last ones after a while.
    fn stats_when(done: impl Fn(&RunnersStats) -> bool) -> RunnersStats {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let stats = runners_stats();
            if done(&stats) || Instant::now() >= deadline {
                return stats;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn paused_runner_does_not_strand_global_waiters_or_discard_queued_tasks() {
        let mut runner = ThreadedTaskRunner::new(0);
        let ran = Arc::new(AtomicBool::new(false));
        runner.enqueue(scheduled(
            Box::new(FinishedMarkerTask { ran: ran.clone() }),
            TaskLane::Parallel,
        ));
        let shared = runner.shared.clone();
        let (done, completed) = mpsc::channel();
        let waiter = thread::spawn(move || {
            shared.wait_until_idle();
            let _ = done.send(());
        });
        let result = completed.recv_timeout(Duration::from_secs(2));
        let queued = runner.remaining_task_count();
        runner.set_thread_count(1);
        runner.wait_for_all_tasks();
        waiter.join().unwrap();
        assert!(result.is_ok());
        assert_eq!(queued, 1);
        assert!(ran.load(Ordering::SeqCst));
    }

    #[test]
    fn the_stats_of_the_runners_tell_what_runs() {
        let (meshing_tx, meshing_rx) = mpsc::channel();
        let (meshing_out_tx, meshing_out_rx) = mpsc::channel();
        let (loading_tx, loading_rx) = mpsc::channel();
        let (loading_out_tx, loading_out_rx) = mpsc::channel();
        let meshing = ThreadedTaskRunner::new(1);
        // A runner whose threads were not started has none to tell.
        let unstarted = ThreadedTaskRunner::new(0);

        meshing.enqueue(ScheduledTask::new(
            Box::new(StatsProbeTask {
                name: "MeshBlockTask",
                entered: meshing_tx,
                release: meshing_out_rx,
            }),
            TaskLane::Parallel,
        ));
        let loading = ThreadedTaskRunner::new(1);
        loading.enqueue(ScheduledTask::new(
            Box::new(StatsProbeTask {
                name: "LoadBlockForTerrain",
                entered: loading_tx,
                release: loading_out_rx,
            }),
            TaskLane::Parallel,
        ));
        meshing_rx.recv().unwrap();
        loading_rx.recv().unwrap();

        let stats = stats_when(|stats: &RunnersStats| {
            stats
                .running_task_names
                .iter()
                .filter(|&&name| name == "MeshBlockTask")
                .count()
                >= 1
                && stats
                    .running_task_names
                    .iter()
                    .filter(|&&name| name == "LoadBlockForTerrain")
                    .count()
                    >= 1
        });
        assert!(stats.thread_count >= 2);
        assert!(stats.active_threads >= 2);
        assert!(stats.tasks >= 2);
        assert!(stats.meshing_tasks >= 1);
        assert!(stats.streaming_tasks >= 1);
        assert!(stats.runner_count >= 3);

        meshing_out_tx.send(()).unwrap();
        loading_out_tx.send(()).unwrap();
        meshing.wait_for_all_tasks();
        loading.wait_for_all_tasks();
        wait_for_all_runners();
        let stats = stats_when(|stats: &RunnersStats| {
            !stats.running_task_names.contains(&"MeshBlockTask")
                && !stats.running_task_names.contains(&"LoadBlockForTerrain")
        });
        drop(unstarted);
        assert!(!stats.running_task_names.contains(&"MeshBlockTask"));
    }

    /// Where the time of the threads of a runner goes: waiting for work,
    /// dispatching and inside the tasks, each summed while the times are on,
    /// and none of them while they are off.
    #[test]
    fn the_time_of_the_threads_is_summed_in_three_parts_while_the_times_are_on() {
        let runner = ThreadedTaskRunner::new(1);
        let sleeper = |millis: u64| {
            scheduled(
                Box::new(CountingTask::new(
                    Arc::new(Counter::default()),
                    Duration::from_millis(millis),
                )),
                TaskLane::Parallel,
            )
        };
        let settle = || thread::sleep(Duration::from_millis(10));

        // Off, which the sums are until they are turned on, no thread reads a
        // clock, whatever it does.
        runner.enqueue(sleeper(20));
        runner.wait_for_all_tasks();
        settle();
        assert_eq!(runner.times(), ThreadTimes::default());

        // On. The worker parks again after each task, and a wait that begins
        // from now on is summed as it grows: no task has to end it, so the
        // wait still open counts at each reading up to then.
        runner.set_times_enabled(true);
        runner.enqueue(sleeper(0));
        runner.wait_for_all_tasks();
        settle();
        let before = runner.times();
        thread::sleep(Duration::from_millis(40));
        let open = runner.times();
        let waited = open.parked_usec - before.parked_usec;
        assert!(
            waited >= 40_000,
            "40 ms of a wait no task ended summed {waited} µs of waiting"
        );

        // A task wakes the worker: the wait goes to the sum once, with the
        // time it still had, and the run of the task is summed as well.
        runner.enqueue(sleeper(30));
        runner.wait_for_all_tasks();
        let after = runner.times();
        let again = after.parked_usec.saturating_sub(open.parked_usec);
        assert!(
            again < 40_000,
            "the wait of 50 ms was summed a second time once it ended: {again} µs more"
        );
        let waited = after.parked_usec - before.parked_usec;
        assert!(
            waited >= 40_000,
            "40 ms without work summed {waited} µs of waiting"
        );
        let ran = after.task_usec - before.task_usec;
        assert!(
            ran >= 30_000,
            "a task that slept 30 ms summed {ran} µs inside tasks"
        );
        let dispatched = after.dispatch_usec - before.dispatch_usec;
        assert!(
            dispatched < 30_000,
            "dispatching two tasks summed {dispatched} µs: as much as the task that slept"
        );
        // The engine reads the sums of every runner, these among them.
        let stats = runners_stats();
        assert!(
            stats.parked_usec >= after.parked_usec
                && stats.dispatch_usec >= after.dispatch_usec
                && stats.task_usec >= after.task_usec,
            "the runners summed {:?}, this one {:?}",
            (stats.parked_usec, stats.dispatch_usec, stats.task_usec),
            after
        );

        // Off again: the wait that began while they were on is summed when it
        // ends, and nothing after it is.
        runner.set_times_enabled(false);
        runner.enqueue(sleeper(0));
        runner.wait_for_all_tasks();
        let off = runner.times();
        settle();
        runner.enqueue(sleeper(20));
        runner.wait_for_all_tasks();
        assert_eq!(runner.times(), off);
    }

    /// A wait is summed only while the times are on: one that is open when
    /// they go off is cut there, grows no more, and adds nothing more when it
    /// ends.
    #[test]
    fn a_wait_open_when_the_times_go_off_is_cut_there() {
        let runner = ThreadedTaskRunner::new(1);
        let quick = || {
            scheduled(
                Box::new(CountingTask::new(
                    Arc::new(Counter::default()),
                    Duration::ZERO,
                )),
                TaskLane::Parallel,
            )
        };
        // On. A task wakes the worker, which parks again with its wait told.
        runner.set_times_enabled(true);
        runner.enqueue(quick());
        runner.wait_for_all_tasks();
        thread::sleep(Duration::from_millis(10));
        let before = runner.times().parked_usec;
        thread::sleep(Duration::from_millis(30));
        let waiting = runner.times().parked_usec;
        assert!(
            waiting - before >= 30_000,
            "30 ms of a wait no task ended summed {} µs of waiting",
            waiting - before
        );

        // Off while the wait is open: it counts up to there, and no longer.
        runner.set_times_enabled(false);
        let cut = runner.times().parked_usec;
        thread::sleep(Duration::from_millis(30));
        assert_eq!(
            runner.times().parked_usec,
            cut,
            "a wait counted on while the times were off"
        );

        // It ends with the times off, and adds nothing of what came after.
        runner.enqueue(quick());
        runner.wait_for_all_tasks();
        assert_eq!(runner.times().parked_usec, cut);
    }

    /// The most tasks that waited in the queue of a runner at once: counted
    /// while the times are on, told the same by every read, and forgotten
    /// when asked.
    #[test]
    fn the_queue_peak_is_the_most_that_waited_at_once_while_the_times_are_on() {
        // A runner without threads: nothing runs, and all that comes waits.
        let mut runner = ThreadedTaskRunner::new(0);
        let quick = || scheduled(Box::new(EmptyTask), TaskLane::Parallel);
        // Off, the queue is not watched.
        runner.enqueue_many((0..5).map(|_| quick()));
        assert_eq!(runner.queue_peak(), 0);

        // On, the queue is watched from now: what waited before is counted
        // once more comes, and asking tells the same again.
        runner.set_times_enabled(true);
        assert_eq!(runner.queue_peak(), 0);
        runner.enqueue_many((0..7).map(|_| quick()));
        assert_eq!(runner.queue_peak(), 12);
        assert_eq!(runner.queue_peak(), 12);
        runner.reset_queue_peak();
        assert_eq!(runner.queue_peak(), 0);

        // A task cancelled before its run ends without being picked, and one
        // that runs: neither waits once the threads took them, and what ran
        // is no peak.
        runner.enqueue(scheduled(
            Box::new(CancelledTask {
                ran: Arc::new(AtomicBool::new(false)),
                applied: Arc::new(AtomicBool::new(false)),
            }),
            TaskLane::Parallel,
        ));
        runner.enqueue_many((0..3).map(|_| quick()));
        assert_eq!(runner.queue_peak(), 16);
        runner.set_thread_count(1);
        runner.wait_for_all_tasks();
        assert_eq!(drain(&mut runner).len(), 16);
        assert_eq!(runner.queue_peak(), 16);
        assert_eq!(runner.shared.times.queued.load(Ordering::SeqCst), 0);

        // A task picked and postponed waits again, and is waited for no more
        // than it was: the queue comes back to none once it is done.
        runner.reset_queue_peak();
        runner.enqueue(scheduled(
            Box::new(PostponedTask {
                attempts: Arc::new(AtomicUsize::new(0)),
            }),
            TaskLane::Parallel,
        ));
        runner.wait_for_all_tasks();
        assert_eq!(runner.queue_peak(), 1);
        assert_eq!(runner.shared.times.queued.load(Ordering::SeqCst), 0);

        // Off again, the peak watched is forgotten, and the queue is not
        // watched.
        runner.set_times_enabled(false);
        assert_eq!(runner.queue_peak(), 0);
        runner.enqueue_many((0..4).map(|_| quick()));
        assert_eq!(runner.queue_peak(), 0);
        runner.wait_for_all_tasks();
    }

    /// Resizing waits for no task. With a task blocked, the count changes at
    /// once, and the workers too many leave once the task is over.
    #[test]
    fn a_resize_waits_for_no_task() {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let mut runner = ThreadedTaskRunner::new(3);
        runner.enqueue(ScheduledTask::new(
            Box::new(BlockingRunTask {
                entered: entered_tx,
                release: release_rx,
            }),
            TaskLane::Parallel,
        ));
        entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();

        let started = Instant::now();
        runner.set_thread_count(1);
        assert!(started.elapsed() < Duration::from_secs(5));
        assert_eq!(runner.thread_count(), 1);
        // One thread is busy with the blocked task: the two others leave.
        let deadline = Instant::now() + Duration::from_secs(10);
        while runner.shared.live_workers.load(Ordering::SeqCst) > 2 {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }

        runner.set_thread_count(2);
        assert_eq!(runner.thread_count(), 2);
        release_tx.send(()).unwrap();
        runner.wait_for_all_tasks();
        while runner.shared.live_workers.load(Ordering::SeqCst) > 2 {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(drain(&mut runner).len(), 1);

        // A runner whose threads all left starts again.
        runner.shutdown();
        assert_eq!(runner.thread_count(), 0);
        runner.set_thread_count(1);
        runner.enqueue(ScheduledTask::new(
            Box::new(FinishedMarkerTask {
                ran: Arc::new(AtomicBool::new(false)),
            }),
            TaskLane::Parallel,
        ));
        runner.wait_for_all_tasks();
        assert_eq!(drain(&mut runner).len(), 1);
    }

    /// A worker leaving and a resize update the counts under the same lock.
    /// Repeated quick pauses and raises must leave exactly the requested count.
    #[test]
    fn quick_pauses_and_raises_leave_the_wanted_workers() {
        let mut runner = ThreadedTaskRunner::new(6);
        for _ in 0..200 {
            runner.set_thread_count(0);
            runner.set_thread_count(6);
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while runner.shared.live_workers.load(Ordering::SeqCst) < 6 {
            assert!(
                Instant::now() < deadline,
                "{} workers live",
                runner.shared.live_workers.load(Ordering::SeqCst)
            );
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(runner.shared.live_workers.load(Ordering::SeqCst), 6);
        for _ in 0..12 {
            runner.enqueue(ScheduledTask::new(
                Box::new(FinishedMarkerTask {
                    ran: Arc::new(AtomicBool::new(false)),
                }),
                TaskLane::Parallel,
            ));
        }
        runner.wait_for_all_tasks();
        assert_eq!(drain(&mut runner).len(), 12);
        runner.shutdown();
    }
}
