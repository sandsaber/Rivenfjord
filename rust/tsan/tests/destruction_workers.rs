//! The destruction worker queue under contention: parallel lanes that
//! abandon tickets and panic, statistics read while jobs finish, and a pool
//! shut down while its jobs are still running.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Barrier};
use std::time::{Duration, Instant};
use voxel_core::destruction::service::{WorkerStats, Workers};

const TIMEOUT: Duration = Duration::from_secs(60);

fn settled(stats: &WorkerStats) -> bool {
    stats.queued == 0 && stats.running == 0 && stats.input_bytes == 0
}

fn wait_until(mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + TIMEOUT;
    while !condition() {
        assert!(Instant::now() < deadline, "the worker queue did not settle");
        std::thread::yield_now();
    }
}

#[test]
fn parallel_lanes_with_abandoned_and_panicking_jobs_balance() {
    let pool = Arc::new(Workers::new(4).unwrap());
    let start = Barrier::new(5);
    let tickets = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for lane in 0..4 {
            let pool = pool.clone();
            let start = &start;
            let tickets = &tickets;
            scope.spawn(move || {
                start.wait();
                for i in 0..48 {
                    // A lane may refuse a burst; a refusal is not a ticket.
                    let unwinds = (lane + i) % 5 == 0 && i % 2 == 0;
                    let ticket = if (lane + i) % 5 == 0 {
                        pool.submit(move || {
                            if unwinds {
                                panic!("unwinding job");
                            }
                            i
                        })
                    } else {
                        pool.submit_sized(1 << (i % 10), move || i)
                    };
                    let Ok(ticket) = ticket else {
                        continue;
                    };
                    tickets.fetch_add(1, Ordering::Relaxed);
                    if (lane + i) % 3 == 0 {
                        // The receiver leaves before the worker replies.
                        continue;
                    }
                    // A computation panic disconnects its ticket.
                    assert_eq!(
                        ticket.recv_timeout(TIMEOUT),
                        if unwinds {
                            Err(mpsc::RecvTimeoutError::Disconnected)
                        } else {
                            Ok(i)
                        }
                    );
                    let _ = pool.stats();
                }
            });
        }
        start.wait();
    });
    wait_until(|| settled(&pool.stats()));
    let stats = pool.stats();
    assert_eq!(stats.threads, 4);
    assert_eq!(stats.submitted, tickets.load(Ordering::Relaxed) as u64);
    assert_eq!(stats.submitted, stats.completed + stats.panicked);
    assert!(stats.panicked > 0 && stats.delivery_panics == 0);
    assert_eq!(
        stats.rejected_bytes, 0,
        "the lanes never near the byte limit"
    );
    assert!(stats.peak_running <= 4);
    assert!(stats.peak_queued <= 32);
    assert!(stats.peak_input_bytes <= 256 * 1024 * 1024);
    // The pool still takes work after the storm.
    assert_eq!(pool.submit(|| 7).unwrap().recv_timeout(TIMEOUT), Ok(7));
}

#[test]
fn external_shutdown_drains_jobs_that_are_still_running() {
    let pool = Workers::new(3).unwrap();
    let gate = Arc::new(Barrier::new(4));
    let tickets: Vec<_> = (0..3)
        .map(|i| {
            let gate = gate.clone();
            pool.submit_sized(1024, move || {
                gate.wait();
                i
            })
            .unwrap()
        })
        .collect();
    let last = pool.submit_sized(64, || 3).unwrap();
    wait_until(|| pool.stats().running == 3);
    assert_eq!(pool.stats().input_bytes, 3 * 1024 + 64);
    gate.wait();
    drop(pool);
    for (i, ticket) in tickets.into_iter().enumerate() {
        assert_eq!(ticket.recv_timeout(TIMEOUT).unwrap(), i);
    }
    assert_eq!(last.recv_timeout(TIMEOUT).unwrap(), 3);
}

#[test]
fn last_owner_released_inside_a_job_lets_its_dependent_finish() {
    let pool = Arc::new(Workers::new(2).unwrap());
    let owner = pool.clone();
    let (go, wait) = mpsc::channel();
    let first = pool
        .submit(move || {
            wait.recv_timeout(TIMEOUT).unwrap();
            drop(owner);
            41
        })
        .unwrap();
    let second = pool
        .submit(move || first.recv_timeout(TIMEOUT).map(|n| n + 1))
        .unwrap();
    drop(pool);
    go.send(()).unwrap();
    assert_eq!(second.recv_timeout(TIMEOUT).unwrap(), Ok(42));
}
