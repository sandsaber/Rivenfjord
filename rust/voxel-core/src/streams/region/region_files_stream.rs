use super::forest_meta::{region_size_po2, RegionForestMeta, META_FILE_NAME};
use super::region_file::checksum_mismatch;
use super::{RegionError, RegionFile, RegionFormat};
use crate::constants::voxel_constants::MAX_LOD;
use crate::math::Vector3i;
use crate::storage::voxel_buffer::{ALL_CHANNELS_MASK, MAX_CHANNELS};
use crate::storage::VoxelBuffer;
use crate::streams::block_serializer::DeserializeStatus;
use crate::streams::compressed_data::Compression;
use crate::streams::{
    LoadResult, SaveMode, StoredFormat, StreamResult, VoxelLoadQuery, VoxelSaveQuery, VoxelStream,
    VoxelStreamError,
};
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError, Weak,
};
use std::time::{Duration, Instant};

mod conversion;

const REGION_SIZE: i32 = 32;
const MAX_CACHED_REGIONS: usize = 64;

/// The empty file beside the region files whose exclusive lock makes a
/// process the writer of the world. It is made at the first save, or when
/// [`RegionFilesStream::lock_for_writing`] is called, and stays.
pub const LOCK_FILE_NAME: &str = "world.lock";

type RegionRegistry = HashMap<PathBuf, Weak<SharedRegionFile>>;

// Paths are normalized before lookup. Publishing an empty entry under this
// short-held registry lock lets the entry's own mutex serialize lazy open and
// file I/O without serializing unrelated region files.
static REGION_REGISTRY: OnceLock<Mutex<RegionRegistry>> = OnceLock::new();

// One writer per world, across processes. Every writer of this process names
// an entry of this registry by the canonical path of the world's lock file,
// and the entry's open file holds the lock. The last writer to leave closes
// the file under the registry's mutex, so a writer arriving at once is not
// refused by a lock on its way out.
#[derive(Default)]
struct WorldWriterRegistry {
    /// By the canonical path of the world's lock file.
    entries: Mutex<HashMap<PathBuf, WorldWriterEntry>>,
    /// Wakes the threads waiting for the end of a taking of a world
    /// ([`WorldWriterEntry::Taking`]).
    settled: Condvar,
}

static WORLD_WRITERS: OnceLock<WorldWriterRegistry> = OnceLock::new();

enum WorldWriterEntry {
    /// A thread of this process takes the world and has not finished: it has
    /// the lock, or asks for it, and its entry is not the world's yet. The
    /// other threads of the process wait for the end of that
    /// ([`WorldWriter::acquire`]), and are not refused by the lock it holds
    /// meanwhile, which is their own process's.
    Taking,
    /// This process has the world: the writers alive that name the entry,
    /// and the lock file, open with its lock.
    Held { users: usize, _file: std::fs::File },
}

/// How long a lock another holder has is asked for again before a writer is
/// answered [`RegionError::Locked`]. A child process this one starts while
/// it holds a world shares the lock from its `fork` to its `exec`, which
/// closes the descriptor in the child: a world released and taken again in
/// that instant would be refused by a child that holds it for a moment.
const LOCK_RETRY_TIME: Duration = Duration::from_millis(20);
const LOCK_RETRY_PAUSE: Duration = Duration::from_millis(1);

/// The writer of one world. A stream holds it from its first save, or from
/// [`RegionFilesStream::lock_for_writing`], until it closes, and so does each
/// region file the stream opened for writing, so a save still in flight on a
/// paging thread keeps the world after its stream is gone. Another `Arc` of
/// one is another holder of the same lock, in this process; the process that
/// holds the lock is refused nothing.
#[derive(Debug)]
struct WorldWriter {
    /// The canonical path of the lock file: the key of its registry entry.
    key: PathBuf,
}

/// The canonical path of `path`, which two paths to one file share; the
/// path itself where it cannot be resolved yet.
fn canonical_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Open the lock file of a world, making it if the world has none, and
/// leaving what it holds.
fn open_lock_file(lock_path: &Path) -> Result<std::fs::File, RegionError> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)
        .map_err(|error| RegionError::Io(format!("open {}: {error}", lock_path.display())))
}

/// Lock `file` exclusively, without waiting, and ask for it again until
/// `deadline` while another holder has it: [`RegionError::Locked`] then,
/// asked at least once, and [`RegionError::Io`] for a file system that
/// refuses the lock.
fn lock_exclusive(
    file: &std::fs::File,
    regions_directory: &Path,
    lock_path: &Path,
    deadline: Instant,
) -> Result<(), RegionError> {
    loop {
        match try_lock_exclusive(file) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(RegionError::Locked(format!(
                        "another process writes {}: its lock {} is held",
                        regions_directory.display(),
                        lock_path.display()
                    )));
                }
                std::thread::sleep(LOCK_RETRY_PAUSE);
            }
            Err(error) => {
                return Err(RegionError::Io(format!(
                    "lock {}: {error}",
                    lock_path.display()
                )));
            }
        }
    }
}

/// The takings of worlds a test holds: the thread taking such a world is
/// held between its lock and its entry in the registry
/// ([`pause_after_lock`]), by the directory of its region files as the
/// taking was asked for. Empty while no test holds a taking.
#[cfg(test)]
static TAKE_PAUSE: OnceLock<(Mutex<HashMap<PathBuf, TakePause>>, Condvar)> = OnceLock::new();

#[cfg(test)]
struct TakePause {
    /// The taking holds the lock, and is held.
    paused: bool,
    /// The taking goes on to its entry in the registry.
    resume: bool,
    /// The taking ends here, as a thread that is gone has: it panics.
    abort: bool,
}

/// Hold the taking of the world a test named between its lock and its entry
/// in the registry, until the test lets it go or ends it.
#[cfg(test)]
fn pause_after_lock(regions_directory: &Path) {
    let Some((state, signal)) = TAKE_PAUSE.get() else {
        return;
    };
    let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
    loop {
        match state.get_mut(regions_directory) {
            Some(pause) if pause.resume => return,
            Some(pause) => {
                let abort = pause.abort;
                if !abort {
                    pause.paused = true;
                    signal.notify_all();
                }
                if abort {
                    // Ended once: a taking of the world that comes after it
                    // goes on.
                    state.remove(regions_directory);
                    drop(state);
                    panic!("the test ends the taking here");
                }
            }
            None => return,
        }
        state = signal.wait(state).unwrap_or_else(PoisonError::into_inner);
    }
}

/// The taking of a world by one thread of this process that is not finished.
/// Its entry stands in the registry ([`WorldWriter::acquire`]) from before
/// the thread asks for the lock to its end ([`Taking::publish`]), and the
/// other threads of the process wait for that meanwhile. Dropped unfinished,
/// as by a thread that is gone on the way, it withdraws the entry and wakes
/// those waiting: none of them waits for a thread that is gone.
struct Taking {
    key: PathBuf,
    /// The taking ended as it was meant to: nothing is left to withdraw.
    finished: bool,
}

impl Taking {
    fn new(key: PathBuf) -> Self {
        Self {
            key,
            finished: false,
        }
    }

    /// End the taking with the lock taken through `file`: the entry is the
    /// world's from now on, held by the one writer this makes, and the
    /// threads waiting for the taking are woken to find it.
    fn publish(mut self, registry: &WorldWriterRegistry, file: std::fs::File) -> WorldWriter {
        let mut entries = registry
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // The entry is this taking's until it is finished: no other thread
        // changes it.
        if let Some(entry) = entries.get_mut(&self.key) {
            *entry = WorldWriterEntry::Held {
                users: 1,
                _file: file,
            };
        }
        drop(entries);
        registry.settled.notify_all();
        self.finished = true;
        WorldWriter {
            key: std::mem::take(&mut self.key),
        }
    }
}

impl Drop for Taking {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        let registry = WORLD_WRITERS.get_or_init(WorldWriterRegistry::default);
        let mut entries = registry
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        // Only the taking that is not finished is withdrawn: published, the
        // entry is the world's.
        if matches!(entries.get(&self.key), Some(WorldWriterEntry::Taking)) {
            entries.remove(&self.key);
        }
        drop(entries);
        registry.settled.notify_all();
    }
}

impl WorldWriter {
    /// Take the world whose region files are in `regions_directory` for
    /// writing. The first writer of this process makes the lock file if the
    /// world has none and locks it exclusively; a lock another holder has
    /// is asked for again for [`LOCK_RETRY_TIME`] and is then
    /// [`RegionError::Locked`], and a file system that refuses the lock is
    /// [`RegionError::Io`]: the world is not written without it. With the
    /// lock taken, the region files of the world this process had open are
    /// marked to be read again ([`discard_open_regions_of`]): they were
    /// opened while another process could write it.
    ///
    /// A thread of this process that takes the world is in the registry from
    /// before it asks for the lock, and until its entry is the world's.
    /// Another thread of the process that comes meanwhile waits for the end
    /// of that taking, and is not answered that another process writes the
    /// world by the lock of its own. The wait ends with the taking: with the
    /// lock, the thread is another holder of it; without, it asks for the
    /// lock itself, in what is left of its own [`LOCK_RETRY_TIME`]. The lock
    /// file is made first, and the path it resolves to is the key of the
    /// entry: a world reached under two paths is one lock file and one
    /// entry, and a lock file that cannot be resolved once it is made is
    /// [`RegionError::Io`], for under another path it would be a second
    /// entry, by which the process refuses itself.
    fn acquire(regions_directory: &Path) -> Result<Self, RegionError> {
        let lock_path = regions_directory.join(LOCK_FILE_NAME);
        std::fs::create_dir_all(regions_directory).map_err(|error| {
            RegionError::Io(format!("create {}: {error}", regions_directory.display()))
        })?;
        // Made before anything is asked of the registry, so that the path
        // the file resolves to is the key of its entry: every thread of this
        // process names the one file by the one path, by whichever path it
        // came. Under two paths a world would be two entries, and a thread
        // would be refused by its own process as by another one.
        drop(open_lock_file(&lock_path)?);
        let key = std::fs::canonicalize(&lock_path).map_err(|error| {
            RegionError::Io(format!("resolve {}: {error}", lock_path.display()))
        })?;
        // The asking begins here, and is not begun again by a thread that
        // waits for another taking: twenty threads behind one that ends
        // without the lock are answered in the time of one asking.
        let deadline = Instant::now() + LOCK_RETRY_TIME;
        let registry = WORLD_WRITERS.get_or_init(WorldWriterRegistry::default);
        let intent = loop {
            let mut entries = registry
                .entries
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            match entries.get_mut(&key) {
                // Another holder of the lock this process has.
                Some(WorldWriterEntry::Held { users, .. }) => {
                    *users += 1;
                    return Ok(Self { key });
                }
                // A thread of this process takes the world: its end is
                // waited for.
                Some(WorldWriterEntry::Taking) => {}
                None => {
                    // The intent. The file opened above is not the taking's:
                    // the lock is asked for through one opened after it.
                    let intent = Taking::new(key.clone());
                    entries.insert(key.clone(), WorldWriterEntry::Taking);
                    drop(entries);
                    break intent;
                }
            }
            entries = registry
                .settled
                .wait(entries)
                .unwrap_or_else(PoisonError::into_inner);
        };
        // Asked outside the registry's mutex, through a file of this thread's
        // own: a lock that is held holds no other world's writer up. Opened
        // after the intent, so that a thread unwinding on the way closes it
        // before the intent withdraws the entry: the threads waiting find no
        // lock left by a thread that is gone.
        let file = open_lock_file(&lock_path)?;
        if let Err(error) = lock_exclusive(&file, regions_directory, &lock_path, deadline) {
            // Closed first, and the intent withdrawn next: the threads
            // waiting for this taking ask for the lock themselves.
            drop(file);
            drop(intent);
            return Err(error);
        }
        // This process is the writer from here on, and was not before the
        // lock was taken: no stream of it holds the world open for writing.
        // What it has open, it opened to read, while another process could
        // write the world. Closed before the entry is there for the other
        // threads of this process to write through.
        #[cfg(test)]
        pause_after_lock(regions_directory);
        discard_open_regions_of(regions_directory);
        Ok(intent.publish(registry, file))
    }
}

impl Drop for WorldWriter {
    fn drop(&mut self) {
        let registry = WORLD_WRITERS.get_or_init(WorldWriterRegistry::default);
        let mut entries = registry
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(WorldWriterEntry::Held { users, .. }) = entries.get_mut(&self.key) {
            *users -= 1;
            if *users == 0 {
                // Closed under the registry's mutex: the lock is gone before
                // a writer that arrives next looks for it.
                drop(entries.remove(&self.key));
            }
        }
    }
}

/// Mark every region file of the world whose region files are in
/// `regions_directory` that this process has open to be closed, and read
/// again, at its next open ([`SharedRegionFile::mark_discarded`]). Opened
/// while another process could write the world, such a file holds the world
/// as it was then: a save through it would cut the file back to where its
/// tables end, and take what the other process saved after with them.
fn discard_open_regions_of(regions_directory: &Path) {
    let world = canonical_path(regions_directory);
    let registry = REGION_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()));
    let registry = registry.lock().unwrap_or_else(PoisonError::into_inner);
    // Over the handles of every world, the dead ones of
    // [`shared_region`] among them: freeing those is its pass, and taking a
    // world is made no slower for it.
    for (path, region) in registry.iter() {
        if path.starts_with(&world) {
            if let Some(region) = region.upgrade() {
                region.mark_discarded();
            }
        }
    }
}

/// The exclusive lock of a file, `flock` on Unix and `LockFileEx` on Windows,
/// taken without waiting: [`io::ErrorKind::WouldBlock`] while another holds
/// it. A target that has neither is left unlocked: nothing there takes the
/// lock, and a world on it is written as it was, unguarded between processes.
#[cfg(any(unix, windows))]
fn try_lock_exclusive(file: &std::fs::File) -> io::Result<()> {
    fs4::FileExt::try_lock(file).map_err(io::Error::from)
}

#[cfg(not(any(unix, windows)))]
fn try_lock_exclusive(_file: &std::fs::File) -> io::Result<()> {
    Ok(())
}

// Serialize first-save format decisions across streams, including filesystem
// aliases. Once committed, the forest format is immutable for live streams.
type ForestInitRegistry = HashMap<PathBuf, Weak<Mutex<()>>>;
static FOREST_INIT_REGISTRY: OnceLock<Mutex<ForestInitRegistry>> = OnceLock::new();

fn forest_init_lock(directory: &Path) -> Result<Arc<Mutex<()>>, VoxelStreamError> {
    std::fs::create_dir_all(directory)
        .map_err(|e| VoxelStreamError::Io(format!("create {}: {e}", directory.display())))?;
    let path = std::fs::canonicalize(directory)
        .map_err(|e| VoxelStreamError::Io(format!("resolve {}: {e}", directory.display())))?;
    Ok(forest_lock(path))
}

