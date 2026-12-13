//! Shared limit for object jobs that can split independent portions of their
//! work. The calling thread always participates and can drain the entire queue.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

static ACTIVE: AtomicUsize = AtomicUsize::new(0);

pub(super) struct Helpers(usize);

impl Helpers {
    pub fn reserve(desired_threads: usize, limit: usize) -> Self {
        if desired_threads < 2 || cfg!(target_arch = "wasm32") {
            return Self(0);
        }
        let cap = thread::available_parallelism()
            .map_or(1, usize::from)
            .div_ceil(2)
            .min(limit)
            .saturating_sub(1);
        let mut added = 0;
        let _ = ACTIVE.try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
            added = cap.saturating_sub(used).min(desired_threads - 1);
            Some(used + added)
        });
        Self(added)
    }

    pub fn threads(&self) -> usize {
        self.0 + 1
    }

    /// The workers claim pieces from a shared iterator, so a failed spawn
    /// leaves the remaining participants with exactly the same work.
    pub fn run(
        &self,
        name: &str,
        worker: impl Fn() -> Result<(), &'static str> + Sync,
    ) -> Result<(), &'static str> {
        thread::scope(|scope| {
            let mut jobs = Vec::with_capacity(self.0);
            for _ in 0..self.0 {
                let Ok(job) = thread::Builder::new()
                    .name(name.to_owned())
                    .spawn_scoped(scope, &worker)
                else {
                    break;
                };
                jobs.push(job);
            }
            let mut result = worker();
            for job in jobs {
                result = result.and(job.join().unwrap_or(Err("object worker stopped")));
            }
            result
        })
    }
}

impl Drop for Helpers {
    fn drop(&mut self) {
        if self.0 != 0 {
            ACTIVE.fetch_sub(self.0, Ordering::Relaxed);
        }
    }
}
