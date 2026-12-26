//! A game saves the blocks of a world and a file of its own. Killed at any
//! point, the world opens with both from the same save.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use voxel_core::math::Vector3i;
use voxel_core::storage::{ChannelId, VoxelBuffer};
use voxel_core::streams::{
    LoadResult, MemoryStream, OpenedSaves, RegionFilesStream, StagedStream, StreamResult,
    VoxelLoadQuery, VoxelSaveQuery, VoxelStream, VoxelStreamError,
};

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("staged-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn logs(&self) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.contains(".log"))
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn at(x: i32) -> Vector3i {
    Vector3i::new(x, -1, 2)
}

fn save(stream: &dyn VoxelStream, x: i32, value: u64) {
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(16));
    buffer.fill(value, ChannelId::Type.index());
    stream
        .save_voxel_block(VoxelSaveQuery::new(&buffer, at(x), 0))
        .unwrap();
}

fn load(stream: &dyn VoxelStream, x: i32) -> Option<u64> {
    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(16));
    match stream
        .load_voxel_block(VoxelLoadQuery::new(&mut buffer, at(x), 0))
        .unwrap()
    {
        LoadResult::NotFound => None,
        _ => Some(buffer.get_voxel(3, 3, 3, ChannelId::Type.index())),
    }
}

fn open(inner: &Arc<MemoryStream>, folder: &Folder, number: u64, blocks: u64) -> StagedStream {
    let (stream, state) =
        StagedStream::open(inner.clone(), &folder.0, number, Some(blocks), false).unwrap();
    assert_eq!(state, OpenedSaves::Exact);
    stream
}

/// Fails every save once `left` have been made: a process killed there.
struct Killed {
    inner: Arc<MemoryStream>,
    left: AtomicUsize,
}

impl VoxelStream for Killed {
    fn load_voxel_block(&self, query: VoxelLoadQuery<'_>) -> StreamResult<LoadResult> {
        self.inner.load_voxel_block(query)
    }
    fn save_voxel_block(&self, query: VoxelSaveQuery<'_>) -> StreamResult<()> {
        self.left
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |left| {
                left.checked_sub(1)
            })
            .map_err(|_| VoxelStreamError::Io("killed".into()))?;
        self.inner.save_voxel_block(query)
    }
}

#[test]
fn blocks_wait_for_the_commit() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("wait"));
    let stream = open(&inner, &folder, 0, 0);
    save(&stream, 1, 7);
    save(&stream, 1, 8);
    assert_eq!(load(&stream, 1), Some(8));
    assert_eq!(load(&stream, 2), None);
    assert_eq!(load(inner.as_ref(), 1), None, "nothing before the commit");

    assert_eq!(stream.prepare().unwrap(), 2);
    stream.commit(1).unwrap();
    assert_eq!(load(&stream, 1), Some(8));
    stream.apply_committed().unwrap();
    assert_eq!(load(inner.as_ref(), 1), Some(8));
    assert_eq!(load(&stream, 1), Some(8));
    assert!(folder.logs().is_empty());
}

#[test]
fn a_kill_before_the_commit_leaves_the_last_save() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("before"));
    let stream = open(&inner, &folder, 0, 0);
    save(&stream, 1, 7);
    stream.prepare().unwrap();
    stream.commit(1).unwrap();
    stream.apply_committed().unwrap();
    save(&stream, 1, 9);
    save(&stream, 2, 9);
    stream.flush().unwrap();
    drop(stream);

    let stream = open(&inner, &folder, 1, 1);
    assert_eq!((load(&stream, 1), load(&stream, 2)), (Some(7), None));
    assert!(folder.logs().is_empty());
}

