//! `RegionFile` — on-disk voxel block archive.
//!
//! Ported from `streams/region/region_file.{h,cpp}`. A region file stores up
//! to `region_size³` voxel blocks in a sector-based sparse layout: a header
//! with a lookup table (LUT) maps each block position to a sector range, and
//! each stored block is a length-prefixed `block_serializer` payload (optionally
//! LZ4/ZSTD-compressed) padded up to a sector boundary.
//!
//! A new file is written in version 3, which earlier builds and the C++ module
//! read as well, unless the handle makes block checksums: then a new file is
//! of version 4, and a file of version 3 becomes one at its first save. A file
//! of version 4 carries a CRC-32C of its format and palette, answered before
//! a value of them is taken, and a table of one CRC-32C per block slot, of the
//! payload bytes of the block there, answered before a byte of them is
//! parsed. A block saved into such a file is saved under its sum, and its undo
//! journal carries the sum the slot was under before. The block table is under
//! no sum. Where a slot of such a file has no entry while the table of sums
//! keeps one for it, its block lies under it where no entry points, whole
//! before the first block an entry names (`find_lost_entries`), or the record
//! of an overwrite names an entry its slot no longer has, the block is
//! refused as lost, not answered as never saved.
//!
//! Not thread-safe (the C++ version isn't either). The
//! [`RegionFilesStream`](super::RegionFilesStream) wrapper synchronizes one
//! handle per region. Legacy container migration remains deferred.

use std::path::Path;

use crate::io::voxel_file::{StdVoxelFile, VoxelFile};
use crate::math::{Color8, Vector3i};
use crate::storage::{ChannelDepth, VoxelBuffer};
use crate::streams::region::checksum::{crc32c, Crc32c};
use crate::streams::region::format::{
    RegionBlockInfo, RegionFormat, BLOCK_CHECKSUM_SIZE, FIXED_HEADER_DATA_SIZE, FORMAT_VERSION,
    FORMAT_VERSION_CHECKSUMMED, HEADER_CHECKSUM_SIZE, MAGIC, MAGIC_AND_VERSION_SIZE,
    MAX_SECTOR_COUNT, PALETTE_SIZE_IN_BYTES,
};
use crate::streams::{block_serializer, compressed_data, DecodeLimits};

/// Why a region operation failed. Mirrors the C++ `Error` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionError {
    /// The requested region file does not exist.
    NotFound(String),
    /// Another process has the world for writing: its lock file is held
    /// exclusively, so this process cannot save into it.
    Locked(String),
    /// Filesystem/IO failure (open, read, write, seek).
    Io(String),
    /// File exists but is not a valid region file (bad magic, truncated).
    BadHeader(String),
    /// On-disk version is not supported (v2 needs migration, which is
    /// deferred; v3 and v4 are read, and written under block checksums).
    UnsupportedVersion(u8),
    /// A checksum the file carries is not the sum of the bytes it was taken
    /// over: that part of the file is damaged. `position` is the block whose
    /// payload failed its sum, within the region; the header is of no block,
    /// and names the origin.
    Checksum {
        part: ChecksumPart,
        position: Vector3i,
    },
    /// The requested block position is outside `region_size`.
    InvalidBlockPosition,
    /// The block buffer's format doesn't match the region's.
    BlockFormatMismatch,
    /// The block slot is empty (no data has been saved there yet).
    BlockNotFound,
    /// Block (de)serialization failed.
    BlockSerializer(block_serializer::Error),
}

impl std::fmt::Display for RegionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegionError::NotFound(m) => write!(f, "region file not found: {m}"),
            RegionError::Locked(m) => write!(f, "world locked: {m}"),
            RegionError::Io(m) => write!(f, "region io error: {m}"),
            RegionError::BadHeader(m) => write!(f, "region bad header: {m}"),
            RegionError::UnsupportedVersion(v) => {
                write!(f, "region unsupported version {v}")
            }
            RegionError::Checksum { part, position } => {
                write!(f, "region {}", checksum_mismatch(*part, *position))
            }
            RegionError::InvalidBlockPosition => write!(f, "region invalid block position"),
            RegionError::BlockFormatMismatch => write!(f, "region block format mismatch"),
            RegionError::BlockNotFound => write!(f, "region block not found"),
            RegionError::BlockSerializer(e) => write!(f, "region block serializer: {e}"),
        }
    }
}

impl std::error::Error for RegionError {}

impl From<block_serializer::Error> for RegionError {
    fn from(e: block_serializer::Error) -> Self {
        RegionError::BlockSerializer(e)
    }
}

/// The part of a region file a [`RegionError::Checksum`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChecksumPart {
    /// The header before its table of block sums: the version, the format
    /// and the palette.
    Header,
    /// The payload of one block, from after the length it announces to the
    /// end of what it announces.
    Block,
}

/// What a failed sum says: the part of the file, and the block of a block.
pub(super) fn checksum_mismatch(part: ChecksumPart, position: Vector3i) -> String {
    let Vector3i { x, y, z } = position;
    match part {
        ChecksumPart::Header => "header checksum mismatch".into(),
        ChecksumPart::Block => format!("block ({x}, {y}, {z}) checksum mismatch"),
    }
}

/// In-memory header: version + format + the block lookup table.
struct Header {
    version: u8,
    format: RegionFormat,
    /// One entry per block slot, indexed by ZXY position.
    blocks: Vec<RegionBlockInfo>,
    /// The table of block sums a file of version 4 keeps before the block
    /// table: the CRC-32C of the payload bytes of the block in each slot. The
    /// sum of an empty slot names no block; it is read for a lost entry only
    /// ([`Header::lost`]). A file of version 3 keeps none, and this is empty.
    sums: Vec<u32>,
    /// Slots whose entry in the block table is empty while the table of sums
    /// keeps a sum for them and a block under it lies where no entry points:
    /// the entry was damaged. The block is refused when it is read, not
    /// answered as never saved, until a block is saved into the slot.
    /// Empty in every file but one so damaged.
    lost: Vec<usize>,
}

/// What the end of a file says about a save that did not run to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Journal {
    /// No record of a save stands at the end of the file.
    None,
    /// The record of an append whose block is written and whose entry in the
    /// block table is not yet. The slot is empty, and reads so.
    Staged(usize),
    /// The record of an overwrite is whole, and names the entry its slot
    /// had when it was written. The block table holds another, or none: the
    /// entry was damaged after the record was written.
    Orphaned(usize),
    /// The record of a save whose commit may have begun. The slot reads its
    /// block before the save from the record, until the rollback undoes it.
    Standing(usize),
}

/// A region file handle. Owns the underlying file and the in-memory LUT.
///
/// Ported from `RegionFile`. Not `Clone` (it owns a file handle).
///
/// **REGION-3:** Concurrent access to the same file from multiple
/// `RegionFile` handles is **not safe** — each handle maintains its own
/// in-memory LUT and sector map, so simultaneous saves will cause lost
/// updates and sector overlap corruption. Use a single handle per file
/// (wrap in `Arc<Mutex<RegionFile>>` for thread-shared access), or
/// implement a `FileLocker`-based coordination layer. Across processes,
/// the [`RegionFilesStream`](super::RegionFilesStream) wrapper keeps one
/// writer per world with the exclusive lock of its `world.lock` file
/// (`flock` on Unix, `LockFileEx` on Windows): the second process to save
/// is answered [`RegionError::Locked`] instead of corrupting the file. A
/// process that takes the world after another wrote it has the files it
/// had open from before read again, for their tables ended where that
/// other's writing began: [`RegionFile::flush`] and [`RegionFile::close`]
/// roll a save back by them, and a save through them would cut the file.
pub struct RegionFile<F: VoxelFile = StdVoxelFile> {
    file: Option<F>,
    header: Header,
    /// One past the highest occupied sector. Imported regions may have gaps.
    sector_end: u32,
    /// The original LUT remains authoritative until the journal is removed.
    /// A pending overwrite reads its original block from the journal.
    pending: Option<usize>,
    /// Byte offset where block data begins (end of header + LUT).
    blocks_begin_offset: u64,
    /// Whether this handle writes a new file in version 4 and changes a file
    /// of version 3 to it at its first save. Off: a new file is of version 3,
    /// and a file of version 3 stays one. A file of version 4 keeps its
    /// version and its sums whichever way this is set.
    block_checksums: bool,
}

/// Block slots of the format `RegionFormat::default` makes, a 16³ region.
const DEFAULT_BLOCK_COUNT: usize = 16 * 16 * 16;

impl Default for RegionFile<StdVoxelFile> {
    fn default() -> Self {
        // The default format is valid, so its table is sized here: `default`
        // cannot refuse a format.
        Self::unopened(RegionFormat::default(), DEFAULT_BLOCK_COUNT)
    }
}

impl<F: VoxelFile> RegionFile<F> {
    /// Build an unopened handle with the given format (used when creating
    /// new files). An invalid format is refused.
    pub fn with_format(format: RegionFormat) -> Result<Self, RegionError> {
        format
            .validate_result()
            .map_err(|e| RegionError::BadHeader(e.to_string()))?;
        let block_count = format
            .block_count_checked()
            .map_err(|e| RegionError::BadHeader(e.to_string()))?;
        Ok(Self::unopened(format, block_count))
    }

    /// An unopened handle of a format that was checked, with a table of
    /// `block_count` slots for it.
    fn unopened(format: RegionFormat, block_count: usize) -> Self {
        Self {
            file: None,
            header: Header {
                version: FORMAT_VERSION,
                format,
                blocks: vec![RegionBlockInfo::EMPTY; block_count],
                sums: Vec::new(),
                lost: Vec::new(),
            },
            sector_end: 0,
            pending: None,
            blocks_begin_offset: 0,
            block_checksums: false,
        }
    }

