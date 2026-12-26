//! What a terrain tells about the blocks its stream cannot give: each block
//! once, when the terrain gives it up, and nothing of an error that passes.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use voxel_core::engine::meshing_dependency::MeshingDependency;
use voxel_core::generators::simple::Flat;
use voxel_core::math::{Box3i, Vector3i};
use voxel_core::meshers::TransvoxelMesher;
use voxel_core::storage::VoxelData;
use voxel_core::streams::{
    LoadResult, StreamResult, VoxelLoadQuery, VoxelSaveQuery, VoxelStream, VoxelStreamError,
};
use voxel_core::terrain::clipbox_coordinator::MeshDemand;
use voxel_core::terrain::lod_clipbox::LodClipboxSettings;
use voxel_core::terrain::voxel_terrain_core::{ViewerUpdate, VoxelTerrainCore};

/// The block every load of fails.
const DAMAGED: Vector3i = Vector3i::new(1, 0, 0);
/// The block that loads at the third attempt.
const BUSY: Vector3i = Vector3i::new(0, 0, 1);
/// The block that loads without its metadata.
const TORN: Vector3i = Vector3i::new(0, 0, 0);

#[derive(Default)]
struct Failing(Mutex<HashMap<Vector3i, u32>>);

impl Failing {
    fn attempts(&self, block: Vector3i) -> u32 {
        self.0.lock().unwrap().get(&block).copied().unwrap_or(0)
    }
}

impl VoxelStream for Failing {
    fn load_voxel_block(&self, query: VoxelLoadQuery<'_>) -> StreamResult<LoadResult> {
        if query.lod_index != 0 {
            return Ok(LoadResult::NotFound);
        }
        let mut attempts = self.0.lock().unwrap();
        let attempt = attempts.entry(query.position_in_blocks).or_default();
        *attempt += 1;
        match query.position_in_blocks {
            DAMAGED => Err(VoxelStreamError::CorruptData("a damaged block".into())),
            BUSY if *attempt < 3 => Err(VoxelStreamError::Io("a busy disk".into())),
            TORN => Ok(LoadResult::FoundWithoutMetadata),
            _ => Ok(LoadResult::NotFound),
        }
    }

    fn save_voxel_block(&self, _: VoxelSaveQuery<'_>) -> StreamResult<()> {
        Ok(())
    }
}

fn data(generator: &Arc<Flat>) -> VoxelData {
    let mut data = VoxelData::new();
    data.set_bounds(Box3i::new(Vector3i::splat(-256), Vector3i::splat(512)));
    data.set_generator(Some(generator.clone()));
    data
}

fn terrains() -> [(&'static str, VoxelTerrainCore, Arc<Failing>); 2] {
    let generator = Arc::new(Flat::default());
    let meshing = || {
        MeshingDependency::new(
            Arc::new(TransvoxelMesher::new()),
            Some(generator.clone() as _),
        )
    };
    let streams = [Arc::new(Failing::default()), Arc::new(Failing::default())];
    let fixed = VoxelTerrainCore::new(data(&generator), streams[0].clone(), meshing());
    let settings = LodClipboxSettings {
        data_block_size: 16,
        mesh_block_size: 16,
        lod_count: 3,
        lod0_distance_voxels: 16,
        secondary_distance_voxels: 16,
        unload_hysteresis_blocks: 2,
    };
    let variable = VoxelTerrainCore::new_variable_lod(
        data(&generator),
        streams[1].clone(),
        meshing(),
        settings,
    )
    .unwrap();
    let [first, second] = streams;
    [("fixed", fixed, first), ("variable", variable, second)]
}

/// Every failed load told while a viewer stands at `position` for a while.
fn stand(core: &mut VoxelTerrainCore, position: Vector3i) -> Vec<(Vector3i, u8, VoxelStreamError)> {
    let viewer = ViewerUpdate {
        id: 1,
        world_position_voxels: position,
        horizontal_view_distance_voxels: 32,
        vertical_view_distance_voxels: 32,
        demand: MeshDemand {
            visuals: true,
            collisions: false,
        },
    };
    let mut told = Vec::new();
    for _ in 0..40 {
        core.try_process(std::slice::from_ref(&viewer)).unwrap();
        core.wait_for_pending_tasks();
        told.extend(
            core.take_failed_loads()
                .into_iter()
                .map(|failed| (failed.position, failed.lod_index, failed.error)),
        );
    }
    told
}

#[test]
fn a_block_that_cannot_load_is_told_once() {
    for (kind, mut core, stream) in terrains() {
        let mut told = stand(&mut core, Vector3i::splat(8));
        told.sort_by_key(|(position, ..)| (position.x, position.y, position.z));
        assert_eq!(told.len(), 2, "{kind}: {told:?}");
        assert_eq!((told[0].0, told[0].1), (TORN, 0), "{kind}");
        assert!(told[0].2.to_string().contains("metadata"), "{kind}");
        assert_eq!((told[1].0, told[1].1), (DAMAGED, 0), "{kind}");
        assert_eq!(
            told[1].2,
            VoxelStreamError::CorruptData("a damaged block".into())
        );
        // It was tried again before it was given up, and the block of the
        // busy disk came.
        assert_eq!(stream.attempts(DAMAGED), 11, "{kind}");
        assert_eq!(stream.attempts(BUSY), 3, "{kind}");
        let data = core.data();
        assert!(data.block_snapshot(BUSY, 0).is_some(), "{kind}");
        assert!(data.block_snapshot(DAMAGED, 0).is_none(), "{kind}");

        // Walking away and back asks for the block again. It is old news.
        assert_eq!(stand(&mut core, Vector3i::new(-200, 8, 8)), [], "{kind}");
        assert_eq!(stand(&mut core, Vector3i::splat(8)), [], "{kind}");
        assert!(stream.attempts(DAMAGED) > 11, "{kind}");
    }
}
