//! A voxel block described by the start of a fuzz input, and its round trip
//! through the block serializer.
//!
//! A structured input is `[control: 8 bytes][body]`. The decoder targets read
//! the body as a block payload; this module reads the bytes and the metadata
//! of a block from it, in order, and what runs short stays at its default.
//!
//! ```text
//! [0] the side along x less one, in bits 0..3; bit 7 makes the axis empty
//! [1] the side along y, the same way
//! [2] the side along z, the same way
//! [3..5] the depth of each of the 8 channels, two bits each, from channel 0
//! [5] a set bit makes the channel take bytes of the body; a clear one keeps it uniform
//! [6] bits 0..3 the kind of the block entry; bits 3..8 how many voxels carry one
//! [7] bits 0..3 the kind of a voxel entry; bit 3 puts the first one outside the block
//! ```
//!
//! An entry is 0 none, 1 an integer, 2 a float, 3 text or 4 bytes. A voxel
//! entry takes its position from three bytes, and its value from what follows:
//! 8, 8, up to 16 or up to 8 bytes.

use voxel_core::math::Vector3i;
use voxel_core::storage::voxel_buffer::{Compression as Storage, MAX_CHANNELS};
use voxel_core::storage::{ChannelDepth, MetadataValue, VoxelBuffer};
use voxel_core::streams::block_serializer::{self, Error};
use voxel_core::streams::compressed_data::Compression as Envelope;

/// Size of the control bytes a structured input starts with.
pub const CONTROL_SIZE: usize = 8;

/// Every envelope a stream can write a block with.
const ENVELOPES: [Envelope; 4] = [
    Envelope::None,
    Envelope::Lz4Be,
    Envelope::Lz4,
    Envelope::Zstd,
];

/// The control bytes of a structured input and what follows them. An input
/// shorter than the control bytes describes nothing.
pub fn split_control(data: &[u8]) -> Option<(&[u8], &[u8])> {
    data.split_at_checked(CONTROL_SIZE)
}

/// The block an input describes: at most 8 voxels a side.
pub fn block_from_input(data: &[u8]) -> Option<VoxelBuffer> {
    let (control, mut body) = split_control(data)?;
    let axis = |byte: u8| {
        if byte & 0x80 == 0 {
            i32::from(byte & 0x07) + 1
        } else {
            0
        }
    };
    let size = Vector3i::new(axis(control[0]), axis(control[1]), axis(control[2]));
    let depths = u16::from_le_bytes([control[3], control[4]]);
    let mut buffer = VoxelBuffer::with_size(size);
    for channel in 0..MAX_CHANNELS {
        let bits = ((depths >> (2 * channel)) & 0x03) as u8;
        buffer.set_channel_depth(channel, ChannelDepth::from_index(bits)?);
    }
    for channel in 0..MAX_CHANNELS {
        if control[5] & (1 << channel) == 0 {
            continue;
        }
        let bytes = buffer.channel_bytes_mut(channel);
        let taken = take(&mut body, bytes.len());
        bytes[..taken.len()].copy_from_slice(taken);
    }
    buffer.set_block_metadata(entry(control[6], &mut body));
    let entries = usize::from((control[6] >> 3) & 0x1f);
    for index in 0..entries {
        // An empty axis has no voxel to name, so a position folds into one.
        let position = Vector3i::new(
            byte(&mut body) % size.x.max(1),
            byte(&mut body) % size.y.max(1),
            byte(&mut body) % size.z.max(1),
        );
        // One entry outside the block: the serializer refuses to drop it.
        let outside = index == 0 && control[7] & 0x08 != 0;
        let position = if outside {
            Vector3i::new(size.x, 0, 0)
        } else {
            position
        };
        buffer.set_voxel_metadata(position, entry(control[7], &mut body));
    }
    Some(buffer)
}

/// How far the round trip of a block went.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RoundTrip {
    /// The serializer refused the block: an empty one, or metadata outside it.
    Refused,
    /// Written and read back whole, raw and in every envelope.
    Complete,
}

/// `serialize` the block, then `deserialize` it into a new buffer: raw, and
/// through `serialize_and_compress` and `decompress_and_deserialize` in each
/// envelope a stream can write. What the serializer wrote must come back with
/// the same voxels and the same metadata.
pub fn check_round_trip(buffer: &VoxelBuffer) -> RoundTrip {
    let mut raw = Vec::new();
    if block_serializer::serialize(buffer, &mut raw).is_err() {
        return RoundTrip::Refused;
    }
    let mut loaded = VoxelBuffer::with_size(Vector3i::zero());
    expect(
        buffer,
        block_serializer::deserialize(&raw, &mut loaded),
        &loaded,
        "raw",
    );
    for envelope in ENVELOPES {
        let mut payload = Vec::new();
        // Zstandard is a feature this build leaves out.
        if block_serializer::serialize_and_compress(buffer, &mut payload, envelope).is_err() {
            continue;
        }
        let mut loaded = VoxelBuffer::with_size(Vector3i::zero());
        expect(
            buffer,
            block_serializer::decompress_and_deserialize(&payload, &mut loaded),
            &loaded,
            "compressed",
        );
    }
    RoundTrip::Complete
}