fn forest_lock(path: PathBuf) -> Arc<Mutex<()>> {
    let mut registry = FOREST_INIT_REGISTRY
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if let Some(lock) = registry.get(&path).and_then(Weak::upgrade) {
        return lock;
    }
    registry.retain(|_, lock| lock.strong_count() > 0);
    let lock = Arc::new(Mutex::new(()));
    registry.insert(path, Arc::downgrade(&lock));
    lock
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RegionKey {
    lod_index: u8,
    region_position: Vector3i,
}

impl RegionKey {
    fn from_block_position(position: Vector3i, lod_index: u8, region_size: i32) -> Self {
        let region_size = region_size.max(1);
        Self {
            lod_index,
            region_position: Vector3i::new(
                position.x.div_euclid(region_size),
                position.y.div_euclid(region_size),
                position.z.div_euclid(region_size),
            ),
        }
    }

    fn local_block_position(self, position: Vector3i, region_size: i32) -> Vector3i {
        let region_size = region_size.max(1);
        Vector3i::new(
            position.x.rem_euclid(region_size),
            position.y.rem_euclid(region_size),
            position.z.rem_euclid(region_size),
        )
    }
}

struct SharedRegionFile {
    path: PathBuf,
    file: Mutex<Option<RegionFile>>,
    /// The writer of the world, held by a handle opened for writing from
    /// then until the handle closes: with the region files the stream cached
    /// gone, a save this handle is still making keeps the world locked.
    writer: Mutex<Option<Arc<WorldWriter>>>,
    /// Set when this process took the world for writing while the file was
    /// open: the file was opened under another process's writing, and what
    /// the handle holds of it may be from before that. The file is closed,
    /// and read again, at the next open of the handle
    /// ([`SharedRegionFile::open`]), be the handle in use at the moment or
    /// not used since.
    discard: AtomicBool,
}

impl SharedRegionFile {
    fn new(path: PathBuf) -> Self {
        Self {
            path,
            file: Mutex::new(None),
            writer: Mutex::new(None),
            discard: AtomicBool::new(false),
        }
    }

    /// Open the region file if it is not open, and read it again if it was
    /// open from under another process's writing of the world
    /// ([`SharedRegionFile::mark_discarded`]). An open the caller makes to
    /// save, and so gives the writer of the world, keeps that writer until
    /// the handle closes ([`Self::keep_writer`]). A save whose world is
    /// another process's is refused by the stream before it comes here.
    fn open(
        &self,
        create_if_not_found: bool,
        format: RegionFormat,
        block_checksums: bool,
        writer: Option<&Arc<WorldWriter>>,
    ) -> Result<bool, VoxelStreamError> {
        let mut file = self.lock();
        if self.discard.swap(false, Ordering::AcqRel) {
            *file = None;
        }
        if file.is_some() {
            if let Some(writer) = writer {
                self.keep_writer(writer);
            }
            return Ok(true);
        }

        let opened = match RegionFile::open_with_block_checksums(
            &self.path,
            create_if_not_found,
            format,
            block_checksums,
        ) {
            Ok(region) => {
                *file = Some(region);
                true
            }
            Err(RegionError::NotFound(_)) if !create_if_not_found => false,
            Err(error) => return Err(map_region_error(error, &self.path)),
        };
        if let Some(writer) = writer.filter(|_| opened) {
            self.keep_writer(writer);
        }
        Ok(opened)
    }

    /// Mark the file to be closed, and read again, at its next open: the
    /// process has taken the world for writing, and the file was open from
    /// before, when another process could write it. A use in flight goes on
    /// to its end with the file as the handle read it; no handle in use
    /// writes, for the process had the world for writing by no stream then.
    /// Nothing waits on the handle's mutex here: one region's operation
    /// holds that mutex, and keeps the writer of another region from its
    /// first save for nothing.
    fn mark_discarded(&self) {
        self.discard.store(true, Ordering::Release);
    }

    /// Make the file's writes durable as far as the file goes, and roll back
    /// a save of this handle that stands unfinished in it, but only for a
    /// stream through whose world this process writes: the rollback is a
    /// write, and a handle of a process that only reads writes nothing.
    /// A file closed, or to be closed and read again, has nothing standing
    /// of this handle's.
    fn flush(&self, writing: bool) -> Result<(), RegionError> {
        let mut file = self.lock();
        if self.discard.swap(false, Ordering::AcqRel) {
            *file = None;
        }
        match file.as_mut() {
            Some(file) if writing => file.flush(),
            Some(file) => file.sync(),
            None => Ok(()),
        }
    }

    /// Keep the writer of the world until the handle closes, for a file
    /// that saves from now on.
    fn keep_writer(&self, writer: &Arc<WorldWriter>) {
        self.writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get_or_insert_with(|| writer.clone());
    }

    fn lock(&self) -> MutexGuard<'_, Option<RegionFile>> {
        self.file.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn with_file<T>(
        &self,
        operation: impl FnOnce(&mut RegionFile) -> Result<T, RegionError>,
    ) -> Result<T, RegionError> {
        let mut file = self.lock();
        let Some(file) = file.as_mut() else {
            return Err(RegionError::Io(
                "shared region file was used before it was opened".to_owned(),
            ));
        };
        operation(file)
    }
}

struct MetaState {
    loaded: bool,
    saved: bool,
    /// Read from a region file, for a world whose meta is not there.
    inferred: bool,
    meta: RegionForestMeta,
}

#[derive(Default)]
struct RegionCache {
    entries: HashMap<RegionKey, (Arc<SharedRegionFile>, u64)>,
    clock: u64,
}

pub struct RegionFilesStream {
    directory: PathBuf,
    regions_directory: PathBuf,
    region_size: i32,
    sector_size: u32,
    block_size_po2: u8,
    /// Compression written into saved blocks.
    compression: AtomicU8,
    /// Whether region files are written under block checksums, in version 4.
    block_checksums: AtomicBool,
    /// A forest lock is taken before this one, never under it: a first save
    /// holds its forest until it has committed the meta here.
    meta: Mutex<MetaState>,
    save_generator_output: AtomicBool,
    regions: Mutex<RegionCache>,
    /// The writer of the world, from the first save, or from
    /// [`Self::lock_for_writing`], until the stream closes.
    writer: Mutex<Option<Arc<WorldWriter>>>,
    // Keep the forest registered for as long as a caller can use cached
    // file handles or layout metadata. Offline conversion needs sole access.
    _forest: Arc<Mutex<()>>,
    physical_forest: OnceLock<Arc<Mutex<()>>>,
    _nested_forest: Option<Arc<Mutex<()>>>,
}

impl RegionFilesStream {
    pub fn new(directory: PathBuf) -> Self {
        Self::with_settings(directory, REGION_SIZE, 512)
    }

    /// Construct a stream with inspector-configured region/sector sizes.
    /// `region_size` is blocks per axis (clamped to `1..=128` to match the
    /// largest power of two in the on-disk byte field). `sector_size` is bytes.
    pub fn with_settings(directory: PathBuf, region_size: i32, sector_size: u32) -> Self {
        Self::with_block_size(directory, region_size, sector_size, 4)
    }

    /// Same as [`with_settings`](Self::with_settings) plus the forest
    /// `block_size_po2` written to `meta.vxrm`.
    pub fn with_block_size(
        directory: PathBuf,
        region_size: i32,
        sector_size: u32,
        block_size_po2: u8,
    ) -> Self {
        let region_size = region_size.clamp(1, 128);
        let block_size_po2 = block_size_po2.clamp(1, 8);
        let directory = normalize_directory(directory);
        let forest = forest_lock(directory.clone());
        // A conversion already holding this lock must publish before the
        // new stream can observe its layout.
        drop(forest.lock().unwrap_or_else(PoisonError::into_inner));
        let regions_directory = regions_directory(&directory);
        let nested =
            (regions_directory != directory).then(|| forest_lock(regions_directory.clone()));
        if let Some(lock) = &nested {
            drop(lock.lock().unwrap_or_else(PoisonError::into_inner));
        }
        Self {
            regions_directory,
            _nested_forest: nested,
            physical_forest: OnceLock::new(),
            directory,
            _forest: forest,
            region_size,
            sector_size,
            block_size_po2,
            compression: AtomicU8::new(Compression::Lz4 as u8),
            block_checksums: AtomicBool::new(false),
            meta: Mutex::new(MetaState {
                loaded: false,
                saved: false,
                inferred: false,
                meta: RegionForestMeta::from_settings(block_size_po2, region_size, sector_size),
            }),
            save_generator_output: AtomicBool::new(false),
            regions: Mutex::new(RegionCache::default()),
            writer: Mutex::new(None),
        }
    }

    /// The directory of the world.
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// Take the world for writing: the exclusive lock of a `world.lock` file
    /// beside the region files, `flock` on Unix and `LockFileEx` on Windows,
    /// held until the stream and every region file it opened for writing
    /// have closed. A stream takes it at its first save; this takes it
    /// before, so a server learns at its start that another process has the
    /// world, and not at its first save. A lock another holder keeps is
    /// asked for again for 20 ms and is then [`RegionError::Locked`], and a
    /// file system that refuses the lock is [`RegionError::Io`]: a world is
    /// not written without the lock.
    ///
    /// The streams of one process share the lock: a world has one writer,
    /// and the threads of a process are synchronized in memory. A thread
    /// that takes the world while another thread of its process does is
    /// answered nothing of the lock that one holds meanwhile: it waits for
    /// the end of that taking, and is another holder of the lock.
    /// A process
    /// that only reads takes nothing, is refused nothing, and writes
    /// nothing: its flush writes nothing either, and it reads each region
    /// file by the table it read when it opened the file. Taking the world
    /// has the region files the process had open read again on their next
    /// use, so a save after another process's is made with their tables as
    /// they are now, and not cut back to where they ended before. The lock
    /// is not guaranteed on NFS. A child this process starts while it holds
    /// the world shares the lock until the child runs its program, which
    /// closes the descriptor there; what the asking again is for. A child
    /// that never runs one, as a daemon that forks and stays, keeps the lock
    /// for as long as it lives: take a world after forking such a child.
    pub fn lock_for_writing(&self) -> Result<(), RegionError> {
        self.world_writer().map(|_| ())
    }

    /// The writer of the world this stream holds, taking it if it holds
    /// none yet.
    fn world_writer(&self) -> Result<Arc<WorldWriter>, RegionError> {
        if let Some(writer) = self
            .writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Ok(writer);
        }
        let taken = Arc::new(WorldWriter::acquire(&self.regions_directory)?);
        // Two threads of a first save: the one that arrived first keeps
        // its writer, and the other is released with its own.
        let mut held = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(held.get_or_insert(taken).clone())
    }

    /// Make the terrain save into these files the blocks a generator fills.
    pub fn set_save_generator_output(&self, enabled: bool) {
        self.save_generator_output.store(enabled, Ordering::Relaxed);
    }

    /// Choose the compression written into saved blocks. Blocks are read
    /// back whichever compression they were saved with.
    pub fn with_compression(self, compression: Compression) -> Self {
        self.set_compression(compression);
        self
    }

    /// The terrain and direct callers share a handle even when a script
    /// changes the encoding of future saves.
    pub fn set_compression(&self, compression: Compression) {
        self.compression.store(compression as u8, Ordering::Relaxed);
    }

    /// The compression saved blocks are written with.
    pub fn compression(&self) -> Compression {
        Compression::from_u8(self.compression.load(Ordering::Relaxed)).unwrap_or(Compression::Lz4)
    }

    /// Write region files under block checksums. On, a region file the stream
    /// makes is of version 4, and one of version 3 becomes one at the first
    /// save into it, in a single step or not at all. A file of version 4
    /// carries a sum of its header and one per block, each answered for
    /// before a value is taken or a byte decoded, so damage is refused and
    /// not loaded as other voxels. Earlier builds and the C++ module read no
    /// file of version 4, and a file changed to it does not change back when
    /// this is switched off. A terrain paging through the stream keeps its
    /// stream. Off by default.
    pub fn set_block_checksums(&self, enabled: bool) {
        self.block_checksums.store(enabled, Ordering::Relaxed);
    }

    /// Whether region files are written under block checksums.
    pub fn block_checksums(&self) -> bool {
        self.block_checksums.load(Ordering::Relaxed)
    }

    /// [`Self::set_block_checksums`], as a builder.
    pub fn with_block_checksums(self, enabled: bool) -> Self {
        self.set_block_checksums(enabled);
        self
    }

    pub fn region_size(&self) -> i32 {
        self.effective_region_size()
    }

    pub fn sector_size(&self) -> u32 {
        self.meta
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .meta
            .sector_size
    }

    pub fn block_size_po2(&self) -> u8 {
        self.meta
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .meta
            .block_size_po2
    }

    pub fn channel_depths(&self) -> [crate::storage::ChannelDepth; MAX_CHANNELS] {
        self.meta
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .meta
            .channel_depths
    }

    /// Rewrite every `.vxr` under `source` into `destination` using
    /// `new_region_size` / `new_sector_size`. Returns the number of blocks
    /// copied. Source files are left untouched. Every stream over `source`
    /// must be closed.
    ///
    /// [`Self::convert_directory_ex`] with blocks of 16³ voxels.
    /// `block_checksums` is the switch of [`Self::set_block_checksums`].
    pub fn convert_directory(
        source: PathBuf,
        destination: PathBuf,
        new_region_size: i32,
        new_sector_size: u32,
        block_checksums: bool,
    ) -> Result<u32, VoxelStreamError> {
        Self::convert_directory_ex(
            source,
            destination,
            new_region_size,
            new_sector_size,
            4,
            block_checksums,
        )
    }

    /// Rewrite region files and `meta.vxrm` with an explicit `block_size_po2`.
    /// Every stream over `source` must be closed.
    ///
    /// A region file of the destination that takes a block from a file of
    /// version 4 is of version 4, sums and all: a conversion never takes the
    /// sums off a world. With `block_checksums` on, every region file of the
    /// destination is of version 4, whatever the source held.
    pub fn convert_directory_ex(
        source: PathBuf,
        destination: PathBuf,
        new_region_size: i32,
        new_sector_size: u32,
        new_block_size_po2: u8,
        block_checksums: bool,
    ) -> Result<u32, VoxelStreamError> {
        // Reject unrepresentable layouts before acquiring a writer or
        // creating the destination, including for an empty source.
        if !(1..=u32::from(u16::MAX)).contains(&new_sector_size) {
            return Err(VoxelStreamError::BlockFormatMismatch(
                "sector_size must fit a positive u16".into(),
            ));
        }
        let source = normalize_directory(source);
        let destination = normalize_directory(destination);
        // A nested layout is read from `regions/`, which may be open as a
        // world of its own.
        let regions = regions_directory(&source);
        if destination == source || destination == regions {
            return Err(VoxelStreamError::Io(
                "the destination is the source directory".into(),
            ));
        }
        // The copy reads files that a live stream may be appending to or
        // renaming, so all streams over the source must be closed first.
        let live = || {
            VoxelStreamError::Io(
                "close streams using the source directory before copying it".into(),
            )
        };
        let lock = forest_lock(source.clone());
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if Arc::strong_count(&lock) != 1 {
            return Err(live());
        }
        let nested = (regions != source).then(|| forest_lock(regions.clone()));
        let _nested_guard = nested
            .as_ref()
            .map(|lock| lock.lock().unwrap_or_else(PoisonError::into_inner));
        if nested
            .as_ref()
            .is_some_and(|lock| Arc::strong_count(lock) != 1)
        {
            return Err(live());
        }
        if RegionForestMeta::load(&destination).map_or(true, |meta| meta.is_some())
            || holds_regions(&regions_directory(&destination))?
        {
            return Err(VoxelStreamError::Io(format!(
                "the destination {} already holds a world",
                destination.display()
            )));
        }
        // A process in another application may still be saving the source.
        // Keep its layout and contents stable throughout the copy.
        let _writer =
            WorldWriter::acquire(&regions).map_err(|error| map_region_error(error, &source))?;
        Self::copy_directory(
            source,
            destination,
            new_region_size,
            new_sector_size,
            new_block_size_po2,
            block_checksums,
        )
    }

    /// [`Self::convert_directory_ex`] for a caller that holds every lock of
    /// `source` for the whole copy.
    fn copy_directory(
        source: PathBuf,
        destination: PathBuf,
        new_region_size: i32,
        new_sector_size: u32,
        new_block_size_po2: u8,
        block_checksums: bool,
    ) -> Result<u32, VoxelStreamError> {
        let dest = RegionFilesStream::with_block_size(
            destination,
            new_region_size,
            new_sector_size,
            new_block_size_po2,
        );
        let mut expected = RegionForestMeta::load(&source)
            .map_err(|e| VoxelStreamError::CorruptData(e.to_string()))?
            .map(|meta| meta.to_region_format());
        let mut seen = HashSet::new();
        let mut copied = 0u32;
        visit_region_files(
            &regions_directory(&source),
            |path, lod_index, region_position| {
                let mut file = RegionFile::open(&path, false).map_err(|error| {
                    VoxelStreamError::Io(format!("open {}: {error}", path.display()))
                })?;
                let format = file.format();
                let region_size = format.region_size.x;
                // The blocks of a file of version 4 go under sums wherever
                // they land: a region that takes any of them becomes, or
                // stays, of version 4 at that save. With block checksums on,
                // every region the copy makes is of version 4.
                dest.set_block_checksums(block_checksums || file.has_block_sums());
                if !seen.insert((lod_index, region_position))
                    || format.region_size != Vector3i::splat(region_size)
                    || format.palette.is_some()
                    || expected.get_or_insert_with(|| format.clone()) != format
                {
                    return Err(VoxelStreamError::BlockFormatMismatch(format!(
                        "duplicate region or incompatible header at {}",
                        path.display()
                    )));
                }
                let count = file.header_block_count();
                for index in 0..count {
                    let local = file.block_position_from_index(index as u32);
                    if !file.has_block(local) && !file.has_lost_block(local) {
                        continue;
                    }
                    let mut buffer = VoxelBuffer::with_size(Vector3i::splat(1));
                    let (payload, status) = file
                        .load_block_payload(
                            local,
                            &mut buffer,
                            crate::streams::DecodeLimits::default(),
                        )
                        .map_err(|e| map_region_error(e, &path))?;
                    if !file.format().verify_block(&buffer) {
                        return Err(VoxelStreamError::BlockFormatMismatch(
                            path.display().to_string(),
                        ));
                    }
                    let axis = |region: i32, offset: i32| {
                        region
                            .checked_mul(region_size)
                            .and_then(|base| base.checked_add(offset))
                            .ok_or(VoxelStreamError::InvalidBlockPosition {
                                position: region_position,
                            })
                    };
                    let world = Vector3i::new(
                        axis(region_position.x, local.x)?,
                        axis(region_position.y, local.y)?,
                        axis(region_position.z, local.z)?,
                    );
                    if file.format().block_size_po2 == new_block_size_po2 {
                        dest.write_region_block(
                            VoxelSaveQuery::new(&buffer, world, lod_index),
                            Some(&payload),
                        )?;
                    } else {
                        if status == DeserializeStatus::MetadataLost {
                            return Err(VoxelStreamError::CorruptData(format!(
                                "cannot resize a block with undecodable metadata in {}",
                                path.display()
                            )));
                        }
                        dest.resize_block(world, lod_index, &buffer)?;
                    }
                    copied = copied
                        .checked_add(1)
                        .ok_or_else(|| VoxelStreamError::Io("too many converted blocks".into()))?;
                }
                Ok(())
            },
        )?;
        dest.flush()?;
        let mut meta = dest.current_meta();
        meta.region_size_po2 = region_size_po2(new_region_size);
        meta.sector_size = new_sector_size;
        if copied == 0 {
            if let Ok(Some(source_meta)) = RegionForestMeta::load(&source) {
                meta.channel_depths = source_meta.channel_depths;
                meta.block_size_po2 = new_block_size_po2;
            }
        }
        // An empty source has made no block saves, so the destination may
        // not yet have taken its writer. Publishing its meta is a write too.
        dest.lock_for_writing()
            .map_err(|error| map_region_error(error, &dest.directory))?;
        meta.save(&dest.directory)
            .map_err(|error| VoxelStreamError::Io(error.to_string()))?;
        Ok(copied)
    }

    fn region_path(&self, key: RegionKey) -> PathBuf {
        let position = key.region_position;
        self.regions_directory
            .join(format!("lod{}", key.lod_index))
            .join(format!(
                "r.{}.{}.{}.vxr",
                position.x, position.y, position.z
            ))
    }

    fn legacy_region_path(&self, key: RegionKey) -> Option<PathBuf> {
        if key.lod_index != 0 {
            return None;
        }
        let position = key.region_position;
        Some(self.regions_directory.join(format!(
            "r.{}.{}.{}.vxr",
            position.x, position.y, position.z
        )))
    }

    fn get_cached_region(&self, key: RegionKey) -> Option<Arc<SharedRegionFile>> {
        let mut cache = self.lock_regions();
        cache.clock = cache.clock.wrapping_add(1);
        let now = cache.clock;
        let (region, used) = cache.entries.get_mut(&key)?;
        *used = now;
        Some(region.clone())
    }

    /// The region of `key`, opened if the stream has it not cached. An open
    /// to save (`create_if_not_found`) is given the writer of the world, and
    /// keeps it; one to load takes none, and a process that only reads is
    /// refused nothing.
    fn get_or_open_region(
        &self,
        key: RegionKey,
        create_if_not_found: bool,
        format: RegionFormat,
        writer: Option<&Arc<WorldWriter>>,
    ) -> Result<Option<Arc<SharedRegionFile>>, VoxelStreamError> {
        if let Some(region) = self.get_cached_region(key) {
            // Closed when this process took the world, for it had the file
            // open from under another's writing: opened again, and read
            // again. A file gone meanwhile is a region that is not there.
            if !region.open(create_if_not_found, format, self.block_checksums(), writer)? {
                return Ok(None);
            }
            return Ok(Some(region));
        }

        let current_path = self.region_path(key);
        let block_checksums = self.block_checksums();
        // The current layout is authoritative when both layouts exist.
        if let Some(region) = open_shared_region(
            current_path.clone(),
            false,
            format.clone(),
            block_checksums,
            writer,
        )? {
            return Ok(Some(self.cache_region(key, region)));
        }

        // Keep an existing legacy LOD0 file as this region's read/write target.
        // Creating the current path only after both probes prevents split data.
        if let Some(legacy_path) = self.legacy_region_path(key) {
            if let Some(region) =
                open_shared_region(legacy_path, false, format.clone(), block_checksums, writer)?
            {
                return Ok(Some(self.cache_region(key, region)));
            }
        }

        if !create_if_not_found {
            return Ok(None);
        }

        let lod_directory = current_path
            .parent()
            .expect("region path always has a LOD directory");
        std::fs::create_dir_all(lod_directory).map_err(|error| {
            VoxelStreamError::Io(format!(
                "create region directory {}: {error}",
                lod_directory.display()
            ))
        })?;
        let region = open_shared_region(current_path, true, format, block_checksums, writer)?
            .expect("create_if_not_found always returns a region or an error");
        Ok(Some(self.cache_region(key, region)))
    }

    fn cache_region(&self, key: RegionKey, region: Arc<SharedRegionFile>) -> Arc<SharedRegionFile> {
        // Hits only update a timestamp. Scan for the oldest handle on a
        // miss, with a fixed bound. In-flight operations own an Arc and
        // aliases still resolve to the same file through REGION_REGISTRY.
        let mut cache = self.lock_regions();
        cache.clock = cache.clock.wrapping_add(1);
        let now = cache.clock;
        if cache.entries.len() >= MAX_CACHED_REGIONS && !cache.entries.contains_key(&key) {
            if let Some((&oldest, _)) = cache.entries.iter().min_by_key(|(_, (_, used))| *used) {
                cache.entries.remove(&oldest);
            }
        }
        cache.entries.insert(key, (region.clone(), now));
        region
    }

    fn lock_regions(&self) -> MutexGuard<'_, RegionCache> {
        self.regions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn lock_meta(&self) -> MutexGuard<'_, MetaState> {
        self.meta.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn effective_region_size(&self) -> i32 {
        let state = self.lock_meta();
        if state.loaded {
            state.meta.region_size_blocks()
        } else {
            self.region_size
        }
    }

    fn ensure_meta_loaded(&self) -> Result<bool, VoxelStreamError> {
        // Never under the meta: a first save holds its forest until it has
        // taken the meta (`persist_meta_from_block`), so a load that asked
        // for the forest under the meta and that save would wait for each
        // other for ever. The forest comes first on every path.
        self.pin_physical_forest();
        let mut state = self.lock_meta();
        if state.saved {
            return Ok(true);
        }
        if !state.loaded && self.directory.join(conversion::STAGING).is_dir() {
            return Err(VoxelStreamError::Io(format!(
                "unfinished conversion in {}. Check the original files before reopening this world",
                self.directory.display()
            )));
        }
        match RegionForestMeta::load(&self.directory) {
            Ok(Some(meta)) => {
                state.meta = meta;
                state.loaded = true;
                state.saved = true;
                Ok(true)
            }
            Err(super::forest_meta::ForestMetaError::Io(message)) => {
                Err(VoxelStreamError::Io(message))
            }
            Ok(None) => {
                if !state.loaded {
                    if let Some(meta) = meta_of_regions(&self.regions_directory)? {
                        state.meta = meta;
                        state.inferred = true;
                    }
                }
                state.loaded = true;
                state.saved = false;
                Ok(state.inferred)
            }
            Err(super::forest_meta::ForestMetaError::Invalid(message)) => {
                Err(VoxelStreamError::CorruptData(format!(
                    "{}: {message}",
                    self.directory.join(META_FILE_NAME).display()
                )))
            }
        }
    }

    /// Pins the physical identity of the directory once it is observable, and
    /// takes its lock for that: the parent may have become a symlink since
    /// construction. Called before the meta is taken, never under it; the one
    /// wait is for a first save or a conversion that holds the forest.
    fn pin_physical_forest(&self) {
        if self.physical_forest.get().is_none() {
            if let Ok(path) = self.directory.canonicalize() {
                let lock = forest_lock(path);
                drop(lock.lock().unwrap_or_else(PoisonError::into_inner));
                let _ = self.physical_forest.set(lock);
            }
        }
    }

    fn persist_meta_from_block(
        &self,
        buffer: &VoxelBuffer,
    ) -> Result<RegionForestMeta, VoxelStreamError> {
        let _ = self.ensure_meta_loaded()?;
        // First save: derive the candidate from this stream's settings and
        // the buffer, and validate BEFORE touching the filesystem. Writing
        // meta.vxrm for a mismatched buffer (e.g. a wrong inspector
        // `block_size_po2`) would lock the forest into a format no block can
        // ever match, poisoning every future save while no voxels exist on
        // disk yet.
        let candidate = {
            let state = self.lock_meta();
            if state.saved {
                if state.meta.matches_buffer(buffer) {
                    return Ok(state.meta.clone());
                }
                return Err(VoxelStreamError::BlockFormatMismatch(
                    "locked forest meta does not match the buffer".to_string(),
                ));
            }
            let mut candidate = state.meta.clone();
            if !state.inferred {
                candidate.block_size_po2 = self.block_size_po2;
                candidate.region_size_po2 = region_size_po2(self.region_size);
                candidate.sector_size = self.sector_size;
                candidate.capture_channel_depths(buffer);
            }
            if !candidate.matches_buffer(buffer) {
                return Err(VoxelStreamError::BlockFormatMismatch(format!(
                    "a buffer of {:?} does not have the block size {} or the channel depths of the world",
                    buffer.size(),
                    1 << candidate.block_size_po2,
                )));
            }
            candidate
                .to_region_format()
                .validate_result()
                .map_err(|error| VoxelStreamError::BlockFormatMismatch(error.to_string()))?;
            candidate
        };
        // Re-read under the directory lock: another stream may have saved
        // since this instance last observed an absent sidecar. Do not ever
        // overwrite that format with this instance's candidate settings.
        // The forest stays held while the meta is taken below: the one order
        // of the two locks, which `ensure_meta_loaded` keeps as well.
        let init_lock = forest_init_lock(&self.directory)?;
        let _ = self.physical_forest.set(init_lock.clone());
        let _init_guard = init_lock.lock().unwrap_or_else(PoisonError::into_inner);
        let committed = RegionForestMeta::load(&self.directory)
            .map_err(|error| VoxelStreamError::Io(error.to_string()))?;
        let meta = if let Some(meta) = committed {
            meta
        } else {
            candidate
                .save(&self.directory)
                .map_err(|error| VoxelStreamError::Io(error.to_string()))?;
            candidate
        };
        let matches = meta.matches_buffer(buffer);
        let mut state = self.lock_meta();
        state.meta = meta;
        state.loaded = true;
        state.saved = true;
        if !matches {
            return Err(VoxelStreamError::BlockFormatMismatch(
                "locked forest meta does not match the buffer".to_string(),
            ));
        }
        Ok(state.meta.clone())
    }

    fn write_region_block(
        &self,
        query: VoxelSaveQuery<'_>,
        encoded: Option<&[u8]>,
    ) -> StreamResult<()> {
        // The world is taken before anything of this save reaches the
        // directory: the meta of a first save is written into it too.
        let writer = self
            .world_writer()
            .map_err(|error| map_region_error(error, &self.directory))?;
        let meta = self.persist_meta_from_block(query.voxel_buffer)?;
        let region_size = meta.region_size_blocks();
        let key =
            RegionKey::from_block_position(query.position_in_blocks, query.lod_index, region_size);
        let local_position = key.local_block_position(query.position_in_blocks, region_size);
        let region = self
            .get_or_open_region(key, true, meta.to_region_format(), Some(&writer))?
            .expect("create_if_not_found always returns a region or an error");
        region
            .with_file(|file| {
                if file.format() != &meta.to_region_format() {
                    return Err(RegionError::BlockFormatMismatch);
                }
                // The handle takes the switch as it is now: a region opened
                // by another stream, or before the switch was set, writes
                // under it.
                file.set_block_checksums(self.block_checksums());
                match encoded {
                    Some(payload) => file.save_block_payload(local_position, payload),
                    None => file.save_block(local_position, query.voxel_buffer, self.compression()),
                }
            })
            .map_err(|error| map_region_error(error, &region.path))
    }

    fn current_meta(&self) -> RegionForestMeta {
        self.lock_meta().meta.clone()
    }
}

