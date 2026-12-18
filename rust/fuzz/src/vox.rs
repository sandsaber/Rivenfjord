//! The first model of a vox file written into a buffer, and the file parsed
//! again.
//!
//! The last byte of the file says where the model goes, as a caller of the
//! loader chooses: its bits 0..3 the channel, bit 3 whether a voxel is its
//! index in the palette or its color. A model of at most 32 voxels a side is
//! written into every channel both ways.

use voxel_core::format::vox::{parse, write_model, Data, VoxelValues};
use voxel_core::math::Vector3i;
use voxel_core::storage::voxel_buffer::MAX_CHANNELS;
use voxel_core::storage::{ChannelDepth, VoxelBuffer};

/// Up to this many voxels a model is written into every channel, both as
/// indexes and as colors; a larger one once, as the last byte says.
const SMALL_MODEL_VOXELS: u64 = 32 * 32 * 32;

/// How far an input went through a vox file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Progress {
    /// The file does not parse.
    Rejected,
    /// It parses and has no model.
    NoModel,
    /// Its first model is written into a buffer, and it parses again.
    Written,
}

/// Parses the file, writes its first model into a buffer with the default
/// depths of its channels, and parses the file again: into the same models.
pub fn check_vox(data: &[u8]) -> Progress {
    let Ok(first) = parse(data) else {
        return Progress::Rejected;
    };
    if first.models.is_empty() {
        return Progress::NoModel;
    }
    // The last byte chooses the channel and what a voxel becomes in it.
    let choice = data.last().copied().unwrap_or(0);
    let channel = usize::from(choice & 0x07);
    let values = if choice & 0x08 == 0 {
        VoxelValues::Index
    } else {
        VoxelValues::PackedColor
    };
    let mut voxels = VoxelBuffer::with_size(Vector3i::zero());
    write_checked(&first, &mut voxels, channel, values);
    let small = first.models[0].size.volume_u64() <= SMALL_MODEL_VOXELS;
    if small {
        for channel in 0..MAX_CHANNELS {
            for values in [VoxelValues::Index, VoxelValues::PackedColor] {
                write_checked(&first, &mut voxels, channel, values);
            }
        }
    }
    let second = parse(data)
        .unwrap_or_else(|error| panic!("a file that parsed once does not parse again: {error}"));
    assert!(
        same_contents(&first, &second),
        "a file parsed twice gives different contents"
    );
    Progress::Written
}

/// Writes the first model with a default buffer and checks what was written:
/// the buffer takes the size of the model, and a voxel written as its index
/// is that index, at the width of the channel.
fn write_checked(data: &Data, voxels: &mut VoxelBuffer, channel: usize, values: VoxelValues) {
    write_model(data, voxels, channel, values).unwrap_or_else(|error| {
        panic!("the model of a parsed file is not written into a default buffer: {error:?}")
    });
    let model = &data.models[0];
    assert_eq!(
        voxels.size(),
        model.size,
        "a model gives the buffer another size than its own"
    );
    if values == VoxelValues::Index {
        let bytes = voxels.channel_bytes(channel);
        match voxels.channel_depth(channel) {
            ChannelDepth::Bit8 => assert_eq!(bytes, model.color_indexes.as_slice()),
            ChannelDepth::Bit16 => assert!(
                bytes.as_chunks::<2>().0.iter().copied().eq(model
                    .color_indexes
                    .iter()
                    .map(|&index| u16::from(index).to_le_bytes())),
                "a voxel is not its index in the 16 bits of the channel"
            ),
            depth => panic!("a model is written into a channel of {depth:?}"),
        }
    }
}

/// Whether two parses of a file give the same models, and the same scene:
/// its root, as many nodes, layers and materials. The root is named by its
/// id, and a node's id can be -1.
fn same_contents(a: &Data, b: &Data) -> bool {
    a.root_node_id() == b.root_node_id()
        && a.scene_graph.len() == b.scene_graph.len()
        && a.layer_count() == b.layer_count()
        && a.materials.len() == b.materials.len()
        && a.model_count() == b.model_count()
        && a.models
            .iter()
            .zip(&b.models)
            .all(|(x, y)| x.size == y.size && x.color_indexes == y.color_indexes)
}
