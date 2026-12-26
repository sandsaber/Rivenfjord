//! Variable-LOD terrain lifecycle, configuration, rendering and collision.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use godot::classes::{Material, Node};
use godot::prelude::*;
use voxel_core::math::Vector3f;
use voxel_core::modifiers::{ModifierGenerator, SharedModifierStack};

/// The planners enumerate requested blocks, not the entire octree. The
/// supported level count follows storage and the pinned Godot API.
fn resolve_lod_count_u8(count: i32) -> Result<u8, &'static str> {
    if !(1..voxel_core::constants::voxel_constants::MAX_LOD as i32).contains(&count) {
        return Err("LOD count must be between 1 and 23");
    }
    Ok(count as u8)
}

/// Clamp the configured LOD distance to a non-negative `i32` voxel count for
/// `LodClipboxSettings`. The distance configures how close a viewer must be for
/// a LOD level to stay resident; it is expressed in voxels at LOD0 resolution.
fn paging_view_distance(viewer_distance: i32, terrain_cap: i32) -> i32 {
    crate::terrain::clamp_view_distance(i64::from(viewer_distance))
        .min(crate::terrain::clamp_view_distance(i64::from(terrain_cap)))
}

pub(crate) fn lod_distance_to_voxels(distance: f32) -> i32 {
    if !distance.is_finite() || distance < 0.0 {
        return 0;
    }
    if distance > i32::MAX as f32 {
        return i32::MAX;
    }
    distance.floor() as i32
}

/// The volume a LOD terrain streams within until `voxel_bounds` narrows it:
/// as wide as the voxel range allows, the "infinite by default" of upstream.
fn default_variable_lod_bounds() -> voxel_core::math::Box3i {
    crate::terrain::infinite_bounds()
}

fn aabb_of_core_box(bounds: voxel_core::math::Box3i) -> Aabb {
    let min = bounds.position;
    let size = bounds.size;
    Aabb::new(
        Vector3::new(min.x as f32, min.y as f32, min.z as f32),
        Vector3::new(size.x as f32, size.y as f32, size.z as f32),
    )
}

fn aabb_to_box3i(
    position: Vector3,
    size: Vector3,
) -> Result<voxel_core::math::Box3i, &'static str> {
    let px = floor_to_i32(position.x)?;
    let py = floor_to_i32(position.y)?;
    let pz = floor_to_i32(position.z)?;
    let sx = floor_to_i32(size.x)?;
    let sy = floor_to_i32(size.y)?;
    let sz = floor_to_i32(size.z)?;
    if sx < 0 || sy < 0 || sz < 0 {
        return Err("voxel bounds size must be non-negative");
    }
    Ok(voxel_core::math::Box3i::new(
        voxel_core::math::Vector3i::new(px, py, pz),
        voxel_core::math::Vector3i::new(sx, sy, sz),
    ))
}

fn voxel_to_lod_block(voxel_position: Vector3, lod_index: i32, block_size: i32) -> Vector3i {
    let lod = lod_index.max(0);
    let stride = block_size.checked_shl(lod as u32).unwrap_or(i32::MAX);
    if stride <= 0 {
        return Vector3i::ZERO;
    }
    let scale = stride as f32;
    Vector3i::new(
        (voxel_position.x / scale).floor() as i32,
        (voxel_position.y / scale).floor() as i32,
        (voxel_position.z / scale).floor() as i32,
    )
}

fn resolve_variable_lod_volume(
    mesh_block_size: i32,
    lod_count: u8,
    lod_distance: f32,
    secondary_lod_distance: f32,
    bounds: voxel_core::math::Box3i,
) -> Result<
    (
        voxel_core::math::Box3i,
        voxel_core::terrain::lod_clipbox::LodClipboxSettings,
    ),
    voxel_core::terrain::lod_clipbox::LodMathError,
> {
    let settings = voxel_core::terrain::lod_clipbox::LodClipboxSettings {
        data_block_size: 16,
        mesh_block_size,
        lod_count,
        lod0_distance_voxels: lod_distance_to_voxels(lod_distance),
        secondary_distance_voxels: lod_distance_to_voxels(secondary_lod_distance),
        unload_hysteresis_blocks: 2,
    };
    let mut data = voxel_core::storage::VoxelData::new();
    data.set_bounds(bounds);
    settings.validate_for(&data)?;
    Ok((bounds, settings))
}

fn validate_finite_nonnegative_float(value: f32) -> Result<f32, &'static str> {
    if !value.is_finite() || value < 0.0 {
        return Err("value must be finite and non-negative");
    }
    Ok(value)
}

fn floor_to_i32(value: f32) -> Result<i32, &'static str> {
    if !value.is_finite() || value < i32::MIN as f32 || value >= i32::MAX as f32 {
        return Err("coordinate must be finite and within i32 range");
    }
    Ok(value.floor() as i32)
}

// ---------------------------------------------------------------------------
/// Variable-LOD terrain node. Wraps [`voxel_core::terrain::VoxelTerrainCore`]
/// constructed through [`VoxelTerrainCore::new_variable_lod`] — the production
/// Variable LOD planner (`prepare_variable_physical_slice`). Each `_process`
/// tick it feeds paired [`VoxelViewer`](crate::terrain::VoxelViewer) positions
/// into the core, drains mesh outputs, and uploads them as `ArrayMesh`
/// instances into child `MeshInstance3D` nodes, exactly like `VoxelTerrain`
/// but across multiple LOD levels.
///
/// The rendering/event bookkeeping reuses the shared `crate::terrain` helpers
/// (`reduce_render_events`, `apply_pending_render_op`, `RenderState`, ...) so
/// both runtimes keep identical upload/remove semantics.
/// Frames a mesh update or an edited area stays drawn by its debug flag, as
/// upstream keeps them.
const DEBUG_LINGER_FRAMES: u8 = 10;

#[derive(GodotClass)]
#[class(base = Node3D, tool, rename = VoxelLodTerrain)]
pub struct VoxelLodTerrainGD {
    base: Base<Node3D>,
    terrain_children: crate::terrain::TerrainChildren,
    core: Option<voxel_core::terrain::VoxelTerrainCore>,
    shutdown_pending: bool,
    full_load: Option<voxel_core::terrain::FullLoadTask>,
    mesh_instances: HashMap<crate::terrain::MeshBlockRenderId, crate::terrain::RenderedMeshBlock>,
    render_state: crate::terrain::RenderState,
    /// Blocks whose newest collider waits for `collision_update_delay`.
    deferred_collision_updates: Vec<crate::terrain::MeshBlockRenderId>,
    /// Blocks whose mesh changed lately, with the frames they stay drawn.
    debug_mesh_update_items: Vec<(crate::terrain::MeshBlockRenderId, u8)>,
    /// Areas edited lately, with the frames they stay drawn.
    debug_edit_items: Vec<(voxel_core::math::Box3i, u8)>,
    /// See `VoxelTerrain::mesh_revision` — same contract for the LOD node.
    mesh_revision: u64,
    /// How long the last update took, while the statistics are read.
    update_timings: crate::terrain::UpdateTimings,
    generator_resource: Option<Gd<Resource>>,
    mesher_resource: Option<Gd<Resource>>,
    /// The material of each index the blocky models of the mesher's library
    /// refer to, taken when the terrain became ready.
    surface_materials: Vec<Option<Gd<Material>>>,
    /// The assigned `format` resource, a `VoxelFormat`.
    format_resource: Option<Gd<Resource>>,
    #[export]
    #[var(get = get_stream, set = set_stream)]
    stream: PhantomVar<Option<Gd<Resource>>>,
    stream_resource: Option<Gd<Resource>>,
    /// Shapes of the `VoxelModifier` child nodes, blended into every block
    /// the terrain generates.
    modifiers: SharedModifierStack,
    /// Number of LOD levels (default 4, valid range 1..=23). Plain field exposed
    /// via the `get_lod_count`/`set_lod_count` #[func]s.
    lod_count_value: i32,
    /// Distance (voxels) at which LOD0 is kept resident around a viewer.
    /// Secondary rings use `secondary_lod_distance_value`.
    lod_distance_value: f32,
    /// Optional material override applied to all mesh blocks.
    material_override: Option<Gd<Material>>,
    /// Whether to generate collision shapes for mesh blocks.
    generate_collision: bool,
    // -----------------------------------------------------------------
    // Pinned VoxelLodTerrain properties.
    //
    // Properties without a voxel-core counterpart are stubbed with a backing
    // field that is faithfully stored on the node so GDScript reads round-trip
    // (set X; get X == X), mirroring VoxelTerrain's pattern.
    // -----------------------------------------------------------------
    mesh_block_size_value: i32,
    secondary_lod_distance_value: f32,
    lod_fade_duration_value: f32,
    lod_fades: crate::terrain::lod_fade::LodFades,
    view_distance_value: i32,
    collision_layer_value: i32,
    collision_mask_value: i32,
    collision_margin_value: f32,
    collision_lod_count_value: i32,
    collision_update_delay_value: i32,
    cache_generated_blocks_value: bool,
    full_load_mode_enabled_value: bool,
    threaded_update_enabled_value: bool,
    mesh_upload_budget: u32,
    /// The mesh events the updates reported and the budget of time has not
    /// given out yet, the oldest first.
    publication_gate: voxel_core::terrain::PublicationGate,
    /// Invalidate outstanding callbacks and operations on tree exit or a
    /// successful grid rebuild, even if a handler restores the same size.
    scene_generation: u64,
    /// How long an update may spend publishing mesh events, in microseconds.
    /// Zero is no limit.
    mesh_upload_time_budget_usec_value: i64,
    /// Whether the resident mesh blocks keep the geometry of their meshes.
    retain_mesh_geometry_value: bool,
    /// How long an update waits for the plan it has just asked the planner
    /// thread for when the pool is empty, in microseconds. Zero by default.
    idle_pool_plan_wait_usec_value: u64,
    use_gpu_generation_value: bool,
    streaming_system_value: i32,
    process_callback_value: i32,
    normalmap_enabled_value: bool,
    normalmap_begin_lod_index_value: i32,
    normalmap_max_deviation_degrees_value: i32,
    normalmap_tile_resolution_min_value: i32,
    normalmap_tile_resolution_max_value: i32,
    normalmap_octahedral_encoding_enabled_value: bool,
    normalmap_use_gpu_value: bool,
    normalmap_generator_override_resource: Option<Gd<Resource>>,
    normalmap_generator_override_begin_lod_index_value: i32,
    debug_draw_enabled_value: bool,
    debug_draw_shadow_occluders_value: bool,
    debug_draw_octree_nodes_value: bool,
    debug_draw_octree_bounds_value: bool,
    debug_draw_mesh_updates_value: bool,
    debug_draw_edit_boxes_value: bool,
    debug_draw_volume_bounds_value: bool,
    debug_draw_edited_blocks_value: bool,
    debug_draw_modifier_bounds_value: bool,
    debug_draw_active_mesh_blocks_value: bool,
    debug_draw_viewer_clipboxes_value: bool,
    debug_draw_loaded_visual_and_collision_blocks_value: bool,
    debug_draw_active_visual_and_collision_blocks_value: bool,
    debug_draw_voxel_metadata_value: bool,
    /// Upstream `VoxelNode` gives the terrain its look; the terrain nodes
    /// cannot inherit it here, so each holds its own.
    render_layers_mask_value: i32,
    gi_mode_value: i32,
    cast_shadow_value: i32,
    /// The `VoxelNode` property upstream's terrains inherit: the generator
    /// resource, resolved when the terrain becomes ready.
    #[export]
    #[var(get = get_generator, set = set_generator)]
    generator: PhantomVar<Option<Gd<Resource>>>,
    /// The `VoxelNode` property upstream's terrains inherit: the mesher
    /// resource, resolved when the terrain becomes ready.
    #[export]
    #[var(get = get_mesher, set = set_mesher)]
    mesher: PhantomVar<Option<Gd<Resource>>>,
    /// The `VoxelNode` property upstream's terrains inherit: a `VoxelFormat`
    /// giving the channel depths, resolved when the terrain becomes ready.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "VoxelFormat", get = get_format, set = set_format)]
    format: PhantomVar<Option<Gd<Resource>>>,
    voxel_bounds_value: Aabb,
    /// The GDScript-facing `gi_mode` property.
    #[export]
    #[var(hint = ENUM, hint_string = "Disabled,Static (VoxelGI/SDFGI/LightmapGI),Dynamic (VoxelGI only)", get = get_gi_mode, set = set_gi_mode)]
    gi_mode: PhantomVar<i32>,
    /// The GDScript-facing `cast_shadow` property.
    #[export]
    #[var(hint = ENUM, hint_string = "Off,On,Double-Sided,Shadows Only", get = get_cast_shadow, set = set_cast_shadow)]
    cast_shadow: PhantomVar<i32>,
    /// The GDScript-facing `render_layers_mask` property.
    #[export]
    #[var(hint = LAYERS_3D_RENDER, get = get_render_layers_mask, set = set_render_layers_mask)]
    render_layers_mask: PhantomVar<i32>,
    /// The pinned GDScript-facing `view_distance` property.
    #[export_group(name = "Bounds")]
    #[export]
    #[var(get = get_view_distance, set = set_view_distance)]
    view_distance: PhantomVar<i32>,
    /// The pinned GDScript-facing `voxel_bounds` property.
    #[export]
    #[var(get = get_voxel_bounds, set = set_voxel_bounds)]
    voxel_bounds: PhantomVar<Aabb>,
    /// The pinned GDScript-facing `lod_count` property.
    #[export_group(name = "Level of detail")]
    #[export]
    #[var(get = get_lod_count, set = set_lod_count)]
    lod_count: PhantomVar<i32>,
    /// The pinned GDScript-facing `lod_distance` property.
    #[export]
    #[var(get = get_lod_distance, set = set_lod_distance)]
    lod_distance: PhantomVar<f32>,
    /// The pinned GDScript-facing `secondary_lod_distance` property.
    #[export]
    #[var(get = get_secondary_lod_distance, set = set_secondary_lod_distance)]
    secondary_lod_distance: PhantomVar<f32>,
    /// The pinned GDScript-facing `lod_fade_duration` property.
    #[export]
    #[var(get = get_lod_fade_duration, set = set_lod_fade_duration)]
    lod_fade_duration: PhantomVar<f32>,
    /// The pinned GDScript-facing `material` property.
    #[export_group(name = "Material")]
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "BaseMaterial3D,ShaderMaterial", get = get_material, set = set_material)]
    material: PhantomVar<Option<Gd<Material>>>,
    /// The pinned GDScript-facing `normalmap_enabled` property.
    #[export_group(name = "Detail normalmaps", prefix = "normalmap_")]
    #[export]
    #[var(get = is_normalmap_enabled, set = set_normalmap_enabled)]
    normalmap_enabled: PhantomVar<bool>,
    /// The pinned GDScript-facing `normalmap_tile_resolution_min` property.
    #[export]
    #[var(get = get_normalmap_tile_resolution_min, set = set_normalmap_tile_resolution_min)]
    normalmap_tile_resolution_min: PhantomVar<i32>,
    /// The pinned GDScript-facing `normalmap_tile_resolution_max` property.
    #[export]
    #[var(get = get_normalmap_tile_resolution_max, set = set_normalmap_tile_resolution_max)]
    normalmap_tile_resolution_max: PhantomVar<i32>,
    /// The pinned GDScript-facing `normalmap_begin_lod_index` property.
    #[export]
    #[var(get = get_normalmap_begin_lod_index, set = set_normalmap_begin_lod_index)]
    normalmap_begin_lod_index: PhantomVar<i32>,
    /// The pinned GDScript-facing `normalmap_max_deviation_degrees` property.
    #[export]
    #[var(get = get_normalmap_max_deviation_degrees, set = set_normalmap_max_deviation_degrees)]
    normalmap_max_deviation_degrees: PhantomVar<i32>,
    /// The pinned GDScript-facing `normalmap_octahedral_encoding_enabled`
    /// property.
    #[export]
    #[var(get = get_octahedral_normal_encoding, set = set_octahedral_normal_encoding)]
    normalmap_octahedral_encoding_enabled: PhantomVar<bool>,
    /// The pinned GDScript-facing `normalmap_use_gpu` property.
    #[export]
    #[var(get = get_normalmap_use_gpu, set = set_normalmap_use_gpu)]
    normalmap_use_gpu: PhantomVar<bool>,

    /// The pinned GDScript-facing `generate_collisions` property (plural alias
    /// of `generate_collision`).
    #[export_group(name = "Collisions")]
    #[export]
    #[var(get = get_generate_collisions, set = set_generate_collisions)]
    generate_collisions: PhantomVar<bool>,
    /// The pinned GDScript-facing `collision_layer` property.
    #[export]
    #[var(hint = LAYERS_3D_PHYSICS, get = get_collision_layer, set = set_collision_layer)]
    collision_layer: PhantomVar<i32>,
    /// The pinned GDScript-facing `collision_mask` property.
    #[export]
    #[var(hint = LAYERS_3D_PHYSICS, get = get_collision_mask, set = set_collision_mask)]
    collision_mask: PhantomVar<i32>,
    /// The pinned GDScript-facing `collision_lod_count` property.
    #[export]
    #[var(get = get_collision_lod_count, set = set_collision_lod_count)]
    collision_lod_count: PhantomVar<i32>,
    /// The pinned GDScript-facing `collision_update_delay` property.
    #[export]
    #[var(get = get_collision_update_delay, set = set_collision_update_delay)]
    collision_update_delay: PhantomVar<i32>,
    /// The pinned GDScript-facing `collision_margin` property.
    #[export]
    #[var(get = get_collision_margin, set = set_collision_margin)]
    collision_margin: PhantomVar<f32>,
    /// Select a 16- or 32-voxel mesh grid independently of storage.
    #[export_group(name = "Advanced")]
    #[export]
    #[var(get = get_mesh_block_size, set = set_mesh_block_size)]
    mesh_block_size: PhantomVar<i32>,
    /// The pinned GDScript-facing `full_load_mode_enabled` property.
    #[export]
    #[var(get = is_full_load_mode_enabled, set = set_full_load_mode_enabled)]
    full_load_mode_enabled: PhantomVar<bool>,
    /// The pinned GDScript-facing `cache_generated_blocks` property.
    #[export]
    #[var(get = get_cache_generated_blocks, set = set_cache_generated_blocks)]
    cache_generated_blocks: PhantomVar<bool>,
    /// The pinned GDScript-facing `threaded_update_enabled` property.
    #[export]
    #[var(get = is_threaded_update_enabled, set = set_threaded_update_enabled)]
    threaded_update_enabled: PhantomVar<bool>,
    /// The pinned GDScript-facing `use_gpu_generation` property.
    #[export]
    #[var(get = get_generator_use_gpu, set = set_generator_use_gpu)]
    use_gpu_generation: PhantomVar<bool>,
    /// The pinned GDScript-facing `streaming_system` property.
    #[export]
    #[var(hint = ENUM, hint_string = "Octree (legacy),Clipbox", get = get_streaming_system, set = set_streaming_system)]
    streaming_system: PhantomVar<i32>,
    /// How long an update may spend publishing mesh events, in microseconds.
    /// Zero is no limit. One event always comes in an update, whatever it takes.
    #[export]
    #[var(
        get = get_mesh_upload_time_budget_usec,
        set = set_mesh_upload_time_budget_usec
    )]
    mesh_upload_time_budget_usec: PhantomVar<i64>,
    /// The port's own `retain_mesh_geometry`: whether the terrain keeps the
    /// geometry of the meshes its resident blocks took, next to the meshes
    /// and colliders Godot holds. On, the default, a block that is hidden
    /// and shown again needs no new mesh. Off, the arrays go with the mesh
    /// to Godot and the block keeps the rest, which saves what
    /// `resident_mesh_bytes` counts in `get_statistics`; a feature the block
    /// stopped needing and needs again is then meshed again by a mesh task.
    #[export]
    #[var(get = get_retain_mesh_geometry, set = set_retain_mesh_geometry)]
    retain_mesh_geometry: PhantomVar<bool>,
    /// The pinned GDScript-facing `debug_draw_enabled` property.
    #[export_group(name = "Debug Drawing", prefix = "debug_")]
    #[export]
    #[var(usage_flags = [EDITOR], get = debug_is_draw_enabled, set = debug_set_draw_enabled)]
    debug_draw_enabled: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_octree_nodes, set = set_debug_draw_octree_nodes)]
    debug_draw_octree_nodes: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_octree_bounds, set = set_debug_draw_octree_bounds)]
    debug_draw_octree_bounds: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_mesh_updates, set = set_debug_draw_mesh_updates)]
    debug_draw_mesh_updates: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_edit_boxes, set = set_debug_draw_edit_boxes)]
    debug_draw_edit_boxes: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_volume_bounds, set = set_debug_draw_volume_bounds)]
    debug_draw_volume_bounds: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_edited_blocks, set = set_debug_draw_edited_blocks)]
    debug_draw_edited_blocks: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_modifier_bounds, set = set_debug_draw_modifier_bounds)]
    debug_draw_modifier_bounds: PhantomVar<bool>,
    /// The pinned GDScript-facing debug draw flags.
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_active_mesh_blocks, set = set_debug_draw_active_mesh_blocks)]
    debug_draw_active_mesh_blocks: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_viewer_clipboxes, set = set_debug_draw_viewer_clipboxes)]
    debug_draw_viewer_clipboxes: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_loaded_visual_and_collision_blocks, set = set_debug_draw_loaded_visual_and_collision_blocks)]
    debug_draw_loaded_visual_and_collision_blocks: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_active_visual_and_collision_blocks, set = set_debug_draw_active_visual_and_collision_blocks)]
    debug_draw_active_visual_and_collision_blocks: PhantomVar<bool>,
    #[export]
    #[var(usage_flags = [EDITOR], get = get_debug_draw_voxel_metadata, set = set_debug_draw_voxel_metadata)]
    debug_draw_voxel_metadata: PhantomVar<bool>,
    /// The pinned GDScript-facing `debug_draw_shadow_occluders` property.
    #[export]
    #[var(usage_flags = [EDITOR], get = debug_get_draw_shadow_occluders, set = debug_set_draw_shadow_occluders)]
    debug_draw_shadow_occluders: PhantomVar<bool>,
}
impl VoxelLodTerrainGD {
    /// The mesher resource, as `separate_floating_chunks` builds the meshes
    /// of the chunks with it.
    pub(crate) fn mesher_resource(&self) -> Option<Gd<Resource>> {
        self.mesher_resource.clone()
    }

