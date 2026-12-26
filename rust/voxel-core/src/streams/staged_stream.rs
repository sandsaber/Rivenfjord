//! One commit for the blocks of a world and a file of the game beside them.
//!
//! A terrain saves blocks at any time: at a save of the world, and when a
//! block unloads. The game keeps more, as the player and the objects, in a
//! file of its own. Killed between the two, it opened objects of one moment
//! over the ground of another.
//!
//! A [`StagedStream`] holds saved blocks back in a log until the game has
//! written its file. The commit is the rename of that file, which has the
//! number of the save and the count of blocks [`StagedStream::prepare`] gave:
//!
//! 1. Blocks go to `save-<n>.log`, and loads read them from there.
//! 2. `prepare` closes the log. Later blocks go to the log after it.
//! 3. The game renames its file, number `n`, into place.
//! 4. `commit(n)` tells the stream, and `apply_committed` moves the blocks
//!    into the stream below and removes the log.
//!
//! [`StagedStream::open`] takes the number and the count of the file the game
//! found. It applies the logs up to that save again, which is harmless where
//! they were applied before, and drops the later ones.
//!
//! The stream below keeps its format. Closed after an `apply_committed`, the
//! world has no log, and a reader without this module misses nothing.

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::block_serializer::{self, DeserializeStatus};
use super::compressed_data::Compression;
use super::region::checksum::crc32c;
use super::{
    DecodeLimits, LoadResult, SaveMode, StoredFormat, StreamResult, VoxelLoadQuery, VoxelSaveQuery,
    VoxelStream, VoxelStreamError,
};
use crate::io::voxel_file::{StdVoxelFile, VoxelFile};
use crate::math::{Box3i, Vector3i};
use crate::storage::VoxelBuffer;

const MAGIC: [u8; 8] = *b"RVSAVES1";
/// The magic and the number of the save.
const HEADER_BYTES: u64 = 16;
/// The level, the position and the length of the block after them.
const HEAD_BYTES: usize = 17;
const SUM_BYTES: usize = 4;
/// Names the newest save whose blocks the stream below may have.
const APPLIED_FILE: &str = "save-applied";

type BlockKey = (u8, Vector3i);

/// Where the bytes of a block are in a log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockPlace {
    pub offset: u64,
    pub bytes: u32,
}

/// What [`StagedStream::open`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenedSaves {
    /// The blocks are those of the save asked for.
    Exact,
    /// The blocks are of the later save named here: the file of the game is
    /// an older one than the last.
    BlocksNewer(u64),
    /// Blocks of the save asked for are missing.
    Damaged(String),
}

/// The blocks of a log, read from its start to `limit` records or to the
/// first one that is cut off or damaged.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SaveLogIndex {
    pub number: u64,
    pub records: u64,
    /// The last record of each block.
    pub blocks: HashMap<(u8, Vector3i), BlockPlace>,
    /// Where the next record goes.
    pub end: u64,
}

impl SaveLogIndex {
    /// Read the log of `length` bytes behind `source`. `None` when it does not
    /// start as a log does.
    pub fn read(mut source: impl Read, length: u64, limit: u64) -> io::Result<Option<Self>> {
        let mut header = [0; HEADER_BYTES as usize];
        if length < HEADER_BYTES {
            return Ok(None);
        }
        source.read_exact(&mut header)?;
        let (magic, number) = header.split_at(MAGIC.len());
        if magic != MAGIC {
            return Ok(None);
        }
        let mut index = Self {
            number: u64::from_le_bytes(number.try_into().unwrap_or_default()),
            end: HEADER_BYTES,
            ..Self::default()
        };
        let mut record = Vec::new();
        while index.records < limit {
            let left = length - index.end;
            if left < (HEAD_BYTES + SUM_BYTES) as u64 {
                break;
            }
            record.resize(HEAD_BYTES, 0);
            source.read_exact(&mut record)?;
            let Some((key, bytes)) = read_head(&record) else {
                break;
            };
            if u64::from(bytes) > left - (HEAD_BYTES + SUM_BYTES) as u64
                || bytes as usize > DecodeLimits::default().max_bytes
            {
                break;
            }
            record.resize(HEAD_BYTES + bytes as usize + SUM_BYTES, 0);
            source.read_exact(&mut record[HEAD_BYTES..])?;
            if checked_block(&record).is_none() {
                break;
            }
            let offset = index.end + HEAD_BYTES as u64;
            index.blocks.insert(key, BlockPlace { offset, bytes });
            index.end += record.len() as u64;
            index.records += 1;
        }
        Ok(Some(index))
    }
}

