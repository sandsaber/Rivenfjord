//! Godot stream resources, storage configuration and compression settings.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use godot::classes::ProjectSettings;
use godot::prelude::*;
/// `VoxelStream.compression_mode` values: upstream's `VoxelBlockSerializer.Compression`.
pub(crate) const COMPRESSION_MODE_NONE: i32 = 0;
pub(crate) const COMPRESSION_MODE_LZ4: i32 = 1;
pub(crate) const COMPRESSION_MODE_ZSTD: i32 = 2;

use crate::staged_saves::StagedSaves;
use voxel_core::constants::voxel_constants::MAX_LOD;
use voxel_core::streams::compressed_data::{Compression, ZSTD_AVAILABLE};
use voxel_core::streams::{
    LoadResult, MemoryStream, OpenedSaves, RegionFilesStream, SaveLatencyStream, VoxelLoadQuery,
    VoxelSaveQuery, VoxelStream, VoxelStreamError,
};

// ---------------------------------------------------------------------------
// VoxelStreamGD — abstract base Resource for all streams
// ---------------------------------------------------------------------------
/// Abstract base resource for voxel streams. Subclasses: Memory, RegionFiles.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelStream)]
pub struct VoxelStreamGD {
    base: Base<Resource>,
    /// Compression mode used when saving blocks (backing field for the
    /// canonical `compression_mode` property). 0=None, 1=LZ4, 2=ZSTD.
    compression_mode_value: i32,
    /// Whether generator output is persisted on save (backing field for the
    /// canonical `save_generator_output` property).
    save_generator_output_value: bool,
    /// The pinned GDScript-facing `save_generator_output` property.
    #[export]
    #[var(get = get_save_generator_output, set = set_save_generator_output)]
    save_generator_output: PhantomVar<bool>,
    /// The pinned GDScript-facing `compression_mode` property.
    #[export]
    #[var(hint = ENUM, hint_string = "None,LZ4,ZSTD", get = get_compression_mode, set = set_compression_mode)]
    compression_mode: PhantomVar<i32>,
}
#[godot_api]
impl IResource for VoxelStreamGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            compression_mode_value: crate::streams::COMPRESSION_MODE_LZ4,
            save_generator_output_value: false,
            compression_mode: PhantomVar::default(),
            save_generator_output: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl VoxelStreamGD {
    /// The stream category name (base type).
    #[func]
    fn get_category(&self) -> GString {
        "stream".to_godot()
    }

    // ----- ResultCode enum (upstream 5828cbeb: VoxelStream.xml) -----

    /// An error occurred when loading the block; the request will be aborted.
    #[constant]
    const RESULT_ERROR: i64 = 0;

    /// The block was not found; the requester may fall back to a generator.
    #[constant]
    const RESULT_BLOCK_NOT_FOUND: i64 = 1;

    /// The block was found.
    #[constant]
    const RESULT_BLOCK_FOUND: i64 = 2;

    // ----- Canonical pinned methods (upstream 5828cbeb: VoxelStream.xml) -----

    /// Forces cached data to be saved. The abstract base has no cache, so this
    /// is a no-op; concrete streams override it. Matches `VoxelStream::flush`.
    #[func]
    fn flush(&mut self) {
        // Abstract base: no cache to flush.
    }

    /// Size of a stream block in voxels. The abstract base reports a 16³ block
    /// (the engine default); concrete streams may differ. Matches
    /// `VoxelStream::get_block_size`.
    #[func]
    fn get_block_size(&self) -> Vector3 {
        Vector3::new(16.0, 16.0, 16.0)
    }

    /// Bitmask of channels the stream persists (bit `i` set ⇒ channel `i`).
    /// The abstract base reports none, as upstream does. Matches
    /// `VoxelStream::get_used_channels_mask`.
    #[func]
    fn get_used_channels_mask(&self) -> i32 {
        0
    }

    /// Load a voxel block from the stream. The abstract base cannot load data,
    /// so it reports "not found" (`RESULT_BLOCK_NOT_FOUND`); the requester may
    /// then fall back to a generator. Matches `VoxelStream::load_voxel_block`.
    ///
    /// Returns the `RESULT_*` code; `RESULT_BLOCK_NOT_FOUND` (1) by default.
    #[func]
    fn load_voxel_block(
        &mut self,
        _out_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        _block_position: Vector3i,
        lod_index: i32,
    ) -> i32 {
        if crate::streams::checked_lod(lod_index).is_none() {
            return Self::RESULT_ERROR as i32;
        }
        Self::RESULT_BLOCK_NOT_FOUND as i32
    }

    /// Save a voxel block to the stream. The abstract base has no destination,
    /// so this is a no-op; concrete streams override it. Matches
    /// `VoxelStream::save_voxel_block`.
    #[func]
    fn save_voxel_block(
        &mut self,
        _buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        _block_position: Vector3i,
        _lod_index: i32,
    ) {
        // Abstract base: nowhere to save.
    }

    // ----- Canonical pinned properties (upstream 5828cbeb: VoxelStream.xml) -----

    /// Compression algorithm used when saving blocks (0=None, 1=LZ4, 2=ZSTD).
    /// Matches `compression_mode`.
    #[func]
    fn get_compression_mode(&self) -> i32 {
        self.compression_mode_value
    }

    #[func]
    fn set_compression_mode(&mut self, mode: i32) {
        if let Err(reason) = crate::streams::compression_from_mode(mode) {
            godot_error!("VoxelStream.set_compression_mode: {reason}");
            return;
        }
        self.compression_mode_value = mode;
    }

    /// Whether generator output is persisted on save (rather than only
    /// modified blocks). Matches `save_generator_output`.
    #[func]
    fn get_save_generator_output(&self) -> bool {
        self.save_generator_output_value
    }

    #[func]
    fn set_save_generator_output(&mut self, enabled: bool) {
        self.save_generator_output_value = enabled;
    }
}