    /// The material of the terrain's surface.
    pub(crate) fn material_override(&self) -> Option<Gd<Material>> {
        self.material_override.clone()
    }

    /// The modifiers of the child nodes, applied to every block the terrain
    /// generates.
    pub(crate) fn modifier_stack(&self) -> SharedModifierStack {
        self.modifiers.clone()
    }

    /// Brings the loaded terrain inside `area` (voxels units, in this node's
    /// coordinates, as opposite corners) up to date with its modifiers: the
    /// blocks the generator produced there are regenerated, at every level of
    /// detail. Before the node is ready there is nothing to update; blocks
    /// then load with the modifiers.
    ///
    /// A small modifier is applied at once. The rest of a large one follows
    /// over the next frames, a bounded share per frame, so moving one does
    /// not stall the game.
    pub(crate) fn refresh_modifiers(&mut self, area: (Vector3f, Vector3f)) {
        use voxel_core::math::{Box3i, Vector3i};
        let Some(core) = self.core.as_mut() else {
            return;
        };
        let (min, max) = area;
        if ![min.x, min.y, min.z, max.x, max.y, max.z]
            .iter()
            .all(|value| value.is_finite())
        {
            return;
        }
        // Every voxel the box touches, and one more on each side.
        let index = |value: f32| (value.floor() as i32).saturating_sub(1);
        let low = Vector3i::new(index(min.x), index(min.y), index(min.z));
        let high = Vector3i::new(index(max.x), index(max.y), index(max.z)) + Vector3i::splat(2);
        let area = Box3i::from_min_max(low, high);
        const IMMEDIATE_REFRESH_BLOCKS: usize = 32;
        if let Err(error) = core.try_refresh_generated_area(&area, IMMEDIATE_REFRESH_BLOCKS) {
            godot_error!("VoxelLodTerrain: a modifier change could not be applied: {error:?}");
        }
    }
}

#[godot_api]
impl INode3D for VoxelLodTerrainGD {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            terrain_children: crate::terrain::TerrainChildren::watch(&base),
            base,
            core: None,
            shutdown_pending: false,
            full_load: None,
            mesh_instances: HashMap::new(),
            mesh_revision: 0,
            update_timings: crate::terrain::UpdateTimings::default(),
            render_state: crate::terrain::RenderState::default(),
            deferred_collision_updates: Vec::new(),
            debug_mesh_update_items: Vec::new(),
            debug_edit_items: Vec::new(),
            generator_resource: None,
            mesher_resource: None,
            surface_materials: Vec::new(),
            format_resource: None,
            stream: Default::default(),
            stream_resource: None,
            modifiers: SharedModifierStack::new(),
            lod_count_value: 4,
            lod_distance_value: 48.0,
            material_override: None,
            generate_collision: true,
            mesh_block_size_value: 16,
            secondary_lod_distance_value: 48.0,
            lod_fade_duration_value: 0.0,
            lod_fades: Default::default(),
            view_distance_value: 512,
            collision_layer_value: 1,
            collision_mask_value: 1,
            collision_margin_value: 0.04,
            collision_lod_count_value: 0,
            collision_update_delay_value: 0,
            cache_generated_blocks_value: false,
            full_load_mode_enabled_value: false,
            threaded_update_enabled_value: false,
            mesh_upload_budget: 0,
            publication_gate: voxel_core::terrain::PublicationGate::new(),
            scene_generation: 0,
            mesh_upload_time_budget_usec_value: 0,
            retain_mesh_geometry_value: true,
            idle_pool_plan_wait_usec_value: 0,
            use_gpu_generation_value: false,
            streaming_system_value: 1,
            process_callback_value: 0,
            normalmap_enabled_value: false,
            normalmap_begin_lod_index_value: 2,
            normalmap_max_deviation_degrees_value: 60,
            normalmap_tile_resolution_min_value: 4,
            normalmap_tile_resolution_max_value: 8,
            normalmap_octahedral_encoding_enabled_value: false,
            normalmap_use_gpu_value: false,
            normalmap_generator_override_resource: None,
            normalmap_generator_override_begin_lod_index_value: 0,
            debug_draw_enabled_value: false,
            debug_draw_shadow_occluders_value: false,
            debug_draw_octree_nodes_value: false,
            debug_draw_octree_bounds_value: false,
            debug_draw_mesh_updates_value: false,
            debug_draw_edit_boxes_value: false,
            debug_draw_volume_bounds_value: false,
            debug_draw_edited_blocks_value: false,
            debug_draw_modifier_bounds_value: false,
            debug_draw_active_mesh_blocks_value: false,
            debug_draw_viewer_clipboxes_value: false,
            debug_draw_loaded_visual_and_collision_blocks_value: false,
            debug_draw_active_visual_and_collision_blocks_value: false,
            debug_draw_voxel_metadata_value: false,
            render_layers_mask_value: 1,
            gi_mode_value: 0,
            cast_shadow_value: 1,
            render_layers_mask: PhantomVar::default(),
            gi_mode: PhantomVar::default(),
            cast_shadow: PhantomVar::default(),
            voxel_bounds_value: aabb_of_core_box(default_variable_lod_bounds()),
            mesh_block_size: PhantomVar::default(),
            secondary_lod_distance: PhantomVar::default(),
            lod_fade_duration: PhantomVar::default(),
            view_distance: PhantomVar::default(),
            collision_layer: PhantomVar::default(),
            collision_mask: PhantomVar::default(),
            collision_margin: PhantomVar::default(),
            collision_lod_count: PhantomVar::default(),
            collision_update_delay: PhantomVar::default(),
            cache_generated_blocks: PhantomVar::default(),
            generate_collisions: PhantomVar::default(),
            full_load_mode_enabled: PhantomVar::default(),
            threaded_update_enabled: PhantomVar::default(),
            use_gpu_generation: PhantomVar::default(),
            generator: PhantomVar::default(),
            mesher: PhantomVar::default(),
            format: PhantomVar::default(),

