//! Block serialization and compression for Godot byte arrays.

use godot::prelude::*;

// ---------------------------------------------------------------------------
// VoxelBlockSerializerGD — RefCounted for block save/load
// ---------------------------------------------------------------------------

/// Engine-free codec path shared by the pinned `VoxelBlockSerializer`
/// `#[func]`s (and their tests): resolve the GDScript `Compression` enum
/// (0 = none, 1 = LZ4, 2 = ZSTD), then run the core v4 block codec, optionally
/// wrapped in a compression envelope. Errors carry the core `Display` string
/// so the Godot-side wrappers can report them loudly.
pub(crate) fn serialize_core_buffer(
    buffer: &voxel_core::storage::VoxelBuffer,
    compress: i64,
) -> Result<Vec<u8>, String> {
    let compression = VoxelBlockSerializerGD::resolve_compression(compress)
        .map_err(|()| format!("invalid compression mode ({compress})"))?;
    let mut data = Vec::new();
    let result = match compression {
        Some(mode) => {
            voxel_core::streams::block_serializer::serialize_and_compress(buffer, &mut data, mode)
        }
        None => voxel_core::streams::block_serializer::serialize(buffer, &mut data),
    };
    result.map(|_| data).map_err(|e| e.to_string())
}

/// Engine-free codec path shared by the pinned `VoxelBlockSerializer`
/// `#[func]`s (and their tests): load `bytes` into `buffer`, decompressing the
/// envelope first when `decompress` is set.
pub(crate) fn deserialize_bytes_into(
    buffer: &mut voxel_core::storage::VoxelBuffer,
    bytes: &[u8],
    decompress: bool,
) -> Result<(), String> {
    let result = if decompress {
        voxel_core::streams::block_serializer::decompress_and_deserialize(bytes, buffer)
    } else {
        voxel_core::streams::block_serializer::deserialize(bytes, buffer)
    };
    result.map_err(|e| e.to_string())
}

/// Utility for serializing/deserializing voxel blocks to/from bytes.
/// Wraps [`voxel_core::streams::block_serializer`] with a real VoxelBuffer.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelBlockSerializer)]
pub struct VoxelBlockSerializerGD {
    base: Base<RefCounted>,
    buffer: voxel_core::storage::VoxelBuffer,
}
#[godot_api]
impl IRefCounted for VoxelBlockSerializerGD {
    fn init(base: Base<RefCounted>) -> Self {
        let buffer =
            voxel_core::storage::VoxelBuffer::with_size(voxel_core::math::Vector3i::splat(1));
        Self { base, buffer }
    }
}
#[godot_api]
impl VoxelBlockSerializerGD {
    /// Initialize the internal buffer with a given size.
    #[func]
    fn create_buffer(&mut self, sx: i32, sy: i32, sz: i32) {
        let Ok(size) = crate::voxel_buffer::validate_buffer_size(sx, sy, sz) else {
            godot_error!("VoxelBlockSerializer.create_buffer: invalid buffer size");
            return;
        };
        self.buffer = voxel_core::storage::VoxelBuffer::with_size(size);
        voxel_core::storage::VoxelFormat::new().configure_buffer(&mut self.buffer);
    }

    /// Set a voxel in the internal buffer.
    #[func]
    fn set_voxel(&mut self, x: i32, y: i32, z: i32, channel: i32, value: i64) {
        let Ok(channel) = crate::voxel_buffer::validate_channel(channel) else {
            godot_error!("VoxelBlockSerializer.set_voxel: invalid channel");
            return;
        };
        let Ok(position) = crate::voxel_buffer::validate_position(
            voxel_core::math::Vector3i::new(x, y, z),
            self.buffer.size(),
        ) else {
            godot_error!("VoxelBlockSerializer.set_voxel: position is outside the buffer");
            return;
        };
        self.buffer.set_voxel(
            crate::voxel_buffer::raw_voxel_value(value),
            position.x,
            position.y,
            position.z,
            channel,
        );
    }

    /// Get a voxel from the internal buffer.
    #[func]
    fn get_voxel(&self, x: i32, y: i32, z: i32, channel: i32) -> i64 {
        let Ok(channel) = crate::voxel_buffer::validate_channel(channel) else {
            godot_error!("VoxelBlockSerializer.get_voxel: invalid channel");
            return 0;
        };
        let Ok(position) = crate::voxel_buffer::validate_position(
            voxel_core::math::Vector3i::new(x, y, z),
            self.buffer.size(),
        ) else {
            godot_error!("VoxelBlockSerializer.get_voxel: position is outside the buffer");
            return 0;
        };
        // By the bits, as the value was given: one with its top bit is negative.
        self.buffer
            .get_voxel(position.x, position.y, position.z, channel) as i64
    }

