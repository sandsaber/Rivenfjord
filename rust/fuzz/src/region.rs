//! A region file on disk: the block payload of an input stored, read back,
//! damaged and read again.
//!
//! A structured input is `[control: 8 bytes][body]` (see
//! [`crate::structured`]). The body is stored as the payload of a block, the
//! way a stream stores a payload it does not look into.
//!
//! ```text
//! [0] bit 0: the file keeps block sums; bits 1..3 choose a sector size;
//!     bit 3: a palette; bits 4..6 the compression a block is saved with;
//!     bit 6: the block is saved again under another compression;
//!     bit 7: the payload goes outside the region
//! [1] the blocks of the region along x, y and z less one, two bits each
//! [2] where the payload goes, folded into the region
//! [3..7] the byte of the file whose bit is flipped, folded into its length
//! [7] the bit to flip, in bits 0..3
//! ```
//!
//! The file lives under the system temp directory while the input runs, and
//! is removed after it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use voxel_core::math::{Color8, Vector3i};
use voxel_core::storage::voxel_buffer::MAX_CHANNELS;
use voxel_core::storage::{ChannelDepth, VoxelBuffer};
use voxel_core::streams::block_serializer;
use voxel_core::streams::compressed_data::Compression as Envelope;
use voxel_core::streams::region::{RegionFile, RegionFormat};

use crate::structured::{same_voxels, split_control};

/// Sector sizes an input picks from. The one it picks is taken if the format
/// fits in it, and the next larger one if not.
const SECTOR_SIZES: [u32; 5] = [16, 64, 512, 4096, 65_535];

/// The longest side of a block a region format describes: 64 voxels of 8 bits
/// in each of its 8 channels take 255 sectors at most.
const MAX_BLOCK_SIDE: i32 = 64;

/// How far an input went through its region file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Progress {
    /// The input describes no region, or its file refused the payload.
    NoRegion,
    /// The payload was read back, and the block saved and read back.
    Read,
    /// A bit of the file was flipped.
    Flipped,
    /// The damaged file was opened, read and written again.
    Reopened,
}

/// Where an input puts its payload, and how its block is saved.
struct Place {
    format: RegionFormat,
    /// Whether the file is of version 4, under block sums.
    sums: bool,
    payload_at: Vector3i,
    saved_at: Vector3i,
    envelope: Envelope,
    /// Whether the block is saved twice, under two compressions.
    again: bool,
}

/// Stores the body of the input in a region file, reads it back, saves the
/// block it decodes to, flips a bit of the file and reads it again. A file
/// that refuses an operation answers an error, which ends the input there.
pub fn check_region_file(data: &[u8]) -> Progress {
    let Some((control, payload)) = split_control(data) else {
        return Progress::NoRegion;
    };
    // The decoder, on the payload as a stream hands it to a load.
    let mut decoded = VoxelBuffer::with_size(Vector3i::zero());
    let direct = block_serializer::decompress_and_deserialize(payload, &mut decoded);
    let decoded = direct.is_ok().then_some(&decoded);
    let place = Place::from_control(control, decoded);
    // A block the format names can be saved the way a stream saves one.
    let saved = decoded.filter(|block| place.format.verify_block(block));
    let region = TempRegion::new();

    if store(&region, &place, payload, decoded, saved) == Progress::NoRegion {
        return Progress::NoRegion;
    }
    let at = usize::try_from(u32::from_le_bytes([
        control[3], control[4], control[5], control[6],
    ]))
    .unwrap_or(usize::MAX);
    reread(&region, &place, payload, saved, at, control[7] & 7)
}

/// Makes the file and stores the payload. It reads back as it decodes to, or
/// is refused as the decoder refuses it. Then the block is saved into the
/// next slot the way a stream saves one, and read back.
fn store(
    region: &TempRegion,
    place: &Place,
    payload: &[u8],
    decoded: Option<&VoxelBuffer>,
    saved: Option<&VoxelBuffer>,
) -> Progress {
    let Ok(mut file) = open(region.path(), true, &place.format, place.sums) else {
        return Progress::NoRegion;
    };
    if file.save_block_payload(place.payload_at, payload).is_err() {
        return Progress::NoRegion;
    }
    let mut loaded = VoxelBuffer::with_size(Vector3i::zero());
    let back = file.load_block(place.payload_at, &mut loaded);
    match (decoded, &back) {
        (Some(block), Ok(())) => assert!(
            same_voxels(block, &loaded),
            "a stored payload reads back as other voxels than it decodes to"
        ),
        (None, Err(_)) => {}
        (decoded, back) => panic!(
            "a stored payload does not read back the way it decodes: decodes {}, reads {back:?}",
            decoded.is_some()
        ),
    }
    if let Some(block) = saved {
        if file
            .save_block(place.saved_at, block, place.envelope)
            .is_ok()
        {
            read_back(&mut file, place.saved_at, block);
        }
        let other = next_envelope(place.envelope);
        if place.again && file.save_block(place.saved_at, block, other).is_ok() {
            read_back(&mut file, place.saved_at, block);
        }
    }
    let _ = file.close();
    Progress::Read
}

