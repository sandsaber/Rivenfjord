//! Per-channel depth descriptor + defaults.
//!
//! Ported from `storage/voxel_format.{h,cpp}`. Describes the bit-depth of each
//! of a [`VoxelBuffer`]'s channels and the constraints on which depths each
//! channel may use. Used to round-trip a buffer's "format" across save/load and
//! to reconfigure a buffer in place.

use super::depth::{ChannelDepth, DEPTH_COUNT};
use super::voxel_buffer::{
    get_default_raw_value, ChannelId, VoxelBuffer, DEFAULT_CHANNEL_DEPTH,
    DEFAULT_INDICES_CHANNEL_DEPTH, DEFAULT_SDF_CHANNEL_DEPTH, DEFAULT_TYPE_CHANNEL_DEPTH,
    DEFAULT_WEIGHTS_CHANNEL_DEPTH, MAX_CHANNELS,
};

/// The version a saved format starts with. A format with another version is
/// not read.
pub const DATA_VERSION: i64 = 0;

/// Entries in a saved format: the version, then the depth of each channel.
pub const DATA_ENTRY_COUNT: usize = 1 + MAX_CHANNELS;

/// Why a saved format was not read at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatDataError {
    /// Not one entry.
    Empty,
    /// The first entry is this, where [`DATA_VERSION`] was expected.
    UnsupportedVersion(i64),
    /// This many entries, where [`DATA_ENTRY_COUNT`] were expected.
    WrongEntryCount(usize),
}

impl std::fmt::Display for FormatDataError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(formatter, "it has no entry, where the version {DATA_VERSION} comes first"),
            Self::UnsupportedVersion(version) => write!(formatter, "its version is {version}, where {DATA_VERSION} is the one that is read"),
            Self::WrongEntryCount(count) => write!(formatter, "it has {count} entries, where {DATA_ENTRY_COUNT} were expected: the version, then a depth per channel"),
        }
    }
}
const CHANNEL_IDS: [ChannelId; MAX_CHANNELS] = [
    ChannelId::Type,
    ChannelId::Sdf,
    ChannelId::Color,
    ChannelId::Indices,
    ChannelId::Weights,
    ChannelId::Data5,
    ChannelId::Data6,
    ChannelId::Data7,
];

/// A min/max range of supported [`ChannelDepth`]s for a given channel.
/// Matches `VoxelFormat::DepthRange` (C++ stores raw `uint32_t` depth indices).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DepthRange {
    pub min: ChannelDepth,
    pub max: ChannelDepth,
}

impl DepthRange {
    #[inline]
    pub fn contains(self, depth: ChannelDepth) -> bool {
        (depth as u8) >= (self.min as u8) && (depth as u8) <= (self.max as u8)
    }
}

/// Per-channel depth configuration. Matches `VoxelFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoxelFormat {
    /// One depth per channel, indexed by [`ChannelId`] discriminant.
    pub depths: [ChannelDepth; MAX_CHANNELS],
}

impl Default for VoxelFormat {
    fn default() -> Self {
        Self::new()
    }
}

impl VoxelFormat {
    /// Construct with the engine's default depths. Matches the C++ ctor.
    pub fn new() -> Self {
        let mut depths = [DEFAULT_CHANNEL_DEPTH; MAX_CHANNELS];
        depths[ChannelId::Type.index()] = DEFAULT_TYPE_CHANNEL_DEPTH;
        depths[ChannelId::Sdf.index()] = DEFAULT_SDF_CHANNEL_DEPTH;
        depths[ChannelId::Indices.index()] = DEFAULT_INDICES_CHANNEL_DEPTH;
        depths[ChannelId::Weights.index()] = DEFAULT_WEIGHTS_CHANNEL_DEPTH;
        // Color / Data5..7 stay at DEFAULT_CHANNEL_DEPTH (8-bit).
        Self { depths }
    }

