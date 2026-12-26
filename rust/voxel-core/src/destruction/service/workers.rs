//! Bounded CPU queue. Admission, dequeue and completion update the same
//! counters as the work list. No lock is held during work or result delivery.
use std::collections::VecDeque;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const MAX_INPUT_BYTES: usize = 256 * 1024 * 1024;
const MAX_WAITING: usize = 32;

/// One coherent snapshot since pool creation. Completed includes jobs that
/// returned an application error or whose receiver left. Durations are sums
/// over terminated jobs, including unwinds, and can overlap across threads.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorkerStats {
    pub threads: usize,
    pub queued: usize,
    pub running: usize,
    pub input_bytes: usize,
    pub peak_queued: usize,
    pub peak_running: usize,
    pub peak_input_bytes: usize,
    pub submitted: u64,
    pub completed: u64,
    pub panicked: u64,
    pub delivery_panics: u64,
    pub rejected_full: u64,
    pub rejected_bytes: u64,
    pub queue_wait: Duration,
    pub execution: Duration,
}

type Task = Box<dyn FnOnce(&Queue, Instant, Duration) + Send>;

struct Job {
    queued_at: Instant,
    run: Task,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<Job>,
    stats: WorkerStats,
    closing: bool,
}

#[derive(Default)]
struct Queue {
    inner: Mutex<State>,
    ready: Condvar,
}

impl Queue {
    fn consume(&self) {
        loop {
            let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            while state.waiting.is_empty() && !state.closing {
                state = self.ready.wait(state).unwrap_or_else(|e| e.into_inner());
            }
            let Some(job) = state.waiting.pop_front() else {
                return;
            };
            let stats = &mut state.stats;
            stats.queued -= 1;
            stats.running += 1;
            stats.peak_running = stats.peak_running.max(stats.running);
            drop(state);
            let start = Instant::now();
            // The task accounts for a computation panic before delivery.
            // A dropped receiver can also run arbitrary Drop code on this
            // thread. Do not lose the consumer and strand the next ticket.
            if catch_unwind(AssertUnwindSafe(|| {
                (job.run)(self, start, start.duration_since(job.queued_at));
            }))
            .is_err()
            {
                self.inner
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .stats
                    .delivery_panics += 1;
            }
        }
    }

    fn finish(&self, bytes: usize, wait: Duration, elapsed: Duration, panicked: bool) {
        let mut state = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let stats = &mut state.stats;
        stats.running -= 1;
        stats.input_bytes -= bytes;
        stats.completed += u64::from(!panicked);
        stats.panicked += u64::from(panicked);
        stats.queue_wait += wait;
        stats.execution += elapsed;
    }
}

pub struct Workers {
    queue: Arc<Queue>,
    handles: Vec<thread::JoinHandle<()>>,
}

impl Workers {
    pub fn new(threads: usize) -> Result<Self, &'static str> {
        let threads = threads.clamp(1, 8);
        let mut pool = Self {
            queue: Arc::default(),
            handles: Vec::with_capacity(threads),
        };
        pool.queue
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .stats
            .threads = threads;
        for i in 0..threads {
            let queue = pool.queue.clone();
            let handle = thread::Builder::new()
                .name(format!("RivenBake-{i}"))
                .spawn(move || queue.consume())
                .map_err(|_| "could not start destruction worker")?;
            pool.handles.push(handle);
        }
        Ok(pool)
    }

    pub fn stats(&self) -> WorkerStats {
        self.queue
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .stats
    }

    pub fn submit<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Result<mpsc::Receiver<T>, &'static str> {
        self.submit_sized(0, job)
    }

    pub fn submit_sized<T: Send + 'static>(
        &self,
        bytes: usize,
        job: impl FnOnce() -> T + Send + 'static,
    ) -> Result<mpsc::Receiver<T>, &'static str> {
        self.submit_owned(bytes, job, |run| run())
            .map_err(|(error, _)| error)
    }

    /// Return the original input on refusal. Admission and ownership transfer
    /// take place under one lock, without running user code on the producer.
    pub fn submit_owned<I: Send + 'static, T: Send + 'static>(
        &self,
        bytes: usize,
        input: I,
        job: impl FnOnce(I) -> T + Send + 'static,
    ) -> Result<mpsc::Receiver<T>, (&'static str, I)> {
        let mut state = self.queue.inner.lock().unwrap_or_else(|e| e.into_inner());
        // The workers leave once this is set. A job admitted afterwards would
        // only be dropped with the queue.
        if state.closing {
            return Err(("destruction workers are stopping", input));
        }
        let stats = &mut state.stats;
        if bytes > MAX_INPUT_BYTES - stats.input_bytes {
            stats.rejected_bytes += 1;
            return Err(("destruction queue byte limit exceeded", input));
        }
        if stats.queued == MAX_WAITING {
            stats.rejected_full += 1;
            return Err(("destruction queue full", input));
        }
        let (tx, rx) = mpsc::channel();
        let run = Box::new(move |queue: &Queue, start: Instant, wait: Duration| {
            // A panic disconnects this ticket, without permanently shrinking
            // the pool. Return the input budget before waking the consumer.
            let result = catch_unwind(AssertUnwindSafe(|| job(input)));
            queue.finish(bytes, wait, start.elapsed(), result.is_err());
            if let Ok(value) = result {
                let _ = tx.send(value);
            }
        });
        stats.submitted += 1;
        stats.queued += 1;
        stats.input_bytes += bytes;
        stats.peak_queued = stats.peak_queued.max(stats.queued);
        stats.peak_input_bytes = stats.peak_input_bytes.max(stats.input_bytes);
        state.waiting.push_back(Job {
            queued_at: Instant::now(),
            run,
        });
        drop(state);
        self.queue.ready.notify_one();
        Ok(rx)
    }
}