fn read_head(record: &[u8]) -> Option<(BlockKey, u32)> {
    let word = |at: usize| <[u8; 4]>::try_from(record.get(at..at + 4)?).ok();
    let axis = |at: usize| word(at).map(i32::from_le_bytes);
    let position = Vector3i::new(axis(1)?, axis(5)?, axis(9)?);
    Some((
        (*record.first()?, position),
        word(13).map(u32::from_le_bytes)?,
    ))
}

/// The block in a whole record whose sum is right.
fn checked_block(record: &[u8]) -> Option<&[u8]> {
    let (content, sum) = record.split_at_checked(record.len().checked_sub(SUM_BYTES)?)?;
    (crc32c(content).to_le_bytes() == sum).then(|| content.get(HEAD_BYTES..))?
}

struct SaveLog {
    path: PathBuf,
    file: File,
    index: SaveLogIndex,
    /// Cut off or damaged: kept beside the world once it is applied.
    damaged: bool,
}

impl SaveLog {
    fn create(directory: &Path, number: u64) -> io::Result<Self> {
        let path = log_path(directory, number);
        let mut file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)?;
        file.write_all(&MAGIC)?;
        file.write_all(&number.to_le_bytes())?;
        Ok(Self {
            path,
            file,
            index: SaveLogIndex {
                number,
                end: HEADER_BYTES,
                ..SaveLogIndex::default()
            },
            damaged: false,
        })
    }

    fn append(&mut self, (lod, position): BlockKey, block: &[u8]) -> io::Result<()> {
        let bytes = u32::try_from(block.len()).map_err(io::Error::other)?;
        let mut record = Vec::with_capacity(HEAD_BYTES + block.len() + SUM_BYTES);
        record.push(lod);
        for axis in [position.x, position.y, position.z] {
            record.extend(axis.to_le_bytes());
        }
        record.extend(bytes.to_le_bytes());
        record.extend(block);
        record.extend(crc32c(&record).to_le_bytes());
        let end = self.index.end;
        let written = self
            .file
            .seek(SeekFrom::Start(end))
            .and_then(|_| self.file.write_all(&record));
        if let Err(error) = written {
            // The next record starts here again, over what was written.
            let _ = self.file.set_len(end);
            return Err(error);
        }
        let offset = end + HEAD_BYTES as u64;
        let place = BlockPlace { offset, bytes };
        self.index.blocks.insert((lod, position), place);
        self.index.records += 1;
        self.index.end += record.len() as u64;
        Ok(())
    }

    fn block(&self, place: BlockPlace) -> io::Result<Vec<u8>> {
        let mut record = vec![0; HEAD_BYTES + place.bytes as usize + SUM_BYTES];
        let mut file = &self.file;
        file.seek(SeekFrom::Start(place.offset - HEAD_BYTES as u64))?;
        file.read_exact(&mut record)?;
        checked_block(&record)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "a block has another sum"))
    }
}

#[derive(Default)]
struct Saves {
    /// The number of the last save the game has a file of.
    committed: u64,
    current: Option<Arc<Mutex<SaveLog>>>,
    prepared: Option<Option<Arc<Mutex<SaveLog>>>>,
    /// Committed and not yet in the stream below, the oldest first.
    pending: VecDeque<Arc<Mutex<SaveLog>>>,
    format: Option<StoredFormat>,
}

/// Holds the blocks saved into a stream back until the game commits them. See
/// the [module](self).
///
/// Instances are not held back, so this stream takes none, and it does not
/// list all its blocks.
pub struct StagedStream {
    inner: Arc<dyn VoxelStream>,
    directory: PathBuf,
    saves: Mutex<Saves>,
    applying: Mutex<()>,
    _open: OpenWorld,
}

