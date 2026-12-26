//! VoxelBuffer storage and conversions, VoxelRaycastResult and the VoxelNode base.

use godot::builtin::StringName;
use godot::classes::image::Format as ImageFormat;
use godot::classes::{Image, Node3D};
use godot::prelude::*;
use voxel_core::edition::voxel_tool::SdfRayHit;
use voxel_core::math::{Box3i, Vector3f, Vector3i};
use voxel_core::storage::{MetadataValue, VoxelBuffer, VoxelFormat};

pub(crate) const MAX_SCRIPT_VOXELS: u64 = 2_097_152;

pub(crate) fn validate_channel(channel: i32) -> Result<usize, &'static str> {
    let channel = usize::try_from(channel).map_err(|_| "channel must be non-negative")?;
    if channel >= voxel_core::storage::voxel_buffer::MAX_CHANNELS {
        return Err("channel is outside the supported range");
    }
    Ok(channel)
}

pub(crate) fn validate_buffer_size(
    size_x: i32,
    size_y: i32,
    size_z: i32,
) -> Result<Vector3i, &'static str> {
    let maximum = i32::try_from(voxel_core::storage::voxel_buffer::MAX_SIZE)
        .map_err(|_| "core maximum buffer size does not fit i32")?;
    if !(0..=maximum).contains(&size_x)
        || !(0..=maximum).contains(&size_y)
        || !(0..=maximum).contains(&size_z)
    {
        return Err("buffer dimensions must be between zero and MAX_SIZE");
    }
    let width = u64::try_from(size_x).map_err(|_| "buffer width must be non-negative")?;
    let height = u64::try_from(size_y).map_err(|_| "buffer height must be non-negative")?;
    let depth = u64::try_from(size_z).map_err(|_| "buffer depth must be non-negative")?;
    let volume = width
        .checked_mul(height)
        .and_then(|volume| volume.checked_mul(depth))
        .ok_or("buffer volume overflowed")?;
    if volume > MAX_SCRIPT_VOXELS {
        return Err("buffer volume exceeds the script allocation limit");
    }
    Ok(Vector3i::new(size_x, size_y, size_z))
}

pub(crate) fn validate_position(
    position: Vector3i,
    size: Vector3i,
) -> Result<Vector3i, &'static str> {
    if position.x < 0
        || position.y < 0
        || position.z < 0
        || position.x >= size.x
        || position.y >= size.y
        || position.z >= size.z
    {
        return Err("voxel position is outside the buffer");
    }
    Ok(position)
}

/// A raw voxel value a script gives as an `i64`. The engine hands a script
/// integer to an unsigned parameter by its bits, so a negative value is the
/// two's complement, with which a signed channel takes a value below zero.
pub(crate) fn raw_voxel_value(value: i64) -> u64 {
    value as u64
}

/// The script values a metadata entry may hold.
const METADATA_TYPES_MESSAGE: &str = "metadata must be nil, int, float, String, PackedByteArray, bool, Vector2/3/4, Rect2, Plane, Quaternion, AABB, Color, Dictionary, Array, or a packed array";

/// Convert a script value into stored metadata. The mapping follows the
/// value's held type exactly: Godot's Variant conversions are permissive (a
/// Dictionary or Array converts to a byte array, a bool to an int), so a
/// value must never be read through a narrower type.
pub(crate) fn metadata_from_variant(value: &Variant) -> Result<MetadataValue, &'static str> {
    use godot::builtin::VariantType as T;
    match value.get_type() {
        T::NIL => Ok(MetadataValue::Nil),
        T::INT => Ok(MetadataValue::Int(value.to::<i64>())),
        T::FLOAT => Ok(MetadataValue::Float(value.to::<f64>())),
        T::STRING => Ok(MetadataValue::Text(value.to::<GString>().to_string())),
        T::STRING_NAME => Ok(MetadataValue::Text(
            StringName::from_variant(value).to_string(),
        )),
        T::PACKED_BYTE_ARRAY => Ok(MetadataValue::Bytes(
            value.to::<PackedByteArray>().as_slice().to_vec(),
        )),
        // Wide (R7) types: bool, vectors, rect/plane/quaternion/AABB/color,
        // Dictionary, Array, and packed arrays map onto the Variant arm.
        T::BOOL
        | T::VECTOR2
        | T::VECTOR2I
        | T::RECT2
        | T::RECT2I
        | T::VECTOR3
        | T::VECTOR3I
        | T::VECTOR4
        | T::VECTOR4I
        | T::PLANE
        | T::QUATERNION
        | T::AABB
        | T::COLOR
        | T::DICTIONARY
        | T::ARRAY
        | T::PACKED_INT32_ARRAY
        | T::PACKED_INT64_ARRAY
        | T::PACKED_FLOAT32_ARRAY
        | T::PACKED_FLOAT64_ARRAY
        | T::PACKED_STRING_ARRAY
        | T::PACKED_VECTOR2_ARRAY
        | T::PACKED_VECTOR3_ARRAY
        | T::PACKED_COLOR_ARRAY => variant_wire_from_godot(value)
            .map(MetadataValue::Variant)
            .ok_or(METADATA_TYPES_MESSAGE),
        _ => Err(METADATA_TYPES_MESSAGE),
    }
}

pub(crate) fn metadata_to_variant(value: &MetadataValue) -> Variant {
    match value {
        MetadataValue::Nil => Variant::nil(),
        MetadataValue::Int(v) => v.to_variant(),
        MetadataValue::Float(v) => v.to_variant(),
        MetadataValue::Text(v) => GString::from(v.as_str()).to_variant(),
        MetadataValue::Bytes(v) => PackedByteArray::from(v.as_slice()).to_variant(),
        MetadataValue::Variant(v) => variant_wire_to_godot(v),
    }
}

fn variant_wire_to_godot(value: &voxel_core::streams::variant_wire::VariantWireValue) -> Variant {
    use godot::builtin::{Aabb as GAabb, Plane as GPlane, Rect2};
    use voxel_core::streams::variant_wire::VariantWireValue as V;
    match value {
        V::Nil => Variant::nil(),
        V::Bool(b) => b.to_variant(),
        V::Int(i) => i.to_variant(),
        V::Float(f) => f.to_variant(),
        V::Text(s) => GString::from(s.as_str()).to_variant(),
        V::Vector2(v) => godot::builtin::Vector2::new(v[0] as f32, v[1] as f32).to_variant(),
        V::Vector2i(v) => godot::builtin::Vector2i::new(v[0], v[1]).to_variant(),
        V::Rect2(v) => {
            Rect2::from_components(v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32).to_variant()
        }
        V::Rect2i(v) => {
            godot::builtin::Rect2i::from_components(v[0], v[1], v[2], v[3]).to_variant()
        }
        V::Vector3(v) => {
            godot::builtin::Vector3::new(v[0] as f32, v[1] as f32, v[2] as f32).to_variant()
        }
        V::Vector3i(v) => godot::builtin::Vector3i::new(v[0], v[1], v[2]).to_variant(),
        V::Vector4(v) => {
            godot::builtin::Vector4::new(v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32)
                .to_variant()
        }
        V::Vector4i(v) => godot::builtin::Vector4i::new(v[0], v[1], v[2], v[3]).to_variant(),
        V::Plane(v) => GPlane::new(
            godot::builtin::Vector3::new(v[0] as f32, v[1] as f32, v[2] as f32),
            v[3] as f32,
        )
        .to_variant(),
        V::Quaternion(v) => {
            godot::builtin::Quaternion::new(v[0] as f32, v[1] as f32, v[2] as f32, v[3] as f32)
                .to_variant()
        }
        V::Aabb(v) => GAabb::new(
            godot::builtin::Vector3::new(v[0] as f32, v[1] as f32, v[2] as f32),
            godot::builtin::Vector3::new(v[3] as f32, v[4] as f32, v[5] as f32),
        )
        .to_variant(),
        V::Color(v) => godot::builtin::Color::from_rgba(v[0], v[1], v[2], v[3]).to_variant(),
        V::Array(items) => {
            let mut arr = VarArray::new();
            for item in items {
                arr.push(&variant_wire_to_godot(item));
            }
            arr.to_variant()
        }
        V::Dictionary(pairs) => {
            let mut dict = VarDictionary::new();
            for (key, value) in pairs {
                let key = variant_wire_to_godot(key);
                let value = variant_wire_to_godot(value);
                dict.set(&key, &value);
            }
            dict.to_variant()
        }
        V::ByteArray(bytes) => PackedByteArray::from(bytes.as_slice()).to_variant(),
        V::Int32Array(items) => PackedInt32Array::from(items.as_slice()).to_variant(),
        V::Int64Array(items) => PackedInt64Array::from(items.as_slice()).to_variant(),
        V::Float32Array(items) => PackedFloat32Array::from(items.as_slice()).to_variant(),
        V::Float64Array(items) => PackedFloat64Array::from(items.as_slice()).to_variant(),
        V::StringArray(items) => {
            PackedStringArray::from_iter(items.iter().map(|s| GString::from(s.as_str())))
                .to_variant()
        }
        V::Vector2Array(items) => PackedVector2Array::from_iter(
            items
                .iter()
                .map(|v| godot::builtin::Vector2::new(v[0] as f32, v[1] as f32)),
        )
        .to_variant(),
        V::Vector3Array(items) => PackedVector3Array::from_iter(
            items
                .iter()
                .map(|v| godot::builtin::Vector3::new(v[0] as f32, v[1] as f32, v[2] as f32)),
        )
        .to_variant(),
        V::ColorArray(items) => PackedColorArray::from_iter(
            items
                .iter()
                .map(|c| godot::builtin::Color::from_rgba(c[0], c[1], c[2], c[3])),
        )
        .to_variant(),
    }
}