/// What a buffer holds a channel and a voxel, for a message.
fn describe(buffer: &VoxelBuffer) -> String {
    let channels: Vec<String> = (0..MAX_CHANNELS)
        .map(|channel| {
            format!(
                "{:?}/{:?}/{:?}",
                buffer.channel_depth(channel),
                buffer.channel_compression(channel),
                buffer.channel_default(channel)
            )
        })
        .collect();
    format!("size {:?}, channels {channels:?}", buffer.size())
}

fn expect(written: &VoxelBuffer, result: Result<(), Error>, loaded: &VoxelBuffer, form: &str) {
    result.unwrap_or_else(|error| {
        panic!(
            "a block the serializer wrote does not read back ({form}): {error}; written {}",
            describe(written)
        )
    });
    assert!(
        same_voxels(written, loaded),
        "the voxels of a block changed over a round trip ({form}): written {}, read {}",
        describe(written),
        describe(loaded)
    );
    assert!(
        same_metadata(written, loaded),
        "the metadata of a block changed over a round trip ({form}): written {:?} and {} entries, read {:?} and {} entries",
        written.block_metadata(),
        written.voxel_metadata_entries().count(),
        loaded.block_metadata(),
        loaded.voxel_metadata_entries().count()
    );
}

/// Whether two buffers hold the same voxels: one size, and one depth and one
/// value a channel and voxel at that depth, whichever way a channel is
/// stored. A uniform default is kept whole whatever the depth — one set with
/// `clear_channel` may be wider than its channel, and is cut to it when the
/// channel is materialized — so only the bits the channel holds are a
/// voxel's.
pub fn same_voxels(a: &VoxelBuffer, b: &VoxelBuffer) -> bool {
    a.size() == b.size() && (0..MAX_CHANNELS).all(|channel| same_channel(a, b, channel))
}

fn same_channel(a: &VoxelBuffer, b: &VoxelBuffer, channel: usize) -> bool {
    let depth = a.channel_depth(channel);
    if depth != b.channel_depth(channel) {
        return false;
    }
    let bits = depth.bit_count();
    let mask = if bits >= u64::BITS {
        u64::MAX
    } else {
        (1 << bits) - 1
    };
    let voxel = |x: i32, y: i32, z: i32| {
        (a.get_voxel(x, y, z, channel) & mask) == (b.get_voxel(x, y, z, channel) & mask)
    };
    match (
        a.channel_compression(channel),
        b.channel_compression(channel),
    ) {
        (Storage::Uniform, Storage::Uniform) => {
            a.channel_default(channel) & mask == b.channel_default(channel) & mask
        }
        (Storage::None, Storage::None) => a.channel_bytes(channel) == b.channel_bytes(channel),
        // Stored two ways: a voxel at a time, which allocates nothing.
        _ => {
            let size = a.size();
            (0..size.z).all(|z| (0..size.y).all(|y| (0..size.x).all(|x| voxel(x, y, z))))
        }
    }
}

/// Whether two buffers carry the same metadata: the block entry, and an entry
/// of the same value at every voxel that has one. A float is its bits, so a
/// NaN survives.
pub fn same_metadata(a: &VoxelBuffer, b: &VoxelBuffer) -> bool {
    same_value(a.block_metadata(), b.block_metadata())
        && a.voxel_metadata_entries().count() == b.voxel_metadata_entries().count()
        && a.voxel_metadata_entries().all(|(position, value)| {
            b.voxel_metadata(position)
                .is_some_and(|other| same_value(value, other))
        })
}

fn same_value(a: &MetadataValue, b: &MetadataValue) -> bool {
    match (a, b) {
        (MetadataValue::Float(x), MetadataValue::Float(y)) => x.to_bits() == y.to_bits(),
        _ => a == b,
    }
}

fn entry(kind: u8, body: &mut &[u8]) -> MetadataValue {
    match kind & 0x07 {
        0 => MetadataValue::Nil,
        1 => MetadataValue::Int(number(body) as i64),
        2 => MetadataValue::Float(f64::from_bits(number(body))),
        3 => MetadataValue::Text(String::from_utf8_lossy(take(body, 16)).into_owned()),
        _ => MetadataValue::Bytes(take(body, 8).to_vec()),
    }
}

/// Up to eight bytes of `body` as a number, zero where the body ran short.
fn number(body: &mut &[u8]) -> u64 {
    let mut bytes = [0u8; 8];
    let taken = take(body, 8);
    bytes[..taken.len()].copy_from_slice(taken);
    u64::from_le_bytes(bytes)
}

fn byte(body: &mut &[u8]) -> i32 {
    i32::from(take(body, 1).first().copied().unwrap_or(0))
}

/// Takes up to `len` bytes off the front of `data`, which moves past them.
fn take<'a>(data: &mut &'a [u8], len: usize) -> &'a [u8] {
    let (head, rest) = data.split_at(len.min(data.len()));
    *data = rest;
    head
}
