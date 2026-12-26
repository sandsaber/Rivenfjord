//! Fixed-LOD collision synchronization for retained mesh grids.

use super::{MeshBlockEntry, VoxelTerrainCore};
use crate::math::Vector3i;
use crate::meshers::{MeshUploadSnapshot, MesherOutput, PayloadState, SurfaceArrays};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Consumer of accepted collision meshes. Faces retain the voxel mesh's
/// clockwise front faces; consumers adapt the winding if their engine needs it.
pub trait TerrainCollisionSink {
    fn replace_terrain(
        &mut self,
        id: u64,
        revision: u64,
        origin: [f32; 3],
        faces: Vec<[f32; 3]>,
    ) -> Result<(), String>;

    fn remove_terrain(&mut self, id: u64) -> bool;

    /// Number of reserved terrain IDs, including empty revisions.
    fn terrain_record_count(&self) -> usize;

    /// Accepted revision of a nonempty collider currently in this namespace.
    fn terrain_revision(&self, id: u64) -> Option<u64>;

    /// Accepted revision of a reserved ID, even if the solver cooked it to
    /// an empty mesh. Sinks that can cook an upload to empty override this.
    fn terrain_record_revision(&self, id: u64) -> Option<u64> {
        self.terrain_revision(id)
    }
}

/// Portable bookkeeping for reattaching a bridge to matching saved colliders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainSyncState {
    pub last_id: u64,
    pub chunks: Vec<TerrainSyncChunk>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainSyncChunk {
    pub position: [i32; 3],
    pub id: u64,
    pub revision: u64,
}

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
    /// Save this alongside the server's collider snapshot. Chunk order is
    /// deterministic regardless of the terrain grid's iteration order.
    pub fn snapshot(&self) -> TerrainSyncState {
        let mut chunks: Vec<_> = self
            .colliders
            .iter()
            .map(|(position, collider)| TerrainSyncChunk {
                position: [position.x, position.y, position.z],
                id: collider.id,
                revision: collider.revision,
            })
            .collect();
        chunks.sort_unstable_by_key(|chunk| chunk.position);
        TerrainSyncState {
            last_id: self.last_id,
            chunks,
        }
    }

    /// Reattach only to the same collider namespace. The original terrain
    /// owner's accepted mesh revisions are required to resume synchronization.
    /// Call `reset` before continuing with a recreated terrain owner.
    pub fn from_state(
        server: &impl TerrainCollisionSink,
        state: TerrainSyncState,
    ) -> Result<Self, String> {
        if state.chunks.len() != server.terrain_record_count() {
            return Err("terrain sync state does not match server collider count".into());
        }
        let mut colliders = HashMap::with_capacity(state.chunks.len());
        let mut ids = HashSet::with_capacity(state.chunks.len());
        for chunk in state.chunks {
            let [x, y, z] = chunk.position;
            if chunk.id == 0
                || chunk.id > state.last_id
                || chunk.revision == 0
                || !ids.insert(chunk.id)
                || colliders
                    .insert(
                        Vector3i::new(x, y, z),
                        ColliderRevision {
                            id: chunk.id,
                            revision: chunk.revision,
                        },
                    )
                    .is_some()
            {
                return Err("invalid terrain sync chunk mapping".into());
            }
            if server.terrain_record_revision(chunk.id) != Some(chunk.revision) {
                return Err("terrain sync revision does not match server collider".into());
            }
        }
        Ok(Self {
            colliders,
            last_id: state.last_id,
        })
    }

    /// Remove managed colliders before switching to a new terrain owner,
    /// whose mesh revisions form a new namespace. Keep ID allocation monotonic.
    pub fn reset(&mut self, server: &mut impl TerrainCollisionSink) {
        for (_, collider) in self.colliders.drain() {
            server.remove_terrain(collider.id);
        }
    }

    /// Synchronize accepted collision revisions with the physics server.
    ///
    /// Pending edits retain the last accepted collider until their new mesh is
    /// accepted. Unloaded blocks, disabled collision demand, and accepted empty
    /// or unbuilt payloads remove their collider. Invalid or discarded new
    /// geometry is reported and its old collider removed so stale collision
    /// cannot survive a failed publication. Other blocks are still reconciled.
    pub fn sync(
        &mut self,
        server: &mut impl TerrainCollisionSink,
        terrain: &VoxelTerrainCore,
    ) -> Result<(), String> {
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

        // Hash map iteration order changes across process restarts. Publish
        // changed meshes in grid order so fresh collider IDs stay reproducible.
        let mut changed = Vec::new();
        for (&position, block) in blocks {
            let Some(upload) = active_upload(block) else {
                continue;
            };
            let revision = upload.key().revision;
            let previous = self.colliders.get(&position).copied();
            if previous.is_some_and(|collider| collider.revision == revision) {
                continue;
            }

            changed.push((position, upload, previous));
        }
        changed.sort_unstable_by_key(|(p, _, _)| (p.x, p.y, p.z));
        let mut first_error = None;
        for (position, upload, previous) in changed {
            let revision = upload.key().revision;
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
        server: &mut impl TerrainCollisionSink,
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
    use crate::math::Vector3f;
    use crate::meshers::transvoxel::structures::MeshArrays;
    use crate::meshers::Surface;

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