/// Convert a Godot Variant into the wide wire representation. Returns `None`
/// for types outside the supported metadata subset.
fn variant_wire_from_godot(
    value: &Variant,
) -> Option<voxel_core::streams::variant_wire::VariantWireValue> {
    variant_wire_from_godot_depth(value, 0)
}

/// Max nesting accepted from GDScript — matches the wire decoder's
/// `DecodeLimits::max_variant_depth` default.
const VARIANT_CONVERSION_MAX_DEPTH: u32 = 64;

fn variant_wire_from_godot_depth(
    value: &Variant,
    depth: u32,
) -> Option<voxel_core::streams::variant_wire::VariantWireValue> {
    use godot::builtin::VariantType as T;
    use voxel_core::streams::variant_wire::VariantWireValue as V;
    if depth > VARIANT_CONVERSION_MAX_DEPTH {
        return None; // cyclic or absurdly nested — reject whole-value
    }
    // Dispatch on the held type: `try_to` alone also accepts Godot's lossy
    // cross-type conversions (bool to int, packed bytes to String...).
    match value.get_type() {
        T::NIL => Some(V::Nil),
        T::BOOL => value.try_to::<bool>().ok().map(V::Bool),
        T::INT => value.try_to::<i64>().ok().map(V::Int),
        T::FLOAT => value.try_to::<f64>().ok().map(V::Float),
        T::STRING => value
            .try_to::<GString>()
            .ok()
            .map(|v| V::Text(v.to_string())),
        T::STRING_NAME => value
            .try_to::<StringName>()
            .ok()
            .map(|v| V::Text(v.to_string())),
        T::VECTOR2 => value
            .try_to::<godot::builtin::Vector2>()
            .ok()
            .map(|v| V::Vector2([v.x as f64, v.y as f64])),
        T::VECTOR2I => value
            .try_to::<godot::builtin::Vector2i>()
            .ok()
            .map(|v| V::Vector2i([v.x, v.y])),
        T::RECT2 => value.try_to::<godot::builtin::Rect2>().ok().map(|v| {
            V::Rect2([
                v.position.x as f64,
                v.position.y as f64,
                v.size.x as f64,
                v.size.y as f64,
            ])
        }),
        T::RECT2I => value
            .try_to::<godot::builtin::Rect2i>()
            .ok()
            .map(|v| V::Rect2i([v.position.x, v.position.y, v.size.x, v.size.y])),
        T::VECTOR3 => value
            .try_to::<godot::builtin::Vector3>()
            .ok()
            .map(|v| V::Vector3([v.x as f64, v.y as f64, v.z as f64])),
        T::VECTOR3I => value
            .try_to::<godot::builtin::Vector3i>()
            .ok()
            .map(|v| V::Vector3i([v.x, v.y, v.z])),
        T::VECTOR4 => value
            .try_to::<godot::builtin::Vector4>()
            .ok()
            .map(|v| V::Vector4([v.x as f64, v.y as f64, v.z as f64, v.w as f64])),
        T::VECTOR4I => value
            .try_to::<godot::builtin::Vector4i>()
            .ok()
            .map(|v| V::Vector4i([v.x, v.y, v.z, v.w])),
        T::PLANE => value.try_to::<godot::builtin::Plane>().ok().map(|v| {
            V::Plane([
                v.normal.x as f64,
                v.normal.y as f64,
                v.normal.z as f64,
                v.d as f64,
            ])
        }),
        T::QUATERNION => value
            .try_to::<godot::builtin::Quaternion>()
            .ok()
            .map(|v| V::Quaternion([v.x as f64, v.y as f64, v.z as f64, v.w as f64])),
        T::AABB => value.try_to::<godot::builtin::Aabb>().ok().map(|v| {
            V::Aabb([
                v.position.x as f64,
                v.position.y as f64,
                v.position.z as f64,
                v.size.x as f64,
                v.size.y as f64,
                v.size.z as f64,
            ])
        }),
        T::COLOR => value
            .try_to::<godot::builtin::Color>()
            .ok()
            .map(|v| V::Color([v.r, v.g, v.b, v.a])),
        T::DICTIONARY => value.try_to::<VarDictionary>().ok().and_then(|dict| {
            let mut pairs = Vec::new();
            for (key, item) in dict.iter_shared() {
                // Unsupported or over-deep contents reject the whole value
                // rather than half-converting it.
                let key = variant_wire_from_godot_depth(&key, depth + 1)?;
                let item = variant_wire_from_godot_depth(&item, depth + 1)?;
                pairs.push((key, item));
            }
            Some(V::Dictionary(pairs))
        }),
        T::ARRAY => value.try_to::<VarArray>().ok().and_then(|array| {
            let mut items = Vec::new();
            for item in array.iter_shared() {
                items.push(variant_wire_from_godot_depth(&item, depth + 1)?);
            }
            Some(V::Array(items))
        }),
        T::PACKED_BYTE_ARRAY => value
            .try_to::<PackedByteArray>()
            .ok()
            .map(|v| V::ByteArray(v.as_slice().to_vec())),
        T::PACKED_INT32_ARRAY => value
            .try_to::<PackedInt32Array>()
            .ok()
            .map(|v| V::Int32Array(v.as_slice().to_vec())),
        T::PACKED_INT64_ARRAY => value
            .try_to::<PackedInt64Array>()
            .ok()
            .map(|v| V::Int64Array(v.as_slice().to_vec())),
        T::PACKED_FLOAT32_ARRAY => value
            .try_to::<PackedFloat32Array>()
            .ok()
            .map(|v| V::Float32Array(v.as_slice().to_vec())),
        T::PACKED_FLOAT64_ARRAY => value
            .try_to::<PackedFloat64Array>()
            .ok()
            .map(|v| V::Float64Array(v.as_slice().to_vec())),
        T::PACKED_STRING_ARRAY => value
            .try_to::<PackedStringArray>()
            .ok()
            .map(|v| V::StringArray(v.as_slice().iter().map(|s| s.to_string()).collect())),
        T::PACKED_VECTOR2_ARRAY => value.try_to::<PackedVector2Array>().ok().map(|v| {
            V::Vector2Array(
                v.as_slice()
                    .iter()
                    .map(|v| [v.x as f64, v.y as f64])
                    .collect(),
            )
        }),
        T::PACKED_VECTOR3_ARRAY => value.try_to::<PackedVector3Array>().ok().map(|v| {
            V::Vector3Array(
                v.as_slice()
                    .iter()
                    .map(|v| [v.x as f64, v.y as f64, v.z as f64])
                    .collect(),
            )
        }),
        T::PACKED_COLOR_ARRAY => value
            .try_to::<PackedColorArray>()
            .ok()
            .map(|v| V::ColorArray(v.as_slice().iter().map(|c| [c.r, c.g, c.b, c.a]).collect())),
        _ => None,
    }
}

pub(crate) fn validate_finite_f64(value: f64) -> Result<f32, &'static str> {
    if !value.is_finite() || value < f64::from(-f32::MAX) || value > f64::from(f32::MAX) {
        return Err("value must be finite and representable as f32");
    }
    Ok(value as f32)
}

