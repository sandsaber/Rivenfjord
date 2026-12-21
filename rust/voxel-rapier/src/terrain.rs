//! Standalone fixed-LOD collision bridge for a retained core mesh grid.

use crate::Server;
use voxel_core::terrain::collision_sync::TerrainCollisionSink;
pub use voxel_core::terrain::collision_sync::{TerrainSync, TerrainSyncChunk, TerrainSyncState};

impl TerrainCollisionSink for Server {
    fn replace_terrain(
        &mut self,
        id: u64,
        revision: u64,
        origin: [f32; 3],
        faces: Vec<[f32; 3]>,
    ) -> Result<(), String> {
        Server::replace_terrain(self, id, revision, origin, faces)
    }

    fn remove_terrain(&mut self, id: u64) -> bool {
        Server::remove_terrain(self, id)
    }

    fn terrain_record_count(&self) -> usize {
        self.terrain.len()
    }

    fn terrain_revision(&self, id: u64) -> Option<u64> {
        let (revision, handle) = self.terrain.get(&id)?;
        handle.map(|_| *revision)
    }
}