#[test]
fn a_kill_after_the_commit_rolls_forward_from_any_block() {
    for left in 0..=5 {
        let (inner, folder) = (
            Arc::new(MemoryStream::new()),
            Folder::new(&format!("forward{left}")),
        );
        let killed = Arc::new(Killed {
            inner: inner.clone(),
            left: left.into(),
        });
        let (stream, _) = StagedStream::open(killed, &folder.0, 0, Some(0), false).unwrap();
        for x in 0..5 {
            save(&stream, x, 40 + x as u64);
        }
        let blocks = stream.prepare().unwrap();
        // The file of the game is in place here: this is the commit.
        if left > 0 {
            stream.commit(1).unwrap();
            assert_eq!(stream.apply_committed().is_err(), left < 5);
            assert_eq!(load(&stream, 4), Some(44), "a failed apply loses nothing");
        }
        drop(stream);

        let stream = open(&inner, &folder, 1, blocks);
        for x in 0..5 {
            assert_eq!(load(inner.as_ref(), x), Some(40 + x as u64), "after {left}");
        }
        assert!(folder.logs().is_empty());
        drop(stream);
    }
}

#[test]
fn what_is_saved_after_prepare_waits_for_the_next_commit() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("later"));
    let stream = open(&inner, &folder, 0, 0);
    save(&stream, 1, 7);
    let blocks = stream.prepare().unwrap();
    save(&stream, 1, 8);
    assert_eq!(load(&stream, 1), Some(8));
    stream.commit(1).unwrap();
    stream.apply_committed().unwrap();
    assert_eq!(load(inner.as_ref(), 1), Some(7));
    assert_eq!(load(&stream, 1), Some(8));
    drop(stream);
    assert_eq!(load(&open(&inner, &folder, 1, blocks), 1), Some(7));
}

#[test]
fn a_failed_commit_joins_the_next_one() {
    for killed in [false, true] {
        let (inner, folder) = (
            Arc::new(MemoryStream::new()),
            Folder::new(&format!("retry{killed}")),
        );
        let stream = open(&inner, &folder, 0, 0);
        save(&stream, 1, 7);
        save(&stream, 2, 7);
        stream.prepare().unwrap();
        // The game could not write its file. More is dug, and it saves again.
        save(&stream, 2, 8);
        save(&stream, 3, 8);
        let blocks = stream.prepare().unwrap();
        assert_eq!(blocks, 4);
        if !killed {
            stream.commit(1).unwrap();
        }
        drop(stream);
        let stream = open(&inner, &folder, 1, blocks);
        let read = [1, 2, 3].map(|x| load(&stream, x));
        assert_eq!(read, [Some(7), Some(8), Some(8)]);
    }
}

#[test]
fn commits_are_applied_in_their_order() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("order"));
    let stream = open(&inner, &folder, 0, 0);
    let mut blocks = 0;
    for number in 1..=3 {
        save(&stream, 1, number);
        save(&stream, 10 + number as i32, number);
        blocks = stream.prepare().unwrap();
        stream.commit(number).unwrap();
    }
    assert_eq!(load(&stream, 1), Some(3));
    assert_eq!(folder.logs().len(), 3);
    drop(stream);
    open(&inner, &folder, 3, blocks);
    assert_eq!(load(inner.as_ref(), 1), Some(3));
    assert_eq!(load(inner.as_ref(), 11), Some(1));
    assert!(folder.logs().is_empty());
}

#[test]
fn a_save_without_blocks_commits() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("empty"));
    let stream = open(&inner, &folder, 4, 0);
    assert_eq!(stream.prepare().unwrap(), 0);
    stream.commit(5).unwrap();
    stream.apply_committed().unwrap();
    assert!(stream.commit(6).is_err(), "nothing was prepared");
    stream.prepare().unwrap();
    assert!(stream.commit(9).is_err(), "not the next save");
    stream.commit(6).unwrap();
}

fn cut(folder: &Folder, name: &str, bytes: u64) {
    let path = folder.0.join(name);
    let file = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    file.set_len(file.metadata().unwrap().len() - bytes)
        .unwrap();
}

