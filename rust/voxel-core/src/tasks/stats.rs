//! Tasks of the process that no runner tells about: those generating voxels.
//!
//! A task that meshes, loads or saves is told by its name, which its runner
//! reports ([`runners_stats`](super::runners_stats)). A generation is part of
//! such a task, so it is counted where the generator is called.

use std::sync::atomic::{AtomicIsize, Ordering};

/// Tasks generating voxels.
static GENERATING: AtomicIsize = AtomicIsize::new(0);

/// Counts a task generating voxels, until dropped.
#[must_use]
pub struct Generating;

impl Generating {
    pub fn start() -> Self {
        GENERATING.fetch_add(1, Ordering::Relaxed);
        Self
    }
}

impl Drop for Generating {
    fn drop(&mut self) {
        GENERATING.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Tasks generating voxels right now.
pub fn generating_count() -> usize {
    usize::try_from(GENERATING.load(Ordering::Relaxed)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_generation_is_counted_while_it_lasts() {
        let before = generating_count();
        let first = Generating::start();
        let second = Generating::start();
        assert_eq!(generating_count(), before + 2);
        drop(first);
        assert_eq!(generating_count(), before + 1);
        drop(second);
        assert_eq!(generating_count(), before);
    }
}