impl VoxelStream for RegionFilesStream {
    fn load_voxel_block(&self, query: VoxelLoadQuery<'_>) -> StreamResult<LoadResult> {
        let has_meta = self.ensure_meta_loaded().map_err(|error| {
            // Report the requested block path when the directory itself
            // cannot be resolved, even if probing its metadata failed first.
            if let VoxelStreamError::Io(_) = error {
                let key = RegionKey::from_block_position(
                    query.position_in_blocks,
                    query.lod_index,
                    self.region_size,
                );
                let path = self.region_path(key);
                if let Err(cause) = region_identity_path(&path) {
                    return VoxelStreamError::Io(format!(
                        "resolve region path {}: {cause}",
                        path.display()
                    ));
                }
            }
            error
        })?;
        let meta = self.current_meta();
        if has_meta {
            meta.apply_channel_depths(query.voxel_buffer);
        }
        let region_size = meta.region_size_blocks();
        let key =
            RegionKey::from_block_position(query.position_in_blocks, query.lod_index, region_size);
        let local_position = key.local_block_position(query.position_in_blocks, region_size);
        let format = if has_meta {
            meta.to_region_format()
        } else {
            RegionFormat::default()
        };
        let Some(region) = self.get_or_open_region(key, false, format, None)? else {
            return Ok(LoadResult::NotFound);
        };
        let result = region.with_file(|file| {
            if has_meta && file.format() != &meta.to_region_format() {
                return Err(RegionError::BlockFormatMismatch);
            }
            let (_, status) = file.load_block_payload(
                local_position,
                query.voxel_buffer,
                crate::streams::DecodeLimits::default(),
            )?;
            // The payload says how large its block is, whatever the file does.
            if query.voxel_buffer.size() != Vector3i::splat(1 << file.format().block_size_po2) {
                return Err(RegionError::BlockFormatMismatch);
            }
            Ok(status)
        });
        match result {
            Ok(DeserializeStatus::Complete) => Ok(LoadResult::Found),
            Ok(DeserializeStatus::MetadataLost) => Ok(LoadResult::FoundWithoutMetadata),
            Err(RegionError::BlockNotFound | RegionError::NotFound(_)) => Ok(LoadResult::NotFound),
            Err(error) => Err(map_region_error(error, &region.path)),
        }
    }

    fn save_voxel_block(&self, query: VoxelSaveQuery<'_>) -> StreamResult<()> {
        self.write_region_block(query, None)
    }

    fn stored_format(&self) -> StreamResult<Option<StoredFormat>> {
        Ok(self.ensure_meta_loaded()?.then(|| {
            let meta = self.current_meta();
            StoredFormat {
                block_size: 1 << meta.block_size_po2,
                depths: meta.channel_depths,
            }
        }))
    }

    fn get_block_size_po2(&self) -> u8 {
        self.block_size_po2()
    }

    fn get_used_channels_mask(&self) -> u8 {
        ALL_CHANNELS_MASK
    }

    fn get_lod_count(&self) -> u8 {
        MAX_LOD as u8
    }

    fn get_supported_save_mode(&self) -> SaveMode {
        SaveMode::Filesystem
    }

    fn flush(&self) -> StreamResult<()> {
        let regions = self
            .lock_regions()
            .entries
            .values()
            .map(|(region, _)| region.clone())
            .collect::<Vec<_>>();
        // A stream through which this process writes rolls back what stands
        // unfinished in its files; one that only reads writes nothing.
        let writing = self
            .writer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        flush_all(regions, |region| {
            region
                .flush(writing)
                .map_err(|error| map_region_error(error, &region.path))
        })
    }

    fn get_save_generator_output(&self) -> bool {
        self.save_generator_output.load(Ordering::Relaxed)
    }
}

/// The handle of the region file at `path`, opened if it is not open yet;
/// `None` when there is no such file and `create_if_not_found` is false. An
/// open to save gives the writer of the world, which the handle then keeps
/// until it closes.
fn open_shared_region(
    path: PathBuf,
    create_if_not_found: bool,
    format: RegionFormat,
    block_checksums: bool,
    writer: Option<&Arc<WorldWriter>>,
) -> Result<Option<Arc<SharedRegionFile>>, VoxelStreamError> {
    // Never publish a lexical fallback: another alias may become resolvable
    // before this thread reaches `RegionFile::open`, yielding two handles.
    let Some(path) = region_identity_path(&path).map_err(|error| {
        VoxelStreamError::Io(format!("resolve region path {}: {error}", path.display()))
    })?
    else {
        if create_if_not_found {
            return Err(VoxelStreamError::Io(format!(
                "resolve region path {} after creating its parent",
                path.display()
            )));
        }
        return Ok(None);
    };
    let region = shared_region(path);
    if region.open(create_if_not_found, format, block_checksums, writer)? {
        Ok(Some(region))
    } else {
        Ok(None)
    }
}

fn region_identity_path(path: &Path) -> io::Result<Option<PathBuf>> {
    region_identity_path_with(
        path,
        |path| std::fs::canonicalize(path),
        |path| std::fs::metadata(path).map(|metadata| metadata.is_dir()),
    )
}

fn region_identity_path_with<C, D>(
    path: &Path,
    mut canonicalize: C,
    mut is_directory: D,
) -> io::Result<Option<PathBuf>>
where
    C: FnMut(&Path) -> io::Result<PathBuf>,
    D: FnMut(&Path) -> io::Result<bool>,
{
    match canonicalize(path) {
        Ok(canonical) => return Ok(Some(canonical)),
        Err(error) if is_resolution_absence(error.kind()) => {}
        Err(error) => return Err(error),
    }

    let Some((parent, file_name)) = path.parent().zip(path.file_name()) else {
        return Ok(None);
    };
    let canonical_parent = match canonicalize(parent) {
        Ok(canonical_parent) => canonical_parent,
        Err(error) if is_resolution_absence(error.kind()) => return Ok(None),
        Err(error) => return Err(error),
    };
    match is_directory(&canonical_parent) {
        Ok(true) => Ok(Some(canonical_parent.join(file_name))),
        Ok(false) => Ok(None),
        Err(error) if is_resolution_absence(error.kind()) => Ok(None),
        Err(error) => Err(error),
    }
}

fn is_resolution_absence(kind: io::ErrorKind) -> bool {
    matches!(kind, io::ErrorKind::NotFound | io::ErrorKind::NotADirectory)
}

fn shared_region(path: PathBuf) -> Arc<SharedRegionFile> {
    let registry = REGION_REGISTRY.get_or_init(|| Mutex::new(HashMap::new()));
    let mut registry = registry.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(region) = registry.get(&path).and_then(Weak::upgrade) {
        return region;
    }

    registry.retain(|_, region| region.strong_count() > 0);
    let region = Arc::new(SharedRegionFile::new(path.clone()));
    registry.insert(path, Arc::downgrade(&region));
    region
}

fn normalize_directory(directory: PathBuf) -> PathBuf {
    let absolute = if directory.is_absolute() {
        directory
    } else {
        match std::env::current_dir() {
            Ok(current_directory) => current_directory.join(directory),
            Err(_) => directory,
        }
    };

    let mut ancestor = Some(absolute.as_path());
    while let Some(path) = ancestor {
        if let Ok(canonical) = path.canonicalize() {
            let suffix = absolute.strip_prefix(path).unwrap_or(Path::new(""));
            return normalize_lexically(canonical.join(suffix));
        }
        ancestor = path.parent();
    }
    normalize_lexically(absolute)
}

fn normalize_lexically(path: PathBuf) -> PathBuf {
    let is_absolute = path.is_absolute();
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => {
                normalized.push(component.as_os_str());
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() && !is_absolute {
                    normalized.push(component.as_os_str());
                }
            }
        }
    }
    normalized
}

