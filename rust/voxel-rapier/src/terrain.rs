//! Standalone fixed-LOD collision bridge for a retained core mesh grid.

use crate::Server;
use std::collections::HashMap;
use voxel_core::math::Vector3i;
use voxel_core::meshers::{MeshUploadSnapshot, MesherOutput, PayloadState, SurfaceArrays};
use voxel_core::terrain::{MeshBlockEntry, VoxelTerrainCore};

#[derive(Clone, Copy)]
struct ColliderRevision {
    id: u64,
    revision: u64,
}

/// Reconciles one terrain with the server's terrain collider namespace.
///
/// Use one bridge per server, for the lifetime of the fixed-LOD terrain.
/// The server and terrain share the same voxel-space origin and scale.
/// Call after pumping the terrain owner, with mesh geometry retention enabled
/// (the core default). Unchanged accepted uploads require no geometry copy.
#[derive(Default)]
pub struct TerrainSync {
    colliders: HashMap<Vector3i, ColliderRevision>,
    last_id: u64,
}

impl TerrainSync {
    /// Synchronize accepted collision revisions with the physics server.
    ///
    /// Pending edits retain the last accepted collider until their new mesh is
    /// accepted. Unloaded blocks, disabled collision demand, and accepted empty
    /// or unbuilt payloads remove their collider. Invalid or discarded new
    /// geometry is reported and its old collider removed so stale collision
    /// cannot survive a failed publication. Other blocks are still reconciled.
    pub fn sync(&mut self, server: &mut Server, terrain: &VoxelTerrainCore) -> Result<(), String> {
        if terrain.lod_count() != 1 || terrain.variable_lod_settings().is_some() {
            return Err("terrain collision bridge requires fixed LOD0".into());
        }

        let blocks = terrain.mesh_blocks();
        self.colliders.retain(|position, collider| {
            let active = blocks.get(position).and_then(active_upload).is_some();
            if !active {
                server.remove_terrain(collider.id);
            }
            active
        });

        let mut first_error = None;
        for (&position, block) in blocks {
            let Some(upload) = active_upload(block) else {
                continue;
            };
            let revision = upload.key().revision;
            let previous = self.colliders.get(&position).copied();
            if previous.is_some_and(|collider| collider.revision == revision) {
                continue;
            }

            if let Err(error) = self.publish(
                server,
                position,
                terrain.mesh_block_size(),
                upload,
                previous,
            ) {
                if let Some(collider) = self.colliders.remove(&position) {
                    server.remove_terrain(collider.id);
                }
                first_error.get_or_insert_with(|| {
                    format!("terrain block {position:?}, revision {revision}: {error}")
                });
            }
        }
        first_error.map_or(Ok(()), Err)
    }

    fn publish(
        &mut self,
        server: &mut Server,
        position: Vector3i,
        block_size: i32,
        upload: &MeshUploadSnapshot,
        previous: Option<ColliderRevision>,
    ) -> Result<(), String> {
        let geometry = upload
            .geometry()
            .ok_or("accepted collision geometry was discarded")?;
        let faces = collision_faces(geometry)?;
        let id = match previous {
            Some(collider) => collider.id,
            None => self
                .last_id
                .checked_add(1)
                .ok_or("terrain collider ID exhausted")?,
        };
        let revision = upload.key().revision;
        let origin = [position.x, position.y, position.z]
            .map(|coord| (i64::from(coord) * i64::from(block_size)) as f32);

        server.replace_terrain(id, revision, origin, faces)?;
        self.last_id = self.last_id.max(id);
        self.colliders
            .insert(position, ColliderRevision { id, revision });
        Ok(())
    }
}

fn active_upload(block: &MeshBlockEntry) -> Option<&MeshUploadSnapshot> {
    block
        .accepted_upload()
        .map(|upload| upload.as_ref())
        .filter(|upload| {
            block.collision_active && upload.collision_state() == PayloadState::NonEmpty
        })
}

fn collision_faces(output: &MesherOutput) -> Result<Vec<[f32; 3]>, String> {
    let collision = &output.collision_surface;
    let (vertices, indices) = if !collision.positions.is_empty() {
        (collision.positions.as_slice(), collision.indices.as_slice())
    } else {
        if !collision.indices.is_empty() {
            return Err("collision indices have no vertices".into());
        }
        let vertex_end =
            usize::try_from(collision.submesh_vertex_end).map_err(|_| "invalid vertex prefix")?;
        let index_end =
            usize::try_from(collision.submesh_index_end).map_err(|_| "invalid index prefix")?;
        let first = output.surfaces.first().ok_or("missing collision prefix")?;
        let (vertices, indices) = match &first.arrays {
            SurfaceArrays::Transvoxel(a) => (a.vertices.as_slice(), a.indices.as_slice()),
            SurfaceArrays::Cubes(a) => (a.positions.as_slice(), a.indices.as_slice()),
            SurfaceArrays::Blocky(a) => (a.positions.as_slice(), a.indices.as_slice()),
            SurfaceArrays::Empty => return Err("empty collision prefix surface".into()),
        };
        (
            vertices.get(..vertex_end).ok_or("invalid vertex prefix")?,
            indices.get(..index_end).ok_or("invalid index prefix")?,
        )
    };

    if indices.is_empty() || !indices.len().is_multiple_of(3) {
        return Err("collision indices must contain complete triangles".into());
    }
    let mut faces = Vec::with_capacity(indices.len());
    for &index in indices {
        let index = usize::try_from(index).map_err(|_| "negative collision index")?;
        let vertex = vertices.get(index).ok_or("invalid collision index")?;
        faces.push([vertex.x, vertex.y, vertex.z]);
    }
    Ok(faces)
}

#[cfg(test)]
mod tests {
    use super::*;
    use voxel_core::math::Vector3f;
    use voxel_core::meshers::transvoxel::structures::MeshArrays;
    use voxel_core::meshers::Surface;

    #[test]
    fn collision_prefix_excludes_later_visual_triangles_and_rejects_bad_indices() {
        let vertices = vec![
            Vector3f::new(1.0, 0.0, 0.0),
            Vector3f::new(0.0, 1.0, 0.0),
            Vector3f::new(0.0, 0.0, 1.0),
            Vector3f::new(1.0, 1.0, 1.0),
        ];
        let mut output = MesherOutput::default();
        let arrays = MeshArrays {
            vertices: vertices.clone(),
            indices: vec![0, 1, 2, 1, 2, 3],
            ..MeshArrays::default()
        };
        output
            .surfaces
            .push(Surface::new(SurfaceArrays::Transvoxel(arrays), 0));
        output.collision_surface.submesh_vertex_end = 3;
        output.collision_surface.submesh_index_end = 3;
        assert_eq!(
            collision_faces(&output).unwrap(),
            vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]
        );
        output.collision_surface.submesh_index_end = 6;
        assert!(collision_faces(&output).is_err());
        output.collision_surface.submesh_vertex_end = 5;
        assert!(collision_faces(&output).is_err());

        output.collision_surface.positions = vertices;
        output.collision_surface.indices = vec![1, 2, 3];
        assert_eq!(
            collision_faces(&output).unwrap(),
            vec![[0., 1., 0.], [0., 0., 1.], [1., 1., 1.]]
        );
        output.collision_surface.indices[1] = -1;
        assert!(collision_faces(&output).is_err());
        output.collision_surface.indices.pop();
        assert!(collision_faces(&output).is_err());
    }
}