/// Resolve Godot compression IDs to wire tags supported by the linked core.
pub(crate) fn compression_from_mode(mode: i32) -> Result<Compression, &'static str> {
    match mode {
        COMPRESSION_MODE_NONE => Ok(Compression::None),
        COMPRESSION_MODE_LZ4 => Ok(Compression::Lz4),
        COMPRESSION_MODE_ZSTD if ZSTD_AVAILABLE => Ok(Compression::Zstd),
        COMPRESSION_MODE_ZSTD => {
            Err("ZSTD (2) is not available in this build, which has no zstd; use LZ4 (1)")
        }
        _ => Err("mode must be one of 0 (None), 1 (LZ4), 2 (ZSTD)"),
    }
}

/// `VoxelStream` result codes.
/// Every channel of a buffer, as upstream `VoxelBuffer::ALL_CHANNELS_MASK`.
pub(crate) const ALL_CHANNELS_MASK: i32 = 255;
pub(crate) const RESULT_ERROR: i32 = 0;
pub(crate) const RESULT_BLOCK_FOUND: i32 = 2;
pub(crate) const RESULT_BLOCK_NOT_FOUND: i32 = 1;

pub(crate) fn checked_lod(lod: i32) -> Option<u8> {
    if (0..MAX_LOD as i32).contains(&lod) {
        Some(lod as u8)
    } else {
        godot_error!("LOD {lod} must be in 0..{MAX_LOD}");
        None
    }
}

/// Load one block through `stream` into `out_buffer`, which must already have
/// the terrain's format. See `VoxelStream.load_voxel_block`.
fn load_voxel_block_from(
    stream: &dyn VoxelStream,
    mut out_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
    block_position: Vector3i,
    lod_index: i32,
    caller: &str,
) -> i32 {
    let Some(lod_index) = checked_lod(lod_index) else {
        return RESULT_ERROR;
    };
    let position =
        voxel_core::math::Vector3i::new(block_position.x, block_position.y, block_position.z);
    let mut bound = out_buffer.bind_mut();
    match stream.load_voxel_block(VoxelLoadQuery::new(
        bound.core_buffer_mut(),
        position,
        lod_index,
    )) {
        Ok(LoadResult::Found) => RESULT_BLOCK_FOUND,
        Ok(LoadResult::FoundWithoutMetadata) => {
            godot_warn!("{caller}: the metadata of block {block_position} could not be read");
            RESULT_BLOCK_FOUND
        }
        Ok(LoadResult::NotFound) => RESULT_BLOCK_NOT_FOUND,
        Err(error) => {
            godot_error!("{caller}: {error}");
            RESULT_ERROR
        }
    }
}

/// Store a copy of `buffer` through `stream`. See `VoxelStream.save_voxel_block`.
fn save_voxel_block_to(
    stream: &dyn VoxelStream,
    buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
    block_position: Vector3i,
    lod_index: i32,
    caller: &str,
) {
    let Some(lod_index) = checked_lod(lod_index) else {
        return;
    };
    let position =
        voxel_core::math::Vector3i::new(block_position.x, block_position.y, block_position.z);
    let bound = buffer.bind();
    if let Err(error) = stream.save_voxel_block(VoxelSaveQuery::new(
        bound.core_buffer(),
        position,
        lod_index,
    )) {
        godot_error!("{caller}: {error}");
    }
}

/// Wait until everything saved so far reached `stream`'s storage.
fn flush_stream(stream: &dyn VoxelStream, caller: &str) {
    if let Err(error) = stream.flush() {
        godot_error!("{caller}: {error}");
    }
}

#[derive(Clone)]
pub(crate) struct MemoryStreamHandle {
    stream: Arc<MemoryStream>,
    /// What terrains page through: the same stream, saving as slowly as the
    /// resource asks.
    paged: Arc<SaveLatencyStream<MemoryStream>>,
}

impl Default for MemoryStreamHandle {
    fn default() -> Self {
        let stream = Arc::new(MemoryStream::new());
        stream.set_compression(Some(Compression::Lz4));
        Self {
            paged: Arc::new(SaveLatencyStream::new(stream.clone())),
            stream,
        }
    }
}

impl MemoryStreamHandle {
    #[cfg(test)]
    pub(crate) fn typed_stream(&self) -> Arc<MemoryStream> {
        self.stream.clone()
    }

    pub(crate) fn core_stream(&self) -> Arc<dyn VoxelStream> {
        self.paged.clone()
    }

    fn set_save_latency_usec(&self, usec: u32) {
        self.paged.set_latency_usec(usec);
    }

    fn set_save_generator_output(&self, enabled: bool) {
        self.stream.set_save_generator_output(enabled);
    }

    fn block_count(&self) -> usize {
        self.stream.len()
    }

    fn clear(&self) {
        self.stream.clear();
    }
}