            streaming_system: PhantomVar::default(),
            mesh_upload_time_budget_usec: PhantomVar::default(),
            retain_mesh_geometry: PhantomVar::default(),
            normalmap_enabled: PhantomVar::default(),
            normalmap_begin_lod_index: PhantomVar::default(),
            normalmap_max_deviation_degrees: PhantomVar::default(),
            normalmap_tile_resolution_min: PhantomVar::default(),
            normalmap_tile_resolution_max: PhantomVar::default(),
            normalmap_octahedral_encoding_enabled: PhantomVar::default(),
            normalmap_use_gpu: PhantomVar::default(),
            debug_draw_enabled: PhantomVar::default(),
            debug_draw_shadow_occluders: PhantomVar::default(),
            voxel_bounds: PhantomVar::default(),
            lod_count: PhantomVar::default(),
            lod_distance: PhantomVar::default(),
            material: PhantomVar::default(),
            debug_draw_active_mesh_blocks: PhantomVar::default(),
            debug_draw_active_visual_and_collision_blocks: PhantomVar::default(),
            debug_draw_edit_boxes: PhantomVar::default(),
            debug_draw_edited_blocks: PhantomVar::default(),
            debug_draw_loaded_visual_and_collision_blocks: PhantomVar::default(),
            debug_draw_mesh_updates: PhantomVar::default(),
            debug_draw_modifier_bounds: PhantomVar::default(),
            debug_draw_octree_bounds: PhantomVar::default(),
            debug_draw_octree_nodes: PhantomVar::default(),
            debug_draw_viewer_clipboxes: PhantomVar::default(),
            debug_draw_volume_bounds: PhantomVar::default(),
            debug_draw_voxel_metadata: PhantomVar::default(),
        }
    }

    fn enter_tree(&mut self) {
        if self.shutdown_pending {
            self.shutdown_and_flush();
        }
    }

    fn ready(&mut self) {
        // A scene may load with the physics callback, or none.
        self.apply_process_callback();
        if self.core.is_some() {
            return;
        }
        self.surface_materials =
            crate::terrain::resolve_surface_materials(self.mesher_resource.as_ref());

        let lod_count_u8 = match resolve_lod_count_u8(self.lod_count_value) {
            Ok(value) => value,
            Err(message) => {
                godot_error!("VoxelLodTerrain.ready: {message}");
                return;
            }
        };

        let requested_bounds = match aabb_to_box3i(
            self.voxel_bounds_value.position,
            self.voxel_bounds_value.size,
        ) {
            Ok(bounds) => bounds,
            Err(message) => {
                godot_error!("VoxelLodTerrain.ready: voxel_bounds rejected ({message})");
                return;
            }
        };
        let (bounds, settings) = match resolve_variable_lod_volume(
            self.mesh_block_size_value,
            lod_count_u8,
            self.lod_distance_value,
            self.secondary_lod_distance_value,
            requested_bounds,
        ) {
            Ok(volume) => volume,
            Err(error) => {
                // Falling back to an infinite world would generate and save
                // blocks outside the volume configured by the scene.
                godot_error!(
                    "VoxelLodTerrain.ready: invalid volume ({error:?}). Align both ends of voxel_bounds to the coarsest mesh stride."
                );
                return;
            }
        };

        let mut data = voxel_core::storage::VoxelData::new();
        data.set_bounds(bounds);
        data.set_format(crate::terrain::resolve_core_format(
            self.format_resource.as_ref(),
        ));

        let generator = crate::terrain::resolve_core_generator(self.generator_resource.as_ref());
        // Blocks come out with the modifiers of the child nodes applied.
        let generator: voxel_core::storage::voxel_data::SharedVoxelGenerator =
            Arc::new(ModifierGenerator::new(generator, self.modifiers.clone()));
        // Load-bearing: the load task materializes blocks via the VoxelData
        // generator (NOT the MeshingDependency generator) when the stream
        // returns NotFound. Install it on VoxelData so paging produces data.
        data.set_generator(Some(generator.clone()));

        let mesher = crate::terrain::resolve_core_mesher(self.mesher_resource.as_ref());
        let meshing_dep = voxel_core::engine::MeshingDependency::new(mesher, Some(generator));

        let explicit_stream = self
            .stream_resource
            .clone()
            .and_then(crate::streams::resolve_core_stream);
        if self.full_load_mode_enabled_value && self.stream_resource.is_none() {
            match voxel_core::terrain::VoxelTerrainCore::new_empty_resident_world(
                data,
                meshing_dep,
                settings,
            ) {
                Ok(core) => self.install_core(core),
                Err(error) => godot_error!("VoxelLodTerrain full load: {error}"),
            }
            return;
        }
        if self.stream_resource.is_some() && explicit_stream.is_none() {
            godot_error!(
                "VoxelLodTerrain.stream must be VoxelStreamMemory, VoxelStreamRegionFiles{}",
                crate::streams::SUPPORTED_SCRIPT_STREAM
            );
        }
        if self.full_load_mode_enabled_value {
            if let Some(stream) = explicit_stream
                .as_ref()
                .filter(|s| s.supports_loading_all_blocks())
            {
                match voxel_core::terrain::FullLoadTask::start(
                    data,
                    stream.clone(),
                    meshing_dep,
                    settings,
                ) {
                    Ok(task) => {
                        self.full_load = Some(task);
                        crate::terrain::watch_terrain_io(self.base().instance_id());
                    }
                    Err(error) => godot_error!("VoxelLodTerrain full load: {error}"),
                }
                return;
            }
            self.full_load_mode_enabled_value = false;
            godot_error!(
                "VoxelLodTerrain full load needs a memory stream or no stream. Keeping streaming enabled."
            );
        }
        let selected_stream =
            explicit_stream.unwrap_or_else(|| Arc::new(voxel_core::streams::MemoryStream::new()));

        match voxel_core::terrain::VoxelTerrainCore::new_variable_lod(
            data,
            selected_stream,
            meshing_dep,
            settings,
        ) {
            Ok(core) => self.install_core(core),
            Err(error) => {
                godot_error!(
                    "VoxelLodTerrain.ready: variable-LOD core construction failed: {error:?}"
                );
            }
        }
    }

    fn process(&mut self, delta: f64) {
        if self.process_callback_value != Self::PROCESS_CALLBACK_IDLE as i32 {
            return;
        }
        self.advance(delta);
    }

    fn physics_process(&mut self, delta: f64) {
        if self.process_callback_value != Self::PROCESS_CALLBACK_PHYSICS as i32 {
            return;
        }
        self.advance(delta);
    }

    fn exit_tree(&mut self) {
        self.deferred_collision_updates.clear();
        self.debug_mesh_update_items.clear();
        self.debug_edit_items.clear();
        self.shutdown_and_flush();
        if self.lod_fade_duration_value > 0.0 {
            self.lod_fades.clear(&mut self.mesh_instances);
        }
        for (_, mut rendered) in self.mesh_instances.drain() {
            rendered.instance.queue_free();
        }
        // Every mesh block is gone, so the counter advances.
        self.mesh_revision = self.mesh_revision.wrapping_add(1);
        crate::debug_draw::refresh_debug_overlay(
            &mut self.to_gd().upcast::<Node3D>(),
            None,
            false,
            crate::debug_draw::DebugDrawFlags::default(),
            &[],
        );
        self.render_state.reset();
        // Nothing of the scene the waiting events were made for is left.
        self.publication_gate.clear();
    }
}

impl VoxelLodTerrainGD {
    fn install_core(&mut self, mut core: voxel_core::terrain::VoxelTerrainCore) {
        core.set_mesh_upload_budget(self.mesh_upload_budget as usize);
        core.set_retain_mesh_geometry(self.retain_mesh_geometry_value);
        core.set_idle_pool_plan_wait_usec(self.idle_pool_plan_wait_usec_value);
        // A full-load worker owns its original settings. Reconcile changes
        // made in the inspector while the unpublished world was loading.
        if let Err(error) = core.try_set_mesh_block_size(self.mesh_block_size_value) {
            self.mesh_block_size_value = core.mesh_block_size();
            godot_error!("VoxelLodTerrain: cannot switch mesh grids after load: {error}");
        }
        if let Err(error) = core.set_threaded_update_enabled(self.threaded_update_enabled_value) {
            self.threaded_update_enabled_value = false;
            godot_error!("VoxelLodTerrain: could not start the LOD planner: {error}");
        }
        self.core = Some(core);
        if !self.apply_streaming_system(self.streaming_system_value, self.view_distance_value) {
            self.streaming_system_value = Self::STREAMING_SYSTEM_CLIPBOX as i32;
        }
    }

    /// Publish only a fully validated resident world. Never wait for the worker.
    pub(crate) fn poll_full_load(&mut self) -> bool {
        if self
            .full_load
            .as_ref()
            .is_some_and(|task| !task.is_finished())
        {
            return true;
        }
        if let Some(task) = self.full_load.take() {
            match task.finish() {
                Ok(core) => {
                    self.install_core(core);
                    self.apply_live_clipbox_distances();
                }
                Err(error) => godot_error!("VoxelLodTerrain full load: {error}"),
            }
        }
        false
    }

    /// One step of streaming on the main thread, by the callback in use.
    fn advance(&mut self, delta: f64) {
        if self.shutdown_pending {
            return;
        }
        // The node is in its tree here, and what this update reports is for
        // that scene. It is published only while the node stayed there.
        let generation = self.scene_generation;
        let timed = self.update_timings.begin_update();
        if self.lod_fade_duration_value > 0.0 {
            self.lod_fades.advance(
                delta as f32,
                self.lod_fade_duration_value,
                &mut self.mesh_instances,
            );
        }
        let view_cap = self.view_distance_value;
        let legacy = self.streaming_system_value == Self::STREAMING_SYSTEM_LEGACY_OCTREE as i32;
        let mut nodes = self.viewer_nodes();
        if legacy && nodes.len() > 1 {
            nodes.sort_by_cached_key(|node| node.get_index());
        }
        let mut viewers = crate::terrain::collect_child_viewers(
            nodes,
            self.base().get_global_transform(),
            "VoxelLodTerrain",
            |viewer_distance| paging_view_distance(viewer_distance, view_cap),
            self.generate_collision,
        );

        // The core normalizes by stable ID. Legacy octrees instead follow
        // the last eligible child, which may have been moved or reparented.
        if legacy && viewers.len() > 1 {
            viewers.drain(..viewers.len() - 1);
        }

        let (events, data_block_size) = {
            let Some(core) = self.core.as_mut() else {
                return;
            };
            self.terrain_children.capture_instance_edits(
                core,
                crate::terrain::surface_is_smooth(self.mesher_resource.as_ref()),
            );
            core.set_timings_enabled(timed);
            let report = match core.try_process_timed(&viewers) {
                Ok(report) => report,
                Err(error) => {
                    godot_error!(
                        "VoxelLodTerrain.process: core rejected the viewer update: {error}"
                    );
                    return;
                }
            };
            let data_block_size = core.data().block_size() as i32;
            self.update_timings.ticked(report.timings);
            (report.events, data_block_size)
        };
        // Godot nodes are mutated only after the terrain core borrow ends.
        let budget = self.mesh_upload_time_budget();
        self.take_reported(events, data_block_size, true, generation);
        if self.scene_generation != generation {
            return;
        }
        let (operations, uploads) = self.publish_waiting(budget, timed, generation);
        if self.scene_generation != generation {
            return;
        }
        self.update_timings.rendered(operations, uploads);
        let policy = self.collision_policy();
        let started = crate::terrain::publication_started(timed);
        policy.apply_due_colliders(
            &mut self.mesh_instances,
            &mut self.deferred_collision_updates,
            &mut self.update_timings.meter(timed),
        );
        crate::terrain::published(&mut self.update_timings, started);
        self.refresh_debug_draw();
    }

    /// Deliver data notifications immediately. Queue topology with mesh
    /// lifetimes, even for a flush called from inside a mesh handler.
    fn take_reported(
        &mut self,
        events: Vec<voxel_core::terrain::VoxelTerrainEvent>,
        data_block_size: i32,
        told: bool,
        generation: u64,
    ) {
        use voxel_core::terrain::VoxelTerrainEvent;
        let mut blocks = crate::terrain::Told::default();
        for event in events {
            let (loc, notifications) = match self.publication_gate.push(event) {
                Some(VoxelTerrainEvent::DataBlockLoaded(loc)) => (loc, &mut blocks.loaded),
                Some(VoxelTerrainEvent::DataBlockUnloaded(loc)) => (loc, &mut blocks.unloaded),
                _ => continue,
            };
            let p = loc.position * data_block_size;
            notifications.push(godot::builtin::Vector3i::new(p.x, p.y, p.z));
        }
        if told {
            let gd = self.to_gd();
            for p in blocks.loaded {
                if self.scene_generation != generation {
                    return;
                }
                let _base = self.base_mut();
                gd.signals().block_loaded().emit(p);
            }
            for p in blocks.unloaded {
                if self.scene_generation != generation {
                    return;
                }
                let _base = self.base_mut();
                gd.signals().block_unloaded().emit(p);
            }
        }
    }

    /// The mesh events the gate holds, to the scene: as many as `budget`
    /// allows, the oldest first, each reduced, told to the scripts and
    /// applied on its own, so that the budget sees what the one before it
    /// cost; the rest wait for the next update. `None` is no budget.
    /// Gives how many render operations came of it
    /// and how many of them uploaded a mesh.
    fn publish_waiting(
        &mut self,
        budget: Option<Duration>,
        timed: bool,
        generation: u64,
    ) -> (usize, usize) {
        let mut operations = 0;
        let mut uploads = 0;
        // The gate is out of the terrain while the batch is given out. A
        // handler of a signal may have the terrain report events of its own, a
        // flush: the gate of the terrain takes them and they line up behind
        // what the batch leaves.
        let mut gate = std::mem::take(&mut self.publication_gate);
        for event in gate.batch(budget) {
            let signal = mesh_signal(&event, &self.render_state);
            let (event_operations, event_uploads) =
                self.publish_event(event, signal, timed, generation);
            if self.scene_generation != generation {
                break;
            }
            operations += event_operations;
            uploads += event_uploads;
        }
        // A handler took the terrain out of its tree or changed its mesh
        // grid: the scene the waiting events were made for is gone. What is
        // left waits for no next update, not even in a tree the terrain was
        // put back into while the batch was given out.
        if self.scene_generation != generation {
            gate.clear();
        }
        gate.append(&mut self.publication_gate);
        self.publication_gate = gate;
        (operations, uploads)
    }

    /// One event to the scene: reduced to its render operations, told to the
    /// scripts where it is one of the two mesh signals, and applied, unless
    /// a handler took the terrain out of its tree: the operations were made
    /// for the scene that is gone, and are applied nowhere.
    fn publish_event(
        &mut self,
        event: voxel_core::terrain::VoxelTerrainEvent,
        signal: Option<(bool, godot::builtin::Vector3i)>,
        timed: bool,
        generation: u64,
    ) -> (usize, usize) {
        let started = crate::terrain::publication_started(timed);
        // What the event costs of the three parts, into the sums of the
        // update when it is timed.
        let meter = &mut self.update_timings.meter(timed);
        let pending =
            crate::terrain::reduce_render_events_timed(&mut self.render_state, vec![event], meter);
        crate::terrain::published(&mut self.update_timings, started);
        let operations = pending.len();
        let uploads = pending
            .iter()
            .filter(|op| matches!(op, crate::terrain::PendingRenderOp::Upload { .. }))
            .count();
        if let Some((entered, position)) = signal {
            // Godot runs each handler at once, and it may read this terrain.
            // The guard of the base holds no borrow of it while they run.
            let gd = self.to_gd();
            let _base = self.base_mut();
            if entered {
                gd.signals().mesh_block_entered().emit(position);
            } else {
                gd.signals().mesh_block_exited().emit(position);
            }
        }
        if self.scene_generation != generation {
            // A handler took the terrain out of its tree. `exit_tree` made
            // every mesh block of the node go, and this one must not be the
            // first of a scene that is gone.
            return (0, 0);
        }
        self.apply_render_ops(pending, timed);
        (operations, uploads)
    }
}

/// The signal an event gives, and the block it names: a mesh block entering
/// or leaving, and none for any other event.
fn mesh_signal(
    event: &voxel_core::terrain::VoxelTerrainEvent,
    state: &crate::terrain::RenderState,
) -> Option<(bool, godot::builtin::Vector3i)> {
    use voxel_core::terrain::VoxelTerrainEvent;
    let (entered, p) = match event {
        VoxelTerrainEvent::MeshBlockEntered(upload)
        | VoxelTerrainEvent::MeshBlockUpdated(upload) => {
            // An edit can overtake its initial upload. Announce entry on
            // the first publication, never on a late, stale initial mesh.
            let location = upload.key().location;
            if state
                .revision(crate::terrain::MeshBlockRenderId::from_location(location))
                .is_some()
            {
                return None;
            }
            (true, location.position_in_blocks)
        }
        VoxelTerrainEvent::MeshBlockExited(location) => (false, location.position_in_blocks),
        _ => return None,
    };
    Some((entered, godot::builtin::Vector3i::new(p.x, p.y, p.z)))
}

#[godot_api]
impl VoxelLodTerrainGD {
    /// Emitted when a new data block is loaded from stream.
    #[signal]
    fn block_loaded(position: godot::builtin::Vector3i);

    /// Emitted when a data block is unloaded due to being outside view distance.
    #[signal]
    fn block_unloaded(position: godot::builtin::Vector3i);

    /// Emitted when a mesh block receives its first update since it was added
    /// in the range of viewers.
    #[signal]
    fn mesh_block_entered(position: godot::builtin::Vector3i);