/// Convert a GDScript depth constant (DEPTH_8_BIT etc.) back to a
/// `ChannelDepth`. Returns `None` for out-of-range values. Mirrors the
/// `DEPTH_*` constants exposed to GDScript on `VoxelBufferGD`.
fn channel_depth_from_i64(value: i64) -> Option<voxel_core::storage::ChannelDepth> {
    use voxel_core::storage::ChannelDepth;
    match value {
        x if x == VoxelBufferGD::DEPTH_8_BIT => Some(ChannelDepth::Bit8),
        x if x == VoxelBufferGD::DEPTH_16_BIT => Some(ChannelDepth::Bit16),
        x if x == VoxelBufferGD::DEPTH_32_BIT => Some(ChannelDepth::Bit32),
        x if x == VoxelBufferGD::DEPTH_64_BIT => Some(ChannelDepth::Bit64),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// VoxelBufferGD — RefCounted wrapper around VoxelBuffer
// ---------------------------------------------------------------------------

/// A Godot `RefCounted` wrapping a [`VoxelBuffer`]. Exposes basic voxel
/// read/write to GDScript for testing and procedural generation.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelBuffer)]
pub struct VoxelBufferGD {
    base: Base<RefCounted>,
    buffer: VoxelBuffer,
}

#[godot_api]
impl IRefCounted for VoxelBufferGD {
    fn init(base: Base<RefCounted>) -> Self {
        // Empty until `create`, like upstream: a stream can then load a block
        // into it and give it the stored size.
        let mut buffer = VoxelBuffer::new(voxel_core::storage::Allocator::Default);
        VoxelFormat::new().configure_buffer(&mut buffer);
        Self { base, buffer }
    }
}

#[godot_api]
impl VoxelBufferGD {
    // ChannelId enum

    /// Channel used to store voxel types. Used by VoxelMesherBlocky.
    #[constant]
    const CHANNEL_TYPE: i64 = 0;

    /// Channel used to store SDF data (signed distance field). Used by
    /// VoxelMesherTransvoxel and other smooth meshers. Values should preferably
    /// be accessed as floats. Negative values are below the isosurface (inside
    /// matter), and positive values are above the surface (outside matter).
    #[constant]
    const CHANNEL_SDF: i64 = 1;

    /// Channel used to store color data. Used by VoxelMesherCubes.
    #[constant]
    const CHANNEL_COLOR: i64 = 2;

    /// Channel used to store material indices. Used with smooth voxels.
    #[constant]
    const CHANNEL_INDICES: i64 = 3;

    /// Channel used to store material weights, when more than one index can be
    /// stored per voxel. Used with smooth voxels.
    #[constant]
    const CHANNEL_WEIGHTS: i64 = 4;

    /// Free channel. Not used by the engine yet.
    #[constant]
    const CHANNEL_DATA5: i64 = 5;

    /// Free channel. Not used by the engine yet.
    #[constant]
    const CHANNEL_DATA6: i64 = 6;

    /// Free channel. Not used by the engine yet.
    #[constant]
    const CHANNEL_DATA7: i64 = 7;

    /// Maximum number of channels a VoxelBuffer can have.
    #[constant]
    const MAX_CHANNELS: i64 = 8;

    // ChannelMask enum

    /// Bitmask with one bit set at the position corresponding to CHANNEL_TYPE.
    #[constant]
    const CHANNEL_TYPE_BIT: i64 = 1;

    /// Bitmask with one bit set at the position corresponding to CHANNEL_SDF.
    #[constant]
    const CHANNEL_SDF_BIT: i64 = 2;

    /// Bitmask with one bit set at the position corresponding to CHANNEL_COLOR.
    #[constant]
    const CHANNEL_COLOR_BIT: i64 = 4;

    /// Bitmask with one bit set at the position corresponding to CHANNEL_INDICES.
    #[constant]
    const CHANNEL_INDICES_BIT: i64 = 8;

    /// Bitmask with one bit set at the position corresponding to CHANNEL_WEIGHTS.
    #[constant]
    const CHANNEL_WEIGHTS_BIT: i64 = 16;

    /// Bitmask with one bit set at the position corresponding to CHANNEL_DATA5.
    #[constant]
    const CHANNEL_DATA5_BIT: i64 = 32;

    /// Bitmask with one bit set at the position corresponding to CHANNEL_DATA6.
    #[constant]
    const CHANNEL_DATA6_BIT: i64 = 64;

    /// Bitmask with one bit set at the position corresponding to CHANNEL_DATA7.
    #[constant]
    const CHANNEL_DATA7_BIT: i64 = 128;

    /// Bitmask with all channel bits set.
    #[constant]
    const ALL_CHANNELS_MASK: i64 = 255;

    // Depth enum

    /// Voxels will be stored with 8 bits. Raw values will range from 0 to 255.
    /// Float values can take 255 values distributed from -10.0 to 10.0. Values
    /// outside the range will be clamped.
    #[constant]
    const DEPTH_8_BIT: i64 = 0;

    /// Voxels will be stored with 16 bits. Raw values will range from 0 to
    /// 65,535. Float values can take 65,535 values distributed from -500.0 to
    /// 500.0. Values outside the range will be clamped.
    #[constant]
    const DEPTH_16_BIT: i64 = 1;

    /// Voxels will be stored with 32 bits. Raw values will range from 0 to
    /// 4,294,967,295, and float values will use regular IEEE 754 representation
    /// (float).
    #[constant]
    const DEPTH_32_BIT: i64 = 2;

    /// Voxels will be stored with 64 bits. Raw values will range from 0 to
    /// 18,446,744,073,709,551,615, and float values will use regular IEEE 754
    /// representation (double).
    #[constant]
    const DEPTH_64_BIT: i64 = 3;

    /// How many depth configuration there are.
    #[constant]
    const DEPTH_COUNT: i64 = 4;

    // Compression enum

    /// The channel is not compressed. Every value is stored individually inside
    /// an array in memory.
    #[constant]
    const COMPRESSION_NONE: i64 = 0;

    /// All voxels of the channel have the same value, so they are stored as one
    /// single value, to save space.
    #[constant]
    const COMPRESSION_UNIFORM: i64 = 1;

    /// How many compression modes there are.
    #[constant]
    const COMPRESSION_COUNT: i64 = 2;

    // Allocator enum

    /// Uses Godot's default memory allocator (at time of writing, it is malloc).
    /// Preferred for occasional buffers with uncommon size, or very large size.
    #[constant]
    const ALLOCATOR_DEFAULT: i64 = 0;

    /// Uses a pool allocator. Can be faster than the default allocator buffers
    /// are created very frequently with similar size. This memory will remain
    /// allocated after use, under the assumption that other buffers will need it
    /// soon after. Does not support very large buffers (greater than 2
    /// megabytes).
    #[constant]
    const ALLOCATOR_POOL: i64 = 1;

    /// How many allocator modes there are.
    #[constant]
    const ALLOCATOR_COUNT: i64 = 2;

    // Uncategorized

    /// Maximum size a buffer can have when serialized. Buffers that contain
    /// uniform-compressed voxels can reach it, but in practice, the limit is
    /// much lower and depends on available memory.
    #[constant]
    const MAX_SIZE: i64 = 65535;

    /// Clears the buffer and gives it the specified size. As upstream's
    /// `create`, which clears before the size is set: every channel goes back
    /// to its default value at the depth it has, and the block metadata stays.
    #[func]
    fn create(&mut self, sx: i32, sy: i32, sz: i32) {
        let Ok(size) = validate_buffer_size(sx, sy, sz) else {
            godot_error!("VoxelBuffer.create: invalid buffer size");
            return;
        };
        let block_metadata = self.buffer.block_metadata().clone();
        self.buffer.create(size);
        self.buffer.set_block_metadata(block_metadata);
    }

    #[func]
    fn set_voxel(&mut self, value: i64, x: i32, y: i32, z: i32, #[opt(default = 0)] channel: i32) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.set_voxel: invalid channel");
            return;
        };
        let Ok(position) = validate_position(Vector3i::new(x, y, z), self.buffer.size()) else {
            godot_error!("VoxelBuffer.set_voxel: position is outside the buffer");
            return;
        };
        self.buffer.set_voxel(
            raw_voxel_value(value),
            position.x,
            position.y,
            position.z,
            channel,
        );
    }

    #[func]
    fn get_voxel(&self, x: i32, y: i32, z: i32, #[opt(default = 0)] channel: i32) -> i64 {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.get_voxel: invalid channel");
            return 0;
        };
        let Ok(position) = validate_position(Vector3i::new(x, y, z), self.buffer.size()) else {
            godot_error!("VoxelBuffer.get_voxel: position is outside the buffer");
            return 0;
        };
        // Read back the same way: a value with its top bit is negative.
        self.buffer
            .get_voxel(position.x, position.y, position.z, channel) as i64
    }

    #[func]
    fn get_size_x(&self) -> i32 {
        self.buffer.size().x
    }

    #[func]
    fn get_size_y(&self) -> i32 {
        self.buffer.size().y
    }

    #[func]
    fn get_size_z(&self) -> i32 {
        self.buffer.size().z
    }

    /// Apply a palette brush in one call. Zero erases, other indices fill air.
    /// Both input and output coordinates exclude the optional padding.
    #[func]
    fn edit_color_sphere(
        &mut self,
        center: Vector3,
        radius: f64,
        color: i32,
        #[opt(default = 0)] padding: i32,
    ) -> PackedVector3Array {
        let Ok(color) = u8::try_from(color) else {
            godot_error!("VoxelBuffer.edit_color_sphere: expected a palette index in 0..=255");
            return PackedVector3Array::new();
        };
        match voxel_core::edition::color_brush::edit_color_sphere(
            &mut self.buffer,
            Vector3f::new(center.x, center.y, center.z),
            radius,
            color,
            padding,
            MAX_SCRIPT_VOXELS,
        ) {
            Ok(cells) => cells
                .into_iter()
                .map(|p| Vector3::new(p.x as f32, p.y as f32, p.z as f32))
                .collect(),
            Err(message) => {
                godot_error!("VoxelBuffer.edit_color_sphere: {message}");
                PackedVector3Array::new()
            }
        }
    }

    #[func]
    fn fill_channel(&mut self, channel: i32, value: i64) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.fill_channel: invalid channel");
            return;
        };
        self.buffer.fill(raw_voxel_value(value), channel);
    }

    #[func]
    fn clear_channel(&mut self, channel: i32, value: i64) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.clear_channel: invalid channel");
            return;
        };
        self.buffer.clear_channel(channel, raw_voxel_value(value));
    }

    // -----------------------------------------------------------------
    // Canonical pinned VoxelBuffer methods (upstream 5828cbeb).
    // These expose the same names + parameter order as the C++ binding.
    // Every one delegates to voxel-core: its VoxelBuffer, its image exports,
    // or the buffer tool.
    // -----------------------------------------------------------------

    /// Returns the size of the buffer as a `Vector3i`.
    #[func]
    fn get_size(&self) -> godot::builtin::Vector3i {
        let s = self.buffer.size();
        godot::builtin::Vector3i::new(s.x, s.y, s.z)
    }

    /// Returns the raw integer voxel at `position` from the given channel.
    /// Matches the C++ `get_voxel_v(Vector3i, channel)` overload.
    #[func]
    fn get_voxel_v(&self, pos: godot::builtin::Vector3i, #[opt(default = 0)] channel: i32) -> i64 {
        self.get_voxel(pos.x, pos.y, pos.z, channel)
    }

    /// Sets the raw integer voxel at `position` in the given channel.
    /// Matches the C++ `set_voxel_v(value, Vector3i, channel)` overload.
    #[func]
    fn set_voxel_v(
        &mut self,
        value: i64,
        pos: godot::builtin::Vector3i,
        #[opt(default = 0)] channel: i32,
    ) {
        self.set_voxel(value, pos.x, pos.y, pos.z, channel);
    }

    /// Returns the float-interpreted voxel value at the given position.
    #[func]
    fn get_voxel_f(&self, x: i32, y: i32, z: i32, #[opt(default = 0)] channel: i32) -> f32 {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.get_voxel_f: invalid channel");
            return 0.0;
        };
        let Ok(position) = validate_position(Vector3i::new(x, y, z), self.buffer.size()) else {
            godot_error!("VoxelBuffer.get_voxel_f: position is outside the buffer");
            return 0.0;
        };
        self.buffer
            .get_voxel_f(position.x, position.y, position.z, channel)
    }

    /// Sets the voxel value at the given position from a float.
    #[func]
    fn set_voxel_f(
        &mut self,
        value: f32,
        x: i32,
        y: i32,
        z: i32,
        #[opt(default = 0)] channel: i32,
    ) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.set_voxel_f: invalid channel");
            return;
        };
        let Ok(position) = validate_position(Vector3i::new(x, y, z), self.buffer.size()) else {
            godot_error!("VoxelBuffer.set_voxel_f: position is outside the buffer");
            return;
        };
        if !value.is_finite() {
            godot_error!("VoxelBuffer.set_voxel_f: value must be finite");
            return;
        }
        self.buffer
            .set_voxel_f(value, position.x, position.y, position.z, channel);
    }

    /// Fill an entire channel with a raw integer value.
    /// Matches the C++ `fill(value, channel=0)` overload. The `channel`
    /// argument defaults to `0` (CHANNEL_TYPE) when omitted by GDScript.
    #[func]
    fn fill(&mut self, value: i64, #[opt(default = 0)] channel: i32) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.fill: invalid channel");
            return;
        };
        self.buffer.fill(raw_voxel_value(value), channel);
    }

    /// Fill a rectangular area with a raw integer value.
    /// Matches the C++ `fill_area(value, min, max, channel=0)` overload.
    #[func]
    fn fill_area(
        &mut self,
        value: i64,
        min: godot::builtin::Vector3i,
        max: godot::builtin::Vector3i,
        #[opt(default = 0)] channel: i32,
    ) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.fill_area: invalid channel");
            return;
        };
        self.buffer.fill_area(
            raw_voxel_value(value),
            Vector3i::new(min.x, min.y, min.z),
            Vector3i::new(max.x, max.y, max.z),
            channel,
        );
    }

    /// Fill an entire channel with a float value.
    /// Matches the C++ `fill_f(value, channel=0)` overload.
    #[func]
    fn fill_f(&mut self, value: f32, #[opt(default = 0)] channel: i32) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.fill_f: invalid channel");
            return;
        };
        if !value.is_finite() {
            godot_error!("VoxelBuffer.fill_f: value must be finite");
            return;
        }
        self.buffer.clear_channel_f(channel, value);
    }

    /// Fill a rectangular area with a float value.
    /// Matches the C++ `fill_area_f(value, min, max, channel=0)` overload.
    #[func]
    fn fill_area_f(
        &mut self,
        value: f32,
        min: godot::builtin::Vector3i,
        max: godot::builtin::Vector3i,
        #[opt(default = 0)] channel: i32,
    ) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.fill_area_f: invalid channel");
            return;
        };
        if !value.is_finite() {
            godot_error!("VoxelBuffer.fill_area_f: value must be finite");
            return;
        }
        // voxel-core's VoxelBuffer does not expose a native fill_area_f, so we
        // translate the float to a raw value through the channel's depth, then
        // delegate to fill_area. This matches the C++ behavior (which also
        // quantizes per-channel depth before writing).
        let depth = self.buffer.channel_depth(channel);
        let raw = voxel_core::storage::voxel_buffer::real_to_raw_voxel(value, depth);
        self.buffer.fill_area(
            raw,
            Vector3i::new(min.x, min.y, min.z),
            Vector3i::new(max.x, max.y, max.z),
            channel,
        );
    }

    /// Erases all contents of the buffer and resets its size to zero.
    /// Channel depths and default values are preserved.
    #[func]
    fn clear(&mut self) {
        self.buffer.clear();
    }

    /// Returns true if every voxel in the channel is equal.
    #[func]
    fn is_uniform(&self, channel: i32) -> bool {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.is_uniform: invalid channel");
            return true;
        };
        self.buffer.is_uniform(channel)
    }

    /// Compress any channel whose voxels are all equal to a uniform default.
    #[func]
    fn compress_uniform_channels(&mut self) {
        self.buffer.compress_uniform_channels();
    }

    /// Allocate a uniform channel into a full voxel array.
    #[func]
    fn decompress_channel(&mut self, channel: i32) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.decompress_channel: invalid channel");
            return;
        };
        self.buffer.decompress_channel(channel);
    }

    /// Returns the depth of a channel as one of the `DEPTH_*` constants.
    #[func]
    fn get_channel_depth(&self, channel: i32) -> i64 {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.get_channel_depth: invalid channel");
            return Self::DEPTH_8_BIT;
        };
        self.buffer.channel_depth(channel) as i64
    }

    /// Sets the depth of a channel. Resets the channel to a uniform default.
    #[func]
    fn set_channel_depth(&mut self, channel: i32, depth: i64) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.set_channel_depth: invalid channel");
            return;
        };
        let Some(depth) = channel_depth_from_i64(depth) else {
            godot_error!("VoxelBuffer.set_channel_depth: invalid depth");
            return;
        };
        self.buffer.set_channel_depth(channel, depth);
    }

    /// Returns the compression mode of a channel.
    #[func]
    fn get_channel_compression(&self, channel: i32) -> i64 {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.get_channel_compression: invalid channel");
            return Self::COMPRESSION_NONE;
        };
        self.buffer.channel_compression(channel) as i64
    }

    /// Returns the allocator this buffer uses (one of the `ALLOCATOR_*` constants).
    #[func]
    fn get_allocator(&self) -> i64 {
        self.buffer.allocator() as i64
    }

    /// Copy an entire channel from another `VoxelBuffer`. Both buffers must
    /// share the same size and the channel must use the same depth on both
    /// ends. Matches the C++ `copy_channel_from(other, channel)` overload.
    #[func]
    fn copy_channel_from(&mut self, other: Gd<Self>, channel: i32) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.copy_channel_from: invalid channel");
            return;
        };
        if self.base().instance_id() == other.instance_id() {
            return;
        }
        let bound = other.bind();
        if bound.buffer.size() != self.buffer.size() {
            godot_error!("VoxelBuffer.copy_channel_from: buffer sizes must match");
            return;
        }
        if bound.buffer.channel_depth(channel) != self.buffer.channel_depth(channel) {
            godot_error!("VoxelBuffer.copy_channel_from: channel depths must match");
            return;
        }
        self.buffer.copy_channel_from(&bound.buffer, channel);
    }

    /// Copy a rectangular area of one channel from another `VoxelBuffer`.
    /// Matches the C++ `copy_channel_from(other, src_min, src_max, dst_min, channel)` overload.
    #[func]
    fn copy_channel_from_area(
        &mut self,
        other: Gd<Self>,
        src_min: godot::builtin::Vector3i,
        src_max: godot::builtin::Vector3i,
        dst_min: godot::builtin::Vector3i,
        channel: i32,
    ) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.copy_channel_from_area: invalid channel");
            return;
        };
        self.with_source(other, |buffer, source| {
            if source.channel_depth(channel) != buffer.channel_depth(channel) {
                godot_error!("VoxelBuffer.copy_channel_from_area: channel depths must match");
                return;
            }
            buffer.copy_channel_from_area(
                source,
                Vector3i::new(src_min.x, src_min.y, src_min.z),
                Vector3i::new(src_max.x, src_max.y, src_max.z),
                Vector3i::new(dst_min.x, dst_min.y, dst_min.z),
                channel,
            );
        });
    }

    /// Nearest-neighbor 2:1 downscale of all channels from a region of `self`
    /// into a region of `dst`. Matches the C++ `downscale_to(dst, src_min, src_max, dst_min)` overload.
    #[func(gd_self)]
    fn downscale_to(
        this: Gd<Self>,
        mut dst: Gd<Self>,
        src_min: godot::builtin::Vector3i,
        src_max: godot::builtin::Vector3i,
        dst_min: godot::builtin::Vector3i,
    ) {
        let src_min = Vector3i::new(src_min.x, src_min.y, src_min.z);
        let src_max = Vector3i::new(src_max.x, src_max.y, src_max.z);
        let dst_min = Vector3i::new(dst_min.x, dst_min.y, dst_min.z);
        if this.instance_id() == dst.instance_id() {
            let source = this.bind().buffer.copy_to_owned();
            source.downscale_to(&mut dst.bind_mut().buffer, src_min, src_max, dst_min);
        } else {
            this.bind()
                .buffer
                .downscale_to(&mut dst.bind_mut().buffer, src_min, src_max, dst_min);
        }
    }

    /// Gets voxel data from a channel as uncompressed raw bytes. A channel
    /// kept as one value gives that value at every voxel, and is left as it
    /// is. Matches the C++ `get_channel_as_byte_array(channel)` overload.
    #[func]
    fn get_channel_as_byte_array(&self, channel_index: i32) -> PackedByteArray {
        let Ok(channel_index) = validate_channel(channel_index) else {
            godot_error!("VoxelBuffer.get_channel_as_byte_array: invalid channel_index");
            return PackedByteArray::new();
        };
        PackedByteArray::from(self.buffer.channel_bytes_in_full(channel_index).as_ref())
    }

    /// Replaces the raw bytes of a channel from a `PackedByteArray`, which
    /// must hold exactly `volume * byte_count(depth)` bytes. Returns `false`
    /// and changes nothing otherwise. Matches the C++
    /// `set_channel_from_byte_array(channel, source)` overload.
    #[func]
    fn set_channel_from_byte_array(&mut self, channel_index: i32, data: PackedByteArray) -> bool {
        let Ok(channel) = validate_channel(channel_index) else {
            godot_error!("VoxelBuffer.set_channel_from_byte_array: invalid channel");
            return false;
        };
        let size = self.buffer.size();
        let volume = (size.x as usize) * (size.y as usize) * (size.z as usize);
        let depth = self.buffer.channel_depth(channel);
        let needed = volume * depth.byte_size();
        let src = data.as_slice();
        if src.len() != needed {
            godot_error!(
                "VoxelBuffer.set_channel_from_byte_array: source has {} bytes, where {} are needed",
                src.len(),
                needed
            );
            return false;
        }
        self.buffer.decompress_channel(channel);
        let dst = self.buffer.channel_bytes_mut(channel);
        dst[..needed].copy_from_slice(&src[..needed]);
        true
    }

    /// Returns a `VoxelToolBuffer` editing this buffer resource in place.
    #[func]
    fn get_voxel_tool(&self) -> Gd<crate::voxel_tool::VoxelToolBufferGD> {
        crate::voxel_tool::VoxelToolBufferGD::new_for_buffer(self.to_gd())
    }

    // ---- Metadata (upstream `VoxelBuffer::set_block_metadata` family) ----
    //
    // Values are Variants the binding converts into `MetadataValue`. Objects,
    // callables and signals cannot be metadata. The values persist through
    // v4 block files.

    /// Value describing the whole buffer. `null` removes it. Non-data values
    /// (objects, callables) are rejected.
    #[func]
    fn set_block_metadata(&mut self, meta: Variant) {
        match metadata_from_variant(&meta) {
            Ok(value) => self.buffer.set_block_metadata(value),
            Err(error) => {
                godot_error!("VoxelBuffer.set_block_metadata: {error}");
            }
        }
    }

    /// Value describing the whole buffer, or `null`.
    #[func]
    fn get_block_metadata(&self) -> Variant {
        metadata_to_variant(self.buffer.block_metadata())
    }

    /// Attach `value` to the voxel at `pos`; `null` removes it.
    #[func]
    fn set_voxel_metadata(&mut self, pos: godot::builtin::Vector3i, value: Variant) {
        let position = Vector3i::new(pos.x, pos.y, pos.z);
        if validate_position(position, self.buffer.size()).is_err() {
            godot_error!("VoxelBuffer.set_voxel_metadata: position is outside the buffer");
            return;
        }
        match metadata_from_variant(&value) {
            Ok(value) => self.buffer.set_voxel_metadata(position, value),
            Err(error) => {
                godot_error!("VoxelBuffer.set_voxel_metadata: {error}");
            }
        }
    }

    /// Value of the voxel at `pos`, or `null`.
    #[func]
    fn get_voxel_metadata(&self, pos: godot::builtin::Vector3i) -> Variant {
        match self
            .buffer
            .voxel_metadata(Vector3i::new(pos.x, pos.y, pos.z))
        {
            Some(value) => metadata_to_variant(value),
            None => Variant::nil(),
        }
    }

    /// Remove the value attached to every voxel. The block value is kept; to
    /// remove one voxel's value pass `null` to `set_voxel_metadata`.
    #[func]
    fn clear_voxel_metadata(&mut self) {
        self.buffer.clear_all_voxel_metadata();
    }

    /// Remove the values attached to every voxel within `min_pos..max_pos`
    /// (inclusive).
    #[func]
    fn clear_voxel_metadata_in_area(
        &mut self,
        min_pos: godot::builtin::Vector3i,
        max_pos: godot::builtin::Vector3i,
    ) {
        let (mut min, mut max) = (
            Vector3i::new(min_pos.x, min_pos.y, min_pos.z),
            Vector3i::new(max_pos.x, max_pos.y, max_pos.z),
        );
        Vector3i::sort_min_max(&mut min, &mut max);
        self.buffer
            .clear_voxel_metadata_in_area(&Box3i::from_min_max(min, max + Vector3i::splat(1)));
    }

    /// Adopt the values of `src_buffer` within `src_min_pos..src_max_pos`
    /// (inclusive), moved so `src_min_pos` lands on `dst_min_pos`.
    #[func]
    fn copy_voxel_metadata_in_area(
        &mut self,
        src_buffer: Gd<VoxelBufferGD>,
        src_min_pos: godot::builtin::Vector3i,
        src_max_pos: godot::builtin::Vector3i,
        dst_min_pos: godot::builtin::Vector3i,
    ) {
        let (mut min, mut max) = (
            Vector3i::new(src_min_pos.x, src_min_pos.y, src_min_pos.z),
            Vector3i::new(src_max_pos.x, src_max_pos.y, src_max_pos.z),
        );
        Vector3i::sort_min_max(&mut min, &mut max);
        let dst_origin = Vector3i::new(dst_min_pos.x, dst_min_pos.y, dst_min_pos.z) - min;
        self.with_source(src_buffer, |buffer, source| {
            buffer.copy_voxel_metadata_in_area(
                source,
                Box3i::from_min_max(min, max + Vector3i::splat(1)),
                dst_origin,
            );
        });
    }

    /// Call `callback(position: Vector3i, metadata: Variant)` for every voxel
    /// carrying metadata within `min_pos..max_pos` (inclusive), in position
    /// order. The entries are captured before invoking the callback.
    #[func(gd_self)]
    fn for_each_voxel_metadata_in_area(
        this: Gd<Self>,
        callback: Callable,
        min_pos: godot::builtin::Vector3i,
        max_pos: godot::builtin::Vector3i,
    ) {
        let (mut min, mut max) = (
            Vector3i::new(min_pos.x, min_pos.y, min_pos.z),
            Vector3i::new(max_pos.x, max_pos.y, max_pos.z),
        );
        Vector3i::sort_min_max(&mut min, &mut max);
        let area = Box3i::from_min_max(min, max + Vector3i::splat(1));
        let entries = this.bind().metadata_snapshot(Some(area));
        Self::invoke_metadata_callback(&callback, entries);
    }

    /// Call `callback(position: Vector3i, metadata: Variant)` for every voxel
    /// carrying metadata, in position order, from a snapshot of the entries.
    #[func(gd_self)]
    fn for_each_voxel_metadata(this: Gd<Self>, callback: Callable) {
        let entries = this.bind().metadata_snapshot(None);
        Self::invoke_metadata_callback(&callback, entries);
    }

    // ---- 3D texture helpers (C++ SDF-ZXY texture bridge) ----

    /// Build a `ImageTexture3D` from the SDF channel, one Z slice per layer in
    /// ZXY layout. Only a 16-bit SDF channel in `FORMAT_R8` or `FORMAT_L8` is
    /// supported (as upstream). Returns `null` otherwise.
    #[func]
    fn create_3d_texture_from_sdf_zxy(
        &mut self,
        output_format: i32,
    ) -> Option<Gd<godot::classes::ImageTexture3D>> {
        let format = Self::texture_format(output_format)?;
        let layers = self.sdf_texture_layers(format)?;
        let size = self.buffer.size();
        let mut texture = godot::classes::ImageTexture3D::new_gd();
        let result = texture.create(format, size.y, size.x, size.z, false, &layers);
        if result != godot::global::Error::OK {
            godot_error!(
                "VoxelBuffer.create_3d_texture_from_sdf_zxy: texture creation failed ({result:?})"
            );
            return None;
        }
        Some(texture)
    }

    /// Replace the layers of `texture` with the current SDF channel. The
    /// texture must have been created by [`Self::create_3d_texture_from_sdf_zxy`]
    /// with the same buffer size and format.
    #[func]
    fn update_3d_texture_from_sdf_zxy(
        &mut self,
        mut existing_texture: Gd<godot::classes::ImageTexture3D>,
    ) {
        let format = existing_texture.get_format();
        let Some(layers) = self.sdf_texture_layers(format) else {
            return;
        };
        existing_texture.update(&layers);
    }

    /// One RGB image per height `y`, showing the SDF channel as blue
    /// (negative) to orange (positive) shades. `scale` multiplies the SDF
    /// before shading. Matches upstream `debug_print_sdf_y_slices`.
    #[func]
    fn debug_print_sdf_y_slices(&self, #[opt(default = 1.0)] scale: f32) -> Array<Gd<Image>> {
        if !scale.is_finite() {
            godot_error!("VoxelBuffer.debug_print_sdf_y_slices: scale must be finite");
            return Array::new();
        }
        let size = self.buffer.size();
        Array::from_iter((0..size.y).filter_map(|y| {
            let pixels =
                voxel_core::storage::image_export::sdf_y_slice_rgb8(&self.buffer, scale, y);
            Image::create_from_data(
                size.x,
                size.z,
                false,
                ImageFormat::RGB8,
                &PackedByteArray::from(pixels.as_slice()),
            )
        }))
    }

    // ---- Geometric transforms ----

    /// Mirror a channel along an axis (0=X, 1=Y, 2=Z).
    #[func]
    fn mirror(&mut self, axis: i32) {
        if !(0..3).contains(&axis) {
            godot_error!("VoxelBuffer.mirror: axis must be 0, 1 or 2");
            return;
        }
        self.buffer.mirror_all(axis as usize);
    }

    /// Rotate a channel 90° clockwise around an axis.
    #[func]
    fn rotate_90(&mut self, axis: i32, turns: i32) {
        if !(0..3).contains(&axis) {
            godot_error!("VoxelBuffer.rotate_90: axis must be 0, 1 or 2");
            return;
        }
        self.buffer.rotate_90_all(axis as usize, turns);
    }

    /// Replace each value `v` of a channel by `map[v]`. A value past the end
    /// of the map stays.
    #[func]
    fn remap_values(&mut self, channel: i32, map: PackedInt32Array) {
        let ch = channel as usize;
        if ch >= voxel_core::storage::voxel_buffer::MAX_CHANNELS {
            godot_error!("VoxelBuffer.remap_values: invalid channel");
            return;
        }
        self.buffer.decompress_channel(ch);
        let data = &mut self.buffer;
        let size = data.size();
        let sz = size.x as usize * size.y as usize * size.z as usize;
        for i in 0..sz {
            let val = data.get_voxel(
                (i % size.x as usize) as i32,
                ((i / size.x as usize) % size.y as usize) as i32,
                (i / (size.x as usize * size.y as usize)) as i32,
                ch,
            );
            let Some(mapped) = usize::try_from(val).ok().and_then(|at| map.get(at)) else {
                continue;
            };
            data.set_voxel(
                mapped.max(0) as u64,
                (i % size.x as usize) as i32,
                ((i / size.x as usize) % size.y as usize) as i32,
                (i / (size.x as usize * size.y as usize)) as i32,
                ch,
            );
        }
    }

    // ---- op_* family (channel-wide set operations) ----

    /// Take the shape of `other` out of this one: `max(this, -other)`, this
    /// buffer read from `channel` and the other from `other_channel`.
    #[func]
    fn op_difference(&mut self, other: Gd<Self>, channel: i32, other_channel: i32) {
        self.combine_channels(other, channel, other_channel, |a, b| a.max(-b));
    }

    /// Keep what both shapes hold: `max(this, other)`.
    #[func]
    fn op_intersection(&mut self, other: Gd<Self>, channel: i32, other_channel: i32) {
        self.combine_channels(other, channel, other_channel, f32::max);
    }

    /// Keep what either shape holds: `min(this, other)`.
    #[func]
    fn op_union(&mut self, other: Gd<Self>, channel: i32, other_channel: i32) {
        self.combine_channels(other, channel, other_channel, f32::min);
    }

    /// `this = this + other`, voxel by voxel, reading both as floats.
    #[func]
    fn op_add_buffer_f(&mut self, other: Gd<Self>, channel: i32) {
        self.buffer_op(other, channel, |buffer, other, channel| {
            buffer.op_add_buffer_f(other, channel)
        });
    }

    /// `this = this - other`, voxel by voxel, reading both as floats.
    #[func]
    fn op_sub_buffer_f(&mut self, other: Gd<Self>, channel: i32) {
        self.buffer_op(other, channel, |buffer, other, channel| {
            buffer.op_sub_buffer_f(other, channel)
        });
    }

    /// `this = this * other`, voxel by voxel, reading both as floats.
    #[func]
    fn op_mul_buffer_f(&mut self, other: Gd<Self>, channel: i32) {
        self.buffer_op(other, channel, |buffer, other, channel| {
            buffer.op_mul_buffer_f(other, channel)
        });
    }

    /// Element-wise minimum with `other`, reading both as floats.
    #[func]
    fn op_min_buffer_f(&mut self, other: Gd<Self>, channel: i32) {
        self.buffer_op(other, channel, |buffer, other, channel| {
            buffer.op_min_buffer_f(other, channel)
        });
    }

    /// Element-wise maximum with `other`, reading both as floats.
    #[func]
    fn op_max_buffer_f(&mut self, other: Gd<Self>, channel: i32) {
        self.buffer_op(other, channel, |buffer, other, channel| {
            buffer.op_max_buffer_f(other, channel)
        });
    }

    /// Multiplies every voxel of `channel` by `value`, read as a float.
    #[func]
    fn op_mul_value_f(&mut self, other: f32, channel: i32) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer.op_mul_value_f: invalid channel");
            return;
        };
        if !other.is_finite() {
            godot_error!("VoxelBuffer.op_mul_value_f: other must be finite");
            return;
        }
        self.buffer.op_mul_value_f(other, channel);
    }

    /// For every voxel, writes `value_if_less` into `dst_channel` when the
    /// source buffer's `src_channel` (read as a float) is below `threshold`,
    /// and `value_if_more` otherwise.
    #[func]
    #[allow(clippy::too_many_arguments)]
    fn op_select_less_src_f_dst_i_values(
        &mut self,
        src: Gd<Self>,
        src_channel: i32,
        threshold: f32,
        value_if_less: i64,
        value_if_more: i64,
        dst_channel: i32,
    ) {
        let Ok(src_channel) = validate_channel(src_channel) else {
            godot_error!("VoxelBuffer.op_select_less_src_f_dst_i_values: invalid source channel");
            return;
        };
        let Ok(dst_channel) = validate_channel(dst_channel) else {
            godot_error!(
                "VoxelBuffer.op_select_less_src_f_dst_i_values: invalid destination channel"
            );
            return;
        };
        if !threshold.is_finite() {
            godot_error!("VoxelBuffer.op_select_less_src_f_dst_i_values: threshold must be finite");
            return;
        }
        self.with_source(src, |buffer, source| {
            buffer.op_select_less_src_f_dst_i_values(
                source,
                src_channel,
                threshold,
                value_if_less,
                value_if_more,
                dst_channel,
            );
        });
    }

    /// Paste another buffer's channels into this one at an offset.
    #[func]
    fn paste(&mut self, other: Gd<Self>, min: godot::builtin::Vector3i, channel_mask: i64) {
        self.with_source(other, |buffer, source| {
            buffer.paste(
                source,
                Vector3i::zero(),
                Vector3i::new(min.x, min.y, min.z),
                channel_mask as u8,
            );
        });
    }
}

