//! Sparse resident worlds. Only an explicit full-load request opts into
//! on-demand editing outside clipboxes. The ordinary constructor still pages.

use super::*;
use std::thread::JoinHandle;

/// A complete world is published at once, after validation. The owner can
/// drop this task during startup without waiting for a stream callback.
pub struct FullLoadTask {
    worker: JoinHandle<Result<VoxelTerrainCore, String>>,
}

impl VoxelTerrainCore {
    /// A generator-only resident world has no external data to wait for.
    pub fn new_empty_resident_world(
        data: VoxelData,
        meshing: Arc<MeshingDependency>,
        settings: LodClipboxSettings,
    ) -> Result<Self, String> {
        build_resident_world(data, Arc::new(MemoryStream::new()), meshing, settings)
    }
}

impl FullLoadTask {
    /// Build the data maps and their residency sidecars off the frame thread.
    pub fn start(
        data: VoxelData,
        stream: Arc<dyn VoxelStream>,
        meshing: Arc<MeshingDependency>,
        settings: LodClipboxSettings,
    ) -> Result<Self, String> {
        if !stream.supports_loading_all_blocks() {
            return Err("the selected stream cannot enumerate a complete world".into());
        }
        let worker = std::thread::Builder::new()
            .name("voxel-full-load".into())
            .spawn(move || build_resident_world(data, stream, meshing, settings))
            .map_err(|error| error.to_string())?;
        Ok(Self { worker })
    }

    pub fn is_finished(&self) -> bool {
        self.worker.is_finished()
    }

    pub fn finish(self) -> Result<VoxelTerrainCore, String> {
        self.worker
            .join()
            .map_err(|_| "full load worker failed".to_string())?
    }
}

fn build_resident_world(
    mut data: VoxelData,
    stream: Arc<dyn VoxelStream>,
    meshing: Arc<MeshingDependency>,
    settings: LodClipboxSettings,
) -> Result<VoxelTerrainCore, String> {
    settings
        .validate_for(&data)
        .map_err(|e| format!("invalid clipboxes: {e:?}"))?;
    data.try_resize_lods_preserving(usize::from(settings.lod_count))
        .map_err(|e| format!("invalid LOD maps: {e:?}"))?;
    let size = data.block_size() as i32;
    let format = data.format();
    let bounds = (0..settings.lod_count)
        .map(|lod| bounds_in_lod_blocks(data.bounds(), size, lod))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("invalid full-load bounds: {e:?}"))?;
    for block in stream.load_all_blocks().map_err(|e| e.to_string())? {
        // Instance layers are already in memory, keyed by stable library
        // IDs. The instancer resolves them as each mesh enters the scene.
        let Some(voxels) = block.voxels else {
            continue;
        };
        let Some(area) = bounds.get(usize::from(block.lod)) else {
            continue;
        };
        if !area.contains_point(block.position) {
            continue;
        }
        if voxels.size() != Vector3i::splat(size)
            || format
                .depths
                .iter()
                .enumerate()
                .any(|(i, &depth)| voxels.channel_depth(i) != depth)
        {
            return Err(format!(
                "incompatible voxel block at {:?}, LOD {}",
                block.position, block.lod
            ));
        }
        let mut stored = VoxelDataBlock::with_voxels(voxels, block.lod);
        stored.set_edited(true);
        if !data.try_set_block(block.position, stored) {
            return Err(format!(
                "duplicate voxel block at {:?}, LOD {}",
                block.position, block.lod
            ));
        }
    }
    // Never materialize the world bounds. Only an explicit edit generates
    // absent blocks and their ancestors. No ordinary paging node sets these.
    data.set_streaming_enabled(false);
    data.set_full_load_completed(true);
    let mut core = VoxelTerrainCore::new_variable_lod(data, stream, meshing, settings)
        .map_err(|e| format!("resident terrain construction failed: {e:?}"))?;
    core.resident_world = true;
    Ok(core)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::simple::Flat;
    use crate::meshers::TransvoxelMesher;
    use crate::storage::ChannelId;

    fn start(stream: Arc<MemoryStream>) -> FullLoadTask {
        let mut data = VoxelData::new();
        data.set_bounds(Box3i::new(Vector3i::splat(-512), Vector3i::splat(1024)));
        data.set_generator(Some(Arc::new(Flat::default())));
        let settings = LodClipboxSettings {
            data_block_size: 16,
            mesh_block_size: 16,
            lod_count: 3,
            lod0_distance_voxels: 16,
            secondary_distance_voxels: 16,
            unload_hysteresis_blocks: 2,
        };
        FullLoadTask::start(
            data,
            stream,
            MeshingDependency::new(Arc::new(TransvoxelMesher::new()), None),
            settings,
        )
        .unwrap()
    }

    #[test]
    fn resident_edits_survive_viewer_departure_flush_and_reload() {
        let stream = Arc::new(MemoryStream::new());
        stream.set_save_generator_output(true);
        let mut core = start(stream.clone()).finish().unwrap();
        let pos = Vector3i::new(-16, 0, 0);
        let channel = ChannelId::Type.index();
        assert!(core.try_edit_voxel(23, pos, channel).unwrap().is_some());
        core.flush_pending_saves().unwrap();
        let viewer = ViewerUpdate {
            id: 1,
            world_position_voxels: pos,
            horizontal_view_distance_voxels: 48,
            vertical_view_distance_voxels: 48,
            demand: MeshDemand {
                visuals: true,
                collisions: false,
            },
        };
        for _ in 0..10 {
            core.try_process(&[viewer]).unwrap();
            core.wait_for_pending_tasks();
        }
        assert!(!core.mesh_blocks().is_empty());
        assert_eq!(
            stream.len(),
            3,
            "paging should not persist generated neighbors"
        );
        let mut changed = core.variable_lod_settings().unwrap();
        changed.lod0_distance_voxels = 32;
        core.try_reconfigure_variable_clipboxes(changed).unwrap();
        for _ in 0..8 {
            core.try_process(&[viewer]).unwrap();
            core.wait_for_pending_tasks();
        }
        for _ in 0..4 {
            core.try_process(&[]).unwrap();
            core.wait_for_pending_tasks();
        }
        for lod in 0..3 {
            assert_eq!(core.data().resident_block_count(lod), 1);
            let block = core
                .data()
                .block_snapshot(pos >> (4 + lod as u32), lod)
                .unwrap();
            assert_eq!(block.viewers.get(), 0);
            assert!(block.is_edited());
            assert!(!block.is_modified());
        }
        assert!(core.try_edit_voxel(47, pos, channel).unwrap().is_some());
        core.shutdown_and_flush().unwrap();
        let mut reloaded = start(stream).finish().unwrap();
        let block = reloaded.data().block_snapshot(pos >> 4, 0).unwrap();
        assert_eq!(block.voxels().get_voxel(0, 0, 0, channel), 47);
        assert_eq!(reloaded.queue_modified_blocks().unwrap().total(), 0);
        reloaded.shutdown_and_flush().unwrap();
    }

    #[test]
    fn mismatched_full_load_is_rejected_without_overwriting_the_stream() {
        let stream = Arc::new(MemoryStream::new());
        stream.save_block(
            Vector3i::zero(),
            0,
            &VoxelBuffer::with_size(Vector3i::splat(8)),
        );
        assert!(start(stream.clone()).finish().is_err());
        assert_eq!(stream.len(), 1);
    }
}
