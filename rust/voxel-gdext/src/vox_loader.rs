//! Import MagicaVoxel files into Godot voxel buffers.

use godot::classes::FileAccess;
use godot::prelude::*;
use voxel_core::format::vox::{VoxError, VoxelValues, WriteModelError};
use voxel_core::storage::ChannelDepth;

/// Reads the first model of the vox file in `bytes` into `voxels`, each
/// voxel as `values` tells (see [`voxel_core::format::vox::write_model`]).
/// What `load_from_file` does once the file is read, with the parsed file
/// back for its palette.
fn load_vox_model(
    bytes: &[u8],
    voxels: &mut voxel_core::storage::VoxelBuffer,
    channel: usize,
    values: VoxelValues,
) -> Result<voxel_core::format::vox::Data, VoxLoadFailure> {
    let data = voxel_core::format::vox::parse(bytes).map_err(VoxLoadFailure::Parse)?;
    voxel_core::format::vox::write_model(&data, voxels, channel, values).map_err(|error| {
        match error {
            WriteModelError::UnsupportedDepth(depth) => VoxLoadFailure::UnsupportedDepth(depth),
            WriteModelError::NoModels => VoxLoadFailure::NoModels,
        }
    })?;
    Ok(data)
}

/// Why a vox file did not become a buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum VoxLoadFailure {
    /// The file is not one the parser reads.
    Parse(VoxError),
    /// The channel holds 32 or 64 bits a voxel.
    UnsupportedDepth(ChannelDepth),
    /// The file has no model.
    NoModels,
}

impl VoxLoadFailure {
    /// The `Error` code `load_from_file` returns for it.
    fn code(&self) -> godot::global::Error {
        match self {
            Self::Parse(VoxError::BadHeader) | Self::Parse(VoxError::UnexpectedEof) => {
                godot::global::Error::ERR_PARSE_ERROR
            }
            Self::Parse(_) => godot::global::Error::ERR_INVALID_DATA,
            Self::UnsupportedDepth(_) => godot::global::Error::ERR_INVALID_PARAMETER,
            Self::NoModels => godot::global::Error::ERR_INVALID_DATA,
        }
    }
}

/// Loads the first model of a MagicaVoxel `.vox` file into a `VoxelBuffer`.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelVoxLoader)]
pub struct VoxelVoxLoaderGD {
    base: Base<RefCounted>,
}

#[godot_api]
impl IRefCounted for VoxelVoxLoaderGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self { base }
    }
}

#[godot_api]
impl VoxelVoxLoaderGD {
    /// Whether this loader supports the given file extension (`.vox`). Not
    /// upstream's.
    #[func]
    fn supports_extension(&self, ext: GString) -> bool {
        ext.to_string().eq_ignore_ascii_case("vox")
    }

    /// Loads the voxels of the first model in the `.vox` file at `fpath` into
    /// `voxels`, which takes the model's size and loses what it held. The
    /// other models of the file are not loaded, and the transform of this
    /// one is not considered.
    ///
    /// The voxels go to `dst_channel`, the color channel by default. With a
    /// `palette`, each voxel is its index in the palette of the file, which
    /// the palette then holds. Without one, each voxel is its color, packed
    /// into 2 bits a component where the channel holds 8 bits, and 4 where
    /// it holds 16. A channel of another depth is refused, and so is a file
    /// that has no model, which leaves the buffer as it was.
    ///
    /// Returns an `Error` code, `OK` once the model is loaded.
    #[func]
    fn load_from_file(
        fpath: GString,
        voxels: Option<Gd<crate::voxel_buffer::VoxelBufferGD>>,
        palette: Option<Gd<crate::meshers::VoxelColorPaletteGD>>,
        #[opt(default = 2)] dst_channel: i32,
    ) -> i32 {
        use godot::obj::EngineEnum;
        let Some(mut voxels) = voxels else {
            godot_error!("VoxelVoxLoader.load_from_file: `voxels` is needed");
            return godot::global::Error::ERR_INVALID_PARAMETER.ord();
        };
        let Ok(channel) = crate::voxel_buffer::validate_channel(dst_channel) else {
            godot_error!("VoxelVoxLoader.load_from_file: {dst_channel} is no channel");
            return godot::global::Error::ERR_INVALID_PARAMETER.ord();
        };
        let Some(mut file) = FileAccess::open(&fpath, godot::classes::file_access::ModeFlags::READ)
        else {
            let error = FileAccess::get_open_error();
            godot_error!(
                "VoxelVoxLoader.load_from_file: '{fpath}' could not be opened ({error:?})"
            );
            return error.ord();
        };
        let length = i64::try_from(file.get_length()).unwrap_or(i64::MAX);
        let bytes = file.get_buffer(length);

        let values = if palette.is_some() {
            VoxelValues::Index
        } else {
            VoxelValues::PackedColor
        };
        let data = {
            let mut bound = voxels.bind_mut();
            match load_vox_model(bytes.as_slice(), bound.core_buffer_mut(), channel, values) {
                Ok(data) => data,
                Err(error) => {
                    let message = match &error {
                        VoxLoadFailure::Parse(error) => format!("{error}"),
                        VoxLoadFailure::UnsupportedDepth(depth) => {
                            format!("the channel holds {depth:?}, where 8 or 16 bits are needed")
                        }
                        VoxLoadFailure::NoModels => "the file has no model".to_string(),
                    };
                    godot_error!(
                        "VoxelVoxLoader.load_from_file: '{fpath}' was not loaded: {message}"
                    );
                    return error.code().ord();
                }
            }
        };
        // The palette takes the colors of the file.
        if let Some(mut palette) = palette {
            let palette = &mut *palette.bind_mut();
            for (index, color) in data.palette().iter().enumerate() {
                palette.set_color8(index, *color);
            }
        }
        godot::global::Error::OK.ord()
    }
}