impl Drop for Workers {
    fn drop(&mut self) {
        self.queue
            .inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .closing = true;
        self.queue.ready.notify_all();
        // The last Arc can belong to a running job. Its siblings might need
        // its reply to finish. In this case each consumer owns the queue until
        // drained. The external shutdown path always joins all workers.
        let current = thread::current().id();
        if self.handles.iter().any(|h| h.thread().id() == current) {
            return;
        }
        for handle in self.handles.drain(..) {
            let _ = handle.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_admission_budget_recovers_before_delivery() {
        let workers = Workers::new(1).unwrap();
        let (started, ready) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let rx = workers
            .submit_sized(MAX_INPUT_BYTES - MAX_WAITING, move || {
                started.send(()).unwrap();
                resume.recv().unwrap();
            })
            .unwrap();
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        let tickets: Vec<_> = (0..MAX_WAITING)
            .map(|i| workers.submit_sized(1, move || i).unwrap())
            .collect();
        let input = vec![1u8, 2, 3];
        let allocation = input.as_ptr();
        let (error, input) = workers.submit_owned(1, input, |x| x).unwrap_err();
        assert_eq!(error, "destruction queue byte limit exceeded");
        let (error, input) = workers.submit_owned(0, input, |x| x).unwrap_err();
        assert_eq!(error, "destruction queue full");
        assert_eq!(input.as_ptr(), allocation);
        let s = workers.stats();
        assert_eq!(
            (s.running, s.queued, s.input_bytes),
            (1, MAX_WAITING, MAX_INPUT_BYTES)
        );
        assert_eq!((s.rejected_bytes, s.rejected_full), (1, 1));
        release.send(()).unwrap();
        rx.recv().unwrap();
        for (i, ticket) in tickets.into_iter().enumerate() {
            assert_eq!(ticket.recv().unwrap(), i);
        }
        let s = workers.stats();
        assert_eq!((s.running, s.queued, s.input_bytes), (0, 0, 0));
        assert_eq!(s.submitted, s.completed);
        assert_eq!(
            (s.peak_running, s.peak_queued, s.peak_input_bytes),
            (1, MAX_WAITING, MAX_INPUT_BYTES)
        );
        assert!(!s.execution.is_zero() && !s.queue_wait.is_zero());
        let ticket = workers.submit_owned(input.len(), input, |x| x).unwrap();
        assert_eq!(ticket.recv().unwrap(), [1, 2, 3]);
        workers
            .submit_sized(MAX_INPUT_BYTES, || ())
            .unwrap()
            .recv()
            .unwrap();
    }

    #[test]
    fn a_pool_that_is_stopping_refuses_new_work() {
        let workers = Workers::new(1).unwrap();
        workers.queue.inner.lock().unwrap().closing = true;
        assert_eq!(
            workers.submit(|| 1).unwrap_err(),
            "destruction workers are stopping"
        );
        assert_eq!(
            workers.submit_sized(8, || 1).unwrap_err(),
            "destruction workers are stopping"
        );
        assert_eq!(workers.stats().submitted, 0);
        assert_eq!(workers.stats().input_bytes, 0);
    }

    #[test]
    fn dropping_the_last_pool_owner_inside_a_job_does_not_join_its_dependent() {
        let pool = Arc::new(Workers::new(2).unwrap());
        let owner = pool.clone();
        let (go, wait) = mpsc::channel();
        let first = pool
            .submit(move || {
                wait.recv().unwrap();
                drop(owner);
                41
            })
            .unwrap();
        let second = pool
            .submit(move || first.recv_timeout(Duration::from_secs(3)).map(|n| n + 1))
            .unwrap();
        drop(pool);
        go.send(()).unwrap();
        assert_eq!(second.recv_timeout(Duration::from_secs(5)).unwrap(), Ok(42));
    }

    #[test]
    fn an_unclaimed_result_with_a_panicking_destructor_cannot_strand_other_tickets() {
        struct Broken;
        impl Drop for Broken {
            fn drop(&mut self) {
                panic!("abandoned output");
            }
        }
        let workers = Workers::new(1).unwrap();
        let (go, wait) = mpsc::channel();
        let first = workers
            .submit(move || {
                wait.recv().unwrap();
                Broken
            })
            .unwrap();
        drop(first);
        let next = workers.submit(|| 42).unwrap();
        go.send(()).unwrap();
        assert_eq!(next.recv_timeout(Duration::from_secs(3)), Ok(42));
        assert_eq!(workers.stats().delivery_panics, 1);
    }

    #[test]
    fn disconnected_ticket_and_panic_leave_the_worker_available() {
        let workers = Workers::new(1).unwrap();
        drop(workers.submit(|| 7).unwrap());
        let bad = workers
            .submit_sized(MAX_INPUT_BYTES, || panic!("test worker unwind"))
            .unwrap();
        assert!(bad.recv().is_err());
        let good = workers.submit_sized(MAX_INPUT_BYTES, || 23).unwrap();
        assert_eq!(good.recv().unwrap(), 23);
        let s = workers.stats();
        assert_eq!(
            (s.submitted, s.completed, s.panicked, s.input_bytes),
            (3, 2, 1, 0)
        );
        let last = workers.submit(|| 29).unwrap();
        drop(workers);
        assert_eq!(last.recv().unwrap(), 29);
    }
}