    /// Whether a file is currently open.
    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }

    /// Whether this handle writes a new file in version 4 and changes a file
    /// of version 3 to it at its first save. Off unless set.
    pub fn block_checksums(&self) -> bool {
        self.block_checksums
    }

    /// Choose whether a new file is of version 4, under the sum of its header
    /// and a sum per block slot, and whether a file of version 3 becomes one
    /// at its next save. A file of version 4 is written under its sums
    /// whichever way this is set.
    pub fn set_block_checksums(&mut self, enabled: bool) {
        self.block_checksums = enabled;
    }

    /// The version a new file is written in by this handle.
    fn new_file_version(&self) -> u8 {
        if self.block_checksums {
            FORMAT_VERSION_CHECKSUMMED
        } else {
            FORMAT_VERSION
        }
    }

    /// The region's format (available even before open).
    pub fn format(&self) -> &RegionFormat {
        &self.header.format
    }

    /// Number of block slots in the LUT.
    pub fn header_block_count(&self) -> usize {
        self.header.blocks.len()
    }

    /// Whether `position` is a valid in-region block coordinate.
    pub fn is_valid_block_position(&self, position: Vector3i) -> bool {
        let rs = self.header.format.region_size;
        position.x >= 0
            && position.y >= 0
            && position.z >= 0
            && position.x < rs.x
            && position.y < rs.y
            && position.z < rs.z
    }

    /// Whether a block has been saved at `position`.
    pub fn has_block(&self, position: Vector3i) -> bool {
        self.block_index(position)
            .map(|i| self.header.blocks[i].is_present())
            .unwrap_or(false)
    }

    /// Whether a damaged table entry names this slot. A converter must
    /// report the lost block instead of skipping the slot as empty.
    pub(super) fn has_lost_block(&self, position: Vector3i) -> bool {
        self.block_index(position)
            .is_some_and(|i| self.header.lost.contains(&i))
    }

    /// Recover the 3D position from a flat LUT index.
    pub fn block_position_from_index(&self, i: u32) -> Vector3i {
        let rs = self.header.format.region_size;
        // Inverse of ZXY: index = y + sy*(x + sx*z)
        let sy = rs.y as u32;
        let sx = rs.x as u32;
        let y = i % sy;
        let xz = i / sy;
        let x = xz % sx;
        let z = xz / sx;
        Vector3i::new(x as i32, y as i32, z as i32)
    }

    /// ZXY flat index for a block position, or `None` if out of range.
    fn block_index(&self, position: Vector3i) -> Option<usize> {
        if !self.is_valid_block_position(position) {
            return None;
        }
        // Matches Vector3iUtil::get_zxy_index: y + sy*(x + sx*z)
        let rs = self.header.format.region_size;
        let idx = (position.y as u32
            + rs.y as u32 * (position.x as u32 + rs.x as u32 * position.z as u32))
            as usize;
        Some(idx)
    }

    /// How many sectors `size_in_bytes` of payload occupies.
    fn sector_count_from_bytes(&self, size_in_bytes: usize) -> u32 {
        let sector_size = self.header.format.sector_size as usize;
        size_in_bytes.div_ceil(sector_size) as u32
    }

    // -------------------------------------------------------------------
    // Header (de)serialization
    // -------------------------------------------------------------------

    /// The header of this handle's version: the magic, the version, the
    /// format, the palette, the checksum where the version keeps one, the
    /// table of block sums under it, then the block table. `sums` is what the
    /// blocks of `blocks` are to be under: one per slot.
    fn header_bytes(
        &self,
        blocks: &[RegionBlockInfo],
        sums: &[u32],
    ) -> Result<Vec<u8>, RegionError> {
        self.versioned_header_bytes(self.header.version, blocks, sums)
    }

    /// [`Self::header_bytes`] of a file of `version`.
    fn versioned_header_bytes(
        &self,
        version: u8,
        blocks: &[RegionBlockInfo],
        sums: &[u32],
    ) -> Result<Vec<u8>, RegionError> {
        // A handle's version is one this build reads, so a missing size is a
        // header too large for a `usize`.
        let header_size = self
            .header
            .format
            .header_size_of(version)
            .ok_or_else(|| RegionError::BadHeader("region header size overflow".into()))?;
        let mut buf: Vec<u8> = Vec::with_capacity(header_size);
        buf.extend_from_slice(MAGIC);
        buf.push(version);
        buf.push(self.header.format.block_size_po2);
        buf.push(self.header.format.region_size.x as u8);
        buf.push(self.header.format.region_size.y as u8);
        buf.push(self.header.format.region_size.z as u8);
        for &d in &self.header.format.channel_depths {
            buf.push(d as u8);
        }
        buf.extend_from_slice(&(self.header.format.sector_size as u16).to_le_bytes());
        match &self.header.format.palette {
            Some(palette) => {
                buf.push(0xff);
                for c in palette {
                    buf.extend_from_slice(&[c.r, c.g, c.b, c.a]);
                }
            }
            None => buf.push(0x00),
        }
        if version == FORMAT_VERSION_CHECKSUMMED {
            // From the version to the end of the palette: what the sum follows.
            let sum = crc32c(&buf[MAGIC.len()..]);
            buf.extend_from_slice(&sum.to_le_bytes());
            debug_assert_eq!(sums.len(), blocks.len());
            for &sum in sums {
                buf.extend_from_slice(&sum.to_le_bytes());
            }
        }
        // LUT: each RegionBlockInfo is a little-endian u32.
        for bi in blocks {
            buf.extend_from_slice(&bi.data.to_le_bytes());
        }

        debug_assert_eq!(buf.len(), header_size);
        Ok(buf)
    }

    /// The header of a file this handle creates: the header of its version,
    /// of version 4 with a sum of zero for every slot where it makes block
    /// checksums.
    fn new_file_header(&mut self) -> Result<Vec<u8>, RegionError> {
        self.header.version = self.new_file_version();
        if self.has_block_sums() {
            self.header.sums = vec![0; self.header.blocks.len()];
        }
        self.blocks_begin_offset = self.header_size()? as u64;
        self.header_bytes(&self.header.blocks, &self.header.sums)
    }

    /// Byte offset where block data begins in the file of this handle's
    /// version: the end of its header. A handle's version is one this build
    /// reads, so a missing size is a header too large for a `usize`.
    fn header_size(&self) -> Result<usize, RegionError> {
        self.header
            .format
            .header_size_of(self.header.version)
            .ok_or_else(|| RegionError::BadHeader("region header size overflow".into()))
    }

    #[cfg(test)]
    fn save_header(&mut self) -> Result<(), RegionError> {
        let bytes = self.header_bytes(&self.header.blocks, &self.header.sums)?;
        let file = self.file.as_mut().expect("file open");
        file.seek(0).map_err(io)?;
        file.write(&bytes).map_err(io)
    }

    /// Read the header from offset 0. On success, populates `self.header` and
    /// `self.blocks_begin_offset`.
    fn load_header(&mut self) -> Result<(), RegionError> {
        let file = opened(&mut self.file, "load_header")?;
        file.seek(0).map_err(io)?;
        let file_len = file.len().map_err(io)?;
        if file_len < MAGIC_AND_VERSION_SIZE as u64 {
            return Err(RegionError::BadHeader("file shorter than magic".into()));
        }

        let mut magic = [0u8; 4];
        let n = file.read(&mut magic).map_err(io)?;
        if n != 4 || &magic != MAGIC {
            return Err(RegionError::BadHeader("bad magic".into()));
        }

        let mut one = [0u8; 1];
        file.read(&mut one).map_err(io)?;
        let version = one[0];
        if version != FORMAT_VERSION && version != FORMAT_VERSION_CHECKSUMMED {
            return Err(RegionError::UnsupportedVersion(version));
        }

        // Read the format block byte by byte (small, fixed layout).
        let mut fixed = [0u8; FIXED_HEADER_DATA_SIZE];
        let nread = file.read(&mut fixed).map_err(io)?;
        if nread != fixed.len() {
            return Err(RegionError::BadHeader("truncated format block".into()));
        }
        // Version 4 reads its palette and the sum of its header, and answers
        // for both, before a byte of them is interpreted: a damage that turns
        // a value invalid is refused as the damage it is.
        let proven_palette = if version == FORMAT_VERSION_CHECKSUMMED {
            prove_header(file, version, &fixed)?
        } else {
            None
        };
        let mut o = 0;
        self.header.format.block_size_po2 = fixed[o];
        o += 1;
        self.header.format.region_size =
            Vector3i::new(fixed[o] as i32, fixed[o + 1] as i32, fixed[o + 2] as i32);
        o += 3;
        for d in &mut self.header.format.channel_depths {
            *d = match fixed[o] {
                0 => ChannelDepth::Bit8,
                1 => ChannelDepth::Bit16,
                2 => ChannelDepth::Bit32,
                3 => ChannelDepth::Bit64,
                other => {
                    return Err(RegionError::BadHeader(format!(
                        "invalid channel depth byte {other:#x}"
                    )));
                }
            };
            o += 1;
        }
        self.header.format.sector_size = u16::from_le_bytes([fixed[o], fixed[o + 1]]) as u32;
        o += 2;
        let palette_flag = fixed[o];
        match palette_flag {
            0xff => {
                let mut palette = [Color8::new(0, 0, 0, 0); 256];
                let mut pbuf = [0u8; PALETTE_SIZE_IN_BYTES];
                let pn = match proven_palette {
                    Some(bytes) => {
                        pbuf.copy_from_slice(&bytes);
                        bytes.len()
                    }
                    None => file.read(&mut pbuf).map_err(io)?,
                };
                if pn != pbuf.len() {
                    return Err(RegionError::BadHeader("truncated palette".into()));
                }
                for (i, c) in palette.iter_mut().enumerate() {
                    *c = Color8::new(
                        pbuf[i * 4],
                        pbuf[i * 4 + 1],
                        pbuf[i * 4 + 2],
                        pbuf[i * 4 + 3],
                    );
                }
                self.header.format.palette = Some(palette);
            }
            0x00 => {
                self.header.format.palette = None;
            }
            other => {
                return Err(RegionError::BadHeader(format!(
                    "unexpected palette flag {other:#x}"
                )));
            }
        }

        // LUT.
        self.header
            .format
            .validate_result()
            .map_err(|e| RegionError::BadHeader(e.to_string()))?;
        let block_count = self
            .header
            .format
            .block_count_checked()
            .map_err(|e| RegionError::BadHeader(e.to_string()))?;
        let lut_bytes = block_count
            .checked_mul(std::mem::size_of::<RegionBlockInfo>())
            .ok_or_else(|| RegionError::BadHeader("region LUT size overflow".into()))?;
        let expected_header_size = self
            .header
            .format
            .header_size_of(version)
            .ok_or_else(|| RegionError::BadHeader("region header size overflow".into()))?;
        // The table of block sums comes between the sum of the header and the
        // block table, where the version keeps one.
        let mut sums = Vec::new();
        if version == FORMAT_VERSION_CHECKSUMMED {
            let sums_bytes = block_count
                .checked_mul(BLOCK_CHECKSUM_SIZE)
                .ok_or_else(|| RegionError::BadHeader("region block sums size overflow".into()))?;
            if file_len < (expected_header_size - lut_bytes) as u64 {
                return Err(RegionError::BadHeader(
                    "truncated block checksum table".into(),
                ));
            }
            let mut table = vec![0u8; sums_bytes];
            let sn = file.read(&mut table).map_err(io)?;
            if sn != sums_bytes {
                return Err(RegionError::BadHeader(
                    "truncated block checksum table".into(),
                ));
            }
            sums = table
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect();
        }
        if file_len < expected_header_size as u64 {
            return Err(RegionError::BadHeader("truncated block LUT".into()));
        }
        let mut lut = vec![0u8; lut_bytes];
        let ln = file.read(&mut lut).map_err(io)?;
        if ln != lut_bytes {
            return Err(RegionError::BadHeader("truncated block LUT".into()));
        }
        self.header.blocks = lut
            .chunks_exact(4)
            .map(|c| RegionBlockInfo {
                data: u32::from_le_bytes([c[0], c[1], c[2], c[3]]),
            })
            .collect();
        self.header.sums = sums;
        self.header.version = version;
        self.blocks_begin_offset = expected_header_size as u64;
        let journal = self.read_journal(file_len)?;
        self.validate_lut(file_len)?;
        self.pending = match journal {
            Journal::Standing(slot) => Some(slot),
            _ => None,
        };
        self.sector_end = self
            .header
            .blocks
            .iter()
            .map(|bi| bi.sector_index() + bi.sector_count())
            .max()
            .unwrap_or(0);
        self.find_lost_entries(file_len, journal)?;
        Ok(())
    }

    /// Mark the slots whose entry in the block table was lost, in a file of
    /// version 4.
    ///
    /// The block table is under no sum, and one entry is a flipped bit from
    /// empty: that of a block in the first sector whose sector count is a
    /// power of two (`0x000001`, `0x000002`, ...). Such a slot would read as
    /// never saved, with its block still in the file under the sum the table
    /// keeps for it. The two tables then disagree, and the block lies where
    /// no entry points. The slot is marked, and its block refused when it
    /// is read, where the block is whole before the first block an entry
    /// names. Where no entry names a block, the lost one may be the only
    /// block of the file; an append that stopped leaves a block in the first
    /// sector too, with a record after it. The file must then end where the
    /// sectors of the block in its first sector end, or a record must stand
    /// behind it.
    ///
    /// The record of an overwrite says it by itself: it names the entry its
    /// slot had when it was written, and where the table holds another, or
    /// none, the entry was damaged since. That slot is marked whatever
    /// follows.
    ///
    /// A slot whose append is staged has a sum and no block to read, and is
    /// left alone. Where no entry names a block, bytes past the block in the
    /// first sector that no whole record accounts for, as a record a crash
    /// left half written, keep a lost entry from being found until the next
    /// save cuts them away.
    fn find_lost_entries(&mut self, file_len: u64, journal: Journal) -> Result<(), RegionError> {
        self.header.lost.clear();
        // A file of version 3 keeps no sums.
        if self.header.sums.is_empty() {
            return Ok(());
        }
        let mut lost = match journal {
            Journal::Orphaned(slot) => vec![slot],
            _ => Vec::new(),
        };
        let staged = match journal {
            Journal::Staged(slot) => Some(slot),
            _ => None,
        };
        // The slots with a sum and no block an entry names to read under it.
        let kept: Vec<usize> = (0..self.header.sums.len())
            .filter(|&slot| {
                Some(slot) != staged
                    && !self.header.blocks[slot].is_present()
                    && self.header.sums[slot] != 0
            })
            .collect();
        if kept.is_empty() {
            self.header.lost = lost;
            return Ok(());
        }
        // The first block an entry names, if any. The block in the first
        // sector must be whole before it.
        let first = self
            .header
            .blocks
            .iter()
            .copied()
            .filter(|bi| bi.is_present())
            .map(|bi| self.sector_offset(bi.sector_index()))
            .min();
        // Where an entry names a block, the lost one lies before it. Where
        // none does, the lost block may be the only block of the file: then
        // the file ends where the sectors of the block in its first sector
        // end, or a record stands behind it and has marked what is its own.
        let record = !matches!(journal, Journal::None);
        let limit = match first {
            Some(limit) => limit,
            None => {
                if record || !self.ends_in_the_first_block(file_len)? {
                    self.header.lost = lost;
                    return Ok(());
                }
                file_len
            }
        };
        let mut scratch = vec![0; 64 * 1024];
        let file = opened(&mut self.file, "find_lost_entries")?;
        let Some(sum) =
            block_sum_from(file, self.blocks_begin_offset, limit, &mut scratch).map_err(io)?
        else {
            self.header.lost = lost;
            return Ok(());
        };
        let mut found: Vec<usize> = kept
            .iter()
            .copied()
            .filter(|&slot| self.header.sums[slot] == sum && !lost.contains(&slot))
            .collect();
        lost.append(&mut found);
        self.header.lost = lost;
        Ok(())
    }

    /// Whether the file ends where the sectors of the block in its first
    /// sector end, as the length the block announces counts them. Where no
    /// entry names a block, that block may be the only one of the file, and
    /// its entry lost. An append that stopped leaves its block there with a
    /// record after it, which ends past them.
    fn ends_in_the_first_block(&mut self, file_len: u64) -> Result<bool, RegionError> {
        let mut size_buf = [0u8; 4];
        let file = opened(&mut self.file, "ends_in_the_first_block")?;
        file.seek(self.blocks_begin_offset).map_err(io)?;
        if file.read(&mut size_buf).map_err(io)? != size_buf.len() {
            return Ok(false);
        }
        let sector = u64::from(self.header.format.sector_size);
        let end = 4 + u64::from(u32::from_le_bytes(size_buf));
        // The header is whole, which `validate_lut` saw.
        let held = file_len - self.blocks_begin_offset;
        Ok(end <= held && held <= end.div_ceil(sector) * sector)
    }

    fn validate_lut(&self, file_len: u64) -> Result<(), RegionError> {
        // The block table must be whole before one of its sectors is counted,
        // and the table of block sums before it where the version keeps one.
        if file_len < self.blocks_begin_offset {
            return Err(RegionError::BadHeader(format!(
                "file of {file_len} bytes is shorter than its header of {} bytes",
                self.blocks_begin_offset
            )));
        }
        let sector_size = self.header.format.sector_size as u64;
        let data_len = file_len - self.blocks_begin_offset;
        let sector_capacity = data_len.div_ceil(sector_size);
        let mut occupied: Vec<(u32, u32, Vector3i)> = Vec::new();

        for (i, bi) in self.header.blocks.iter().copied().enumerate() {
            if !bi.is_present() {
                continue;
            }
            if bi.sector_count() == 0 {
                return Err(RegionError::BadHeader(
                    "present LUT entry has zero sectors".into(),
                ));
            }
            let start = bi.sector_index();
            let end = start
                .checked_add(bi.sector_count())
                .ok_or_else(|| RegionError::BadHeader("LUT sector interval overflow".into()))?;
            if end as u64 > sector_capacity {
                return Err(RegionError::BadHeader(format!(
                    "LUT sector interval {start}..{end} outside file sector capacity {sector_capacity}"
                )));
            }
            occupied.push((start, end, self.block_position_from_index(i as u32)));
        }

        occupied.sort_by_key(|(start, _, _)| *start);
        for pair in occupied.windows(2) {
            let (_, prev_end, prev_pos) = pair[0];
            let (next_start, _, next_pos) = pair[1];
            if next_start < prev_end {
                return Err(RegionError::BadHeader(format!(
                    "LUT sectors overlap between {prev_pos:?} and {next_pos:?}"
                )));
            }
        }

        Ok(())
    }

    fn slot_offset(&self, slot: usize) -> u64 {
        self.blocks_begin_offset - (self.header.blocks.len() - slot) as u64 * 4
    }

    /// Where the table of block sums keeps the sum of `slot`, in a file of
    /// version 4: the table ends where the block table begins.
    fn block_sum_offset(&self, slot: usize) -> u64 {
        self.slot_offset(0) - (self.header.blocks.len() - slot) as u64 * BLOCK_CHECKSUM_SIZE as u64
    }

    /// Whether the open file keeps a table of block sums: whether it is of
    /// version 4. `false` while no file is open.
    pub fn has_block_sums(&self) -> bool {
        self.header.version == FORMAT_VERSION_CHECKSUMMED
    }

    /// The bytes of the journal footer of the open file's version.
    fn journal_footer_size(&self) -> usize {
        journal_footer_size(self.has_block_sums())
    }

    /// The sum to write for `slot` with `payload`: the sum of the payload's
    /// bytes where the file keeps one, and nothing where it keeps none.
    fn next_block_sum(&self, slot: usize, payload: &[u8]) -> Option<u32> {
        self.header
            .sums
            .get(slot)
            .is_some()
            .then(|| crc32c(payload))
    }

    fn sector_offset(&self, sector: u32) -> u64 {
        self.blocks_begin_offset + u64::from(sector) * u64::from(self.header.format.sector_size)
    }

    /// The footer must follow one *additional* allocation, beyond all
    /// committed sectors. Ordinary v3 payloads and padding can end in any
    /// bytes, including the magic. Never interpret them as a rollback record.
    ///
    /// Sets `self.header.blocks[slot]` back to the entry before the save
    /// where a record stands, and the sum of the slot with it.
    fn read_journal(&mut self, len: u64) -> Result<Journal, RegionError> {
        // A file of version 4 ends its journal with the sum the slot was
        // under before its block was journaled.
        let summed = self.has_block_sums();
        let footer_size = journal_footer_size(summed);
        if len < self.blocks_begin_offset + footer_size as u64 {
            return Ok(Journal::None);
        }
        let offset = len - footer_size as u64;
        let mut bytes = vec![0; footer_size];
        let file = opened(&mut self.file, "read_journal")?;
        file.seek(offset).map_err(io)?;
        read_exact(file, &mut bytes).map_err(io)?;
        if !bytes.starts_with(journal_magic(summed)) {
            return Ok(Journal::None);
        }
        let word = |i| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let slot = word(16) as usize;
        let old = RegionBlockInfo { data: word(20) };
        let count = word(24);
        // The sum of the slot as the table held it when the journal was
        // written, where the file keeps sums.
        let former = summed.then(|| word(28));
        let Some(&actual) = self.header.blocks.get(slot) else {
            return Ok(Journal::None);
        };
        if !(1..=MAX_SECTOR_COUNT).contains(&count) {
            return Ok(Journal::None);
        }
        let prior_end = self
            .header
            .blocks
            .iter()
            .enumerate()
            .map(|(index, bi)| if index == slot { old } else { *bi })
            .map(|bi| bi.sector_index() + bi.sector_count())
            .max()
            .unwrap_or(0);
        if self.sector_offset(prior_end + count) != offset {
            return Ok(Journal::None);
        }
        let mut backup = Vec::new();
        if old.is_present() {
            if old.sector_count() != count {
                return Ok(Journal::None);
            }
            let start = self.sector_offset(prior_end);
            backup.resize((offset - start) as usize, 0);
            let file = opened(&mut self.file, "read_journal")?;
            file.seek(start).map_err(io)?;
            read_exact(file, &mut backup).map_err(io)?;
        } else {
            let Ok(entry) = RegionBlockInfo::try_new(prior_end, count) else {
                return Ok(Journal::None);
            };
            // Both the publication and the rollback can be short writes.
            // Each byte must be either the old zero or its new value.
            if actual
                .data
                .to_le_bytes()
                .into_iter()
                .zip(entry.data.to_le_bytes())
                .any(|(byte, expected)| byte != 0 && byte != expected)
            {
                return Ok(Journal::None);
            }
        }
        if bytes != journal_footer(slot, old, count, former, &backup) {
            return Ok(Journal::None);
        }
        if old.is_present() && old != actual {
            // The record of an overwrite names the entry its slot had when
            // it was written, and the table holds another now, or none: the
            // entry was damaged since the record was. The slot reads its
            // block from nowhere: it is marked lost.
            return Ok(Journal::Orphaned(slot));
        }
        if !actual.is_present() {
            // The entry of the slot is not written yet: the block of the
            // append is staged and stays out of sight. The sum of it may be
            // in the table already, with no block to read under it.
            return Ok(Journal::Staged(slot));
        }
        self.header.blocks[slot] = old;
        // The commit of an overwrite writes the new block, then its sum, then
        // removes the journal, and the rollback that undoes the commit writes
        // the old block back, then its sum. Whichever of the two stopped, and
        // wherever it stopped, the table may hold the sum of the new block,
        // part of its bytes, or the old one, and the block stored either of
        // the two. While the journal stands the block is the backup, under
        // the sum the journal carries: the block is read under it, and the
        // rollback puts it back into the table with the block. The journal
        // took that sum from the table before anything was written, so it is
        // the sum the block was saved with, and not one taken from the
        // backup: a block that was damaged before it was overwritten is
        // refused as such for as long as its journal stands.
        if let (Some(former), Some(sum)) = (former, self.header.sums.get_mut(slot)) {
            *sum = former;
        }
        Ok(Journal::Standing(slot))
    }

    /// Change the file, of version 3, into one of version 4: its format and
    /// palette under the sum of its header, a table of one sum per block
    /// slot, and every sector as it was. The new file is built beside the
    /// original and takes its place in one step, so a failure anywhere leaves
    /// the file as it was. A block is summed over the bytes its length
    /// announces within its slot, as the file holds it: no sum covered them
    /// while the file was of version 3.
    fn add_block_sums(&mut self) -> Result<(), RegionError> {
        const SCRATCH: usize = 64 * 1024;
        let data = self.blocks_begin_offset;
        let mut scratch = vec![0; SCRATCH];
        let mut sums = vec![0; self.header.blocks.len()];
        let length = opened(&mut self.file, "add_block_sums")?
            .len()
            .map_err(io)?;
        let placed: Vec<_> = self
            .header
            .blocks
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, bi)| bi.is_present())
            .map(|(slot, bi)| {
                // The final sector of older files may omit its padding.
                let limit = self
                    .sector_offset(bi.sector_index() + bi.sector_count())
                    .min(length);
                (slot, self.sector_offset(bi.sector_index()), limit)
            })
            .collect();
        {
            let file = opened(&mut self.file, "add_block_sums")?;
            for (slot, start, limit) in placed {
                // A length that names more than its slot holds, or a slot
                // too short for a length, is refused when the block is read,
                // as it is in version 3, before its sum is asked for.
                sums[slot] = block_sum_from(file, start, limit, &mut scratch)
                    .map_err(io)?
                    .unwrap_or(0);
            }
        }
        let header =
            self.versioned_header_bytes(FORMAT_VERSION_CHECKSUMMED, &self.header.blocks, &sums)?;
        let begin = self
            .header
            .format
            .header_size_of(FORMAT_VERSION_CHECKSUMMED)
            .ok_or_else(|| RegionError::BadHeader("region header size overflow".into()))?
            as u64;
        let file = opened(&mut self.file, "add_block_sums")?;
        file.replace_contents(|source, target| {
            target.write(&header)?;
            // The file holds its header whole, which `validate_lut` saw when
            // it was opened: what follows is every sector.
            let sectors = source
                .len()?
                .checked_sub(data)
                .ok_or(std::io::ErrorKind::UnexpectedEof)?;
            copy_range(source, target, data, sectors, &mut scratch)?;
            target.flush()
        })
        .map_err(io)?;
        self.header.version = FORMAT_VERSION_CHECKSUMMED;
        self.header.sums = sums;
        self.blocks_begin_offset = begin;
        Ok(())
    }

    fn rollback(&mut self) -> Result<(), RegionError> {
        let Some(slot) = self.pending else {
            return Ok(());
        };
        let old = self.header.blocks[slot];
        let end = self.sector_offset(self.sector_end);
        let target = if old.is_present() {
            self.sector_offset(old.sector_index())
        } else {
            self.slot_offset(slot)
        };
        // The sum of the slot goes back with its block where the file keeps
        // one: the sum of the old block for an overwrite, none for an append.
        let sum = if self.has_block_sums() {
            let kept = if old.is_present() {
                self.header.sums.get(slot).copied().unwrap_or(0)
            } else {
                0
            };
            Some((self.block_sum_offset(slot), kept))
        } else {
            None
        };
        let file = opened(&mut self.file, "rollback")?;
        if old.is_present() {
            let mut backup =
                vec![0; (old.sector_count() * self.header.format.sector_size) as usize];
            file.seek(end).map_err(io)?;
            read_exact(file, &mut backup).map_err(io)?;
            file.seek(target).map_err(io)?;
            file.write(&backup).map_err(io)?;
        } else {
            file.seek(target).map_err(io)?;
            file.write(&[0; 4]).map_err(io)?;
        }
        write_block_sum(file, sum).map_err(io)?;
        file.flush().map_err(io)?;
        file.set_len(end).map_err(io)?;
        self.pending = None;
        Ok(())
    }

    // -------------------------------------------------------------------
    // Public API
    // -------------------------------------------------------------------

    /// Load a block from disk. The buffer is reconfigured to the region's
    /// channel depths before deserialization. Returns `BlockNotFound` if the
    /// slot is empty.
    pub fn load_block(
        &mut self,
        position: Vector3i,
        out_block: &mut VoxelBuffer,
    ) -> Result<(), RegionError> {
        self.load_block_with_limits(position, out_block, DecodeLimits::default())
    }

    /// Load a block from disk with explicit decode limits.
    pub fn load_block_with_limits(
        &mut self,
        position: Vector3i,
        out_block: &mut VoxelBuffer,
        limits: DecodeLimits,
    ) -> Result<(), RegionError> {
        self.load_block_payload(position, out_block, limits)
            .map(drop)
    }

    /// Keep the original payload during layout conversion, including metadata
    /// that this version of the decoder cannot represent.
    pub(super) fn load_block_payload(
        &mut self,
        position: Vector3i,
        out_block: &mut VoxelBuffer,
        limits: DecodeLimits,
    ) -> Result<(Vec<u8>, block_serializer::DeserializeStatus), RegionError> {
        // A caller-ordering mistake must not panic; surface it like any other
        // failure so FFI callers never unwind across the Godot C ABI.
        if self.file.is_none() {
            return Err(RegionError::Io("load_block: file not open".into()));
        }
        // `block_index` is `None` for a position outside the region.
        let lut_index = self
            .block_index(position)
            .ok_or(RegionError::InvalidBlockPosition)?;
        let bi = self.header.blocks[lut_index];
        // A missing or misdirected entry is damaged, even where it still
        // points at a sector. Do not treat it as a valid lookup.
        if self.header.lost.contains(&lut_index) {
            return Err(lost_entry(position));
        }
        if !bi.is_present() {
            return Err(RegionError::BlockNotFound);
        }
        // The sum the file keeps for the payload, where it keeps one.
        let expected_sum = self.header.sums.get(lut_index).copied();

        // Configure the buffer's channel depths to match the region format.
        for (ci, &d) in self.header.format.channel_depths.iter().enumerate() {
            out_block.set_channel_depth(ci, d);
        }

        let block_begin = self.sector_offset(if self.pending == Some(lut_index) {
            self.sector_end
        } else {
            bi.sector_index()
        });

        // Now borrow the file — everything we needed from `self.header` is
        // already copied into locals.
        let file = opened(&mut self.file, "load_block")?;
        file.seek(block_begin).map_err(io)?;

        let mut size_buf = [0u8; 4];
        let n = file.read(&mut size_buf).map_err(io)?;
        if n != 4 {
            return Err(RegionError::Io("short read of block size".into()));
        }
        let block_data_size = u32::from_le_bytes(size_buf) as usize;

        let max_payload_in_slot = (bi.sector_count() as usize)
            .checked_mul(self.header.format.sector_size as usize)
            .and_then(|v| v.checked_sub(4))
            .ok_or_else(|| RegionError::BadHeader("invalid block sector allocation".into()))?;
        if block_data_size > max_payload_in_slot {
            return Err(RegionError::BadHeader(format!(
                "block payload length {block_data_size} exceeds sector allocation {max_payload_in_slot}"
            )));
        }
        limits
            .check_bytes("region block payload", block_data_size)
            .map_err(|e| RegionError::BadHeader(e.to_string()))?;

        let mut payload = Vec::new();
        payload.try_reserve(block_data_size).map_err(|_| {
            RegionError::BadHeader(format!(
                "region block payload allocation failed for {block_data_size} bytes"
            ))
        })?;
        payload.resize(block_data_size, 0);
        let pn = file.read(&mut payload).map_err(io)?;
        if pn != block_data_size {
            return Err(RegionError::Io(format!(
                "short read of block payload: {pn}/{block_data_size}"
            )));
        }

        // A file of version 4 answers for its payload before a byte is parsed:
        // damage that the decoder would take for data, or refuse as a format
        // it cannot read, is refused as the damage it is.
        if let Some(sum) = expected_sum {
            if crc32c(&payload) != sum {
                return Err(RegionError::Checksum {
                    part: ChecksumPart::Block,
                    position,
                });
            }
        }

        let status =
            block_serializer::decompress_and_deserialize_with_limits(&payload, out_block, limits)
                .map_err(RegionError::BlockSerializer)?;
        Ok((payload, status))
    }

    /// Save a block to disk, allocating/relocating sectors as needed.
    pub fn save_block(
        &mut self,
        position: Vector3i,
        block: &VoxelBuffer,
        compression_mode: compressed_data::Compression,
    ) -> Result<(), RegionError> {
        if self.file.is_none() {
            return Err(RegionError::Io("save_block: file not open".into()));
        }
        if !self.header.format.verify_block(block) {
            return Err(RegionError::BlockFormatMismatch);
        }
        if !self.is_valid_block_position(position) {
            return Err(RegionError::InvalidBlockPosition);
        }

        // Serialize + compress the block into a fresh payload.
        let mut payload = Vec::new();
        block_serializer::serialize_and_compress(block, &mut payload, compression_mode)?;
        self.save_block_payload(position, &payload)
    }

    /// Store a block payload as it is: the bytes
    /// [`serialize_and_compress`](block_serializer::serialize_and_compress)
    /// wrote, which [`Self::load_block`] reads back without looking at how
    /// it was compressed. [`Self::save_block`] goes through here once it has
    /// serialized the block, and so does a stream that moves a block between
    /// layouts. The block is not checked against the format, so a payload
    /// this build cannot read is stored as well, and refused when it is read.
    pub fn save_block_payload(
        &mut self,
        position: Vector3i,
        payload: &[u8],
    ) -> Result<(), RegionError> {
        if self.file.is_none() {
            return Err(RegionError::Io("save_block: file not open".into()));
        }
        let lut_index = self
            .block_index(position)
            .ok_or(RegionError::InvalidBlockPosition)?;
        // An append can truncate unreferenced sectors and a resize packs
        // only referenced ones. Preserve the evidence of a lost block
        // until its damaged slot is repaired by a save into that slot.
        if let Some(&lost) = self.header.lost.iter().find(|&&lost| lost != lut_index) {
            return Err(lost_entry(self.block_position_from_index(lost as u32)));
        }
        let existing = self.header.blocks[lut_index];
        let count = self.sector_count_from_bytes(4 + payload.len());
        let index = if existing.is_present() {
            existing.sector_index()
        } else {
            self.sector_end
        };
        let next = RegionBlockInfo::try_new(index, count)
            .map_err(|e| RegionError::BadHeader(e.to_string()))?;
        self.rollback()?;
        // The first save into a file of version 3 makes it one of version 4
        // where the handle makes block checksums. The sectors stay where they
        // are, so `index` and `count` still name where the block goes.
        if self.block_checksums && !self.has_block_sums() {
            self.add_block_sums()?;
        }
        if existing.is_present() && existing.sector_count() != count {
            self.resize_block(lut_index, next, payload)
        } else {
            self.journal_block(lut_index, next, payload)
        }
    }

    /// Keep a one-block undo journal outside the live sector range.
    /// Appends stage the new payload there and change one empty LUT slot.
    /// Equal-sized overwrites back up the old payload there and leave the
    /// LUT untouched. Truncating the journal commits either operation.
    fn journal_block(
        &mut self,
        slot: usize,
        entry: RegionBlockInfo,
        payload: &[u8],
    ) -> Result<(), RegionError> {
        let old = self.header.blocks[slot];
        let start = self.sector_offset(self.sector_end);
        let count = entry.sector_count();
        let end = self.sector_offset(self.sector_end + count);
        let allocation = end - start;
        let slot_offset = self.slot_offset(slot);
        let block_offset = self.sector_offset(entry.sector_index());
        let sum = self
            .next_block_sum(slot, payload)
            .map(|sum| (self.block_sum_offset(slot), sum));
        // Where the file keeps block sums, the journal carries the sum the
        // slot is under now: the one the block goes back to with a rollback.
        let former = self.header.sums.get(slot).copied();
        let footer_size = self.journal_footer_size();
        let file = opened(&mut self.file, "journal_block")?;
        let length = file.len().map_err(io)?;
        // A failed append or a legacy writer may have left unreferenced bytes.
        if length > start {
            file.set_len(start).map_err(io)?;
        }
        let mut backup = Vec::new();
        if old.is_present() {
            backup.resize(allocation as usize, 0);
            // The final sector of older files may omit its padding.
            let used = length.saturating_sub(block_offset).min(allocation) as usize;
            file.seek(block_offset).map_err(io)?;
            read_exact(file, &mut backup[..used]).map_err(io)?;
        }
        // Reserve a zeroed footer before writing any user data. Otherwise
        // a short write can leave a footer-shaped sequence from metadata at
        // EOF and make the next open roll back an unrelated committed slot.
        file.set_len(end + footer_size as u64).map_err(io)?;
        file.seek(start).map_err(io)?;
        if old.is_present() {
            file.write(&backup).map_err(io)?;
        } else {
            write_payload(file, payload, allocation).map_err(io)?;
        }
        file.write(&journal_footer(slot, old, count, former, &backup))
            .map_err(io)?;
        file.flush().map_err(io)?;
        self.pending = Some(slot);
        // The block goes under its sum where the file keeps one. An overwrite
        // writes the block and then the sum: until both are written, the
        // journal answers for the old block under the old sum. An append
        // writes the sum and then the slot: a slot found present was written
        // with its sum already.
        let commit = if old.is_present() {
            file.seek(block_offset)
                .and_then(|()| write_payload(file, payload, allocation))
                .and_then(|()| write_block_sum(file, sum))
        } else {
            write_block_sum(file, sum)
                .and_then(|()| file.seek(slot_offset))
                .and_then(|()| file.write(&entry.data.to_le_bytes()))
        }
        .and_then(|()| file.flush())
        .and_then(|()| file.set_len(if old.is_present() { start } else { end }));
        if let Err(failure) = commit {
            // Leave the journal available if the device still refuses writes.
            // Reads can still use it, and the next flush or save will retry.
            let _ = self.rollback();
            return Err(io(failure));
        }
        self.pending = None;
        self.header.blocks[slot] = entry;
        self.header.lost.retain(|&lost| lost != slot);
        if let (Some(kept), Some((_, sum))) = (self.header.sums.get_mut(slot), sum) {
            *kept = sum;
        }
        if !old.is_present() {
            self.sector_end += count;
        }
        Ok(())
    }

    /// Build the complete next layout separately. Never shift live sectors:
    /// failing to grow a block must leave its neighbours at their old offsets.
    fn resize_block(
        &mut self,
        slot: usize,
        entry: RegionBlockInfo,
        payload: &[u8],
    ) -> Result<(), RegionError> {
        let old = &self.header.blocks;
        // A sparse file can have one block near the 24-bit sector limit.
        // Pack only occupied ranges, never materializing holes in the copy.
        let mut order: Vec<_> = (0..old.len()).filter(|&i| old[i].is_present()).collect();
        order.sort_unstable_by_key(|&i| old[i].sector_index());
        let mut blocks = old.clone();
        let mut split = 0;
        let mut next = 0;
        for (ordinal, &i) in order.iter().enumerate() {
            let count = if i == slot {
                split = ordinal;
                entry.sector_count()
            } else {
                old[i].sector_count()
            };
            blocks[i] = RegionBlockInfo::try_new(next, count)
                .map_err(|e| RegionError::BadHeader(e.to_string()))?;
            next += count;
        }
        // The block keeps its slot in the copy, under the sum of its new bytes.
        let mut sums = self.header.sums.clone();
        if let Some(sum) = sums.get_mut(slot) {
            *sum = crc32c(payload);
        }
        let header = self.header_bytes(&blocks, &sums)?;
        let data = self.blocks_begin_offset;
        let sector = u64::from(self.header.format.sector_size);
        let file = opened(&mut self.file, "resize_block")?;
        file.replace_contents(|source, target| {
            target.write(&header)?;
            let length = source.len()?;
            let mut scratch = vec![0; 64 * 1024];
            // Batch neighbouring blocks into a single sequential copy.
            let mut copy = |dst: &mut F, slots: &[usize]| -> std::io::Result<()> {
                let mut entries = slots.iter().map(|&i| old[i]).peekable();
                while let Some(first) = entries.next() {
                    let start = data + u64::from(first.sector_index()) * sector;
                    let mut end = first.sector_index() + first.sector_count();
                    while let Some(next) = entries.next_if(|bi| bi.sector_index() == end) {
                        end += next.sector_count();
                    }
                    // Older writers may omit final sector padding.
                    let limit = (data + u64::from(end) * sector).min(length);
                    let size = limit
                        .checked_sub(start)
                        .ok_or(std::io::ErrorKind::UnexpectedEof)?;
                    copy_range(source, dst, start, size, &mut scratch)?;
                }
                Ok(())
            };
            copy(target, &order[..split])?;
            write_payload(target, payload, u64::from(entry.sector_count()) * sector)?;
            copy(target, &order[split + 1..])?;
            target.flush()
        })
        .map_err(io)?;
        self.header.blocks = blocks;
        self.header.sums = sums;
        self.header.lost.retain(|&lost| lost != slot);
        self.sector_end = next;
        Ok(())
    }

    /// Flush pending writes to the OS.
    pub fn flush(&mut self) -> Result<(), RegionError> {
        self.rollback()?;
        if let Some(f) = &mut self.file {
            f.flush().map_err(io)?;
        }
        Ok(())
    }

    /// Make the writes of the file durable as far as the file goes, and
    /// nothing else: what [`Self::flush`] does without the rollback of a
    /// save that stands unfinished, which is a write, for a handle of a
    /// process that does not write the world.
    pub fn sync(&mut self) -> Result<(), RegionError> {
        if let Some(f) = &mut self.file {
            f.flush().map_err(io)?;
        }
        Ok(())
    }

    /// Close the file (flushing first). No-op if already closed.
    pub fn close(&mut self) -> Result<(), RegionError> {
        self.flush()?;
        self.file.take();
        Ok(())
    }
}

