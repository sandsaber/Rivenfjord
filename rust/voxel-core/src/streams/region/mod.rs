//! `streams::region` — godot_voxel's region-file archive format.
//!
//! Ported from `streams/region/region_file.{h,cpp}`. A region file (`*.vxr`)
//! stores up to `region_size³` voxel blocks in a sector-based sparse layout.
//! Each block is a length-prefixed [`crate::streams::block_serializer`] payload
//! (optionally LZ4/ZSTD-compressed) padded to a sector boundary; a header LUT
//! maps block positions to sector ranges.
//!
//! ## Current
//! - [`format`] — `RegionFormat`, `RegionBlockInfo`, on-disk constants.
//! - [`checksum`] — the CRC-32C of the header of a version 4 file and of
//!   each block in it.
//! - [`region_file`] — [`region_file::RegionFile`] with header save/load,
//!   sector allocation, `load_block`/`save_block`. A new file is of version 3,
//!   which earlier builds and the C++ module read; under the block checksums
//!   of a stream it is of version 4, which a file of version 3 becomes at its
//!   first save.
//! - [`region_files_stream`] — thread-safe, LOD-aware filesystem stream with
//!   one synchronized handle per open region, a bounded LRU cache, and one
//!   writer per world. A save takes the exclusive lock of a `world.lock`
//!   file beside the region files (`flock` on Unix, `LockFileEx` on Windows,
//!   through the `fs4` crate) and holds it until the stream and the region
//!   files it opened for writing have closed, so a save in flight keeps the
//!   world. A second process that saves is answered
//!   [`RegionError::Locked`] where it corrupted the file before; one that
//!   only reads takes nothing and writes nothing. The streams and threads
//!   of one process share the lock. Taking the world has the region files
//!   the process had open read again, for their tables were from under
//!   another process's writing. [`RegionFilesStream::lock_for_writing`]
//!   takes it before the first save, as a server does at its start. The
//!   lock is not guaranteed on NFS.
//!
//! ## Deferred
//! - **v2→v3 legacy migration**: needs `FileAccess::insert_bytes` (grow-file-
//!   in-place); only relevant for reading old saves.

pub mod checksum;
pub mod forest_meta;
pub mod format;
pub mod region_file;
pub mod region_files_stream;

pub use checksum::crc32c;
pub use forest_meta::{RegionForestMeta, META_FILE_NAME};
pub use format::{
    RegionBlockInfo, RegionFormat, FILE_EXTENSION, FORMAT_VERSION, FORMAT_VERSION_CHECKSUMMED,
    MAGIC,
};
pub use region_file::{ChecksumPart, RegionError, RegionFile};
pub use region_files_stream::{RegionFilesStream, LOCK_FILE_NAME};