#[cfg(test)]
mod vox_loader_tests {
    use super::{load_vox_model, VoxLoadFailure};
    use voxel_core::format::vox::{VoxError, VoxelValues};
    use voxel_core::math::Vector3i;
    use voxel_core::storage::{ChannelDepth, ChannelId, VoxelBuffer};

    /// A vox file with one model, 2 by 3 by 4, with one voxel of color 7,
    /// and a palette whose colors are 0x80 on every component.
    fn model_file() -> Vec<u8> {
        let mut bytes = b"VOX ".to_vec();
        bytes.extend_from_slice(&150u32.to_le_bytes());
        let mut chunk = |tag: &[u8; 4], payload: &[u8]| {
            bytes.extend_from_slice(tag);
            bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            bytes.extend_from_slice(&0u32.to_le_bytes());
            bytes.extend_from_slice(payload);
        };
        let size = [2u32, 3, 4]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>();
        chunk(b"SIZE", &size);
        chunk(b"XYZI", &[1, 0, 0, 0, 1, 2, 3, 7]);
        let mut palette = Vec::new();
        for _ in 1..256 {
            palette.extend_from_slice(&[0x80; 4]);
        }
        palette.extend_from_slice(&[0; 4]);
        chunk(b"RGBA", &palette);
        bytes
    }

    /// The voxel (1, 2, 3) of the file, in the axes of the buffer.
    const VOXEL: (i32, i32, i32) = (2, 3, 1);

    #[test]
    fn the_first_model_goes_into_a_buffer_of_its_size() {
        let bytes = model_file();
        let color = ChannelId::Color.index();

        // Without a palette a voxel is its color, 2 bits a component.
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(9));
        load_vox_model(&bytes, &mut voxels, color, VoxelValues::PackedColor).unwrap();
        assert_eq!(voxels.size(), Vector3i::new(3, 4, 2));
        assert_eq!(
            voxels.get_voxel(VOXEL.0, VOXEL.1, VOXEL.2, color),
            0b10101010
        );
        assert_eq!(voxels.get_voxel(0, 0, 0, color), 0);

        // With one a voxel is its index, widened where the channel holds 16 bits.
        let mut voxels = VoxelBuffer::with_size(Vector3i::zero());
        load_vox_model(&bytes, &mut voxels, color, VoxelValues::Index).unwrap();
        assert_eq!(voxels.get_voxel(VOXEL.0, VOXEL.1, VOXEL.2, color), 7);
        load_vox_model(
            &bytes,
            &mut voxels,
            ChannelId::Type.index(),
            VoxelValues::Index,
        )
        .unwrap();
        assert_eq!(
            voxels.get_voxel(VOXEL.0, VOXEL.1, VOXEL.2, ChannelId::Type.index()),
            7
        );
    }

    #[test]
    fn what_is_refused_gives_its_error_code() {
        use godot::global::Error;
        let bytes = model_file();

        // A channel of 32 bits, once the buffer has the model's size.
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(9));
        let sdf = ChannelId::Sdf.index();
        voxels.set_channel_depth(sdf, ChannelDepth::Bit32);
        assert_eq!(
            load_vox_model(&bytes, &mut voxels, sdf, VoxelValues::Index).err(),
            Some(VoxLoadFailure::UnsupportedDepth(ChannelDepth::Bit32))
        );
        assert_eq!(voxels.size(), Vector3i::new(3, 4, 2));
        assert_eq!(
            VoxLoadFailure::UnsupportedDepth(ChannelDepth::Bit32).code(),
            Error::ERR_INVALID_PARAMETER
        );

        // A file that is no vox file, or one that stops in the middle.
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(9));
        assert_eq!(
            load_vox_model(b"NOPE", &mut voxels, 0, VoxelValues::Index).err(),
            Some(VoxLoadFailure::Parse(VoxError::BadHeader))
        );
        assert_eq!(
            VoxLoadFailure::Parse(VoxError::BadHeader).code(),
            Error::ERR_PARSE_ERROR
        );
        assert_eq!(
            VoxLoadFailure::Parse(VoxError::UnexpectedEof).code(),
            Error::ERR_PARSE_ERROR
        );
        assert_eq!(
            VoxLoadFailure::Parse(VoxError::InvalidData("duplicate".into())).code(),
            Error::ERR_INVALID_DATA
        );
    }

    #[test]
    fn a_file_with_no_model_is_refused() {
        use godot::global::Error;
        // The header of a file, with no chunk after it: the parser reads it,
        // and it has no model.
        let mut bytes = b"VOX ".to_vec();
        bytes.extend_from_slice(&150u32.to_le_bytes());
        let mut voxels = VoxelBuffer::with_size(Vector3i::splat(9));
        assert_eq!(
            load_vox_model(&bytes, &mut voxels, 0, VoxelValues::Index).err(),
            Some(VoxLoadFailure::NoModels)
        );
        // There is no size to give the buffer: it keeps its own.
        assert_eq!(voxels.size(), Vector3i::splat(9));
        assert_eq!(VoxLoadFailure::NoModels.code(), Error::ERR_INVALID_DATA);
    }
}
