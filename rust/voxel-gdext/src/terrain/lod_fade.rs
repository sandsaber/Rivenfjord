//! Transient visuals only. The coverage frontier, block lifetimes and physics
//! always switch immediately, even when the previous image is still fading.
use super::{
    MeshBlockRenderId as Id, NodeLook, PendingRenderOp, RenderedMeshBlock,
    TRANSITION_MASK_SHADER_PARAM,
};
use crate::instancer_body::LOD_FADE_PARAMETER;
use godot::classes::MeshInstance3D;
use godot::prelude::*;
use std::collections::HashMap;

type Blocks = HashMap<Id, RenderedMeshBlock>;

/// Compute the camera plane in terrain coordinates once per render batch.
pub(crate) struct FadeCamera {
    mesh_block_size: i32,
    to_world: Transform3D,
    eye: Vector3,
    forward: Vector3,
}

impl FadeCamera {
    pub(crate) fn current(base: &Gd<Node3D>, mesh_block_size: i32) -> Option<Self> {
        let camera = base.get_viewport()?.get_camera_3d()?.get_global_transform();
        Some(Self {
            mesh_block_size,
            to_world: base.get_global_transform(),
            eye: camera.origin,
            forward: -camera.basis.col_c(),
        })
    }

    fn in_front(&self, id: Id) -> bool {
        let p = id.position_in_blocks;
        let center = (Vector3::new(p.x as f32, p.y as f32, p.z as f32) + Vector3::splat(0.5))
            * (self.mesh_block_size << id.lod_index) as f32;
        self.forward.dot(self.to_world * center - self.eye) > 0.0
    }
}

#[derive(Default)]
pub(crate) struct LodFades {
    incoming: HashMap<Id, f32>,
    // At most one old visual per address, even on repeated mask changes.
    outgoing: HashMap<Id, (Gd<MeshInstance3D>, f32)>,
}

impl LodFades {
    /// Capture the previous mesh before removal or a mask change. Return the
    /// address to fade in *after* the renderer has installed the new state.
    pub(crate) fn prepare(
        &mut self,
        op: &PendingRenderOp,
        blocks: &mut Blocks,
        base: &mut Gd<Node3D>,
        look: NodeLook,
        camera: Option<&FadeCamera>,
    ) -> Option<Id> {
        let (id, show, mask_change) = match *op {
            PendingRenderOp::SetActivity { id, activity } => (id, activity.visuals, false),
            PendingRenderOp::Upload { id, activity, .. } => (id, activity.visuals, false),
            PendingRenderOp::Remove { id, unload } => {
                self.incoming.remove(&id);
                if !unload {
                    // An edit emptied the block. Do not retain obsolete geometry.
                    self.drop_previous(id);
                    return None;
                }
                (id, false, false)
            }
            PendingRenderOp::UpdateTransitionMask { id, mask } => {
                let block = blocks.get(&id)?;
                // Newly activated blocks receive their first mask in the same batch.
                if !block.activity.visuals
                    || self.incoming.get(&id) == Some(&0.0)
                    || block
                        .instance
                        .get_instance_shader_parameter(TRANSITION_MASK_SHADER_PARAM)
                        .try_to::<i64>()
                        .ok()
                        == Some(i64::from(mask.bits()))
                {
                    return None;
                }
                (id, true, true)
            }
        };
        let was_visible = blocks.get(&id).is_some_and(|block| block.activity.visuals);
        if !mask_change && was_visible == show {
            return None;
        }
        let fade = camera.is_some_and(|camera| camera.in_front(id));
        self.drop_previous(id);
        if let Some(block) = blocks.get_mut(&id) {
            if was_visible && fade {
                // A reversal starts from solid so the incoming LOD always has
                // a complementary outgoing mesh, even during rapid movement.
                if let Some(old) = previous_visual(&block.instance, look) {
                    base.add_child(&old);
                    self.outgoing.insert(id, (old, 0.0));
                }
            }
            if self.incoming.remove(&id).is_some() {
                set_fade(&mut block.instance, 0.0, false);
            }
        }
        (show && fade).then_some(id)
    }

    pub(crate) fn start(&mut self, id: Id, blocks: &mut Blocks) {
        if let Some(block) = blocks.get_mut(&id) {
            if block.instance.get_mesh().is_some() {
                set_fade(&mut block.instance, 0.0, true);
                self.incoming.insert(id, 0.0);
            }
        }
    }

    fn drop_previous(&mut self, id: Id) {
        if let Some((mut old, _)) = self.outgoing.remove(&id) {
            old.hide();
            old.queue_free();
        }
    }

    pub(crate) fn apply_look(&mut self, look: NodeLook) {
        for (old, _) in self.outgoing.values_mut() {
            look.apply(old);
        }
    }

    pub(crate) fn advance(&mut self, delta: f32, duration: f32, blocks: &mut Blocks) {
        let step = if duration < 0.001 {
            1.0
        } else {
            delta / duration
        };
        self.incoming.retain(|id, progress| {
            let Some(block) = blocks.get_mut(id) else {
                return false;
            };
            *progress = (*progress + step).min(1.0);
            set_fade(&mut block.instance, *progress, true);
            *progress < 1.0
        });
        self.outgoing.retain(|_, (old, progress)| {
            *progress += step;
            if *progress >= 1.0 {
                old.hide();
                old.queue_free();
                return false;
            }
            set_fade(old, *progress, false);
            true
        });
    }

    pub(crate) fn clear(&mut self, blocks: &mut Blocks) {
        self.incoming.clear();
        for (_, (mut old, _)) in self.outgoing.drain() {
            old.hide();
            old.queue_free();
        }
        for block in blocks.values_mut() {
            set_fade(&mut block.instance, 0.0, false);
        }
    }
}

fn set_fade(instance: &mut Gd<MeshInstance3D>, progress: f32, appearing: bool) {
    instance.set_instance_shader_parameter(
        LOD_FADE_PARAMETER,
        &Vector2::new(progress, f32::from(appearing)).to_variant(),
    );
    // Custom shaders control their own dithering. Use Godot's built-in
    // transparency for the default terrain and standard materials.
    if !instance
        .get_material_override()
        .is_some_and(|m| m.is_class("ShaderMaterial"))
    {
        instance.set_transparency(if appearing { 1.0 - progress } else { progress });
    }
}

/// Share geometry and materials, never the collision bodies or other children.
fn previous_visual(source: &Gd<MeshInstance3D>, look: NodeLook) -> Option<Gd<MeshInstance3D>> {
    let mesh = source.get_mesh()?;
    let mut old = MeshInstance3D::new_alloc();
    old.set_mesh(&mesh);
    old.set_transform(source.get_transform());
    look.apply(&mut old);
    if let Some(material) = source.get_material_override() {
        old.set_material_override(&material);
    } else {
        for surface in 0..source.get_surface_override_material_count() {
            if let Some(material) = source.get_surface_override_material(surface) {
                old.set_surface_override_material(surface, &material);
            }
        }
    }
    old.set_instance_shader_parameter(
        TRANSITION_MASK_SHADER_PARAM,
        &source.get_instance_shader_parameter(TRANSITION_MASK_SHADER_PARAM),
    );
    set_fade(&mut old, 0.0, false);
    Some(old)
}