    /// Check both the accepted mesh and the collision actually installed in
    /// Godot. A newer SDF may precede upload or a deferred shape replacement.
    pub(crate) fn ground_collision_ready(
        &self,
        stamp: &voxel_core::destruction::ground::GroundRevision,
    ) -> bool {
        use voxel_core::meshers::PayloadState;
        let (region, lod) = stamp.region();
        let Some(core) = self.core() else {
            return false;
        };
        if !self.collision_policy().wanted_at(lod) || !stamp.belongs_to(&core.data()) {
            return false;
        }
        let blocks = core.mesh_blocks_at_lod(lod);
        crate::terrain::cells_are_meshed(
            region.position,
            region.position + region.size,
            core.mesh_block_size(),
            |cell| {
                let Some(entry) = blocks.get(&cell) else {
                    return false;
                };
                let Some(upload) = entry.accepted_upload() else {
                    return false;
                };
                if !entry.is_loaded || entry.requested_revision != entry.applied_revision {
                    return false;
                }
                let rendered = self
                    .mesh_instances
                    .get(&crate::terrain::MeshBlockRenderId::new(cell, lod));
                match upload.collision_state() {
                    PayloadState::NotBuilt => false,
                    PayloadState::Empty => rendered.is_none_or(|r| {
                        r.deferred_collision.is_none()
                            && !crate::terrain::has_collision_body(&r.instance)
                    }),
                    PayloadState::NonEmpty => {
                        entry.collision_active
                            && rendered.is_some_and(|r| {
                                Some(r.revision) == entry.applied_revision
                                    && r.activity.collisions
                                    && r.deferred_collision.is_none()
                                    && crate::terrain::has_collision_body(&r.instance)
                            })
                    }
                }
            },
        )
    }

    /// Emitted when a mesh block gets unloaded.
    #[signal]
    fn mesh_block_exited(position: godot::builtin::Vector3i);
    /// The paging core, once the node is ready.
    pub(crate) fn core(&self) -> Option<&voxel_core::terrain::VoxelTerrainCore> {
        self.core.as_ref()
    }

    /// The paging core, once the node is ready.
    pub(crate) fn core_mut(&mut self) -> Option<&mut voxel_core::terrain::VoxelTerrainCore> {
        self.core.as_mut()
    }

    /// What the voxels of this terrain collide as, which its mesher decides.
    pub(crate) fn collision(&self) -> crate::voxel_tool::TerrainCollision {
        crate::voxel_tool::TerrainCollision::of_mesher(self.mesher_resource.as_ref())
    }

    /// Run `query` with read access to the terrain's voxels, once it is ready.
    pub(crate) fn read_voxels<R>(
        &mut self,
        query: impl FnOnce(&mut dyn voxel_core::edition::voxel_tool::VoxelToolAccess) -> R,
    ) -> Option<R> {
        let core = self.core_mut()?;
        let mut access = voxel_core::edition::voxel_tool_terrain::VoxelTerrainToolAccess::new(core);
        Some(query(&mut access))
    }

    /// The baked model library of this node's `VoxelMesherBlocky`, if it uses
    /// one with a `VoxelBlockyLibrary`.
    pub(crate) fn blocky_library(&self) -> Option<Arc<voxel_core::meshers::blocky::BakedLibrary>> {
        let mesher = self.mesher_resource.clone()?;
        let mesher = mesher
            .try_cast::<crate::meshers::VoxelMesherBlockyGD>()
            .ok()?;
        let library = mesher.bind().blocky_library();
        library
    }

    /// Returns the number of loaded mesh blocks (all LODs).
    #[func]
    fn get_mesh_block_count(&self) -> i32 {
        i32::try_from(self.mesh_instances.len()).unwrap_or(i32::MAX)
    }

    /// See `VoxelTerrain.get_mesh_revision` — same contract.
    #[func]
    pub(crate) fn get_mesh_revision(&self) -> i64 {
        i64::try_from(self.mesh_revision).unwrap_or(i64::MAX)
    }

    /// Packed `x,y,z,lod` for every resident mesh block.
    #[func]
    pub(crate) fn get_mesh_block_locations(&self) -> PackedInt32Array {
        crate::terrain::pack_mesh_block_locations(self.mesh_instances.keys().copied())
    }

    /// The signed distance at a position between voxels, in the terrain's own
    /// coordinates. `None` when the terrain holds block types instead. See
    /// `VoxelTerrain.interpolated_sdf`.
    pub(crate) fn interpolated_sdf(&self, position: voxel_core::math::Vector3f) -> Option<f32> {
        self.core
            .as_ref()
            .and_then(|core| crate::terrain::interpolated_sdf(&core.data(), position))
    }

    /// The revision the mesh block was last meshed at, or `None` when the
    /// terrain has no such block. See `VoxelTerrain.mesh_block_revision`.
    pub(crate) fn mesh_block_revision(
        &self,
        position: voxel_core::math::Vector3i,
        lod: u8,
    ) -> Option<u64> {
        self.mesh_instances
            .get(&crate::terrain::MeshBlockRenderId::new(position, lod))
            .map(|block| block.revision)
    }

    /// Returns the voxel-core version string (diagnostic).
    #[func]
    fn get_version(&self) -> GString {
        voxel_core::VERSION.to_godot()
    }

    /// Debug information about paging. Before `_ready` the dictionary is
    /// empty. The `time_*` keys are the phases of the last update, in
    /// microseconds, `render_ops` the render operations it applied,
    /// `render_uploads` those that uploaded a mesh and `time_render_uploads`
    /// their time; `resident_mesh_bytes` is the capacity the meshes of the
    /// resident blocks reserve and `retained_mesh_bytes` the capacity the pool
    /// of mesh buffers keeps for reuse, at most 8 MiB.
    /// `runner_parked_usec`, `runner_dispatch_usec` and `runner_task_usec`
    /// are the sums of the time the threads of the pool spent waiting for
    /// work, in the loop of a worker outside a task and inside the tasks, and
    /// `queue_max` the most tasks that waited at once in its queue since the
    /// update began;
    /// `plan_wait_count` is how many updates stood waiting for a plan they
    /// had just asked the planner thread for, their pool empty, see
    /// `set_idle_pool_plan_wait_usec`, `plan_wait_hits` how many of them got
    /// the plan within the wait, `plan_wait_usec_sum` the time they stood
    /// waiting and `plan_wait_usec_max` the longest of them, in microseconds;
    /// `publish_collider_usec`, `publish_free_usec` and `publish_array_usec`
    /// what the publication of the last update spent on colliders, on
    /// freeing what goes and on meshes.
    /// `stream_starved_updates` counts the updates that published no event
    /// of the stream while one waited behind the meshes edits asked for, and
    /// `longest_stream_starved_run` the most that came in a row: where edits
    /// fill the budget of time, the world around is not brought in while they
    /// keep coming. A terrain times its updates from the first read on, so
    /// that read gives zeroes for the times. A key the terrain does not
    /// measure is 0 and listed in `unmeasured`.
    #[func]
    fn get_statistics(&self) -> VarDictionary {
        self.update_timings.read();
        match self.core.as_ref() {
            Some(core) => crate::terrain::statistics_dictionary(
                core,
                &self.update_timings,
                self.publication_gate.stream_starvation(),
            ),
            None => VarDictionary::new(),
        }
    }

    /// Queue the current edits for persistence. The tracker covers only
    /// these edits. Use flush_pending_saves for a synchronous barrier.
    #[func]
    fn save_modified_blocks(&mut self) -> Gd<crate::engine::VoxelSaveCompletionTrackerGD> {
        let id = self.base().instance_id();
        let children = self.base().get_children();
        let smooth = self.surface_is_smooth();
        crate::terrain::save_tracker(self.core.as_mut(), id, children, smooth)
    }

    /// Persist dirty and retry-journaled terrain blocks without shutting down
    /// paging. Returns `false` before `_ready` or when any bounded save/stream
    /// flush attempt fails; failed payloads remain owned for a later retry.
    /// The meshes the workers finished by then are published by the updates
    /// after, as any other, not by the flush.
    #[func]
    fn flush_pending_saves(&mut self) -> bool {
        self.flush_saves_counted()
            .is_some_and(|outcome| outcome.succeeded)
    }

    /// The first ambiguous save or checkpoint, or an empty dictionary.
    #[func]
    fn get_indeterminate_persistence(&self) -> VarDictionary {
        crate::terrain::persistence_info(
            self.core.as_ref(),
            self.base().instance_id(),
            self.scene_generation,
        )
    }

    /// Resolve only after verifying the store. A stale ticket is rejected.
    #[func]
    fn resolve_indeterminate_persistence(&mut self, ticket: GString, decision: GString) -> bool {
        let owner = self.base().instance_id();
        crate::terrain::resolve_persistence(
            self.core.as_mut(),
            owner,
            self.scene_generation,
            ticket,
            decision,
        )
    }

    /// Stops paging and saves dirty blocks before removal. On failure the
    /// journal remains available to retry this call after fixing the stream.
    #[func]
    fn shutdown_and_flush(&mut self) -> bool {
        self.scene_generation = self.scene_generation.wrapping_add(1);
        // An unpublished snapshot has never accepted edits.
        self.full_load = None;
        let children = self.base().get_children();
        let smooth = self.surface_is_smooth();
        let succeeded = crate::terrain::shutdown_terrain_core(
            &mut self.core,
            "VoxelLodTerrain",
            children,
            smooth,
        );
        self.shutdown_pending = !succeeded;
        if succeeded {
            // This includes a successful manual retry while out of tree.
            self.base_mut().request_ready();
        }
        succeeded
    }

    /// The flush, with how many blocks it had to save. `None` when the
    /// terrain is not ready, so that it has nothing to save.
    fn flush_saves_counted(&mut self) -> Option<crate::terrain::SaveFlushOutcome> {
        let children = self.base().get_children();
        let smooth = self.surface_is_smooth();
        let instances =
            crate::terrain::update_child_instance_saves(self.core.as_mut()?, children, smooth);
        let data_block_size = self
            .core
            .as_ref()
            .map_or(0, |core| core.data().block_size() as i32);
        let mut events = Vec::new();
        let mut total_tasks = 0;
        let result: Result<bool, voxel_core::terrain::SaveFlushError> = {
            let core_slot = &mut self.core;
            let total_tasks = &mut total_tasks;
            let events = &mut events;
            crate::terrain::flush_core_if_ready(core_slot, |core| {
                let flush_result = core.flush_pending_saves();
                *total_tasks = core.explicit_flush_block_count();
                *events = crate::terrain::combine_flush_and_event_drain(flush_result, || {
                    core.try_drain_completed_tasks()
                })?;
                Ok(())
            })
        };
        // A flush is a barrier of the saves, not a way around the budget of
        // the publication. What it got the workers to finish passes at once
        // or joins the queue behind what waits there: the updates publish it
        // as they publish the rest, one to an update at the budget's pace,
        // and tell the scripts of each mesh as it comes. Its times are not
        // the statistics': it is not an update of the terrain.
        if result.is_ok() {
            self.take_reported(events, data_block_size, false, self.scene_generation);
        }
        let succeeded = match result {
            Ok(succeeded) => succeeded,
            Err(error) => {
                godot_error!("VoxelLodTerrain.flush_pending_saves failed: {error}");
                if let Some(core) = self.core.as_ref() {
                    crate::terrain::log_save_failures("VoxelLodTerrain flush retained save", core);
                }
                false
            }
        };
        Some(crate::terrain::SaveFlushOutcome {
            total_tasks: total_tasks + instances.total_tasks,
            succeeded: succeeded && instances.succeeded,
        })
    }

    /// The generator resource: a `VoxelGenerator` such as
    /// `VoxelGeneratorWaves`, `Flat`, `Noise` or `Graph`. Assign it before the
    /// terrain enters the tree; it is read when the terrain becomes ready.
    #[func]
    fn get_generator(&self) -> Option<Gd<Resource>> {
        self.generator_resource.clone()
    }

    #[func]
    fn set_generator(&mut self, value: Option<Gd<Resource>>) {
        if self.core.is_some() || self.full_load.is_some() {
            godot_error!(
                "VoxelLodTerrain.generator: the generator is resolved once in _ready; assign it before adding the terrain to the tree"
            );
            return;
        }
        if value
            .as_ref()
            .is_some_and(|resource| !crate::terrain::is_generator_resource(resource))
        {
            godot_error!("Unsupported voxel generator resource");
            return;
        }
        self.generator_resource = value;
    }

    /// The mesher resource: `VoxelMesherTransvoxel`, `VoxelMesherCubes` or
    /// `VoxelMesherBlocky`. Assign it before the terrain enters the tree.
    #[func]
    fn get_mesher(&self) -> Option<Gd<Resource>> {
        self.mesher_resource.clone()
    }

    #[func]
    fn set_mesher(&mut self, value: Option<Gd<Resource>>) {
        if self.core.is_some() || self.full_load.is_some() {
            godot_error!(
                "VoxelLodTerrain.mesher: the mesher is resolved once in _ready; assign it before adding the terrain to the tree"
            );
            return;
        }
        if value
            .as_ref()
            .is_some_and(|resource| !crate::terrain::is_mesher_resource(resource))
        {
            godot_error!("Unsupported voxel mesher resource");
            return;
        }
        self.mesher_resource = value;
    }

    /// A `VoxelFormat` giving the depth of each channel. Assign it before the
    /// terrain enters the tree. Without one the terrain uses a 32-bit SDF.
    #[func]
    fn get_format(&self) -> Option<Gd<Resource>> {
        self.format_resource.clone()
    }

    #[func]
    fn set_format(&mut self, value: Option<Gd<Resource>>) {
        if let Some(resource) = &value {
            if resource
                .clone()
                .try_cast::<crate::engine::VoxelFormatGD>()
                .is_err()
            {
                godot_error!("VoxelLodTerrain.format must be a VoxelFormat");
                return;
            }
        }
        if self.core.is_some() || self.full_load.is_some() {
            godot_error!(
                "VoxelLodTerrain.format: the format is resolved once in _ready; assign it before adding the terrain to the tree"
            );
            return;
        }
        self.format_resource = value;
    }

    #[func]
    pub(crate) fn get_stream(&self) -> Option<Gd<Resource>> {
        self.stream_resource.clone()
    }

    #[func]
    fn set_stream(&mut self, value: Option<Gd<Resource>>) {
        if self.core.is_some() || self.full_load.is_some() {
            godot_error!("VoxelLodTerrain.stream must be assigned before entering the tree");
            return;
        }
        if value
            .as_ref()
            .is_some_and(|resource| !crate::streams::is_supported_stream(resource))
        {
            godot_error!("Unsupported voxel stream resource");
            return;
        }
        self.stream_resource = value;
    }

    /// Number of LOD levels.
    #[func]
    fn get_lod_count(&self) -> i32 {
        self.lod_count_value
    }

    /// Set the LOD level count (1..=23). Must be called before `_ready`; the
    /// core is constructed with the chosen LOD count and cannot be resized
    /// afterwards.
    #[func]
    fn set_lod_count(&mut self, count: i32) {
        if self.core.is_some() || self.full_load.is_some() {
            godot_error!(
                "VoxelLodTerrain.set_lod_count: cannot change LOD count after _ready (core already constructed)"
            );
            return;
        }
        match resolve_lod_count_u8(count) {
            Ok(levels) => self.lod_count_value = i32::from(levels),
            Err(error) => godot_error!("VoxelLodTerrain.set_lod_count: {error}"),
        }
    }