impl RegionFile<StdVoxelFile> {
    /// Open an existing region file for read+write, or create it if
    /// `create_if_not_found` and it's missing.
    pub fn open(path: &Path, create_if_not_found: bool) -> Result<Self, RegionError> {
        Self::open_with_format(path, create_if_not_found, RegionFormat::default())
    }

    /// Open an existing region, or create a new one using `format`.
    ///
    /// Existing files always load their persisted format. The supplied format
    /// is used only when a missing file is created.
    pub fn open_with_format(
        path: &Path,
        create_if_not_found: bool,
        format: RegionFormat,
    ) -> Result<Self, RegionError> {
        Self::open_with_block_checksums(path, create_if_not_found, format, false)
    }

    /// [`Self::open_with_format`] under the switch of block checksums. On: a
    /// new file is of version 4, and a file of version 3 becomes one at its
    /// first save, in a single step or not at all. Off: a new file is of
    /// version 3, and a file of version 3 stays one. A file of version 4 is
    /// read and kept whichever way the switch is. Earlier builds and the C++
    /// module read no file of version 4.
    pub fn open_with_block_checksums(
        path: &Path,
        create_if_not_found: bool,
        format: RegionFormat,
        block_checksums: bool,
    ) -> Result<Self, RegionError> {
        let mut rf = Self::with_format(format)?;
        rf.block_checksums = block_checksums;
        match StdVoxelFile::open_rw(path) {
            Ok(file) => {
                rf.file = Some(file);
                rf.load_header()?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && create_if_not_found => {
                let bytes = rf.new_file_header()?;
                rf.file = Some(StdVoxelFile::publish(path, |file| file.write(&bytes)).map_err(io)?);
            }
            Err(error) => return Err(io(error)),
        }
        Ok(rf)
    }
}

// No writes on Drop. The stream registry may already be opening a new
// handle when the last shared reader is destroyed. An explicit flush,
// close or subsequent save can finish a pending rollback under ownership.

// ---------------------------------------------------------------------------
// helpers
// ---------------------------------------------------------------------------

const JOURNAL_MAGIC: &[u8; 16] = b"RivenVXRUndo0001";
/// The magic of the journal of a file of version 4, which ends with the sum
/// the slot was under before its block was journaled.
const SUMMED_JOURNAL_MAGIC: &[u8; 16] = b"RivenVXRSum00001";
const FOOTER_SIZE: usize = 32;

fn journal_magic(summed: bool) -> &'static [u8; 16] {
    if summed {
        SUMMED_JOURNAL_MAGIC
    } else {
        JOURNAL_MAGIC
    }
}

/// The bytes of the journal footer of a file that keeps block sums
/// (`summed`), or of one that keeps none.
fn journal_footer_size(summed: bool) -> usize {
    if summed {
        FOOTER_SIZE + BLOCK_CHECKSUM_SIZE
    } else {
        FOOTER_SIZE
    }
}

/// Bind the rollback address to its original bytes. Appends have no backup:
/// their only undo operation is to clear the previously empty LUT cell.
/// Where the file keeps block sums, `former` is the sum the slot was under,
/// which the footer carries before its hash.
fn journal_footer(
    slot: usize,
    old: RegionBlockInfo,
    count: u32,
    former: Option<u32>,
    backup: &[u8],
) -> Vec<u8> {
    let mut bytes = vec![0; journal_footer_size(former.is_some())];
    bytes[..16].copy_from_slice(journal_magic(former.is_some()));
    bytes[16..20].copy_from_slice(&(slot as u32).to_le_bytes());
    bytes[20..24].copy_from_slice(&old.data.to_le_bytes());
    bytes[24..28].copy_from_slice(&count.to_le_bytes());
    // The hash takes the words of the footer and the backup, and ends it.
    let hashed = journal_footer_size(former.is_some()) - BLOCK_CHECKSUM_SIZE;
    if let Some(former) = former {
        bytes[28..32].copy_from_slice(&former.to_le_bytes());
    }
    let hash = bytes[..hashed]
        .iter()
        .chain(backup)
        .fold(0x811c9dc5u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(0x01000193)
        });
    bytes[hashed..].copy_from_slice(&hash.to_le_bytes());
    bytes
}

/// The file of a handle that opened one, or the error of one that did not.
/// Takes the file alone, so that the rest of the handle stays borrowable
/// while the file is.
fn opened<'a, F>(file: &'a mut Option<F>, operation: &str) -> Result<&'a mut F, RegionError> {
    file.as_mut()
        .ok_or_else(|| RegionError::Io(format!("{operation}: file not open")))
}

fn read_exact(file: &mut impl VoxelFile, bytes: &mut [u8]) -> std::io::Result<()> {
    if file.read(bytes)? != bytes.len() {
        return Err(std::io::ErrorKind::UnexpectedEof.into());
    }
    Ok(())
}

/// Write a block's sum where the file keeps one. `None` is a file of version
/// 3, which keeps none: nothing is written, and no seek is made.
fn write_block_sum(file: &mut impl VoxelFile, sum: Option<(u64, u32)>) -> std::io::Result<()> {
    if let Some((at, sum)) = sum {
        file.seek(at)?;
        file.write(&sum.to_le_bytes())?;
    }
    Ok(())
}

/// The sum of the block a slot holds, the CRC-32C of its payload bytes from
/// after the length it announces to the end of what it announces: the block
/// that begins at `start`, read through `file` in pieces through `scratch`,
/// in a file that holds the block up to `limit`. `None` where the slot holds
/// no length, or less than the length announces.
fn block_sum_from(
    file: &mut impl VoxelFile,
    start: u64,
    limit: u64,
    scratch: &mut [u8],
) -> std::io::Result<Option<u32>> {
    let mut size_buf = [0u8; 4];
    file.seek(start)?;
    if file.read(&mut size_buf)? != size_buf.len() {
        return Ok(None);
    }
    let payload = u64::from(u32::from_le_bytes(size_buf));
    if start.checked_add(4 + payload).is_none_or(|end| end > limit) {
        return Ok(None);
    }
    let mut sum = Crc32c::new();
    let mut left = payload;
    while left > 0 {
        let size = left.min(scratch.len() as u64) as usize;
        read_exact(file, &mut scratch[..size])?;
        sum.update(&scratch[..size]);
        left -= size as u64;
    }
    Ok(Some(sum.finish()))
}

fn write_payload(
    file: &mut impl VoxelFile,
    payload: &[u8],
    allocation: u64,
) -> std::io::Result<()> {
    file.write(&(payload.len() as u32).to_le_bytes())?;
    file.write(payload)?;
    let padding = allocation as usize - 4 - payload.len();
    if padding != 0 {
        file.write(&vec![0; padding])?;
    }
    Ok(())
}

fn copy_range(
    file: &mut impl VoxelFile,
    target: &mut impl VoxelFile,
    start: u64,
    mut len: u64,
    scratch: &mut [u8],
) -> std::io::Result<()> {
    if len == 0 {
        return Ok(());
    }
    file.seek(start)?;
    while len > 0 {
        let size = len.min(scratch.len() as u64) as usize;
        read_exact(file, &mut scratch[..size])?;
        target.write(&scratch[..size])?;
        len -= size as u64;
    }
    Ok(())
}

/// Preserve filesystem absence separately from other I/O failures.
fn io(e: std::io::Error) -> RegionError {
    if e.kind() == std::io::ErrorKind::NotFound {
        RegionError::NotFound(e.to_string())
    } else {
        RegionError::Io(e.to_string())
    }
}

/// The error of a read of the block at `position` whose entry in the block
/// table was lost ([`RegionFile::find_lost_entries`]).
fn lost_entry(position: Vector3i) -> RegionError {
    let Vector3i { x, y, z } = position;
    RegionError::BadHeader(format!("block table entry of ({x}, {y}, {z}) is lost"))
}