impl StagedStream {
    /// Hold back what is saved into `inner`, with the logs in `directory`.
    ///
    /// `number` and `blocks` are those of the file the game found. Without a
    /// file, and with one of a game that does not stage its saves, `blocks` is
    /// `None`: no log is of that save. Later logs are of no commit and are removed. When the game
    /// has a newer file it cannot read, one of them may belong to it: pass
    /// `keep`, and they are renamed to `.kept`.
    ///
    /// A directory is open once at a time in a process. Nothing here locks it
    /// against another process.
    pub fn open(
        inner: Arc<dyn VoxelStream>,
        directory: &Path,
        number: u64,
        blocks: Option<u64>,
        keep: bool,
    ) -> StreamResult<(Self, OpenedSaves)> {
        std::fs::create_dir_all(directory).map_err(|error| failed("create", directory, &error))?;
        let directory = directory
            .canonicalize()
            .map_err(|error| failed("resolve", directory, &error))?;
        let open = OpenWorld::take(&directory)?;
        let applied = read_applied(&directory);
        let mut damage = None;
        let mut pending = VecDeque::new();
        let mut found = applied >= number || blocks.is_none_or(|blocks| blocks == 0);
        for (log_number, path) in list_logs(&directory)? {
            let limit = match blocks {
                Some(blocks) if log_number == number => blocks,
                Some(_) if log_number < number => u64::MAX,
                _ if keep => {
                    set_aside(&path, "kept")?;
                    continue;
                }
                _ => {
                    std::fs::remove_file(&path).map_err(|error| failed("remove", &path, &error))?;
                    continue;
                }
            };
            found |= log_number == number;
            let log = open_log(&path, log_number, limit)?;
            if log.as_ref().is_none_or(|log| log.damaged) {
                damage = Some(format!("{} is cut off or damaged", path.display()));
            }
            pending.extend(log.map(|log| Arc::new(Mutex::new(log))));
        }
        if !found {
            damage = Some(format!(
                "{} is missing",
                log_path(&directory, number).display()
            ));
        }
        let stream = Self {
            inner,
            directory,
            saves: Mutex::new(Saves {
                committed: number,
                pending,
                ..Saves::default()
            }),
            applying: Mutex::new(()),
            _open: open,
        };
        // Blocks that cannot be moved now are read from their log, and the
        // next `apply_committed` tells why.
        let _ = stream.apply_committed();
        let state = match damage {
            Some(damage) => OpenedSaves::Damaged(damage),
            None if applied > number => OpenedSaves::BlocksNewer(applied),
            None => OpenedSaves::Exact,
        };
        Ok((stream, state))
    }

    /// Close the log of the next save and give the count of its blocks, for
    /// the file of the game. Blocks saved from here on are of the save after.
    /// Called again before a commit, because the game could not write its
    /// file, it adds the blocks saved since.
    pub fn prepare(&self) -> StreamResult<u64> {
        let mut saves = self.lock();
        let number = saves.committed + 1;
        let prepared = saves.prepared.clone().flatten();
        let log = match (prepared, &saves.current) {
            (prepared, None) => prepared,
            (None, Some(current)) if lock(current).index.number == number => Some(current.clone()),
            (prepared, Some(current)) => {
                let log = match prepared {
                    Some(log) => log,
                    None => SaveLog::create(&self.directory, number)
                        .map(|log| Arc::new(Mutex::new(log)))
                        .map_err(|error| failed("create a log in", &self.directory, &error))?,
                };
                // After a failure the current log still has every block, and
                // the next call adds them again.
                let current = lock(current);
                let mut joined = lock(&log);
                join(&mut joined, &current)
                    .map_err(|error| failed("extend", &joined.path, &error))?;
                drop(joined);
                let _ = std::fs::remove_file(&current.path);
                Some(log)
            }
        };
        let blocks = log.as_ref().map_or(0, |log| lock(log).index.records);
        saves.current = None;
        saves.prepared = Some(log);
        Ok(blocks)
    }

    /// The file of the game with the save `number` is in place.
    pub fn commit(&self, number: u64) -> StreamResult<()> {
        let mut saves = self.lock();
        let next = saves.committed + 1;
        if number != next {
            return Err(VoxelStreamError::Io(format!(
                "save {number} is committed, but {next} is the next one"
            )));
        }
        let Some(prepared) = saves.prepared.take() else {
            return Err(VoxelStreamError::Io(format!(
                "save {number} was not prepared"
            )));
        };
        saves.committed = number;
        saves.pending.extend(prepared);
        Ok(())
    }