    /// LOD split distance (voxels).
    #[func]
    fn get_lod_distance(&self) -> f32 {
        self.lod_distance_value
    }

    #[func]
    fn set_lod_distance(&mut self, distance: f32) {
        if validate_finite_nonnegative_float(distance).is_err() {
            godot_error!(
                "VoxelLodTerrain.set_lod_distance: distance must be finite and non-negative"
            );
            return;
        }
        let old = std::mem::replace(&mut self.lod_distance_value, distance);
        if !self.apply_live_clipbox_distances() {
            self.lod_distance_value = old;
        }
    }

    /// Material override applied to all terrain mesh blocks.
    #[func]
    fn get_material_override(&self) -> Variant {
        match &self.material_override {
            Some(m) => m.to_variant(),
            None => Variant::nil(),
        }
    }

    #[func]
    fn set_material_override(&mut self, value: Gd<Material>) {
        self.material_override = Some(value);
    }

    /// Whether to generate trimesh collision for terrain blocks.
    #[func]
    fn get_generate_collision(&self) -> bool {
        self.generate_collision
    }

    #[func]
    fn set_generate_collision(&mut self, enabled: bool) {
        self.generate_collision = enabled;
        self.refresh_collision_bodies();
    }

    // -----------------------------------------------------------------
    // Pinned VoxelLodTerrain enum constants (see upstream
    // VoxelLodTerrain.xml).
    // -----------------------------------------------------------------

    /// ProcessCallback: run main-thread update from `_process`.
    #[constant]
    const PROCESS_CALLBACK_IDLE: i64 = 0;
    /// ProcessCallback: run main-thread update from `_physics_process`.
    #[constant]
    const PROCESS_CALLBACK_PHYSICS: i64 = 1;
    /// ProcessCallback: do not run the main-thread update.
    #[constant]
    const PROCESS_CALLBACK_DISABLED: i64 = 2;

    /// DebugDrawFlag: draw octree nodes.
    #[constant]
    const DEBUG_DRAW_OCTREE_NODES: i64 = 0;
    /// DebugDrawFlag: draw octree bounds.
    #[constant]
    const DEBUG_DRAW_OCTREE_BOUNDS: i64 = 1;
    /// DebugDrawFlag: draw mesh update activity.
    #[constant]
    const DEBUG_DRAW_MESH_UPDATES: i64 = 2;
    /// DebugDrawFlag: draw edit boxes.
    #[constant]
    const DEBUG_DRAW_EDIT_BOXES: i64 = 3;
    /// DebugDrawFlag: draw the streamed volume's bounds.
    #[constant]
    const DEBUG_DRAW_VOLUME_BOUNDS: i64 = 4;
    /// DebugDrawFlag: draw edited blocks.
    #[constant]
    const DEBUG_DRAW_EDITED_BLOCKS: i64 = 5;
    /// DebugDrawFlag: draw modifier bounds.
    #[constant]
    const DEBUG_DRAW_MODIFIER_BOUNDS: i64 = 6;
    /// DebugDrawFlag: draw active mesh blocks.
    #[constant]
    const DEBUG_DRAW_ACTIVE_MESH_BLOCKS: i64 = 7;
    /// DebugDrawFlag: draw per-viewer clipboxes.
    #[constant]
    const DEBUG_DRAW_VIEWER_CLIPBOXES: i64 = 8;
    /// DebugDrawFlag: draw loaded visual+collision blocks.
    #[constant]
    const DEBUG_DRAW_LOADED_VISUAL_AND_COLLISION_BLOCKS: i64 = 9;
    /// DebugDrawFlag: draw active visual+collision blocks.
    #[constant]
    const DEBUG_DRAW_ACTIVE_VISUAL_AND_COLLISION_BLOCKS: i64 = 10;
    /// DebugDrawFlag: a box per voxel that has metadata.
    #[constant]
    const DEBUG_DRAW_VOXEL_METADATA: i64 = 11;
    /// DebugDrawFlag: sentinel count of debug draw flags.
    #[constant]
    const DEBUG_DRAW_FLAGS_COUNT: i64 = 12;

    /// With `convert_to_nodes`: also what a child `VoxelInstancer` shows.
    /// Upstream binds these on `VoxelNode`, which this class cannot inherit.
    #[constant]
    const NODE_CONVERSION_INCLUDE_INSTANCER: i64 =
        crate::terrain::NODE_CONVERSION_INCLUDE_INSTANCER;
    /// With `convert_to_nodes`: also the blocks that are invisible.
    #[constant]
    const NODE_CONVERSION_INCLUDE_INVISIBLE_BLOCKS: i64 =
        crate::terrain::NODE_CONVERSION_INCLUDE_INVISIBLE_BLOCKS;
    /// With `convert_to_nodes`: also the material of the blocks.
    #[constant]
    const NODE_CONVERSION_INCLUDE_MATERIAL_OVERRIDES: i64 =
        crate::terrain::NODE_CONVERSION_INCLUDE_MATERIAL_OVERRIDES;

    /// StreamingSystem: legacy octree streaming (single viewer).
    #[constant]
    const STREAMING_SYSTEM_LEGACY_OCTREE: i64 = 0;
    /// StreamingSystem: clipbox streaming (multi-viewer).
    #[constant]
    const STREAMING_SYSTEM_CLIPBOX: i64 = 1;

    // -----------------------------------------------------------------
    // Pinned VoxelLodTerrain methods (the canonical GDScript surface).
    // -----------------------------------------------------------------

    /// Returns the data block size in voxels (the side of one data block).
    #[func]
    fn get_data_block_size(&self) -> i32 {
        voxel_core::storage::voxel_data_map::VoxelDataMap::BLOCK_SIZE as i32
    }

    /// How many voxel data chunks are currently loaded, over every LOD.
    #[func]
    fn debug_get_data_block_count(&self) -> i32 {
        let Some(core) = self.core.as_ref() else {
            return 0;
        };
        i32::try_from(core.data_block_count()).unwrap_or(i32::MAX)
    }

    /// Requested octree nodes, or resident mesh blocks in clipbox mode.
    #[func]
    fn get_octree_node_count(&self) -> i32 {
        let Some(core) = self.core.as_ref() else {
            return 0;
        };
        i32::try_from(core.mesh_node_count()).unwrap_or(i32::MAX)
    }

    /// Gets how many meshes the terrain currently has (alias of
    /// `get_mesh_block_count`).
    #[func]
    fn debug_get_mesh_block_count(&self) -> i32 {
        self.get_mesh_block_count()
    }

    /// Converts a voxel position into a data block position for a specific LOD
    /// index. Uses floor division so negative positions map to the block that
    /// geometrically contains them.
    #[func]
    fn voxel_to_data_block_position(&self, voxel_position: Vector3, lod_index: i32) -> Vector3i {
        voxel_to_lod_block(voxel_position, lod_index, self.get_data_block_size())
    }

    /// Converts a voxel position into a mesh block position for a specific LOD
    /// index.
    #[func]
    fn voxel_to_mesh_block_position(&self, voxel_position: Vector3, lod_index: i32) -> Vector3i {
        voxel_to_lod_block(voxel_position, lod_index, self.mesh_block_size_value)
    }

    /// Debug information about the data chunk at `block_pos` (in blocks of
    /// `lod`, rounded down): `loading_state` is 2 when it is loaded, else 0.
    #[func]
    fn debug_get_data_block_info(&self, block_pos: Vector3, lod: i32) -> VarDictionary {
        let Some(core) = self.core.as_ref() else {
            return VarDictionary::new();
        };
        let Some(lod_index) = usize::try_from(lod)
            .ok()
            .filter(|lod| *lod < core.data().lod_count())
        else {
            return VarDictionary::new();
        };
        crate::terrain::cells_from(block_pos).map_or_else(VarDictionary::new, |position| {
            crate::terrain::data_block_info_dictionary(core, position, lod_index)
        })
    }

    /// Debug information about the mesh chunk at `block_pos` (in blocks of
    /// `lod`, rounded down), including the stored and current transition masks.
    #[func]
    fn debug_get_mesh_block_info(&self, block_pos: Vector3, lod: i32) -> VarDictionary {
        let Some(core) = self.core.as_ref() else {
            return VarDictionary::new();
        };
        let Some(lod_index) = usize::try_from(lod)
            .ok()
            .filter(|lod| *lod < core.data().lod_count())
        else {
            return VarDictionary::new();
        };
        crate::terrain::cells_from(block_pos).map_or_else(VarDictionary::new, |position| {
            crate::terrain::mesh_block_info_dictionary(
                core,
                &self.render_state,
                position,
                lod_index,
            )
        })
    }

    /// Resident mesh-block leaves of the clipbox planner. Each entry is a
    /// Dictionary `{position, lod, size, visual_active, collision_active}`.
    #[func]
    fn debug_get_octrees_detailed(&self) -> VarArray {
        let Some(core) = self.core.as_ref() else {
            return VarArray::new();
        };
        if core.uses_octrees() {
            fn pack(node: voxel_core::terrain::voxel_terrain_core::OctreeDebugNode) -> VarArray {
                let mut out = VarArray::new();
                out.push(&i32::from(node.state).to_variant());
                let children = node.children.map(|children| {
                    let mut data = VarArray::new();
                    for child in *children {
                        data.push(&pack(child).to_variant());
                    }
                    data.to_variant()
                });
                out.push(&children.unwrap_or_else(Variant::nil));
                out
            }
            let mut forest = VarArray::new();
            for (p, root) in core.debug_octrees() {
                forest.push(&Vector3i::new(p.x, p.y, p.z).to_variant());
                forest.push(&pack(root).to_variant());
            }
            return forest;
        }
        let snapshot = core.debug_snapshot();
        let mut out = VarArray::new();
        for block in snapshot.mesh_blocks {
            let mut dict = VarDictionary::new();
            dict.set(
                "position",
                Vector3i::new(block.position.x, block.position.y, block.position.z),
            );
            dict.set("lod", i32::from(block.lod));
            dict.set(
                "size",
                snapshot
                    .mesh_block_size
                    .checked_shl(u32::from(block.lod))
                    .unwrap_or(i32::MAX),
            );
            dict.set("visual_active", block.visual_active);
            dict.set("collision_active", block.collision_active);
            out.push(&dict.to_variant());
        }
        out
    }

    /// One LA8 image per LOD: the SDF sliced along Y through `center`, over
    /// `extents.x` by `extents.z` voxels around it (at most 64 per side).
    /// Luminance is `0.5 + sdf / 2`, so the surface reads mid-gray; voxels of
    /// unloaded blocks are transparent.
    #[func]
    fn debug_print_sdf_top_down(&self, center: Vector3i, extents: Vector3i) -> VarArray {
        let Some(core) = self.core.as_ref() else {
            return VarArray::new();
        };
        crate::terrain::sdf_top_down_images(
            core,
            voxel_core::math::Vector3i::new(center.x, center.y, center.z),
            voxel_core::math::Vector3i::new(extents.x, extents.y, extents.z),
        )
    }

    /// The meshed chunks of every LOD met first along the world-space ray
    /// from `origin` towards `dir`: `[{ "position": Vector3i, "lod": int }]`.
    #[func]
    fn debug_raycast_mesh_block(&self, origin: Vector3, dir: Vector3) -> VarArray {
        let Some(core) = self.core.as_ref() else {
            return VarArray::new();
        };
        let world_to_local = self.base().get_global_transform().affine_inverse();
        crate::terrain::raycast_mesh_blocks(
            core,
            core.mesh_block_size().trailing_zeros() as u8,
            world_to_local * origin,
            world_to_local.basis * dir,
        )
    }

    /// This terrain as plain nodes, under the method upstream `VoxelNode`
    /// gives it: a `Node3D` with the name and transform of this node, a child
    /// `LOD{i}` per level holding a `MeshInstance3D` per visible mesh block,
    /// named `Block_{x}_{y}_{z}_LOD{i}`, with its mesh, its transform and the
    /// look of the terrain. The flags `NODE_CONVERSION_INCLUDE_*` bring the
    /// invisible blocks, the material and what a child `VoxelInstancer` shows.
    /// The nodes are in no tree: the caller owns them.
    #[func]
    fn convert_to_nodes(&self, flags: i64) -> Option<Gd<Node3D>> {
        let mut root = Node3D::new_alloc();
        root.set_name(&self.base().get_name());
        root.set_transform(self.base().get_transform());
        let look = self.look();
        let material = crate::terrain::converted_material(self.material_override.as_ref(), flags);
        let lod_count = 1 + self
            .mesh_instances
            .keys()
            .map(|id| usize::from(id.lod_index))
            .max()
            .unwrap_or(0);
        let mut blocks: Vec<_> = self.mesh_instances.iter().collect();
        blocks.sort_unstable_by_key(|(id, _)| {
            (
                id.lod_index,
                id.position_in_blocks.x,
                id.position_in_blocks.y,
                id.position_in_blocks.z,
            )
        });
        let mut lod_nodes: Vec<Option<Gd<Node3D>>> = (0..lod_count).map(|_| None).collect();
        for (id, rendered) in blocks {
            let p = id.position_in_blocks;
            let name = format!("Block_{}_{}_{}_LOD{}", p.x, p.y, p.z, id.lod_index);
            let Some(converted) = crate::terrain::converted_block(
                &rendered.instance,
                &name,
                look,
                material.as_ref(),
                flags,
            ) else {
                // A block held for its collision alone shows nothing.
                continue;
            };
            let lod_node = lod_nodes[usize::from(id.lod_index)].get_or_insert_with(|| {
                let mut node = Node3D::new_alloc();
                node.set_name(&format!("LOD{}", id.lod_index));
                node
            });
            lod_node.add_child(&converted);
        }
        for lod_node in lod_nodes.into_iter().flatten() {
            root.add_child(&lod_node);
        }
        if crate::terrain::conversion_has(flags, Self::NODE_CONVERSION_INCLUDE_INSTANCER) {
            crate::terrain::add_instancer_nodes(&self.to_gd().upcast::<Node>(), &mut root);
        }
        Some(root)
    }

    /// Save what the terrain shows as a scene, at `path`: every block of
    /// every level, visible or not, as [`Self::convert_to_nodes`] builds them.
    /// With `include_instancer`, what a child `VoxelInstancer` shows is saved
    /// too. Returns `OK` when saved, an `Error` otherwise.
    #[func]
    fn debug_dump_as_scene(&self, path: GString, include_instancer: bool) -> i32 {
        if path.is_empty() {
            godot_error!("VoxelLodTerrain.debug_dump_as_scene: a file path is required");
            return godot::global::Error::ERR_INVALID_PARAMETER.ord();
        }
        // Everything the terrain holds, visible or not.
        let flags = Self::NODE_CONVERSION_INCLUDE_INVISIBLE_BLOCKS
            | if include_instancer {
                Self::NODE_CONVERSION_INCLUDE_INSTANCER
            } else {
                0
            };
        let Some(root) = self.convert_to_nodes(flags) else {
            return godot::global::Error::ERR_BUG.ord();
        };
        crate::debug_draw::save_scene_tree(root.upcast::<Node>(), &path).ord()
    }