#[derive(GodotClass)]
#[class(base = Resource, tool)]
pub struct VoxelStreamMemory {
    base: Base<Resource>,
    handle: MemoryStreamHandle,
    /// Pinned `artificial_save_latency_usec` (backing field). Upstream default 0.
    artificial_save_latency_usec_value: i32,
    /// The inherited GDScript-facing `save_generator_output` property.
    #[export]
    #[var(get = get_save_generator_output, set = set_save_generator_output)]
    save_generator_output: PhantomVar<bool>,
    /// Inherited `compression_mode` (backing field): 0 None, 1 LZ4, 2 ZSTD.
    compression_mode_value: i32,
    /// Inherited `save_generator_output` (backing field).
    save_generator_output_value: bool,
    /// The inherited GDScript-facing `compression_mode` property.
    #[export]
    #[var(hint = ENUM, hint_string = "None,LZ4,ZSTD", get = get_compression_mode, set = set_compression_mode)]
    compression_mode: PhantomVar<i32>,
    /// The pinned GDScript-facing `artificial_save_latency_usec` property.
    #[export]
    #[var(get = get_artificial_save_latency_usec, set = set_artificial_save_latency_usec)]
    artificial_save_latency_usec: PhantomVar<i32>,
}

#[godot_api]
impl IResource for VoxelStreamMemory {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            handle: MemoryStreamHandle::default(),
            artificial_save_latency_usec_value: 0,
            artificial_save_latency_usec: PhantomVar::default(),
            compression_mode_value: COMPRESSION_MODE_LZ4,
            save_generator_output_value: false,
            compression_mode: PhantomVar::default(),
            save_generator_output: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl VoxelStreamMemory {
    /// Compression algorithm used when saving blocks (0=None, 1=LZ4,
    /// 2=ZSTD). Inherited from `VoxelStream`.
    #[func]
    fn get_compression_mode(&self) -> i32 {
        self.compression_mode_value
    }

    #[func]
    fn set_compression_mode(&mut self, mode: i32) {
        match compression_from_mode(mode) {
            Ok(codec) => self.handle.stream.set_compression(Some(codec)),
            Err(reason) => {
                godot_error!("VoxelStreamMemory.set_compression_mode: {reason}");
                return;
            }
        }
        self.compression_mode_value = mode;
    }

    /// Whether the blocks a generator fills are kept in the stream as the
    /// terrain loads them, so they are loaded, not generated again, next
    /// time. Inherited from `VoxelStream`.
    #[func]
    fn get_save_generator_output(&self) -> bool {
        self.save_generator_output_value
    }

    #[func]
    fn set_save_generator_output(&mut self, enabled: bool) {
        self.save_generator_output_value = enabled;
        self.handle.set_save_generator_output(enabled);
    }
    #[func]
    fn get_block_count(&self) -> i32 {
        i32::try_from(self.handle.block_count()).unwrap_or(i32::MAX)
    }

    #[func]
    fn clear(&self) {
        self.handle.clear();
    }

    pub(crate) fn core_stream(&self) -> Arc<dyn VoxelStream> {
        self.handle.core_stream()
    }

    /// Load the block at `block_position` and `lod_index` into `out_buffer`.
    /// Returns a `RESULT_*` code of `VoxelStream`.
    #[func]
    fn load_voxel_block(
        &self,
        out_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        block_position: Vector3i,
        lod_index: i32,
    ) -> i32 {
        let stream = self.handle.core_stream();
        load_voxel_block_from(
            stream.as_ref(),
            out_buffer,
            block_position,
            lod_index,
            "VoxelStreamMemory.load_voxel_block",
        )
    }

    /// Store a copy of `buffer` as the block at `block_position` and `lod_index`.
    #[func]
    fn save_voxel_block(
        &self,
        buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        block_position: Vector3i,
        lod_index: i32,
    ) {
        let stream = self.handle.core_stream();
        save_voxel_block_to(
            stream.as_ref(),
            buffer,
            block_position,
            lod_index,
            "VoxelStreamMemory.save_voxel_block",
        );
    }

    /// Does nothing: this stream holds its blocks in memory.
    #[func]
    fn flush(&self) {
        let stream = self.handle.core_stream();
        flush_stream(stream.as_ref(), "VoxelStreamMemory.flush");
    }

    /// Size of a stream block in voxels. Inherited from `VoxelStream`.
    #[func]
    fn get_block_size(&self) -> Vector3 {
        let edge = (1u32 << self.handle.core_stream().get_block_size_po2()) as f32;
        Vector3::new(edge, edge, edge)
    }

    /// Bitmask of the channels the stream stores: all of them. Inherited from
    /// `VoxelStream`.
    #[func]
    fn get_used_channels_mask(&self) -> i32 {
        i32::from(self.handle.core_stream().get_used_channels_mask())
    }

    /// An error occurred when loading the block; the request will be aborted.
    #[constant]
    const RESULT_ERROR: i64 = RESULT_ERROR as i64;

    /// The block was not found; the requester may fall back on a generator.
    #[constant]
    const RESULT_BLOCK_NOT_FOUND: i64 = RESULT_BLOCK_NOT_FOUND as i64;

    /// The block was found.
    #[constant]
    const RESULT_BLOCK_FOUND: i64 = RESULT_BLOCK_FOUND as i64;

    // -----------------------------------------------------------------
    // Pinned VoxelStreamMemory properties
    // (upstream 5828cbeb: VoxelStreamMemory.xml).
    // -----------------------------------------------------------------

    /// Fakes long saving by making the calling thread sleep for some amount of
    /// time, in microseconds (upstream default 0).
    #[func]
    fn get_artificial_save_latency_usec(&self) -> i32 {
        self.artificial_save_latency_usec_value
    }

    #[func]
    fn set_artificial_save_latency_usec(&mut self, latency_usec: i32) {
        self.artificial_save_latency_usec_value = latency_usec.max(0);
        self.handle
            .set_save_latency_usec(latency_usec.max(0) as u32);
    }
}

/// Whether `resource` is one of the stream classes the terrain can page
/// through.
pub(crate) fn is_supported_stream(resource: &Gd<Resource>) -> bool {
    resource.clone().try_cast::<VoxelStreamMemory>().is_ok()
        || resource
            .clone()
            .try_cast::<VoxelStreamRegionFiles>()
            .is_ok()
        || is_script_stream(resource)
}

/// How an error names the script stream, when the build has it.
pub(crate) const SUPPORTED_SCRIPT_STREAM: &str = if cfg!(feature = "script-callbacks") {
    " or VoxelStreamScript"
} else {
    ""
};

#[cfg(feature = "script-callbacks")]
fn is_script_stream(resource: &Gd<Resource>) -> bool {
    resource
        .clone()
        .try_cast::<crate::script_callbacks::VoxelStreamScript>()
        .is_ok()
}

/// A build without the feature has no script stream to page through.
#[cfg(not(feature = "script-callbacks"))]
fn is_script_stream(_resource: &Gd<Resource>) -> bool {
    false
}

/// The core stream behind `resource`, shared with its direct block loads and
/// saves. `None` when `resource` is of another class or its settings are
/// invalid; the latter is reported.
pub(crate) fn resolve_core_stream(resource: Gd<Resource>) -> Option<Arc<dyn VoxelStream>> {
    if let Ok(stream) = resource.clone().try_cast::<VoxelStreamMemory>() {
        return Some(stream.bind().core_stream());
    }
    if let Ok(stream) = resource.clone().try_cast::<VoxelStreamRegionFiles>() {
        let stream = stream.bind();
        let handle = stream.handle.clone();
        let settings = stream.settings();
        drop(stream);
        let stream = handle.stream(&settings);
        if stream.is_none() {
            report_invalid_settings("VoxelStreamRegionFiles", &settings);
        }
        return stream.map(|stream| handle.saves.over(stream));
    }
    #[cfg(feature = "script-callbacks")]
    if let Ok(script) = resource
        .clone()
        .try_cast::<crate::script_callbacks::VoxelStreamScript>()
    {
        return Some(script.bind().core_stream(&script));
    }
    None
}

fn report_invalid_settings(caller: &str, settings: &RegionFilesSettings) {
    let reason = match &settings.validity {
        Ok(_) => String::from("the layout is not usable"),
        Err(error) => error.to_string(),
    };
    godot_error!(
        "{caller}: {reason} (directory=\"{}\", block_size_po2={}, region_size_po2={}, sector_size={}, compression_mode={})",
        settings.directory.display(),
        settings.block_size_po2,
        settings.region_size_po2,
        settings.sector_size,
        settings.compression_mode,
    );
}

/// Why the properties of a `VoxelStreamRegionFiles` cannot build a stream.
/// Ranges follow upstream `VoxelStreamRegionFiles::check_meta`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegionFilesSettingsError {
    BlockSizePo2(i32),
    RegionSizePo2(i32),
    SectorSize(i32),
    EmptyDirectory,
}

