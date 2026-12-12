//! Non-blocking saves using the terrain's existing serial I/O lane.
//! A ticket never owns a voxel buffer and never calls into the terrain.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Completion of exactly the generations captured by one save request.
/// A write is complete only after the stream has acknowledged its checkpoint.
#[derive(Debug)]
pub struct SaveProgress {
    total: usize,
    remaining: AtomicUsize,
    aborted: AtomicBool,
}

impl SaveProgress {
    pub fn total(&self) -> usize {
        self.total
    }

    pub fn remaining(&self) -> usize {
        self.remaining.load(Ordering::Acquire)
    }

    pub fn aborted(&self) -> bool {
        self.aborted.load(Ordering::Acquire)
    }
}

/// One observer per journal generation. Losing a terrain with outstanding
/// work must never leave a script polling a tracker forever.
pub(super) struct TrackedSave {
    key: SaveKey,
    progress: Arc<SaveProgress>,
    acknowledged: bool,
}

impl Drop for TrackedSave {
    fn drop(&mut self) {
        if !self.acknowledged {
            self.progress.aborted.store(true, Ordering::Release);
        }
        self.progress.remaining.fetch_sub(1, Ordering::Release);
    }
}

impl SaveJournalEntry {
    fn newest_generation(&self) -> Option<u64> {
        self.queued_newer
            .back()
            .map(|save| save.meta.generation)
            .or_else(|| self.active_meta().map(|meta| meta.generation))
            .or_else(|| self.written_unflushed.as_ref().map(|save| save.generation))
    }

    fn oldest_generation(&self) -> Option<u64> {
        self.written_unflushed
            .as_ref()
            .map(|save| save.generation)
            .or_else(|| self.active_meta().map(|meta| meta.generation))
            .or_else(|| self.queued_newer.front().map(|save| save.meta.generation))
    }

    fn retries_exhausted(&self) -> bool {
        matches!(&self.active, Some(ActiveSaveAttempt::Pending(save))
            if save.meta.retry_count >= MAX_AUTOMATIC_SAVE_ATTEMPTS)
    }
}

impl VoxelTerrainCore {
    /// Capture resident edits atomically and enqueue writes without waiting
    /// for unrelated generation, meshing, or stream I/O. Repeated calls do
    /// not count a generation already being tracked. Later edits to the same
    /// block get distinct journal generations and distinct completion times.
    pub fn queue_modified_blocks(&mut self) -> Result<Arc<SaveProgress>, SaveFlushError> {
        if self.shut_down || self.shutdown_epoch.is_some() {
            return Err(SaveFlushError::SaveAdmission {
                error: VoxelTerrainRuntimeError::ShutdownRetryPending,
            });
        }
        if let Some(operation) = self.first_indeterminate_persistence_operation() {
            return Err(SaveFlushError::IndeterminatePersistence { operation });
        }
        if let Some(error) = &self.save_dispatch_error {
            return Err(SaveFlushError::SaveAdmission {
                error: error.clone(),
            });
        }
        if let Some(failure) = self.retained_save_admission_failures.front() {
            return Err(SaveFlushError::SaveAdmission {
                error: failure.error.clone(),
            });
        }

        // Reauthorize exhausted attempts only on an explicit request.
        // Leave the previous failed ticket terminal even after a retry.
        self.update_save_progress(false);
        let retry_checkpoint = self
            .save_checkpoint_in_flight
            .as_ref()
            .is_some_and(|checkpoint| {
                checkpoint.state == CheckpointAttemptState::Pending
                    && checkpoint.retry_count >= checkpoint.max_attempts
            });
        let recover = self.automatic_save_checkpoint_blocked
            || self
                .save_journal
                .values()
                .any(SaveJournalEntry::retries_exhausted);
        if self.variable_lod.is_none() {
            if retry_checkpoint {
                self.try_run_fixed_transaction_with_checkpoint(FixedCheckpointRequest {
                    origin: CheckpointOrigin::Automatic,
                    max_attempts: MAX_AUTOMATIC_CHECKPOINT_ATTEMPTS,
                    record_per_block_failure: false,
                    reset_pending_retry_count: true,
                })
                .map_err(map_fixed_durability_error)?;
            }
            if recover {
                self.try_run_fixed_transaction_with_persistence_recovery(
                    FixedPersistenceRecoveryRequest {
                        reset_pending_save_failures: true,
                        authorize_automatic_checkpoint: true,
                    },
                )
                .map_err(map_fixed_durability_error)?;
            }
            self.try_run_fixed_transaction_capturing_resident(&[], false, false, false)
                .map_err(map_fixed_durability_error)?;
        } else {
            self.try_capture_variable_resident_saves(false)
                .map_err(map_fixed_durability_error)?;
            if retry_checkpoint {
                if let Some(checkpoint) = self.save_checkpoint_in_flight.as_mut() {
                    checkpoint.retry_count = 0;
                }
                self.dispatch_pending_checkpoint();
            }
            if recover {
                self.automatic_save_checkpoint_blocked = false;
                for entry in self.save_journal.values_mut() {
                    if let Some(ActiveSaveAttempt::Pending(pending)) = &mut entry.active {
                        pending.meta.retry_count = 0;
                        pending.meta.last_error = None;
                    }
                }
            }
            self.dispatch_queued_saves_except(&[]);
        }

        let targets = self
            .save_journal
            .iter()
            .filter_map(|(&key, entry)| {
                let generation = entry.newest_generation()?;
                (!self.tracked_saves.contains_key(&generation)).then_some((key, generation))
            })
            .collect::<Vec<_>>();
        let progress = Arc::new(SaveProgress {
            total: targets.len(),
            remaining: AtomicUsize::new(targets.len()),
            aborted: AtomicBool::new(false),
        });
        for (key, generation) in targets {
            self.tracked_saves.insert(
                generation,
                TrackedSave {
                    key,
                    progress: progress.clone(),
                    acknowledged: false,
                },
            );
        }
        self.update_save_progress(false);
        Ok(progress)
    }

