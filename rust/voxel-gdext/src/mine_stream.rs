//! Synchronous resident-set requests. Only owned bytes cross the host boundary.
use godot::prelude::*;
use voxel_core::destruction::mine::{Mine, MineUpdate};

#[derive(GodotClass)]
#[class(base=RefCounted,init,rename=RivenMineStream)]
pub struct RivenMineStreamGD {
    mine: Mine,
}

#[godot_api]
impl RivenMineStreamGD {
    #[func]
    fn focus(&mut self, z: i32, all: bool) -> PackedInt32Array {
        self.mine
            .focus(z as usize, all)
            .map(|r| PackedInt32Array::from(&r[..]))
            .unwrap_or_default()
    }

    #[func]
    fn dirty_pages(&self) -> i32 {
        i32::from(self.mine.dirty())
    }

    #[func]
    fn page(&mut self, id: i32) -> PackedByteArray {
        self.mine
            .page(id as usize)
            .map(|v| PackedByteArray::from(v.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn prefetch(&mut self, id: i32, mesher: Gd<crate::meshers::VoxelMesherCubesGD>) -> bool {
        let config = mesher.bind();
        !config.palette_is_missing() && self.mine.prefetch(id as usize, config.core_mesher())
    }

    #[func]
    fn poll_page(&mut self) -> VarDictionary {
        use crate::terrain::{array_mesh_from_surfaces, PendingRenderSurface};
        let mut result = VarDictionary::new();
        let Some(page) = self.mine.poll() else {
            return result;
        };
        let surfaces: Vec<_> = page
            .mesh
            .surfaces
            .iter()
            .map(PendingRenderSurface::from_surface)
            .collect();
        let Some(faces) = PendingRenderSurface::cube_faces(&surfaces, 1.) else {
            return result;
        };
        if faces.is_empty() {
            return result;
        }
        let mesh = array_mesh_from_surfaces(&surfaces);
        let mut shape = godot::classes::ConcavePolygonShape3D::new_gd();
        shape.set_faces(&faces);
        let cells = Gd::from_init_fn(|base| {
            crate::voxel_buffer::VoxelBufferGD::from_core(base, page.cells)
        });
        result.set("id", page.id as i32);
        result.set("ticket", page.ticket);
        result.set("cells", &cells);
        result.set("mesh", &mesh);
        result.set("shape", &shape);
        result
    }

    #[func]
    fn claim_page(&mut self, id: i32, ticket: i64) -> bool {
        self.mine.claim(id as usize, ticket)
    }

    #[func]
    fn dig(&mut self, lo: Vector3i, hi: Vector3i) -> i32 {
        let point = |v: Vector3i| [v.x as usize, v.y as usize, v.z as usize];
        self.mine.dig(point(lo), point(hi)).map_or(-1, |v| v as i32)
    }

    /// 0 rebuilds all resident pages, 1 runs separate readers, 2 fuses them.
    #[func]
    fn dig_tracked(&mut self, lo: Vector3i, hi: Vector3i, policy: i32) -> i32 {
        let policy = match policy {
            0 => MineUpdate::Full,
            1 => MineUpdate::Independent,
            2 => MineUpdate::Shared,
            _ => return -1,
        };
        let point = |v: Vector3i| [v.x as usize, v.y as usize, v.z as usize];
        self.mine
            .dig_tracked(point(lo), point(hi), policy)
            .map_or(-1, |v| v as i32)
    }

    #[func]
    fn advance(&mut self, expected: i64) -> PackedInt64Array {
        u32::try_from(expected)
            .ok()
            .and_then(|v| self.mine.advance(v))
            .map(|r| PackedInt64Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn advance_play(&mut self, expected: i64) -> PackedInt64Array {
        u32::try_from(expected)
            .ok()
            .and_then(|v| self.mine.advance_play(v))
            .map(|r| PackedInt64Array::from(r.as_slice()))
            .unwrap_or_default()
    }

    #[func]
    fn water_surface(&self) -> PackedFloat32Array {
        PackedFloat32Array::from(self.mine.surface())
    }

    #[func]
    fn snapshot(&self) -> Array<PackedByteArray> {
        let mut out = Array::new();
        if let Some(parts) = self.mine.snapshot() {
            for p in parts {
                out.push(&PackedByteArray::from(p.as_slice()));
            }
        }
        out
    }

    #[func]
    fn restore(&mut self, parts: Array<PackedByteArray>) -> i64 {
        if parts.len() != 17 {
            return -1;
        }
        let mut bytes = Vec::new();
        for p in parts.iter_shared() {
            if p.len() > 600_000 {
                return -1;
            }
            bytes.push(p.as_slice().to_vec());
        }
        let Some(mine) = Mine::restore(&bytes) else {
            return -1;
        };
        self.mine = mine;
        i64::from(self.mine.tick())
    }
}
