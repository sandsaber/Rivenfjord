//! `RegionFile` — on-disk voxel block archive.
//!
//! Ported from `streams/region/region_file.{h,cpp}`. A region file stores up
//! to `region_size³` voxel blocks in a sector-based sparse layout: a header
//! with a lookup table (LUT) maps each block position to a sector range, and
//! each stored block is a length-prefixed `block_serializer` payload (optionally
//! LZ4/ZSTD-compressed) padded up to a sector boundary.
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
    RegionBlockInfo, RegionFormat, FIXED_HEADER_DATA_SIZE, FORMAT_VERSION,
    FORMAT_VERSION_CHECKSUMMED, HEADER_CHECKSUM_SIZE, MAGIC, MAGIC_AND_VERSION_SIZE,
    MAX_SECTOR_COUNT, PALETTE_SIZE_IN_BYTES,
};
use crate::streams::{block_serializer, compressed_data, DecodeLimits};

/// Why a region operation failed. Mirrors the C++ `Error` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegionError {
    /// The requested region file does not exist.
    NotFound(String),
    /// Filesystem/IO failure (open, read, write, seek).
    Io(String),
    /// File exists but is not a valid region file (bad magic, truncated).
    BadHeader(String),
    /// On-disk version is not supported (v2 needs migration, which is
    /// deferred; v3 is written and v4 is read).
    UnsupportedVersion(u8),
    /// A checksum the file carries is not the sum of the bytes it was taken
    /// over: that part of the file is damaged.
    Checksum { part: ChecksumPart },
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
            RegionError::Io(m) => write!(f, "region io error: {m}"),
            RegionError::BadHeader(m) => write!(f, "region bad header: {m}"),
            RegionError::UnsupportedVersion(v) => {
                write!(f, "region unsupported version {v}")
            }
            RegionError::Checksum { part } => {
                write!(f, "region {part} checksum mismatch")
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
    /// The header before its block table: the version, the format and the
    /// palette.
    Header,
}

impl std::fmt::Display for ChecksumPart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Header => write!(f, "header"),
        }
    }
}