    /// Move the blocks of the committed saves into the stream below. A save
    /// that fails stays readable here, and the next call tries it again.
    /// It writes files: call it from a thread that may wait.
    pub fn apply_committed(&self) -> StreamResult<()> {
        let _applying = lock(&self.applying);
        loop {
            let Some(log) = self.lock().pending.front().cloned() else {
                return Ok(());
            };
            // No one writes to a committed log. The lock is held for a block
            // at a time, so a load does not wait for the whole save.
            let (number, path, damaged, blocks) = {
                let log = lock(&log);
                let blocks: Vec<_> = log.index.blocks.iter().map(|(k, p)| (*k, *p)).collect();
                (log.index.number, log.path.clone(), log.damaged, blocks)
            };
            write_applied(&self.directory, number.max(read_applied(&self.directory)))?;
            for ((lod, position), place) in blocks {
                let bytes = lock(&log)
                    .block(place)
                    .map_err(|error| failed("read", &path, &error))?;
                let mut buffer = VoxelBuffer::with_size(Vector3i::splat(1));
                decode(&bytes, &mut buffer)?;
                self.inner
                    .save_voxel_block(VoxelSaveQuery::new(&buffer, position, lod))?;
            }
            self.inner.flush()?;
            self.lock().pending.pop_front();
            if damaged {
                set_aside(&path, "damaged")?;
            } else {
                std::fs::remove_file(&path).map_err(|error| failed("remove", &path, &error))?;
            }
        }
    }

    /// Whether blocks wait for a commit or for `apply_committed`.
    pub fn holds_blocks(&self) -> bool {
        let saves = self.lock();
        saves.current.is_some()
            || saves.prepared.iter().any(Option::is_some)
            || !saves.pending.is_empty()
    }

    fn lock(&self) -> MutexGuard<'_, Saves> {
        lock(&self.saves)
    }
}

impl VoxelStream for StagedStream {
    fn load_voxel_block(&self, query: VoxelLoadQuery<'_>) -> StreamResult<LoadResult> {
        let key = (query.lod_index, query.position_in_blocks);
        let held = {
            let saves = self.lock();
            let newest_first = saves
                .current
                .iter()
                .chain(saves.prepared.iter().flatten())
                .chain(saves.pending.iter().rev());
            newest_first
                .filter_map(|log| Some((log.clone(), *lock(log).index.blocks.get(&key)?)))
                .next()
        };
        let Some((log, place)) = held else {
            return self.inner.load_voxel_block(query);
        };
        let log = lock(&log);
        let bytes = log
            .block(place)
            .map_err(|error| failed("read", &log.path, &error))?;
        drop(log);
        decode(&bytes, query.voxel_buffer)
    }

    fn save_voxel_block(&self, query: VoxelSaveQuery<'_>) -> StreamResult<()> {
        let buffer = query.voxel_buffer;
        let mut bytes = Vec::new();
        block_serializer::serialize_and_compress(buffer, &mut bytes, Compression::Lz4)
            .map_err(|error| VoxelStreamError::CorruptData(error.to_string()))?;
        let mut saves = self.lock();
        if saves.format.is_none() {
            saves.format = self.inner.stored_format()?;
        }
        if let Some(format) = &saves.format {
            let fits = buffer.size() == Vector3i::splat(format.block_size)
                && (0..format.depths.len()).all(|i| buffer.channel_depth(i) == format.depths[i]);
            if !fits {
                return Err(VoxelStreamError::BlockFormatMismatch(format!(
                    "a buffer of {:?} does not have the block size {} or the channel depths of the world",
                    buffer.size(),
                    format.block_size,
                )));
            }
        }
        let log = match &saves.current {
            Some(log) => log.clone(),
            None => {
                let number = saves.committed + 1 + u64::from(saves.prepared.is_some());
                let log = SaveLog::create(&self.directory, number)
                    .map_err(|error| failed("create a log in", &self.directory, &error))?;
                let log = Arc::new(Mutex::new(log));
                saves.current = Some(log.clone());
                log
            }
        };
        let mut log = lock(&log);
        log.append((query.lod_index, query.position_in_blocks), &bytes)
            .map_err(|error| failed("write", &log.path, &error))
    }

    fn stored_format(&self) -> StreamResult<Option<StoredFormat>> {
        self.inner.stored_format()
    }

    fn get_used_channels_mask(&self) -> u8 {
        self.inner.get_used_channels_mask()
    }

    fn get_block_size_po2(&self) -> u8 {
        self.inner.get_block_size_po2()
    }

    fn get_lod_count(&self) -> u8 {
        self.inner.get_lod_count()
    }

    fn get_supported_save_mode(&self) -> SaveMode {
        self.inner.get_supported_save_mode()
    }

    fn get_supported_block_range(&self) -> Box3i {
        self.inner.get_supported_block_range()
    }

    /// Make the blocks of the log durable. They still wait for the commit.
    fn flush(&self) -> StreamResult<()> {
        let logs: Vec<_> = {
            let saves = self.lock();
            let prepared = saves.prepared.iter().flatten();
            saves.current.iter().chain(prepared).cloned().collect()
        };
        for log in logs {
            // Nothing waits for the disk: neither a load nor a save.
            let (file, path) = {
                let log = lock(&log);
                (log.file.try_clone(), log.path.clone())
            };
            file.and_then(|file| file.sync_data())
                .map_err(|error| failed("flush", &path, &error))?;
        }
        Ok(())
    }