    /// How far in data blocks, on each side of a viewer, the terrain may load
    /// its finest blocks: half the width of that box. `0` before `_ready`.
    #[func]
    fn get_data_block_region_extent(&self) -> i32 {
        let Some(core) = self.core.as_ref() else {
            return 0;
        };
        let Some(settings) = core.variable_lod_settings() else {
            return 0;
        };
        if core.uses_octrees() {
            let distance = i64::from(settings.lod0_distance_voxels);
            let block = i64::from(settings.data_block_size);
            return (2 * ((distance + block - 1) / block) + 2) as i32;
        }
        let bounds = core.data().bounds();
        // A viewer the bounds do not hold back, as far as it can see.
        let center = bounds.position + bounds.size / 2;
        match voxel_core::terrain::lod_clipbox::compute_lod_clipboxes(
            center,
            voxel_core::math::Vector3i::splat(i32::MAX / 8),
            bounds,
            settings,
        ) {
            Ok(boxes) => boxes
                .data_load
                .first()
                .map_or(0, |area| area.size.x.max(area.size.y).max(area.size.z) / 2),
            Err(_) => 0,
        }
    }

    /// The generator the normalmaps are made with instead of the terrain's
    /// own, or null.
    #[func]
    fn get_normalmap_generator_override(&self) -> Option<Gd<Resource>> {
        self.normalmap_generator_override_resource.clone()
    }

    /// The generator the normalmaps are made with instead of the terrain's
    /// own. It must be one of the generators a terrain takes; a null clears
    /// it. The port makes no normalmaps yet, so it keeps the generator
    /// without using it.
    #[func]
    fn set_normalmap_generator_override(&mut self, generator_override: Option<Gd<Resource>>) {
        if let Some(generator) = &generator_override {
            if !crate::terrain::is_generator_resource(generator) {
                godot_error!(
                    "VoxelLodTerrain.normalmap_generator_override: the resource must be a generator"
                );
                return;
            }
        }
        self.normalmap_generator_override_resource = generator_override;
    }

    /// Returns the LOD index from which normalmaps begin.
    #[func]
    fn get_normalmap_generator_override_begin_lod_index(&self) -> i32 {
        self.normalmap_generator_override_begin_lod_index_value
    }

    /// Sets the LOD index from which normalmaps begin.
    #[func]
    fn set_normalmap_generator_override_begin_lod_index(&mut self, lod_index: i32) {
        self.normalmap_generator_override_begin_lod_index_value = lod_index.max(0);
    }

    /// Gets which process callback runs the main-thread update.
    #[func]
    fn get_process_callback(&self) -> i64 {
        i64::from(self.process_callback_value.clamp(0, 2))
    }

    /// Sets which callback runs the terrain's update on the main thread:
    /// idle, physics, or none.
    #[func]
    fn set_process_callback(&mut self, mode: i64) {
        self.process_callback_value = i32::try_from(mode).unwrap_or(0).clamp(0, 2);
        self.apply_process_callback();
    }

    pub(crate) fn has_active_paging_callback(&self) -> bool {
        match i64::from(self.process_callback_value) {
            Self::PROCESS_CALLBACK_IDLE => self.base().is_processing(),
            Self::PROCESS_CALLBACK_PHYSICS => self.base().is_physics_processing(),
            _ => false,
        }
    }

    /// Tell Godot which of the two callbacks this node answers.
    fn apply_process_callback(&mut self) {
        let callback = self.process_callback_value;
        self.base_mut()
            .set_process(callback == Self::PROCESS_CALLBACK_IDLE as i32);
        self.base_mut()
            .set_physics_process(callback == Self::PROCESS_CALLBACK_PHYSICS as i32);
    }

    /// Returns a `VoxelToolLodTerrain` bound to this node, for voxel queries
    /// and edits in its voxel space.
    #[func]
    fn get_voxel_tool(&self) -> Option<Gd<crate::voxel_tool::VoxelToolLodTerrainGD>> {
        Some(crate::voxel_tool::VoxelToolLodTerrainGD::new_for_terrain(
            self.to_gd(),
        ))
    }

    /// Whether meshing has processed every mesh block of `lod_index` meeting
    /// `area_in_voxels`, mesh or not: `false` means it is unknown whether
    /// there should be a mesh. An empty area is meshed.
    #[func]
    fn is_area_meshed(&self, area_in_voxels: Aabb, lod_index: i32) -> bool {
        let Some(core) = self.core.as_ref() else {
            return false;
        };
        let Some(lod_index) = usize::try_from(lod_index)
            .ok()
            .filter(|lod| *lod < core.data().lod_count())
        else {
            return false;
        };
        let (Some(minimum), Some(maximum)) = (
            crate::terrain::cells_from(area_in_voxels.position),
            crate::terrain::cells_until(area_in_voxels.position, area_in_voxels.size),
        ) else {
            return false;
        };
        let shift = core.mesh_block_size().trailing_zeros() + lod_index as u32;
        if shift >= 31 {
            return false;
        }
        let mesh_blocks = core.mesh_blocks_at_lod(lod_index as u8);
        crate::terrain::cells_are_meshed(minimum, maximum, 1 << shift, |cell| {
            mesh_blocks.get(&cell).is_some_and(|entry| entry.is_loaded)
        })
    }

    // -----------------------------------------------------------------
    // Pinned VoxelLodTerrain properties (transactional get/set pairs).
    // -----------------------------------------------------------------

    /// Compatibility plural alias of `get_generate_collision`. Upstream's
    /// property is `generate_collisions`.
    #[func]
    fn get_generate_collisions(&self) -> bool {
        self.generate_collision
    }

    /// Compatibility plural alias of `set_generate_collision`. Upstream's
    /// property is `generate_collisions`.
    #[func]
    fn set_generate_collisions(&mut self, enabled: bool) {
        self.generate_collision = enabled;
        self.refresh_collision_bodies();
    }

    /// Mesh block size in voxels (read-only). Matches the core's data block
    /// size when one exists, otherwise the inspector default of 16.
    #[func]
    pub(crate) fn get_mesh_block_size(&self) -> i32 {
        self.mesh_block_size_value
    }

    #[func]
    fn set_mesh_block_size(&mut self, size: i32) {
        let size = crate::terrain::normalized_mesh_block_size(size);
        if self.mesh_block_size_value == size {
            return;
        }
        if self.core.is_some() {
            let children = self.base().get_children();
            let smooth = crate::terrain::surface_is_smooth(self.mesher_resource.as_ref());
            let settings = self.collision_policy().settings;
            if let Some(core) = &mut self.core {
                if !crate::terrain::change_mesh_grid(core, size, children, smooth) {
                    return;
                }
            }
            if self.lod_fade_duration_value > 0.0 {
                self.lod_fades.clear(&mut self.mesh_instances);
            }
            self.deferred_collision_updates.clear();
            self.debug_mesh_update_items.clear();
            crate::terrain::clear_render_grid(
                &mut self.mesh_instances,
                &mut self.render_state,
                settings,
            );
            // The meshes that waited were made for the grid that is gone.
            self.publication_gate.clear();
            self.scene_generation = self.scene_generation.wrapping_add(1);
            self.mesh_revision = self.mesh_revision.wrapping_add(1);
        }
        self.mesh_block_size_value = size;
    }

    /// Distance (voxels) controlling the size of each LOD above LOD 0.
    #[func]
    fn get_secondary_lod_distance(&self) -> f32 {
        self.secondary_lod_distance_value
    }

    #[func]
    fn set_secondary_lod_distance(&mut self, distance: f32) {
        if validate_finite_nonnegative_float(distance).is_err() {
            godot_error!(
                "VoxelLodTerrain.set_secondary_lod_distance: distance must be finite and non-negative"
            );
            return;
        }
        let old = std::mem::replace(&mut self.secondary_lod_distance_value, distance);
        if !self.apply_live_clipbox_distances() {
            self.secondary_lod_distance_value = old;
        }
    }

    /// LOD fade duration (seconds). 0 disables fading.
    #[func]
    fn get_lod_fade_duration(&self) -> f32 {
        self.lod_fade_duration_value
    }

    #[func]
    fn set_lod_fade_duration(&mut self, duration: f32) {
        if !duration.is_finite() {
            godot_error!("VoxelLodTerrain.set_lod_fade_duration: duration must be finite");
            return;
        }
        let duration = duration.clamp(0.0, 1.0);
        if duration == 0.0 && self.lod_fade_duration_value > 0.0 {
            self.lod_fades.clear(&mut self.mesh_instances);
        }
        self.lod_fade_duration_value = duration;
    }

    /// Maximum view distance (voxels).
    #[func]
    fn get_view_distance(&self) -> i32 {
        self.view_distance_value
    }

    #[func]
    fn set_view_distance(&mut self, distance: i32) {
        let distance = distance.max(0);
        if self.apply_streaming_system(self.streaming_system_value, distance) {
            self.view_distance_value = distance;
        }
    }

    /// Material used for the surface (alias of `material_override`).
    #[func]
    fn get_material(&self) -> Option<Gd<Material>> {
        self.material_override.clone()
    }

    #[func]
    fn set_material(&mut self, value: Option<Gd<Material>>) {
        self.material_override = value;
    }

    /// Physics collision layer applied to every block `StaticBody3D`.
    #[func]
    fn get_collision_layer(&self) -> i32 {
        self.collision_layer_value
    }

    #[func]
    fn set_collision_layer(&mut self, layer: i32) {
        self.collision_layer_value = layer;
        self.refresh_collision_bodies();
    }

    /// Physics collision mask applied to every block `StaticBody3D`.
    #[func]
    fn get_collision_mask(&self) -> i32 {
        self.collision_mask_value
    }

    #[func]
    fn set_collision_mask(&mut self, mask: i32) {
        self.collision_mask_value = mask;
        self.refresh_collision_bodies();
    }

    /// Collision shape margin applied to every block collider.
    #[func]
    fn get_collision_margin(&self) -> f32 {
        self.collision_margin_value
    }

    #[func]
    fn set_collision_margin(&mut self, margin: f32) {
        if margin.is_finite() && margin >= 0.0 {
            self.collision_margin_value = margin;
        } else {
            godot_error!(
                "VoxelLodTerrain.set_collision_margin: margin must be non-negative and finite"
            );
        }
        self.refresh_collision_bodies();
    }

    /// How many LOD levels generate colliders (0 = all LODs).
    #[func]
    fn get_collision_lod_count(&self) -> i32 {
        self.collision_lod_count_value
    }

    /// How many levels of detail have collision, from LOD 0 up. `0` for
    /// every level. A level past the count gets no collider when its blocks
    /// are next meshed, and the colliders it already has are turned off at
    /// once.
    #[func]
    fn set_collision_lod_count(&mut self, count: i32) {
        self.collision_lod_count_value = count.max(0);
        self.refresh_collision_bodies();
    }

    /// How long to wait before updating colliders after an edit (ms).
    #[func]
    fn get_collision_update_delay(&self) -> i32 {
        self.collision_update_delay_value
    }

    #[func]
    fn set_collision_update_delay(&mut self, delay: i32) {
        self.collision_update_delay_value = delay.clamp(0, 4000);
    }

    /// Whether generated voxel data is kept around viewers. Upstream at the
    /// pinned commit only stores it too: nothing reads the setting there.
    #[func]
    fn get_cache_generated_blocks(&self) -> bool {
        self.cache_generated_blocks_value
    }

    #[func]
    fn set_cache_generated_blocks(&mut self, enabled: bool) {
        self.cache_generated_blocks_value = enabled;
    }

    /// Full load holds stored and edited blocks independently of viewers.
    #[func]
    fn is_full_load_mode_enabled(&self) -> bool {
        self.full_load_mode_enabled_value
    }

    #[func]
    fn set_full_load_mode_enabled(&mut self, enabled: bool) {
        if self.core.is_some() || self.full_load.is_some() {
            if enabled != self.full_load_mode_enabled_value {
                godot_error!(
                    "VoxelLodTerrain.full_load_mode_enabled must be set before entering the scene tree"
                );
            }
            return;
        }
        self.full_load_mode_enabled_value = enabled;
    }

    /// Prepare clipbox and coverage changes off the main thread for multiple LODs.
    #[func]
    fn is_threaded_update_enabled(&self) -> bool {
        self.threaded_update_enabled_value
    }

    #[func]
    fn set_threaded_update_enabled(&mut self, enabled: bool) {
        if let Some(core) = &mut self.core {
            if let Err(error) = core.set_threaded_update_enabled(enabled) {
                godot_error!("VoxelLodTerrain: could not start the LOD planner: {error}");
                return;
            }
        }
        self.threaded_update_enabled_value = enabled;
    }

    /// Optional per-tick limit for expensive uploads and collider builds.
    #[func]
    fn set_mesh_upload_budget(&mut self, uploads: u32) {
        self.mesh_upload_budget = uploads;
        if let Some(core) = &mut self.core {
            core.set_mesh_upload_budget(uploads as usize);
        }
    }

    #[func]
    fn get_mesh_upload_budget(&self) -> u32 {
        self.mesh_upload_budget
    }

    /// How long an update may spend publishing mesh events, in microseconds.
    /// Zero is no limit. One event comes in an update whatever it costs.
    #[func]
    fn get_mesh_upload_time_budget_usec(&self) -> i64 {
        self.mesh_upload_time_budget_usec_value
    }

    /// Sets how long an update may spend publishing mesh events, in
    /// microseconds. An update gives out the mesh events the workers finished
    /// until the time is spent; what is left comes in the next update, the
    /// oldest first. One event always comes, whatever it costs, and data
    /// blocks and topology are never held back. A flush of the saves adds
    /// what it got to the queue and publishes none of it. Zero is no limit,
    /// the default.
    #[func]
    fn set_mesh_upload_time_budget_usec(&mut self, microseconds: i64) {
        self.mesh_upload_time_budget_usec_value = microseconds.max(0);
    }

    /// Whether the terrain keeps the geometry of the meshes of its resident
    /// blocks. On by default. Off, a block keeps its mesh without its arrays
    /// once Godot took them, and is meshed again when it needs a feature
    /// again that it stopped needing.
    #[func]
    fn get_retain_mesh_geometry(&self) -> bool {
        self.retain_mesh_geometry_value
    }

    #[func]
    fn set_retain_mesh_geometry(&mut self, retain: bool) {
        self.retain_mesh_geometry_value = retain;
        if let Some(core) = self.core.as_mut() {
            core.set_retain_mesh_geometry(retain);
        }
    }

    /// How long an update waits for the plan it has just asked the terrain's
    /// planner thread for when the pool has nothing queued or running, in
    /// microseconds. Zero, the default: the plan is committed by the next
    /// update. The port's own.
    #[func]
    fn get_idle_pool_plan_wait_usec(&self) -> i64 {
        i64::try_from(self.idle_pool_plan_wait_usec_value).unwrap_or(i64::MAX)
    }