#[test]
fn a_damaged_commit_is_told_and_kept() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("damaged"));
    let stream = open(&inner, &folder, 0, 0);
    save(&stream, 1, 7);
    save(&stream, 2, 7);
    let blocks = stream.prepare().unwrap();
    drop(stream);
    cut(&folder, "save-1.log", 3);
    let (stream, state) =
        StagedStream::open(inner.clone(), &folder.0, 1, Some(blocks), false).unwrap();
    assert!(matches!(state, OpenedSaves::Damaged(_)), "{state:?}");
    assert_eq!((load(&stream, 1), load(&stream, 2)), (Some(7), None));
    assert_eq!(folder.logs(), ["save-1.log.damaged"]);
    drop(stream);

    // The whole log is gone.
    let (_, state) = StagedStream::open(inner, &folder.0, 2, Some(5), false).unwrap();
    assert!(matches!(state, OpenedSaves::Damaged(_)), "{state:?}");
}

#[test]
fn an_unfinished_log_of_no_commit_is_dropped_or_kept() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("torn"));
    let stream = open(&inner, &folder, 0, 0);
    save(&stream, 1, 7);
    drop(stream);
    cut(&folder, "save-1.log", 3);
    // The game could not read its newest file, so the log may belong to it.
    let (stream, state) = StagedStream::open(inner.clone(), &folder.0, 0, Some(0), true).unwrap();
    assert_eq!(state, OpenedSaves::Exact);
    assert_eq!(folder.logs(), ["save-1.log.kept"]);
    save(&stream, 1, 9);
    drop(stream);
    assert_eq!(load(&open(&inner, &folder, 0, 0), 1), None);
    assert_eq!(folder.logs(), ["save-1.log.kept"]);
}

#[test]
fn an_older_file_of_the_game_over_newer_blocks_is_told() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("newer"));
    let stream = open(&inner, &folder, 0, 0);
    for number in 1..=2 {
        save(&stream, 1, number);
        stream.prepare().unwrap();
        stream.commit(number).unwrap();
        stream.apply_committed().unwrap();
    }
    drop(stream);
    let (stream, state) = StagedStream::open(inner, &folder.0, 1, Some(1), false).unwrap();
    assert_eq!(state, OpenedSaves::BlocksNewer(2));
    save(&stream, 1, 3);
    stream.prepare().unwrap();
    stream.commit(2).unwrap();
}

#[test]
fn a_world_is_staged_once_at_a_time() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("once"));
    let stream = open(&inner, &folder, 0, 0);
    save(&stream, 1, 7);
    assert!(StagedStream::open(inner.clone(), &folder.0, 0, Some(0), false).is_err());
    assert_eq!(load(&stream, 1), Some(7), "the refused one touched nothing");
    drop(stream);
    open(&inner, &folder, 0, 0);
}

#[test]
fn region_files_get_the_committed_blocks_in_their_own_format() {
    let folder = Folder::new("regions");
    let plain = |path: &Path| Arc::new(RegionFilesStream::new(path.to_path_buf()));
    save(plain(&folder.0).as_ref(), 1, 5);
    let (stream, _) = StagedStream::open(plain(&folder.0), &folder.0, 0, Some(0), false).unwrap();
    assert_eq!(load(&stream, 1), Some(5));
    save(&stream, 1, 6);
    save(&stream, 90, 6);
    let small = VoxelBuffer::with_size(Vector3i::splat(8));
    assert!(
        stream
            .save_voxel_block(VoxelSaveQuery::new(&small, at(1), 0))
            .is_err(),
        "a block of another size is refused at once, not at the commit"
    );
    let blocks = stream.prepare().unwrap();
    drop(stream);
    assert_eq!(load(plain(&folder.0).as_ref(), 1), Some(5));
    let (stream, state) =
        StagedStream::open(plain(&folder.0), &folder.0, 1, Some(blocks), false).unwrap();
    assert_eq!(state, OpenedSaves::Exact);
    drop(stream);
    let plain = plain(&folder.0);
    assert_eq!(
        (load(plain.as_ref(), 1), load(plain.as_ref(), 90)),
        (Some(6), Some(6))
    );
}