    /// The default raw value for `channel` at this format's depth for it.
    /// Matches `get_default_raw_value`.
    #[inline]
    pub fn default_raw_value(&self, channel: ChannelId) -> u64 {
        get_default_raw_value(channel, self.depths[channel.index()])
    }

    /// Which depths a channel may use. Matches `get_supported_depths`.
    pub fn supported_depths(channel: ChannelId) -> DepthRange {
        use ChannelDepth::*;
        match channel {
            // { 1, 2 } bytes → 8 or 16 bit.
            ChannelId::Type | ChannelId::Indices => DepthRange {
                min: Bit8,
                max: Bit16,
            },
            // { 1, 4 } bytes → 8, 16, 32 bit (the C++ max index 3 == 64-bit, but
            // the byte count 4 maps to DEPTH_32_BIT; the range is 1..=4 bytes).
            ChannelId::Sdf
            | ChannelId::Color
            | ChannelId::Data5
            | ChannelId::Data6
            | ChannelId::Data7 => DepthRange {
                min: Bit8,
                max: Bit32,
            },
            // { 2, 2 } bytes → 16 bit only.
            ChannelId::Weights => DepthRange {
                min: Bit16,
                max: Bit16,
            },
        }
    }

    /// Whether `channel` can hold voxels of `depth`.
    pub fn is_depth_supported(channel: ChannelId, depth: ChannelDepth) -> bool {
        Self::supported_depths(channel).contains(depth)
    }

    /// Gives `channel` a depth, and tells whether the format changed. It does
    /// not when the channel cannot hold that depth, nor when it already has
    /// it. Matches the Godot class's `set_channel_depth`, which emits
    /// `changed` when this returns `true`.
    pub fn set_channel_depth(&mut self, channel: ChannelId, depth: ChannelDepth) -> bool {
        if !Self::is_depth_supported(channel, depth) {
            return false;
        }
        let slot = &mut self.depths[channel.index()];
        if *slot == depth {
            return false;
        }
        *slot = depth;
        true
    }

    /// The form a format is saved in: the version, then the depth of each
    /// channel. Matches the Godot class's `_get_data`.
    pub fn to_data(&self) -> [i64; DATA_ENTRY_COUNT] {
        let mut entries = [DATA_VERSION; DATA_ENTRY_COUNT];
        for (depth, entry) in self.depths.iter().zip(entries.iter_mut().skip(1)) {
            *entry = i64::from(*depth as u8);
        }
        entries
    }

    /// Reads the form [`to_data`](Self::to_data) writes into this format. A
    /// depth that is none is left out, the channel it was for stays as it was,
    /// and the returned list names such channels. Matches the Godot class's
    /// `_set_data`.
    pub fn apply_data(&mut self, entries: &[i64]) -> Result<Vec<usize>, FormatDataError> {
        let depths: &[i64] = if entries.len() == MAX_CHANNELS {
            // The form this port wrote before it had a version entry: depths.
            entries
        } else {
            let (&version, depths) = entries.split_first().ok_or(FormatDataError::Empty)?;
            if version != DATA_VERSION {
                return Err(FormatDataError::UnsupportedVersion(version));
            }
            if depths.len() != MAX_CHANNELS {
                return Err(FormatDataError::WrongEntryCount(entries.len()));
            }
            depths
        };
        let mut skipped = Vec::new();
        for (index, &entry) in depths.iter().enumerate() {
            let depth = u8::try_from(entry)
                .ok()
                .filter(|&value| value < DEPTH_COUNT)
                .and_then(ChannelDepth::from_index);
            let Some(depth) = depth else {
                skipped.push(index);
                continue;
            };
            self.depths[index] = depth;
        }
        Ok(skipped)
    }

    /// A copy of `voxels` in this format, or `None` when it has it already.
    /// Distances keep their meaning, the other channels their raw value as far
    /// as the depth holds it.
    pub fn converted(&self, voxels: &VoxelBuffer) -> Option<VoxelBuffer> {
        if (0..MAX_CHANNELS).all(|channel| voxels.channel_depth(channel) == self.depths[channel]) {
            return None;
        }
        let mut buffer = VoxelBuffer::with_size(voxels.size());
        self.configure_buffer(&mut buffer);
        for channel in 0..MAX_CHANNELS {
            buffer.copy_channel_converting(voxels, channel);
        }
        buffer.clone_metadata_from(voxels);
        Some(buffer)
    }