    pub fn has_tracked_saves(&self) -> bool {
        !self.tracked_saves.is_empty()
    }

    pub(super) fn tracked_checkpoint_needed(&self) -> bool {
        !self.shutdown_in_progress && self.has_tracked_saves()
    }

    /// Advance the serial save lane while viewer processing is paused.
    /// Completed paging events stay queued for the next normal update.
    pub fn poll_tracked_saves(&mut self) -> Result<(), VoxelTerrainRuntimeError> {
        if !self.has_tracked_saves() {
            return Ok(());
        }
        let result = if self.variable_lod.is_none() {
            self.try_run_fixed_transaction(&[], false, false)
        } else {
            if !self.legacy_task_admission_retry.is_empty() {
                self.legacy_link_or_retain_task_batch(Vec::new());
            }
            self.try_drain_completion_work().map(|()| {
                self.checkpoint_acknowledged_saves_if_needed();
            })
        };
        self.update_save_progress(result.is_err());
        result
    }

    pub(super) fn update_save_progress(&mut self, abort_outstanding: bool) {
        if !self.has_tracked_saves() {
            return;
        }
        let blocked = abort_outstanding
            || self.save_dispatch_error.is_some()
            || self.automatic_save_checkpoint_blocked
            || self.first_indeterminate_persistence_operation().is_some()
            || self
                .save_checkpoint_in_flight
                .as_ref()
                .is_some_and(|checkpoint| {
                    checkpoint.state == CheckpointAttemptState::Pending
                        && checkpoint.retry_count >= checkpoint.max_attempts
                });
        self.tracked_saves.retain(|&generation, tracked| {
            let entry = self.save_journal.get(&tracked.key);
            // The serial lane retires generations in order, and only after
            // the checkpoint has succeeded. A later owner can already be live.
            if entry
                .and_then(SaveJournalEntry::oldest_generation)
                .is_none_or(|oldest| oldest > generation)
            {
                tracked.acknowledged = true;
                return false;
            }
            !blocked && !entry.is_some_and(SaveJournalEntry::retries_exhausted)
        });
    }
}