fn flush_all<I, T, F, E>(items: I, mut flush: F) -> Result<(), E>
where
    I: IntoIterator<Item = T>,
    F: FnMut(T) -> Result<(), E>,
{
    let mut first_error = None;
    for item in items {
        if let Err(error) = flush(item) {
            first_error.get_or_insert(error);
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

// The C++ module stores lodN under regions/. Retain the layout of an
// existing world, including the direct lodN paths used by earlier Rust builds.
fn regions_directory(root: &Path) -> PathBuf {
    let nested = root.join("regions");
    if nested.is_dir()
        && !(0..=MAX_LOD).any(|lod| root.join(format!("lod{lod}")).is_dir())
        && !nested.join(META_FILE_NAME).exists()
        && (0..=MAX_LOD).any(|lod| nested.join(format!("lod{lod}")).is_dir())
    {
        nested
    } else {
        root.to_owned()
    }
}

/// Whether a directory has a region file of any level.
fn holds_regions(root: &Path) -> Result<bool, VoxelStreamError> {
    let mut found = false;
    visit_region_files(root, |_, _, _| {
        found = true;
        Ok(())
    })?;
    Ok(found)
}

/// The layout the region files of a world were written in, from the header
/// of one that can be read. For a world whose meta is not there.
fn meta_of_regions(root: &Path) -> Result<Option<RegionForestMeta>, VoxelStreamError> {
    let mut found = None;
    visit_region_files(root, |path, _, _| {
        if found.is_none() {
            if let Ok(file) = RegionFile::open(&path, false) {
                let format = file.format();
                let mut meta = RegionForestMeta::from_settings(
                    format.block_size_po2,
                    format.region_size.x,
                    format.sector_size,
                );
                meta.channel_depths = format.channel_depths;
                found = (meta.to_region_format() == *format).then_some(meta);
            }
        }
        Ok(())
    })?;
    Ok(found)
}

fn visit_region_files(
    root: &Path,
    mut visit: impl FnMut(PathBuf, u8, Vector3i) -> Result<(), VoxelStreamError>,
) -> Result<(), VoxelStreamError> {
    if !root.is_dir() {
        return Ok(());
    }
    // Precedence is per region, just like get_or_open_region: a lod0 tree
    // does not make unrelated legacy files obsolete.
    let mut current_lod0 = HashSet::new();
    for lod in 0..=MAX_LOD as u8 {
        let lod_dir = root.join(format!("lod{lod}"));
        if lod_dir.is_dir() {
            visit_region_dir(&lod_dir, lod, &mut |path, lod, position| {
                if lod == 0 {
                    current_lod0.insert(position);
                }
                visit(path, lod, position)
            })?;
        }
    }
    visit_region_dir(root, 0, &mut |path, lod, position| {
        if current_lod0.contains(&position) {
            return Ok(());
        }
        visit(path, lod, position)
    })?;
    Ok(())
}

fn visit_region_dir(
    dir: &Path,
    lod_index: u8,
    visit: &mut impl FnMut(PathBuf, u8, Vector3i) -> Result<(), VoxelStreamError>,
) -> Result<(), VoxelStreamError> {
    let entries = std::fs::read_dir(dir).map_err(|error| {
        VoxelStreamError::Io(format!("read region directory {}: {error}", dir.display()))
    })?;
    for entry in entries {
        let entry = entry.map_err(|error| {
            VoxelStreamError::Io(format!("read region entry {}: {error}", dir.display()))
        })?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(position) = parse_region_file_name(name) else {
            continue;
        };
        visit(path, lod_index, position)?;
    }
    Ok(())
}

fn parse_region_file_name(name: &str) -> Option<Vector3i> {
    let name = name.strip_suffix(".vxr")?;
    let mut parts = name.split('.');
    if parts.next()? != "r" {
        return None;
    }
    let x = parts.next()?.parse().ok()?;
    let y = parts.next()?.parse().ok()?;
    let z = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(Vector3i::new(x, y, z))
}

#[cfg_attr(not(test), allow(dead_code))]
fn format_for_block(
    block: &VoxelBuffer,
    region_size: i32,
    sector_size: u32,
) -> Result<RegionFormat, VoxelStreamError> {
    let size = block.size();
    if size.x <= 0
        || size.x != size.y
        || size.x != size.z
        || !u32::try_from(size.x).is_ok_and(|axis_size| axis_size.is_power_of_two())
    {
        return Err(VoxelStreamError::BlockFormatMismatch(
            "block size must be cubic and a power of two".to_string(),
        ));
    }

    let block_size_po2 = u8::try_from(size.x.ilog2())
        .map_err(|_| VoxelStreamError::BlockFormatMismatch("block size po2 over u8".to_string()))?;
    let mut format = RegionFormat {
        block_size_po2,
        region_size: Vector3i::splat(region_size),
        sector_size,
        ..RegionFormat::default()
    };
    for channel_index in 0..MAX_CHANNELS {
        format.channel_depths[channel_index] = block.channel_depth(channel_index);
    }
    format.validate_result().map_err(|_| {
        VoxelStreamError::BlockFormatMismatch("region format rejected the settings".to_string())
    })?;
    Ok(format)
}

fn map_region_error(error: RegionError, path: &Path) -> VoxelStreamError {
    match error {
        RegionError::BlockFormatMismatch => VoxelStreamError::BlockFormatMismatch(
            "region file header rejected the block".to_string(),
        ),
        RegionError::InvalidBlockPosition => VoxelStreamError::InvalidBlockPosition {
            position: Vector3i::zero(),
        },
        RegionError::NotFound(message) | RegionError::Io(message) => {
            VoxelStreamError::Io(format!("region {}: {message}", path.display()))
        }
        // Names the world and its lock file already, and no region.
        RegionError::Locked(message) => VoxelStreamError::Io(format!("world locked: {message}")),
        RegionError::BadHeader(message) => {
            VoxelStreamError::CorruptData(format!("region {}: {message}", path.display()))
        }
        RegionError::Checksum { part, position } => VoxelStreamError::CorruptData(format!(
            "region {}: {}",
            path.display(),
            checksum_mismatch(part, position)
        )),
        RegionError::UnsupportedVersion(version) => VoxelStreamError::CorruptData(format!(
            "region {} has unsupported version {version}",
            path.display()
        )),
        RegionError::BlockSerializer(error) => {
            VoxelStreamError::CorruptData(format!("region {} block data: {error}", path.display()))
        }
        RegionError::BlockNotFound => VoxelStreamError::CorruptData(format!(
            "region {} block unexpectedly missing",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        flush_all, format_for_block, open_shared_region, region_identity_path_with,
        try_lock_exclusive, RegionFilesStream, RegionKey, TakePause, WorldWriter, WorldWriterEntry,
        LOCK_FILE_NAME, LOCK_RETRY_TIME, REGION_REGISTRY, REGION_SIZE, TAKE_PAUSE, WORLD_WRITERS,
    };
    use crate::math::Vector3i;
    use crate::storage::{Allocator, ChannelId, VoxelBuffer};
    use crate::streams::compressed_data::Compression;
    use crate::streams::region::forest_meta::{RegionForestMeta, META_FILE_NAME};
    use crate::streams::region::{RegionError, RegionFile};
    use crate::streams::{
        LoadResult, VoxelLoadQuery, VoxelSaveQuery, VoxelStream, VoxelStreamError,
    };
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{mpsc, Arc, Barrier, PoisonError};
    use std::time::{Duration, Instant};

    static NEXT_TEMP_DIR: AtomicU64 = AtomicU64::new(0);

    /// The world a test of a second process is given, one variable for each
    /// of them. Without its variable such a test returns at once: it has
    /// something to do only in the process its parent starts.
    const CHILD_WORLD_HELD: &str = "VOXEL_CORE_TEST_WORLD_HELD_BY_ANOTHER_PROCESS";
    const CHILD_WORLD_RELEASED: &str = "VOXEL_CORE_TEST_WORLD_RELEASED";
    const CHILD_WORLD_WRITTEN: &str = "VOXEL_CORE_TEST_WORLD_WRITTEN_BY_THE_CHILD";
    const CHILD_WRITE_ROUND: &str = "VOXEL_CORE_TEST_CHILD_WRITE_ROUND";

    /// The name the test binary lists the test `name` of this module under.
    fn child_test(name: &str) -> String {
        let (_, module) = module_path!().split_once("::").unwrap();
        format!("{module}::{name}")
    }

    /// Runs this test binary again, in a second process, with the test
    /// `name` of this module alone in it and `world` for it in `variable`:
    /// what it printed, and the code it ended with.
    fn run_in_second_process(name: &str, variable: &str, world: &Path) -> (String, Option<i32>) {
        run_in_second_process_with(name, &[(variable, world.as_os_str())])
    }

    /// [`run_in_second_process`] with every variable of `environment` set.
    fn run_in_second_process_with(
        name: &str,
        environment: &[(&str, &std::ffi::OsStr)],
    ) -> (String, Option<i32>) {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command.args([
            child_test(name).as_str(),
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ]);
        for (variable, value) in environment {
            command.env(variable, value);
        }
        let output = command.output().unwrap();
        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            output.status.code(),
        )
    }

    /// What a test of a second process ends with when the world refused it:
    /// it prints why, and ends with 7.
    fn refused_in_child(error: impl std::fmt::Display) -> ! {
        println!("REFUSED: {error}");
        std::process::exit(7);
    }

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let unique = NEXT_TEMP_DIR.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "godot-voxel-region-stream-{}-{unique}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn sample_block(value: u64) -> VoxelBuffer {
        let mut block = VoxelBuffer::with_size(Vector3i::splat(16));
        block.set_voxel(value, 1, 2, 3, ChannelId::Type.index());
        block
    }

    fn save(
        stream: &RegionFilesStream,
        position: Vector3i,
        lod_index: u8,
        block: &VoxelBuffer,
    ) -> Result<(), VoxelStreamError> {
        stream.save_voxel_block(VoxelSaveQuery::new(block, position, lod_index))
    }

    fn load(
        stream: &RegionFilesStream,
        position: Vector3i,
        lod_index: u8,
    ) -> Result<(LoadResult, VoxelBuffer), VoxelStreamError> {
        let mut block = VoxelBuffer::new(Allocator::Default);
        let result =
            stream.load_voxel_block(VoxelLoadQuery::new(&mut block, position, lod_index))?;
        Ok((result, block))
    }

    /// The writers alive in this process that name the entry of the lock
    /// file `key` in the registry, if the process has the world.
    fn writers_of(key: &Path) -> Option<usize> {
        let registry = WORLD_WRITERS.get_or_init(Default::default);
        let entries = registry
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        match entries.get(key) {
            Some(WorldWriterEntry::Held { users, .. }) => Some(*users),
            _ => None,
        }
    }

    /// Whether the registry has no entry for the lock file `key`: no writer
    /// of this process names it, and no taking of it stands.
    fn world_is_free(key: &Path) -> bool {
        let registry = WORLD_WRITERS.get_or_init(Default::default);
        let entries = registry
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        !entries.contains_key(key)
    }

    /// How long a test waits for a thread it started, or for a taking of a
    /// world to be held: a thread that waits for ever answers nothing,
    /// however long it is given.
    const THREAD_LIMIT: Duration = Duration::from_secs(10);

    /// A test's hold on the taking of one world: the thread taking it is
    /// held with the lock and without its entry in the registry, from
    /// [`Self::wait_until_held`] to [`Self::release`] or [`Self::abort`],
    /// and is let go when the hold is dropped.
    struct HeldTaking {
        world: PathBuf,
    }

    impl HeldTaking {
        /// Hold the next taking of the world whose region files are asked
        /// for in `world`, by the path the taking is asked by.
        fn new(world: &Path) -> Self {
            let (state, _) = TAKE_PAUSE.get_or_init(Default::default);
            state.lock().unwrap_or_else(PoisonError::into_inner).insert(
                world.to_path_buf(),
                TakePause {
                    paused: false,
                    resume: false,
                    abort: false,
                },
            );
            Self {
                world: world.to_path_buf(),
            }
        }

        /// Wait until the taking holds the lock of the world.
        fn wait_until_held(&self) {
            let (state, signal) = TAKE_PAUSE.get().unwrap();
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            let deadline = Instant::now() + THREAD_LIMIT;
            while !state.get(&self.world).is_some_and(|pause| pause.paused) {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    panic!(
                        "no taking of {} was held in {THREAD_LIMIT:?}",
                        self.world.display()
                    );
                }
                (state, _) = signal
                    .wait_timeout(state, left)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }

        /// Let the taking go on to its entry in the registry.
        fn release(&self) {
            let (state, signal) = TAKE_PAUSE.get().unwrap();
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(pause) = state.get_mut(&self.world) {
                pause.resume = true;
            }
            signal.notify_all();
        }

        /// End the taking where it is held, as a thread that is gone does:
        /// the thread taking the world panics.
        fn abort(&self) {
            let (state, signal) = TAKE_PAUSE.get().unwrap();
            let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(pause) = state.get_mut(&self.world) {
                pause.abort = true;
            }
            signal.notify_all();
        }
    }

    impl Drop for HeldTaking {
        fn drop(&mut self) {
            self.release();
            let (state, _) = TAKE_PAUSE.get().unwrap();
            state
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .remove(&self.world);
        }
    }

    /// Start a thread that answers `work` on a channel, and wait five times
    /// as long as a lock is asked for again: the channel, and what the thread
    /// answered meanwhile, `None` while it is still at work.
    fn answer_in_the_meantime<T: Send + 'static>(
        work: impl FnOnce() -> T + Send + 'static,
    ) -> (mpsc::Receiver<T>, Option<T>) {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(work());
        });
        let answered = receiver.recv_timeout(5 * LOCK_RETRY_TIME).ok();
        (receiver, answered)
    }

    #[test]
    fn first_savers_with_different_depths_commit_one_forest_format() {
        let dir = TestDir::new();
        let first = Arc::new(RegionFilesStream::new(dir.path().to_path_buf()));
        let second = Arc::new(RegionFilesStream::new(dir.path().to_path_buf()));
        assert_eq!(
            load(&first, Vector3i::zero(), 0).unwrap().0,
            LoadResult::NotFound
        );
        assert_eq!(
            load(&second, Vector3i::zero(), 0).unwrap().0,
            LoadResult::NotFound
        );
        let start = Arc::new(Barrier::new(2));
        let threads: Vec<_> = [first.clone(), second.clone()]
            .into_iter()
            .enumerate()
            .map(|(index, stream)| {
                let start = start.clone();
                std::thread::spawn(move || {
                    let mut block = sample_block(index as u64 + 1);
                    if index == 1 {
                        block.set_channel_depth(
                            ChannelId::Type.index(),
                            crate::storage::ChannelDepth::Bit32,
                        );
                    }
                    block.set_voxel(index as u64 + 1, 1, 2, 3, ChannelId::Type.index());
                    start.wait();
                    (
                        index,
                        save(&stream, Vector3i::new(index as i32, 0, 0), 0, &block),
                    )
                })
            })
            .collect();
        let results: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|(_, r)| r.is_ok()).count(), 1);
        assert!(results
            .iter()
            .any(|(_, r)| matches!(r, Err(VoxelStreamError::BlockFormatMismatch(_)))));
        first.flush().unwrap();
        second.flush().unwrap();
        drop((first, second));
        let reopened = RegionFilesStream::new(dir.path().to_path_buf());
        let winner = results.iter().find(|(_, r)| r.is_ok()).unwrap().0;
        let (result, block) = load(&reopened, Vector3i::new(winner as i32, 0, 0), 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(
            block.get_voxel(1, 2, 3, ChannelId::Type.index()),
            winner as u64 + 1
        );
        assert!(RegionForestMeta::load(dir.path())
            .unwrap()
            .unwrap()
            .matches_buffer(&block));
    }

    #[test]
    fn bounded_cache_evicts_the_oldest_region_and_reopens_it() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::with_settings(dir.path().to_owned(), 2, 512);
        let pos = |i| Vector3i::new(2 * i as i32, 0, 0);
        let key = |i| RegionKey::from_block_position(pos(i), 0, 2);
        for i in 0..super::MAX_CACHED_REGIONS {
            save(&stream, pos(i), 0, &sample_block(i as u64)).unwrap();
        }
        assert!(stream.get_cached_region(key(0)).is_some());
        save(
            &stream,
            pos(super::MAX_CACHED_REGIONS),
            0,
            &sample_block(97),
        )
        .unwrap();
        assert_eq!(
            stream.lock_regions().entries.len(),
            super::MAX_CACHED_REGIONS
        );
        assert!(stream.get_cached_region(key(0)).is_some());
        assert!(stream.get_cached_region(key(1)).is_none());
        let (result, reloaded) = load(&stream, pos(1), 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(reloaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 1);
    }

    #[test]
    fn invalid_wire_layout_cannot_poison_a_world() {
        let dir = TestDir::new();
        for (edge, sector) in [(256, 512), (16, 65536), (16, 1), (16, 0)] {
            let stream = RegionFilesStream::with_settings(dir.path().to_owned(), edge, sector);
            assert!(save(&stream, Vector3i::zero(), 0, &sample_block(7)).is_err());
            assert!(!dir.path().join("meta.vxrm").exists());
        }
    }

    #[test]
    fn nested_regions_keep_their_layout_after_reopening_and_conversion() {
        let dir = TestDir::new();
        let path = dir.path();
        let stream = RegionFilesStream::new(path.to_owned());
        let pos = Vector3i::new(-17, 0, 0);
        save(&stream, pos, 0, &sample_block(77)).unwrap();
        drop(stream);
        let nested = path.join("regions");
        std::fs::create_dir(&nested).unwrap();
        std::fs::rename(path.join("lod0"), nested.join("lod0")).unwrap();
        let alias = RegionFilesStream::new(nested.clone());
        assert!(RegionFilesStream::convert_in_place(path, 8, 1024, 4, false).is_err());
        drop(alias);
        let reopened = RegionFilesStream::new(path.to_owned());
        assert!(RegionFilesStream::convert_in_place(&nested, 8, 1024, 4, false).is_err());
        assert_eq!(load(&reopened, pos, 0).unwrap().0, LoadResult::Found);
        save(&reopened, pos, 1, &sample_block(42)).unwrap();
        drop(reopened);
        assert_eq!(
            RegionFilesStream::convert_in_place(path, 8, 1024, 4, false).unwrap(),
            2
        );
        let converted = RegionFilesStream::new(path.to_owned());
        for (lod, value) in [(0, 77), (1, 42)] {
            let (_, block) = load(&converted, pos, lod).unwrap();
            assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), value);
            assert!(nested.join(format!("lod{lod}/r.-3.0.0.vxr")).exists());
            assert!(!path.join(format!("lod{lod}")).exists());
        }
    }

    #[test]
    fn block_resize_round_trips_negative_positions_channels_metadata_and_lods() {
        use crate::storage::MetadataValue;
        let dir = TestDir::new();
        let path = dir.path();
        let stream = RegionFilesStream::new(path.to_owned());
        let positions = [Vector3i::new(-2, 1, -1), Vector3i::new(-1, 1, -1)];
        for (i, pos) in positions.into_iter().enumerate() {
            let mut block = sample_block(42 + i as u64);
            block.set_voxel_metadata(Vector3i::splat(15), MetadataValue::Int(i as i64));
            block.fill(7 + i as u64, ChannelId::Color.index());
            save(&stream, pos, 2, &block).unwrap();
        }
        drop(stream);
        RegionFilesStream::convert_in_place(path, 8, 4096, 5, false).unwrap();
        let large = RegionFilesStream::new(path.to_owned());
        let (found, merged) = load(&large, Vector3i::new(-1, 0, -1), 2).unwrap();
        assert_eq!(found, LoadResult::Found);
        assert_eq!(merged.size(), Vector3i::splat(32));
        assert_eq!(merged.get_voxel(1, 18, 19, 0), 42);
        assert_eq!(merged.get_voxel(17, 18, 19, 0), 43);
        assert_eq!(merged.get_voxel(17, 2, 19, 0), 0);
        drop(large);
        RegionFilesStream::convert_in_place(path, 8, 512, 4, false).unwrap();
        let small = RegionFilesStream::new(path.to_owned());
        for (i, pos) in positions.into_iter().enumerate() {
            let (found, block) = load(&small, pos, 2).unwrap();
            assert_eq!(found, LoadResult::Found);
            assert_eq!(block.size(), Vector3i::splat(16));
            assert_eq!(block.get_voxel(1, 2, 3, 0), 42 + i as u64);
            assert_eq!(
                block.get_voxel(0, 0, 0, ChannelId::Color.index()),
                7 + i as u64
            );
            assert_eq!(
                block.voxel_metadata(Vector3i::splat(15)),
                Some(&MetadataValue::Int(i as i64))
            );
        }
    }

    /// The settings of the stream lay out a new world, not one whose
    /// `meta.vxrm` went missing: the region files know how they are laid out.
    #[test]
    fn a_world_without_its_meta_keeps_the_layout_of_its_regions() {
        let dir = TestDir::new();
        let path = dir.path();
        let first = Vector3i::new(9, 0, 0);
        let stream = RegionFilesStream::with_settings(path.to_owned(), 8, 1024);
        save(&stream, first, 0, &sample_block(42)).unwrap();
        drop(stream);
        std::fs::remove_file(path.join(META_FILE_NAME)).unwrap();

        let stream = RegionFilesStream::with_settings(path.to_owned(), 32, 512);
        let (found, block) = load(&stream, first, 0).unwrap();
        assert_eq!(found, LoadResult::Found);
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 42);
        let mut other_depth = sample_block(43);
        other_depth.set_channel_depth(ChannelId::Sdf.index(), crate::storage::ChannelDepth::Bit8);
        assert!(matches!(
            save(&stream, Vector3i::new(10, 0, 0), 0, &other_depth),
            Err(VoxelStreamError::BlockFormatMismatch(_))
        ));
        save(&stream, Vector3i::new(10, 0, 0), 0, &sample_block(44)).unwrap();
        let meta = RegionForestMeta::load(path).unwrap().unwrap();
        assert_eq!((meta.region_size_blocks(), meta.sector_size), (8, 1024));
        drop(stream);
        let stream = RegionFilesStream::new(path.to_owned());
        for (x, value) in [(9, 42), (10, 44)] {
            let (found, block) = load(&stream, Vector3i::new(x, 0, 0), 0).unwrap();
            assert_eq!(found, LoadResult::Found);
            assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), value);
        }
    }

    #[test]
    fn a_block_of_another_size_than_its_world_is_refused() {
        use crate::streams::{block_serializer, compressed_data};
        let dir = TestDir::new();
        let stream = RegionFilesStream::new(dir.path().to_owned());
        let position = Vector3i::new(1, 0, 0);
        let mut bytes = Vec::new();
        block_serializer::serialize(&VoxelBuffer::with_size(Vector3i::splat(8)), &mut bytes)
            .unwrap();
        let mut payload = Vec::new();
        compressed_data::compress(&bytes, &mut payload, Compression::None).unwrap();
        stream
            .write_region_block(
                VoxelSaveQuery::new(&sample_block(1), position, 0),
                Some(&payload),
            )
            .unwrap();
        assert!(matches!(
            load(&stream, position, 0),
            Err(VoxelStreamError::BlockFormatMismatch(_))
        ));
    }

    #[test]
    fn a_load_tells_of_metadata_it_could_not_read() {
        use crate::streams::{block_serializer, compressed_data};
        let dir = TestDir::new();
        let stream = RegionFilesStream::new(dir.path().to_owned());
        let block = sample_block(42);
        let mut bytes = Vec::new();
        block_serializer::serialize(&block, &mut bytes).unwrap();
        let magic = bytes.split_off(bytes.len() - 4);
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&[32, 1]);
        bytes.extend_from_slice(&magic);
        let mut payload = Vec::new();
        compressed_data::compress(&bytes, &mut payload, Compression::None).unwrap();
        stream
            .write_region_block(
                VoxelSaveQuery::new(&block, Vector3i::zero(), 0),
                Some(&payload),
            )
            .unwrap();
        let (found, block) = load(&stream, Vector3i::zero(), 0).unwrap();
        assert_eq!(found, LoadResult::FoundWithoutMetadata);
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 42);
    }

    /// A copy writes over the blocks it brings and leaves the others, which
    /// would make one world of two.
    #[test]
    fn a_copy_refuses_a_destination_that_holds_a_world() {
        let (source, destination) = (TestDir::new(), TestDir::new());
        for (dir, value) in [(&source, 11), (&destination, 22)] {
            let stream = RegionFilesStream::new(dir.path().to_owned());
            save(&stream, Vector3i::zero(), 0, &sample_block(value)).unwrap();
        }
        let copy = || {
            RegionFilesStream::convert_directory(
                source.path().to_owned(),
                destination.path().to_owned(),
                16,
                512,
                false,
            )
        };
        assert!(copy().is_err());
        std::fs::remove_file(destination.path().join(META_FILE_NAME)).unwrap();
        assert!(copy().is_err(), "region files alone are a world as well");
        let stream = RegionFilesStream::new(destination.path().to_owned());
        let (_, block) = load(&stream, Vector3i::zero(), 0).unwrap();
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 22);
    }

    #[test]
    fn layout_conversion_preserves_foreign_metadata_and_original_compression_verbatim() {
        use crate::streams::{block_serializer, compressed_data, DecodeLimits};
        let dir = TestDir::new();
        let path = dir.path();
        let stream = RegionFilesStream::new(path.to_owned());
        let block = sample_block(42);
        let mut bytes = Vec::new();
        block_serializer::serialize(&block, &mut bytes).unwrap();
        let magic = bytes.split_off(bytes.len() - 4);
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&[32, 1]);
        bytes.extend_from_slice(&magic);
        let mut payload = Vec::new();
        compressed_data::compress(&bytes, &mut payload, Compression::None).unwrap();
        let mut decoded = VoxelBuffer::new(Allocator::Default);
        assert_eq!(
            block_serializer::decompress_and_deserialize_with_limits(
                &payload,
                &mut decoded,
                DecodeLimits::default()
            )
            .unwrap(),
            block_serializer::DeserializeStatus::MetadataLost
        );
        stream
            .write_region_block(
                VoxelSaveQuery::new(&block, Vector3i::new(20, 0, 0), 0),
                Some(&payload),
            )
            .unwrap();
        drop(stream);
        assert!(RegionFilesStream::convert_in_place(path, 8, 1024, 3, false).is_err());
        assert_eq!(
            RegionFilesStream::convert_in_place(path, 8, 1024, 4, false).unwrap(),
            1
        );
        let mut file = RegionFile::open(&path.join("lod0/r.2.0.0.vxr"), false).unwrap();
        let (output, _) = file
            .load_block_payload(
                Vector3i::new(4, 0, 0),
                &mut decoded,
                DecodeLimits::default(),
            )
            .unwrap();
        assert_eq!(output, payload);
    }

    #[test]
    fn conversion_rejects_mixed_headers_before_replacing_any_originals() {
        let dir = TestDir::new();
        let path = dir.path();
        let stream = RegionFilesStream::with_settings(path.to_owned(), 16, 512);
        save(&stream, Vector3i::new(16, 0, 0), 0, &sample_block(77)).unwrap();
        drop(stream);
        let second = path.join("lod0/r.2.0.0.vxr");
        let block = sample_block(42);
        let format = format_for_block(&block, 8, 512).unwrap();
        let mut file = RegionFile::open_with_format(&second, true, format).unwrap();
        file.save_block(Vector3i::zero(), &block, Compression::Lz4)
            .unwrap();
        drop(file);
        let original = std::fs::read(&second).unwrap();
        assert!(RegionFilesStream::convert_in_place(path, 8, 1024, 4, false).is_err());
        assert_eq!(std::fs::read(second).unwrap(), original);
        let reopened = RegionFilesStream::new(path.to_owned());
        assert_eq!(
            load(&reopened, Vector3i::new(16, 0, 0), 0)
                .unwrap()
                .1
                .get_voxel(1, 2, 3, ChannelId::Type.index()),
            77
        );
    }

    #[test]
    fn non_directory_parent_allows_generation_and_retries_the_save_after_repair() {
        let dir = TestDir::new();
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"not a directory").unwrap();
        let stream = RegionFilesStream::new(blocker.join("world"));
        let pos = Vector3i::zero();
        assert_eq!(load(&stream, pos, 0).unwrap().0, LoadResult::NotFound);
        assert!(save(&stream, pos, 0, &sample_block(77)).is_err());
        std::fs::remove_file(blocker).unwrap();
        save(&stream, pos, 0, &sample_block(77)).unwrap();
        assert_eq!(load(&stream, pos, 0).unwrap().0, LoadResult::Found);
    }

    #[test]
    fn invalid_existing_sidecar_cannot_panic_on_load() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::new(dir.path().to_owned());
        save(&stream, Vector3i::zero(), 0, &sample_block(7)).unwrap();
        drop(stream);
        let mut meta = RegionForestMeta::load(dir.path()).unwrap().unwrap();
        meta.sector_size = 1;
        std::fs::write(dir.path().join(META_FILE_NAME), meta.to_json()).unwrap();
        let reopened = RegionFilesStream::new(dir.path().to_owned());
        assert!(matches!(
            load(&reopened, Vector3i::zero(), 0),
            Err(VoxelStreamError::CorruptData(_))
        ));
    }

    #[test]
    fn offline_conversion_preserves_unrelated_files_and_refuses_live_or_interrupted_worlds() {
        let dir = TestDir::new();
        let path = dir.path();
        let stream = RegionFilesStream::new(path.to_owned());
        let pos = Vector3i::new(-17, 0, 0);
        save(&stream, pos, 0, &sample_block(77)).unwrap();
        let convert = || RegionFilesStream::convert_in_place(path, 8, 1024, 4, false);
        assert!(convert().is_err(), "a live stream still uses these files");
        drop(stream);
        let stage = path.join(".voxel-conversion");
        std::fs::create_dir(&stage).unwrap();
        assert!(convert().is_err());
        assert!(stage.exists());
        std::fs::remove_dir(&stage).unwrap();
        std::fs::create_dir(path.join("regions")).unwrap();
        let note = path.join("lod0/notes.txt");
        std::fs::write(&note, "keep").unwrap();
        let other = path.join("lodge");
        std::fs::write(&other, "keep").unwrap();
        assert_eq!(convert().unwrap(), 1);
        assert_eq!(std::fs::read_to_string(note).unwrap(), "keep");
        assert_eq!(std::fs::read_to_string(other).unwrap(), "keep");
        assert!(!stage.exists());
        assert!(!path.join("lod0/r.-1.0.0.vxr").exists());
        assert!(path.join("lod0/r.-3.0.0.vxr").exists());
        let reopened = RegionFilesStream::new(path.to_owned());
        let (_, block) = load(&reopened, pos, 0).unwrap();
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 77);
    }

    #[test]
    fn conversion_prefers_current_duplicate_but_keeps_other_legacy_regions() {
        let dir = TestDir::new();
        let dest = TestDir::new();
        {
            let stream = RegionFilesStream::with_settings(dir.path().to_path_buf(), 16, 512);
            save(&stream, Vector3i::zero(), 0, &sample_block(1)).unwrap();
            stream.flush().unwrap();
        }
        std::fs::copy(
            dir.path().join("lod0/r.0.0.0.vxr"),
            dir.path().join("r.0.0.0.vxr"),
        )
        .unwrap();
        {
            let stream = RegionFilesStream::with_settings(dir.path().to_path_buf(), 16, 512);
            save(&stream, Vector3i::zero(), 0, &sample_block(2)).unwrap();
            stream.flush().unwrap();
        }
        let copied = RegionFilesStream::convert_directory(
            dir.path().to_path_buf(),
            dest.path().to_path_buf(),
            32,
            512,
            false,
        )
        .unwrap();
        assert_eq!(copied, 1);
        let stream = RegionFilesStream::new(dest.path().to_path_buf());
        assert_eq!(
            load(&stream, Vector3i::zero(), 0).unwrap().1.get_voxel(
                1,
                2,
                3,
                ChannelId::Type.index()
            ),
            2
        );
    }

    #[test]
    fn copying_a_directory_needs_its_streams_closed() {
        let dir = TestDir::new();
        let dest = TestDir::new();
        let path = dir.path();
        let live = RegionFilesStream::new(path.to_owned());
        save(&live, Vector3i::zero(), 0, &sample_block(3)).unwrap();
        live.flush().unwrap();
        let copy = |source: &Path, destination: &Path| {
            RegionFilesStream::convert_directory(
                source.to_path_buf(),
                destination.to_path_buf(),
                16,
                512,
                false,
            )
        };
        assert_eq!(
            copy(path, dest.path()).unwrap_err(),
            VoxelStreamError::Io(
                "close streams using the source directory before copying it".into()
            )
        );
        assert!(
            !dest.path().join(META_FILE_NAME).exists(),
            "a refused copy writes nothing"
        );
        assert_eq!(
            copy(path, path).unwrap_err(),
            VoxelStreamError::Io("the destination is the source directory".into())
        );
        drop(live);
        // A nested layout is read from `regions/`, which may be open as a
        // world of its own.
        std::fs::create_dir(path.join("regions")).unwrap();
        std::fs::rename(path.join("lod0"), path.join("regions/lod0")).unwrap();
        let alias = RegionFilesStream::new(path.join("regions"));
        assert_eq!(
            copy(path, dest.path()).unwrap_err(),
            VoxelStreamError::Io(
                "close streams using the source directory before copying it".into()
            )
        );
        drop(alias);
        assert_eq!(copy(path, dest.path()).unwrap(), 1);
        let stream = RegionFilesStream::new(dest.path().to_owned());
        assert_eq!(
            load(&stream, Vector3i::zero(), 0).unwrap().1.get_voxel(
                1,
                2,
                3,
                ChannelId::Type.index()
            ),
            3
        );
    }

    #[test]
    fn round_trips_negative_block_position() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let position = Vector3i::new(-1, -33, 2);

        save(&stream, position, 0, &sample_block(41)).unwrap();
        stream.flush().unwrap();
        drop(stream);
        let reopened = RegionFilesStream::new(dir.path().to_path_buf());
        let (result, loaded) = load(&reopened, position, 0).unwrap();

        assert_eq!(result, LoadResult::Found);
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 41);
        assert!(dir.path().join("lod0/r.-1.-2.0.vxr").is_file());
    }

    #[test]
    fn with_settings_uses_configured_region_size() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::with_settings(dir.path().to_path_buf(), 16, 256);
        assert_eq!(stream.region_size(), 16);
        assert_eq!(stream.sector_size(), 256);
        save(&stream, Vector3i::new(17, 0, 0), 0, &sample_block(9)).unwrap();
        stream.flush().unwrap();
        drop(stream);
        let reopened = RegionFilesStream::with_settings(dir.path().to_path_buf(), 16, 256);
        let (result, loaded) = load(&reopened, Vector3i::new(17, 0, 0), 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 9);
        // region_size 16 → block 17 maps to region x=1.
        assert!(dir.path().join("lod0/r.1.0.0.vxr").is_file());
    }

    #[test]
    fn convert_directory_rewrites_blocks_under_new_region_size() {
        let src = TestDir::new();
        let stream = RegionFilesStream::with_settings(src.path().to_path_buf(), 32, 512);
        save(&stream, Vector3i::new(17, 0, 0), 0, &sample_block(11)).unwrap();
        stream.flush().unwrap();
        drop(stream);

        let dest = TestDir::new();
        let copied = RegionFilesStream::convert_directory(
            src.path().to_path_buf(),
            dest.path().to_path_buf(),
            16,
            256,
            false,
        )
        .unwrap();
        assert_eq!(copied, 1);
        let reopened = RegionFilesStream::with_settings(dest.path().to_path_buf(), 16, 256);
        let (result, loaded) = load(&reopened, Vector3i::new(17, 0, 0), 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 11);
        assert!(dest.path().join("lod0/r.1.0.0.vxr").is_file());
        assert!(dest.path().join(META_FILE_NAME).is_file());
    }

    #[test]
    fn region_stream_round_trips_metadata_across_reopen() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let position = Vector3i::new(2, -3, 4);

        let mut block = sample_block(41);
        block.set_block_metadata(crate::storage::MetadataValue::Bytes(vec![9, 8, 7]));
        block.set_voxel_metadata(
            Vector3i::new(1, 2, 3),
            crate::storage::MetadataValue::Text("maple".into()),
        );
        save(&stream, position, 0, &block).unwrap();
        stream.flush().unwrap();
        drop(stream);

        let reopened = RegionFilesStream::new(dir.path().to_path_buf());
        let (result, loaded) = load(&reopened, position, 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(
            *loaded.block_metadata(),
            crate::storage::MetadataValue::Bytes(vec![9, 8, 7])
        );
        assert_eq!(
            loaded.voxel_metadata(Vector3i::new(1, 2, 3)),
            Some(&crate::storage::MetadataValue::Text("maple".into()))
        );
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 41);
    }

    #[test]
    fn invalid_conversion_leaves_no_destination() {
        let src = TestDir::new();
        let parent = TestDir::new();
        let dest = parent.path().join("converted");
        for sector in [0, u32::from(u16::MAX) + 1] {
            for checksums in [false, true] {
                assert!(RegionFilesStream::convert_directory(
                    src.path().to_owned(),
                    dest.clone(),
                    16,
                    sector,
                    checksums
                )
                .is_err());
                assert!(!dest.exists());
            }
        }
    }

    #[test]
    fn convert_directory_preserves_metadata() {
        let src = TestDir::new();
        let stream = RegionFilesStream::with_settings(src.path().to_path_buf(), 32, 512);
        let mut block = sample_block(11);
        block.set_block_metadata(crate::storage::MetadataValue::Int(5));
        block.set_voxel_metadata(
            Vector3i::new(1, 2, 3),
            crate::storage::MetadataValue::Float(1.5),
        );
        save(&stream, Vector3i::new(17, 0, 0), 0, &block).unwrap();
        stream.flush().unwrap();
        drop(stream);

        let dest = TestDir::new();
        let copied = RegionFilesStream::convert_directory(
            src.path().to_path_buf(),
            dest.path().to_path_buf(),
            16,
            256,
            false,
        )
        .unwrap();
        assert_eq!(copied, 1);
        let reopened = RegionFilesStream::with_settings(dest.path().to_path_buf(), 16, 256);
        let (result, loaded) = load(&reopened, Vector3i::new(17, 0, 0), 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(
            *loaded.block_metadata(),
            crate::storage::MetadataValue::Int(5)
        );
        assert_eq!(
            loaded.voxel_metadata(Vector3i::new(1, 2, 3)),
            Some(&crate::storage::MetadataValue::Float(1.5))
        );
    }

    #[test]
    fn first_save_with_mismatched_block_size_does_not_poison_meta() {
        // The stream's block_size_po2 (4 -> 16) does not match the actual
        // buffer (32): the first save must fail WITHOUT writing meta.vxrm,
        // so a subsequent correctly-sized save still succeeds.
        let dir = TestDir::new();
        let stream = RegionFilesStream::with_block_size(dir.path().to_path_buf(), 16, 256, 4);
        let wrong = VoxelBuffer::with_size(Vector3i::splat(32));

        assert!(matches!(
            save(&stream, Vector3i::zero(), 0, &wrong),
            Err(VoxelStreamError::BlockFormatMismatch(_))
        ));
        assert!(
            !dir.path().join(META_FILE_NAME).is_file(),
            "a rejected first save must not lock the forest format"
        );

        let right = VoxelBuffer::with_size(Vector3i::splat(16));
        save(&stream, Vector3i::zero(), 0, &right).unwrap();
        assert!(dir.path().join(META_FILE_NAME).is_file());
    }

    #[test]
    fn first_save_writes_meta_vxrm_and_locks_channel_depths() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::with_block_size(dir.path().to_path_buf(), 16, 256, 4);
        let mut block = sample_block(3);
        block.set_channel_depth(ChannelId::Sdf.index(), crate::storage::ChannelDepth::Bit32);
        save(&stream, Vector3i::zero(), 0, &block).unwrap();
        stream.flush().unwrap();
        drop(stream);

        let meta_path = dir.path().join(META_FILE_NAME);
        assert!(meta_path.is_file());
        let meta =
            RegionForestMeta::from_json(&std::fs::read_to_string(meta_path).unwrap()).unwrap();
        assert_eq!(meta.block_size_po2, 4);
        assert_eq!(meta.region_size_po2, 4);
        assert_eq!(meta.sector_size, 256);
        assert_eq!(
            meta.channel_depths[ChannelId::Sdf.index()],
            crate::storage::ChannelDepth::Bit32
        );

        let reopened = RegionFilesStream::with_block_size(dir.path().to_path_buf(), 16, 256, 4);
        let (result, loaded) = load(&reopened, Vector3i::zero(), 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(
            loaded.channel_depth(ChannelId::Sdf.index()),
            crate::storage::ChannelDepth::Bit32
        );
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 3);

        let mut other = sample_block(4);
        other.set_channel_depth(ChannelId::Sdf.index(), crate::storage::ChannelDepth::Bit8);
        assert!(matches!(
            save(&reopened, Vector3i::new(1, 0, 0), 0, &other),
            Err(VoxelStreamError::BlockFormatMismatch(_))
        ));
    }

    #[test]
    fn keeps_same_position_separate_across_lods() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let position = Vector3i::new(3, 4, 5);

        save(&stream, position, 0, &sample_block(10)).unwrap();
        save(&stream, position, 1, &sample_block(20)).unwrap();

        let (lod0_result, lod0) = load(&stream, position, 0).unwrap();
        let (lod1_result, lod1) = load(&stream, position, 1).unwrap();
        assert_eq!(lod0_result, LoadResult::Found);
        assert_eq!(lod1_result, LoadResult::Found);
        assert_eq!(lod0.get_voxel(1, 2, 3, ChannelId::Type.index()), 10);
        assert_eq!(lod1.get_voxel(1, 2, 3, ChannelId::Type.index()), 20);
    }

    #[test]
    fn concurrent_saves_to_one_region_preserve_every_block() {
        const BLOCK_COUNT: usize = 8;

        let dir = TestDir::new();
        let stream = Arc::new(RegionFilesStream::new(dir.path().to_path_buf()));
        let start = Arc::new(Barrier::new(BLOCK_COUNT));
        let mut threads = Vec::new();
        for index in 0..BLOCK_COUNT {
            let stream = stream.clone();
            let start = start.clone();
            threads.push(std::thread::spawn(move || {
                let block = sample_block(index as u64 + 1);
                start.wait();
                save(&stream, Vector3i::new(index as i32, 0, 0), 0, &block).unwrap();
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        stream.flush().unwrap();
        drop(stream);
        let reopened = RegionFilesStream::new(dir.path().to_path_buf());

        for index in 0..BLOCK_COUNT {
            let (result, block) = load(&reopened, Vector3i::new(index as i32, 0, 0), 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            assert_eq!(
                block.get_voxel(1, 2, 3, ChannelId::Type.index()),
                index as u64 + 1
            );
        }
    }

    #[test]
    fn unresolved_load_probe_does_not_publish_a_registry_entry() {
        let dir = TestDir::new();
        let unresolved_path = dir
            .path()
            .join("not-created")
            .join("lod0")
            .join("r.0.0.0.vxr");

        let region = open_shared_region(
            unresolved_path.clone(),
            false,
            format_for_block(&sample_block(1), REGION_SIZE, 512).unwrap(),
            false,
            None,
        )
        .unwrap();

        assert!(region.is_none());
        if let Some(registry) = REGION_REGISTRY.get() {
            let registry = registry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            assert!(
                !registry.contains_key(&unresolved_path),
                "an unresolved raw path was published before its physical identity existed"
            );
        }
    }

    #[test]
    fn missing_region_load_returns_not_found() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::new(dir.path().join("not-created"));

        let (result, _) = load(&stream, Vector3i::zero(), 0).unwrap();

        assert_eq!(result, LoadResult::NotFound);
    }

    #[test]
    fn creating_region_requires_a_resolved_parent() {
        let dir = TestDir::new();
        let unresolved_path = dir
            .path()
            .join("not-created")
            .join("lod0")
            .join("r.0.0.0.vxr");

        let error = match open_shared_region(
            unresolved_path,
            true,
            format_for_block(&sample_block(1), REGION_SIZE, 512).unwrap(),
            false,
            None,
        ) {
            Err(error) => error,
            Ok(_) => panic!("creation must not publish a region without a resolved parent"),
        };

        assert!(matches!(error, VoxelStreamError::Io(_)));
    }

    #[test]
    fn resolver_classifies_missing_or_non_directory_parent_as_absent() {
        for parent_error in [io::ErrorKind::NotFound, io::ErrorKind::NotADirectory] {
            let path = Path::new("/unresolved/lod0/r.0.0.0.vxr");
            let resolved = region_identity_path_with(
                path,
                |candidate| {
                    if candidate == path {
                        Err(io::Error::new(io::ErrorKind::NotFound, "missing target"))
                    } else {
                        Err(io::Error::new(parent_error, "unusable parent"))
                    }
                },
                |_| panic!("metadata must not run for an unresolved parent"),
            )
            .unwrap();

            assert_eq!(resolved, None);
        }
    }

    #[test]
    fn resolver_propagates_permission_denied() {
        let error = region_identity_path_with(
            Path::new("/unreadable/lod0/r.0.0.0.vxr"),
            |_| {
                Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "permission denied",
                ))
            },
            |_| panic!("metadata must not run after a canonicalization error"),
        )
        .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn resolver_propagates_parent_metadata_error() {
        let path = Path::new("/pending/lod0/r.0.0.0.vxr");
        let canonical_parent = PathBuf::from("/canonical/lod0");
        let error = region_identity_path_with(
            path,
            |candidate| {
                if candidate == path {
                    Err(io::Error::new(io::ErrorKind::NotFound, "missing target"))
                } else {
                    Ok(canonical_parent.clone())
                }
            },
            |_| Err(io::Error::new(io::ErrorKind::TimedOut, "metadata timeout")),
        )
        .unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
    }

    #[cfg(unix)]
    #[test]
    fn region_identity_resolution_io_error_is_reported_not_missing() {
        let dir = TestDir::new();
        let directory = dir.path().join("loop");
        std::os::unix::fs::symlink("loop", &directory).unwrap();
        let stream = RegionFilesStream::new(directory);

        let error = load(&stream, Vector3i::zero(), 0).unwrap_err();

        let VoxelStreamError::Io(message) = error else {
            panic!("expected I/O error");
        };
        assert!(message.contains("resolve region path"));
        assert!(message.contains("r.0.0.0.vxr"));
    }

    #[test]
    fn separate_streams_share_one_handle_for_concurrent_saves() {
        let dir = TestDir::new();
        let directory = dir.path().join("not-created").join("voxel-data");
        let alias = dir
            .path()
            .join("not-created")
            .join("unused")
            .join("..")
            .join("voxel-data");
        let first = Arc::new(RegionFilesStream::new(directory.clone()));
        let second = Arc::new(RegionFilesStream::new(alias));
        let key = RegionKey::from_block_position(Vector3i::zero(), 0, REGION_SIZE);
        let format = format_for_block(&sample_block(1), REGION_SIZE, 512).unwrap();

        save(&first, Vector3i::zero(), 0, &sample_block(1)).unwrap();
        let first_writer = first.world_writer().unwrap();
        let second_writer = second.world_writer().unwrap();
        let first_region = first
            .get_or_open_region(key, true, format.clone(), Some(&first_writer))
            .unwrap()
            .unwrap();
        let second_region = second
            .get_or_open_region(key, true, format, Some(&second_writer))
            .unwrap()
            .unwrap();
        assert!(
            Arc::ptr_eq(&first_region, &second_region),
            "separate streams opened distinct handles for one normalized region path"
        );

        let start = Arc::new(Barrier::new(2));
        let first_thread = {
            let stream = first.clone();
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                save(&stream, Vector3i::new(1, 0, 0), 0, &sample_block(11)).unwrap();
            })
        };
        let second_thread = {
            let stream = second.clone();
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                save(&stream, Vector3i::new(2, 0, 0), 0, &sample_block(22)).unwrap();
            })
        };
        first_thread.join().unwrap();
        second_thread.join().unwrap();
        first.flush().unwrap();
        second.flush().unwrap();
        drop(first_region);
        drop(second_region);
        drop(first);
        drop(second);

        let reopened = RegionFilesStream::new(directory);
        for (position, expected) in [(Vector3i::new(1, 0, 0), 11), (Vector3i::new(2, 0, 0), 22)] {
            let (result, block) = load(&reopened, position, 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), expected);
        }
    }

    #[cfg(unix)]
    #[test]
    fn simultaneous_first_saves_through_physical_aliases_share_one_handle() {
        let dir = TestDir::new();
        let physical_directory = dir.path().join("physical");
        let first_directory = dir.path().join("first-alias").join("voxel-data");
        let second_directory = dir.path().join("second-alias").join("voxel-data");
        let first = Arc::new(RegionFilesStream::new(first_directory));
        let second = Arc::new(RegionFilesStream::new(second_directory));
        std::fs::create_dir_all(&physical_directory).unwrap();
        std::os::unix::fs::symlink(&physical_directory, dir.path().join("first-alias")).unwrap();
        std::os::unix::fs::symlink(&physical_directory, dir.path().join("second-alias")).unwrap();

        let key = RegionKey::from_block_position(Vector3i::zero(), 0, REGION_SIZE);
        let start = Arc::new(Barrier::new(2));
        let first_thread = {
            let stream = first.clone();
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                save(&stream, Vector3i::new(1, 0, 0), 0, &sample_block(11)).unwrap();
            })
        };
        let second_thread = {
            let stream = second.clone();
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                save(&stream, Vector3i::new(2, 0, 0), 0, &sample_block(22)).unwrap();
            })
        };
        first_thread.join().unwrap();
        second_thread.join().unwrap();

        let first_region = first.get_cached_region(key).unwrap();
        let second_region = second.get_cached_region(key).unwrap();
        assert!(
            Arc::ptr_eq(&first_region, &second_region),
            "physical aliases opened distinct handles for one region file"
        );
        first.flush().unwrap();
        second.flush().unwrap();
        assert!(RegionFilesStream::convert_in_place(
            &physical_directory.join("voxel-data"),
            8,
            1024,
            4,
            false
        )
        .is_err());
        first.lock_regions().entries.clear();
        second.lock_regions().entries.clear();
        drop(first_region);
        drop(second_region);

        let reload_start = Arc::new(Barrier::new(2));
        let first_load = {
            let stream = first.clone();
            let start = reload_start.clone();
            std::thread::spawn(move || {
                start.wait();
                load(&stream, Vector3i::new(1, 0, 0), 0).unwrap()
            })
        };
        let second_load = {
            let stream = second.clone();
            let start = reload_start.clone();
            std::thread::spawn(move || {
                start.wait();
                load(&stream, Vector3i::new(2, 0, 0), 0).unwrap()
            })
        };
        let (first_result, first_block) = first_load.join().unwrap();
        let (second_result, second_block) = second_load.join().unwrap();
        assert_eq!(first_result, LoadResult::Found);
        assert_eq!(second_result, LoadResult::Found);
        assert_eq!(first_block.get_voxel(1, 2, 3, ChannelId::Type.index()), 11);
        assert_eq!(second_block.get_voxel(1, 2, 3, ChannelId::Type.index()), 22);
        let first_region = first.get_cached_region(key).unwrap();
        let second_region = second.get_cached_region(key).unwrap();
        assert!(
            Arc::ptr_eq(&first_region, &second_region),
            "existing physical aliases opened distinct handles for one region file"
        );
        drop(first_region);
        drop(second_region);
        drop(first);
        drop(second);

        let reopened = RegionFilesStream::new(physical_directory.join("voxel-data"));
        for (position, expected) in [(Vector3i::new(1, 0, 0), 11), (Vector3i::new(2, 0, 0), 22)] {
            let (result, block) = load(&reopened, position, 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), expected);
        }
    }

    #[test]
    fn current_lod0_region_is_authoritative_when_legacy_also_exists() {
        let dir = TestDir::new();
        let current_directory = dir.path().join("lod0");
        std::fs::create_dir_all(&current_directory).unwrap();
        let current_path = current_directory.join("r.0.0.0.vxr");
        let legacy_path = dir.path().join("r.0.0.0.vxr");
        let existing_position = Vector3i::new(3, 0, 0);
        let added_position = Vector3i::new(4, 0, 0);
        let format = format_for_block(&sample_block(1), REGION_SIZE, 512).unwrap();

        let mut legacy = RegionFile::open_with_format(&legacy_path, true, format.clone()).unwrap();
        legacy
            .save_block(existing_position, &sample_block(31), Compression::Lz4)
            .unwrap();
        legacy.flush().unwrap();
        drop(legacy);

        let mut current = RegionFile::open_with_format(&current_path, true, format).unwrap();
        current
            .save_block(existing_position, &sample_block(59), Compression::Lz4)
            .unwrap();
        current.flush().unwrap();
        drop(current);

        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let (result, loaded) = load(&stream, existing_position, 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 59);
        save(&stream, added_position, 0, &sample_block(67)).unwrap();
        stream.flush().unwrap();
        drop(stream);

        let mut legacy = RegionFile::open(&legacy_path, false).unwrap();
        let mut legacy_block = VoxelBuffer::new(Allocator::Default);
        assert!(matches!(
            legacy.load_block(added_position, &mut legacy_block),
            Err(crate::streams::region::RegionError::BlockNotFound)
        ));
    }

    #[test]
    fn legacy_lod0_region_remains_the_read_write_target() {
        let dir = TestDir::new();
        let legacy_path = dir.path().join("r.0.0.0.vxr");
        let original_position = Vector3i::new(3, 0, 0);
        let added_position = Vector3i::new(4, 0, 0);
        let original_block = sample_block(31);
        let mut legacy = RegionFile::open_with_format(
            &legacy_path,
            true,
            format_for_block(&original_block, REGION_SIZE, 512).unwrap(),
        )
        .unwrap();
        legacy
            .save_block(original_position, &original_block, Compression::Lz4)
            .unwrap();
        legacy.flush().unwrap();
        drop(legacy);

        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let (result, loaded) = load(&stream, original_position, 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 31);

        save(&stream, added_position, 0, &sample_block(47)).unwrap();
        stream.flush().unwrap();
        drop(stream);

        assert!(
            !dir.path().join("lod0/r.0.0.0.vxr").exists(),
            "writing a discovered legacy region must not create a second LOD0 file"
        );
        let reopened = RegionFilesStream::new(dir.path().to_path_buf());
        for (position, expected) in [(original_position, 31), (added_position, 47)] {
            let (result, block) = load(&reopened, position, 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), expected);
        }
    }

    #[test]
    fn locking_one_region_does_not_block_saving_another() {
        let dir = TestDir::new();
        std::fs::create_dir_all(dir.path().join("lod0")).unwrap();
        let stream = Arc::new(RegionFilesStream::new(dir.path().to_path_buf()));
        let first_key = RegionKey::from_block_position(Vector3i::zero(), 0, REGION_SIZE);
        let first_region = stream
            .get_or_open_region(
                first_key,
                true,
                format_for_block(&sample_block(1), REGION_SIZE, 512).unwrap(),
                None,
            )
            .unwrap()
            .unwrap();
        let first_guard = first_region.lock();
        let (sender, receiver) = mpsc::channel();
        let worker = {
            let stream = stream.clone();
            std::thread::spawn(move || {
                let result = save(&stream, Vector3i::new(32, 0, 0), 0, &sample_block(2));
                sender.send(result).unwrap();
            })
        };

        let result = receiver.recv_timeout(Duration::from_secs(2));
        drop(first_guard);
        worker.join().unwrap();

        assert!(
            matches!(result, Ok(Ok(()))),
            "a different region was blocked by an unrelated region lock: {result:?}"
        );
    }

    /// The child of the `lock_` tests of a second process, in a world its
    /// parent has for writing: it reads the world, for a reader is refused
    /// nothing, then is refused a save. Prints `LOCKED` and ends with 3;
    /// with another answer, prints it and ends with a code of its own.
    #[test]
    fn lock_child_cannot_save_into_a_world_another_process_writes() {
        let Some(directory) = std::env::var_os(CHILD_WORLD_HELD) else {
            return;
        };
        let stream = RegionFilesStream::new(PathBuf::from(directory));
        // A world the parent gave a block holds it; one it gave none has
        // no block to read.
        match load(&stream, Vector3i::zero(), 0) {
            Ok((LoadResult::NotFound, _)) => {}
            Ok((LoadResult::Found, block))
                if block.get_voxel(1, 2, 3, ChannelId::Type.index()) == 1 => {}
            read => {
                println!("UNREADABLE: {read:?}");
                std::process::exit(5);
            }
        }
        match save(&stream, Vector3i::new(1, 0, 0), 0, &sample_block(2)) {
            Err(VoxelStreamError::Io(message)) if message.starts_with("world locked:") => {
                println!("LOCKED");
                std::process::exit(3);
            }
            Err(error) => {
                println!("REFUSED OTHERWISE: {error}");
                std::process::exit(4);
            }
            Ok(()) => {
                println!("SAVED INTO A LOCKED WORLD");
                std::process::exit(6);
            }
        }
    }

    /// The child of the `lock_` tests of a second process, in a world its
    /// parent has closed: its save goes through. Prints `SAVED`.
    #[test]
    fn lock_child_saves_into_the_world_once_its_writer_closed() {
        let Some(directory) = std::env::var_os(CHILD_WORLD_RELEASED) else {
            return;
        };
        let stream = RegionFilesStream::new(PathBuf::from(directory));
        match save(&stream, Vector3i::new(1, 0, 0), 0, &sample_block(2)) {
            Ok(()) => {
                stream.flush().unwrap();
                println!("SAVED");
            }
            Err(error) => {
                println!("REFUSED: {error}");
                std::process::exit(7);
            }
        }
    }

    /// One writer per world, across processes. The first save makes the
    /// lock file beside the region files and holds it; the same test binary
    /// in a second process reads the world and is refused a save; and once
    /// the writer closed the world, that process saves into it, and the
    /// parent opens it for writing again.
    #[test]
    fn lock_keeps_a_second_process_out_of_the_world_until_its_writer_closes() {
        let dir = TestDir::new();
        let writer = RegionFilesStream::new(dir.path().to_path_buf());
        save(&writer, Vector3i::zero(), 0, &sample_block(1)).unwrap();
        writer.flush().unwrap();
        assert!(
            dir.path().join(LOCK_FILE_NAME).is_file(),
            "the first save makes the lock file beside the region files"
        );

        let (printed, code) = run_in_second_process(
            "lock_child_cannot_save_into_a_world_another_process_writes",
            CHILD_WORLD_HELD,
            dir.path(),
        );
        assert!(printed.contains("LOCKED"), "the child printed: {printed}");
        assert_eq!(code, Some(3), "the child printed: {printed}");
        assert_eq!(
            load(&writer, Vector3i::new(1, 0, 0), 0).unwrap().0,
            LoadResult::NotFound,
            "the refused save left a block in the world"
        );

        // The writer closes the world: the second process saves into it.
        drop(writer);
        let (printed, code) = run_in_second_process(
            "lock_child_saves_into_the_world_once_its_writer_closed",
            CHILD_WORLD_RELEASED,
            dir.path(),
        );
        assert!(printed.contains("SAVED"), "the child printed: {printed}");
        assert_eq!(code, Some(0), "the child printed: {printed}");

        let reopened = RegionFilesStream::new(dir.path().to_path_buf());
        let (result, block) = load(&reopened, Vector3i::new(1, 0, 0), 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 2);
        save(&reopened, Vector3i::new(2, 0, 0), 0, &sample_block(3)).unwrap();
    }

    /// The child of the `lock_` tests of a second process, in a world its
    /// parent has only read: the world is free, so it takes it and saves
    /// twenty blocks into the first region. Prints `SAVED`.
    #[test]
    fn lock_child_writes_blocks_into_the_world_the_parent_read() {
        let (Some(directory), Some(round)) = (
            std::env::var_os(CHILD_WORLD_WRITTEN),
            std::env::var_os(CHILD_WRITE_ROUND),
        ) else {
            return;
        };
        let round = round
            .to_str()
            .and_then(|round| round.parse::<u64>().ok())
            .unwrap_or_else(|| std::process::exit(8));
        let stream = RegionFilesStream::new(PathBuf::from(directory));
        if let Err(error) = stream.lock_for_writing() {
            refused_in_child(error);
        }
        for x in 1..=20 {
            let block = sample_block(100 * round + x as u64);
            if let Err(error) = save(&stream, Vector3i::new(x, 0, 0), 0, &block) {
                refused_in_child(error);
            }
        }
        stream.flush().unwrap();
        println!("SAVED");
    }

    /// A process that read the world holds its region files open as they
    /// were then. Another process takes the world, saves into those files
    /// and closes it, and the first saves a block of its own: taking the
    /// world closes the files the process had read, and they are read again
    /// on their next use, so the save lands after the other process's and
    /// the region keeps every block. Through the stream that read, and
    /// through another stream of the process, which shares its files.
    #[test]
    fn lock_reopens_the_region_files_the_process_read_before_another_process_wrote() {
        /// The blocks the child saves into the first region in a round.
        const CHILD_BLOCKS: i32 = 20;

        let dir = TestDir::new();
        let mut expected = std::collections::HashMap::from([(0, 7)]);
        {
            let first = RegionFilesStream::new(dir.path().to_path_buf());
            save(&first, Vector3i::zero(), 0, &sample_block(7)).unwrap();
            first.flush().unwrap();
        }

        for round in 1..=2u64 {
            let reader = RegionFilesStream::new(dir.path().to_path_buf());
            let (result, _) = load(&reader, Vector3i::zero(), 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            let (printed, code) = run_in_second_process_with(
                "lock_child_writes_blocks_into_the_world_the_parent_read",
                &[
                    (CHILD_WORLD_WRITTEN, dir.path().as_os_str()),
                    (CHILD_WRITE_ROUND, std::ffi::OsStr::new(&round.to_string())),
                ],
            );
            assert!(
                printed.contains("SAVED"),
                "round {round}, the child printed: {printed}"
            );
            assert_eq!(code, Some(0), "round {round}, the child printed: {printed}");
            for x in 1..=CHILD_BLOCKS {
                expected.insert(x, 100 * round + x as u64);
            }
            // The reading stream keeps the table it read when it opened the
            // file: in round 1, a block the child added since is in none of
            // its entries.
            if round == 1 {
                assert_eq!(
                    load(&reader, Vector3i::new(1, 0, 0), 0).unwrap().0,
                    LoadResult::NotFound,
                    "a block another process added, read by a stream that had the file open"
                );
            }
            // Its flush writes nothing, the world being none of its process's
            // to write: the child's block is in the file as it saved it.
            reader.flush().unwrap();
            let mut file = RegionFile::open(&dir.path().join("lod0/r.0.0.0.vxr"), false).unwrap();
            let mut saved_by_child = VoxelBuffer::new(Allocator::Default);
            file.load_block(Vector3i::new(1, 0, 0), &mut saved_by_child)
                .unwrap();
            assert_eq!(
                saved_by_child.get_voxel(1, 2, 3, ChannelId::Type.index()),
                100 * round + 1,
                "round {round}: after the flush of a stream that only read"
            );

            // Round 1 saves through the stream that read; round 2 through
            // another one, over the files the reading stream holds.
            let other = (round != 1).then(|| RegionFilesStream::new(dir.path().to_path_buf()));
            let own = 29 + round as i32;
            let saved = save(
                other.as_ref().unwrap_or(&reader),
                Vector3i::new(own, 0, 0),
                0,
                &sample_block(own as u64),
            );
            saved.unwrap_or_else(|error| {
                panic!("round {round}, the save after the child's: {error}")
            });
            expected.insert(own, own as u64);

            // Taking the world made the stream that read read its file
            // again: the child's blocks are in its table now.
            let through = other.as_ref().unwrap_or(&reader);
            let (result, block) = load(through, Vector3i::new(1, 0, 0), 0).unwrap();
            assert_eq!(result, LoadResult::Found, "round {round}");
            assert_eq!(
                block.get_voxel(1, 2, 3, ChannelId::Type.index()),
                100 * round + 1
            );
            drop((other, reader));

            // Every block of the region reads back as it was saved, through
            // files opened now.
            let reopened = RegionFilesStream::new(dir.path().to_path_buf());
            for (x, value) in &expected {
                let (result, block) = load(&reopened, Vector3i::new(*x, 0, 0), 0)
                    .unwrap_or_else(|error| panic!("round {round}, block {x}: {error}"));
                assert_eq!(result, LoadResult::Found, "round {round}, block {x}");
                assert_eq!(
                    block.get_voxel(1, 2, 3, ChannelId::Type.index()),
                    *value,
                    "round {round}, block {x}"
                );
            }
            drop(reopened);
        }
    }

    /// The lock is the stream's and that of each region file it opened for
    /// writing: a save still in flight keeps the world after its stream is
    /// gone, and the world is free once that file closed.
    #[test]
    fn lock_is_kept_by_an_open_region_file_and_goes_when_it_closes() {
        let dir = TestDir::new();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        save(&stream, Vector3i::zero(), 0, &sample_block(1)).unwrap();
        stream.flush().unwrap();
        let key = RegionKey::from_block_position(Vector3i::zero(), 0, REGION_SIZE);
        let writer = stream.world_writer().unwrap();
        let region = stream
            .get_or_open_region(
                key,
                true,
                format_for_block(&sample_block(1), REGION_SIZE, 512).unwrap(),
                Some(&writer),
            )
            .unwrap()
            .unwrap();
        drop(stream);

        let (printed, code) = run_in_second_process(
            "lock_child_cannot_save_into_a_world_another_process_writes",
            CHILD_WORLD_HELD,
            dir.path(),
        );
        assert_eq!(
            code,
            Some(3),
            "its stream closed, with a region file still open for writing: {printed}"
        );
        drop((region, writer));
        let (printed, code) = run_in_second_process(
            "lock_child_saves_into_the_world_once_its_writer_closed",
            CHILD_WORLD_RELEASED,
            dir.path(),
        );
        assert_eq!(code, Some(0), "the last open region file closed: {printed}");
    }

    #[test]
    fn lock_is_kept_when_a_writer_shares_a_handle_already_open_for_reading() {
        let dir = TestDir::new();
        let seeded = RegionFilesStream::new(dir.path().to_path_buf());
        save(&seeded, Vector3i::zero(), 0, &sample_block(1)).unwrap();
        drop(seeded);

        let writer = RegionFilesStream::new(dir.path().to_path_buf());
        writer.lock_for_writing().unwrap();
        let reader = RegionFilesStream::new(dir.path().to_path_buf());
        assert_eq!(
            load(&reader, Vector3i::zero(), 0).unwrap().0,
            LoadResult::Found
        );
        save(&writer, Vector3i::new(1, 0, 0), 0, &sample_block(3)).unwrap();
        drop(writer);

        let (printed, code) = run_in_second_process(
            "lock_child_cannot_save_into_a_world_another_process_writes",
            CHILD_WORLD_HELD,
            dir.path(),
        );
        assert_eq!(code, Some(3), "the shared handle is still open: {printed}");
        drop(reader);
        let (printed, code) = run_in_second_process(
            "lock_child_saves_into_the_world_once_its_writer_closed",
            CHILD_WORLD_RELEASED,
            dir.path(),
        );
        assert_eq!(code, Some(0), "the shared handle closed: {printed}");
    }

    /// The lock can be taken before the first save, as a server does at its
    /// start, and taking it again takes nothing more. It makes the directory
    /// and the lock file, and no world file: a second process is refused all
    /// the same, and saves once the lock is released.
    #[test]
    fn lock_can_be_taken_before_the_first_save() {
        let dir = TestDir::new();
        let world = dir.path().join("not-created-yet");
        let stream = RegionFilesStream::new(world.clone());
        stream.lock_for_writing().unwrap();
        stream.lock_for_writing().unwrap();
        assert!(world.join(LOCK_FILE_NAME).is_file());
        assert!(
            !world.join(META_FILE_NAME).is_file(),
            "taking the lock wrote a world file"
        );
        let (printed, code) = run_in_second_process(
            "lock_child_cannot_save_into_a_world_another_process_writes",
            CHILD_WORLD_HELD,
            &world,
        );
        assert_eq!(code, Some(3), "the child printed: {printed}");
        drop(stream);
        let (printed, code) = run_in_second_process(
            "lock_child_saves_into_the_world_once_its_writer_closed",
            CHILD_WORLD_RELEASED,
            &world,
        );
        assert_eq!(code, Some(0), "the child printed: {printed}");
        let reopened = RegionFilesStream::new(world);
        assert_eq!(
            load(&reopened, Vector3i::new(1, 0, 0), 0).unwrap().0,
            LoadResult::Found
        );
    }

    /// A world the C++ module laid out, its regions under `regions/`, and
    /// that directory opened as a world of its own are one lock file, so
    /// one writer: the streams of this process are not refused each other,
    /// and a second process is refused by either.
    #[test]
    fn lock_of_a_nested_world_is_the_lock_of_its_regions_directory() {
        let dir = TestDir::new();
        let regions = dir.path().join("regions");
        std::fs::create_dir_all(regions.join("lod0")).unwrap();
        let world = RegionFilesStream::new(dir.path().to_path_buf());
        assert_eq!(world.regions_directory, regions.canonicalize().unwrap());
        save(&world, Vector3i::zero(), 0, &sample_block(1)).unwrap();
        assert!(regions.join(LOCK_FILE_NAME).is_file());
        let own = RegionFilesStream::new(regions.clone());
        own.lock_for_writing().unwrap();
        save(&own, Vector3i::new(1, 0, 0), 0, &sample_block(2)).unwrap();

        let (_, code) = run_in_second_process(
            "lock_child_cannot_save_into_a_world_another_process_writes",
            CHILD_WORLD_HELD,
            &regions,
        );
        assert_eq!(code, Some(3));
        drop((world, own));
        let (printed, code) = run_in_second_process(
            "lock_child_saves_into_the_world_once_its_writer_closed",
            CHILD_WORLD_RELEASED,
            &regions,
        );
        assert_eq!(code, Some(0), "the child printed: {printed}");
    }

    /// One process is one writer: its streams over a directory, reached
    /// under either of two paths, and the threads of a first save take one
    /// lock and are not refused each other, and the lock is gone once the
    /// last of them closed.
    #[test]
    fn lock_is_one_for_the_streams_and_threads_of_a_process() {
        const THREADS: usize = 16;

        let dir = TestDir::new();
        let directory = dir.path().join("world");
        let alias = dir.path().join("elsewhere").join("..").join("world");
        let streams: Vec<Arc<RegionFilesStream>> = [directory.clone(), alias]
            .into_iter()
            .map(|path| Arc::new(RegionFilesStream::new(path)))
            .collect();
        let start = Arc::new(Barrier::new(THREADS));
        let threads: Vec<_> = (0..THREADS)
            .map(|index| {
                let stream = streams[index % 2].clone();
                let start = start.clone();
                std::thread::spawn(move || {
                    let block = sample_block(index as u64 + 1);
                    start.wait();
                    save(
                        &stream,
                        Vector3i::new(index as i32, index as i32, 0),
                        0,
                        &block,
                    )
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap().unwrap();
        }
        for stream in &streams {
            stream.flush().unwrap();
        }
        drop(streams);
        assert!(
            world_is_free(&std::fs::canonicalize(directory.join(LOCK_FILE_NAME)).unwrap()),
            "the lock outlived the streams that held it"
        );
        let reopened = RegionFilesStream::new(directory);
        for index in 0..THREADS {
            let (result, block) =
                load(&reopened, Vector3i::new(index as i32, index as i32, 0), 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            assert_eq!(
                block.get_voxel(1, 2, 3, ChannelId::Type.index()),
                index as u64 + 1
            );
        }
    }

    /// A thread of this process has the lock of a world and is put out by the
    /// scheduler before its entry is in the registry: the lock it holds is
    /// this process's own, and not another process's. A second thread saving
    /// into the world is answered nothing for longer than a lock is asked for
    /// again, and its save goes through once the first thread is done.
    #[test]
    fn lock_taken_by_a_thread_of_the_process_is_waited_for_and_not_refused() {
        let dir = TestDir::new();
        let first = RegionFilesStream::new(dir.path().to_path_buf());
        let hold = HeldTaking::new(&first.regions_directory);
        let taker = std::thread::spawn(move || first.lock_for_writing());
        hold.wait_until_held();

        let second = RegionFilesStream::new(dir.path().to_path_buf());
        let (receiver, answered) = answer_in_the_meantime(move || {
            save(&second, Vector3i::new(1, 0, 0), 0, &sample_block(2))
        });
        assert!(
            answered.is_none(),
            "the second thread was answered while the first held the lock and no entry: {answered:?}"
        );
        hold.release();
        receiver
            .recv_timeout(THREAD_LIMIT)
            .expect("the second thread was answered nothing once the taking ended")
            .unwrap_or_else(|error| panic!("the save after the taking: {error}"));
        taker.join().unwrap().unwrap();
        drop(hold);

        let reopened = RegionFilesStream::new(dir.path().to_path_buf());
        let (result, block) = load(&reopened, Vector3i::new(1, 0, 0), 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 2);
    }

    /// A world reached under two paths is one lock file, and one entry, while
    /// it is being taken too: the thread that comes by the other path finds
    /// the taking, is answered nothing for longer than a lock is asked for
    /// again, waits for the end of the taking, and is another holder of the
    /// one lock.
    #[cfg(unix)]
    #[test]
    fn lock_taken_under_one_path_is_waited_for_under_its_alias() {
        let dir = TestDir::new();
        let world = dir.path().join("world");
        std::fs::create_dir_all(&world).unwrap();
        let alias = dir.path().join("alias");
        std::os::unix::fs::symlink(&world, &alias).unwrap();
        let hold = HeldTaking::new(&alias);
        let taker = {
            let alias = alias.clone();
            std::thread::spawn(move || WorldWriter::acquire(&alias))
        };
        hold.wait_until_held();

        let key = world.canonicalize().unwrap().join(LOCK_FILE_NAME);
        let (receiver, answered) = answer_in_the_meantime(move || WorldWriter::acquire(&world));
        assert!(
            answered.is_none(),
            "the thread by the other path was answered while the first held the lock and no entry: {answered:?}"
        );
        hold.release();
        let taken = receiver
            .recv_timeout(THREAD_LIMIT)
            .expect("the thread by the other path was answered nothing once the taking ended")
            .expect("the world was refused to the thread that waited for the taking");
        let taken_first = taker.join().unwrap().unwrap();
        assert_eq!(
            taken.key, key,
            "the thread by the other path named another entry"
        );
        assert_eq!(taken_first.key, key, "the first thread named another entry");
        assert_eq!(writers_of(&key), Some(2), "two paths made two entries");
        drop((taken, taken_first, hold));
        assert!(
            world_is_free(&key),
            "the lock outlived the writers that held it"
        );
    }

    /// A thread that is gone while it takes a world, with the lock and
    /// without its entry in the registry, takes its intent with it: the
    /// thread waiting for the end of that taking is not left waiting, and
    /// takes the world itself.
    #[test]
    fn lock_taken_by_a_thread_that_is_gone_is_taken_by_the_one_waiting_for_it() {
        let dir = TestDir::new();
        let hold = HeldTaking::new(dir.path());
        let taker = {
            let world = dir.path().to_path_buf();
            std::thread::spawn(move || WorldWriter::acquire(&world))
        };
        hold.wait_until_held();

        let (sender, receiver) = mpsc::channel();
        let waiting = {
            let world = dir.path().to_path_buf();
            let sender = sender.clone();
            std::thread::spawn(move || {
                let _ = sender.send(WorldWriter::acquire(&world));
            })
        };
        // The thread is at its waiting.
        std::thread::sleep(10 * LOCK_RETRY_TIME);
        hold.abort();
        let gone = taker.join().unwrap_err();
        assert_eq!(
            gone.downcast_ref::<&str>(),
            Some(&"the test ends the taking here"),
            "the taker ended otherwise than the test ended it"
        );

        let taken = receiver
            .recv_timeout(THREAD_LIMIT)
            .expect("the thread waiting for a taking that is gone was answered nothing")
            .expect("the world was refused to the thread that waited for a taking that is gone");
        let key = dir.path().canonicalize().unwrap().join(LOCK_FILE_NAME);
        assert_eq!(writers_of(&key), Some(1));
        // The lock is the waiting thread's: a second process is refused, and
        // saves once the thread closed the world.
        let (printed, code) = run_in_second_process(
            "lock_child_cannot_save_into_a_world_another_process_writes",
            CHILD_WORLD_HELD,
            dir.path(),
        );
        assert_eq!(code, Some(3), "the child printed: {printed}");
        drop((taken, hold, waiting));
        let (printed, code) = run_in_second_process(
            "lock_child_saves_into_the_world_once_its_writer_closed",
            CHILD_WORLD_RELEASED,
            dir.path(),
        );
        assert_eq!(code, Some(0), "the child printed: {printed}");
    }

    /// A world another holder has is refused to the threads that wait for a
    /// taking of it too, each in the time of one asking: the taking they
    /// waited for ends without the lock, and they ask for it themselves.
    /// Nothing of the takings stays behind. The holder here is a lock this
    /// test took through a file of its own, which the registry does not
    /// know: to the taking it is what another process is.
    #[test]
    fn lock_held_by_another_is_refused_to_the_threads_waiting_for_a_taking_too() {
        const THREADS: usize = 4;

        let dir = TestDir::new();
        let streams: Vec<Arc<RegionFilesStream>> = (0..THREADS)
            .map(|_| Arc::new(RegionFilesStream::new(dir.path().to_path_buf())))
            .collect();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.path().join(LOCK_FILE_NAME))
            .unwrap();
        try_lock_exclusive(&held).unwrap();
        let key = dir.path().canonicalize().unwrap().join(LOCK_FILE_NAME);

        let (sender, receiver) = mpsc::channel();
        let start = Arc::new(Barrier::new(THREADS));
        let threads: Vec<_> = streams
            .iter()
            .map(|stream| {
                let stream = stream.clone();
                let start = start.clone();
                let sender = sender.clone();
                std::thread::spawn(move || {
                    start.wait();
                    let _ = sender.send(stream.lock_for_writing());
                })
            })
            .collect();
        let refused_at = Instant::now();
        for _ in 0..THREADS {
            let answer = receiver
                .recv_timeout(THREAD_LIMIT)
                .expect("a thread waiting for a taking of the world was answered nothing");
            assert!(
                matches!(answer, Err(RegionError::Locked(_))),
                "a thread was answered otherwise: {answer:?}"
            );
        }
        let refused_in = refused_at.elapsed();
        for thread in threads {
            thread.join().unwrap();
        }
        assert!(
            world_is_free(&key),
            "the intent of a taking that ended without the lock stayed in the registry"
        );

        // The holder lets the world: the threads take it, and are its writers together.
        drop(held);
        for stream in &streams {
            stream.lock_for_writing().unwrap();
        }
        assert_eq!(writers_of(&key), Some(THREADS));
        drop(streams);
        assert!(
            world_is_free(&key),
            "the lock outlived the streams that held it"
        );
        eprintln!("lock: {THREADS} threads waiting for a taking of a world another holder has were refused in {refused_in:?}");
    }

    #[test]
    fn loads_racing_the_first_save_into_a_missing_directory_all_finish() {
        // The directory does not exist: the first save makes it and holds the
        // forest lock until it has committed the meta, and a load that finds
        // the directory takes that lock too. Both take the forest before the
        // meta. A load that held the meta and then asked for the forest would
        // wait for the save, which waits for the meta: for ever.
        const LOADERS: usize = 7;
        const REPEATS: usize = 100;
        const LIMIT: Duration = Duration::from_secs(10);
        let dir = TestDir::new();
        for repeat in 0..REPEATS {
            let directory = dir.path().join(format!("world-{repeat}"));
            let stream = Arc::new(RegionFilesStream::new(directory));
            let start = Arc::new(Barrier::new(LOADERS + 1));
            let stop = Arc::new(AtomicBool::new(false));
            let (sender, receiver) = mpsc::channel();
            for _ in 0..LOADERS {
                let stream = stream.clone();
                let start = start.clone();
                let stop = stop.clone();
                let sender = sender.clone();
                std::thread::spawn(move || {
                    start.wait();
                    while !stop.load(Ordering::Relaxed) {
                        load(&stream, Vector3i::zero(), 0).unwrap();
                    }
                    sender.send(()).unwrap();
                });
            }
            let saver = {
                let stream = stream.clone();
                let start = start.clone();
                let sender = sender.clone();
                std::thread::spawn(move || {
                    start.wait();
                    let result = save(&stream, Vector3i::zero(), 0, &sample_block(5));
                    sender.send(()).unwrap();
                    result
                })
            };
            // One deadline for the save and for the loads, which stop once it
            // is done: a deadlocked thread answers nothing, however long it
            // is given.
            let deadline = Instant::now() + LIMIT;
            let answer = |what: &str| {
                receiver
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .unwrap_or_else(|_| {
                        stop.store(true, Ordering::Relaxed);
                        panic!("repeat {repeat}: {what} did not finish in {LIMIT:?}")
                    })
            };
            answer("the first save");
            stop.store(true, Ordering::Relaxed);
            for _ in 0..LOADERS {
                answer("a load");
            }
            assert_eq!(saver.join().unwrap(), Ok(()));
            let (result, block) = load(&stream, Vector3i::zero(), 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 5);
        }
    }

    #[test]
    fn corrupt_region_is_reported_not_missing() {
        let dir = TestDir::new();
        let lod_dir = dir.path().join("lod0");
        std::fs::create_dir_all(&lod_dir).unwrap();
        std::fs::write(lod_dir.join("r.0.0.0.vxr"), b"not a region").unwrap();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());

        let error = load(&stream, Vector3i::zero(), 0).unwrap_err();

        assert!(matches!(error, VoxelStreamError::CorruptData(_)));
    }

    #[test]
    fn conversion_refuses_a_lost_block_table_entry() {
        let source = TestDir::new();
        let destination = TestDir::new();
        let stream = RegionFilesStream::with_settings(source.path().to_path_buf(), 4, 512)
            .with_block_checksums(true);
        save(&stream, Vector3i::zero(), 0, &sample_block(77)).unwrap();
        stream.flush().unwrap();
        drop(stream);

        let path = source.path().join("lod0/r.0.0.0.vxr");
        let file = RegionFile::open(&path, false).unwrap();
        let header = file.format().header_size_of(4).unwrap();
        let slot_size = std::mem::size_of::<crate::streams::region::RegionBlockInfo>();
        let table = header - file.header_block_count() * slot_size;
        drop(file);
        let mut damaged = std::fs::read(&path).unwrap();
        assert_eq!(&damaged[table..table + slot_size], &[1, 0, 0, 0]);
        damaged[table] ^= 1;
        std::fs::write(&path, &damaged).unwrap();

        let lost = |error| {
            assert!(
                matches!(&error, VoxelStreamError::CorruptData(message) if message.contains("entry of (0, 0, 0) is lost")),
                "{error}"
            );
        };
        lost(
            RegionFilesStream::convert_directory(
                source.path().to_path_buf(),
                destination.path().to_path_buf(),
                8,
                512,
                false,
            )
            .unwrap_err(),
        );
        lost(RegionFilesStream::convert_in_place(source.path(), 8, 512, 4, false).unwrap_err());
        assert_eq!(std::fs::read(&path).unwrap(), damaged);
        assert!(!source.path().join(super::conversion::STAGING).exists());
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn conversion_refuses_a_source_locked_by_another_writer() {
        let source = TestDir::new();
        let destination = TestDir::new();
        let stream = RegionFilesStream::new(source.path().to_path_buf());
        save(&stream, Vector3i::zero(), 0, &sample_block(77)).unwrap();
        stream.flush().unwrap();
        drop(stream);
        let foreign = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(source.path().join(LOCK_FILE_NAME))
            .unwrap();
        try_lock_exclusive(&foreign).unwrap();

        let copy = || {
            RegionFilesStream::convert_directory(
                source.path().to_path_buf(),
                destination.path().to_path_buf(),
                8,
                512,
                false,
            )
        };
        let rewrite = || RegionFilesStream::convert_in_place(source.path(), 8, 512, 4, false);
        for error in [copy().unwrap_err(), rewrite().unwrap_err()] {
            assert!(
                matches!(&error, VoxelStreamError::Io(message) if message.starts_with("world locked:")),
                "{error}"
            );
        }
        assert!(!destination.path().join(META_FILE_NAME).exists());
        drop(foreign);
        assert_eq!(copy().unwrap(), 1);
        assert_eq!(rewrite().unwrap(), 1);
    }

    #[cfg(any(unix, windows))]
    #[test]
    fn empty_conversion_refuses_a_destination_locked_by_another_writer() {
        let source = TestDir::new();
        let destination = TestDir::new();
        let foreign = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(destination.path().join(LOCK_FILE_NAME))
            .unwrap();
        try_lock_exclusive(&foreign).unwrap();
        let copy = || {
            RegionFilesStream::convert_directory(
                source.path().to_path_buf(),
                destination.path().to_path_buf(),
                8,
                512,
                false,
            )
        };
        let error = copy().unwrap_err();
        assert!(
            matches!(&error, VoxelStreamError::Io(message) if message.starts_with("world locked:")),
            "{error}"
        );
        assert!(!destination.path().join(META_FILE_NAME).exists());
        drop(foreign);
        assert_eq!(copy().unwrap(), 0);
        assert!(destination.path().join(META_FILE_NAME).is_file());
    }

    #[test]
    fn a_region_file_of_version_4_is_read_and_its_damage_reported() {
        use crate::streams::region::{
            crc32c,
            format::{
                BLOCK_CHECKSUM_SIZE, FIXED_HEADER_DATA_SIZE, HEADER_CHECKSUM_SIZE,
                MAGIC_AND_VERSION_SIZE,
            },
            RegionBlockInfo, FORMAT_VERSION_CHECKSUMMED,
        };

        let dir = TestDir::new();
        let block = sample_block(77);
        let position = Vector3i::new(3, 0, 0);
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        save(&stream, position, 0, &block).unwrap();
        stream.flush().unwrap();
        drop(stream);

        // What the stream wrote, as version 4 keeps it: the same file with
        // the sum of its header after the header up to the palette, and a
        // sum per slot before the table.
        let path = dir.path().join("lod0").join("r.0.0.0.vxr");
        let v3 = std::fs::read(&path).unwrap();
        assert_eq!(&v3[..MAGIC_AND_VERSION_SIZE], b"VXR_\x03");
        assert_eq!(
            v3[MAGIC_AND_VERSION_SIZE + FIXED_HEADER_DATA_SIZE - 1],
            0x00
        );
        let mut region = RegionFile::open(&path, false).unwrap();
        let slots = region.header_block_count();
        let table =
            region.format().header_size_v3() - slots * std::mem::size_of::<RegionBlockInfo>();
        let mut sums = vec![0u32; slots];
        for (index, sum) in sums.iter_mut().enumerate() {
            let local = region.block_position_from_index(index as u32);
            if region.has_block(local) {
                let mut buffer = VoxelBuffer::with_size(Vector3i::splat(1));
                let (payload, _) = region
                    .load_block_payload(local, &mut buffer, crate::streams::DecodeLimits::default())
                    .unwrap();
                *sum = crc32c(&payload);
            }
        }
        region.close().unwrap();
        let mut proven = vec![FORMAT_VERSION_CHECKSUMMED];
        proven.extend_from_slice(&v3[MAGIC_AND_VERSION_SIZE..table]);
        let mut v4 = b"VXR_".to_vec();
        v4.extend_from_slice(&proven);
        v4.extend_from_slice(&crc32c(&proven).to_le_bytes());
        for sum in &sums {
            v4.extend_from_slice(&sum.to_le_bytes());
        }
        v4.extend_from_slice(&v3[table..]);
        std::fs::write(&path, &v4).unwrap();
        // Where the table of block sums begins, where the blocks begin after
        // the table, and where the block of `position` lies: the first
        // sector, after the length of its payload.
        let sums = MAGIC_AND_VERSION_SIZE + FIXED_HEADER_DATA_SIZE + HEADER_CHECKSUM_SIZE;
        let before_blocks =
            sums + slots * (BLOCK_CHECKSUM_SIZE + std::mem::size_of::<RegionBlockInfo>());
        let payload = before_blocks + 4;

        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let (result, loaded) = load(&stream, position, 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 77);
        // A block that was never saved is missing there as well.
        assert_eq!(
            load(&stream, Vector3i::new(5, 0, 0), 0).unwrap().0,
            LoadResult::NotFound
        );
        stream.flush().unwrap();
        drop(stream);
        assert_eq!(std::fs::read(&path).unwrap(), v4);

        // One flipped bit in the payload of the block. The decoder would
        // refuse it as a method of compression it cannot read; the sum
        // answers first, and names the block.
        let mut damaged = v4.clone();
        damaged[payload] ^= 0x80;
        std::fs::write(&path, &damaged).unwrap();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let error = load(&stream, position, 0).unwrap_err();
        assert!(
            matches!(&error, VoxelStreamError::CorruptData(message) if message.contains(
                "block (3, 0, 0) checksum mismatch"
            )),
            "{error}"
        );
        // A block saved over the damaged one is read again under its sum.
        save(&stream, position, 0, &sample_block(78)).unwrap();
        let (result, loaded) = load(&stream, position, 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 78);
        stream.flush().unwrap();
        drop(stream);
        let repaired = std::fs::read(&path).unwrap();
        // The format and the sum of the header are as they were.
        assert_eq!(
            repaired[..MAGIC_AND_VERSION_SIZE + proven.len()],
            v4[..MAGIC_AND_VERSION_SIZE + proven.len()]
        );
        let mut region = RegionFile::open(&path, false).unwrap();
        assert_eq!(region.format().header_size_of(4), Some(before_blocks));
        region.close().unwrap();

        // The table of block sums cut short: the file is not opened.
        let cut = sums + 1;
        std::fs::write(&path, &v4[..cut]).unwrap();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let error = load(&stream, position, 0).unwrap_err();
        assert!(
            matches!(&error, VoxelStreamError::CorruptData(message) if message.contains("truncated block checksum table")),
            "{error}"
        );

        // One flipped bit in the sector size of the format block, a value
        // that would be taken for one the sum did not refuse it.
        let mut damaged = v4.clone();
        damaged[MAGIC_AND_VERSION_SIZE + 12] ^= 0x01;
        std::fs::write(&path, &damaged).unwrap();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        let error = load(&stream, position, 0).unwrap_err();
        assert!(
            matches!(&error, VoxelStreamError::CorruptData(message) if message.contains("header checksum mismatch")),
            "{error}"
        );
        let error = save(&stream, position, 0, &block).unwrap_err();
        assert!(
            matches!(&error, VoxelStreamError::CorruptData(message) if message.contains("header checksum mismatch")),
            "{error}"
        );
    }

    #[test]
    fn directory_creation_failure_is_reported() {
        let dir = TestDir::new();
        let file_path = dir.path().join("not-a-directory");
        std::fs::write(&file_path, b"file").unwrap();
        let stream = RegionFilesStream::new(file_path);

        let error = save(&stream, Vector3i::zero(), 0, &sample_block(1)).unwrap_err();

        assert!(matches!(error, VoxelStreamError::Io(_)));
    }

    /// The version byte of the region file at `path`.
    fn file_version(path: &Path) -> u8 {
        use crate::streams::region::MAGIC;
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(&bytes[..MAGIC.len()], MAGIC);
        bytes[MAGIC.len()]
    }

    #[test]
    fn region_files_become_version_4_only_under_block_checksums() {
        use crate::streams::region::{FORMAT_VERSION, FORMAT_VERSION_CHECKSUMMED};

        let dir = TestDir::new();
        // A world of version 3, as a stream writes it without the switch:
        // two regions.
        let plain = RegionFilesStream::new(dir.path().to_path_buf());
        assert!(!plain.block_checksums());
        let near = Vector3i::zero();
        let far = Vector3i::new(40, 0, 0);
        save(&plain, near, 0, &sample_block(71)).unwrap();
        save(&plain, far, 0, &sample_block(72)).unwrap();
        plain.flush().unwrap();
        drop(plain);
        let lod0 = dir.path().join("lod0");
        let near_path = lod0.join("r.0.0.0.vxr");
        let far_path = lod0.join("r.1.0.0.vxr");
        assert_eq!(file_version(&near_path), FORMAT_VERSION);
        assert_eq!(file_version(&far_path), FORMAT_VERSION);
        let near_before = std::fs::read(&near_path).unwrap();
        let far_before = std::fs::read(&far_path).unwrap();

        // On. To read the world changes none of it.
        let stream = RegionFilesStream::new(dir.path().to_path_buf()).with_block_checksums(true);
        assert!(stream.block_checksums());
        let (result, block) = load(&stream, near, 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 71);
        assert_eq!(std::fs::read(&near_path).unwrap(), near_before);
        assert_eq!(std::fs::read(&far_path).unwrap(), far_before);
        // The first save into a region changes that region, and no other.
        save(&stream, near, 0, &sample_block(73)).unwrap();
        assert_eq!(file_version(&near_path), FORMAT_VERSION_CHECKSUMMED);
        assert_eq!(std::fs::read(&far_path).unwrap(), far_before);
        // A region the stream makes now is of version 4 from its start.
        let other = Vector3i::new(-40, 0, 0);
        save(&stream, other, 0, &sample_block(74)).unwrap();
        assert_eq!(
            file_version(&lod0.join("r.-2.0.0.vxr")),
            FORMAT_VERSION_CHECKSUMMED
        );
        // Off again: a file of version 4 stays one, and is written under its
        // sums.
        stream.set_block_checksums(false);
        save(&stream, near, 0, &sample_block(75)).unwrap();
        assert_eq!(file_version(&near_path), FORMAT_VERSION_CHECKSUMMED);
        stream.flush().unwrap();
        drop(stream);

        // A flipped bit in the payload of a block is refused by its sum, as
        // the stream without the switch reads the file.
        let mut region = RegionFile::open(&near_path, false).unwrap();
        let before_blocks = region.format().header_size_of(4).unwrap();
        region.close().unwrap();
        let mut damaged = std::fs::read(&near_path).unwrap();
        damaged[before_blocks + 4] ^= 0x80;
        std::fs::write(&near_path, &damaged).unwrap();
        let stream = RegionFilesStream::new(dir.path().to_path_buf());
        assert!(!stream.block_checksums());
        let error = load(&stream, near, 0).unwrap_err();
        assert!(
            matches!(&error, VoxelStreamError::CorruptData(message) if message.contains(
                "block (0, 0, 0) checksum mismatch"
            )),
            "{error}"
        );
        // The rest of the world is read.
        let (result, block) = load(&stream, far, 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 72);
        // A block saved over the damaged one is read again.
        save(&stream, near, 0, &sample_block(76)).unwrap();
        let (result, block) = load(&stream, near, 0).unwrap();
        assert_eq!(result, LoadResult::Found);
        assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), 76);
        assert_eq!(file_version(&near_path), FORMAT_VERSION_CHECKSUMMED);
    }

    #[test]
    fn conversion_keeps_version_4_and_writes_it_under_block_checksums() {
        use crate::streams::region::{FORMAT_VERSION, FORMAT_VERSION_CHECKSUMMED};

        // A world of two regions at an edge of 32 blocks: one of version 3,
        // and one of version 4.
        let source = TestDir::new();
        let plain = RegionFilesStream::new(source.path().to_path_buf());
        save(&plain, Vector3i::zero(), 0, &sample_block(81)).unwrap();
        plain.flush().unwrap();
        drop(plain);
        let summed = RegionFilesStream::new(source.path().to_path_buf()).with_block_checksums(true);
        save(&summed, Vector3i::new(40, 0, 0), 0, &sample_block(82)).unwrap();
        summed.flush().unwrap();
        drop(summed);

        // Copied into another directory, in regions of 4 blocks and sectors
        // of 1024 bytes. With the switch off, each file is of the version of
        // the file its block came from; with it on, both are of version 4.
        for (block_checksums, near, far) in [
            (false, FORMAT_VERSION, FORMAT_VERSION_CHECKSUMMED),
            (true, FORMAT_VERSION_CHECKSUMMED, FORMAT_VERSION_CHECKSUMMED),
        ] {
            let destination = TestDir::new();
            let copied = RegionFilesStream::convert_directory(
                source.path().to_path_buf(),
                destination.path().to_path_buf(),
                4,
                1024,
                block_checksums,
            )
            .unwrap();
            assert_eq!(copied, 2);
            let lod0 = destination.path().join("lod0");
            assert_eq!(
                file_version(&lod0.join("r.0.0.0.vxr")),
                near,
                "switch {block_checksums}"
            );
            assert_eq!(
                file_version(&lod0.join("r.10.0.0.vxr")),
                far,
                "switch {block_checksums}"
            );
            let reopened =
                RegionFilesStream::with_settings(destination.path().to_path_buf(), 4, 1024);
            for (position, v) in [(Vector3i::zero(), 81u64), (Vector3i::new(40, 0, 0), 82)] {
                let (result, block) = load(&reopened, position, 0).unwrap();
                assert_eq!(result, LoadResult::Found);
                assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), v);
            }
            // A file of version 4 refuses a damaged block after the copy.
            if far == FORMAT_VERSION_CHECKSUMMED {
                let path = lod0.join("r.10.0.0.vxr");
                let mut region = RegionFile::open(&path, false).unwrap();
                let before_blocks = region.format().header_size_of(4).unwrap();
                region.close().unwrap();
                let mut damaged = std::fs::read(&path).unwrap();
                damaged[before_blocks + 4] ^= 0x80;
                std::fs::write(&path, &damaged).unwrap();
                let error = load(&reopened, Vector3i::new(40, 0, 0), 0).unwrap_err();
                assert!(
                    matches!(&error, VoxelStreamError::CorruptData(message) if message.contains("checksum mismatch")),
                    "switch {block_checksums}: {error}"
                );
            }
        }

        // Two regions of 4 blocks, one of version 3 and one of version 4,
        // made into one region of 8 with the switch off. The one file is of
        // version 4, and the block that came from version 3 is under a sum.
        let source = TestDir::new();
        let plain = RegionFilesStream::with_settings(source.path().to_path_buf(), 4, 512);
        save(&plain, Vector3i::zero(), 0, &sample_block(83)).unwrap();
        plain.flush().unwrap();
        drop(plain);
        let summed = RegionFilesStream::with_settings(source.path().to_path_buf(), 4, 512)
            .with_block_checksums(true);
        save(&summed, Vector3i::new(4, 0, 0), 0, &sample_block(84)).unwrap();
        summed.flush().unwrap();
        drop(summed);
        let lod0 = source.path().join("lod0");
        assert_eq!(file_version(&lod0.join("r.0.0.0.vxr")), FORMAT_VERSION);
        assert_eq!(
            file_version(&lod0.join("r.1.0.0.vxr")),
            FORMAT_VERSION_CHECKSUMMED
        );
        assert_eq!(
            RegionFilesStream::convert_in_place(source.path(), 8, 512, 4, false).unwrap(),
            2
        );
        let path = lod0.join("r.0.0.0.vxr");
        assert_eq!(file_version(&path), FORMAT_VERSION_CHECKSUMMED);
        assert!(!lod0.join("r.1.0.0.vxr").exists());
        let reopened = RegionFilesStream::with_settings(source.path().to_path_buf(), 8, 512);
        for (position, v) in [(Vector3i::zero(), 83u64), (Vector3i::new(4, 0, 0), 84)] {
            let (result, block) = load(&reopened, position, 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            assert_eq!(block.get_voxel(1, 2, 3, ChannelId::Type.index()), v);
        }
        // A flipped bit in the first block of the file, whichever of the two
        // it is: that block is refused, and the other is read.
        let mut region = RegionFile::open(&path, false).unwrap();
        let before_blocks = region.format().header_size_of(4).unwrap();
        region.close().unwrap();
        let mut damaged = std::fs::read(&path).unwrap();
        damaged[before_blocks + 4] ^= 0x80;
        std::fs::write(&path, &damaged).unwrap();
        let one = load(&reopened, Vector3i::zero(), 0);
        let other = load(&reopened, Vector3i::new(4, 0, 0), 0);
        assert_ne!(one.is_ok(), other.is_ok(), "exactly one is refused");
        for error in [one.err(), other.err()].into_iter().flatten() {
            assert!(
                matches!(&error, VoxelStreamError::CorruptData(message) if message.contains("checksum mismatch")),
                "{error}"
            );
        }

        // With the switch on, a world of version 3 becomes one of version 4
        // in the same step.
        let world = TestDir::new();
        let plain = RegionFilesStream::new(world.path().to_path_buf());
        save(&plain, Vector3i::zero(), 0, &sample_block(85)).unwrap();
        plain.flush().unwrap();
        drop(plain);
        let path = world.path().join("lod0").join("r.0.0.0.vxr");
        assert_eq!(file_version(&path), FORMAT_VERSION);
        assert_eq!(
            RegionFilesStream::convert_in_place(world.path(), 8, 512, 4, true).unwrap(),
            1
        );
        assert_eq!(file_version(&path), FORMAT_VERSION_CHECKSUMMED);
    }

    /// What the first save under block checksums costs into a region of 4³
    /// blocks of 16³ voxels the fjord fills, which changes the file from
    /// version 3 to version 4, and what a save into it costs after. A build
    /// under `--release` prints the least of its rounds; a debug build
    /// checks only that the region keeps its blocks.
    ///
    /// Run: `cargo test --release -p voxel-core --lib change_of_a_region -- --nocapture`
    #[test]
    fn time_of_the_change_of_a_region_of_4_to_version_4() {
        use crate::generators::base::{VoxelGenerator, VoxelQueryData};
        use crate::generators::fjord::Fjord;
        use crate::streams::region::FORMAT_VERSION_CHECKSUMMED;
        use std::time::{Duration, Instant};

        const REGION: i32 = 4;
        /// The rounds the region is written and changed again, in a release
        /// build. The least of them is the time of the change.
        const ROUNDS: u32 = 9;

        let fjord = Fjord::new(731);
        // The 64 blocks start at the origin, where they all lie in the one
        // region file r.0.0.0.vxr.
        let first = Vector3i::zero();
        let positions: Vec<Vector3i> = (0..64)
            .map(|i| {
                first + Vector3i::new(i % REGION, (i / REGION) % REGION, i / (REGION * REGION))
            })
            .collect();
        let blocks: Vec<VoxelBuffer> = positions
            .iter()
            .map(|&position| {
                let mut block = VoxelBuffer::with_size(Vector3i::splat(16));
                fjord.generate_block(VoxelQueryData {
                    buffer: &mut block,
                    origin_in_voxels: position * 16,
                    lod: 0,
                });
                block
            })
            .collect();
        let rounds = if cfg!(debug_assertions) { 1 } else { ROUNDS };
        let mut change = Duration::MAX;
        let mut after = Duration::MAX;
        let mut size = 0;
        for _ in 0..rounds {
            let dir = TestDir::new();
            let plain = RegionFilesStream::with_settings(dir.path().to_path_buf(), REGION, 512);
            for (position, block) in positions.iter().zip(&blocks) {
                save(&plain, *position, 0, block).unwrap();
            }
            plain.flush().unwrap();
            drop(plain);
            let path = dir.path().join("lod0").join("r.0.0.0.vxr");
            assert_eq!(file_version(&path), crate::streams::region::FORMAT_VERSION);
            size = std::fs::metadata(&path).unwrap().len();

            let stream = RegionFilesStream::with_settings(dir.path().to_path_buf(), REGION, 512)
                .with_block_checksums(true);
            let start = Instant::now();
            save(&stream, positions[0], 0, &blocks[0]).unwrap();
            change = change.min(start.elapsed());
            let start = Instant::now();
            save(&stream, positions[1], 0, &blocks[1]).unwrap();
            after = after.min(start.elapsed());
            stream.flush().unwrap();

            // The file is of version 4, and each of its 64 blocks reads back
            // as it was generated.
            assert_eq!(file_version(&path), FORMAT_VERSION_CHECKSUMMED);
            for (position, block) in positions.iter().zip(&blocks) {
                let (result, loaded) = load(&stream, *position, 0).unwrap();
                assert_eq!(result, LoadResult::Found);
                assert_eq!(
                    loaded.channel_bytes_in_full(ChannelId::Sdf.index()),
                    block.channel_bytes_in_full(ChannelId::Sdf.index())
                );
            }
            drop(stream);
        }
        if cfg!(debug_assertions) {
            return;
        }
        let micros = |time: Duration| time.as_secs_f64() * 1e6;
        eprintln!(
            "region change: a region of 4³ blocks of 16³ voxels of the fjord in LZ4, {size} bytes, becomes version 4 at its first save under block checksums"
        );
        eprintln!(
            "  that save takes {:.2} ms; the save after it, into the file of version 4, {:.2} µs",
            micros(change) / 1e3,
            micros(after)
        );
    }

    /// What opening a world for writing costs, in a directory of the
    /// system's temporary ones: the lock of the world taken on a world that
    /// has it, which opens `world.lock` and locks it, and released again,
    /// which closes it; the same lock taken with the 64 region files of the
    /// world open, as a process that read it has them, which adds the pass
    /// over them; the first save into a world that has none, which makes
    /// its meta and its first region file; the first save into each of 63
    /// other regions, which opens a file; and a save into a region that is
    /// open already. A build under `--release` prints the least of its
    /// rounds; a debug build checks only that the blocks come back.
    ///
    /// Run: `cargo test --release -p voxel-core --lib time_of_locking -- --nocapture`
    #[test]
    fn time_of_locking_a_world_and_opening_its_regions() {
        /// The regions a round saves into: as many as the stream keeps open.
        const REGIONS: i32 = 64;
        /// The rounds in a release build. The least of them is the time.
        const ROUNDS: u32 = 200;
        let others = u32::try_from(REGIONS - 1).unwrap();

        let rounds = if cfg!(debug_assertions) { 1 } else { ROUNDS };
        let mut taken = Duration::MAX;
        let mut taken_open = Duration::MAX;
        let mut released = Duration::MAX;
        let mut world = Duration::MAX;
        let mut opened = Duration::MAX;
        let mut again = Duration::MAX;
        for _ in 0..rounds {
            // The lock of the world, taken and released by a stream that
            // saves nothing.
            let dir = TestDir::new();
            let stream = RegionFilesStream::new(dir.path().to_path_buf());
            let start = Instant::now();
            stream.lock_for_writing().unwrap();
            taken = taken.min(start.elapsed());
            let start = Instant::now();
            drop(stream);
            released = released.min(start.elapsed());

            // A world that has none yet: the directory, the meta and the
            // first region file are made in the first save.
            let dir = TestDir::new();
            let start = Instant::now();
            let stream = RegionFilesStream::new(dir.path().to_path_buf());
            save(&stream, Vector3i::zero(), 0, &sample_block(1)).unwrap();
            stream.flush().unwrap();
            drop(stream);
            world = world.min(start.elapsed());

            // The other regions, one save into each: its file is opened.
            let stream = RegionFilesStream::new(dir.path().to_path_buf());
            let start = Instant::now();
            for index in 1..REGIONS {
                let position = Vector3i::new(REGION_SIZE * index, 0, 0);
                save(&stream, position, 0, &sample_block(index as u64 + 1)).unwrap();
            }
            opened = opened.min(start.elapsed() / others);

            // The first region again, into a file that is open already.
            let start = Instant::now();
            for index in 1..REGIONS {
                save(
                    &stream,
                    Vector3i::new(index, 1, 0),
                    0,
                    &sample_block(index as u64 + 1),
                )
                .unwrap();
            }
            again = again.min(start.elapsed() / others);
            stream.flush().unwrap();
            drop(stream);

            let reopened = RegionFilesStream::new(dir.path().to_path_buf());
            for index in 0..REGIONS {
                let (result, block) =
                    load(&reopened, Vector3i::new(REGION_SIZE * index, 0, 0), 0).unwrap();
                assert_eq!(result, LoadResult::Found);
                assert_eq!(
                    block.get_voxel(1, 2, 3, ChannelId::Type.index()),
                    index as u64 + 1
                );
            }
            for index in 1..REGIONS {
                let (result, block) = load(&reopened, Vector3i::new(index, 1, 0), 0).unwrap();
                assert_eq!(result, LoadResult::Found);
                assert_eq!(
                    block.get_voxel(1, 2, 3, ChannelId::Type.index()),
                    index as u64 + 1
                );
            }
            // The lock taken with the 64 region files of the world open, as
            // a process that read it has them: the pass over them is in it.
            let start = Instant::now();
            reopened.lock_for_writing().unwrap();
            taken_open = taken_open.min(start.elapsed());
            drop(reopened);
        }
        if cfg!(debug_assertions) {
            return;
        }
        let micros = |time: Duration| time.as_secs_f64() * 1e6;
        eprintln!(
            "lock: taken on a world that has it, an open of world.lock and a lock: {:.2} µs; with its 64 region files open: {:.2} µs; released, a close: {:.2} µs",
            micros(taken),
            micros(taken_open),
            micros(released)
        );
        eprintln!(
            "world: the first save into a world that has none, which makes its meta and its first region file: {:.2} µs",
            micros(world)
        );
        eprintln!(
            "region: the first save into each of 63 regions, which opens its file: {:.2} µs; a save into a region that is open already: {:.2} µs",
            micros(opened),
            micros(again)
        );
    }

    #[test]
    fn saved_blocks_use_the_stream_compression() {
        let dir = TestDir::new();
        for compression in [Compression::None, Compression::Lz4Be, Compression::Lz4] {
            let stream =
                RegionFilesStream::new(dir.path().to_path_buf()).with_compression(compression);
            assert_eq!(stream.compression(), compression);
            // One block per compression, in its own region file.
            let position = Vector3i::splat(i32::from(compression as u8) * 32);
            save(&stream, position, 0, &sample_block(17)).unwrap();
            stream.flush().unwrap();
            drop(stream);
            // A stream of another settings reads them all back.
            let reopened = RegionFilesStream::with_settings(dir.path().to_path_buf(), 32, 4096);
            let (result, loaded) = load(&reopened, position, 0).unwrap();
            assert_eq!(result, LoadResult::Found);
            assert_eq!(loaded.get_voxel(1, 2, 3, ChannelId::Type.index()), 17);
        }
    }

    #[test]
    fn flush_flushes_all_cached_regions() {
        let mut attempted = Vec::new();

        let result = flush_all([0, 1, 2], |region| {
            attempted.push(region);
            if region == 1 {
                Err("middle region failed")
            } else {
                Ok(())
            }
        });

        assert_eq!(attempted, [0, 1, 2]);
        assert_eq!(result, Err("middle region failed"));
    }
}