    /// Serialize the internal buffer into a PackedByteArray (block format v4).
    #[func]
    fn serialize(&self) -> PackedByteArray {
        let mut data = Vec::new();
        match voxel_core::streams::block_serializer::serialize(&self.buffer, &mut data) {
            Ok(_) => PackedByteArray::from(data.as_slice()),
            Err(error) => {
                godot_error!("VoxelBlockSerializer.serialize failed: {error:?}");
                PackedByteArray::new()
            }
        }
    }

    /// Deserialize a PackedByteArray into the internal buffer.
    #[func]
    fn deserialize(&mut self, data: PackedByteArray) -> bool {
        let raw = data.as_slice();
        match voxel_core::streams::block_serializer::deserialize(raw, &mut self.buffer) {
            Ok(()) => true,
            Err(error) => {
                godot_error!("VoxelBlockSerializer.deserialize failed: {error:?}");
                false
            }
        }
    }

    /// Serialize + LZ4-compress the internal buffer.
    #[func]
    fn serialize_compressed(&self) -> PackedByteArray {
        let mut data = Vec::new();
        match voxel_core::streams::block_serializer::serialize_and_compress(
            &self.buffer,
            &mut data,
            voxel_core::streams::compressed_data::Compression::Lz4,
        ) {
            Ok(_) => PackedByteArray::from(data.as_slice()),
            Err(error) => {
                godot_error!("VoxelBlockSerializer.serialize_compressed failed: {error:?}");
                PackedByteArray::new()
            }
        }
    }

    /// Decompress + deserialize into the internal buffer.
    #[func]
    fn decompress_and_deserialize(&mut self, data: PackedByteArray) -> bool {
        let raw = data.as_slice();
        match voxel_core::streams::block_serializer::decompress_and_deserialize(
            raw,
            &mut self.buffer,
        ) {
            Ok(()) => true,
            Err(error) => {
                godot_error!("VoxelBlockSerializer.decompress_and_deserialize failed: {error:?}");
                false
            }
        }
    }

    // -----------------------------------------------------------------
    // Canonical pinned VoxelBlockSerializer API (upstream 5828cbeb).
    //
    // Upstream exposes all four serialization entry points as `static`
    // methods taking/returning a `VoxelBuffer`. gdext registers a `#[func]`
    // without a receiver as a static method on the class, so GDScript calls
    // them as `VoxelBlockSerializer.serialize_to_byte_array(...)`.
    // -----------------------------------------------------------------

    /// Compression mode: no compression (canonical `COMPRESSION_NONE`).
    #[constant]
    const COMPRESSION_NONE: i64 = 0;
    /// Compression mode: LZ4 default (canonical `COMPRESSION_LZ4`).
    #[constant]
    const COMPRESSION_LZ4: i64 = 1;
    /// Compression mode: Zstandard default (canonical `COMPRESSION_ZSTD`).
    #[constant]
    const COMPRESSION_ZSTD: i64 = 2;

    /// Stores the data of a [VoxelBuffer] into a [PackedByteArray]
    /// (canonical `serialize_to_byte_array`).
    #[func]
    fn serialize_to_byte_array(
        voxel_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        compress: i64,
    ) -> PackedByteArray {
        let bound = voxel_buffer.bind();
        let result = serialize_core_buffer(bound.core_buffer(), compress);
        drop(bound);
        // Errors (including ZSTD without the cargo feature) must surface in the
        // Godot console — never a silently empty array.
        match result {
            Ok(data) => PackedByteArray::from(data.as_slice()),
            Err(message) => {
                godot_error!("VoxelBlockSerializer.serialize_to_byte_array: {message}");
                PackedByteArray::new()
            }
        }
    }

    /// Reads the data of a [VoxelBuffer] from a [PackedByteArray]
    /// (canonical `deserialize_from_byte_array`).
    #[func]
    fn deserialize_from_byte_array(
        bytes: PackedByteArray,
        mut voxel_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        decompress: bool,
    ) {
        let raw = bytes.as_slice();
        let mut bound = voxel_buffer.bind_mut();
        let result = deserialize_bytes_into(bound.core_buffer_mut(), raw, decompress);
        drop(bound);
        if let Err(message) = result {
            godot_error!("VoxelBlockSerializer.deserialize_from_byte_array: {message}");
        }
    }

