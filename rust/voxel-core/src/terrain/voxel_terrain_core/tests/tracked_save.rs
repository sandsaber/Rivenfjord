use super::*;

fn edit(core: &mut VoxelTerrainCore, value: u64) {
    assert!(core
        .try_edit_voxel(value, Vector3i::new(1, 1, 1), ChannelId::Type.index())
        .unwrap()
        .is_some());
}

fn poll_until_done(core: &mut VoxelTerrainCore, progress: &SaveProgress) {
    for _ in 0..32 {
        if progress.remaining() == 0 {
            return;
        }
        core.wait_for_pending_tasks();
        core.poll_tracked_saves().unwrap();
    }
    panic!("tracker did not finish: {progress:?}");
}

#[test]
fn queued_save_returns_before_io_and_follows_only_its_generation() {
    let stream = Arc::new(CoordinatedBufferedStream::with_blocked_save(
        Vector3i::zero(),
    ));
    let mut core = build_core_with_materializable_data(stream.clone());
    edit(&mut core, 17);
    // A worker cannot report success until this thread releases it.
    let (tx, rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let first = core.queue_modified_blocks().unwrap();
        tx.send((core, first)).unwrap();
    });
    let outcome = rx.recv_timeout(Duration::from_secs(3));
    if outcome.is_err() {
        stream.release_save();
    }
    let (mut core, first) = outcome.expect("a save must not wait on I/O");
    worker.join().unwrap();
    stream.wait_for_save_started();
    let duplicate = core.queue_modified_blocks().unwrap();
    edit(&mut core, 39);
    let next = core.queue_modified_blocks().unwrap();
    let pending = (first.remaining(), duplicate.total(), next.remaining());
    stream.release_save();
    assert_eq!(pending, (1, 0, 1));
    poll_until_done(&mut core, &first);
    assert!(!first.aborted());
    assert_eq!(next.remaining(), 1);
    let mut loaded = VoxelBuffer::with_size(Vector3i::splat(1));
    assert_eq!(
        stream.load_block(Vector3i::zero(), 0, &mut loaded),
        LoadResult::Found
    );
    assert_eq!(loaded.get_voxel(1, 1, 1, ChannelId::Type.index()), 17);
    poll_until_done(&mut core, &next);
    assert!(!next.aborted());
    assert_eq!(
        stream.load_block(Vector3i::zero(), 0, &mut loaded),
        LoadResult::Found
    );
    assert_eq!(loaded.get_voxel(1, 1, 1, ChannelId::Type.index()), 39);
    assert_eq!(stream.save_attempts(), 2);
    assert_eq!(stream.flush_attempts(), 2);
}

#[test]
fn ticket_waits_for_checkpoint_and_retains_payload_on_flush_failure() {
    for lods in [1, 3] {
        let stream = Arc::new(CoordinatedBufferedStream::with_blocked_flush(true));
        let mut core = make_edit_core_with_lods(lods);
        assert!(core.set_stream(stream.clone()));
        edit(&mut core, 23);
        let ticket = core.queue_modified_blocks().unwrap();
        core.wait_for_pending_tasks();
        core.poll_tracked_saves().unwrap();
        stream.wait_for_flush_started();
        let pending = ticket.remaining();
        stream.release_flush();
        assert_eq!(pending, lods as usize);
        poll_until_done(&mut core, &ticket);
        assert!(ticket.aborted());
        assert_eq!(core.pending_save_block_count(), lods as usize);
        let retry = core.queue_modified_blocks().unwrap();
        assert_eq!(retry.total(), lods as usize);
        poll_until_done(&mut core, &retry);
        assert!(!retry.aborted());
        assert!(ticket.aborted());
        assert_eq!(core.pending_save_block_count(), 0);
    }
}

#[test]
fn failed_write_stops_and_a_new_request_recovers() {
    for lods in [1, 3] {
        let stream = Arc::new(ControlledFailureStream::new(true));
        let mut core = make_edit_core_with_lods(lods);
        assert!(core.set_stream(stream.clone()));
        edit(&mut core, 45);
        let first = core.queue_modified_blocks().unwrap();
        poll_until_done(&mut core, &first);
        assert!(first.aborted());
        assert_eq!(
            stream.save_attempts(),
            lods as usize * MAX_AUTOMATIC_SAVE_ATTEMPTS as usize
        );
        stream.set_fail_saves(false);
        let second = core.queue_modified_blocks().unwrap();
        assert_eq!(second.total(), lods as usize);
        core.flush_pending_saves().unwrap();
        assert_eq!(second.remaining(), 0);
        assert!(!second.aborted());
        assert_eq!(core.pending_save_block_count(), 0);
    }
}

#[test]
fn dropping_a_ticket_does_not_cancel_its_checkpoint() {
    let stream = Arc::new(DiscardingBufferedStream::healthy());
    let mut core = build_core_with_materializable_data(stream.clone());
    edit(&mut core, 14);
    drop(core.queue_modified_blocks().unwrap());
    for _ in 0..6 {
        core.wait_for_pending_tasks();
        core.try_process(&[]).unwrap();
    }
    assert_eq!(stream.flush_attempts(), 1);
    assert_eq!(core.pending_save_block_count(), 0);
    assert!(!core.has_tracked_saves());
}