impl std::fmt::Display for RegionFilesSettingsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BlockSizePo2(po2) => write!(f, "block_size_po2 must be in 1..=8, got {po2}"),
            Self::RegionSizePo2(po2) => {
                write!(f, "region_size_po2 must be in 0..=7, got {po2}")
            }
            Self::SectorSize(size) => {
                write!(f, "sector_size must be in 1..=65535, got {size}")
            }
            Self::EmptyDirectory => write!(f, "directory is empty"),
        }
    }
}

/// Check the properties of a region files stream.
fn validate_settings(
    has_directory: bool,
    block_size_po2: i32,
    region_size_po2: i32,
    sector_size: i32,
) -> Result<(), RegionFilesSettingsError> {
    if !has_directory {
        return Err(RegionFilesSettingsError::EmptyDirectory);
    }
    if !(1..=8).contains(&block_size_po2) {
        return Err(RegionFilesSettingsError::BlockSizePo2(block_size_po2));
    }
    if !(0..=7).contains(&region_size_po2) {
        return Err(RegionFilesSettingsError::RegionSizePo2(region_size_po2));
    }
    if !(1..=65535).contains(&sector_size) {
        return Err(RegionFilesSettingsError::SectorSize(sector_size));
    }
    Ok(())
}

/// Everything a region files stream is built from. Compared as a whole: any
/// change rebuilds the stream, which drops its cached region files.
#[derive(Clone, PartialEq)]
struct RegionFilesSettings {
    directory: PathBuf,
    block_size_po2: i32,
    region_size_po2: i32,
    sector_size: i32,
    compression_mode: i32,
    save_generator_output: bool,
    block_checksums: bool,
    /// `Err` while a property holds a value a region file cannot store, or
    /// while `directory` is empty.
    validity: Result<(), RegionFilesSettingsError>,
}

/// Caches the stream of one `VoxelStreamRegionFiles`, so the terrain paging
/// through it and direct block loads and saves share their open region files.
#[derive(Clone, Default)]
pub(crate) struct RegionFilesHandle {
    cache: Arc<Mutex<RegionFilesCache>>,
    saves: Arc<StagedSaves>,
}

/// The settings a stream was built for, and the stream once they are usable.
type RegionFilesCache = Option<(RegionFilesSettings, Option<Arc<RegionFilesStream>>)>;

