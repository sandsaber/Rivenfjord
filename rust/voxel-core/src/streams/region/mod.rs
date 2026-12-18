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
//!   one synchronized handle per open region and a bounded LRU cache.
//!
//! ## Deferred
//! - **v2→v3 legacy migration**: needs `FileAccess::insert_bytes` (grow-file-
//!   in-place); only relevant for reading old saves.
//! - **Cross-process file locking** (`file_utils.h`).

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
pub use region_files_stream::RegionFilesStream;