impl VoxelBufferGD {
    /// Borrow the underlying engine-agnostic [`VoxelBuffer`]. Used by sibling
    /// binding classes (mesher resources, modifiers) that need direct access
    /// to run voxel-core logic without round-tripping through Godot calls.
    pub fn core_buffer(&self) -> &VoxelBuffer {
        &self.buffer
    }

    /// Mutably borrow the underlying [`VoxelBuffer`].
    pub fn core_buffer_mut(&mut self) -> &mut VoxelBuffer {
        &mut self.buffer
    }

    /// Construct a `VoxelBufferGD` wrapping an already-built engine-agnostic
    /// [`VoxelBuffer`]. Used by sibling binding classes (e.g. `VoxelFormat`)
    /// that need to hand back a fully-configured Godot buffer from a core one.
    pub fn from_core(base: Base<RefCounted>, buffer: VoxelBuffer) -> Self {
        Self { base, buffer }
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    use voxel_core::storage::voxel_buffer::{MAX_CHANNELS, MAX_SIZE};

    #[test]
    fn validate_channel_rejects_values_outside_the_core_channel_range() {
        assert!(validate_channel(-1).is_err());
        assert!(validate_channel(MAX_CHANNELS as i32).is_err());
    }

    #[test]
    fn validate_buffer_size_rejects_negative_and_oversized_dimensions() {
        assert!(validate_buffer_size(-1, 1, 1).is_err());
        assert!(validate_buffer_size(MAX_SIZE as i32 + 1, 1, 1).is_err());
    }

    #[test]
    fn validate_buffer_size_rejects_overflowing_and_oversized_total_volume() {
        assert!(validate_buffer_size(MAX_SIZE as i32, MAX_SIZE as i32, MAX_SIZE as i32).is_err());
        assert!(validate_buffer_size(129, 128, 128).is_err());
        assert_eq!(
            validate_buffer_size(128, 128, 128),
            Ok(Vector3i::new(128, 128, 128))
        );
    }

    #[test]
    fn validate_position_rejects_coordinates_outside_the_buffer() {
        assert!(validate_position(Vector3i::new(-1, 0, 0), Vector3i::splat(4)).is_err());
    }
}

// ---------------------------------------------------------------------------
// VoxelRaycastResultGD — RefCounted result container
// ---------------------------------------------------------------------------

/// Result of a voxel raycast. Contains hit position, previous position,
/// and distance along the ray.
///
/// The pinned GDScript-facing properties (`distance`, `normal`, `position`,
/// `previous_position`) mirror upstream `VoxelRaycastResult`: read-only
/// members over values the raycast wrote.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelRaycastResult)]
pub struct VoxelRaycastResultGD {
    base: Base<RefCounted>,
    hit: Vector3i,
    previous: Vector3i,
    /// The pinned read-only `position` member.
    #[export]
    #[var(get = get_position, no_set)]
    position: PhantomVar<godot::builtin::Vector3i>,
    normal_value: Vector3f,
    /// The pinned read-only `previous_position` member.
    #[export]
    #[var(get = get_previous_position, no_set)]
    previous_position: PhantomVar<godot::builtin::Vector3i>,
    /// The pinned read-only `distance` member.
    #[export]
    #[var(get = get_distance, no_set)]
    distance: f32,
    /// The pinned read-only `normal` member.
    #[export]
    #[var(get = get_normal, no_set)]
    normal: PhantomVar<Vector3>,
}

#[godot_api]
impl IRefCounted for VoxelRaycastResultGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self::from_hit(
            base,
            SdfRayHit {
                position: Vector3i::zero(),
                previous_position: Vector3i::zero(),
                distance: 0.0,
                normal: Vector3f::zero(),
            },
        )
    }
}

