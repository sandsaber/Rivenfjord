//! Standalone fixed-LOD collision bridge for a retained core mesh grid.

use crate::Server;
use oxijolt::error::{MeshError, ShapeError};
use voxel_core::terrain::collision_sync::TerrainCollisionSink;
pub use voxel_core::terrain::collision_sync::{TerrainSync, TerrainSyncChunk, TerrainSyncState};

impl TerrainCollisionSink for Server {
    fn replace_terrain(
        &mut self,
        id: u64,
        revision: u64,
        origin: [f32; 3],
        mut faces: Vec<[f32; 3]>,
    ) -> Result<(), String> {
        // Voxel meshers use Godot's clockwise front faces. Jolt's triangle
        // meshes collide with their counter-clockwise front faces.
        for triangle in faces.chunks_exact_mut(3) {
            triangle.swap(1, 2);
        }
        let triangles = faces.len() / 3;
        match Server::replace_terrain(self, id, revision, origin, faces) {
            // A grazing cut can leave nothing above the mesh cooker's
            // minimum area. Publish an empty revision and retire the old shape.
            Err(e)
                if matches!(
                    e.downcast_ref::<ShapeError>(),
                    Some(ShapeError::Mesh(MeshError::NoTriangles))
                ) =>
            {
                Server::replace_terrain(self, id, revision, origin, vec![])
                    .map_err(|e| e.to_string())?;
                self.dropped_triangles += triangles;
                Ok(())
            }
            result => result.map_err(|e| e.to_string()),
        }
    }

    fn remove_terrain(&mut self, id: u64) -> bool {
        Server::remove_terrain(self, id)
    }

    fn terrain_record_count(&self) -> usize {
        self.ground.len()
    }

    fn terrain_revision(&self, id: u64) -> Option<u64> {
        Server::terrain_revision(self, id)
    }

    fn terrain_record_revision(&self, id: u64) -> Option<u64> {
        self.ground.get(&id).map(|g| g.revision)
    }
}