    /// Stores the data of a [VoxelBuffer] into a [StreamPeer] and returns the
    /// number of written bytes (canonical `serialize_to_stream_peer`).
    #[func]
    fn serialize_to_stream_peer(
        peer: Gd<godot::classes::StreamPeer>,
        voxel_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        compress: i64,
    ) -> i64 {
        let bound = voxel_buffer.bind();
        let result = serialize_core_buffer(bound.core_buffer(), compress);
        drop(bound);
        let data = match result {
            Ok(data) => data,
            Err(message) => {
                godot_error!("VoxelBlockSerializer.serialize_to_stream_peer: {message}");
                return -1;
            }
        };
        let written = data.len();
        let payload = PackedByteArray::from(data.as_slice());
        let mut peer = peer;
        let error = peer.put_data(&payload);
        if error != godot::global::Error::OK {
            godot_error!(
                "VoxelBlockSerializer.serialize_to_stream_peer: StreamPeer.put_data failed ({error:?})"
            );
            return -1;
        }
        i64::try_from(written).unwrap_or(-1)
    }

    /// Reads the data of a [VoxelBuffer] from a [StreamPeer]
    /// (canonical `deserialize_from_stream_peer`).
    #[func]
    fn deserialize_from_stream_peer(
        peer: Gd<godot::classes::StreamPeer>,
        mut voxel_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        size: i64,
        decompress: bool,
    ) {
        let read_len = match i32::try_from(size.max(0)) {
            Ok(len) => len,
            Err(_) => {
                godot_error!(
                    "VoxelBlockSerializer.deserialize_from_stream_peer: size must fit i32 ({size})"
                );
                return;
            }
        };
        let mut peer = peer;
        // StreamPeer.get_data returns [Error, PackedByteArray].
        let result_array = peer.get_data(read_len);
        let error = result_array.at(0).to::<godot::global::Error>();
        if error != godot::global::Error::OK {
            godot_error!(
                "VoxelBlockSerializer.deserialize_from_stream_peer: StreamPeer.get_data failed ({error:?})"
            );
            return;
        }
        let payload: PackedByteArray = match result_array.at(1).try_to::<PackedByteArray>() {
            Ok(bytes) => bytes,
            Err(_) => {
                godot_error!(
                    "VoxelBlockSerializer.deserialize_from_stream_peer: StreamPeer.get_data returned no byte array"
                );
                return;
            }
        };
        let bytes = payload.as_slice();
        let mut bound = voxel_buffer.bind_mut();
        let result = deserialize_bytes_into(bound.core_buffer_mut(), bytes, decompress);
        drop(bound);
        if let Err(message) = result {
            godot_error!("VoxelBlockSerializer.deserialize_from_stream_peer: {message}");
        }
    }

    /// Maps the GDScript `Compression` enum (0/1/2) to a core compression mode.
    /// `None` means "no compression". Returns `Err` for invalid values.
    fn resolve_compression(
        compress: i64,
    ) -> Result<Option<voxel_core::streams::compressed_data::Compression>, ()> {
        match compress {
            Self::COMPRESSION_NONE => Ok(None),
            Self::COMPRESSION_LZ4 => {
                Ok(Some(voxel_core::streams::compressed_data::Compression::Lz4))
            }
            Self::COMPRESSION_ZSTD => Ok(Some(
                voxel_core::streams::compressed_data::Compression::Zstd,
            )),
            _ => Err(()),
        }
    }
}

/// Engine-free tests for the pinned `VoxelBlockSerializer` surface. The
/// helpers under test (`serialize_core_buffer`, `deserialize_bytes_into`,
/// `VoxelBlockSerializerGD::resolve_compression`) are the exact codec path the
/// `#[func]` wrappers run; they only touch voxel-core types, so no Godot
/// runtime is needed.
#[cfg(test)]
mod block_serializer_tests {
    use super::{deserialize_bytes_into, serialize_core_buffer, VoxelBlockSerializerGD};
    use voxel_core::math::Vector3i;
    use voxel_core::storage::{ChannelId, VoxelBuffer, VoxelFormat};
    use voxel_core::streams::block_serializer::BLOCK_FORMAT_VERSION;
    use voxel_core::streams::compressed_data::Compression;