#[test]
fn loads_see_every_save_while_commits_are_applied() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("threads"));
    let stream = Arc::new(open(&inner, &folder, 0, 0));
    std::thread::scope(|scope| {
        for x in 0..4 {
            let stream = stream.clone();
            scope.spawn(move || {
                for value in 1..=200 {
                    save(stream.as_ref(), x, value);
                    assert_eq!(load(stream.as_ref(), x), Some(value));
                }
            });
        }
        let stream = stream.clone();
        scope.spawn(move || {
            for number in 1..=40 {
                stream.prepare().unwrap();
                stream.commit(number).unwrap();
                stream.apply_committed().unwrap();
            }
        });
    });
    stream.prepare().unwrap();
    stream.commit(41).unwrap();
    stream.apply_committed().unwrap();
    for x in 0..4 {
        assert_eq!(load(inner.as_ref(), x), Some(200));
    }
}

#[test]
fn a_failed_commit_without_blocks_joins_the_next_one() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("retry-empty"));
    let stream = open(&inner, &folder, 0, 0);
    assert_eq!(stream.prepare().unwrap(), 0);
    save(&stream, 1, 8);
    let blocks = stream.prepare().unwrap();
    assert_eq!((blocks, folder.logs()), (1, vec!["save-1.log".to_owned()]));
    drop(stream);
    assert_eq!(load(&open(&inner, &folder, 1, blocks), 1), Some(8));
}

#[test]
fn a_prepare_that_cannot_write_loses_no_block() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("prepare-fails"));
    let stream = open(&inner, &folder, 0, 0);
    stream.prepare().unwrap();
    save(&stream, 1, 8);
    // The log of the save cannot be made while a directory has its name.
    let blocker = folder.0.canonicalize().unwrap().join("save-1.log");
    std::fs::create_dir(&blocker).unwrap();
    assert!(stream.prepare().is_err());
    assert_eq!(load(&stream, 1), Some(8));
    std::fs::remove_dir(&blocker).unwrap();
    assert_eq!(stream.prepare().unwrap(), 1);
    stream.commit(1).unwrap();
    stream.apply_committed().unwrap();
    assert_eq!(load(inner.as_ref(), 1), Some(8));
}

#[test]
fn a_file_of_a_game_without_staging_owns_no_log() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("foreign"));
    let stream = open(&inner, &folder, 5, 0);
    save(&stream, 1, 6);
    drop(stream);
    // An older build went on from save 5 to save 9 and knows of no log.
    save(inner.as_ref(), 1, 9);
    let (stream, state) = StagedStream::open(inner.clone(), &folder.0, 9, None, false).unwrap();
    assert_eq!((state, load(&stream, 1)), (OpenedSaves::Exact, Some(9)));
    assert!(folder.logs().is_empty());
}

#[test]
fn a_stream_that_cannot_take_the_blocks_at_the_start_gets_them_later() {
    let (inner, folder) = (Arc::new(MemoryStream::new()), Folder::new("full"));
    let stream = open(&inner, &folder, 0, 0);
    save(&stream, 1, 7);
    save(&stream, 2, 7);
    let blocks = stream.prepare().unwrap();
    drop(stream);
    let killed = Arc::new(Killed {
        inner: inner.clone(),
        left: 1.into(),
    });
    let (stream, state) =
        StagedStream::open(killed.clone(), &folder.0, 1, Some(blocks), false).unwrap();
    assert_eq!(state, OpenedSaves::Exact, "the log still has them");
    assert_eq!((load(&stream, 1), load(&stream, 2)), (Some(7), Some(7)));
    killed.left.store(9, Ordering::Relaxed);
    stream.apply_committed().unwrap();
    assert_eq!(
        (load(inner.as_ref(), 1), load(inner.as_ref(), 2)),
        (Some(7), Some(7))
    );
    assert!(folder.logs().is_empty());
}