    /// Sets how long an update waits, in microseconds, for the plan it has
    /// just asked the terrain's planner thread for when the pool has nothing
    /// queued or running. The plan is then committed, and the loads and the
    /// meshes it asks for given out, in the same update instead of the next:
    /// at an arrival and a teleport the terrain begins a frame sooner. A
    /// busy pool, a plan asked for by an earlier update and a paused or a
    /// shutting-down terrain are as without it. Zero, the default, waits
    /// never. It changes nothing while `threaded_update_enabled` is off, the
    /// plan being made on the main thread then.
    ///
    /// The price is the main thread's. A moving viewer asks for a plan in
    /// every update, so in a flight the wait is taken nearly every frame, and
    /// a plan is asked for in every update where without the wait it is in
    /// every other. A planner that does not answer within the wait costs the
    /// whole of it and gains nothing. With 4000, the value measured on K
    /// (`VoxelTerrainCore::IDLE_POOL_PLAN_WAIT_USEC` of the core), headless:
    /// 0.5–1.8 ms a frame of a flight on average, 6.7–6.9 % of the run, the
    /// worst frame of a fast step of the ladder at 47 ms against 31–41, and
    /// one of the three waits of the teleport a miss in every run. Nothing
    /// is measured with a render on the main thread, nor on a slower core,
    /// where a plan costs more than the wait. On K the plan made on the main
    /// thread, `threaded_update_enabled` off, gave the same time to calm at
    /// the arrival and the teleport: with the pool empty the wait is that
    /// same work on another thread, waited for, with the misses on top.
    /// `plan_wait_count`, `plan_wait_hits`, `plan_wait_usec_sum` and
    /// `plan_wait_usec_max` of `get_statistics` say what it cost a terrain.
    /// A negative value is 0. The port's own.
    #[func]
    fn set_idle_pool_plan_wait_usec(&mut self, microseconds: i64) {
        self.idle_pool_plan_wait_usec_value = u64::try_from(microseconds).unwrap_or(0);
        if let Some(core) = self.core.as_mut() {
            core.set_idle_pool_plan_wait_usec(self.idle_pool_plan_wait_usec_value);
        }
    }

    /// The budget of time as the gate takes it: `None` when there is none.
    fn mesh_upload_time_budget(&self) -> Option<Duration> {
        u64::try_from(self.mesh_upload_time_budget_usec_value)
            .ok()
            .filter(|microseconds| *microseconds > 0)
            .map(Duration::from_micros)
    }

    /// Whether blocks are generated on the GPU. The GPU path is deferred,
    /// so this stays off.
    #[func]
    fn get_generator_use_gpu(&self) -> bool {
        self.use_gpu_generation_value
    }

    #[func]
    fn set_generator_use_gpu(&mut self, enabled: bool) {
        if enabled {
            godot_error!(
                "VoxelLodTerrain.set_generator_use_gpu: GPU generation is deferred in this port; it stays off"
            );
            return;
        }
        self.use_gpu_generation_value = false;
    }

    /// Use multi-viewer clipboxes or the legacy single-viewer octree.
    #[func]
    fn get_streaming_system(&self) -> i32 {
        self.streaming_system_value
    }

    #[func]
    fn set_streaming_system(&mut self, system: i32) {
        if i64::from(system) != Self::STREAMING_SYSTEM_CLIPBOX
            && i64::from(system) != Self::STREAMING_SYSTEM_LEGACY_OCTREE
        {
            godot_error!("VoxelLodTerrain: unknown streaming system {system}");
            return;
        }
        if self.apply_streaming_system(system, self.view_distance_value) {
            self.streaming_system_value = system;
        }
    }

    fn apply_streaming_system(&mut self, system: i32, distance: i32) -> bool {
        if let Some(core) = &mut self.core {
            let legacy = system == Self::STREAMING_SYSTEM_LEGACY_OCTREE as i32;
            if let Err(error) = core.try_set_octree_view_distance(legacy.then_some(distance)) {
                godot_error!("VoxelLodTerrain: streaming configuration rejected: {error:?}");
                return false;
            }
        }
        true
    }

    /// Whether distant normalmap generation is enabled. Stubbed: stored
    /// faithfully.
    #[func]
    fn is_normalmap_enabled(&self) -> bool {
        self.normalmap_enabled_value
    }

    #[func]
    fn set_normalmap_enabled(&mut self, enabled: bool) {
        if enabled {
            godot_error!(
                "VoxelLodTerrain.normalmap_enabled: detail rendering (normalmap baking pipeline) is deferred in this build; the value is stored faithfully"
            );
        }
        self.normalmap_enabled_value = enabled;
    }

    /// LOD index from which normalmaps begin.
    #[func]
    fn get_normalmap_begin_lod_index(&self) -> i32 {
        self.normalmap_begin_lod_index_value
    }

    #[func]
    fn set_normalmap_begin_lod_index(&mut self, index: i32) {
        self.normalmap_begin_lod_index_value = index.max(0);
    }

    /// Maximum deviation (degrees) beyond which a normalmap is generated.
    #[func]
    fn get_normalmap_max_deviation_degrees(&self) -> i32 {
        self.normalmap_max_deviation_degrees_value
    }

    #[func]
    fn set_normalmap_max_deviation_degrees(&mut self, degrees: i32) {
        self.normalmap_max_deviation_degrees_value = degrees.max(0);
    }

    /// Minimum resolution of tiles in distant normalmaps.
    #[func]
    fn get_normalmap_tile_resolution_min(&self) -> i32 {
        self.normalmap_tile_resolution_min_value
    }

    #[func]
    fn set_normalmap_tile_resolution_min(&mut self, resolution: i32) {
        self.normalmap_tile_resolution_min_value = resolution.max(1);
    }

    /// Maximum resolution of tiles in distant normalmaps.
    #[func]
    fn get_normalmap_tile_resolution_max(&self) -> i32 {
        self.normalmap_tile_resolution_max_value
    }

    #[func]
    fn set_normalmap_tile_resolution_max(&mut self, resolution: i32) {
        self.normalmap_tile_resolution_max_value = resolution.max(1);
    }

    /// Whether octahedral normalmap encoding is enabled. Stubbed: stored
    /// faithfully.
    #[func]
    fn get_octahedral_normal_encoding(&self) -> bool {
        self.normalmap_octahedral_encoding_enabled_value
    }

    #[func]
    fn set_octahedral_normal_encoding(&mut self, enabled: bool) {
        self.normalmap_octahedral_encoding_enabled_value = enabled;
    }

    /// Whether GPU normalmap generation is enabled. Stubbed: stored faithfully.
    #[func]
    fn get_normalmap_use_gpu(&self) -> bool {
        self.normalmap_use_gpu_value
    }

    #[func]
    fn set_normalmap_use_gpu(&mut self, enabled: bool) {
        if enabled {
            godot_error!(
                "VoxelLodTerrain.normalmap_use_gpu: GPU generation is deferred in this build; the value is stored faithfully"
            );
        }
        self.normalmap_use_gpu_value = enabled;
    }

    /// Master toggle for the wireframe debug overlay.
    #[func]
    fn debug_is_draw_enabled(&self) -> bool {
        self.debug_draw_enabled_value
    }

    #[func]
    fn debug_set_draw_enabled(&mut self, enabled: bool) {
        self.debug_draw_enabled_value = enabled;
        if enabled {
            self.refresh_debug_draw();
        } else {
            self.clear_debug_draw();
        }
    }

    /// Whether the terrain draws the shadow occluders of its blocks as plain
    /// meshes. Off, they cast shadows and show nothing else.
    #[func]
    fn debug_get_draw_shadow_occluders(&self) -> bool {
        self.debug_draw_shadow_occluders_value
    }

    #[func]
    fn debug_set_draw_shadow_occluders(&mut self, enabled: bool) {
        self.debug_draw_shadow_occluders_value = enabled;
        crate::terrain::apply_shadow_occluder_mode(&mut self.mesh_instances, enabled);
    }

    /// Toggles a `DebugDrawFlag` and refreshes the wireframe overlay.
    #[func]
    fn debug_set_draw_flag(&mut self, flag_index: i64, enabled: bool) {
        match flag_index {
            x if x == Self::DEBUG_DRAW_OCTREE_NODES => self.debug_draw_octree_nodes_value = enabled,
            x if x == Self::DEBUG_DRAW_OCTREE_BOUNDS => {
                self.debug_draw_octree_bounds_value = enabled;
            }
            x if x == Self::DEBUG_DRAW_MESH_UPDATES => {
                self.debug_draw_mesh_updates_value = enabled;
                self.debug_mesh_update_items.clear();
            }
            x if x == Self::DEBUG_DRAW_EDIT_BOXES => {
                self.debug_draw_edit_boxes_value = enabled;
                self.forget_lingered_edits();
            }
            x if x == Self::DEBUG_DRAW_VOLUME_BOUNDS => {
                self.debug_draw_volume_bounds_value = enabled;
            }
            x if x == Self::DEBUG_DRAW_EDITED_BLOCKS => {
                self.debug_draw_edited_blocks_value = enabled;
            }
            x if x == Self::DEBUG_DRAW_MODIFIER_BOUNDS => {
                self.debug_draw_modifier_bounds_value = enabled;
            }
            x if x == Self::DEBUG_DRAW_ACTIVE_MESH_BLOCKS => {
                self.debug_draw_active_mesh_blocks_value = enabled;
            }
            x if x == Self::DEBUG_DRAW_VIEWER_CLIPBOXES => {
                self.debug_draw_viewer_clipboxes_value = enabled;
            }
            x if x == Self::DEBUG_DRAW_LOADED_VISUAL_AND_COLLISION_BLOCKS => {
                self.debug_draw_loaded_visual_and_collision_blocks_value = enabled;
            }
            x if x == Self::DEBUG_DRAW_ACTIVE_VISUAL_AND_COLLISION_BLOCKS => {
                self.debug_draw_active_visual_and_collision_blocks_value = enabled;
            }
            x if x == Self::DEBUG_DRAW_VOXEL_METADATA => {
                self.debug_draw_voxel_metadata_value = enabled;
            }
            _ => {
                godot_error!(
                    "VoxelLodTerrain.debug_set_draw_flag: unknown flag index {flag_index}"
                );
                return;
            }
        }
        self.refresh_debug_draw();
    }

    /// Returns the current value of a `DebugDrawFlag`.
    /// Getter for the canonical `debug_draw_active_mesh_blocks` debug draw flag.
    #[func]
    fn get_debug_draw_active_mesh_blocks(&self) -> bool {
        self.debug_draw_active_mesh_blocks_value
    }

