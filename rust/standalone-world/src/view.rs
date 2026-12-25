//! A host can retain render uploads and forward the matching triangle soup
//! to physics. This example keeps the faces in memory to compare them.
use super::Result;
use std::collections::HashMap;
use voxel_core::{
    math::Vector3i,
    meshers::SurfaceArrays,
    storage::ChannelId,
    terrain::{
        collision_sync::{TerrainCollisionSink, TerrainSync},
        VoxelTerrainCore,
    },
};

type Point = [f32; 3];

struct Collider {
    revision: u64,
    origin: Point,
    faces: Vec<Point>,
}

#[derive(Default)]
pub struct Colliders(HashMap<u64, Collider>);

impl Colliders {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl TerrainCollisionSink for Colliders {
    fn replace_terrain(
        &mut self,
        id: u64,
        revision: u64,
        origin: Point,
        faces: Vec<Point>,
    ) -> std::result::Result<(), String> {
        if self.terrain_revision(id).is_some_and(|old| revision <= old) {
            return Err("stale collider".into());
        }
        self.0.insert(
            id,
            Collider {
                revision,
                origin,
                faces,
            },
        );
        Ok(())
    }

    fn remove_terrain(&mut self, id: u64) -> bool {
        self.0.remove(&id).is_some()
    }

    fn terrain_record_count(&self) -> usize {
        self.0.len()
    }

    fn terrain_revision(&self, id: u64) -> Option<u64> {
        self.0.get(&id).map(|c| c.revision)
    }
}

#[derive(PartialEq)]
struct Block {
    sdf: Vec<u64>,
    triangles: Vec<Point>,
}

#[derive(PartialEq)]
pub struct Surface(HashMap<Vector3i, Block>);

pub fn read(core: &VoxelTerrainCore, sync: &TerrainSync, sink: &Colliders) -> Result<Surface> {
    let mut blocks = HashMap::new();
    for chunk in sync.snapshot().chunks {
        let [x, y, z] = chunk.position;
        let pos = Vector3i::new(x, y, z);
        let mesh = core.mesh_blocks().get(&pos).ok_or("mesh absent")?;
        let upload = mesh.accepted_upload().ok_or("no accepted mesh")?;
        let collider = sink.0.get(&chunk.id).ok_or("collider absent")?;
        let origin = chunk.position.map(|v| (v * core.mesh_block_size()) as f32);
        if !mesh.visual_active
            || mesh.requested_revision != Some(upload.key().revision)
            || collider.revision != upload.key().revision
            || collider.origin != origin
        {
            return Err("visual and collision publications disagree".into());
        }
        let mut triangles = Vec::new();
        for surface in &upload.geometry().ok_or("geometry discarded")?.surfaces {
            let SurfaceArrays::Transvoxel(arrays) = &surface.arrays else {
                return Err("expected a Transvoxel surface".into());
            };
            for &i in &arrays.indices {
                let v = arrays
                    .vertices
                    .get(i as usize)
                    .ok_or("invalid mesh index")?;
                triangles.push([v.x, v.y, v.z]);
            }
        }
        // This fixed LOD0 mesh has no transition triangles.
        if triangles.is_empty() || triangles != collider.faces {
            return Err("triangle mismatch".into());
        }
        let sdf = core
            .data()
            .with_resident_voxels(pos, 0, |buffer| {
                let area = voxel_core::math::Box3i::new(Vector3i::zero(), buffer.size());
                area.iter_cells_zxy()
                    .map(|p| buffer.get_voxel(p.x, p.y, p.z, ChannelId::Sdf.index()))
                    .collect()
            })
            .ok_or("missing voxels")?;
        blocks.insert(pos, Block { sdf, triangles });
    }
    if blocks.len()
        != core
            .mesh_blocks()
            .values()
            .filter(|m| m.visual_active && m.has_geometry)
            .count()
    {
        return Err("missing collision block".into());
    }
    Ok(Surface(blocks))
}

impl Surface {
    pub fn check_edit(&self, next: &Self) -> Result<()> {
        // The two surface blocks behind the brush are the unchanged control.
        for x in [-1, 0] {
            let at = Vector3i::new(x, 0, -1);
            if self
                .0
                .get(&at)
                .is_none_or(|block| next.0.get(&at) != Some(block))
            {
                return Err("unrelated surface changed or disappeared".into());
            }
        }
        for x in [-1, 0] {
            let at = Vector3i::new(x, 0, 0);
            let before = self.0.get(&at).ok_or("missing initial ground")?;
            let after = next.0.get(&at).ok_or("missing edited ground")?;
            if before.sdf == after.sdf || before.triangles == after.triangles {
                return Err("cut did not reach both blocks".into());
            }
            println!(
                "Block {x} triangles {} -> {}",
                before.triangles.len() / 3,
                after.triangles.len() / 3
            );
        }
        Ok(())
    }

    pub fn check_pit(&self) -> Result<()> {
        for x in [-1, 0] {
            let ground = self
                .0
                .get(&Vector3i::new(x, 0, 0))
                .ok_or("missing ground")?;
            let seam = if x < 0 { 16. } else { 0. };
            if !ground
                .triangles
                .iter()
                .any(|&[px, y, z]| px == seam && y < 6. && z == 8.)
            {
                return Err("pit missing at the block boundary".into());
            }
        }
        Ok(())
    }
}