    /// A 16³ buffer configured the way the engine configures runtime blocks
    /// (`VoxelFormat`: 16-bit Type/SDF, 8-bit Color): a solid half-space in the
    /// Type channel plus a distinct SDF value along the diagonal. The Type runs
    /// make the block compressible; the diagonal keeps it non-uniform.
    fn core_block() -> VoxelBuffer {
        let mut buffer = VoxelBuffer::with_size(Vector3i::splat(16));
        VoxelFormat::new().configure_buffer(&mut buffer);
        for y in 0..8 {
            for z in 0..16 {
                for x in 0..16 {
                    buffer.set_voxel(3, x, y, z, ChannelId::Type.index());
                }
            }
        }
        for i in 0..16 {
            buffer.set_voxel(i as u64, i, i, i, ChannelId::Sdf.index());
        }
        buffer
    }

    /// Every voxel of the Type and SDF channels must match between two blocks.
    fn assert_same_voxels(a: &VoxelBuffer, b: &VoxelBuffer) {
        assert_eq!(a.size(), b.size(), "restored size must match");
        for channel in [ChannelId::Type, ChannelId::Sdf] {
            let ci = channel.index();
            for z in 0..a.size().z {
                for y in 0..a.size().y {
                    for x in 0..a.size().x {
                        assert_eq!(
                            a.get_voxel(x, y, z, ci),
                            b.get_voxel(x, y, z, ci),
                            "{channel:?} voxel at ({x},{y},{z}) differs"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn block_serializer_compression_mapping_is_canonical() {
        // Pinned XML: COMPRESSION_NONE = 0, COMPRESSION_LZ4 = 1,
        // COMPRESSION_ZSTD = 2; anything else is invalid.
        assert_eq!(VoxelBlockSerializerGD::COMPRESSION_NONE, 0);
        assert_eq!(VoxelBlockSerializerGD::COMPRESSION_LZ4, 1);
        assert_eq!(VoxelBlockSerializerGD::COMPRESSION_ZSTD, 2);

        assert_eq!(
            VoxelBlockSerializerGD::resolve_compression(VoxelBlockSerializerGD::COMPRESSION_NONE),
            Ok(None)
        );
        assert_eq!(
            VoxelBlockSerializerGD::resolve_compression(VoxelBlockSerializerGD::COMPRESSION_LZ4),
            Ok(Some(Compression::Lz4))
        );
        assert_eq!(
            VoxelBlockSerializerGD::resolve_compression(VoxelBlockSerializerGD::COMPRESSION_ZSTD),
            Ok(Some(Compression::Zstd))
        );
        for bad in [3, -1, i64::MAX] {
            assert_eq!(VoxelBlockSerializerGD::resolve_compression(bad), Err(()));
        }
    }

    #[test]
    fn block_serializer_round_trips_none_and_lz4() {
        let source = core_block();

        // NONE: the raw v4 stream. Its first byte is the block format version
        // (canonical version 4, same as upstream C++ 5828cbeb).
        let none_bytes = serialize_core_buffer(&source, VoxelBlockSerializerGD::COMPRESSION_NONE)
            .expect("uncompressed serialize succeeds");
        assert_eq!(none_bytes.first(), Some(&BLOCK_FORMAT_VERSION));
        assert_eq!(none_bytes[0], 4);

        let mut restored = VoxelBuffer::with_size(Vector3i::splat(1));
        deserialize_bytes_into(&mut restored, &none_bytes, false)
            .expect("uncompressed deserialize succeeds");
        assert_same_voxels(&source, &restored);

        // LZ4: the envelope round-trips and actually shrinks the run-heavy
        // block below the uncompressed size.
        let lz4_bytes = serialize_core_buffer(&source, VoxelBlockSerializerGD::COMPRESSION_LZ4)
            .expect("lz4 serialize succeeds");
        let mut restored_lz4 = VoxelBuffer::with_size(Vector3i::splat(1));
        deserialize_bytes_into(&mut restored_lz4, &lz4_bytes, true)
            .expect("lz4 deserialize succeeds");
        assert_same_voxels(&source, &restored_lz4);
        assert!(
            lz4_bytes.len() < none_bytes.len(),
            "lz4 ({} bytes) should beat none ({} bytes) on a run-heavy block",
            lz4_bytes.len(),
            none_bytes.len()
        );

        // Compression mode errors are surfaced, not swallowed: an invalid mode
        // never reaches the codec.
        assert_eq!(
            serialize_core_buffer(&source, 7),
            Err("invalid compression mode (7)".to_string())
        );
    }

    #[test]
    fn block_serializer_respects_linked_zstd_support() {
        let bytes = serialize_core_buffer(&core_block(), VoxelBlockSerializerGD::COMPRESSION_ZSTD);
        if voxel_core::streams::compressed_data::ZSTD_AVAILABLE {
            let bytes = bytes.unwrap();
            assert_eq!(
                bytes[0],
                voxel_core::streams::compressed_data::Compression::Zstd as u8
            );
            let mut dest = core_block();
            deserialize_bytes_into(&mut dest, &bytes, true).unwrap();
            assert_eq!(
                serialize_core_buffer(&dest, 0),
                serialize_core_buffer(&core_block(), 0)
            );
        } else {
            assert!(bytes.unwrap_err().contains("zstd not compiled in"));
        }
    }
}

// ---------------------------------------------------------------------------
// VoxelCompressedDataGD — RefCounted for LZ4/ZSTD payloads
// ---------------------------------------------------------------------------
/// Compressed voxel data envelope (LZ4/ZSTD). Used by region files.
///
/// The functional API runs real compression/decompression via
/// [`voxel_core::streams::compressed_data`]: `compress_bytes` LZ4-compresses a
/// byte array and `decompress_bytes` restores it.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelCompressedData)]
pub struct VoxelCompressedDataGD {
    base: Base<RefCounted>,
    /// Compression mode, upstream's `VoxelBlockSerializer.Compression`:
    /// 0=None, 1=LZ4, 2=ZSTD.
    compression_mode: i32,
}
#[godot_api]
impl IRefCounted for VoxelCompressedDataGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            compression_mode: crate::streams::COMPRESSION_MODE_LZ4,
        }
    }
}

#[godot_api]
impl VoxelCompressedDataGD {
    /// Compression mode getter.
    #[func]
    fn get_compression_mode(&self) -> i32 {
        self.compression_mode
    }

    #[func]
    fn set_compression_mode(&mut self, mode: i32) {
        if let Err(reason) = crate::streams::compression_from_mode(mode) {
            godot_error!("VoxelCompressedData.set_compression_mode: {reason}");
            return;
        }
        self.compression_mode = mode;
    }

    /// Compress a byte array with the configured mode and return the
    /// compressed bytes. Returns an empty array on error.
    #[func]
    fn compress_bytes(&self, data: PackedByteArray) -> PackedByteArray {
        let comp = match compression_from_mode(self.compression_mode) {
            Ok(comp) => comp,
            Err(reason) => {
                godot_error!("VoxelCompressedData.compress_bytes: {reason}");
                return PackedByteArray::new();
            }
        };
        let mut out = Vec::new();
        match voxel_core::streams::compressed_data::compress(data.as_slice(), &mut out, comp) {
            Ok(()) => PackedByteArray::from(out.as_slice()),
            Err(_) => PackedByteArray::new(),
        }
    }

    /// Decompress a byte array (compressed with the configured mode) and
    /// return the original bytes. Returns an empty array on error.
    #[func]
    fn decompress_bytes(&self, data: PackedByteArray) -> PackedByteArray {
        // The bytes carry the compression they were written with, so a mode of
        // this enum decompresses them whichever it is.
        if compression_from_mode(self.compression_mode).is_err() {
            godot_error!(
                "VoxelCompressedData.decompress_bytes: compression_mode must be one of 0 (None), 1 (LZ4), 2 (ZSTD)"
            );
            return PackedByteArray::new();
        }
        let mut out = Vec::new();
        let limits = voxel_core::streams::decode_limits::DecodeLimits::default();
        match voxel_core::streams::compressed_data::decompress_with_limits(
            data.as_slice(),
            &mut out,
            limits,
        ) {
            Ok(()) => PackedByteArray::from(out.as_slice()),
            Err(_) => PackedByteArray::new(),
        }
    }
}

/// Map an integer mode to a `Compression` variant.
fn compression_from_mode(
    mode: i32,
) -> Result<voxel_core::streams::compressed_data::Compression, &'static str> {
    crate::streams::compression_from_mode(mode)
}