/// In-memory header: version + format + the block lookup table.
struct Header {
    version: u8,
    format: RegionFormat,
    /// One entry per block slot, indexed by ZXY position.
    blocks: Vec<RegionBlockInfo>,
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
/// implement a `FileLocker`-based coordination layer.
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
            },
            sector_end: 0,
            pending: None,
            blocks_begin_offset: 0,
        }
    }

    /// Whether a file is currently open.
    pub fn is_open(&self) -> bool {
        self.file.is_some()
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
    /// format, the palette, the checksum where the version keeps one, then
    /// the block table.
    fn header_bytes(&self, blocks: &[RegionBlockInfo]) -> Result<Vec<u8>, RegionError> {
        let header_size = self.header_size()?;
        let mut buf: Vec<u8> = Vec::with_capacity(header_size);
        buf.extend_from_slice(MAGIC);
        buf.push(self.header.version);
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
        if self.header.version == FORMAT_VERSION_CHECKSUMMED {
            // From the version to the end of the palette: what the sum follows.
            let sum = crc32c(&buf[MAGIC.len()..]);
            buf.extend_from_slice(&sum.to_le_bytes());
        }
        // LUT: each RegionBlockInfo is a little-endian u32.
        for bi in blocks {
            buf.extend_from_slice(&bi.data.to_le_bytes());
        }

        debug_assert_eq!(buf.len(), header_size);
        Ok(buf)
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
        let bytes = self.header_bytes(&self.header.blocks)?;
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
        self.header.version = version;
        self.blocks_begin_offset = expected_header_size as u64;
        let pending = self.read_journal(file_len)?;
        self.validate_lut(file_len)?;
        self.pending = pending;
        self.sector_end = self
            .header
            .blocks
            .iter()
            .map(|bi| bi.sector_index() + bi.sector_count())
            .max()
            .unwrap_or(0);
        Ok(())
    }

    fn validate_lut(&self, file_len: u64) -> Result<(), RegionError> {
        let sector_size = self.header.format.sector_size as u64;
        let data_len = file_len.saturating_sub(self.blocks_begin_offset);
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

    fn sector_offset(&self, sector: u32) -> u64 {
        self.blocks_begin_offset + u64::from(sector) * u64::from(self.header.format.sector_size)
    }

    /// The footer must follow one *additional* allocation, beyond all
    /// committed sectors. Ordinary v3 payloads and padding can end in any
    /// bytes, including the magic. Never interpret them as a rollback record.
    fn read_journal(&mut self, len: u64) -> Result<Option<usize>, RegionError> {
        if len < self.blocks_begin_offset + FOOTER_SIZE as u64 {
            return Ok(None);
        }
        let offset = len - FOOTER_SIZE as u64;
        let mut bytes = [0; FOOTER_SIZE];
        let file = opened(&mut self.file, "read_journal")?;
        file.seek(offset).map_err(io)?;
        read_exact(file, &mut bytes).map_err(io)?;
        if !bytes.starts_with(JOURNAL_MAGIC) {
            return Ok(None);
        }
        let word = |i| u32::from_le_bytes([bytes[i], bytes[i + 1], bytes[i + 2], bytes[i + 3]]);
        let slot = word(16) as usize;
        let old = RegionBlockInfo { data: word(20) };
        let count = word(24);
        let Some(&actual) = self.header.blocks.get(slot) else {
            return Ok(None);
        };
        if !actual.is_present() || !(1..=MAX_SECTOR_COUNT).contains(&count) {
            return Ok(None);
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
            return Ok(None);
        }
        let mut backup = Vec::new();
        if old.is_present() {
            if old != actual || old.sector_count() != count {
                return Ok(None);
            }
            let start = self.sector_offset(prior_end);
            backup.resize((offset - start) as usize, 0);
            let file = opened(&mut self.file, "read_journal")?;
            file.seek(start).map_err(io)?;
            read_exact(file, &mut backup).map_err(io)?;
        } else {
            let Ok(entry) = RegionBlockInfo::try_new(prior_end, count) else {
                return Ok(None);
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
                return Ok(None);
            }
        }
        if bytes != journal_footer(slot, old, count, &backup) {
            return Ok(None);
        }
        self.header.blocks[slot] = old;
        Ok(Some(slot))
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
        if !bi.is_present() {
            return Err(RegionError::BlockNotFound);
        }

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

    pub(super) fn save_block_payload(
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
        file.set_len(end + FOOTER_SIZE as u64).map_err(io)?;
        file.seek(start).map_err(io)?;
        if old.is_present() {
            file.write(&backup).map_err(io)?;
        } else {
            write_payload(file, payload, allocation).map_err(io)?;
        }
        file.write(&journal_footer(slot, old, count, &backup))
            .map_err(io)?;
        file.flush().map_err(io)?;
        self.pending = Some(slot);
        let commit = if old.is_present() {
            file.seek(block_offset)
                .and_then(|()| write_payload(file, payload, allocation))
        } else {
            file.seek(slot_offset)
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
        let header = self.header_bytes(&blocks)?;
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
        let mut rf = Self::with_format(format)?;
        match StdVoxelFile::open_rw(path) {
            Ok(file) => {
                rf.file = Some(file);
                rf.load_header()?;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && create_if_not_found => {
                rf.blocks_begin_offset = rf.header_size()? as u64;
                let bytes = rf.header_bytes(&rf.header.blocks)?;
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
const FOOTER_SIZE: usize = 32;

/// Bind the rollback address to its original bytes. Appends have no backup:
/// their only undo operation is to clear the previously empty LUT cell.
fn journal_footer(
    slot: usize,
    old: RegionBlockInfo,
    count: u32,
    backup: &[u8],
) -> [u8; FOOTER_SIZE] {
    let mut bytes = [0; FOOTER_SIZE];
    bytes[..16].copy_from_slice(JOURNAL_MAGIC);
    bytes[16..20].copy_from_slice(&(slot as u32).to_le_bytes());
    bytes[20..24].copy_from_slice(&old.data.to_le_bytes());
    bytes[24..28].copy_from_slice(&count.to_le_bytes());
    let hash = bytes[..28]
        .iter()
        .chain(backup)
        .fold(0x811c9dc5u32, |hash, byte| {
            (hash ^ u32::from(*byte)).wrapping_mul(0x01000193)
        });
    bytes[28..].copy_from_slice(&hash.to_le_bytes());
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

    /// A handle on the given bytes whose header is not read yet.
    fn on(bytes: Vec<u8>) -> RegionFile<MemoryFile> {
        let mut file = RegionFile::with_format(small_format()).unwrap();
        file.file = Some(MemoryFile::with_data(bytes));
        file
    }

    /// The file `v3` holds, written as version 4 keeps the same header:
    /// version 4, and after the palette the CRC-32C of the bytes from the
    /// version to there. The table and the blocks follow as they were.
    fn as_version_4(v3: &RegionFile<MemoryFile>) -> Vec<u8> {
        let bytes = v3.file.as_ref().unwrap().data();
        let table = v3.slot_offset(0) as usize;
        let mut proven = vec![FORMAT_VERSION_CHECKSUMMED];
        proven.extend_from_slice(&bytes[MAGIC_AND_VERSION_SIZE..table]);
        let mut written = Vec::with_capacity(bytes.len() + HEADER_CHECKSUM_SIZE);
        written.extend_from_slice(MAGIC);
        written.extend_from_slice(&proven);
        written.extend_from_slice(&crc32c(&proven).to_le_bytes());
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

    fn sized_block(v: u8, large: bool) -> VoxelBuffer {
        let mut block = sample_block(v);
        if large {
            block.set_block_metadata(crate::storage::MetadataValue::Text("x".repeat(600)));
        }
        block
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
        let footer = journal_footer(0, RegionBlockInfo::EMPTY, 1, &[]);
        let mut metadata = vec![0; 23];
        metadata.extend(footer);
        metadata.extend([0; 16]);
        let mut block = sample_block(44);
        block.set_block_metadata(crate::storage::MetadataValue::Bytes(metadata));
        let mut encoded = Vec::new();
        block_serializer::serialize_and_compress(&block, &mut encoded, codec).unwrap();
        // The size prefix and 60 bytes of payload put this metadata at
        // a potential footer boundary after one extra sector.
        assert_eq!(&encoded[60..92], footer);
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
        staged.extend(journal_footer(0, RegionBlockInfo::EMPTY, 1, &[]));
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
        bytes[offset..].copy_from_slice(&journal_footer(0, RegionBlockInfo::EMPTY, 1, &[]));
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
        bytes.extend(journal_footer(1, RegionBlockInfo::EMPTY, 1, &[]));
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
    fn load_header_reads_version_4_and_finds_its_blocks_after_the_sum() {
        for with_palette in [false, true] {
            let format = small_format_with(with_palette);
            let bytes = version_4(format.clone(), &[42, 43]);
            let mut rf = on(bytes.clone());
            rf.load_header().unwrap();

            assert_eq!(rf.header.version, FORMAT_VERSION_CHECKSUMMED);
            assert_eq!(rf.format(), &format);
            assert_eq!(
                rf.blocks_begin_offset as usize,
                format.header_size_v3() + HEADER_CHECKSUM_SIZE
            );
            for (i, v) in [42u8, 43].into_iter().enumerate() {
                assert_eq!(
                    value(&mut rf, i as u32),
                    Some(u64::from(v)),
                    "palette {with_palette}"
                );
            }
            // Written again, the header is the one that was read.
            let header = rf.blocks_begin_offset as usize;
            assert_eq!(rf.header_bytes(&rf.header.blocks).unwrap(), bytes[..header]);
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
                        Err(RegionError::Checksum {
                            part: ChecksumPart::Header
                        }),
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
                    Err(RegionError::Checksum {
                        part: ChecksumPart::Header
                    }),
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
                Err(RegionError::Checksum {
                    part: ChecksumPart::Header
                }),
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
        assert_eq!(
            on(swapped).load_header(),
            Err(RegionError::Checksum {
                part: ChecksumPart::Header
            })
        );
    }

    #[test]
    fn version_4_names_what_is_cut_short() {
        let format = small_format_with(true);
        let bytes = version_4(format.clone(), &[]);
        let whole = format.header_size_v3() + HEADER_CHECKSUM_SIZE;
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
        // The table and the blocks are not under the sum: the table is
        // written by every save, and a block is checked when it is decoded.
        // A change in either is not answered as a checksum.
        let format = small_format_with(true);
        let bytes = version_4(format.clone(), &[42]);
        let mut payload = bytes.clone();
        let first = format.header_size_v3() + HEADER_CHECKSUM_SIZE;
        payload[first] ^= 0xff;
        let mut rf = on(payload);
        rf.load_header().unwrap();
        assert!(!matches!(
            rf.load_block(Vector3i::zero(), &mut VoxelBuffer::new(Allocator::Default)),
            Err(RegionError::Checksum { .. })
        ));

        let mut table = bytes;
        table[HEADER_SUM + HEADER_CHECKSUM_SIZE] ^= 0x80;
        assert!(matches!(
            on(table).load_header(),
            Err(RegionError::BadHeader(_))
        ));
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
        let table = rf.slot_offset(0) as usize;
        assert_eq!(rewritten[..table], bytes[..table]);

        let mut again = reopen(rewritten);
        assert_eq!(again.header.version, FORMAT_VERSION_CHECKSUMMED);
        assert_eq!(again.blocks_begin_offset, rf.blocks_begin_offset);
        for (i, v) in [42u8, 90, 44].into_iter().enumerate() {
            assert_eq!(value(&mut again, i as u32), Some(u64::from(v)));
        }
    }

    #[test]
    fn a_new_file_is_written_in_version_3() {
        let path = std::env::temp_dir().join(format!("riven-version-{}.vxr", std::process::id()));
        let mut rf = RegionFile::open_with_format(&path, true, small_format_with(true)).unwrap();
        let header = rf.header_bytes(&rf.header.blocks).unwrap();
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

        // The header of version 3 is the one of version 4 without its sum:
        // every bit flipped in the format block or the palette of such a file
        // is not answered as a checksum.
        let bytes = version_4(small_format_with(true), &[42]);
        let mut v3 = bytes[..HEADER_SUM].to_vec();
        v3[MAGIC.len()] = FORMAT_VERSION;
        v3.extend_from_slice(&bytes[HEADER_SUM + HEADER_CHECKSUM_SIZE..]);
        let mut rf = on(v3.clone());
        rf.load_header().unwrap();
        assert_eq!(rf.header.version, FORMAT_VERSION);
        let header = rf.blocks_begin_offset as usize;
        assert_eq!(
            rf.header_bytes(&rf.header.blocks).unwrap(),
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
}