#[test]
fn shutdown_drains_more_queued_generations_than_the_retry_budget() {
    for lods in [1, 3] {
        let stream = Arc::new(MemoryStream::new());
        let mut core = make_edit_core_with_lods(lods);
        assert!(core.set_stream(stream.clone()));
        let mut tickets = Vec::new();
        for value in 1..=24 {
            edit(&mut core, value);
            tickets.push(core.queue_modified_blocks().unwrap());
        }
        core.shutdown_and_flush().unwrap();
        for ticket in tickets {
            assert_eq!(ticket.remaining(), 0);
            assert!(!ticket.aborted());
        }
        let mut loaded = VoxelBuffer::with_size(Vector3i::splat(1));
        assert_eq!(
            stream.load_block(Vector3i::zero(), 0, &mut loaded),
            LoadResult::Found
        );
        assert_eq!(loaded.get_voxel(1, 1, 1, ChannelId::Type.index()), 24);
    }
}

#[test]
fn new_save_cannot_slip_under_an_earlier_checkpoint() {
    let stream = Arc::new(DiscardingBufferedStream::new());
    let mut core = build_core_with_materializable_data(stream.clone());
    edit(&mut core, 18);
    let first = core.queue_modified_blocks().unwrap();
    core.wait_for_pending_tasks();
    // The second admission can observe A's write completion, but its own
    // write must be in the checkpoint too if sent before the flush.
    assert!(core
        .try_edit_voxel(31, Vector3i::new(17, 1, 1), ChannelId::Type.index())
        .unwrap()
        .is_some());
    let second = core.queue_modified_blocks().unwrap();
    poll_until_done(&mut core, &first);
    poll_until_done(&mut core, &second);
    assert!(first.aborted() && second.aborted());
    let retry = core.queue_modified_blocks().unwrap();
    poll_until_done(&mut core, &retry);
    assert!(!retry.aborted());
    let mut loaded = VoxelBuffer::with_size(Vector3i::splat(1));
    for (x, expected) in [(0, 18), (1, 31)] {
        assert_eq!(
            stream.load_block(Vector3i::new(x, 0, 0), 0, &mut loaded),
            LoadResult::Found
        );
        assert_eq!(loaded.get_voxel(1, 1, 1, ChannelId::Type.index()), expected);
    }
    assert_eq!(stream.save_attempts(), 4);
}

#[test]
fn explicit_queue_reauthorizes_a_checkpoint_that_exhausted_before_io() {
    for lods in [1, 3] {
        let stream = Arc::new(PersistencePhaseStream::healthy());
        let mut core = make_edit_core_with_lods(lods);
        assert!(core.set_stream(stream.clone()));
        edit(&mut core, 19);
        core.panic_next_flush_before_io_attempts_for_test =
            MAX_AUTOMATIC_CHECKPOINT_ATTEMPTS as usize;
        let first = core.queue_modified_blocks().unwrap();
        poll_until_done(&mut core, &first);
        assert!(first.aborted());
        let retry = core.queue_modified_blocks().unwrap();
        poll_until_done(&mut core, &retry);
        assert!(!retry.aborted());
        assert_eq!(stream.flush_calls.load(Ordering::SeqCst), 1);
        assert_eq!(stream.save_calls.load(Ordering::SeqCst), lods as usize);
    }
}

#[test]
fn switching_stream_cannot_acknowledge_someone_elses_buffered_writes() {
    let a = Arc::new(DiscardingBufferedStream::healthy());
    let b = Arc::new(DiscardingBufferedStream::healthy());
    let mut core = build_core_with_materializable_data(a.clone());
    edit(&mut core, 17);
    let tracker = core.queue_modified_blocks().unwrap();
    core.wait_for_pending_tasks();
    assert!(!core.set_stream(b.clone()));
    poll_until_done(&mut core, &tracker);
    assert!(!tracker.aborted());
    assert_eq!(a.flush_attempts(), 1);
    assert_eq!(b.flush_attempts(), 0);
    assert!(core.set_stream(b));
}

#[test]
fn shutdown_failure_preserves_both_generations_for_the_next_attempt() {
    let stream = Arc::new(CoordinatedBufferedStream::with_blocked_save(
        Vector3i::zero(),
    ));
    stream.fail_next_flush.store(true, Ordering::SeqCst);
    let mut core = build_core_with_materializable_data(stream.clone());
    edit(&mut core, 17);
    let first = core.queue_modified_blocks().unwrap();
    stream.wait_for_save_started();
    edit(&mut core, 23);
    let next = core.queue_modified_blocks().unwrap();
    stream.release_save();
    core.wait_for_pending_tasks();
    assert!(matches!(
        core.shutdown_and_flush(),
        Err(SaveFlushError::Stream(_))
    ));
    assert!(first.aborted() && next.aborted());
    core.shutdown_and_flush().unwrap();
    let mut block = VoxelBuffer::with_size(Vector3i::splat(1));
    assert_eq!(
        stream.load_block(Vector3i::zero(), 0, &mut block),
        LoadResult::Found
    );
    assert_eq!(block.get_voxel(1, 1, 1, ChannelId::Type.index()), 23);
}

#[test]
fn refresh_cannot_replace_an_edit_while_the_stream_has_not_acknowledged_it() {
    let stream = Arc::new(CoordinatedBufferedStream::with_blocked_save(
        Vector3i::zero(),
    ));
    let mut core = build_core_with_materializable_data(stream.clone());
    edit(&mut core, 42);
    let tracker = core.queue_modified_blocks().unwrap();
    stream.wait_for_save_started();
    let result =
        core.try_refresh_generated_area(&Box3i::new(Vector3i::zero(), Vector3i::splat(16)), 4);
    stream.release_save();
    assert!(result.unwrap().is_none());
    poll_until_done(&mut core, &tracker);
    let block = core.data().block_snapshot(Vector3i::zero(), 0).unwrap();
    assert_eq!(
        block.voxels().get_voxel(1, 1, 1, ChannelId::Type.index()),
        42
    );
}
