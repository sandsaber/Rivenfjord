//! Offline region conversion. Only recognized files participate in the swap.
//! Keep originals recoverable until the last replacement has landed.

use super::{
    forest_lock, map_region_error, normalize_directory, parse_region_file_name, RegionFilesStream,
    RegionForestMeta, WorldWriter, MAX_LOD, META_FILE_NAME,
};
use crate::math::Vector3i;
use crate::storage::{Allocator, MetadataValue, VoxelBuffer};
use crate::streams::{StreamResult, VoxelLoadQuery, VoxelSaveQuery, VoxelStream, VoxelStreamError};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};

pub(super) const STAGING: &str = ".voxel-conversion";

impl RegionFilesStream {
    /// Repartition one source block. Both grids have power-of-two edges,
    /// so every intersection is exactly the size of the smaller block.
    pub(super) fn resize_block(
        &self,
        position: Vector3i,
        lod: u8,
        src: &VoxelBuffer,
    ) -> StreamResult<()> {
        if !matches!(src.block_metadata(), MetadataValue::Nil) {
            return Err(VoxelStreamError::BlockFormatMismatch(
                "block-level metadata has no unique destination after resizing".into(),
            ));
        }
        let old = src.size().x;
        let new = 1i32 << self.block_size_po2;
        let span = Vector3i::splat(old.min(new));
        let axis = |v: i32| {
            i32::try_from((i64::from(v) * i64::from(old)).div_euclid(i64::from(new)))
                .map_err(|_| VoxelStreamError::InvalidBlockPosition { position })
        };
        let first = Vector3i::new(axis(position.x)?, axis(position.y)?, axis(position.z)?);
        let offset = |v: i32| v.rem_euclid((new / old).max(1)) * old;
        let dst_min = Vector3i::new(offset(position.x), offset(position.y), offset(position.z));
        let count = (old / new).max(1);
        for z in 0..count {
            for x in 0..count {
                for y in 0..count {
                    let part = Vector3i::new(x, y, z);
                    let dst_pos = first + part;
                    let src_min = part * new;
                    let mut dst = VoxelBuffer::new(Allocator::Default);
                    dst.copy_format(src);
                    dst.create(Vector3i::splat(new));
                    if new > old {
                        self.load_voxel_block(VoxelLoadQuery::new(&mut dst, dst_pos, lod))?;
                    }
                    for channel in 0..super::MAX_CHANNELS {
                        dst.copy_channel_from_area(src, src_min, src_min + span, dst_min, channel);
                    }
                    dst.copy_voxel_metadata_from(src, src_min, dst_min);
                    dst.compress_uniform_channels();
                    self.save_voxel_block(VoxelSaveQuery::new(&dst, dst_pos, lod))?;
                }
            }
        }
        Ok(())
    }

