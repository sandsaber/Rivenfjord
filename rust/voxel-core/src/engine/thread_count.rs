//! How many threads the task pools of the terrains have.
//!
//! Upstream has one pool for all its volumes, in the `VoxelEngine` singleton.
//! A terrain of this port has a pool of its own, and this is where they all
//! take the same count from: the one that was set, or an automatic one.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// The least count a pool has.
const MINIMUM: usize = 1;
/// Threads left to the rest of the program, when there are enough.
const MARGIN_BELOW_MAX: usize = 1;
/// The part of the machine's threads a pool tries to use.
const RATIO_OVER_MAX: f32 = 0.5;

/// Threads a pool has when none was set. Matches what the engine of upstream
/// picks for its own: half the threads of the machine, rounded, and at least
/// one, leaving one to the rest of the program when there are three or more.
pub fn automatic_thread_count() -> usize {
    // Every terrain checks this on every frame. Querying CPU affinity and
    // cgroup quotas there costs more than an idle terrain update. Sample once
    // at startup, as upstream does. Explicit pool resizing stays live.
    static AUTOMATIC: OnceLock<usize> = OnceLock::new();
    *AUTOMATIC.get_or_init(|| thread_count_for_hardware(hardware_threads()))
}

/// [`automatic_thread_count`](self) for a machine of `hardware_threads` threads.
pub fn thread_count_for_hardware(hardware_threads: usize) -> usize {
    let by_ratio = (RATIO_OVER_MAX * hardware_threads as f32).round().max(1.0) as usize;
    let maximum = hardware_threads
        .saturating_sub(MARGIN_BELOW_MAX)
        .max(MINIMUM);
    by_ratio.clamp(MINIMUM, maximum)
}

/// Threads the machine gives this process: what the standard library finds
/// with the CPU affinity mask and the quota of the cgroup of the process, and
/// one when it finds none. [`automatic_thread_count`] is taken from them.
pub fn hardware_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

/// Zero while the pools take [`automatic_thread_count`].
static SET_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Threads the pools have: the count that was set, or the automatic one.
pub fn thread_count() -> usize {
    match SET_COUNT.load(Ordering::Relaxed) {
        0 => automatic_thread_count(),
        set => set,
    }
}

/// The count that was set, when one was.
pub fn set_thread_count_value() -> Option<usize> {
    match SET_COUNT.load(Ordering::Relaxed) {
        0 => None,
        set => Some(set),
    }
}

/// Sets how many threads the pools have. A terrain gives its pool that many
/// when it next updates, and one made from now on starts with it. Zero sets
/// none: the pools take [`automatic_thread_count`] again.
pub fn set_thread_count(count: usize) {
    SET_COUNT.store(stored_count(count), Ordering::Relaxed);
}

/// What [`set_thread_count`] keeps of a count: zero stays zero, which is no
/// count, and any other is a count a pool can have.
fn stored_count(count: usize) -> usize {
    match count {
        0 => 0,
        set => set.max(MINIMUM),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_the_threads_rounded_and_one_left_to_the_rest() {
        assert_eq!(thread_count_for_hardware(1), 1);
        assert_eq!(thread_count_for_hardware(2), 1);
        assert_eq!(thread_count_for_hardware(3), 2);
        assert_eq!(thread_count_for_hardware(4), 2);
        assert_eq!(thread_count_for_hardware(6), 3);
        assert_eq!(thread_count_for_hardware(8), 4);
        assert_eq!(thread_count_for_hardware(12), 6);
        assert_eq!(thread_count_for_hardware(16), 8);
        assert_eq!(thread_count_for_hardware(32), 16);
        // One that is no machine still gives one thread.
        assert_eq!(thread_count_for_hardware(0), 1);
        assert_eq!(thread_count_for_hardware(1 << 40), 1 << 39);
    }

    /// Zero is kept as no count, so a script can return the pools to the
    /// automatic one; any other count is one a pool can have.
    #[test]
    fn zero_is_kept_as_no_count_and_another_is_at_least_one() {
        assert_eq!(stored_count(0), 0);
        assert_eq!(stored_count(1), 1);
        assert_eq!(stored_count(7), 7);
    }

    #[test]
    fn the_automatic_count_is_one_a_machine_can_give() {
        let automatic = automatic_thread_count();
        let hardware = hardware_threads();
        assert_eq!(automatic, thread_count_for_hardware(hardware));
        assert!(automatic >= 1 && automatic <= hardware);
    }

    /// No test sets the count, since they run together: what a terrain does
    /// with a count is checked in Godot, where nothing else runs.
    #[test]
    fn the_pools_take_the_automatic_count_unless_one_was_set() {
        match set_thread_count_value() {
            Some(set) => assert_eq!(thread_count(), set),
            None => assert_eq!(thread_count(), automatic_thread_count()),
        }
    }
}
