//! Writing the first model of a parsed `.vox` file into a voxel buffer.
//!
//! Ported from `streams/vox/vox_loader.cpp`. Where upstream reads the depth of
//! the color channel while writing the channel it is given, this reads the
//! depth of the channel it writes.

use super::data::Data;
use crate::storage::{ChannelDepth, VoxelBuffer};

/// What a voxel of the model becomes in the buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoxelValues {
    /// Its index in the palette of the file.
    Index,
    /// Its color from that palette, packed as tight as the channel allows.
    PackedColor,
}

/// Why a model was not written into a buffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteModelError {
    /// The channel holds 32 or 64 bits a voxel, where a model has 8 or 16.
    UnsupportedDepth(ChannelDepth),
    /// The data has no model.
    NoModels,
}

/// Writes the first model of `data` into `voxels`, which takes the model's
/// size and loses what it held. The voxels go to the channel of index
/// `channel`, each as `values` tells: its index in the palette of the file,
/// or that color packed. A color is packed into 2 bits a component where the
/// channel holds 8 bits, and 4 where it holds 16. A channel of another depth
/// is refused, once the buffer has the model's size. Data with no model is
/// refused before the buffer is touched.
pub fn write_model(
    data: &Data,
    voxels: &mut VoxelBuffer,
    channel: usize,
    values: VoxelValues,
) -> Result<(), WriteModelError> {
    let Some(model) = data.models.first() else {
        return Err(WriteModelError::NoModels);
    };
    voxels.create(model.size);
    let index = channel;
    voxels.decompress_channel(index);
    let depth = voxels.channel_depth(index);
    if !matches!(depth, ChannelDepth::Bit8 | ChannelDepth::Bit16) {
        return Err(WriteModelError::UnsupportedDepth(depth));
    }

    let source = data.palette();
    match (depth, values) {
        (ChannelDepth::Bit8, VoxelValues::Index) => {
            copy_bytes(voxels.channel_bytes_mut(index), &model.color_indexes);
        }
        (ChannelDepth::Bit16, VoxelValues::Index) => {
            widen_bytes(
                voxels.channel_bytes_mut(index),
                &model.color_indexes,
                u16::from,
            );
        }
        (ChannelDepth::Bit8, VoxelValues::PackedColor) => {
            let raw = voxels.channel_bytes_mut(index);
            for (byte, &color_index) in raw.iter_mut().zip(&model.color_indexes) {
                *byte = source[usize::from(color_index)].to_u8();
            }
        }
        (ChannelDepth::Bit16, VoxelValues::PackedColor) | (_, _) => widen_bytes(
            voxels.channel_bytes_mut(index),
            &model.color_indexes,
            |color_index| source[usize::from(color_index)].to_u16(),
        ),
    }
    Ok(())
}

/// Copies as many one-byte voxels as the channel and the model both have.
fn copy_bytes(raw: &mut [u8], voxels: &[u8]) {
    let count = raw.len().min(voxels.len());
    raw[..count].copy_from_slice(&voxels[..count]);
}

/// Writes one voxel in the first two bytes of every pair of the channel.
fn widen_bytes(raw: &mut [u8], voxels: &[u8], value: impl Fn(u8) -> u16) {
    for (pair, &voxel) in raw.chunks_exact_mut(2).zip(voxels) {
        pair.copy_from_slice(&value(voxel).to_le_bytes());
    }
}