impl VoxelBufferGD {
    /// Keep a snapshot only when the operation reads and writes this buffer.
    /// Overlapping regions always read their original source values.
    fn with_source(
        &mut self,
        source: Gd<Self>,
        operation: impl FnOnce(&mut VoxelBuffer, &VoxelBuffer),
    ) {
        if self.base().instance_id() == source.instance_id() {
            let snapshot = self.buffer.copy_to_owned();
            operation(&mut self.buffer, &snapshot);
        } else {
            operation(&mut self.buffer, &source.bind().buffer);
        }
    }

    fn with_channel_source(
        &mut self,
        other: Gd<Self>,
        channel: i32,
        operation: impl FnOnce(&mut VoxelBuffer, &VoxelBuffer, usize),
    ) {
        let Ok(channel) = validate_channel(channel) else {
            godot_error!("VoxelBuffer: invalid channel");
            return;
        };
        self.with_source(other, |buffer, source| operation(buffer, source, channel));
    }

    fn combine_channels(
        &mut self,
        other: Gd<Self>,
        channel: i32,
        other_channel: i32,
        combine: impl Fn(f32, f32) -> f32,
    ) {
        let Ok(other_channel) = validate_channel(other_channel) else {
            godot_error!("VoxelBuffer: invalid channel of the other buffer");
            return;
        };
        self.with_channel_source(other, channel, |buffer, source, channel| {
            if buffer.size() != source.size() {
                godot_error!("VoxelBuffer: both buffers must have the same size");
                return;
            }
            buffer.combine_f(source, channel, other_channel, combine);
        });
    }