    /// Rebuild the world in a private subdirectory on the same filesystem.
    /// All streams over the source must be closed before changing its layout,
    /// in this process and in any other: a process that has the world for
    /// writing is refused, as a save into it would be.
    ///
    /// A region file that takes a block from a file of version 4 is of
    /// version 4, sums and all: a conversion never takes the sums off a
    /// world. With `block_checksums` on, every region file of the world is of
    /// version 4 after it.
    pub fn convert_in_place(
        directory: &Path,
        region_size: i32,
        sector_size: u32,
        block_size_po2: u8,
        block_checksums: bool,
    ) -> StreamResult<u32> {
        let root = normalize_directory(directory.to_owned());
        let lock = forest_lock(root.clone());
        let _guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if Arc::strong_count(&lock) != 1 {
            return Err(VoxelStreamError::Io(
                "close streams using this directory before conversion".into(),
            ));
        }
        if !(1..=8).contains(&block_size_po2)
            || !(1..=128).contains(&region_size)
            || !(region_size as u32).is_power_of_two()
            || sector_size == 0
        {
            return Err(VoxelStreamError::BlockFormatMismatch(
                "invalid conversion settings".into(),
            ));
        }
        let nested = root.join("regions");
        if nested.is_symlink() {
            return Err(VoxelStreamError::Io(
                "cannot convert a linked regions directory".into(),
            ));
        }
        let nested_lock = forest_lock(nested.clone());
        let _nested_guard = nested_lock.lock().unwrap_or_else(PoisonError::into_inner);
        if Arc::strong_count(&nested_lock) != 1 || nested.join(META_FILE_NAME).exists() {
            return Err(VoxelStreamError::Io(
                "regions/ is in use as a separate world".into(),
            ));
        }
        // A writer may finish after the conversion starts. Take the lock
        // before reading its committed meta or enumerating its regions.
        let regions = super::regions_directory(&root);
        let _writer =
            WorldWriter::acquire(&regions).map_err(|error| map_region_error(error, &root))?;
        let source = RegionForestMeta::load(&root)
            .map_err(|e| VoxelStreamError::CorruptData(e.to_string()))?;
        let mut layout = RegionForestMeta::from_settings(block_size_po2, region_size, sector_size);
        if let Some(meta) = source {
            layout.channel_depths = meta.channel_depths;
        }
        layout
            .to_region_format()
            .validate_result()
            .map_err(|e| VoxelStreamError::BlockFormatMismatch(e.to_string()))?;
        let mut original = world_files(&root)?;
        let use_nested = regions == nested;
        if nested.is_dir() {
            let nested_files = world_files(&nested)?;
            if !nested_files.is_empty()
                && (!use_nested
                    || original
                        .iter()
                        .any(|file| file != Path::new(META_FILE_NAME)))
            {
                return Err(VoxelStreamError::Io(
                    "mixed nested and direct region layouts".into(),
                ));
            }
            original.extend(
                nested_files
                    .into_iter()
                    .map(|file| PathBuf::from("regions").join(file)),
            );
        }
        if original.is_empty() {
            return Err(VoxelStreamError::Io("no world files to convert".into()));
        }
        let staging = root.join(STAGING);
        // Never reuse or remove a pre-existing directory, including a backup
        // left by an interrupted conversion.
        fs::create_dir(&staging).map_err(|e| io_error(&staging, e))?;
        let new = staging.join("new");
        let old = staging.join("original");
        let mut moves = Vec::new();
        let result = (|| {
            if use_nested {
                fs::create_dir_all(new.join("regions/lod0")).map_err(|e| io_error(&new, e))?;
            }
            // The locks taken above cover this copy.
            let count = Self::copy_directory(
                root.clone(),
                new.clone(),
                region_size,
                sector_size,
                block_size_po2,
                block_checksums,
            )?;
            let mut replacements = world_files(&new)?;
            if use_nested {
                replacements.extend(
                    world_files(&new.join("regions"))?
                        .into_iter()
                        .map(|file| PathBuf::from("regions").join(file)),
                );
            }
            move_files(&root, &old, original, &mut moves)?;
            move_files(&new, &root, replacements, &mut moves)?;
            Ok(count)
        })();
        if let Err(error) = &result {
            for (from, to) in moves.into_iter().rev() {
                if let Err(rollback) = fs::rename(&to, &from) {
                    return Err(VoxelStreamError::Io(format!(
                        "{error}. Rollback failed for {}: {rollback}. Recover originals from {}",
                        from.display(),
                        old.display()
                    )));
                }
            }
        }
        // This directory was created exclusively above. On rollback failure
        // it must remain intact for manual recovery.
        fs::remove_dir_all(&staging).map_err(|e| io_error(&staging, e))?;
        result
    }
}

fn io_error(path: &Path, error: io::Error) -> VoxelStreamError {
    VoxelStreamError::Io(format!("{}: {error}", path.display()))
}

fn world_files(root: &Path) -> StreamResult<Vec<PathBuf>> {
    let mut files = Vec::new();
    for dir in std::iter::once(PathBuf::new())
        .chain((0..=MAX_LOD).map(|lod| PathBuf::from(format!("lod{lod}"))))
    {
        let path = root.join(&dir);
        if path.is_symlink() {
            return Err(VoxelStreamError::Io(format!(
                "cannot convert a linked directory: {}",
                path.display()
            )));
        }
        let entries = match fs::read_dir(&path) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(io_error(&path, e)),
        };
        for entry in entries {
            let entry = entry.map_err(|e| io_error(&path, e))?;
            let name = entry.file_name();
            if (dir.as_os_str().is_empty() && name == META_FILE_NAME)
                || name.to_str().and_then(parse_region_file_name).is_some()
            {
                if !entry
                    .file_type()
                    .map_err(|e| io_error(&entry.path(), e))?
                    .is_file()
                {
                    return Err(VoxelStreamError::Io(format!(
                        "expected regular file: {}",
                        entry.path().display()
                    )));
                }
                files.push(dir.join(name));
            }
        }
    }
    Ok(files)
}

fn move_files(
    source: &Path,
    target: &Path,
    files: Vec<PathBuf>,
    moves: &mut Vec<(PathBuf, PathBuf)>,
) -> StreamResult<()> {
    for file in files {
        let from = source.join(&file);
        let to = target.join(file);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(|e| io_error(parent, e))?;
        }
        fs::rename(&from, &to).map_err(|e| io_error(&from, e))?;
        moves.push((from, to));
    }
    Ok(())
}