    /// Reconfigure `vb` to this format, preserving its size. Matches
    /// `configure_buffer`. Clears the buffer.
    pub fn configure_buffer(&self, vb: &mut VoxelBuffer) {
        let size = vb.size();
        vb.create(size);
        apply_format_depths(vb, self);
    }
}

/// Apply this format's depths to `vb`'s channels (without reallocating).
fn apply_format_depths(vb: &mut VoxelBuffer, format: &VoxelFormat) {
    for (ci, channel) in CHANNEL_IDS.iter().copied().enumerate() {
        let depth = format.depths[ci];
        vb.set_channel_depth(ci, depth);
        vb.clear_channel(ci, get_default_raw_value(channel, depth));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vector3i;
    use crate::storage::voxel_buffer::channel_id_from_index;
    use ChannelDepth::*;

    #[test]
    fn default_format_depths() {
        let f = VoxelFormat::new();
        assert_eq!(f.depths[ChannelId::Type.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Sdf.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Color.index()], Bit8);
        assert_eq!(f.depths[ChannelId::Indices.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Weights.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Data5.index()], Bit8);
    }

    #[test]
    fn supported_depths_ranges() {
        assert_eq!(
            VoxelFormat::supported_depths(ChannelId::Type),
            DepthRange {
                min: Bit8,
                max: Bit16
            }
        );
        assert_eq!(
            VoxelFormat::supported_depths(ChannelId::Sdf),
            DepthRange {
                min: Bit8,
                max: Bit32
            }
        );
        assert_eq!(
            VoxelFormat::supported_depths(ChannelId::Weights),
            DepthRange {
                min: Bit16,
                max: Bit16
            }
        );
    }

    #[test]
    fn depth_range_contains() {
        let r = DepthRange {
            min: Bit8,
            max: Bit16,
        };
        assert!(r.contains(Bit8));
        assert!(r.contains(Bit16));
        assert!(!r.contains(Bit32));
    }

    #[test]
    fn default_raw_value_uses_format_depth() {
        let f = VoxelFormat::new();
        // SDF at 16-bit default = max positive snorm, i.e. far outside/air.
        assert_eq!(f.default_raw_value(ChannelId::Sdf), i16::MAX as u16 as u64);
        // Type at 16-bit default = 0 (air).
        assert_eq!(f.default_raw_value(ChannelId::Type), 0);
    }

    #[test]
    fn configure_buffer_applies_custom_depths_and_defaults() {
        let mut f = VoxelFormat::new();
        f.depths[ChannelId::Sdf.index()] = Bit32;
        f.depths[ChannelId::Color.index()] = Bit16;

        let mut vb = VoxelBuffer::with_size(Vector3i::new(2, 2, 2));
        vb.set_voxel_f(-3.0, 0, 0, 0, ChannelId::Sdf.index());

        f.configure_buffer(&mut vb);

        assert_eq!(vb.size(), Vector3i::new(2, 2, 2));
        assert_eq!(vb.channel_depth(ChannelId::Sdf.index()), Bit32);
        assert_eq!(vb.channel_depth(ChannelId::Color.index()), Bit16);
        assert_eq!(
            vb.get_voxel_f(0, 0, 0, ChannelId::Sdf.index()),
            crate::storage::voxel_buffer::SDF_FAR_OUTSIDE
        );
    }

    #[test]
    fn a_channel_takes_only_the_depths_it_supports() {
        let mut f = VoxelFormat::new();
        // The type channel holds 8 or 16 bits, the weights channel 16 only.
        assert!(!f.set_channel_depth(ChannelId::Type, Bit32));
        assert!(!f.set_channel_depth(ChannelId::Weights, Bit8));
        assert_eq!(f, VoxelFormat::new());

        // A channel that already has the depth does not change either.
        assert!(!f.set_channel_depth(ChannelId::Type, Bit16));

        assert!(f.set_channel_depth(ChannelId::Type, Bit8));
        assert_eq!(f.depths[ChannelId::Type.index()], Bit8);
        assert!(f.set_channel_depth(ChannelId::Sdf, Bit32));
        assert!(f.set_channel_depth(ChannelId::Color, Bit32));
    }

    #[test]
    fn every_channel_reports_the_depths_it_supports() {
        for index in 0..MAX_CHANNELS {
            let channel = channel_id_from_index(index).unwrap();
            for depth in [Bit8, Bit16, Bit32, Bit64] {
                assert_eq!(
                    VoxelFormat::is_depth_supported(channel, depth),
                    VoxelFormat::supported_depths(channel).contains(depth)
                );
                // No channel has 64 bits.
                assert!(!VoxelFormat::is_depth_supported(channel, Bit64));
            }
        }
    }

    #[test]
    fn the_saved_form_is_the_version_then_the_depths() {
        let f = VoxelFormat::new();
        assert_eq!(f.to_data(), [0, 1, 1, 0, 1, 1, 0, 0, 0]);

        let mut read = VoxelFormat::new();
        read.depths = [Bit32; MAX_CHANNELS];
        assert_eq!(read.apply_data(&f.to_data()), Ok(Vec::new()));
        assert_eq!(read, f);
    }

    #[test]
    fn a_saved_form_of_another_version_or_length_is_not_read() {
        let mut f = VoxelFormat::new();
        let before = f;
        assert_eq!(f.apply_data(&[]), Err(FormatDataError::Empty));
        assert_eq!(
            f.apply_data(&[1, 1, 1, 0, 1, 1, 0, 0, 0]),
            Err(FormatDataError::UnsupportedVersion(1))
        );
        assert_eq!(
            f.apply_data(&[0, 1, 1]),
            Err(FormatDataError::WrongEntryCount(3))
        );
        assert_eq!(
            f.apply_data(&[0, 1, 1, 0, 1, 1, 0, 0, 0, 0]),
            Err(FormatDataError::WrongEntryCount(10))
        );
        assert_eq!(f, before);
    }

    #[test]
    fn a_depth_that_is_none_is_left_out_of_a_saved_form() {
        let mut f = VoxelFormat::new();
        f.depths[ChannelId::Color.index()] = Bit32;
        f.depths[ChannelId::Data5.index()] = Bit16;
        // The color and data5 channels keep theirs, the rest take the form's.
        assert_eq!(f.apply_data(&[0, 0, 1, 9, 0, 1, -1, 1, 1]), Ok(vec![2, 5]));
        assert_eq!(f.depths[ChannelId::Type.index()], Bit8);
        assert_eq!(f.depths[ChannelId::Sdf.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Color.index()], Bit32);
        assert_eq!(f.depths[ChannelId::Indices.index()], Bit8);
        assert_eq!(f.depths[ChannelId::Data5.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Data6.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Data7.index()], Bit16);
    }

    #[test]
    fn the_earlier_form_without_a_version_is_read() {
        let mut f = VoxelFormat::new();
        assert_eq!(f.apply_data(&[0, 1, 0, 1, 1, 0, 0, 0]), Ok(Vec::new()));
        assert_eq!(f.depths[ChannelId::Type.index()], Bit8);
        assert_eq!(f.depths[ChannelId::Sdf.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Indices.index()], Bit16);
        assert_eq!(f.depths[ChannelId::Weights.index()], Bit16);
    }

    #[test]
    fn format_equality() {
        assert_eq!(VoxelFormat::new(), VoxelFormat::new());
        let mut f = VoxelFormat::new();
        f.depths[ChannelId::Color.index()] = Bit16;
        assert_ne!(f, VoxelFormat::new());
    }
}