    /// Shared checks of the two-buffer float operations: a valid channel,
    /// a `VoxelBuffer` of the same size and channel depth.
    fn buffer_op(
        &mut self,
        other: Gd<Self>,
        channel: i32,
        operation: impl FnOnce(&mut VoxelBuffer, &VoxelBuffer, usize),
    ) {
        self.with_channel_source(other, channel, |buffer, source, channel| {
            if buffer.size() != source.size() {
                godot_error!("VoxelBuffer: both buffers must have the same size");
                return;
            }
            if buffer.channel_depth(channel) != source.channel_depth(channel) {
                godot_error!("VoxelBuffer: both buffers must have the same channel depth");
                return;
            }
            operation(buffer, source, channel);
        });
    }

    fn metadata_snapshot(&self, area: Option<Box3i>) -> Vec<(Vector3i, MetadataValue)> {
        let mut entries: Vec<_> = self
            .buffer
            .voxel_metadata_entries()
            .filter(|(position, _)| area.is_none_or(|area| area.contains_point(*position)))
            .map(|(position, value)| (position, value.clone()))
            .collect();
        entries.sort_by_key(|(position, _)| (position.x, position.y, position.z));
        entries
    }

    /// Call `callback(position: Vector3i, metadata)` for each entry, in the
    /// order given.
    pub(crate) fn invoke_metadata_callback(
        callback: &Callable,
        entries: Vec<(Vector3i, MetadataValue)>,
    ) {
        if !callback.is_valid() {
            godot_error!("VoxelBuffer metadata iteration: callback is null");
            return;
        }
        for (position, value) in entries {
            let metadata = metadata_to_variant(&value);
            let mut args = VarArray::new();
            args.push(
                &godot::builtin::Vector3i::new(position.x, position.y, position.z).to_variant(),
            );
            args.push(&metadata);
            if let Err(error) = callback.callv(&args).try_to::<Variant>() {
                godot_error!(
                    "VoxelBuffer metadata iteration: callback failed at {position:?}: {error}"
                );
                return;
            }
        }
    }