impl RegionFilesHandle {
    /// The stream for `settings`, rebuilt when they change. `None` when the
    /// settings are invalid.
    fn stream(&self, settings: &RegionFilesSettings) -> Option<Arc<RegionFilesStream>> {
        let mut cache = self.cache.lock().unwrap_or_else(|error| error.into_inner());
        if cache.as_ref().is_none_or(|(cached, _)| cached != settings) {
            let stream = settings.validity.ok().map(|_| {
                // A region of less than one block holds nothing, and so does
                // a sector.
                let stream = Arc::new(
                    RegionFilesStream::with_block_size(
                        settings.directory.clone(),
                        1i32 << settings.region_size_po2,
                        settings.sector_size.max(1) as u32,
                        settings.block_size_po2 as u8,
                    )
                    // The setter lets no other mode through.
                    .with_compression(
                        compression_from_mode(settings.compression_mode)
                            .unwrap_or(Compression::Lz4),
                    ),
                );
                stream.set_save_generator_output(settings.save_generator_output);
                stream.set_block_checksums(settings.block_checksums);
                stream
            });
            *cache = Some((settings.clone(), stream.clone()));
        }
        cache.as_ref().and_then(|(_, stream)| stream.clone())
    }

    /// Give `enabled` to the stream built for the current settings, if there
    /// is one: a terrain paging through it keeps the same stream.
    fn set_save_generator_output(&self, enabled: bool) {
        let mut cache = self.cache.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((settings, Some(stream))) = cache.as_mut() {
            settings.save_generator_output = enabled;
            stream.set_save_generator_output(enabled);
        }
    }

    fn set_compression(&self, mode: i32, codec: Compression) {
        let mut cache = self.cache.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((settings, Some(stream))) = cache.as_mut() {
            settings.compression_mode = mode;
            stream.set_compression(codec);
        }
    }