    #[func]
    fn set_debug_draw_active_mesh_blocks(&mut self, enabled: bool) {
        self.debug_draw_active_mesh_blocks_value = enabled;
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_active_visual_and_collision_blocks` debug draw flag.
    #[func]
    fn get_debug_draw_active_visual_and_collision_blocks(&self) -> bool {
        self.debug_draw_active_visual_and_collision_blocks_value
    }

    #[func]
    fn set_debug_draw_active_visual_and_collision_blocks(&mut self, enabled: bool) {
        self.debug_draw_active_visual_and_collision_blocks_value = enabled;
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_edit_boxes` debug draw flag.
    #[func]
    fn get_debug_draw_edit_boxes(&self) -> bool {
        self.debug_draw_edit_boxes_value
    }

    #[func]
    fn set_debug_draw_edit_boxes(&mut self, enabled: bool) {
        self.debug_draw_edit_boxes_value = enabled;
        self.forget_lingered_edits();
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_edited_blocks` debug draw flag.
    #[func]
    fn get_debug_draw_edited_blocks(&self) -> bool {
        self.debug_draw_edited_blocks_value
    }

    #[func]
    fn set_debug_draw_edited_blocks(&mut self, enabled: bool) {
        self.debug_draw_edited_blocks_value = enabled;
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_loaded_visual_and_collision_blocks` debug draw flag.
    #[func]
    fn get_debug_draw_loaded_visual_and_collision_blocks(&self) -> bool {
        self.debug_draw_loaded_visual_and_collision_blocks_value
    }

    #[func]
    fn set_debug_draw_loaded_visual_and_collision_blocks(&mut self, enabled: bool) {
        self.debug_draw_loaded_visual_and_collision_blocks_value = enabled;
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_mesh_updates` debug draw flag.
    #[func]
    fn get_debug_draw_mesh_updates(&self) -> bool {
        self.debug_draw_mesh_updates_value
    }

    #[func]
    fn set_debug_draw_mesh_updates(&mut self, enabled: bool) {
        self.debug_draw_mesh_updates_value = enabled;
        self.debug_mesh_update_items.clear();
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_modifier_bounds` debug draw flag.
    #[func]
    fn get_debug_draw_modifier_bounds(&self) -> bool {
        self.debug_draw_modifier_bounds_value
    }

    #[func]
    fn set_debug_draw_modifier_bounds(&mut self, enabled: bool) {
        self.debug_draw_modifier_bounds_value = enabled;
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_octree_bounds` debug draw flag.
    #[func]
    fn get_debug_draw_octree_bounds(&self) -> bool {
        self.debug_draw_octree_bounds_value
    }

    #[func]
    fn set_debug_draw_octree_bounds(&mut self, enabled: bool) {
        self.debug_draw_octree_bounds_value = enabled;
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_octree_nodes` debug draw flag.
    #[func]
    fn get_debug_draw_octree_nodes(&self) -> bool {
        self.debug_draw_octree_nodes_value
    }

    #[func]
    fn set_debug_draw_octree_nodes(&mut self, enabled: bool) {
        self.debug_draw_octree_nodes_value = enabled;
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_viewer_clipboxes` debug draw flag.
    #[func]
    fn get_debug_draw_viewer_clipboxes(&self) -> bool {
        self.debug_draw_viewer_clipboxes_value
    }

    #[func]
    fn set_debug_draw_viewer_clipboxes(&mut self, enabled: bool) {
        self.debug_draw_viewer_clipboxes_value = enabled;
        self.refresh_debug_draw();
    }

    /// Getter for the canonical `debug_draw_volume_bounds` debug draw flag.
    #[func]
    fn get_debug_draw_volume_bounds(&self) -> bool {
        self.debug_draw_volume_bounds_value
    }

    #[func]
    fn set_debug_draw_volume_bounds(&mut self, enabled: bool) {
        self.debug_draw_volume_bounds_value = enabled;
        self.refresh_debug_draw();
    }

    /// The layers the meshes of the terrain render on. Upstream default 1.
    #[func]
    fn get_render_layers_mask(&self) -> i32 {
        self.render_layers_mask_value
    }

    #[func]
    fn set_render_layers_mask(&mut self, mask: i32) {
        self.render_layers_mask_value = mask;
        self.apply_look();
    }

    /// How the meshes of the terrain take global illumination, as a
    /// `GeometryInstance3D.GIMode`. Upstream default `GI_MODE_DISABLED`.
    #[func]
    fn get_gi_mode(&self) -> i32 {
        self.gi_mode_value
    }

    #[func]
    fn set_gi_mode(&mut self, mode: i32) {
        if !(0..=2).contains(&mode) {
            godot_error!(
                "VoxelLodTerrain.set_gi_mode: mode must be one of GeometryInstance3D.GIMode"
            );
            return;
        }
        self.gi_mode_value = mode;
        self.apply_look();
    }

    // Upstream VoxelNode names, also callable on the sibling terrain classes.
    #[func]
    fn get_shadow_casting(&self) -> i32 {
        self.get_cast_shadow()
    }

    #[func]
    fn set_shadow_casting(&mut self, mode: i32) {
        self.set_cast_shadow(mode);
    }

    /// How the meshes of the terrain cast shadows, as a
    /// `GeometryInstance3D.ShadowCastingSetting`. Upstream default
    /// `SHADOW_CASTING_SETTING_ON`.
    #[func]
    fn get_cast_shadow(&self) -> i32 {
        self.cast_shadow_value
    }

    #[func]
    fn set_cast_shadow(&mut self, mode: i32) {
        if !(0..=3).contains(&mode) {
            godot_error!(
                "VoxelLodTerrain.set_cast_shadow: mode must be one of GeometryInstance3D.ShadowCastingSetting"
            );
            return;
        }
        self.cast_shadow_value = mode;
        self.apply_look();
    }

    /// Getter for the canonical `debug_draw_voxel_metadata` debug draw flag.
    #[func]
    fn get_debug_draw_voxel_metadata(&self) -> bool {
        self.debug_draw_voxel_metadata_value
    }

    #[func]
    fn set_debug_draw_voxel_metadata(&mut self, enabled: bool) {
        self.debug_draw_voxel_metadata_value = enabled;
        self.refresh_debug_draw();
    }

    #[func]
    fn debug_get_draw_flag(&self, flag_index: i64) -> bool {
        match flag_index {
            x if x == Self::DEBUG_DRAW_OCTREE_NODES => self.debug_draw_octree_nodes_value,
            x if x == Self::DEBUG_DRAW_OCTREE_BOUNDS => self.debug_draw_octree_bounds_value,
            x if x == Self::DEBUG_DRAW_MESH_UPDATES => self.debug_draw_mesh_updates_value,
            x if x == Self::DEBUG_DRAW_EDIT_BOXES => self.debug_draw_edit_boxes_value,
            x if x == Self::DEBUG_DRAW_VOLUME_BOUNDS => self.debug_draw_volume_bounds_value,
            x if x == Self::DEBUG_DRAW_EDITED_BLOCKS => self.debug_draw_edited_blocks_value,
            x if x == Self::DEBUG_DRAW_MODIFIER_BOUNDS => self.debug_draw_modifier_bounds_value,
            x if x == Self::DEBUG_DRAW_ACTIVE_MESH_BLOCKS => {
                self.debug_draw_active_mesh_blocks_value
            }
            x if x == Self::DEBUG_DRAW_VIEWER_CLIPBOXES => self.debug_draw_viewer_clipboxes_value,
            x if x == Self::DEBUG_DRAW_LOADED_VISUAL_AND_COLLISION_BLOCKS => {
                self.debug_draw_loaded_visual_and_collision_blocks_value
            }
            x if x == Self::DEBUG_DRAW_ACTIVE_VISUAL_AND_COLLISION_BLOCKS => {
                self.debug_draw_active_visual_and_collision_blocks_value
            }
            x if x == Self::DEBUG_DRAW_VOXEL_METADATA => self.debug_draw_voxel_metadata_value,
            _ => {
                godot_error!(
                    "VoxelLodTerrain.debug_get_draw_flag: unknown flag index {flag_index}"
                );
                false
            }
        }
    }

    /// Bounds (in voxels) within which volume data can exist. Stored
    /// faithfully.
    #[func]
    fn get_voxel_bounds(&self) -> Aabb {
        self.voxel_bounds_value
    }

    #[func]
    fn set_voxel_bounds(&mut self, bounds: Aabb) {
        if self.core.is_some() || self.full_load.is_some() {
            if bounds != self.voxel_bounds_value {
                godot_error!(
                    "VoxelLodTerrain.voxel_bounds must be assigned before entering the tree"
                );
            }
            return;
        }
        self.voxel_bounds_value = bounds;
    }
}

impl VoxelLodTerrainGD {
    fn apply_live_clipbox_distances(&mut self) -> bool {
        let Some(core) = self.core.as_mut() else {
            return true;
        };
        let Ok(lod_count) = resolve_lod_count_u8(self.lod_count_value) else {
            return false;
        };
        let bounds = core.data().bounds();
        match resolve_variable_lod_volume(
            self.mesh_block_size_value,
            lod_count,
            self.lod_distance_value,
            self.secondary_lod_distance_value,
            bounds,
        ) {
            Ok((_, settings)) => {
                if let Err(error) = core.try_reconfigure_variable_clipboxes(settings) {
                    godot_error!("VoxelLodTerrain: live LOD update failed: {error:?}");
                    return false;
                }
            }
            Err(error) => {
                godot_error!("VoxelLodTerrain: live LOD update rejected: {error:?}");
                return false;
            }
        }
        true
    }

    /// The operations are applied in order, each timed when the update is,
    /// and what each costs of the three parts of the publication summed then.
    fn apply_render_ops(&mut self, ops: Vec<crate::terrain::PendingRenderOp>, timed: bool) {
        if ops.is_empty() {
            return;
        }
        let mut base_node = self.to_gd().upcast::<Node3D>();
        let camera = if self.lod_fade_duration_value > 0.0 {
            crate::terrain::lod_fade::FadeCamera::current(&base_node, self.mesh_block_size_value)
        } else {
            None
        };
        for op in ops {
            let started = crate::terrain::publication_started(timed);
            let upload = matches!(op, crate::terrain::PendingRenderOp::Upload { .. });
            self.apply_render_op(op, &mut base_node, camera.as_ref(), timed);
            crate::terrain::applied(&mut self.update_timings, started, upload);
        }
    }

    /// Applies one operation; what it costs of the three parts of the
    /// publication is summed when the update is `timed`.
    fn apply_render_op(
        &mut self,
        op: crate::terrain::PendingRenderOp,
        base_node: &mut Gd<Node3D>,
        camera: Option<&crate::terrain::lod_fade::FadeCamera>,
        timed: bool,
    ) {
        // See `VoxelTerrain.apply_render_op`: the counter advances here.
        self.mesh_revision = self.mesh_revision.wrapping_add(1);
        let material_override = self.material_override.clone();
        let style = crate::terrain::RenderBlockStyle {
            mesh_block_size: self.mesh_block_size_value,
            material_override: material_override.as_ref(),
            surface_materials: &self.surface_materials,
            look: self.look(),
            collision: self.collision_policy(),
            draw_shadow_occluders: self.debug_draw_shadow_occluders_value,
        };
        if let crate::terrain::PendingRenderOp::Upload { id, .. } = &op {
            if self.debug_draw_enabled_value && self.debug_draw_mesh_updates_value {
                self.debug_mesh_update_items
                    .push((*id, DEBUG_LINGER_FRAMES));
            }
        }
        let incoming = if self.lod_fade_duration_value > 0.0 {
            self.lod_fades
                .prepare(&op, &mut self.mesh_instances, base_node, style.look, camera)
        } else {
            None
        };
        crate::terrain::apply_pending_render_op(
            op,
            &mut self.mesh_instances,
            base_node,
            style,
            &mut self.deferred_collision_updates,
            &mut self.update_timings.meter(timed),
        );
        if let Some(id) = incoming {
            self.lod_fades.start(id, &mut self.mesh_instances);
        }
    }

    fn collision_policy(&self) -> crate::terrain::CollisionPolicy {
        crate::terrain::CollisionPolicy {
            enabled: self.generate_collision,
            lod_count: self.collision_lod_count(),
            update_delay_msec: self.collision_update_delay_value.max(0) as u32,
            settings: crate::terrain::CollisionBodySettings::from_inspector(
                self.collision_layer_value,
                self.collision_mask_value,
                self.collision_margin_value,
            ),
        }
    }

    /// Edits before now were not asked for: they must not show up when the
    /// edit boxes flag turns on.
    fn forget_lingered_edits(&mut self) {
        self.debug_edit_items.clear();
        if let Some(core) = self.core.as_mut() {
            core.take_edited_areas();
        }
    }

    /// The boxes that live for a few frames: lately updated meshes, lately
    /// edited areas, and the bounds of the modifiers. Each frame of drawing
    /// brings the first two one frame closer to gone.
    fn lingered_debug_boxes(&mut self) -> Vec<crate::debug_draw::DebugBox> {
        const LINGER: f32 = DEBUG_LINGER_FRAMES as f32;
        let mut boxes = Vec::new();
        if self.debug_draw_mesh_updates_value {
            for (id, remaining) in &self.debug_mesh_update_items {
                let edge = self.mesh_block_size_value << id.lod_index;
                let p = id.position_in_blocks * edge;
                // Fades from cyan to black, as upstream does.
                let t = f32::from(*remaining) / LINGER;
                boxes.push(crate::debug_draw::DebugBox {
                    origin: [p.x as f32, p.y as f32, p.z as f32],
                    size: [edge as f32; 3],
                    color: [0.0, t, t, 1.0],
                });
            }
            for (_, remaining) in &mut self.debug_mesh_update_items {
                *remaining = remaining.saturating_sub(1);
            }
            self.debug_mesh_update_items
                .retain(|(_, remaining)| *remaining > 0);
        }
        if self.debug_draw_edit_boxes_value {
            if let Some(core) = self.core.as_mut() {
                let areas = core.take_edited_areas();
                self.debug_edit_items
                    .extend(areas.into_iter().map(|area| (area, DEBUG_LINGER_FRAMES)));
            }
            for (area, remaining) in &self.debug_edit_items {
                // Fades from yellow to black, as upstream does.
                let t = f32::from(*remaining) / LINGER;
                boxes.push(crate::debug_draw::DebugBox {
                    origin: [
                        area.position.x as f32,
                        area.position.y as f32,
                        area.position.z as f32,
                    ],
                    size: [area.size.x as f32, area.size.y as f32, area.size.z as f32],
                    color: [t, t, 0.0, 1.0],
                });
            }
            for (_, remaining) in &mut self.debug_edit_items {
                *remaining = remaining.saturating_sub(1);
            }
            self.debug_edit_items
                .retain(|(_, remaining)| *remaining > 0);
        }
        if self.debug_draw_modifier_bounds_value {
            for (minimum, maximum) in self.modifiers.aabbs() {
                boxes.push(crate::debug_draw::DebugBox {
                    origin: [minimum.x, minimum.y, minimum.z],
                    size: [
                        maximum.x - minimum.x,
                        maximum.y - minimum.y,
                        maximum.z - minimum.z,
                    ],
                    color: [0.0, 0.0, 1.0, 1.0],
                });
            }
        }
        boxes
    }

    /// How many levels have collision: `0` for all of them.
    fn collision_lod_count(&self) -> u8 {
        self.collision_lod_count_value.clamp(0, 255) as u8
    }

    fn look(&self) -> crate::terrain::NodeLook {
        crate::terrain::NodeLook {
            render_layers_mask: self.render_layers_mask_value,
            gi_mode: self.gi_mode_value,
            cast_shadow: self.cast_shadow_value,
        }
    }

    /// Give every mesh block the look of the node.
    fn apply_look(&mut self) {
        self.look().apply_to_all(&mut self.mesh_instances);
        self.lod_fades.apply_look(self.look());
    }

    /// Take the lines of the debug draw away.
    fn clear_debug_draw(&mut self) {
        crate::debug_draw::refresh_debug_overlay(
            &mut self.to_gd().upcast::<Node3D>(),
            None,
            false,
            crate::debug_draw::DebugDrawFlags::default(),
            &[],
        );
    }

    fn refresh_debug_draw(&mut self) {
        if !self.debug_draw_enabled_value {
            // Building the snapshot walks every resident block; skip it
            // entirely when the overlay is off (the default).
            return;
        }
        let extra = self.lingered_debug_boxes();
        let snapshot = self.core.as_ref().map(|core| core.debug_snapshot());
        let flags = crate::debug_draw::DebugDrawFlags {
            octree_nodes: self.debug_draw_octree_nodes_value,
            octree_bounds: self.debug_draw_octree_bounds_value,
            volume_bounds: self.debug_draw_volume_bounds_value,
            active_mesh_blocks: self.debug_draw_active_mesh_blocks_value,
            viewer_clipboxes: self.debug_draw_viewer_clipboxes_value,
            loaded_visual_collision: self.debug_draw_loaded_visual_and_collision_blocks_value,
            active_visual_collision: self.debug_draw_active_visual_and_collision_blocks_value,
            edited_blocks: self.debug_draw_edited_blocks_value,
            voxel_metadata: self.debug_draw_voxel_metadata_value,
        };
        crate::debug_draw::refresh_debug_overlay(
            &mut self.to_gd().upcast::<Node3D>(),
            snapshot.as_ref(),
            self.debug_draw_enabled_value,
            flags,
            &extra,
        );
    }

    /// How far in voxels the terrain loads its finest blocks around a
    /// viewer.
    pub(crate) fn finest_lod_distance_voxels(&self) -> i32 {
        lod_distance_to_voxels(self.lod_distance_value)
    }

    pub(crate) fn viewer_nodes(&self) -> Vec<Gd<crate::terrain::VoxelViewer>> {
        self.terrain_children.viewers()
    }

    /// Whether the surface of this terrain is made of distances rather than
    /// block models.
    pub(crate) fn surface_is_smooth(&self) -> bool {
        crate::terrain::surface_is_smooth(self.mesher_resource.as_ref())
    }

    /// Whether the LOD0 block at `position` holds voxel data.
    pub(crate) fn block_has_models(&self, position: voxel_core::math::Vector3i) -> bool {
        self.core.as_ref().is_some_and(|core| {
            crate::terrain::block_has_models(
                core,
                voxel_core::math::Vector3i::new(position.x, position.y, position.z),
            )
        })
    }

    pub(crate) fn surface_points_for_block(
        &self,
        position: voxel_core::math::Vector3i,
        block_size: i32,
    ) -> (
        Vec<voxel_core::math::Vector3f>,
        Vec<voxel_core::math::Vector3f>,
    ) {
        let Some(core) = self.core.as_ref() else {
            return (Vec::new(), Vec::new());
        };
        crate::terrain::surface_points_from_core(
            core,
            position,
            block_size,
            crate::terrain::surface_is_smooth(self.mesher_resource.as_ref()),
        )
    }

    fn refresh_collision_bodies(&mut self) {
        let policy = self.collision_policy();
        for (id, rendered) in &mut self.mesh_instances {
            // Outside an update: nothing is timed.
            policy.apply_activity(
                rendered,
                id.lod_index,
                &mut crate::terrain::PublicationMeter::off(),
            );
        }
    }
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    #[test]
    fn streaming_lod_count_uses_the_storage_limit() {
        for count in [1, 6, 7, 23] {
            assert_eq!(resolve_lod_count_u8(count), Ok(count as u8));
        }
        for count in [-1, 0, 24, i32::MAX] {
            assert!(resolve_lod_count_u8(count).is_err());
        }
    }

    #[test]
    fn variable_lod_volume_uses_secondary_distance_and_aligned_bounds() {
        let bounds = voxel_core::math::Box3i::new(
            voxel_core::math::Vector3i::splat(-1024),
            voxel_core::math::Vector3i::splat(2048),
        );
        let (resolved_bounds, settings) = resolve_variable_lod_volume(16, 4, 64.0, 48.0, bounds)
            .expect("aligned volume is valid");
        assert_eq!(resolved_bounds, bounds);
        assert_eq!(settings.lod0_distance_voxels, 64);
        assert_eq!(settings.secondary_distance_voxels, 48);
        assert_eq!(settings.lod_count, 4);
    }

    #[test]
    fn paging_view_distance_caps_viewer_by_terrain() {
        assert_eq!(paging_view_distance(256, 128), 128);
        assert_eq!(paging_view_distance(64, 512), 64);
        assert_eq!(paging_view_distance(-8, 128), 0);
    }

    #[test]
    fn variable_lod_volume_rejects_unaligned_bounds() {
        let unaligned = voxel_core::math::Box3i::new(
            voxel_core::math::Vector3i::splat(-536_870_900),
            voxel_core::math::Vector3i::splat(1_073_741_800),
        );
        assert!(resolve_variable_lod_volume(16, 4, 64.0, 48.0, unaligned).is_err());
    }
}