    /// The two image formats the SDF texture bridge supports.
    fn texture_format(output_format: i32) -> Option<ImageFormat> {
        match ImageFormat::try_from_ord(output_format) {
            Some(format @ (ImageFormat::R8 | ImageFormat::L8)) => Some(format),
            _ => {
                godot_error!(
                    "VoxelBuffer.create_3d_texture_from_sdf_zxy: only FORMAT_R8 and FORMAT_L8 are supported"
                );
                None
            }
        }
    }

    /// The SDF channel as one image per Z level in `format`.
    fn sdf_texture_layers(&self, format: ImageFormat) -> Option<Array<Gd<Image>>> {
        let slices = match voxel_core::storage::image_export::sdf_to_unorm8_slices_zxy(&self.buffer)
        {
            Ok(slices) => slices,
            Err(reason) => {
                godot_error!("VoxelBuffer 3D texture: {reason} (the SDF channel must be 16-bit)");
                return None;
            }
        };
        let size = self.buffer.size();
        let mut layers = Array::new();
        for slice in slices {
            let image = Image::create_from_data(
                size.y,
                size.x,
                false,
                format,
                &PackedByteArray::from(slice.as_slice()),
            )?;
            layers.push(&image);
        }
        Some(layers)
    }
}

impl VoxelRaycastResultGD {
    /// Build a result from a core SDF raycast hit.
    pub(crate) fn from_hit(base: Base<RefCounted>, hit: SdfRayHit) -> Self {
        Self {
            base,
            hit: hit.position,
            previous: hit.previous_position,
            distance: hit.distance,
            normal_value: hit.normal,
            normal: PhantomVar::default(),
            position: PhantomVar::default(),
            previous_position: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl VoxelRaycastResultGD {
    /// Whether this result represents a valid hit. The DDA always advances at
    /// least one voxel before a hit, so a hit's position differs from the one
    /// before it; a default-constructed result reports no hit.
    #[func]
    fn did_hit(&self) -> bool {
        self.hit != self.previous
    }

    // -----------------------------------------------------------------
    // Pinned VoxelRaycastResult properties (read-only getters)
    // (upstream 5828cbeb: VoxelRaycastResult.xml).
    // -----------------------------------------------------------------

    /// Distance from the ray origin to the hit (upstream default `0.0`).
    #[func]
    fn get_distance(&self) -> f32 {
        self.distance
    }

    /// Unit vector pointing away from the surface that was hit (upstream
    /// default `Vector3(0, 0, 0)`). Only available when the producing
    /// `VoxelTool` was configured to compute normals.
    #[func]
    fn get_normal(&self) -> Vector3 {
        Vector3::new(
            self.normal_value.x,
            self.normal_value.y,
            self.normal_value.z,
        )
    }

    /// Integer position of the voxel that was hit (upstream default
    /// `Vector3i(0, 0, 0)`).
    #[func]
    fn get_position(&self) -> godot::builtin::Vector3i {
        godot::builtin::Vector3i::new(self.hit.x, self.hit.y, self.hit.z)
    }

    /// Integer position of the previous voxel along the ray before the final
    /// hit (upstream default `Vector3i(0, 0, 0)`).
    #[func]
    fn get_previous_position(&self) -> godot::builtin::Vector3i {
        godot::builtin::Vector3i::new(self.previous.x, self.previous.y, self.previous.z)
    }
}

// ---------------------------------------------------------------------------
// VoxelNodeGD — base Node3D for voxel volumes (VoxelNode equivalent)
// ---------------------------------------------------------------------------

/// Abstract volume API registered for ClassDB and GDScript constants.
/// gdext 0.5 requires engine bases, so both concrete terrains inherit
/// Node3D directly and register the same API on their own implementations.
#[derive(GodotClass)]
#[class(base = Node3D, tool, no_init, rename = VoxelNode)]
pub struct VoxelNodeGD {
    base: Base<Node3D>,
    /// The pinned GDScript-facing `stream` property.
    #[export]
    #[var(get = get_stream, set = set_stream)]
    stream: PhantomVar<Option<Gd<Resource>>>,
    /// The pinned GDScript-facing `generator` property.
    #[export]
    #[var(get = get_generator, set = set_generator)]
    generator: PhantomVar<Option<Gd<Resource>>>,
    /// Pinned `cast_shadow` (backing field; enum `ShadowCastingSetting`).
    /// Upstream default 1 (SHADOW_CASTING_SETTING_ONE_PASS).
    cast_shadow_value: i32,
    /// Pinned `gi_mode` (backing field; enum `GIMode`). Upstream default 0
    /// (GI_MODE_DISABLED).
    gi_mode_value: i32,
    /// Pinned `render_layers_mask` (backing field). Upstream default 1.
    render_layers_mask_value: i32,
    /// Pinned `format` resource (backing field; `None` until assigned).
    format_resource: Option<Gd<crate::engine::VoxelFormatGD>>,
    /// Pinned `generator` resource (backing field; `None` until assigned).
    generator_resource: Option<Gd<Resource>>,
    /// Pinned `mesher` resource (backing field; `None` until assigned).
    mesher_resource: Option<Gd<Resource>>,
    /// Pinned `stream` resource (backing field; `None` until assigned).
    stream_resource: Option<Gd<Resource>>,
    /// The pinned GDScript-facing `mesher` property.
    #[export]
    #[var(get = get_mesher, set = set_mesher)]
    mesher: PhantomVar<Option<Gd<Resource>>>,
    /// The pinned GDScript-facing `format` property.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "VoxelFormat", get = get_format, set = set_format)]
    format: PhantomVar<Option<Gd<crate::engine::VoxelFormatGD>>>,
    /// The pinned GDScript-facing `gi_mode` property.
    #[export]
    #[var(hint = ENUM, hint_string = "Disabled,Static (VoxelGI/SDFGI/LightmapGI),Dynamic (VoxelGI only)", get = get_gi_mode, set = set_gi_mode)]
    gi_mode: PhantomVar<i32>,
    /// The pinned GDScript-facing `cast_shadow` property.
    #[export]
    #[var(hint = ENUM, hint_string = "Off,On,Double-Sided,Shadows Only", get = get_shadow_casting, set = set_shadow_casting)]
    cast_shadow: PhantomVar<i32>,
    /// The pinned GDScript-facing `render_layers_mask` property.
    #[export]
    #[var(hint = LAYERS_3D_RENDER, get = get_render_layers_mask, set = set_render_layers_mask)]
    render_layers_mask: PhantomVar<i32>,
    /// Whether the terrain streams blocks around viewers.
    #[export]
    auto_load: bool,
    /// Maximum view distance in voxels.
    #[export]
    max_view_distance: i64,
}

#[godot_api]
impl VoxelNodeGD {
    /// NodeConversionFlags: include instancer output as MultiMeshInstance
    /// chunks (canonical `NODE_CONVERSION_INCLUDE_INSTANCER`).
    #[constant]
    const NODE_CONVERSION_INCLUDE_INSTANCER: i64 = 1;
    /// NodeConversionFlags: include chunks internally hidden by the LOD system
    /// (canonical `NODE_CONVERSION_INCLUDE_INVISIBLE_BLOCKS`).
    #[constant]
    const NODE_CONVERSION_INCLUDE_INVISIBLE_BLOCKS: i64 = 2;
    /// NodeConversionFlags: apply material overrides present on the terrain to
    /// result chunks (canonical `NODE_CONVERSION_INCLUDE_MATERIAL_OVERRIDES`).
    #[constant]
    const NODE_CONVERSION_INCLUDE_MATERIAL_OVERRIDES: i64 = 4;

    /// Whether this node is currently streaming blocks.
    #[func]
    fn is_streaming(&self) -> bool {
        self.auto_load
    }

    /// The effective view distance in blocks (max_view_distance / 16, min 1).
    #[func]
    fn get_view_distance_blocks(&self) -> i64 {
        (self.max_view_distance / 16).max(1)
    }

    // -----------------------------------------------------------------
    // Pinned VoxelNode method
    // (upstream 5828cbeb: VoxelNode.xml).
    // -----------------------------------------------------------------

    /// The base node owns no terrain. Only concrete volumes can export meshes.
    #[func]
    fn convert_to_nodes(&self, _flags: i32) -> Option<Gd<godot::classes::Node3D>> {
        // As upstream: the base node holds no meshes to convert. The terrains
        // have the method of their own.
        godot_error!(
            "VoxelNode.convert_to_nodes: not implemented here, use VoxelTerrain.convert_to_nodes or VoxelLodTerrain.convert_to_nodes"
        );
        None
    }

    /// The abstract node holds no voxels, so it has no tool: `null`. Use
    /// `VoxelTerrain.get_voxel_tool` or `VoxelLodTerrain.get_voxel_tool`.
    #[func]
    fn get_voxel_tool(&self) -> Option<Gd<crate::voxel_tool::VoxelToolGD>> {
        None
    }

    /// The abstract node holds no voxels, so nothing needs saving and the
    /// tracker is complete. Use `VoxelTerrain.save_modified_blocks` or
    /// `VoxelLodTerrain.save_modified_blocks`.
    #[func]
    fn save_modified_blocks(&mut self) -> Gd<crate::engine::VoxelSaveCompletionTrackerGD> {
        Gd::from_init_fn(crate::engine::VoxelSaveCompletionTrackerGD::init)
    }

    // -----------------------------------------------------------------
    // Pinned VoxelNode properties
    // (upstream 5828cbeb: VoxelNode.xml).
    // -----------------------------------------------------------------

    /// Shadow casting mode used by terrain meshes (enum
    /// `GeometryInstance3D.ShadowCastingSetting`; upstream default 1).
    #[func]
    fn get_shadow_casting(&self) -> i32 {
        self.cast_shadow_value
    }

    #[func]
    fn set_shadow_casting(&mut self, mode: i32) {
        if !(0..=3).contains(&mode) {
            godot_error!("VoxelNode.set_shadow_casting: invalid shadow mode");
            return;
        }
        self.cast_shadow_value = mode;
    }

    /// Overrides the default format of voxels (`None` = engine default).
    #[func]
    fn get_format(&self) -> Option<Gd<crate::engine::VoxelFormatGD>> {
        self.format_resource.clone()
    }

    #[func]
    fn set_format(&mut self, format: Option<Gd<crate::engine::VoxelFormatGD>>) {
        self.format_resource = format;
    }

    /// Procedural generator used to load voxel blocks when not present in the
    /// stream (`None` until assigned).
    #[func]
    fn get_generator(&self) -> Option<Gd<Resource>> {
        self.generator_resource.clone()
    }

    #[func]
    fn set_generator(&mut self, generator: Option<Gd<Resource>>) {
        if generator
            .as_ref()
            .is_some_and(|resource| !crate::terrain::is_generator_resource(resource))
        {
            godot_error!("Unsupported voxel generator resource");
            return;
        }
        self.generator_resource = generator;
    }

    /// Global Illumination mode used by terrain meshes (enum
    /// `GeometryInstance3D.GIMode`; upstream default 0).
    #[func]
    fn get_gi_mode(&self) -> i32 {
        self.gi_mode_value
    }

    #[func]
    fn set_gi_mode(&mut self, mode: i32) {
        if !(0..=2).contains(&mode) {
            godot_error!("VoxelNode.set_gi_mode: invalid GI mode");
            return;
        }
        self.gi_mode_value = mode;
    }

    /// Defines how voxels are transformed into visible meshes (`None` until
    /// assigned).
    #[func]
    fn get_mesher(&self) -> Option<Gd<Resource>> {
        self.mesher_resource.clone()
    }

    #[func]
    fn set_mesher(&mut self, mesher: Option<Gd<Resource>>) {
        if mesher
            .as_ref()
            .is_some_and(|resource| !crate::terrain::is_mesher_resource(resource))
        {
            godot_error!("Unsupported voxel mesher resource");
            return;
        }
        self.mesher_resource = mesher;
    }

    /// Render layers mask used by terrain meshes (upstream default 1).
    #[func]
    fn get_render_layers_mask(&self) -> i32 {
        self.render_layers_mask_value
    }

    #[func]
    fn set_render_layers_mask(&mut self, mask: i32) {
        self.render_layers_mask_value = mask;
    }

    /// Primary source of persistent voxel data (`None` until assigned).
    #[func]
    fn get_stream(&self) -> Option<Gd<Resource>> {
        self.stream_resource.clone()
    }

    #[func]
    fn set_stream(&mut self, stream: Option<Gd<Resource>>) {
        if stream
            .as_ref()
            .is_some_and(|resource| !crate::streams::is_supported_stream(resource))
        {
            godot_error!("Unsupported voxel stream resource");
            return;
        }
        self.stream_resource = stream;
    }
}
