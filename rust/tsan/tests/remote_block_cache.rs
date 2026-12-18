//! ThreadSanitizer target for the cache a replication client keeps, and for
//! the writer of a world.
//!
//! The load tasks of a client terrain read the cache on the paging threads
//! while its replicator writes to it and resets it on the main thread. Every
//! access goes through one lock, and a read hands out a copy of the payload:
//! nothing shared leaves the cache. This drives all of that at once, so TSan
//! would report a race if one of those rules broke.
//!
//! The streams of one process over one world take and release its lock from
//! their threads at once: every count of that goes through one mutex, so
//! TSan would report a race if a holder released a lock another had taken.
//!
//! Run with:
//! ```text
//! RUSTFLAGS="-Zsanitizer=thread" cargo +nightly test -p tsan -Zbuild-std \
//!   --target x86_64-unknown-linux-gnu --test remote_block_cache
//! ```

use std::sync::{Arc, Barrier};
use std::thread;
use voxel_core::math::Vector3i;
use voxel_core::terrain::replication::{RemoteBlockCache, DEFAULT_CLIENT_CACHE_BLOCKS};

#[test]
fn readers_writers_and_resets_of_the_remote_block_cache_stay_race_free() {
    const THREADS: usize = 8;
    const ITERS: usize = 400;
    // A small cache, so that the threads keep evicting each other's blocks.
    let cache = Arc::new(RemoteBlockCache::new(64, 1 << 20));
    let start = Arc::new(Barrier::new(THREADS));
    thread::scope(|scope| {
        for thread_index in 0..THREADS {
            let cache = cache.clone();
            let start = start.clone();
            scope.spawn(move || {
                start.wait();
                for i in 0..ITERS {
                    let position = Vector3i::new(
                        (thread_index * 7 + i % 53) as i32,
                        (i % 11) as i32,
                        (thread_index + i / 3 % 17) as i32,
                    );
                    match (thread_index + i) % 4 {
                        0 => {
                            let payload = vec![(i % 251) as u8; 1 + i % 97];
                            cache.insert(position, i as u64, &payload);
                        }
                        1 => {
                            if let Some((revision, payload)) = cache.payload(position) {
                                // The revision and the payload come from one
                                // insert: the byte and the length are made
                                // from the revision.
                                assert_eq!(payload.len(), 1 + (revision % 97) as usize);
                                assert_eq!(u64::from(payload[0]), revision % 251);
                            }
                        }
                        2 => {
                            let _ = cache.revision(position);
                        }
                        _ => {
                            if i % 50 == 0 {
                                cache.clear();
                            }
                            assert!(cache.len() <= DEFAULT_CLIENT_CACHE_BLOCKS);
                        }
                    }
                }
            });
        }
    });
    assert!(cache.len() <= 64);
    cache.clear();
    assert!(cache.is_empty());
}

/// The streams and threads of one process take and release the writer of one
/// world at once, half of them through a second path to it, some before the
/// first save and some with it.
#[test]
fn writers_of_one_world_in_one_process_take_and_release_one_lock() {
    use voxel_core::storage::{ChannelId, VoxelBuffer};
    use voxel_core::streams::voxel_stream::{VoxelLoadQuery, VoxelSaveQuery, VoxelStream};
    use voxel_core::streams::{LoadResult, RegionFilesStream};

    const THREADS: usize = 8;
    const ROUNDS: usize = 50;

    let directory = std::env::temp_dir().join(format!("tsan-world-writer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&directory);
    let start = Arc::new(Barrier::new(THREADS));
    thread::scope(|scope| {
        for thread_index in 0..THREADS {
            let start = start.clone();
            let directory = directory.clone();
            scope.spawn(move || {
                start.wait();
                for round in 0..ROUNDS {
                    // Half the threads reach the world under a second path
                    // to it: one lock file, and one entry in the registry.
                    let path = if thread_index % 2 == 0 {
                        directory.clone()
                    } else {
                        directory.join("alias").join("..")
                    };
                    let stream = RegionFilesStream::new(path);
                    if round % 3 == 0 {
                        stream.lock_for_writing().unwrap();
                    }
                    if round % 2 == 0 {
                        let mut block = VoxelBuffer::with_size(Vector3i::splat(16));
                        block.set_voxel(round as u64, 1, 2, 3, ChannelId::Type.index());
                        stream
                            .save_voxel_block(VoxelSaveQuery::new(
                                &block,
                                Vector3i::new(thread_index as i32, 0, 0),
                                0,
                            ))
                            .unwrap();
                    }
                    stream.flush().unwrap();
                }
            });
        }
    });
    // Every stream has closed: a stream that comes now takes the world at
    // once, and reads what the threads saved last.
    let reopened = RegionFilesStream::new(directory.clone());
    let taken = reopened.lock_for_writing();
    let mut loaded = VoxelBuffer::new(voxel_core::storage::Allocator::Default);
    let found = reopened.load_voxel_block(VoxelLoadQuery::new(
        &mut loaded,
        Vector3i::new(THREADS as i32 - 1, 0, 0),
        0,
    ));
    let _ = std::fs::remove_dir_all(&directory);
    taken.unwrap();
    assert_eq!(found.unwrap(), LoadResult::Found);
    assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 48);
}