    /// [`Self::set_save_generator_output`], for block checksums.
    fn set_block_checksums(&self, enabled: bool) {
        let mut cache = self.cache.lock().unwrap_or_else(|error| error.into_inner());
        if let Some((settings, Some(stream))) = cache.as_mut() {
            settings.block_checksums = enabled;
            stream.set_block_checksums(enabled);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::math::Vector3i;
    use voxel_core::storage::VoxelBuffer;

    #[test]
    fn live_region_settings_reach_the_existing_paging_handle() {
        let handle = RegionFilesHandle::default();
        let mut settings = RegionFilesSettings {
            directory: std::env::temp_dir().join("voxel-gdext-unused"),
            block_size_po2: 4,
            region_size_po2: 5,
            sector_size: 512,
            compression_mode: COMPRESSION_MODE_LZ4,
            save_generator_output: false,
            block_checksums: false,
            validity: Ok(()),
        };
        let paged = handle.stream(&settings).unwrap();
        assert!(!paged.block_checksums(), "the switch is off unless set");
        handle.set_compression(COMPRESSION_MODE_NONE, Compression::None);
        handle.set_save_generator_output(true);
        handle.set_block_checksums(true);
        assert!(paged.get_save_generator_output());
        assert_eq!(paged.compression(), Compression::None);
        assert!(
            paged.block_checksums(),
            "the switch reaches the stream a terrain pages through"
        );
        settings.compression_mode = COMPRESSION_MODE_NONE;
        settings.save_generator_output = true;
        settings.block_checksums = true;
        assert!(Arc::ptr_eq(&paged, &handle.stream(&settings).unwrap()));
    }

    #[test]
    fn memory_handle_exposes_one_shared_stream() {
        let handle = MemoryStreamHandle::default();
        let core = handle.typed_stream();
        core.save_block(
            Vector3i::new(2, -1, 4),
            0,
            &VoxelBuffer::with_size(Vector3i::splat(1)),
        );

        assert_eq!(handle.block_count(), 1);
        assert_eq!(
            core.compressed_block_count(),
            1,
            "the default must reach the backing store"
        );
        handle.clear();
        assert_eq!(core.len(), 0);
    }
}

// ---------------------------------------------------------------------------
// VoxelStreamRegionFiles — disk persistence via .vxr region files
// ---------------------------------------------------------------------------

/// A Godot `Resource` that saves/loads voxel data to region files on disk.
/// Set the `directory` property to a writable folder, then assign this stream
/// to a [`VoxelTerrain`](crate::terrain::VoxelTerrain) to enable persistence.
///
/// `block_size_po2`, `region_size_po2`, `sector_size` and `compression_mode`
/// decide where and how blocks are stored, like upstream
/// `VoxelStreamRegionFiles`. The first save locks the layout and the channel
/// depths into a `meta.vxrm` file, which later streams read back. The default
/// region edge is 32 blocks (`region_size_po2 = 5`), the layout this port has
/// always written; upstream defaults to 16.
///
/// `block_checksums` is this port's own, off by default: on, a region file
/// the stream makes is of version 4, and one of version 3 becomes so at the
/// first save into it, under a sum of the header and one per block. Earlier
/// builds and the C++ module read no file of version 4.
#[derive(GodotClass)]
#[class(base = Resource, tool)]
pub struct VoxelStreamRegionFiles {
    base: Base<Resource>,
    /// The inherited GDScript-facing `save_generator_output` property.
    #[export]
    #[var(get = get_save_generator_output, set = set_save_generator_output)]
    save_generator_output: PhantomVar<bool>,
    /// Stream over that directory, keeping opened region files cached.
    handle: RegionFilesHandle,
    /// Pinned `block_size_po2` (backing field). Upstream default 4.
    block_size_po2_value: i32,
    /// log2 of the region edge in blocks (backing field). Upstream default 4.
    region_size_po2_value: i32,
    /// Sector size in bytes of new region files (backing field). Upstream
    /// default 512.
    sector_size_value: i32,
    /// The inherited GDScript-facing `compression_mode` property.
    #[export]
    #[var(hint = ENUM, hint_string = "None,LZ4,ZSTD", get = get_compression_mode, set = set_compression_mode)]
    compression_mode: PhantomVar<i32>,
    /// Directory where `.vxr` region files are stored.
    #[export]
    #[var(hint = DIR)]
    directory: GString,
    /// Whether region files are written under block checksums, in version 4.
    #[export]
    #[var(get = get_block_checksums, set = set_block_checksums)]
    block_checksums: PhantomVar<bool>,
    /// The pinned GDScript-facing `region_size_po2` property.
    #[export_group(name = "Dimensions")]
    #[export]
    #[var(get = get_region_size_po2, set = set_region_size_po2)]
    region_size_po2: PhantomVar<i32>,
    /// Inherited `compression_mode` (backing field): 0 None, 1 LZ4, 2 ZSTD.
    compression_mode_value: i32,
    /// Inherited `save_generator_output` (backing field).
    save_generator_output_value: bool,
    /// `block_checksums` (backing field).
    block_checksums_value: bool,
    /// The pinned GDScript-facing `block_size_po2` property.
    #[export]
    #[var(get = get_block_size_po2, set = set_block_size_po2)]
    block_size_po2: PhantomVar<i32>,
    /// The pinned GDScript-facing `sector_size` property.
    #[export]
    #[var(get = get_sector_size, set = set_sector_size)]
    sector_size: PhantomVar<i32>,
}

#[godot_api]
impl IResource for VoxelStreamRegionFiles {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            directory: GString::new(),
            handle: RegionFilesHandle::default(),
            block_size_po2_value: 4,
            region_size_po2_value: 5,
            sector_size_value: 512,
            block_size_po2: PhantomVar::default(),
            region_size_po2: PhantomVar::default(),
            sector_size: PhantomVar::default(),
            compression_mode_value: COMPRESSION_MODE_LZ4,
            save_generator_output_value: false,
            block_checksums_value: false,
            compression_mode: PhantomVar::default(),
            save_generator_output: PhantomVar::default(),
            block_checksums: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl VoxelStreamRegionFiles {
    /// Compression algorithm used when saving blocks (0=None, 1=LZ4,
    /// 2=ZSTD). Inherited from `VoxelStream`.
    #[func]
    fn get_compression_mode(&self) -> i32 {
        self.compression_mode_value
    }

    #[func]
    fn set_compression_mode(&mut self, mode: i32) {
        match compression_from_mode(mode) {
            Ok(codec) => self.handle.set_compression(mode, codec),
            Err(reason) => {
                godot_error!("VoxelStreamRegionFiles.set_compression_mode: {reason}");
                return;
            }
        }
        self.compression_mode_value = mode;
    }

    /// Whether the blocks a generator fills are written to the files as the
    /// terrain loads them, so they are loaded, not generated again, next
    /// time. Inherited from `VoxelStream`.
    #[func]
    fn get_save_generator_output(&self) -> bool {
        self.save_generator_output_value
    }

    #[func]
    fn set_save_generator_output(&mut self, enabled: bool) {
        self.save_generator_output_value = enabled;
        self.handle.set_save_generator_output(enabled);
    }

    /// Whether region files are written under block checksums, in version 4.
    /// This port's own property, off by default. On, a region file the
    /// stream makes is of version 4, and one of version 3 becomes so at the
    /// first save into it, in a single step or not at all: the file carries a
    /// sum of its header and one per block, and damage to either is refused
    /// instead of being loaded. Earlier builds and the C++ module read no
    /// file of version 4, and one changed to it does not change back when
    /// this is set to `false`: back the world up before turning it on.
    #[func]
    fn get_block_checksums(&self) -> bool {
        self.block_checksums_value
    }

    #[func]
    fn set_block_checksums(&mut self, enabled: bool) {
        self.block_checksums_value = enabled;
        self.handle.set_block_checksums(enabled);
    }
    /// The properties as the core stream needs them.
    fn settings(&self) -> RegionFilesSettings {
        let directory = ProjectSettings::singleton().globalize_path(&self.directory);
        let directory = PathBuf::from(directory.to_string());
        let validity = validate_settings(
            !self.directory.to_string().trim().is_empty(),
            self.block_size_po2_value,
            self.region_size_po2_value,
            self.sector_size_value,
        );
        RegionFilesSettings {
            directory,
            block_size_po2: self.block_size_po2_value,
            region_size_po2: self.region_size_po2_value,
            sector_size: self.sector_size_value,
            compression_mode: self.compression_mode_value,
            save_generator_output: self.save_generator_output_value,
            block_checksums: self.block_checksums_value,
            validity,
        }
    }

    /// The shared stream a terrain pages through, or `None` (reported) when
    /// the properties don't form a usable layout.
    fn stream(&self, caller: &str) -> Option<Arc<dyn VoxelStream>> {
        self.files(caller)
            .map(|files| self.handle.saves.over(files))
    }

    /// The region files under [`Self::stream`].
    fn files(&self, caller: &str) -> Option<Arc<RegionFilesStream>> {
        let settings = self.settings();
        let stream = self.handle.stream(&settings);
        if stream.is_none() {
            report_invalid_settings(caller, &settings);
        }
        stream
    }

    /// Load the block at `block_position` and `lod_index` from the region
    /// files into `out_buffer`, which may be uncreated. Returns a `RESULT_*`
    /// code of `VoxelStream`.
    #[func]
    fn load_voxel_block(
        &self,
        out_buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        block_position: Vector3i,
        lod_index: i32,
    ) -> i32 {
        let Some(stream) = self.stream("VoxelStreamRegionFiles.load_voxel_block") else {
            return RESULT_ERROR;
        };
        load_voxel_block_from(
            stream.as_ref(),
            out_buffer,
            block_position,
            lod_index,
            "VoxelStreamRegionFiles.load_voxel_block",
        )
    }

    /// Store a copy of `buffer` as the block at `block_position` and
    /// `lod_index` in the region files.
    #[func]
    fn save_voxel_block(
        &self,
        buffer: Gd<crate::voxel_buffer::VoxelBufferGD>,
        block_position: Vector3i,
        lod_index: i32,
    ) {
        let Some(stream) = self.stream("VoxelStreamRegionFiles.save_voxel_block") else {
            return;
        };
        save_voxel_block_to(
            stream.as_ref(),
            buffer,
            block_position,
            lod_index,
            "VoxelStreamRegionFiles.save_voxel_block",
        );
    }

    /// Wait until everything saved so far is written to the region files.
    #[func]
    fn flush(&self) {
        if let Some(stream) = self.stream("VoxelStreamRegionFiles.flush") {
            flush_stream(stream.as_ref(), "VoxelStreamRegionFiles.flush");
        }
    }

    /// Hold every block back until the game commits it with a save file of its
    /// own, so that a killed game opens both from the same save. This port's
    /// own; without it a block is in the region files as soon as it is saved.
    ///
    /// Call it with the properties set, before a terrain takes the stream.
    /// `number` is that of the save file the game found and `blocks` the count
    /// `prepare_save` gave it. Without a file `number` is 0. Without a count,
    /// also in a file of an older game, `blocks` is -1.
    ///
    /// Blocks of later saves are dropped: the game ended before their commit.
    /// When the game has a newer save file it cannot read, they may belong to
    /// it. With `keep_uncommitted` their log stays in `directory`, as
    /// `save-<number>.log.kept`.
    ///
    /// Returns `OK`, `ERR_DOES_NOT_EXIST` when the region files are already
    /// past the save asked for, `ERR_FILE_CORRUPT` when blocks of it are
    /// missing. Nothing is staged after `ERR_ALREADY_IN_USE`, when another
    /// stream of this game has the world, and after `ERR_CANT_OPEN`.
    #[func]
    fn open_saves(&self, number: i64, blocks: i64, keep_uncommitted: bool) -> godot::global::Error {
        use godot::global::Error;
        const CALLER: &str = "VoxelStreamRegionFiles.open_saves";
        let Ok(number) = u64::try_from(number) else {
            godot_error!("{CALLER}: number must not be negative, got {number}");
            return Error::ERR_CANT_OPEN;
        };
        let Some(files) = self.files(CALLER) else {
            return Error::ERR_CANT_OPEN;
        };
        let blocks = u64::try_from(blocks).ok();
        match self
            .handle
            .saves
            .open(files, number, blocks, keep_uncommitted)
        {
            Ok(OpenedSaves::Exact) => Error::OK,
            Ok(OpenedSaves::BlocksNewer(newer)) => {
                godot_warn!("{CALLER}: the region files have save {newer}, after save {number}");
                Error::ERR_DOES_NOT_EXIST
            }
            Ok(OpenedSaves::Damaged(reason)) => {
                godot_error!("{CALLER}: {reason}");
                Error::ERR_FILE_CORRUPT
            }
            Err(VoxelStreamError::UnsupportedOperation { .. }) => {
                godot_warn!("{CALLER}: another stream of this game stages the saves of this world");
                Error::ERR_ALREADY_IN_USE
            }
            Err(reason) => {
                godot_error!("{CALLER}: {reason}");
                Error::ERR_CANT_OPEN
            }
        }
    }

    /// Close the blocks of the next save and return their count, for the save
    /// file of the game. Call it once the tracker of `save_modified_blocks` is
    /// complete. Blocks saved from here on wait for the save after. When the
    /// save file could not be written, call it again for the next try.
    /// Returns -1 on failure.
    #[func]
    fn prepare_save(&self) -> i64 {
        const CALLER: &str = "VoxelStreamRegionFiles.prepare_save";
        let Some(files) = self.files(CALLER) else {
            return -1;
        };
        match self.handle.saves.prepare(&files) {
            Ok(blocks) => i64::try_from(blocks).unwrap_or(-1),
            Err(reason) => {
                godot_error!("{CALLER}: {reason}");
                -1
            }
        }
    }

    /// The save file `number` of the game is in place, one after the last. Its
    /// blocks go into the region files on a thread. A game killed before that
    /// ends gets them at the next `open_saves`. Returns `false` on failure.
    #[func]
    fn commit_save(&self, number: i64) -> bool {
        let committed = u64::try_from(number)
            .map_err(|_| format!("number must not be negative, got {number}"))
            .and_then(|number| self.handle.saves.commit(number));
        if let Err(reason) = &committed {
            godot_error!("VoxelStreamRegionFiles.commit_save: {reason}");
        }
        committed.is_ok()
    }

    // -----------------------------------------------------------------
    // Pinned VoxelStreamRegionFiles methods
    // (upstream 5828cbeb: VoxelStreamRegionFiles.xml).
    // -----------------------------------------------------------------

    /// Rewrite on-disk `.vxr` files to a new region/sector size. Keys:
    /// `region_size_po2`, `sector_size`. Requires the terrain to be closed.
    ///
    /// A file of VXR v4 stays of v4, under its sums: a conversion never takes
    /// them off a world. With `block_checksums` on, every region file of the
    /// world is of v4 after it.
    #[func]
    fn convert_files(&mut self, new_settings: VarDictionary) {
        let region_po2 = new_settings
            .get("region_size_po2")
            .and_then(|value| value.try_to::<i32>().ok())
            .unwrap_or(self.region_size_po2_value);
        let sector_size = new_settings
            .get("sector_size")
            .and_then(|value| value.try_to::<i32>().ok())
            .unwrap_or(self.sector_size_value);
        let block_po2 = new_settings
            .get("block_size_po2")
            .and_then(|value| value.try_to::<i32>().ok())
            .unwrap_or(self.block_size_po2_value);
        if let Err(error) = validate_settings(
            !self.directory.to_string().trim().is_empty(),
            block_po2,
            region_po2,
            sector_size,
        ) {
            godot_error!("VoxelStreamRegionFiles.convert_files: {error}");
            return;
        }
        let directory = self.settings().directory;
        // Drop the resource's cached handles. Other active stream owners
        // will prevent the core from changing the layout under their feet.
        self.handle
            .cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        match RegionFilesStream::convert_in_place(
            &directory,
            1 << region_po2,
            sector_size as u32,
            block_po2 as u8,
            self.block_checksums_value,
        ) {
            Ok(copied) => {
                self.block_size_po2_value = block_po2;
                self.region_size_po2_value = region_po2;
                self.sector_size_value = sector_size;
                let sums = if self.block_checksums_value {
                    " under block checksums"
                } else {
                    ""
                };
                godot_print!("VoxelStreamRegionFiles.convert_files: rewrote {copied} blocks{sums}");
            }
            Err(error) => godot_error!("VoxelStreamRegionFiles.convert_files: {error}"),
        }
    }

    /// Size of a stream block in voxels, from `block_size_po2`. Inherited from
    /// `VoxelStream`.
    #[func]
    fn get_block_size(&self) -> Vector3 {
        let edge = (1u32 << self.block_size_po2_value.clamp(0, 8)) as f32;
        Vector3::new(edge, edge, edge)
    }

    /// Bitmask of the channels the stream stores: all of them, since the
    /// files can hold any channel. Does not need a valid directory.
    /// Inherited from `VoxelStream`.
    #[func]
    fn get_used_channels_mask(&self) -> i32 {
        ALL_CHANNELS_MASK
    }

    /// An error occurred when loading the block; the request will be aborted.
    #[constant]
    const RESULT_ERROR: i64 = RESULT_ERROR as i64;

    /// The block was not found; the requester may fall back on a generator.
    #[constant]
    const RESULT_BLOCK_NOT_FOUND: i64 = RESULT_BLOCK_NOT_FOUND as i64;

    /// The block was found.
    #[constant]
    const RESULT_BLOCK_FOUND: i64 = RESULT_BLOCK_FOUND as i64;

    /// Edge of a region in blocks, as a `Vector3` (canonical `get_region_size`).
    #[func]
    fn get_region_size(&self) -> Vector3 {
        let blocks_per_axis = 2f32.powi(self.region_size_po2_value.clamp(0, 30));
        Vector3::new(blocks_per_axis, blocks_per_axis, blocks_per_axis)
    }

    // -----------------------------------------------------------------
    // Pinned VoxelStreamRegionFiles properties
    // (upstream 5828cbeb: VoxelStreamRegionFiles.xml).
    // -----------------------------------------------------------------

    /// log2 of the block edge in voxels (default 4 ⇒ 16³). Blocks of another
    /// size are rejected when saved.
    #[func]
    fn get_block_size_po2(&self) -> i32 {
        self.block_size_po2_value
    }

    #[func]
    fn set_block_size_po2(&mut self, po2: i32) {
        self.block_size_po2_value = po2.clamp(0, 8);
    }

    /// log2 of the region edge in blocks (default 5, upstream 4). Blocks are
    /// looked up in the region file it selects, so changing it makes blocks
    /// saved under another value unreachable until they are converted.
    #[func]
    fn get_region_size_po2(&self) -> i32 {
        self.region_size_po2_value
    }

    #[func]
    fn set_region_size_po2(&mut self, po2: i32) {
        self.region_size_po2_value = po2.clamp(0, 8);
    }

    /// Sector size in bytes of newly created region files (default 512).
    #[func]
    fn get_sector_size(&self) -> i32 {
        self.sector_size_value
    }

    #[func]
    fn set_sector_size(&mut self, size: i32) {
        if !(1..=i32::from(u16::MAX)).contains(&size) {
            godot_error!(
                "VoxelStreamRegionFiles: {}",
                RegionFilesSettingsError::SectorSize(size)
            );
            return;
        }
        self.sector_size_value = size;
    }
}

/// SQLite stream configuration. The functional API validates the DB path.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelStreamSQLite)]
pub struct VoxelStreamSQLiteGD {
    base: Base<Resource>,
    #[export]
    #[var(hint = FILE)]
    database_path: GString,
}
#[godot_api]
impl IResource for VoxelStreamSQLiteGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            database_path: GString::new(),
        }
    }
}

#[godot_api]
impl VoxelStreamSQLiteGD {
    /// Whether the database path ends with `.db` (valid SQLite file).
    #[func]
    fn has_valid_extension(&self) -> bool {
        self.database_path.to_string().ends_with(".db")
    }
}