    fn get_save_generator_output(&self) -> bool {
        self.inner.get_save_generator_output()
    }
}

/// Add the blocks of `from` to the end of `to`.
fn join(to: &mut SaveLog, from: &SaveLog) -> io::Result<()> {
    for (key, place) in &from.index.blocks {
        let block = from.block(*place)?;
        to.append(*key, &block)?;
    }
    to.file.sync_data()
}

fn decode(bytes: &[u8], buffer: &mut VoxelBuffer) -> StreamResult<LoadResult> {
    match block_serializer::decompress_and_deserialize_with_limits(
        bytes,
        buffer,
        DecodeLimits::default(),
    ) {
        Ok(DeserializeStatus::Complete) => Ok(LoadResult::Found),
        Ok(DeserializeStatus::MetadataLost) => Ok(LoadResult::FoundWithoutMetadata),
        Err(error) => Err(VoxelStreamError::CorruptData(error.to_string())),
    }
}

fn log_path(directory: &Path, number: u64) -> PathBuf {
    directory.join(format!("save-{number}.log"))
}

fn list_logs(directory: &Path) -> StreamResult<Vec<(u64, PathBuf)>> {
    let mut logs = Vec::new();
    let entries =
        std::fs::read_dir(directory).map_err(|error| failed("list", directory, &error))?;
    for entry in entries {
        let path = entry
            .map_err(|error| failed("list", directory, &error))?
            .path();
        let number = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| {
                name.strip_prefix("save-")?
                    .strip_suffix(".log")?
                    .parse()
                    .ok()
            });
        logs.extend(number.map(|number| (number, path)));
    }
    logs.sort();
    Ok(logs)
}

/// The log at `path`, without the records past `limit`. A file that is no log
/// of this number gives none and is set aside.
fn open_log(path: &Path, number: u64, limit: u64) -> StreamResult<Option<SaveLog>> {
    let read = || -> io::Result<_> {
        let file = File::open(path)?;
        let length = file.metadata()?.len();
        let index = SaveLogIndex::read(io::BufReader::new(&file), length, limit)?;
        Ok((file, length, index))
    };
    let (file, length, index) = read().map_err(|error| failed("read", path, &error))?;
    let Some(index) = index.filter(|index| index.number == number) else {
        set_aside(path, "damaged")?;
        return Ok(None);
    };
    let damaged = if limit == u64::MAX {
        index.end != length
    } else {
        index.records != limit
    };
    Ok(Some(SaveLog {
        path: path.to_owned(),
        file,
        index,
        damaged,
    }))
}

/// Rename a log so that nothing takes it for one again.
fn set_aside(path: &Path, why: &str) -> StreamResult<()> {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(why);
    std::fs::rename(path, name).map_err(|error| failed("set aside", path, &error))
}

fn read_applied(directory: &Path) -> u64 {
    std::fs::read_to_string(directory.join(APPLIED_FILE))
        .ok()
        .and_then(|text| text.trim().parse().ok())
        .unwrap_or(0)
}

fn write_applied(directory: &Path, number: u64) -> StreamResult<()> {
    let path = directory.join(APPLIED_FILE);
    if read_applied(directory) == number && path.exists() {
        return Ok(());
    }
    StdVoxelFile::publish(&path, |file| file.write(format!("{number}\n").as_bytes()))
        .map(|_| ())
        .map_err(|error| failed("write", &path, &error))
}

fn failed(what: &str, path: &Path, error: &io::Error) -> VoxelStreamError {
    VoxelStreamError::Io(format!("{what} {}: {error}", path.display()))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The directories this process has staged saves in.
static OPEN_WORLDS: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

struct OpenWorld(PathBuf);

impl OpenWorld {
    fn take(directory: &Path) -> StreamResult<Self> {
        let mut worlds = lock(&OPEN_WORLDS);
        if !worlds.get_or_insert_default().insert(directory.to_owned()) {
            return Err(VoxelStreamError::UnsupportedOperation {
                operation: "stage the saves of a world twice at a time",
            });
        }
        Ok(Self(directory.to_owned()))
    }
}

impl Drop for OpenWorld {
    fn drop(&mut self) {
        if let Some(worlds) = lock(&OPEN_WORLDS).as_mut() {
            worlds.remove(&self.0);
        }
    }
}