/// Read what follows the format block in a file of version 4: the palette
/// its flag announces, then the sum of the header, which must be the CRC-32C
/// of the bytes from `version` to the end of that palette. Answers the
/// palette where the file has one.
fn prove_header(
    file: &mut impl VoxelFile,
    version: u8,
    fixed: &[u8; FIXED_HEADER_DATA_SIZE],
) -> Result<Option<[u8; PALETTE_SIZE_IN_BYTES]>, RegionError> {
    let mut sum = Crc32c::new();
    sum.update(&[version]);
    sum.update(fixed);
    // A flag that announces neither is summed as no palette: the sum of a
    // damaged flag then does not match, and says so before it is read.
    let palette = if fixed[FIXED_HEADER_DATA_SIZE - 1] == 0xff {
        let mut bytes = [0u8; PALETTE_SIZE_IN_BYTES];
        if file.read(&mut bytes).map_err(io)? != bytes.len() {
            return Err(RegionError::BadHeader("truncated palette".into()));
        }
        sum.update(&bytes);
        Some(bytes)
    } else {
        None
    };
    let mut stored = [0u8; HEADER_CHECKSUM_SIZE];
    if file.read(&mut stored).map_err(io)? != stored.len() {
        return Err(RegionError::BadHeader("truncated header checksum".into()));
    }
    if u32::from_le_bytes(stored) != sum.finish() {
        return Err(RegionError::Checksum {
            part: ChecksumPart::Header,
            position: Vector3i::zero(),
        });
    }
    Ok(palette)
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::io::voxel_file::test_support::MemoryFile;
    use crate::storage::voxel_buffer::{Allocator, MAX_CHANNELS};
    use crate::storage::ChannelDepth;

    /// The sum of the block a slot holds in `bytes`: the CRC-32C of the bytes
    /// from after the length it announces to the end of what it announces.
    /// `None` where `image` holds no such bytes: a sector of the format may be
    /// shorter than a length, and a length may name more than the slot holds.
    fn image_sum(image: &[u8]) -> Option<u32> {
        let size = u32::from_le_bytes(*image.first_chunk::<4>()?) as usize;
        let end = size.checked_add(4)?;
        Some(crc32c(image.get(4..end)?))
    }

    /// Build a small region (2×2×2 blocks of 2³ voxels) for tests. Channel
    /// depths match `VoxelBuffer`'s defaults so `verify_block` passes on
    /// freshly-created buffers (Type=Bit16, Sdf=Bit16, rest=Bit8).
    fn small_format() -> RegionFormat {
        let mut depths = [ChannelDepth::Bit8; MAX_CHANNELS];
        depths[0] = ChannelDepth::Bit16; // Type
        depths[1] = ChannelDepth::Bit16; // Sdf
        depths[3] = ChannelDepth::Bit16; // Indices
        depths[4] = ChannelDepth::Bit16; // Weights
        RegionFormat {
            block_size_po2: 1, // 2³ blocks
            region_size: Vector3i::new(2, 2, 2),
            channel_depths: depths,
            sector_size: 64,
            palette: None,
        }
    }

    /// Open a region backed by an in-memory file (freshly created).
    fn open_memory(format: RegionFormat) -> RegionFile<MemoryFile> {
        let mut rf = RegionFile::<MemoryFile>::with_format(format).unwrap();
        rf.file = Some(MemoryFile::new());
        rf.blocks_begin_offset = rf.header.format.header_size_v3() as u64;
        rf.save_header().unwrap();
        rf
    }

    struct HeaderWriteCountingFile {
        data: Vec<u8>,
        pos: u64,
        header_len: u64,
        header_write_count: usize,
    }

    impl HeaderWriteCountingFile {
        fn new(header_len: u64) -> Self {
            Self {
                data: Vec::new(),
                pos: 0,
                header_len,
                header_write_count: 0,
            }
        }

        fn header_write_count(&self) -> usize {
            self.header_write_count
        }
    }

    impl VoxelFile for HeaderWriteCountingFile {
        fn seek(&mut self, pos: u64) -> std::io::Result<()> {
            self.pos = pos;
            Ok(())
        }

        fn position(&mut self) -> std::io::Result<u64> {
            Ok(self.pos)
        }

        fn len(&self) -> std::io::Result<u64> {
            Ok(self.data.len() as u64)
        }

        fn read(&mut self, dst: &mut [u8]) -> std::io::Result<usize> {
            let avail = self.data.len().saturating_sub(self.pos as usize);
            let n = avail.min(dst.len());
            dst[..n].copy_from_slice(&self.data[self.pos as usize..self.pos as usize + n]);
            self.pos += n as u64;
            Ok(n)
        }

        fn write(&mut self, src: &[u8]) -> std::io::Result<()> {
            let start = self.pos;
            let end = start + src.len() as u64;
            if start < self.header_len && end > 0 {
                self.header_write_count += 1;
            }

            let end = end as usize;
            if end > self.data.len() {
                self.data.resize(end, 0);
            }
            self.data[self.pos as usize..end].copy_from_slice(src);
            self.pos = end as u64;
            Ok(())
        }

        fn set_len(&mut self, len: u64) -> std::io::Result<()> {
            self.data.resize(len as usize, 0);
            Ok(())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// A small voxel buffer matching the test format (2³, 8-bit channels).
    fn sample_block(value: u8) -> VoxelBuffer {
        let mut b = VoxelBuffer::with_size(Vector3i::new(2, 2, 2));
        b.fill(value as u64, 0);
        b
    }

    /// Refuse all mutations from a chosen point onward, including attempts
    /// to roll back. A failed write can already have changed its first byte.
    struct FaultFile {
        inner: MemoryFile,
        remaining: std::rc::Rc<std::cell::Cell<usize>>,
        short_write: usize,
    }

    impl FaultFile {
        fn checkpoint(&self) -> std::io::Result<()> {
            let left = self.remaining.get();
            if left == 0 {
                return Err(std::io::ErrorKind::FileTooLarge.into());
            }
            self.remaining.set(left - 1);
            Ok(())
        }
    }

    impl VoxelFile for FaultFile {
        fn seek(&mut self, pos: u64) -> std::io::Result<()> {
            self.inner.seek(pos)
        }
        fn position(&mut self) -> std::io::Result<u64> {
            self.inner.position()
        }
        fn len(&self) -> std::io::Result<u64> {
            self.inner.len()
        }
        fn read(&mut self, dst: &mut [u8]) -> std::io::Result<usize> {
            self.inner.read(dst)
        }
        fn write(&mut self, src: &[u8]) -> std::io::Result<()> {
            if let Err(e) = self.checkpoint() {
                self.inner.write(&src[..self.short_write.min(src.len())])?;
                return Err(e);
            }
            self.inner.write(src)
        }
        fn set_len(&mut self, len: u64) -> std::io::Result<()> {
            self.checkpoint()?;
            self.inner.set_len(len)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.checkpoint()
        }
        fn replace_contents(
            &mut self,
            build: impl FnOnce(&mut Self, &mut Self) -> std::io::Result<()>,
        ) -> std::io::Result<()> {
            let mut staged = Self {
                inner: MemoryFile::new(),
                remaining: self.remaining.clone(),
                short_write: self.short_write,
            };
            build(self, &mut staged)?;
            self.checkpoint()?;
            *self = staged;
            Ok(())
        }
    }

    fn reopen(bytes: &[u8]) -> RegionFile<MemoryFile> {
        let mut file = RegionFile::with_format(small_format()).unwrap();
        file.file = Some(MemoryFile::with_data(bytes.to_vec()));
        file.load_header().unwrap();
        file
    }

    /// Where the format block begins in a file, after the magic and version.
    const FORMAT_BLOCK: usize = MAGIC_AND_VERSION_SIZE;
    /// Where the palette begins, after the format block that announces it.
    const PALETTE_BLOCK: usize = MAGIC_AND_VERSION_SIZE + FIXED_HEADER_DATA_SIZE;
    /// Where the sum of a version 4 file begins, right after its palette.
    const HEADER_SUM: usize = PALETTE_BLOCK + PALETTE_SIZE_IN_BYTES;
    /// The slots of the small region.
    const SLOTS: usize = 8;
    /// Where the header before the table of block sums ends in the file
    /// `bytes`: the format block, the palette its flag announces, and the sum
    /// of the header. The table of block sums begins there, and the block
    /// table after it.
    fn before_block_sums(bytes: &[u8]) -> usize {
        let palette = bytes[FORMAT_BLOCK + FIXED_HEADER_DATA_SIZE - 1] == 0xff;
        FORMAT_BLOCK
            + FIXED_HEADER_DATA_SIZE
            + if palette { PALETTE_SIZE_IN_BYTES } else { 0 }
            + HEADER_CHECKSUM_SIZE
    }
    /// What version 4 keeps in a file before its block table, and version 3
    /// does not: the sum of the header and a sum per slot.
    const V4_BEFORE_TABLE: usize = HEADER_CHECKSUM_SIZE + SLOTS * BLOCK_CHECKSUM_SIZE;

    /// What a header of version 4 answers when its sum does not match.
    fn header_damage() -> RegionError {
        RegionError::Checksum {
            part: ChecksumPart::Header,
            position: Vector3i::zero(),
        }
    }

    /// The table of block sums as the file `bytes` of the small region keeps it.
    fn block_sums(bytes: &[u8]) -> Vec<u32> {
        let at = before_block_sums(bytes);
        bytes[at..at + SLOTS * BLOCK_CHECKSUM_SIZE]
            .chunks_exact(4)
            .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    /// What the table of block sums of `region` holds: the sum of the
    /// payload of each block where its sector lies, and zero for an empty slot.
    fn sums_of_blocks(region: &RegionFile<MemoryFile>) -> Vec<u32> {
        let bytes = region.file.as_ref().unwrap().data();
        region
            .header
            .blocks
            .iter()
            .map(|bi| {
                if bi.is_present() {
                    let at = region.sector_offset(bi.sector_index()) as usize;
                    image_sum(&bytes[at..]).unwrap()
                } else {
                    0
                }
            })
            .collect()
    }

    /// A handle on the given bytes whose header is not read yet.
    fn on(bytes: Vec<u8>) -> RegionFile<MemoryFile> {
        let mut file = RegionFile::with_format(small_format()).unwrap();
        file.file = Some(MemoryFile::with_data(bytes));
        file
    }

    /// The file `v3` holds, written as version 4 keeps the same blocks:
    /// version 4, after the palette the CRC-32C of the bytes from the
    /// version to there, then one sum per slot, of the payload bytes of the
    /// block in it and zero where it is empty. The table and the blocks
    /// follow as they were.
    fn as_version_4(v3: &RegionFile<MemoryFile>) -> Vec<u8> {
        let bytes = v3.file.as_ref().unwrap().data();
        let table = v3.slot_offset(0) as usize;
        let mut proven = vec![FORMAT_VERSION_CHECKSUMMED];
        proven.extend_from_slice(&bytes[MAGIC_AND_VERSION_SIZE..table]);
        let mut written = Vec::with_capacity(
            bytes.len() + HEADER_CHECKSUM_SIZE + v3.header.blocks.len() * BLOCK_CHECKSUM_SIZE,
        );
        written.extend_from_slice(MAGIC);
        written.extend_from_slice(&proven);
        written.extend_from_slice(&crc32c(&proven).to_le_bytes());
        for sum in sums_of_blocks(v3) {
            written.extend_from_slice(&sum.to_le_bytes());
        }
        written.extend_from_slice(&bytes[table..]);
        written
    }

    /// The format of the small region, with or without a palette.
    fn small_format_with(palette: bool) -> RegionFormat {
        RegionFormat {
            palette: palette.then(|| [Color8::new(0x11, 0x22, 0x33, 0x44); 256]),
            ..small_format()
        }
    }

    /// The small region of `format` with the given values in its first
    /// slots, and its file as version 4.
    fn version_4(format: RegionFormat, values: &[u8]) -> Vec<u8> {
        let mut v3 = open_memory(format);
        for (i, &v) in values.iter().enumerate() {
            v3.save_block(
                v3.block_position_from_index(i as u32),
                &sample_block(v),
                compressed_data::Compression::None,
            )
            .unwrap();
        }
        as_version_4(&v3)
    }

    fn value<F: VoxelFile>(region: &mut RegionFile<F>, slot: u32) -> Option<u64> {
        let mut block = VoxelBuffer::new(Allocator::Default);
        let pos = region.block_position_from_index(slot);
        match region.load_block(pos, &mut block) {
            Ok(()) => Some(block.get_voxel(0, 0, 0, 0)),
            Err(RegionError::BlockNotFound) => None,
            Err(e) => panic!("slot {slot}: {e}"),
        }
    }

    /// Whether every block the file `bytes` holds is under its sum in its
    /// table. A slot left empty by an append that stopped after its sum and
    /// before the table may keep the bytes of that sum: they are of no block.
    fn blocks_are_under_their_sums(bytes: &[u8]) -> bool {
        let region = reopen(bytes);
        let blocks = sums_of_blocks(&region);
        let table = block_sums(bytes);
        region
            .header
            .blocks
            .iter()
            .zip(blocks.iter().zip(&table))
            .all(|(bi, (block, sum))| !bi.is_present() || block == sum)
    }

    fn sized_block(v: u8, large: bool) -> VoxelBuffer {
        let mut block = sample_block(v);
        if large {
            block.set_block_metadata(crate::storage::MetadataValue::Text("x".repeat(600)));
        }
        block
    }

    /// What a handle reads at `slot`: the value of its block, `None` where
    /// the slot is empty, or the error of the read.
    fn read<F: VoxelFile>(
        region: &mut RegionFile<F>,
        slot: u32,
    ) -> Result<Option<u64>, RegionError> {
        let mut block = VoxelBuffer::new(Allocator::Default);
        match region.load_block(region.block_position_from_index(slot), &mut block) {
            Ok(()) => Ok(Some(block.get_voxel(0, 0, 0, 0))),
            Err(RegionError::BlockNotFound) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// A new file in memory, as a handle that makes block checksums writes
    /// it, or as one that makes none does.
    fn open_new_memory(format: RegionFormat, block_checksums: bool) -> RegionFile<MemoryFile> {
        let mut rf = RegionFile::<MemoryFile>::with_format(format).unwrap();
        rf.set_block_checksums(block_checksums);
        let header = rf.new_file_header().unwrap();
        rf.file = Some(MemoryFile::with_data(header));
        rf
    }

    /// The blocks of `version_3_bytes`, by slot: the four it holds, and what
    /// a read of the others answers.
    const OLD_BLOCKS: [(u32, u8); 4] = [(0, 42), (1, 93), (4, 45), (5, 46)];
    const EMPTY_SLOTS: [u32; 4] = [2, 3, 6, 7];

    /// A file of version 3 as earlier builds left it, with a palette where
    /// `palette` is set: a block saved over a larger one in slot 1, one saved
    /// in LZ4 in slot 5, and four slots empty.
    fn version_3_bytes(palette: bool) -> Vec<u8> {
        let mut v3 = open_memory(small_format_with(palette));
        let plain = compressed_data::Compression::None;
        v3.save_block(v3.block_position_from_index(0), &sample_block(42), plain)
            .unwrap();
        // Larger than the block that replaces it: the file is packed again.
        v3.save_block(
            v3.block_position_from_index(1),
            &sized_block(43, true),
            plain,
        )
        .unwrap();
        v3.save_block(v3.block_position_from_index(1), &sample_block(93), plain)
            .unwrap();
        v3.save_block(v3.block_position_from_index(4), &sample_block(45), plain)
            .unwrap();
        v3.save_block(
            v3.block_position_from_index(5),
            &sample_block(46),
            compressed_data::Compression::Lz4,
        )
        .unwrap();
        let bytes = v3.file.as_ref().unwrap().data().to_vec();
        v3.close().unwrap();
        bytes
    }

    /// A path under the temporary ones of the system, for a file of a test.
    fn temp_path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("riven-{name}-{}.vxr", std::process::id()))
    }

    #[test]
    fn failed_commits_keep_the_old_blocks_live_and_on_reopen() {
        let codec = compressed_data::Compression::None;
        // A middle block exercises both sides of the streaming copy.
        for (original, large) in [
            (None, false),
            (Some(false), false),
            (Some(false), true),
            (Some(true), false),
        ] {
            let mut initial = open_memory(small_format());
            for (i, size) in [Some(false), original, Some(false)].into_iter().enumerate() {
                if let Some(size) = size {
                    initial
                        .save_block(
                            initial.block_position_from_index(i as u32),
                            &sized_block(42 + i as u8, size),
                            codec,
                        )
                        .unwrap();
                }
            }
            let bytes = initial.file.as_ref().unwrap().data();
            let pos = initial.block_position_from_index(1);
            let block = sized_block(90, large);
            let mut completed = false;
            for step in 0..32 {
                let mut live = RegionFile::with_format(small_format()).unwrap();
                live.file = Some(FaultFile {
                    inner: MemoryFile::with_data(bytes.to_vec()),
                    remaining: std::rc::Rc::new(std::cell::Cell::new(step)),
                    short_write: 1,
                });
                live.load_header().unwrap();
                let result = live.save_block(pos, &block, codec);
                if live.pending.is_some() {
                    assert!(live.flush().is_err());
                }
                let mut restarted = reopen(live.file.as_ref().unwrap().inner.data());
                let expected = if result.is_ok() {
                    Some(90)
                } else {
                    original.map(|_| 43)
                };
                for (i, v) in [Some(42), expected, Some(44)].into_iter().enumerate() {
                    assert_eq!(value(&mut live, i as u32), v, "live after step {step}");
                    assert_eq!(
                        value(&mut restarted, i as u32),
                        v,
                        "restart after step {step}"
                    );
                }
                live.file.as_ref().unwrap().remaining.set(usize::MAX);
                if result.is_ok() {
                    assert!(step >= 5);
                    completed = true;
                    break;
                }
                // Retry using both handles after the device accepts writes.
                live.save_block(pos, &block, codec).unwrap();
                restarted.save_block(pos, &block, codec).unwrap();
                let mut again = reopen(live.file.as_ref().unwrap().inner.data());
                for (i, v) in [42, 90, 44].into_iter().enumerate() {
                    assert_eq!(value(&mut again, i as u32), Some(v));
                    assert_eq!(value(&mut restarted, i as u32), Some(v));
                }
            }
            assert!(completed);
        }
    }

    #[test]
    fn interrupted_append_never_interprets_metadata_as_a_journal() {
        let mut initial = open_memory(small_format());
        let codec = compressed_data::Compression::None;
        for i in 0..2 {
            initial
                .save_block(
                    initial.block_position_from_index(i),
                    &sample_block(42 + i as u8),
                    codec,
                )
                .unwrap();
        }
        let bytes = initial.file.as_ref().unwrap().data();
        let footer = journal_footer(0, RegionBlockInfo::EMPTY, 1, None, &[]);
        let mut metadata = vec![0; 23];
        metadata.extend_from_slice(&footer);
        metadata.extend([0; 16]);
        let mut block = sample_block(44);
        block.set_block_metadata(crate::storage::MetadataValue::Bytes(metadata));
        let mut encoded = Vec::new();
        block_serializer::serialize_and_compress(&block, &mut encoded, codec).unwrap();
        // The size prefix and 60 bytes of payload put this metadata at
        // a potential footer boundary after one extra sector.
        assert_eq!(&encoded[60..92], &footer[..]);
        let mut interrupted = false;
        for step in 0..5 {
            let mut live = RegionFile::with_format(small_format()).unwrap();
            live.file = Some(FaultFile {
                inner: MemoryFile::with_data(bytes.to_vec()),
                remaining: std::rc::Rc::new(std::cell::Cell::new(step)),
                short_write: 92,
            });
            live.load_header().unwrap();
            let result = live.save_block(live.block_position_from_index(2), &block, codec);
            let raw = live.file.as_ref().unwrap().inner.data();
            interrupted |=
                result.is_err() && raw.get(bytes.len() + 64..bytes.len() + 96) == Some(&footer[..]);
            let mut restarted = reopen(raw);
            assert_eq!(value(&mut restarted, 0), Some(42));
            assert_eq!(value(&mut restarted, 1), Some(43));
            assert_eq!(value(&mut restarted, 2), result.is_ok().then_some(44));
        }
        assert!(interrupted);
    }

    #[test]
    fn dropping_a_reader_leaves_recovery_to_the_next_writer() {
        let path = std::env::temp_dir().join(format!("riven-staged-{}.vxr", std::process::id()));
        let mut initial = open_memory(small_format());
        initial
            .save_block(
                Vector3i::zero(),
                &sample_block(42),
                compressed_data::Compression::None,
            )
            .unwrap();
        let mut staged = initial.file.as_ref().unwrap().data().to_vec();
        staged.extend(journal_footer(0, RegionBlockInfo::EMPTY, 1, None, &[]));
        std::fs::write(&path, &staged).unwrap();
        let mut reader = RegionFile::open(&path, false).unwrap();
        assert_eq!(value(&mut reader, 0), None);
        drop(reader);
        assert_eq!(std::fs::read(&path).unwrap(), staged);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn journal_bytes_inside_sector_padding_do_not_hide_a_saved_block() {
        let mut format = small_format();
        format.sector_size = 512;
        let mut file = open_memory(format);
        file.save_block(
            Vector3i::zero(),
            &sample_block(41),
            compressed_data::Compression::None,
        )
        .unwrap();
        let mut bytes = file.file.as_ref().unwrap().data().to_vec();
        let offset = bytes.len() - FOOTER_SIZE;
        bytes[offset..].copy_from_slice(&journal_footer(0, RegionBlockInfo::EMPTY, 1, None, &[]));
        let mut loaded = reopen(&bytes);
        assert!(loaded.pending.is_none());
        assert_eq!(value(&mut loaded, 0), Some(41));
        loaded.flush().unwrap();
        assert_eq!(loaded.file.as_ref().unwrap().data(), bytes);
    }

    #[test]
    fn append_after_a_gap_never_reuses_an_occupied_sector() {
        let mut initial = open_memory(small_format());
        let codec = compressed_data::Compression::None;
        initial
            .save_block(Vector3i::zero(), &sample_block(42), codec)
            .unwrap();
        let mut bytes = initial.file.as_ref().unwrap().data().to_vec();
        let lut = initial.slot_offset(0) as usize;
        bytes[lut..lut + 4].copy_from_slice(&RegionBlockInfo::new(1, 1).data.to_le_bytes());
        let start = initial.blocks_begin_offset as usize;
        bytes.splice(start..start, [0; 64]);
        let mut file = reopen(&bytes);
        let pos = file.block_position_from_index(1);
        file.save_block(pos, &sample_block(43), codec).unwrap();
        let mut again = reopen(file.file.as_ref().unwrap().data());
        assert_eq!(value(&mut again, 0), Some(42));
        assert_eq!(value(&mut again, 1), Some(43));
        // Resizing compacts holes while preserving all unrelated blocks.
        again
            .save_block(pos, &sized_block(44, true), codec)
            .unwrap();
        assert_eq!(again.header.blocks[0].sector_index(), 0);
        assert_eq!(value(&mut again, 0), Some(42));
        assert_eq!(value(&mut again, 1), Some(44));
    }

    #[test]
    fn staged_append_stays_hidden_until_the_trailer_is_removed() {
        let mut live = open_memory(small_format());
        let codec = compressed_data::Compression::None;
        for i in 0..2 {
            live.save_block(
                live.block_position_from_index(i),
                &sample_block(42 + i as u8),
                codec,
            )
            .unwrap();
        }
        let mut bytes = live.file.as_ref().unwrap().data().to_vec();
        bytes.extend(journal_footer(1, RegionBlockInfo::EMPTY, 1, None, &[]));
        let mut recovered = reopen(&bytes);
        assert_eq!(value(&mut recovered, 0), Some(42));
        assert_eq!(value(&mut recovered, 1), None);
        recovered.flush().unwrap();
        let mut restarted = reopen(recovered.file.as_ref().unwrap().data());
        assert_eq!(value(&mut restarted, 0), Some(42));
        assert_eq!(value(&mut restarted, 1), None);
    }

    #[test]
    fn filesystem_resize_publishes_the_new_handle_and_preserves_its_neighbours() {
        let path = std::env::temp_dir().join(format!("riven-resize-{}.vxr", std::process::id()));
        let mut live = RegionFile::open_with_format(&path, true, small_format()).unwrap();
        for (i, v) in [42, 43, 44].into_iter().enumerate() {
            live.save_block(
                live.block_position_from_index(i as u32),
                &sample_block(v),
                compressed_data::Compression::None,
            )
            .unwrap();
        }
        for (v, large) in [(45, true), (46, true), (47, false), (48, false)] {
            live.save_block(
                live.block_position_from_index(1),
                &sized_block(v, large),
                compressed_data::Compression::None,
            )
            .unwrap();
            let mut disk = RegionFile::open(&path, false).unwrap();
            for (i, x) in [42, v, 44].into_iter().enumerate() {
                assert_eq!(value(&mut live, i as u32), Some(u64::from(x)));
                assert_eq!(value(&mut disk, i as u32), Some(u64::from(x)));
            }
        }
        live.close().unwrap();
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn open_creates_valid_header_in_memory() {
        let rf = open_memory(small_format());
        assert_eq!(rf.header_block_count(), 8); // 2×2×2
        assert!(rf.is_open());
        assert!(!rf.has_block(Vector3i::new(0, 0, 0)));
    }

    #[test]
    fn an_invalid_format_is_refused() {
        let invalid = RegionFormat {
            sector_size: 0,
            ..small_format()
        };
        assert!(!invalid.validate());
        assert!(matches!(
            RegionFile::<MemoryFile>::with_format(invalid),
            Err(RegionError::BadHeader(_))
        ));
    }

    #[test]
    fn the_default_handle_has_the_table_of_the_default_format() {
        let format = RegionFormat::default();
        assert!(format.validate());
        let rf = RegionFile::default();
        assert!(!rf.is_open());
        assert_eq!(rf.format(), &format);
        assert_eq!(
            rf.header_block_count(),
            format.block_count_checked().unwrap()
        );
        assert_eq!(rf.header_block_count(), DEFAULT_BLOCK_COUNT);
    }

    #[test]
    fn a_handle_whose_file_is_gone_answers_an_error() {
        // Not a state the public API reaches: `close` rolls back first. A
        // step that finds no file says so instead of panicking.
        let mut rf = open_memory(small_format());
        rf.save_block(
            Vector3i::zero(),
            &sample_block(1),
            compressed_data::Compression::None,
        )
        .unwrap();
        rf.file = None;
        rf.pending = Some(0);
        assert_eq!(
            rf.flush(),
            Err(RegionError::Io("rollback: file not open".into()))
        );
        assert_eq!(
            rf.load_header(),
            Err(RegionError::Io("load_header: file not open".into()))
        );
    }

    #[test]
    fn save_then_load_round_trips_block() {
        let mut rf = open_memory(small_format());
        let block = sample_block(42);
        rf.save_block(
            Vector3i::new(0, 0, 0),
            &block,
            compressed_data::Compression::None,
        )
        .unwrap();

        assert!(rf.has_block(Vector3i::new(0, 0, 0)));

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        loaded.create(Vector3i::new(2, 2, 2));
        rf.load_block(Vector3i::new(0, 0, 0), &mut loaded).unwrap();
        // Every voxel should be 42.
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    assert_eq!(loaded.get_voxel(x, y, z, 0), 42);
                }
            }
        }
    }

    #[test]
    fn save_then_load_round_trips_block_and_voxel_metadata() {
        let mut rf = open_memory(small_format());
        let mut block = sample_block(7);
        block.set_block_metadata(crate::storage::MetadataValue::Text("block".into()));
        block.set_voxel_metadata(
            Vector3i::new(1, 1, 1),
            crate::storage::MetadataValue::Int(-9),
        );
        rf.save_block(
            Vector3i::new(0, 0, 0),
            &block,
            compressed_data::Compression::None,
        )
        .unwrap();

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        rf.load_block(Vector3i::new(0, 0, 0), &mut loaded).unwrap();
        assert_eq!(
            *loaded.block_metadata(),
            crate::storage::MetadataValue::Text("block".into())
        );
        assert_eq!(
            loaded.voxel_metadata(Vector3i::new(1, 1, 1)),
            Some(&crate::storage::MetadataValue::Int(-9))
        );
        assert_eq!(loaded.get_voxel(1, 1, 1, 0), 7);
    }

    #[test]
    fn metadata_growing_a_block_beyond_one_sector_round_trips() {
        // With 64-byte sectors, a 600-character text entry forces the block
        // payload across several sectors; sector accounting must follow the
        // larger serialized size.
        let mut rf = open_memory(small_format());
        let position = Vector3i::new(1, 0, 0);
        let mut block = sample_block(3);
        block.set_voxel_metadata(
            Vector3i::new(0, 0, 0),
            crate::storage::MetadataValue::Text("s".repeat(600)),
        );
        rf.save_block(position, &block, compressed_data::Compression::None)
            .unwrap();

        let bi = rf.header.blocks[rf.block_index(position).unwrap()];
        assert!(
            bi.sector_count() > 1,
            "the metadata must push the payload past one sector"
        );

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        rf.load_block(position, &mut loaded).unwrap();
        assert_eq!(
            loaded.voxel_metadata(Vector3i::new(0, 0, 0)),
            Some(&crate::storage::MetadataValue::Text("s".repeat(600)))
        );
        assert_eq!(loaded.get_voxel(1, 1, 1, 0), 3);
    }

    #[test]
    fn load_block_rejects_payload_larger_than_sector_allocation() {
        let mut rf = open_memory(small_format());
        let position = Vector3i::new(0, 0, 0);
        rf.save_block(
            position,
            &sample_block(42),
            compressed_data::Compression::None,
        )
        .unwrap();

        let bi = rf.header.blocks[rf.block_index(position).unwrap()];
        let block_begin =
            rf.blocks_begin_offset + bi.sector_index() as u64 * rf.header.format.sector_size as u64;
        let declared_payload = bi.sector_count() * rf.header.format.sector_size;
        let file = rf.file.as_mut().expect("memory file is open");
        file.seek(block_begin).unwrap();
        file.write(&declared_payload.to_le_bytes()).unwrap();

        let mut loaded = VoxelBuffer::new(Allocator::Default);
        let err = rf
            .load_block_with_limits(position, &mut loaded, DecodeLimits::default())
            .unwrap_err();

        assert!(
            matches!(err, RegionError::BadHeader(message) if message.contains("exceeds sector allocation"))
        );
    }

    #[test]
    fn save_block_persists_header_immediately() {
        // REGION-2 parity: save_block now writes the header immediately (not
        // deferred to flush) for crash consistency.
        let format = small_format();
        let header_len = format.header_size_v3() as u64;
        let mut rf = RegionFile::<HeaderWriteCountingFile>::with_format(format).unwrap();
        rf.file = Some(HeaderWriteCountingFile::new(header_len));
        rf.blocks_begin_offset = rf.header.format.header_size_v3() as u64;
        rf.save_header().unwrap();

        let header_writes_after_create = rf.file.as_ref().unwrap().header_write_count();
        rf.save_block(
            Vector3i::new(0, 0, 0),
            &sample_block(42),
            compressed_data::Compression::None,
        )
        .unwrap();
        assert_eq!(
            rf.file.as_ref().unwrap().header_write_count(),
            header_writes_after_create + 1,
            "save_block should persist the header immediately (REGION-2 crash consistency)"
        );

        // flush should be a no-op for header (already clean).
        rf.flush().unwrap();
        assert_eq!(
            rf.file.as_ref().unwrap().header_write_count(),
            header_writes_after_create + 1,
            "flush should not re-write a clean header"
        );
    }

    #[test]
    fn load_nonexistent_block_returns_not_found() {
        let mut rf = open_memory(small_format());
        let mut buf = VoxelBuffer::new(Allocator::Default);
        buf.create(Vector3i::new(2, 2, 2));
        assert_eq!(
            rf.load_block(Vector3i::new(1, 1, 1), &mut buf),
            Err(RegionError::BlockNotFound)
        );
    }

    #[test]
    fn save_rejects_wrong_block_size() {
        let mut rf = open_memory(small_format());
        let wrong = VoxelBuffer::with_size(Vector3i::new(4, 4, 4)); // expected 2³
        assert_eq!(
            rf.save_block(
                Vector3i::new(0, 0, 0),
                &wrong,
                compressed_data::Compression::None
            ),
            Err(RegionError::BlockFormatMismatch)
        );
    }

    #[test]
    fn save_rejects_out_of_range_position() {
        let mut rf = open_memory(small_format());
        let block = sample_block(1);
        assert_eq!(
            rf.save_block(
                Vector3i::new(5, 0, 0),
                &block,
                compressed_data::Compression::None
            ),
            Err(RegionError::InvalidBlockPosition)
        );
    }

    #[test]
    fn load_rejects_out_of_range_position() {
        let mut rf = open_memory(small_format());
        let mut loaded = VoxelBuffer::new(Allocator::Default);
        loaded.create(Vector3i::new(2, 2, 2));
        for position in [Vector3i::new(5, 0, 0), Vector3i::new(-1, 0, 0)] {
            assert_eq!(
                rf.load_block(position, &mut loaded),
                Err(RegionError::InvalidBlockPosition)
            );
        }
    }

    #[test]
    fn is_valid_block_position_boundaries() {
        let rf = open_memory(small_format());
        assert!(rf.is_valid_block_position(Vector3i::new(0, 0, 0)));
        assert!(rf.is_valid_block_position(Vector3i::new(1, 1, 1)));
        assert!(!rf.is_valid_block_position(Vector3i::new(2, 0, 0)));
        assert!(!rf.is_valid_block_position(Vector3i::new(-1, 0, 0)));
    }

    #[test]
    fn block_position_from_index_inverts_zxy() {
        let rf = open_memory(small_format());
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    let pos = Vector3i::new(x, y, z);
                    let idx = rf.block_index(pos).unwrap() as u32;
                    assert_eq!(rf.block_position_from_index(idx), pos);
                }
            }
        }
    }

    #[test]
    fn overwrite_smaller_block_compacts_sectors() {
        let mut rf = open_memory(small_format());
        // First save: fill channel 0 with distinct values (non-uniform →
        // larger compressed payload).
        let mut big = VoxelBuffer::with_size(Vector3i::new(2, 2, 2));
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    big.set_voxel(((x * 4 + y * 2 + z) as u64) + 1, x, y, z, 0);
                }
            }
        }
        rf.save_block(
            Vector3i::new(0, 0, 0),
            &big,
            compressed_data::Compression::None,
        )
        .unwrap();
        let sectors_after_big = rf.sector_end;

        // Second save: uniform block (tiny payload → fewer sectors).
        let small = sample_block(7);
        rf.save_block(
            Vector3i::new(0, 0, 0),
            &small,
            compressed_data::Compression::None,
        )
        .unwrap();
        let sectors_after_small = rf.sector_end;
        assert!(
            sectors_after_small <= sectors_after_big,
            "compaction should not grow sectors: {sectors_after_small} vs {sectors_after_big}"
        );

        // The block still loads correctly.
        let mut loaded = VoxelBuffer::new(Allocator::Default);
        loaded.create(Vector3i::new(2, 2, 2));
        rf.load_block(Vector3i::new(0, 0, 0), &mut loaded).unwrap();
        assert_eq!(loaded.get_voxel(0, 0, 0, 0), 7);
    }

    #[test]
    fn shrinking_first_block_preserves_following_blocks() {
        let mut format = small_format();
        format.sector_size = 16;
        let mut rf = open_memory(format);
        let first_pos = Vector3i::new(0, 0, 0);
        let second_pos = Vector3i::new(1, 0, 0);

        let mut big = VoxelBuffer::with_size(Vector3i::new(2, 2, 2));
        for x in 0..2 {
            for y in 0..2 {
                for z in 0..2 {
                    big.set_voxel(((x * 4 + y * 2 + z) as u64) + 1, x, y, z, 0);
                }
            }
        }
        rf.save_block(first_pos, &big, compressed_data::Compression::None)
            .unwrap();
        rf.save_block(
            second_pos,
            &sample_block(99),
            compressed_data::Compression::None,
        )
        .unwrap();
        let second_index_before =
            rf.header.blocks[rf.block_index(second_pos).unwrap()].sector_index();

        rf.save_block(
            first_pos,
            &sample_block(7),
            compressed_data::Compression::None,
        )
        .unwrap();

        let second_index_after =
            rf.header.blocks[rf.block_index(second_pos).unwrap()].sector_index();
        assert!(
            second_index_after < second_index_before,
            "following block should shift left after first block shrinks"
        );
        let mut loaded = VoxelBuffer::new(Allocator::Default);
        loaded.create(Vector3i::new(2, 2, 2));
        rf.load_block(second_pos, &mut loaded).unwrap();
        assert_eq!(loaded.get_voxel(0, 0, 0, 0), 99);
    }

    #[test]
    fn multiple_blocks_save_and_load_independently() {
        let mut rf = open_memory(small_format());
        for i in 0..4u8 {
            let pos = Vector3i::new((i & 1) as i32, ((i >> 1) & 1) as i32, 0);
            let block = sample_block(10 + i);
            rf.save_block(pos, &block, compressed_data::Compression::None)
                .unwrap();
        }
        for i in 0..4u8 {
            let pos = Vector3i::new((i & 1) as i32, ((i >> 1) & 1) as i32, 0);
            let mut loaded = VoxelBuffer::new(Allocator::Default);
            loaded.create(Vector3i::new(2, 2, 2));
            rf.load_block(pos, &mut loaded).unwrap();
            assert_eq!(loaded.get_voxel(0, 0, 0, 0), (10 + i) as u64);
        }
    }

    #[test]
    fn sector_count_from_bytes_rounds_up() {
        let rf = open_memory(RegionFormat {
            sector_size: 64,
            ..small_format()
        });
        assert_eq!(rf.sector_count_from_bytes(1), 1);
        assert_eq!(rf.sector_count_from_bytes(64), 1);
        assert_eq!(rf.sector_count_from_bytes(65), 2);
        assert_eq!(rf.sector_count_from_bytes(128), 2);
    }

    #[test]
    fn load_header_rejects_bad_magic() {
        let mut rf = RegionFile::<MemoryFile>::with_format(small_format()).unwrap();
        rf.file = Some(MemoryFile::with_data(b"XXXX\x03".to_vec()));
        assert!(matches!(rf.load_header(), Err(RegionError::BadHeader(_))));
    }

    #[test]
    fn load_header_rejects_unsupported_version() {
        let mut rf = RegionFile::<MemoryFile>::with_format(small_format()).unwrap();
        // Valid magic but version 2 (legacy, needs migration).
        rf.file = Some(MemoryFile::with_data(b"VXR_\x02".to_vec()));
        assert_eq!(rf.load_header(), Err(RegionError::UnsupportedVersion(2)));
    }

    #[test]
    fn load_header_rejects_zero_region_axis_before_lut_allocation() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.push(FORMAT_VERSION);
        bytes.push(4);
        bytes.extend_from_slice(&[0, 16, 16]);
        bytes.extend_from_slice(&[ChannelDepth::Bit8 as u8; MAX_CHANNELS]);
        bytes.extend_from_slice(&512u16.to_le_bytes());
        bytes.push(0x00);

        let mut rf = RegionFile::<MemoryFile>::with_format(small_format()).unwrap();
        rf.file = Some(MemoryFile::with_data(bytes));
        let err = rf.load_header().unwrap_err();

        assert!(
            matches!(err, RegionError::BadHeader(message) if message.contains("invalid region x axis"))
        );
    }

    #[test]
    fn load_header_rejects_invalid_channel_depth() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.push(FORMAT_VERSION);
        bytes.push(4);
        bytes.extend_from_slice(&[16, 16, 16]);
        bytes.extend_from_slice(&[0xff; MAX_CHANNELS]);
        bytes.extend_from_slice(&512u16.to_le_bytes());
        bytes.push(0x00);

        let mut rf = RegionFile::<MemoryFile>::with_format(small_format()).unwrap();
        rf.file = Some(MemoryFile::with_data(bytes));
        let err = rf.load_header().unwrap_err();

        assert!(
            matches!(err, RegionError::BadHeader(message) if message.contains("channel depth"))
        );
    }

    #[test]
    fn load_header_rejects_lut_sector_outside_file() {
        let rf = open_memory(small_format());
        let mut bytes = rf.file.as_ref().unwrap().data().to_vec();
        let lut_offset = rf.blocks_begin_offset as usize
            - rf.header.blocks.len() * std::mem::size_of::<RegionBlockInfo>();
        bytes[lut_offset..lut_offset + 4]
            .copy_from_slice(&RegionBlockInfo::new(10, 1).data.to_le_bytes());

        let mut reopened = RegionFile::<MemoryFile>::with_format(small_format()).unwrap();
        reopened.file = Some(MemoryFile::with_data(bytes));
        let err = reopened.load_header().unwrap_err();

        assert!(matches!(err, RegionError::BadHeader(message) if message.contains("outside file")));
    }

    #[test]
    fn load_header_rejects_overlapping_lut_sectors() {
        let rf = open_memory(small_format());
        let mut bytes = rf.file.as_ref().unwrap().data().to_vec();
        let lut_offset = rf.blocks_begin_offset as usize
            - rf.header.blocks.len() * std::mem::size_of::<RegionBlockInfo>();
        let first = RegionBlockInfo::new(0, 1).data.to_le_bytes();
        let second = RegionBlockInfo::new(0, 1).data.to_le_bytes();
        bytes[lut_offset..lut_offset + 4].copy_from_slice(&first);
        bytes[lut_offset + 4..lut_offset + 8].copy_from_slice(&second);
        bytes.resize(
            rf.blocks_begin_offset as usize + rf.header.format.sector_size as usize,
            0,
        );

        let mut reopened = RegionFile::<MemoryFile>::with_format(small_format()).unwrap();
        reopened.file = Some(MemoryFile::with_data(bytes));
        let err = reopened.load_header().unwrap_err();

        assert!(matches!(err, RegionError::BadHeader(message) if message.contains("overlap")));
    }

    #[test]
    fn load_header_reads_version_4_and_finds_its_blocks_under_their_sums() {
        for with_palette in [false, true] {
            let format = small_format_with(with_palette);
            let bytes = version_4(format.clone(), &[42, 43]);
            let mut rf = on(bytes.clone());
            rf.load_header().unwrap();

            assert_eq!(rf.header.version, FORMAT_VERSION_CHECKSUMMED);
            assert_eq!(rf.format(), &format);
            assert_eq!(
                rf.blocks_begin_offset as usize,
                format.header_size_v3() + HEADER_CHECKSUM_SIZE + SLOTS * BLOCK_CHECKSUM_SIZE
            );
            // A sum per slot, each of the payload of its block; zero where
            // the slot is empty.
            assert_eq!(rf.header.sums.len(), SLOTS);
            assert_eq!(rf.header.sums, block_sums(&bytes));
            assert_eq!(sums_of_blocks(&rf), rf.header.sums);
            assert_eq!(rf.header.sums.iter().filter(|&&sum| sum != 0).count(), 2);
            // The blocks are read under their sums, with and without a palette.
            for (i, v) in [42u8, 43].into_iter().enumerate() {
                assert_eq!(
                    value(&mut rf, i as u32),
                    Some(u64::from(v)),
                    "palette {with_palette}"
                );
            }
            for slot in [2u32, 5] {
                assert_eq!(value(&mut rf, slot), None, "palette {with_palette}");
            }
            // Written again, the header is the one that was read.
            let header = rf.blocks_begin_offset as usize;
            let again = rf.header_bytes(&rf.header.blocks, &rf.header.sums).unwrap();
            assert_eq!(again, bytes[..header]);
        }
    }

    #[test]
    fn version_4_refuses_every_flipped_bit_of_its_format_block() {
        // With a palette and without one: a damaged flag is refused as a
        // damaged sum both ways.
        for with_palette in [false, true] {
            let bytes = version_4(small_format_with(with_palette), &[42]);
            for i in FORMAT_BLOCK..PALETTE_BLOCK {
                for bit in 0..8 {
                    let mut damaged = bytes.clone();
                    damaged[i] ^= 1 << bit;
                    assert_eq!(
                        on(damaged).load_header(),
                        Err(header_damage()),
                        "palette {with_palette}: byte {i}, bit {bit}"
                    );
                }
            }
        }
    }

    #[test]
    fn version_4_refuses_every_flipped_bit_of_its_palette() {
        let bytes = version_4(small_format_with(true), &[]);
        for i in PALETTE_BLOCK..HEADER_SUM {
            for bit in 0..8 {
                let mut damaged = bytes.clone();
                damaged[i] ^= 1 << bit;
                assert_eq!(
                    on(damaged).load_header(),
                    Err(header_damage()),
                    "byte {i}, bit {bit}"
                );
            }
        }
    }

    #[test]
    fn version_4_refuses_a_changed_sum_and_a_sum_of_another_header() {
        let bytes = version_4(small_format_with(true), &[42]);
        // The sum itself, a bit at a time.
        for bit in 0..32 {
            let mut damaged = bytes.clone();
            damaged[HEADER_SUM + bit / 8] ^= 1 << (bit % 8);
            assert_eq!(
                on(damaged).load_header(),
                Err(header_damage()),
                "bit {bit} of the sum"
            );
        }
        // The same blocks under another palette, with the sum of the first.
        let other = version_4(
            RegionFormat {
                palette: Some([Color8::new(0x44, 0x33, 0x22, 0x11); 256]),
                ..small_format()
            },
            &[42],
        );
        let rest = HEADER_SUM + HEADER_CHECKSUM_SIZE;
        assert_ne!(bytes[..HEADER_SUM], other[..HEADER_SUM]);
        assert_eq!(bytes[rest..], other[rest..]);
        let mut swapped = other[..HEADER_SUM].to_vec();
        swapped.extend_from_slice(&bytes[HEADER_SUM..]);
        assert_eq!(on(swapped).load_header(), Err(header_damage()));
    }

    #[test]
    fn version_4_names_what_is_cut_short() {
        let format = small_format_with(true);
        let bytes = version_4(format.clone(), &[]);
        let whole = format.header_size_v3() + V4_BEFORE_TABLE;
        assert_eq!(bytes.len(), whole);
        for (length, expected) in [
            (
                FORMAT_BLOCK + FIXED_HEADER_DATA_SIZE - 1,
                "truncated format block",
            ),
            (HEADER_SUM - 1, "truncated palette"),
            (
                HEADER_SUM + HEADER_CHECKSUM_SIZE - 1,
                "truncated header checksum",
            ),
            (
                before_block_sums(&bytes) + SLOTS * BLOCK_CHECKSUM_SIZE - 1,
                "truncated block checksum table",
            ),
            (whole - 1, "truncated block LUT"),
        ] {
            let err = on(bytes[..length].to_vec()).load_header().unwrap_err();
            assert!(
                matches!(&err, RegionError::BadHeader(message) if message.contains(expected)),
                "{length} bytes: {err}"
            );
        }
    }

    #[test]
    fn only_versions_3_and_4_are_read() {
        let bytes = version_4(small_format(), &[]);
        for version in [0u8, 1, 2, 5, 0x84, 0xff] {
            let mut other = bytes.clone();
            other[MAGIC.len()] = version;
            assert_eq!(
                on(other).load_header(),
                Err(RegionError::UnsupportedVersion(version))
            );
        }
    }

    #[test]
    fn the_sum_of_version_4_ends_with_the_palette() {
        // Neither table is under the sum of the header: a change in the
        // block table is answered as a bad header, and a changed sum of a
        // block as the damage of that block, not of the header.
        let bytes = version_4(small_format_with(true), &[42]);
        let first_slot = before_block_sums(&bytes) + SLOTS * BLOCK_CHECKSUM_SIZE;
        let mut table = bytes.clone();
        table[first_slot] ^= 0x80;
        assert!(matches!(
            on(table).load_header(),
            Err(RegionError::BadHeader(_))
        ));

        let mut sum = bytes.clone();
        let at = before_block_sums(&sum);
        sum[at] ^= 0x01;
        let mut rf = on(sum);
        rf.load_header().unwrap();
        assert_eq!(
            rf.load_block(Vector3i::zero(), &mut VoxelBuffer::new(Allocator::Default)),
            Err(RegionError::Checksum {
                part: ChecksumPart::Block,
                position: Vector3i::zero()
            })
        );
    }

    #[test]
    fn version_4_refuses_a_damaged_payload_before_it_is_parsed() {
        let mut v3 = open_memory(small_format());
        for (i, v) in [42u8, 43, 44, 45].into_iter().enumerate() {
            v3.save_block(
                v3.block_position_from_index(i as u32),
                &sample_block(v),
                compressed_data::Compression::None,
            )
            .unwrap();
        }
        let plain = v3.file.as_ref().unwrap().data().to_vec();
        let proven = as_version_4(&v3);
        // What a sector of version 4 lies beyond its place in version 3.
        let shift = V4_BEFORE_TABLE;
        let slot = 3;
        let position = v3.block_position_from_index(slot as u32);
        let sector = v3.sector_offset(v3.header.blocks[slot].sector_index()) as usize;
        let at = sector + 4;
        let length = u32::from_le_bytes(plain[sector..at].try_into().unwrap()) as usize;
        let refused = Err(RegionError::Checksum {
            part: ChecksumPart::Block,
            position,
        });
        let read = |rf: &mut RegionFile<MemoryFile>| {
            rf.load_block(position, &mut VoxelBuffer::new(Allocator::Default))
        };

        // Every bit of the payload.
        for i in at..at + length {
            for bit in 0..8 {
                let mut damaged = proven.clone();
                damaged[i + shift] ^= 1 << bit;
                let mut rf = on(damaged);
                rf.load_header().unwrap();
                assert_eq!(read(&mut rf), refused, "byte {}, bit {bit}", i - at);
                // The other blocks are not affected.
                assert_eq!(value(&mut rf, 0), Some(42));
            }
        }

        // The sum is answered before the payload is parsed. In version 3 the
        // decoder refuses a damaged trailing magic of the block, and takes a
        // damaged voxel byte for another block; version 4 answers the sum.
        let magic = at + length - 1;
        // The tag of the payload, the version of the block, its size in three
        // `u16`, and the format byte of its first channel come first.
        let voxel = at + 1 + 1 + 6 + 1;
        let mut plain_magic = plain.clone();
        plain_magic[magic] ^= 0x01;
        assert!(matches!(
            reopen(&plain_magic).load_block(position, &mut VoxelBuffer::new(Allocator::Default)),
            Err(RegionError::BlockSerializer(_))
        ));
        let mut plain_voxel = plain.clone();
        plain_voxel[voxel] ^= 0x01;
        let mut taken = reopen(&plain_voxel);
        assert_ne!(value(&mut taken, slot as u32), Some(45));
        for i in [magic, voxel] {
            let mut damaged = proven.clone();
            damaged[i + shift] ^= 0x01;
            let mut rf = on(damaged);
            rf.load_header().unwrap();
            assert_eq!(read(&mut rf), refused, "byte {}", i - at);
        }

        // The length before the payload is under no sum, but names the bytes
        // that are: another length does not pass.
        let allocation = v3.header.blocks[slot].sector_count() as usize * 64;
        assert!(length < allocation - 4, "room to grow by one");
        for length in [length as u32 - 1, length as u32 + 1] {
            let mut damaged = proven.clone();
            damaged[sector + shift..at + shift].copy_from_slice(&length.to_le_bytes());
            let mut rf = on(damaged);
            rf.load_header().unwrap();
            assert_eq!(read(&mut rf), refused, "length {length}");
        }

        // The padding of the sector is under no sum.
        let mut padded = proven.clone();
        padded[at + shift + length] ^= 0xff;
        let mut rf = on(padded);
        rf.load_header().unwrap();
        assert_eq!(value(&mut rf, slot as u32), Some(45));
    }

    #[test]
    fn a_file_shorter_than_its_tables_is_refused() {
        let bytes = version_4(small_format(), &[42]);
        let rf = reopen(&bytes);
        assert_eq!(rf.validate_lut(bytes.len() as u64), Ok(()));
        // Cut inside the table of block sums, and one byte before the end of
        // the block table.
        for length in [
            before_block_sums(&bytes) + 1,
            before_block_sums(&bytes) + SLOTS * BLOCK_CHECKSUM_SIZE - 1,
            rf.blocks_begin_offset as usize - 1,
        ] {
            let err = rf.validate_lut(length as u64).unwrap_err();
            assert!(
                matches!(&err, RegionError::BadHeader(message) if message.contains("shorter than its header")),
                "{length} bytes: {err}"
            );
        }
    }

    #[test]
    fn a_version_4_file_cut_inside_its_table_of_sums_is_not_opened() {
        let bytes = version_4(small_format_with(true), &[42]);
        for cut in [0usize, 1, 4, SLOTS * BLOCK_CHECKSUM_SIZE - 1] {
            let path = std::env::temp_dir()
                .join(format!("riven-cut-sums-{}-{cut}.vxr", std::process::id()));
            std::fs::write(&path, &bytes[..before_block_sums(&bytes) + cut]).unwrap();
            let err = RegionFile::open(&path, false)
                .err()
                .expect("a file cut inside its table of sums is not opened");
            std::fs::remove_file(&path).unwrap();
            assert!(
                matches!(&err, RegionError::BadHeader(message) if message.contains("truncated block checksum table")),
                "{cut} bytes of the table: {err}"
            );
        }
    }

    #[test]
    fn a_version_4_file_keeps_its_version_when_its_header_is_written_again() {
        let bytes = version_4(small_format(), &[42, 43, 44]);
        let mut rf = on(bytes.clone());
        rf.load_header().unwrap();
        // Another number of sectors writes the whole file, the header first.
        let position = rf.block_position_from_index(1);
        rf.save_block(
            position,
            &sized_block(90, true),
            compressed_data::Compression::None,
        )
        .unwrap();
        let rewritten = rf.file.as_ref().unwrap().data();
        // The format and the sum of the header are the ones that were read.
        let header = before_block_sums(&bytes);
        assert_eq!(rewritten[..header], bytes[..header]);
        // The other blocks keep their sums, and the block written has its.
        let sums = block_sums(rewritten);
        assert_eq!(sums[0], block_sums(&bytes)[0]);
        assert_eq!(sums[2], block_sums(&bytes)[2]);
        assert_ne!(sums[1], block_sums(&bytes)[1]);
        assert_eq!(sums, sums_of_blocks(&rf));

        let mut again = reopen(rewritten);
        assert_eq!(again.header.version, FORMAT_VERSION_CHECKSUMMED);
        assert_eq!(again.blocks_begin_offset, rf.blocks_begin_offset);
        assert_eq!(again.header.sums, sums);
        for (i, v) in [42u8, 90, 44].into_iter().enumerate() {
            assert_eq!(value(&mut again, i as u32), Some(u64::from(v)));
        }
    }

    #[test]
    fn a_block_saved_into_a_version_4_file_is_kept_under_its_sum() {
        let codec = compressed_data::Compression::None;
        let bytes = version_4(small_format(), &[42, 43]);
        let mut rf = on(bytes.clone());
        rf.load_header().unwrap();

        // An empty slot takes a block, with the sum of it.
        let third = rf.block_position_from_index(2);
        rf.save_block(third, &sample_block(44), codec).unwrap();
        assert_eq!(rf.header.sums[2], sums_of_blocks(&rf)[2]);
        // A block of another size rewrites the file, then one that shrinks.
        let second = rf.block_position_from_index(1);
        rf.save_block(second, &sized_block(90, true), codec)
            .unwrap();
        rf.save_block(second, &sample_block(91), codec).unwrap();
        // A block of the same size is written in place.
        rf.save_block(Vector3i::zero(), &sample_block(45), codec)
            .unwrap();

        let written = rf.file.as_ref().unwrap().data().to_vec();
        // The header before the table of block sums is the one that was read.
        let header = before_block_sums(&bytes);
        assert_eq!(written[..header], bytes[..header]);
        assert_eq!(block_sums(&written), sums_of_blocks(&rf));
        // Empty slots keep no sum.
        assert_eq!(block_sums(&written)[3..], [0; SLOTS - 3]);

        // Reopened, every block is read under the sum it was saved with.
        let mut again = reopen(&written);
        assert_eq!(again.header.sums, block_sums(&written));
        for (i, v) in [45u8, 91, 44].into_iter().enumerate() {
            assert_eq!(value(&mut again, i as u32), Some(u64::from(v)));
        }
    }

    #[test]
    fn failed_commits_of_version_4_keep_every_block_under_its_sum() {
        let codec = compressed_data::Compression::None;
        // A middle block exercises both sides of the streaming copy.
        for (original, large) in [
            (None, false),
            (Some(false), false),
            (Some(false), true),
            (Some(true), false),
        ] {
            let mut initial = open_memory(small_format());
            for (i, size) in [Some(false), original, Some(false)].into_iter().enumerate() {
                if let Some(size) = size {
                    initial
                        .save_block(
                            initial.block_position_from_index(i as u32),
                            &sized_block(42 + i as u8, size),
                            codec,
                        )
                        .unwrap();
                }
            }
            let bytes = as_version_4(&initial);
            assert_eq!(block_sums(&bytes), sums_of_blocks(&initial));
            let pos = initial.block_position_from_index(1);
            let block = sized_block(90, large);
            let mut completed = false;
            for step in 0..40 {
                let mut live = RegionFile::with_format(small_format()).unwrap();
                live.file = Some(FaultFile {
                    inner: MemoryFile::with_data(bytes.clone()),
                    remaining: std::rc::Rc::new(std::cell::Cell::new(step)),
                    short_write: 1,
                });
                live.load_header().unwrap();
                let result = live.save_block(pos, &block, codec);
                if live.pending.is_some() {
                    assert!(live.flush().is_err());
                }
                let mut restarted = reopen(live.file.as_ref().unwrap().inner.data());
                let expected = if result.is_ok() {
                    Some(90)
                } else {
                    original.map(|_| 43)
                };
                for (i, v) in [Some(42), expected, Some(44)].into_iter().enumerate() {
                    assert_eq!(value(&mut live, i as u32), v, "live after step {step}");
                    assert_eq!(
                        value(&mut restarted, i as u32),
                        v,
                        "restart after step {step}"
                    );
                }
                // The rollback puts the old block back under its old sum:
                // once done, every block the file holds is under its sum.
                restarted.flush().unwrap();
                let rolled = restarted.file.as_ref().unwrap().data();
                assert!(
                    blocks_are_under_their_sums(rolled),
                    "step {step}: {:?} against {:?}",
                    sums_of_blocks(&reopen(rolled)),
                    block_sums(rolled)
                );
                live.file.as_ref().unwrap().remaining.set(usize::MAX);
                if result.is_ok() {
                    assert!(step >= 5);
                    completed = true;
                    break;
                }
                // Retry using both handles after the device accepts writes.
                live.save_block(pos, &block, codec).unwrap();
                restarted.save_block(pos, &block, codec).unwrap();
                let mut again = reopen(live.file.as_ref().unwrap().inner.data());
                for (i, v) in [42, 90, 44].into_iter().enumerate() {
                    assert_eq!(value(&mut again, i as u32), Some(v));
                    assert_eq!(value(&mut restarted, i as u32), Some(v));
                }
                let saved = live.file.as_ref().unwrap().inner.data();
                assert_eq!(sums_of_blocks(&again), block_sums(saved), "step {step}");
            }
            assert!(completed);
        }
    }

    #[test]
    fn a_new_file_is_written_in_version_3() {
        let path = std::env::temp_dir().join(format!("riven-version-{}.vxr", std::process::id()));
        let mut rf = RegionFile::open_with_format(&path, true, small_format_with(true)).unwrap();
        let header = rf.header_bytes(&rf.header.blocks, &rf.header.sums).unwrap();
        assert_eq!(&header[..MAGIC_AND_VERSION_SIZE], b"VXR_\x03");
        assert_eq!(header.len(), rf.format().header_size_v3());
        rf.save_block(
            Vector3i::zero(),
            &sample_block(42),
            compressed_data::Compression::None,
        )
        .unwrap();
        rf.close().unwrap();
        let written = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(&written[..MAGIC_AND_VERSION_SIZE], b"VXR_\x03");

        // The header of version 3 is the one of version 4 without its sum
        // and its table of block sums: every bit flipped in the format block
        // or the palette of such a file is not answered as a checksum.
        let bytes = version_4(small_format_with(true), &[42]);
        let mut v3 = bytes[..HEADER_SUM].to_vec();
        v3[MAGIC.len()] = FORMAT_VERSION;
        let rest = before_block_sums(&bytes) + SLOTS * BLOCK_CHECKSUM_SIZE;
        v3.extend_from_slice(&bytes[rest..]);
        let mut rf = on(v3.clone());
        rf.load_header().unwrap();
        assert_eq!(rf.header.version, FORMAT_VERSION);
        assert!(rf.header.sums.is_empty());
        let header = rf.blocks_begin_offset as usize;
        assert_eq!(
            rf.header_bytes(&rf.header.blocks, &rf.header.sums).unwrap(),
            v3[..header],
            "the same header is written back as it was read"
        );
        for i in FORMAT_BLOCK..HEADER_SUM {
            let mut damaged = v3.clone();
            damaged[i] ^= 0x80;
            assert!(
                !matches!(on(damaged).load_header(), Err(RegionError::Checksum { .. })),
                "byte {i}"
            );
        }
    }

    #[test]
    fn a_new_file_is_written_in_version_4_under_block_checksums() {
        let path = temp_path("version-4");
        // A handle that makes none writes version 3, and says so.
        let mut plain = RegionFile::open_with_format(&path, true, small_format_with(true)).unwrap();
        assert!(!plain.block_checksums());
        assert_eq!(plain.header.version, FORMAT_VERSION);
        plain.close().unwrap();
        std::fs::remove_file(&path).unwrap();

        let mut rf =
            RegionFile::open_with_block_checksums(&path, true, small_format_with(true), true)
                .unwrap();
        assert!(rf.block_checksums());
        assert_eq!(rf.header.version, FORMAT_VERSION_CHECKSUMMED);
        let header = rf.header_bytes(&rf.header.blocks, &rf.header.sums).unwrap();
        assert_eq!(&header[..MAGIC_AND_VERSION_SIZE], b"VXR_\x04");
        assert_eq!(header.len(), rf.format().header_size_of(4).unwrap());
        // The sum of the header is over its bytes from the version to the
        // end of the palette, and no slot holds a block to be under a sum.
        assert_eq!(
            &header[HEADER_SUM..HEADER_SUM + HEADER_CHECKSUM_SIZE],
            &crc32c(&header[MAGIC.len()..HEADER_SUM]).to_le_bytes()
        );
        assert_eq!(block_sums(&header), vec![0; SLOTS]);

        rf.save_block(
            Vector3i::zero(),
            &sample_block(42),
            compressed_data::Compression::None,
        )
        .unwrap();
        rf.close().unwrap();
        let written = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        assert_eq!(&written[..MAGIC_AND_VERSION_SIZE], b"VXR_\x04");
        assert!(blocks_are_under_their_sums(&written));
        // A handle that makes none reads it, and keeps its version.
        let mut again = reopen(&written);
        assert_eq!(value(&mut again, 0), Some(42));
        again
            .save_block(
                again.block_position_from_index(1),
                &sample_block(43),
                compressed_data::Compression::None,
            )
            .unwrap();
        assert_eq!(again.header.version, FORMAT_VERSION_CHECKSUMMED);
        assert_eq!(value(&mut again, 1), Some(43));
    }

    #[test]
    fn a_new_file_in_memory_follows_the_switch_of_the_handle() {
        for (block_checksums, version) in
            [(false, FORMAT_VERSION), (true, FORMAT_VERSION_CHECKSUMMED)]
        {
            let rf = open_new_memory(small_format_with(true), block_checksums);
            assert_eq!(rf.header.version, version);
            assert_eq!(rf.file.as_ref().unwrap().data()[MAGIC.len()], version);
        }
    }

    #[test]
    fn a_file_of_version_3_becomes_one_of_version_4_at_its_first_save_under_block_checksums() {
        let path = temp_path("to-version-4");
        let before = version_3_bytes(true);
        std::fs::write(&path, &before).unwrap();
        // The format given is for a file that would be created: the file
        // there gives its own, palette included.
        let mut rf =
            RegionFile::open_with_block_checksums(&path, false, small_format(), true).unwrap();
        assert_eq!(rf.format().palette, small_format_with(true).palette);
        assert_eq!(rf.header.version, FORMAT_VERSION);
        for (slot, v) in OLD_BLOCKS {
            assert_eq!(value(&mut rf, slot), Some(u64::from(v)));
        }
        for slot in EMPTY_SLOTS {
            assert_eq!(value(&mut rf, slot), None);
        }
        // To open the file and to read it writes nothing.
        assert_eq!(std::fs::read(&path).unwrap(), before);

        // One save, into an empty slot.
        let written_slot = 2usize;
        rf.save_block(
            rf.block_position_from_index(written_slot as u32),
            &sample_block(44),
            compressed_data::Compression::None,
        )
        .unwrap();
        assert_eq!(rf.header.version, FORMAT_VERSION_CHECKSUMMED);
        rf.close().unwrap();
        let after = std::fs::read(&path).unwrap();
        std::fs::remove_file(path).unwrap();

        // The magic, and version 4.
        assert_eq!(&after[..MAGIC.len()], MAGIC);
        assert_eq!(after[MAGIC.len()], FORMAT_VERSION_CHECKSUMMED);
        // The format block and the palette: the bytes they were.
        assert_eq!(
            after[MAGIC_AND_VERSION_SIZE..HEADER_SUM],
            before[MAGIC_AND_VERSION_SIZE..HEADER_SUM]
        );
        // Then the sum of the header, over the bytes from the version to the
        // end of the palette.
        assert_eq!(
            &after[HEADER_SUM..HEADER_SUM + HEADER_CHECKSUM_SIZE],
            &crc32c(&after[MAGIC.len()..HEADER_SUM]).to_le_bytes()
        );
        let v3 = reopen(&before);
        let table = v3.slot_offset(0) as usize;
        let data = v3.blocks_begin_offset as usize;
        // A sum per slot before the block table: the sum of the block each
        // slot holds, and zero where it holds none.
        let sums = block_sums(&after);
        let was = sums_of_blocks(&v3);
        for slot in (0..SLOTS).filter(|&slot| slot != written_slot) {
            assert_eq!(sums[slot], was[slot], "slot {slot}");
        }
        assert_eq!(sums, sums_of_blocks(&reopen(&after)));
        // The block table: the entries they were, but for the slot written.
        let lut = before_block_sums(&after) + SLOTS * BLOCK_CHECKSUM_SIZE;
        for slot in (0..SLOTS).filter(|&slot| slot != written_slot) {
            assert_eq!(
                after[lut + slot * 4..lut + slot * 4 + 4],
                before[table + slot * 4..table + slot * 4 + 4],
                "slot {slot}"
            );
        }
        // Every sector as it was, moved by what the header grew; the block
        // written follows them.
        let moved = data + V4_BEFORE_TABLE;
        assert_eq!(after[moved..moved + before.len() - data], before[data..]);
        assert!(after.len() > moved + before.len() - data);

        // Opened again, the file is of version 4 with its palette, and every
        // block is read: the four that were there, and the one written.
        let mut again = reopen(&after);
        assert_eq!(again.header.version, FORMAT_VERSION_CHECKSUMMED);
        assert_eq!(again.format().palette, small_format_with(true).palette);
        for (slot, v) in OLD_BLOCKS {
            assert_eq!(value(&mut again, slot), Some(u64::from(v)));
        }
        assert_eq!(value(&mut again, written_slot as u32), Some(44));
        for slot in [3u32, 6, 7] {
            assert_eq!(value(&mut again, slot), None);
        }
        // A flipped bit in a block that was saved while the file was of
        // version 3 is refused now.
        let sector = again.sector_offset(again.header.blocks[4].sector_index()) as usize;
        let mut damaged = after.clone();
        damaged[sector + 4] ^= 0x01;
        let mut rf = on(damaged);
        rf.load_header().unwrap();
        assert_eq!(
            read(&mut rf, 4),
            Err(RegionError::Checksum {
                part: ChecksumPart::Block,
                position: rf.block_position_from_index(4)
            })
        );
    }

    #[test]
    fn a_block_refused_by_its_length_stays_so_when_the_file_becomes_version_4() {
        let codec = compressed_data::Compression::None;
        // The length of the block of slot 0 names more bytes than its slot
        // holds, which version 3 refuses when the block is read.
        let mut bytes = version_3_bytes(false);
        let v3 = reopen(&bytes);
        let at = v3.sector_offset(v3.header.blocks[0].sector_index()) as usize;
        let too_long = v3.header.blocks[0].sector_count() * 64;
        bytes[at..at + 4].copy_from_slice(&too_long.to_le_bytes());
        assert!(matches!(
            read(&mut reopen(&bytes), 0),
            Err(RegionError::BadHeader(_))
        ));

        let mut rf = faulted(bytes, usize::MAX);
        rf.set_block_checksums(true);
        rf.load_header().unwrap();
        rf.save_block(rf.block_position_from_index(2), &sample_block(44), codec)
            .unwrap();
        assert_eq!(rf.header.version, FORMAT_VERSION_CHECKSUMMED);
        let written = rf.file.as_ref().unwrap().inner.data().to_vec();
        // No sum was to be taken: the block stays refused, by its length.
        assert_eq!(block_sums(&written)[0], 0);
        assert!(matches!(read(&mut rf, 0), Err(RegionError::BadHeader(_))));
        assert_eq!(value(&mut rf, 2), Some(44));
        // The other blocks are under their sums.
        let table = block_sums(&written);
        assert_eq!(table[1..], sums_of_blocks(&reopen(&written))[1..]);
    }

    #[test]
    fn a_first_save_under_block_checksums_that_fails_leaves_the_file_readable() {
        let codec = compressed_data::Compression::None;
        let bytes = version_3_bytes(true);
        let position = reopen(&bytes).block_position_from_index(1);
        let block = sample_block(90);
        // What a read may answer while the save is undone: the block the
        // slot held, and for the block being written also the new one or an
        // error. Never the block of another slot.
        let acceptable = |slot: u32, got: &Result<Option<u64>, RegionError>, old: u8| {
            got.is_err() && slot == 1
                || *got == Ok(Some(u64::from(old)))
                || slot == 1 && *got == Ok(Some(90))
        };
        let mut stayed = false;
        let mut changed = false;
        for step in 0..40 {
            let mut live = faulted(bytes.clone(), step);
            live.set_block_checksums(true);
            live.load_header().unwrap();
            let saved = live.save_block(position, &block, codec);
            let raw = live.file.as_ref().unwrap().inner.data().to_vec();
            // The file is as it was, to the byte, or whole and of version 4.
            if raw == bytes {
                assert!(
                    saved.is_err(),
                    "step {step}: the file is as it was, and the save went through"
                );
                stayed = true;
            } else {
                assert_eq!(raw[MAGIC.len()], FORMAT_VERSION_CHECKSUMMED, "step {step}");
                changed |= saved.is_err();
            }
            let mut restarted = reopen(&raw);
            for (slot, old) in OLD_BLOCKS {
                let got = read(&mut live, slot);
                assert!(
                    acceptable(slot, &got, old),
                    "step {step}, slot {slot}, live: {got:?}"
                );
                let got = read(&mut restarted, slot);
                assert!(
                    acceptable(slot, &got, old),
                    "step {step}, slot {slot}, opened since: {got:?}"
                );
            }
            // Once rolled back, every block of a file of version 4 is under
            // its sum.
            restarted.flush().unwrap();
            if raw != bytes {
                assert!(blocks_are_under_their_sums(
                    restarted.file.as_ref().unwrap().data()
                ));
            }
            // The device takes writes again: the save goes through, on the
            // handle that failed and on one opened since.
            live.file.as_ref().unwrap().remaining.set(usize::MAX);
            live.save_block(position, &block, codec).unwrap();
            assert_eq!(live.header.version, FORMAT_VERSION_CHECKSUMMED);
            for (slot, v) in [(0u32, 42u8), (1, 90), (4, 45), (5, 46)] {
                assert_eq!(value(&mut live, slot), Some(u64::from(v)), "step {step}");
            }
            let saved_bytes = live.file.as_ref().unwrap().inner.data();
            assert_eq!(
                sums_of_blocks(&reopen(saved_bytes)),
                block_sums(saved_bytes),
                "step {step}"
            );

            restarted.set_block_checksums(true);
            restarted.save_block(position, &block, codec).unwrap();
            assert_eq!(restarted.header.version, FORMAT_VERSION_CHECKSUMMED);
            for (slot, v) in [(0u32, 42u8), (1, 90), (4, 45), (5, 46)] {
                assert_eq!(
                    value(&mut restarted, slot),
                    Some(u64::from(v)),
                    "step {step}"
                );
            }
            assert_eq!(
                sums_of_blocks(&restarted),
                block_sums(restarted.file.as_ref().unwrap().data()),
                "step {step}"
            );
            if saved.is_ok() {
                break;
            }
        }
        assert!(stayed, "no stop left the file of version 3");
        assert!(changed, "no stop landed in a file of version 4");
    }

    #[test]
    fn the_journal_of_version_4_keeps_a_damaged_block_refused() {
        let codec = compressed_data::Compression::None;
        let bytes = version_4(small_format(), &[42, 43, 44]);
        // The block of slot 1 is damaged: its payload no longer matches the
        // sum the table keeps for it.
        let placed = reopen(&bytes);
        let position = placed.block_position_from_index(1);
        let at = placed.sector_offset(placed.header.blocks[1].sector_index()) as usize + 4;
        let mut damaged = bytes.clone();
        damaged[at] ^= 0x01;
        let refused = Err(RegionError::Checksum {
            part: ChecksumPart::Block,
            position,
        });
        assert_eq!(read(&mut reopen(&damaged), 1), refused);

        // A save over the damaged block stops once its journal is written,
        // before the commit changes a byte: the block is backed up under the
        // sum it was refused by.
        let mut live = faulted(damaged.clone(), 4);
        live.load_header().unwrap();
        assert!(live.save_block(position, &sample_block(90), codec).is_err());
        assert!(live.pending.is_some());
        let written = live.file.as_ref().unwrap().inner.data().to_vec();
        assert_eq!(read(&mut live, 1), refused, "on the handle that saved");
        let mut restarted = reopen(&written);
        assert_eq!(restarted.pending, Some(1));
        assert_eq!(read(&mut restarted, 1), refused, "opened since");
        // The rollback that follows puts the sum back with the block: the
        // damage is not taken for what was saved.
        restarted.flush().unwrap();
        assert!(restarted.pending.is_none());
        assert_eq!(read(&mut restarted, 1), refused);
        let rolled = restarted.file.as_ref().unwrap().data();
        assert_eq!(block_sums(rolled)[1], block_sums(&damaged)[1]);
        assert_eq!(read(&mut reopen(rolled), 1), refused);
        // A save that runs to its end replaces the damaged block.
        restarted
            .save_block(position, &sample_block(90), codec)
            .unwrap();
        assert_eq!(value(&mut restarted, 1), Some(90));
    }

    /// Read the block at the origin of `region` into `out`.
    fn read_origin<F: VoxelFile>(region: &mut RegionFile<F>, out: &mut VoxelBuffer) {
        region
            .load_block(std::hint::black_box(Vector3i::zero()), out)
            .unwrap();
        std::hint::black_box(out);
    }

    /// What one block of 16³ voxels costs to read from a file of version 3
    /// and from one of version 4, which answers for the sum of the payload
    /// before a byte of it is parsed. The block is the one `streams_bench`
    /// saves and loads: the fjord of the demo at level 0, in LZ4. A build
    /// under `--release` prints the time of a block in each version, in
    /// memory and through a file; a debug build checks only that each reads
    /// the block.
    ///
    /// Run: `cargo test --release -p voxel-core --lib read_time_of_a_block -- --nocapture`
    #[test]
    fn read_time_of_a_block_in_version_3_and_in_version_4() {
        use crate::generators::base::{VoxelGenerator, VoxelQueryData};
        use crate::generators::fjord::Fjord;
        use crate::storage::ChannelId;
        use std::time::{Duration, Instant};

        /// The side of the block.
        const SIZE: i32 = 16;
        /// The seed the fjord of the demo starts with, and a block at the
        /// coast under the western ridge, where the ground and the caves are.
        const BLOCK: Vector3i = Vector3i::new(-8, 0, -2);
        /// Rounds of reads a version is timed over, and the reads of a round.
        /// The least a round took is the time of a block: what nothing else
        /// on the machine disturbed.
        const ROUNDS: u32 = 12;
        const READS: u32 = 2000;

        let format = RegionFormat {
            region_size: Vector3i::splat(2),
            channel_depths: crate::storage::VoxelFormat::new().depths,
            ..RegionFormat::default()
        };
        let mut block = VoxelBuffer::with_size(Vector3i::splat(SIZE));
        Fjord::new(731).generate_block(VoxelQueryData {
            buffer: &mut block,
            origin_in_voxels: BLOCK * SIZE,
            lod: 0,
        });
        // A uniform block saves next to nothing, and is not what is read.
        assert!(!block.is_uniform(ChannelId::Sdf.index()));
        let same_sdf = |out: &VoxelBuffer| {
            out.channel_bytes_in_full(ChannelId::Sdf.index())
                == block.channel_bytes_in_full(ChannelId::Sdf.index())
        };

        // The same block in a file of version 3, which a new file is, and in
        // one of version 4.
        let mut v3 = open_memory(format.clone());
        v3.save_block(Vector3i::zero(), &block, compressed_data::Compression::Lz4)
            .unwrap();
        let plain = v3.file.as_ref().unwrap().data().to_vec();
        let proven = as_version_4(&v3);
        let mut out = VoxelBuffer::with_size(Vector3i::splat(SIZE));
        let (payload, _) = v3
            .load_block_payload(Vector3i::zero(), &mut out, DecodeLimits::default())
            .unwrap();

        let mut memory = [on(plain.clone()), on(proven.clone())];
        let path = |version: u8| {
            std::env::temp_dir().join(format!(
                "riven-read-time-{}-{version}.vxr",
                std::process::id()
            ))
        };
        let mut through = Vec::new();
        for (version, bytes) in [(3u8, &plain), (4u8, &proven)] {
            std::fs::write(path(version), bytes).unwrap();
            through.push(RegionFile::open(&path(version), false).unwrap());
        }
        for region in &mut memory {
            region.load_header().unwrap();
            read_origin(region, &mut out);
            assert!(same_sdf(&out));
        }
        for region in &mut through {
            read_origin(region, &mut out);
            assert!(same_sdf(&out));
        }
        let close = |through: &mut Vec<RegionFile>| {
            for region in through {
                region.close().unwrap();
            }
            std::fs::remove_file(path(3)).unwrap();
            std::fs::remove_file(path(4)).unwrap();
        };
        if cfg!(debug_assertions) {
            close(&mut through);
            return;
        }

        let mut in_memory = [Duration::MAX; 2];
        let mut in_file = [Duration::MAX; 2];
        for _ in 0..ROUNDS {
            // The versions take turns, round by round.
            for (i, region) in memory.iter_mut().enumerate() {
                let start = Instant::now();
                for _ in 0..READS {
                    read_origin(region, &mut out);
                }
                in_memory[i] = in_memory[i].min(start.elapsed() / READS);
            }
            for (i, region) in through.iter_mut().enumerate() {
                let start = Instant::now();
                for _ in 0..READS {
                    read_origin(region, &mut out);
                }
                in_file[i] = in_file[i].min(start.elapsed() / READS);
            }
        }
        close(&mut through);
        let micros = |time: Duration| time.as_secs_f64() * 1e6;
        let slower = |[v3, v4]: [Duration; 2]| (micros(v4) / micros(v3) - 1.0) * 100.0;
        eprintln!(
            "region read: a 16³ block of the fjord in LZ4, {} bytes of payload",
            payload.len()
        );
        eprintln!(
            "  in memory:      version 3 {:.3} µs a block, version 4 {:.3} µs ({:+.1}%)",
            micros(in_memory[0]),
            micros(in_memory[1]),
            slower(in_memory)
        );
        eprintln!(
            "  through a file: version 3 {:.3} µs a block, version 4 {:.3} µs ({:+.1}%)",
            micros(in_file[0]),
            micros(in_file[1]),
            slower(in_file)
        );
    }

    /// What a thousand saves of one block of 16³ voxels cost into a file of
    /// version 3 and into one of version 4, which sums the payload it writes
    /// and keeps the sum of the slot with the block. The block is the one
    /// `read_time_of_a_block_in_version_3_and_in_version_4` reads: the fjord
    /// of the demo at level 0, in LZ4. Each save writes the block over the
    /// copy its slot holds, as an edited block is saved again, through a
    /// file. A build under `--release` prints the least a round of a
    /// thousand saves took in each version; a debug build checks only that
    /// each version keeps the block.
    ///
    /// Run: `cargo test --release -p voxel-core --lib save_time_of_a_block -- --nocapture`
    #[test]
    fn save_time_of_a_block_in_version_3_and_in_version_4() {
        use crate::generators::base::{VoxelGenerator, VoxelQueryData};
        use crate::generators::fjord::Fjord;
        use crate::storage::ChannelId;
        use std::time::{Duration, Instant};

        /// The side of the block.
        const SIZE: i32 = 16;
        /// The seed the fjord of the demo starts with, and a block at the
        /// coast under the western ridge, where the ground and the caves are.
        const BLOCK: Vector3i = Vector3i::new(-8, 0, -2);
        /// Saves a round writes into each file, and the rounds. The least a
        /// round took is the time of its saves: what nothing else on the
        /// machine disturbed.
        const SAVES: u32 = 1000;
        const ROUNDS: u32 = 12;

        let format = RegionFormat {
            region_size: Vector3i::splat(2),
            channel_depths: crate::storage::VoxelFormat::new().depths,
            ..RegionFormat::default()
        };
        let mut block = VoxelBuffer::with_size(Vector3i::splat(SIZE));
        Fjord::new(731).generate_block(VoxelQueryData {
            buffer: &mut block,
            origin_in_voxels: BLOCK * SIZE,
            lod: 0,
        });
        // A uniform block saves next to nothing, and is not what is saved.
        assert!(!block.is_uniform(ChannelId::Sdf.index()));
        let codec = compressed_data::Compression::Lz4;
        let same_sdf = |out: &VoxelBuffer| {
            out.channel_bytes_in_full(ChannelId::Sdf.index())
                == block.channel_bytes_in_full(ChannelId::Sdf.index())
        };

        // The same block in a file of version 3, which a new file is, and in
        // one of version 4.
        let mut v3 = open_memory(format);
        v3.save_block(Vector3i::zero(), &block, codec).unwrap();
        let plain = v3.file.as_ref().unwrap().data().to_vec();
        let proven = as_version_4(&v3);
        let (payload, _) = v3
            .load_block_payload(
                Vector3i::zero(),
                &mut VoxelBuffer::with_size(Vector3i::splat(SIZE)),
                DecodeLimits::default(),
            )
            .unwrap();

        let path = |version: u8| {
            std::env::temp_dir().join(format!(
                "riven-save-time-{}-{version}.vxr",
                std::process::id()
            ))
        };
        let mut through = Vec::new();
        for (version, bytes) in [(3u8, &plain), (4u8, &proven)] {
            std::fs::write(path(version), bytes).unwrap();
            through.push(RegionFile::open(&path(version), false).unwrap());
        }
        let save = |region: &mut RegionFile| {
            region
                .save_block(std::hint::black_box(Vector3i::zero()), &block, codec)
                .unwrap();
        };
        let mut out = VoxelBuffer::with_size(Vector3i::splat(SIZE));
        let mut kept = |region: &mut RegionFile| {
            region.load_block(Vector3i::zero(), &mut out).unwrap();
            same_sdf(&out)
        };
        for region in &mut through {
            save(region);
            assert!(kept(region));
        }
        let close = |through: &mut Vec<RegionFile>| {
            for region in through {
                region.close().unwrap();
            }
            std::fs::remove_file(path(3)).unwrap();
            std::fs::remove_file(path(4)).unwrap();
        };
        if cfg!(debug_assertions) {
            close(&mut through);
            return;
        }

        let mut thousand = [Duration::MAX; 2];
        for _ in 0..ROUNDS {
            // The versions take turns, round by round.
            for (i, region) in through.iter_mut().enumerate() {
                let start = Instant::now();
                for _ in 0..SAVES {
                    save(region);
                }
                thousand[i] = thousand[i].min(start.elapsed());
            }
        }
        close(&mut through);
        let millis = |time: Duration| time.as_secs_f64() * 1e3;
        let micros = |time: Duration| millis(time) * 1e3 / f64::from(SAVES);
        let slower = (micros(thousand[1]) / micros(thousand[0]) - 1.0) * 100.0;
        eprintln!(
            "region save: a 16³ block of the fjord in LZ4, {} bytes of payload, saved {SAVES} times over its slot through a file",
            payload.len()
        );
        eprintln!(
            "  version 3 {:.2} µs a save, version 4 {:.2} µs a save ({slower:+.1}%)",
            micros(thousand[0]),
            micros(thousand[1])
        );
        eprintln!(
            "  the {SAVES} saves: version 3 {:.2} ms, version 4 {:.2} ms",
            millis(thousand[0]),
            millis(thousand[1])
        );
    }

    /// A handle on `bytes` whose file accepts `budget` changes and then
    /// refuses each one, writing one byte of it first.
    fn faulted(bytes: Vec<u8>, budget: usize) -> RegionFile<FaultFile> {
        let mut file = RegionFile::with_format(small_format()).unwrap();
        file.file = Some(FaultFile {
            inner: MemoryFile::with_data(bytes),
            remaining: std::rc::Rc::new(std::cell::Cell::new(budget)),
            short_write: 1,
        });
        file
    }

    #[test]
    fn a_rollback_of_version_4_that_stops_halfway_keeps_every_block_under_its_sum() {
        let codec = compressed_data::Compression::None;
        // A middle block, overwritten in its place, appended, made to grow
        // and made to shrink.
        for (original, large) in [
            (None, false),
            (Some(false), false),
            (Some(false), true),
            (Some(true), false),
        ] {
            let mut initial = open_memory(small_format());
            for (i, size) in [Some(false), original, Some(false)].into_iter().enumerate() {
                if let Some(size) = size {
                    initial
                        .save_block(
                            initial.block_position_from_index(i as u32),
                            &sized_block(42 + i as u8, size),
                            codec,
                        )
                        .unwrap();
                }
            }
            let bytes = as_version_4(&initial);
            let pos = initial.block_position_from_index(1);
            let block = sized_block(90, large);
            let mut encoded = Vec::new();
            block_serializer::serialize_and_compress(&block, &mut encoded, codec).unwrap();
            let new_sum = crc32c(&encoded);
            let whole = bytes.len();
            let mut after_the_sum = false;

            // The save stops after `stop` changes of the file. Where it
            // stopped after writing the sum of the new block and before
            // finishing, the table holds that sum, and the journal answers
            // for the old block.
            for stop in 0..40 {
                let mut first = faulted(bytes.clone(), stop);
                first.load_header().unwrap();
                let saved = first.save_block(pos, &block, codec);
                let written = first.file.as_ref().unwrap().inner.data().to_vec();
                let expected = if saved.is_ok() {
                    Some(90)
                } else {
                    original.map(|_| 43)
                };
                let values = [Some(42), expected, Some(44)];
                after_the_sum |=
                    saved.is_err() && written.len() != whole && block_sums(&written)[1] == new_sum;

                // The rollback that undoes the commit writes the old block
                // back, then its sum. It is tried again with `undo` changes
                // to make, on a handle that opened the file since, and on
                // the handle whose save failed.
                for undo in 0..5 {
                    for reopened in [true, false] {
                        let where_ = format!(
                            "{original:?}/{large}: stop {stop}, undo {undo}, reopened {reopened}"
                        );
                        let mut handle = if reopened {
                            let mut handle = faulted(written.clone(), undo);
                            handle.load_header().unwrap();
                            handle
                        } else {
                            let mut handle = faulted(bytes.clone(), stop);
                            handle.load_header().unwrap();
                            let _ = handle.save_block(pos, &block, codec);
                            handle.file.as_ref().unwrap().remaining.set(undo);
                            handle
                        };
                        let _ = handle.flush();
                        // Stopped inside or finished, the rollback leaves a
                        // file that opens with every block under its sum.
                        let undone = handle.file.as_ref().unwrap().inner.data().to_vec();
                        let mut again = reopen(&undone);
                        for (slot, v) in values.into_iter().enumerate() {
                            assert_eq!(value(&mut handle, slot as u32), v, "{where_}: live");
                            assert_eq!(value(&mut again, slot as u32), v, "{where_}: opened since");
                        }
                        again.flush().unwrap();
                        let rolled = again.file.as_ref().unwrap().data();
                        assert!(
                            blocks_are_under_their_sums(rolled),
                            "{where_}: {:?} against {:?}",
                            sums_of_blocks(&reopen(rolled)),
                            block_sums(rolled)
                        );
                        let mut last = reopen(rolled);
                        for (slot, v) in values.into_iter().enumerate() {
                            assert_eq!(value(&mut last, slot as u32), v, "{where_}: after");
                        }
                    }
                }
                if saved.is_ok() {
                    break;
                }
            }
            // The block overwritten in its place is the one whose commit
            // writes the journal away last: a stop must have landed between
            // the sum of the new block and that.
            if original == Some(false) && !large {
                assert!(
                    after_the_sum,
                    "no stop landed after the sum of the new block"
                );
            }
        }
    }

    #[test]
    fn a_journal_over_a_slot_too_short_for_a_length_is_read_without_a_panic() {
        // The format takes a sector of any size from one byte. A slot of
        // fewer than four bytes holds no length, and no payload to sum.
        let mut format = small_format();
        format.sector_size = 2;
        let mut bytes = version_4(format, &[]);
        let one = RegionBlockInfo::new(0, 1);
        let lut = before_block_sums(&bytes) + SLOTS * BLOCK_CHECKSUM_SIZE;
        bytes[lut..lut + 4].copy_from_slice(&one.data.to_le_bytes());
        // The block of the slot, its backup in the journal, and the journal.
        let backup = [0x61, 0x62];
        bytes.extend_from_slice(&[0x78, 0x79]);
        bytes.extend_from_slice(&backup);
        bytes.extend_from_slice(&journal_footer(0, one, 1, Some(0), &backup));
        let mut block = VoxelBuffer::new(Allocator::Default);

        let mut rf = on(bytes.clone());
        rf.load_header().unwrap();
        assert_eq!(rf.pending, Some(0));
        // Two bytes hold no length: reading the block is an error, not a panic.
        assert!(rf.load_block(Vector3i::zero(), &mut block).is_err());
        // The rollback runs to its end, and the block is still no block.
        rf.flush().unwrap();
        assert!(rf.pending.is_none());
        let mut again = reopen(rf.file.as_ref().unwrap().data());
        assert!(again.load_block(Vector3i::zero(), &mut block).is_err());
    }

    // -----------------------------------------------------------------------
    // A lost entry, and every flipped bit
    // -----------------------------------------------------------------------

    /// The format of the region whose bits are flipped: 12 slots (2×2×3
    /// blocks of 2³ voxels in sectors of 64 bytes) and a palette.
    fn flip_format() -> RegionFormat {
        RegionFormat {
            region_size: Vector3i::new(2, 2, 3),
            palette: Some(std::array::from_fn(|i| {
                Color8::new(i as u8, (255 - i) as u8, (i * 7 % 256) as u8, 0x80)
            })),
            ..small_format()
        }
    }

    /// A block of `value` in every voxel of its first channel, with
    /// `metadata` letters of metadata from a sequence LZ4 leaves as long as
    /// it was: a block of more metadata is a larger block, compressed or not.
    fn block_of(value: u8, metadata: usize) -> VoxelBuffer {
        let mut block = sample_block(value);
        if metadata != 0 {
            let mut state = u32::from(value).wrapping_mul(0x9e37_79b9) | 1;
            let mut text = String::with_capacity(metadata);
            for _ in 0..metadata {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                text.push(char::from(b'a' + (state >> 27) as u8 % 26));
            }
            block.set_block_metadata(crate::storage::MetadataValue::Text(text));
        }
        block
    }

    fn save_into(
        region: &mut RegionFile<MemoryFile>,
        slot: usize,
        block: &VoxelBuffer,
        codec: compressed_data::Compression,
    ) {
        let position = region.block_position_from_index(slot as u32);
        region.save_block(position, block, codec).unwrap();
    }

    /// A file of version 4, where `summed` is set, or one of version 3, with
    /// ten blocks of one to eleven sectors: in LZ4 and not, two overwritten
    /// where they lay and two by another number of sectors, and two slots
    /// empty. Its first block is in one sector, so its entry in the block
    /// table is `0x000001`: one flipped bit from empty.
    fn flips_region(summed: bool) -> RegionFile<MemoryFile> {
        use compressed_data::Compression::{Lz4, None};
        let mut rf = open_new_memory(flip_format(), summed);
        save_into(&mut rf, 0, &block_of(10, 0), None);
        save_into(&mut rf, 1, &block_of(11, 0), Lz4);
        save_into(&mut rf, 2, &block_of(12, 300), None);
        save_into(&mut rf, 3, &sized_block(13, true), Lz4);
        save_into(&mut rf, 4, &block_of(14, 0), None);
        save_into(&mut rf, 4, &block_of(24, 0), None);
        save_into(&mut rf, 5, &block_of(15, 700), None);
        save_into(&mut rf, 5, &block_of(25, 0), None);
        save_into(&mut rf, 6, &block_of(16, 0), None);
        save_into(&mut rf, 6, &block_of(26, 300), Lz4);
        save_into(&mut rf, 7, &sized_block(17, true), None);
        save_into(&mut rf, 9, &block_of(19, 100), Lz4);
        save_into(&mut rf, 10, &block_of(20, 50), None);
        rf
    }

    /// The file of `base` after a save of `block` into `slot` that stops
    /// once the device took `budget` changes of it, as a failed write leaves
    /// it.
    fn stopped_save(
        base: &RegionFile<MemoryFile>,
        slot: usize,
        block: &VoxelBuffer,
        codec: compressed_data::Compression,
        budget: usize,
    ) -> Vec<u8> {
        let bytes = base.file.as_ref().unwrap().data();
        let position = base.block_position_from_index(slot as u32);
        let mut live = faulted(bytes.to_vec(), budget);
        live.load_header().unwrap();
        assert!(live.save_block(position, block, codec).is_err());
        live.file.as_ref().unwrap().inner.data().to_vec()
    }

    #[test]
    fn a_block_whose_table_entry_is_lost_is_refused_until_it_is_saved_again() {
        use compressed_data::Compression::{self, Lz4};
        // A block in the first sector, of one sector and of two: each entry
        // in the block table is one flipped bit from empty.
        for (first, bit) in [(block_of(10, 0), 0), (block_of(10, 50), 1)] {
            let mut base = open_new_memory(flip_format(), true);
            save_into(&mut base, 0, &first, Compression::None);
            save_into(&mut base, 1, &block_of(11, 0), Lz4);
            assert_eq!(base.header.blocks[0], RegionBlockInfo::new(0, 1 << bit));
            let committed = base.file.as_ref().unwrap().data().to_vec();
            // The same damage under the record of a save in flight.
            let in_flight = stopped_save(&base, 1, &block_of(34, 0), Compression::None, 4);
            assert_eq!(reopen(&in_flight).pending, Some(1));
            for bytes in [&committed, &in_flight] {
                let mut damaged = bytes.clone();
                damaged[base.slot_offset(0) as usize] ^= 1 << bit;
                let mut rf = reopen(&damaged);
                assert_eq!(rf.header.lost, [0]);
                assert!(!rf.has_block(Vector3i::zero()));
                let refused = Err(lost_entry(Vector3i::zero()));
                assert_eq!(read(&mut rf, 0), refused);
                assert_eq!(value(&mut rf, 1), Some(11));
                // Reading wrote nothing.
                assert_eq!(rf.file.as_ref().unwrap().data(), damaged);
                // The same through a file on disk.
                let path = temp_path("lost-entry");
                std::fs::write(&path, &damaged).unwrap();
                let mut on_disk = RegionFile::open(&path, false).unwrap();
                std::fs::remove_file(&path).unwrap();
                assert_eq!(read(&mut on_disk, 0), refused);
                // A block saved into the slot takes it back, and the other
                // block is as it was.
                save_into(&mut rf, 0, &block_of(40, 0), Compression::None);
                assert!(rf.header.lost.is_empty());
                let mut again = reopen(rf.file.as_ref().unwrap().data());
                assert!(again.header.lost.is_empty());
                assert_eq!(value(&mut again, 0), Some(40));
                assert_eq!(value(&mut again, 1), Some(11));
            }
        }
    }

    #[test]
    fn an_append_that_stopped_before_the_entry_of_its_slot_leaves_no_lost_entry() {
        use compressed_data::Compression::{self, Lz4};
        // A slot with a sum and no entry, and the block the sum is of in the
        // first sector: what an append into an empty file leaves when it
        // stops after the sum of its block. The block is staged, not lost:
        // the slot reads as empty.
        let empty = open_new_memory(flip_format(), true);
        let staged = stopped_save(&empty, 3, &block_of(30, 0), Compression::None, 7);
        let mut rf = reopen(&staged);
        assert_eq!(rf.header.blocks[3], RegionBlockInfo::EMPTY);
        assert_ne!(rf.header.sums[3], 0);
        assert!(rf.header.lost.is_empty());
        assert_eq!(read(&mut rf, 3), Ok(None));
        // The next save cuts the staged block away. The slot keeps its sum,
        // and reads as empty as before.
        save_into(&mut rf, 1, &block_of(31, 0), Compression::None);
        assert_eq!(
            rf.file.as_ref().unwrap().len().unwrap(),
            rf.sector_offset(1)
        );
        let mut again = reopen(rf.file.as_ref().unwrap().data());
        assert!(again.header.lost.is_empty());
        assert_eq!(read(&mut again, 3), Ok(None));
        assert_eq!(value(&mut again, 1), Some(31));

        // With its record damaged, the staged block is a block in the first
        // sector under the sum of a slot with no entry, and bytes after it:
        // not a lost entry, whose file ends where the sectors of its block
        // do.
        let mut damaged = staged.clone();
        *damaged.last_mut().unwrap() ^= 0xff;
        let mut rf = reopen(&damaged);
        assert!(rf.header.lost.is_empty());
        assert_eq!(read(&mut rf, 3), Ok(None));

        // The same append into a file whose first sector is under an entry.
        let base = flips_region(true);
        let staged = stopped_save(&base, 8, &block_of(38, 200), Lz4, 7);
        let mut rf = reopen(&staged);
        assert_eq!(rf.header.blocks[8], RegionBlockInfo::EMPTY);
        assert_ne!(rf.header.sums[8], 0);
        assert!(rf.header.lost.is_empty());
        assert_eq!(read(&mut rf, 8), Ok(None));
    }

    #[test]
    fn a_lost_entry_is_found_where_its_block_is_the_only_one_of_the_file() {
        use compressed_data::Compression;
        // The only block of a file, in the first sector, of one sector and
        // of two: once its entry is lost, no entry names a block.
        for (metadata, bit) in [(0, 0), (50, 1)] {
            let mut alone = open_new_memory(flip_format(), true);
            let block = block_of(10, metadata);
            save_into(&mut alone, 5, &block, Compression::None);
            assert_eq!(alone.header.blocks[5], RegionBlockInfo::new(0, 1 << bit));
            let position = alone.block_position_from_index(5);
            let refused = Err(lost_entry(position));
            let whole = alone.file.as_ref().unwrap().data().to_vec();
            let data = alone.blocks_begin_offset as usize;
            let length = u32::from_le_bytes(whole[data..data + 4].try_into().unwrap()) as usize;
            // The file as a writer that omits the padding of the last
            // sector leaves it.
            let unpadded = whole[..data + 4 + length].to_vec();
            // The record of an overwrite of the block itself stands, and
            // names the entry the slot no longer has.
            let in_flight = stopped_save(&alone, 5, &block_of(34, metadata), Compression::None, 4);
            assert_eq!(reopen(&in_flight).pending, Some(5));
            for bytes in [&whole, &unpadded, &in_flight] {
                // Undamaged, each reads the block.
                let mut undamaged = reopen(bytes);
                assert!(undamaged.header.lost.is_empty());
                assert_eq!(value(&mut undamaged, 5), Some(10));
                let mut damaged = bytes.clone();
                damaged[alone.slot_offset(5) as usize] ^= 1 << bit;
                let mut rf = reopen(&damaged);
                assert_eq!(rf.sector_end, 0);
                assert_eq!(rf.header.lost, [5]);
                assert!(!rf.has_block(position));
                assert_eq!(read(&mut rf, 5), refused);
                // A block saved into the slot takes it back.
                save_into(&mut rf, 5, &block_of(40, metadata), Compression::None);
                assert!(rf.header.lost.is_empty());
                assert_eq!(value(&mut rf, 5), Some(40));
                let mut again = reopen(rf.file.as_ref().unwrap().data());
                assert!(again.header.lost.is_empty());
                assert_eq!(value(&mut again, 5), Some(40));
            }
        }
    }

    #[test]
    fn same_size_neighbor_must_not_erase_the_only_undo_for_a_lost_slot() {
        use compressed_data::Compression;
        let mut base = open_new_memory(flip_format(), true);
        save_into(&mut base, 0, &block_of(10, 0), Compression::None);
        save_into(&mut base, 1, &block_of(11, 0), Compression::None);
        // Interrupt between changing the payload and its checksum. A bit
        // flip then makes the first slot appear vacant. The old payload is
        // in the tail a second in-place overwrite would have to truncate.
        let mut bytes = stopped_save(&base, 0, &block_of(34, 0), Compression::None, 6);
        bytes[base.slot_offset(0) as usize] ^= 1;
        let mut region = reopen(&bytes);
        let neighbor = region.block_position_from_index(1);
        assert_eq!(
            region.save_block(neighbor, &block_of(12, 0), Compression::None),
            Err(lost_entry(Vector3i::zero()))
        );
        assert_eq!(region.file.as_ref().unwrap().data(), bytes);
        let mut reopened = reopen(region.file.as_ref().unwrap().data());
        assert_eq!(read(&mut reopened, 0), Err(lost_entry(Vector3i::zero())));
        assert_eq!(value(&mut reopened, 1), Some(11));
    }

    #[test]
    fn unrelated_saves_preserve_a_lost_entry_until_it_is_repaired() {
        use compressed_data::Compression;

        for another_block in [false, true] {
            let mut base = open_new_memory(flip_format(), true);
            save_into(&mut base, 0, &block_of(10, 0), Compression::None);
            if another_block {
                save_into(&mut base, 1, &block_of(11, 0), Compression::None);
            }
            let mut damaged = base.file.as_ref().unwrap().data().to_vec();
            damaged[base.slot_offset(0) as usize] ^= 1;
            let mut rf = reopen(&damaged);
            let position = rf.block_position_from_index(1);
            // Without another block this appends; with one it would compact
            // the file on resizing, losing the unreferenced first sector.
            assert_eq!(
                rf.save_block(position, &block_of(40, 200), Compression::None),
                Err(lost_entry(Vector3i::zero()))
            );
            assert_eq!(rf.file.as_ref().unwrap().data(), damaged);
            let mut again = reopen(rf.file.as_ref().unwrap().data());
            assert_eq!(read(&mut again, 0), Err(lost_entry(Vector3i::zero())));
            save_into(&mut again, 0, &block_of(30, 0), Compression::None);
            save_into(&mut again, 1, &block_of(40, 200), Compression::None);
            let mut reopened = reopen(again.file.as_ref().unwrap().data());
            assert_eq!(value(&mut reopened, 0), Some(30));
            assert_eq!(value(&mut reopened, 1), Some(40));
        }
    }

    #[test]
    fn a_misdirected_overwrite_entry_is_refused_and_can_be_repaired_by_resize() {
        use compressed_data::Compression;

        let mut base = open_new_memory(flip_format(), true);
        save_into(&mut base, 0, &block_of(10, 0), Compression::None);
        let mut damaged = stopped_save(&base, 0, &block_of(11, 0), Compression::None, 4);
        // The journal knows the old allocation was one sector. Flipping the
        // count to three keeps the entry present and its payload intact, so
        // validating the payload checksum alone would miss this damage.
        damaged[base.slot_offset(0) as usize] ^= 2;
        let mut rf = reopen(&damaged);
        assert!(rf.has_block(Vector3i::zero()));
        assert_eq!(rf.header.lost, [0]);
        assert_eq!(read(&mut rf, 0), Err(lost_entry(Vector3i::zero())));
        save_into(&mut rf, 0, &block_of(30, 50), Compression::None);
        assert!(rf.header.lost.is_empty());
        assert_eq!(value(&mut rf, 0), Some(30));
        let mut reopened = reopen(rf.file.as_ref().unwrap().data());
        assert_eq!(value(&mut reopened, 0), Some(30));
    }

    /// A block as a read answers it: every voxel of every channel, and the
    /// metadata of the block.
    type Answer = (Vec<u64>, crate::storage::MetadataValue);

    fn snapshot(block: &VoxelBuffer) -> Answer {
        let mut voxels = Vec::new();
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    for channel in 0..MAX_CHANNELS {
                        voxels.push(block.get_voxel(x, y, z, channel));
                    }
                }
            }
        }
        (voxels, block.block_metadata().clone())
    }

    /// What the read of one slot answers: the block, `None` where the slot
    /// is empty, or the error of the read.
    type Reading = Result<Option<Answer>, RegionError>;

    /// What reading the file in `bytes`, of either version, answers: whether
    /// its palette is `palette`, and each slot.
    fn read_file(
        bytes: &[u8],
        palette: &Option<[Color8; 256]>,
    ) -> Result<(bool, Vec<Reading>), RegionError> {
        let mut rf = on(bytes.to_vec());
        rf.load_header()?;
        let same_palette = rf.format().palette == *palette;
        let mut answers: Vec<Reading> = Vec::with_capacity(rf.header_block_count());
        for slot in 0..rf.header_block_count() {
            let mut block = VoxelBuffer::new(Allocator::Default);
            let position = rf.block_position_from_index(slot as u32);
            answers.push(match rf.load_block(position, &mut block) {
                Ok(()) => Ok(Some(snapshot(&block))),
                Err(RegionError::BlockNotFound) => Ok(None),
                Err(error) => Err(error),
            });
        }
        Ok((same_palette, answers))
    }

    /// Where the significant bytes of the file in `bytes` lie, of version 4
    /// where `summed` is set and of version 3 where it is not: the bytes a
    /// flipped bit of which the version answers for.
    ///
    /// A file of version 4: from its version to the end of its two tables,
    /// the length and the payload of every block, and the record of a save
    /// in flight where the file ends with one. The zero padding of a sector
    /// is left out: damage there changes nothing a read answers.
    ///
    /// A file of version 3 keeps no sum, and answers for its record alone:
    /// the backup of an overwrite or the block of an append, and the footer
    /// of the record, where the file ends with one. The rest of such a file
    /// is under no sum, its format and palette, its block table and every
    /// payload: damage there changes a block or the palette without an
    /// error, which is what version 4 adds its sums for, and no flip there
    /// is made here. The hash of the record takes the words of the footer
    /// and the backup of an overwrite. The block of an append is under no
    /// hash: it is out of every read's way while the record stands, and a
    /// flip in it changes nothing a read answers.
    fn significant_ranges(bytes: &[u8], summed: bool) -> Vec<std::ops::Range<usize>> {
        let rf = reopen(bytes);
        let slots = rf.header_block_count();
        let sector = rf.header.format.sector_size as usize;
        let table = rf.blocks_begin_offset as usize;
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        // A length and the bytes it announces, from the start of a slot.
        let payload = |ranges: &mut Vec<_>, at: usize| {
            let range = at..at + 4 + word(at);
            if !ranges.contains(&range) {
                ranges.push(range);
            }
        };
        let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
        if summed {
            ranges.push(MAGIC.len()..table);
            for slot in 0..slots {
                let entry = word(table - (slots - slot) * 4);
                if entry != 0 {
                    payload(&mut ranges, table + (entry >> 8) * sector);
                }
            }
        }
        let footer = bytes.len() - journal_footer_size(summed);
        if bytes[footer..].starts_with(journal_magic(summed)) {
            // The backup of an overwrite, or the block of an append: as many
            // sectors as the record says, then the record.
            payload(&mut ranges, footer - word(footer + 24) * sector);
            ranges.push(footer..bytes.len());
        }
        ranges
    }

    /// A file as its bits are flipped: its state, the slot whose save its
    /// record stands for where one does, and its bytes.
    type FlipState = (&'static str, Option<usize>, Vec<u8>);

    /// The file of version 4 whose bits are flipped, and the states it is
    /// taken in, each as its name says. It is taken whole, and as each of
    /// seven interrupted saves leaves it: an overwrite stopped once its
    /// record stands, after its new block is written, inside the sum of that
    /// block and inside its record, and an append stopped once its record
    /// stands, after the sum of its new block and inside the entry of its
    /// slot. Then a file with one block, whole and under the record of its
    /// own overwrite, where no entry names a block once the entry of that
    /// block is lost; and the whole file with the padding of its last sector
    /// omitted, as an older writer leaves it.
    ///
    /// Each file is as its name says. The overwrite of slot 4 keeps its old
    /// block where it lay until the new one is written over it, and the sum
    /// in the table until the new one is; the append into slot 8 writes the
    /// sum of its block before the entry of the slot.
    fn flip_states_of_version_4() -> (RegionFile<MemoryFile>, Vec<FlipState>) {
        use compressed_data::Compression::{self, Lz4};
        let base = flips_region(true);
        let palette = base.format().palette;
        assert!(palette.is_some());
        assert_eq!(
            base.header
                .blocks
                .iter()
                .filter(|bi| bi.is_present())
                .count(),
            10
        );
        let sizes: std::collections::BTreeSet<u32> = base
            .header
            .blocks
            .iter()
            .map(|bi| bi.sector_count())
            .collect();
        assert!(sizes.len() >= 5, "{sizes:?}");
        assert_eq!(base.header.blocks[0], RegionBlockInfo::new(0, 1));

        let over = block_of(34, 0);
        let appended = block_of(38, 200);
        let mut states: Vec<FlipState> = vec![
            (
                "every save complete",
                None,
                base.file.as_ref().unwrap().data().to_vec(),
            ),
            (
                "an overwrite stopped once its record stands",
                Some(4),
                stopped_save(&base, 4, &over, Compression::None, 4),
            ),
            (
                "an overwrite stopped after its new block is written",
                Some(4),
                stopped_save(&base, 4, &over, Compression::None, 6),
            ),
            (
                "an overwrite stopped inside the sum of its new block",
                Some(4),
                stopped_save(&base, 4, &over, Compression::None, 7),
            ),
            (
                "an append stopped once its record stands",
                None,
                stopped_save(&base, 8, &appended, Lz4, 6),
            ),
            (
                "an append stopped after the sum of its new block",
                None,
                stopped_save(&base, 8, &appended, Lz4, 7),
            ),
            (
                "an append stopped inside the entry of its slot",
                Some(8),
                stopped_save(&base, 8, &appended, Lz4, 8),
            ),
        ];
        // The same for a file with one block, where no entry names a block
        // once the entry of that block is lost.
        let mut alone = open_new_memory(flip_format(), true);
        save_into(&mut alone, 5, &block_of(10, 0), Compression::None);
        assert_eq!(alone.header.blocks[5], RegionBlockInfo::new(0, 1));
        states.push((
            "a file with one block",
            None,
            alone.file.as_ref().unwrap().data().to_vec(),
        ));
        states.push((
            "its overwrite stopped once its record stands",
            Some(5),
            stopped_save(&alone, 5, &block_of(34, 0), Compression::None, 4),
        ));
        // An overwrite stopped inside its record: the backup of its old
        // block is in the file, the footer of the record is not.
        let torn = stopped_save(&base, 4, &over, Compression::None, 2);
        assert!(!torn[torn.len() - journal_footer_size(true)..].starts_with(SUMMED_JOURNAL_MAGIC));
        states.push(("an overwrite stopped inside its record", None, torn));
        // The whole file with the padding of its last sector omitted, as an
        // older writer leaves it.
        let last = base
            .header
            .blocks
            .iter()
            .copied()
            .filter(|bi| bi.is_present())
            .max_by_key(|bi| bi.sector_index())
            .unwrap();
        let at = base.sector_offset(last.sector_index()) as usize;
        let whole = &states[0].2;
        let length = u32::from_le_bytes(whole[at..at + 4].try_into().unwrap()) as usize;
        states.push((
            "a file whose last sector omits its padding",
            None,
            whole[..at + 4 + length].to_vec(),
        ));
        // Each file is as its name says. The overwrite of slot 4 keeps its
        // old block where it lay until the new one is written over it, and
        // the sum in the table until the new one is; the append into slot 8
        // writes the sum of its block before the entry of the slot.
        let sums = before_block_sums(&states[0].2);
        let word =
            |bytes: &[u8], at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let encoded = |block: &VoxelBuffer, codec| {
            let mut encoded = Vec::new();
            block_serializer::serialize_and_compress(block, &mut encoded, codec).unwrap();
            encoded
        };
        let new_over = encoded(&over, Compression::None);
        let whole = 4 + new_over.len();
        let place = base.sector_offset(base.header.blocks[4].sector_index()) as usize;
        let old_sum = word(&states[0].2, sums + 4 * 4);
        let new_over_sum = crc32c(&new_over);
        for (state, sum) in [(1, old_sum), (2, old_sum), (3, new_over_sum)] {
            let bytes = &states[state].2;
            let held = &bytes[place..place + whole];
            let new_block =
                held[..4] == (new_over.len() as u32).to_le_bytes() && held[4..] == new_over;
            // The old block stays where it lay while the record stands alone.
            assert_eq!(new_block, state != 1, "{}", states[state].0);
            let in_table = word(bytes, sums + 4 * 4);
            // The old sum stays until the new one is written over it, in one
            // piece or not.
            if state == 3 {
                assert_ne!(in_table, old_sum, "{}", states[state].0);
                assert_ne!(in_table, new_over_sum, "{}", states[state].0);
            } else {
                assert_eq!(in_table, sum, "{}", states[state].0);
            }
        }
        let new_append_sum = crc32c(&encoded(&appended, Lz4));
        // The entry of the slot is written with the index of the block first.
        let half = base.sector_end << 8;
        for (state, entry, sum) in [(4, 0, 0), (5, 0, new_append_sum), (6, half, new_append_sum)] {
            let bytes = &states[state].2;
            let entry_at = base.slot_offset(8) as usize;
            assert_eq!(word(bytes, entry_at), entry, "{}", states[state].0);
            let in_table = word(bytes, sums + 8 * 4);
            if state == 4 {
                // The sum is half written.
                assert_ne!(in_table, new_append_sum, "{}", states[state].0);
                assert_ne!(in_table, 0, "{}", states[state].0);
            } else {
                assert_eq!(in_table, sum, "{}", states[state].0);
            }
        }
        (base, states)
    }

    /// The file of version 3 whose bits are flipped, and the states it is
    /// taken in, each as its name says. Such a file answers for its record
    /// alone, so it is taken only where one stands, under the saves that
    /// leave one in a file without sums: an overwrite stopped once its
    /// record stands, an append stopped once its record stands and inside
    /// the entry of its slot, and a file with one block under the record of
    /// its own overwrite. An overwrite that has written its new block over
    /// the old one is not among them: once its record is damaged the save
    /// reads as finished, and the file keeps no sum under which to refuse
    /// the new block.
    ///
    /// Each file is as its name says. The old block of an overwrite keeps
    /// its place while its record stands, and the record holds a copy of it;
    /// the entry of the slot of an append is empty while the record stands
    /// alone, and half written where the save stopped inside it.
    fn flip_states_of_version_3() -> (RegionFile<MemoryFile>, Vec<FlipState>) {
        use compressed_data::Compression::{self, Lz4};
        let base = flips_region(false);
        assert_eq!(base.header.version, FORMAT_VERSION);
        let over = block_of(34, 0);
        let appended = block_of(38, 200);
        let mut alone = open_new_memory(flip_format(), false);
        save_into(&mut alone, 5, &block_of(10, 0), Compression::None);
        assert_eq!(alone.header.blocks[5], RegionBlockInfo::new(0, 1));
        let states: Vec<FlipState> = vec![
            (
                "an overwrite stopped once its record stands",
                Some(4),
                stopped_save(&base, 4, &over, Compression::None, 4),
            ),
            (
                "an append stopped once its record stands",
                None,
                stopped_save(&base, 8, &appended, Lz4, 6),
            ),
            (
                "an append stopped inside the entry of its slot",
                Some(8),
                stopped_save(&base, 8, &appended, Lz4, 8),
            ),
            (
                "a file with one block, under the record of its overwrite",
                Some(5),
                stopped_save(&alone, 5, &block_of(34, 0), Compression::None, 4),
            ),
        ];
        let word =
            |bytes: &[u8], at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
        let sector = base.header.format.sector_size as usize;
        for (state, rf, slot, value) in [(0usize, &base, 4usize, 24u64), (3, &alone, 5, 10)] {
            let bytes = &states[state].2;
            // The record ends the file, and names the slot and its entry.
            let footer = bytes.len() - journal_footer_size(false);
            assert!(bytes[footer..].starts_with(JOURNAL_MAGIC));
            assert_eq!(word(bytes, footer + 16) as usize, slot);
            let held = rf.header.blocks[slot];
            assert_eq!(word(bytes, footer + 20), held.data);
            assert_eq!(word(bytes, footer + 24), held.sector_count());
            // The old block keeps its place, and the record holds a copy.
            let place = rf.sector_offset(held.sector_index()) as usize;
            let whole = held.sector_count() as usize * sector;
            let old = &rf.file.as_ref().unwrap().data()[place..place + whole];
            assert_eq!(&bytes[place..place + whole], old, "{}", states[state].0);
            assert_eq!(&bytes[footer - whole..footer], old, "{}", states[state].0);
            // The slot reads the old block, from the record.
            assert_eq!(
                read(&mut reopen(bytes), slot as u32),
                Ok(Some(value)),
                "{}",
                states[state].0
            );
        }
        // The entry of the slot of the append is not written while the record
        // stands alone, and half written where the save stopped inside it.
        // The block of the append is in the record, out of sight either way.
        for (state, entry) in [(1usize, 0u32), (2, base.sector_end << 8)] {
            let bytes = &states[state].2;
            assert_eq!(
                word(bytes, base.slot_offset(8) as usize),
                entry,
                "{}",
                states[state].0
            );
            assert_eq!(read(&mut reopen(bytes), 8), Ok(None), "{}", states[state].0);
            let footer = bytes.len() - journal_footer_size(false);
            assert!(bytes[footer..].starts_with(JOURNAL_MAGIC));
            assert_eq!(word(bytes, footer + 16) as usize, 8);
            assert_eq!(word(bytes, footer + 20), 0);
        }
        (base, states)
    }

    /// What comes of flipping every bit of every significant byte of the
    /// files in `states`.
    #[derive(Default)]
    struct Flips {
        /// The bits flipped.
        count: usize,
        /// The flips a read answered with an error.
        refused: usize,
        /// The flips no read answered any other way.
        same: usize,
        /// The flips after which the file has another palette.
        palette_changes: usize,
        /// The flips that changed a block, or the palette, without an error.
        undetected: Vec<String>,
    }

    /// Flip every bit of every significant byte (`significant_ranges`) of
    /// the files in `states`, of version 4 where `summed` is set and of
    /// version 3 where it is not, and read the file after each. A flip is
    /// noticed where a read answers an error; one that no read answers is
    /// counted where a block or the palette differs without one.
    fn flip_every_bit(
        summed: bool,
        states: &[FlipState],
        palette: &Option<[Color8; 256]>,
    ) -> Flips {
        let mut flips = Flips::default();
        for (name, pending, bytes) in states {
            assert_eq!(reopen(bytes).pending, *pending, "{name}");
            let (was_palette, was) = read_file(bytes, palette).expect("a file reads whole");
            assert!(was_palette);
            for range in significant_ranges(bytes, summed) {
                for at in range {
                    for bit in 0..8 {
                        let mut damaged = bytes.clone();
                        damaged[at] ^= 1 << bit;
                        flips.count += 1;
                        let Ok((is_palette, answers)) = read_file(&damaged, palette) else {
                            flips.refused += 1;
                            continue;
                        };
                        // A slot that reads whole and answers another block,
                        // or another emptiness, than it did.
                        let changed: Vec<usize> = answers
                            .iter()
                            .zip(&was)
                            .enumerate()
                            .filter(|(_, (got, was))| got.is_ok() && got != was)
                            .map(|(slot, _)| slot)
                            .collect();
                        flips.palette_changes += usize::from(!is_palette);
                        if !changed.is_empty() || !is_palette {
                            flips.undetected.push(format!(
                                "{name}: byte {at}, bit {bit}: \
                                 slots {changed:?}, palette {is_palette}"
                            ));
                        } else if answers.iter().any(Result::is_err) {
                            flips.refused += 1;
                        } else {
                            flips.same += 1;
                        }
                    }
                }
            }
        }
        flips
    }

    /// Every bit of every significant byte of a file of version 4, and of
    /// the bytes a file of version 3 answers for, flipped: the file is
    /// refused, or it answers the same blocks and the same palette. The
    /// files and the states they are taken in are those of
    /// `flip_states_of_version_4` and `flip_states_of_version_3`, and what
    /// is significant in each is `significant_ranges`.
    ///
    /// The file of version 3 has no sum of a header and none of a block, and
    /// its record's hash is what stands between a flipped bit in the backup
    /// of an overwrite and that bit read as a block. Prints the counts of
    /// each version, to be read without `--nocapture`.
    ///
    /// Run: `cargo test -p voxel-core single_bit_flips`, and with `--release`.
    #[test]
    fn single_bit_flips_in_a_file_of_version_3_or_4_are_refused_or_change_nothing() {
        for summed in [true, false] {
            let (base, states) = if summed {
                flip_states_of_version_4()
            } else {
                flip_states_of_version_3()
            };
            let palette = base.format().palette;
            assert!(palette.is_some());
            let flips = flip_every_bit(summed, &states, &palette);
            let report = format!(
                "version {}: {} flips, {} undetected, {} palette changes",
                base.header.version,
                flips.count,
                flips.undetected.len(),
                flips.palette_changes
            );
            // The harness captures what a passing test prints with `eprintln!`.
            let _ = std::io::Write::write_fmt(
                &mut std::io::stderr(),
                format_args!(
                    "{report}: {} refused, {} changed nothing\n",
                    flips.refused, flips.same
                ),
            );
            // A file of version 3 is taken where its record stands only, so
            // fewer of its bits are flipped than of a file of version 4.
            assert!(
                flips.count >= if summed { 10_000 } else { 5_000 },
                "{report}"
            );
            assert!(
                flips.undetected.is_empty(),
                "{report}\n{}",
                flips
                    .undetected
                    .iter()
                    .take(20)
                    .map(String::as_str)
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            assert_eq!(flips.palette_changes, 0, "{report}");
        }
    }
}