/// Flips the bit the input names, opens the file again, reads what it finds
/// and writes over the damage. A block the damaged file still takes reads
/// back as it was saved into it.
fn reread(
    region: &TempRegion,
    place: &Place,
    payload: &[u8],
    saved: Option<&VoxelBuffer>,
    at: usize,
    bit: u8,
) -> Progress {
    let Ok(mut bytes) = std::fs::read(region.path()) else {
        return Progress::Read;
    };
    let index = at % bytes.len().max(1);
    let Some(byte) = bytes.get_mut(index) else {
        return Progress::Read;
    };
    *byte ^= 1 << bit;
    if std::fs::write(region.path(), &bytes).is_err() {
        return Progress::Read;
    }
    let Ok(mut file) = open(region.path(), false, &place.format, place.sums) else {
        return Progress::Flipped;
    };
    let mut found = VoxelBuffer::with_size(Vector3i::zero());
    let _ = file.load_block(place.payload_at, &mut found);
    let _ = file.load_block(place.saved_at, &mut found);
    let _ = file.has_block(place.payload_at);
    let _ = file.save_block_payload(place.saved_at, payload);
    if let Some(block) = saved {
        if file
            .save_block(place.payload_at, block, place.envelope)
            .is_ok()
        {
            read_back(&mut file, place.payload_at, block);
        }
    }
    let _ = file.close();
    Progress::Reopened
}

/// Reads a saved block back: a save is complete only where the block reads
/// back as it was saved.
fn read_back(file: &mut RegionFile, at: Vector3i, block: &VoxelBuffer) {
    let mut loaded = VoxelBuffer::with_size(Vector3i::zero());
    file.load_block(at, &mut loaded).unwrap_or_else(|error| {
        panic!("a block saved into a region file does not read back: {error}")
    });
    assert!(
        same_voxels(block, &loaded),
        "a block saved into a region file reads back as other voxels"
    );
}

/// Opens the region file: in version 3 through `open_with_format`, in
/// version 4 where the input asks for block sums.
fn open(
    path: &Path,
    create: bool,
    format: &RegionFormat,
    sums: bool,
) -> Result<RegionFile, voxel_core::streams::region::RegionError> {
    if sums {
        RegionFile::open_with_block_checksums(path, create, format.clone(), true)
    } else {
        RegionFile::open_with_format(path, create, format.clone())
    }
}

/// The envelope a second save goes under.
fn next_envelope(envelope: Envelope) -> Envelope {
    match envelope {
        Envelope::None => Envelope::Lz4,
        Envelope::Lz4 => Envelope::Lz4Be,
        Envelope::Lz4Be => Envelope::None,
        Envelope::Zstd => Envelope::Lz4,
    }
}

impl Place {
    fn from_control(control: &[u8], block: Option<&VoxelBuffer>) -> Self {
        let flags = control[0];
        let axes = control[1];
        let region_size = Vector3i::new(
            i32::from(axes & 0x03) + 1,
            i32::from((axes >> 2) & 0x03) + 1,
            i32::from((axes >> 4) & 0x03) + 1,
        );
        let palette = (flags & 0x08 != 0).then(|| [Color8::new(0, 0, 0, 0); 256]);
        let blank = RegionFormat {
            region_size,
            palette,
            ..RegionFormat::default()
        };
        // A block that is a cube of a power of two names the size and the
        // depths of every block of the region.
        let format = match block.and_then(cube_of) {
            Some((po2, depths)) => RegionFormat {
                block_size_po2: po2,
                channel_depths: depths,
                ..blank.clone()
            },
            None => blank.clone(),
        };
        // The format of the default block where no sector holds this one.
        let from = usize::from((flags >> 1) & 0x03);
        let format = fit_sector(format, from)
            .or_else(|| fit_sector(blank.clone(), from))
            .unwrap_or(blank);
        let seed = i32::from(control[2]);
        let inside = Vector3i::new(
            seed % region_size.x,
            seed / 4 % region_size.y,
            seed / 16 % region_size.z,
        );
        // Bit 7 puts the payload outside the region.
        let payload_at = if flags & 0x80 != 0 {
            Vector3i::new(region_size.x, 0, 0)
        } else {
            inside
        };
        Self {
            format,
            sums: flags & 0x01 != 0,
            payload_at,
            saved_at: Vector3i::new((inside.x + 1) % region_size.x, inside.y, inside.z),
            envelope: Envelope::from_u8((flags >> 4) & 0x03).unwrap_or(Envelope::Lz4),
            again: flags & 0x40 != 0,
        }
    }
}

/// The size and the channel depths of a block that is a cube of a power of
/// two a region can hold.
fn cube_of(block: &VoxelBuffer) -> Option<(u8, [ChannelDepth; MAX_CHANNELS])> {
    let size = block.size();
    let side = size.x;
    if size.y != side
        || size.z != side
        || !(2..=MAX_BLOCK_SIDE).contains(&side)
        || !(side as u32).is_power_of_two()
    {
        return None;
    }
    let mut depths = [ChannelDepth::Bit8; MAX_CHANNELS];
    for (depth, channel) in depths.iter_mut().zip(0..MAX_CHANNELS) {
        *depth = block.channel_depth(channel);
    }
    Some((side.trailing_zeros() as u8, depths))
}

/// The format with the first sector size from `from` on that holds its block.
fn fit_sector(mut format: RegionFormat, from: usize) -> Option<RegionFormat> {
    SECTOR_SIZES[from..]
        .iter()
        .copied()
        .find(|&sector_size| {
            format.sector_size = sector_size;
            format.validate_result().is_ok()
        })
        .map(|_| format)
}

/// A region file under the system temp directory, named for this process and
/// a counter, removed once the input is over.
struct TempRegion {
    path: PathBuf,
}

impl TempRegion {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "rivenfjord-region-{}-{}.vxr",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempRegion {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}
