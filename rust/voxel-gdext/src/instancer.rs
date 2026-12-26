//! VoxelInstancer placement, streaming, collision and mesh levels of detail.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::instance_library::{VoxelInstanceComponentGD, MAX_MESH_LODS};
use crate::instancer_body::{Attachment, VoxelInstancerRigidBodyGD};
use crate::voxel_buffer::{validate_finite_f64, VoxelBufferGD};
use godot::builtin::StringName;
use godot::classes::multi_mesh::TransformFormat;
use godot::classes::{
    BoxMesh, CollisionShape3D, Material, Mesh, MeshInstance3D, MultiMesh, MultiMeshInstance3D,
    Node, Node3D, Shape3D,
};
use godot::prelude::*;
use voxel_core::instancing::block::scatter_selected_block_instances;
use voxel_core::instancing::collision::{
    collider_range, colliders_wanted, distance_squared_to_block, ColliderRange,
};
use voxel_core::instancing::persistence::{
    data_blocks, mesh_position, restore_layer, scene_instance, InstancePersistence, DATA_BLOCK_SIZE,
};
use voxel_core::instancing::scatter::{InstanceGenerator, RandomScatterGenerator, UpMode};
use voxel_core::instancing::{BlockInstanceData, InstanceLibrary, InstanceMeshType, ScatterConfig};
use voxel_core::math::vector3::math as v3;
use voxel_core::math::{Vector3f, Vector3i};
use voxel_core::storage::{ChannelDepth, ChannelId};
use voxel_core::streams::VoxelStream;
use voxel_core::terrain::VoxelTerrainCore;

pub(crate) const MAX_SCRIPT_ITEMS: usize = 65_536;

fn validate_nonnegative_count(count: i32) -> Result<usize, &'static str> {
    usize::try_from(count).map_err(|_| "count must be non-negative")
}

fn validate_script_item_count(count: i32) -> Result<usize, &'static str> {
    let count = validate_nonnegative_count(count)?;
    if count > MAX_SCRIPT_ITEMS {
        return Err("count exceeds the script allocation limit");
    }
    Ok(count)
}

/// How an item shows its instances with a MultiMesh, read from a
/// `VoxelInstanceLibraryMultiMeshItem`.
struct MultiMeshLook {
    /// The mesh of each level of detail, from the finest one that has a
    /// mesh. An item without any shows a box.
    meshes: Vec<Option<Gd<Mesh>>>,
    /// How far from the viewer each mesh stays, as a share of the distance
    /// the terrain keeps its finest blocks to.
    ratios: [f32; MAX_MESH_LODS],
    material_override: Option<Gd<Material>>,
    render_layer: u32,
    cast_shadow: i64,
    gi_mode: i64,
    /// Whether instances beyond the coarsest mesh are not drawn at all.
    hide_beyond_max_lod: bool,
    /// What takes the place of a removed instance: nothing, a scene, or a
    /// call of `_on_instance_removed` on the item.
    removal_behavior: i64,
    removal_scene: Option<Gd<PackedScene>>,
    /// The item resource, which a removal callback is called on.
    resource: Option<Gd<Resource>>,
    /// How the instances collide.
    collision: CollisionLook,
}

/// How the instances of an item collide, read from a
/// `VoxelInstanceLibraryMultiMeshItem`.
struct CollisionLook {
    /// How far from a viewer the colliders exist: at every distance when
    /// negative, never when zero.
    distance: f32,
    /// The physics layers the colliders are on, and those they collide with.
    layer: u32,
    mask: u32,
    /// Each collision shape of an instance, and its transform on the
    /// instance.
    shapes: Arc<[(Gd<Shape3D>, Transform3D)]>,
    /// The groups the collider nodes join.
    groups: Arc<[StringName]>,
}

impl CollisionLook {
    /// No colliders.
    fn none() -> Self {
        Self {
            distance: -1.0,
            layer: 1,
            mask: 1,
            shapes: Vec::new().into(),
            groups: Vec::new().into(),
        }
    }

    /// When the item has colliders at all: it needs a shape to collide with,
    /// then its distance says where.
    fn range(&self) -> ColliderRange {
        if self.shapes.is_empty() {
            ColliderRange::Never
        } else {
            collider_range(self.distance)
        }
    }

    fn identity(&self) -> CollisionIdentity {
        CollisionIdentity {
            distance: self.distance.to_bits(),
            layer: self.layer,
            mask: self.mask,
            shapes: self.shapes.iter().cloned().collect(),
            groups: self.groups.to_vec(),
        }
    }
}

/// What tells two collider setups apart: the instancer takes the library
/// again when it changes.
#[derive(Debug, PartialEq)]
struct CollisionIdentity {
    distance: u32,
    layer: u32,
    mask: u32,
    shapes: Vec<(Gd<Shape3D>, Transform3D)>,
    groups: Vec<StringName>,
}

impl MultiMeshLook {
    /// A box for every instance, and nothing else.
    fn placeholder() -> Self {
        Self {
            meshes: vec![None],
            ratios: [0.2, 0.35, 0.6, 1.0],
            material_override: None,
            render_layer: 1,
            cast_shadow: 1,
            gi_mode: 1,
            hide_beyond_max_lod: false,
            removal_behavior: 0,
            removal_scene: None,
            resource: None,
            collision: CollisionLook::none(),
        }
    }

    /// The levels a block can be at: one per mesh, and one more when
    /// instances beyond the coarsest are hidden.
    fn level_count(&self) -> usize {
        self.meshes.len() + usize::from(self.hide_beyond_max_lod)
    }

    fn identity(&self) -> MultiMeshIdentity {
        MultiMeshIdentity {
            meshes: self
                .meshes
                .iter()
                .map(|mesh| mesh.as_ref().map(Gd::instance_id))
                .collect(),
            ratios: self.ratios.map(f32::to_bits),
            material_override: self.material_override.as_ref().map(Gd::instance_id),
            render_layer: self.render_layer,
            cast_shadow: self.cast_shadow,
            gi_mode: self.gi_mode,
            hide_beyond_max_lod: self.hide_beyond_max_lod,
            removal_behavior: self.removal_behavior,
            removal_scene: self.removal_scene.as_ref().map(Gd::instance_id),
            resource: self.resource.as_ref().map(Gd::instance_id),
            collision: self.collision.identity(),
        }
    }
}

/// What tells two MultiMesh looks apart: the instancer takes the library
/// again when it changes.
#[derive(Debug, PartialEq)]
struct MultiMeshIdentity {
    meshes: Vec<Option<InstanceId>>,
    ratios: [u32; MAX_MESH_LODS],
    material_override: Option<InstanceId>,
    render_layer: u32,
    cast_shadow: i64,
    gi_mode: i64,
    hide_beyond_max_lod: bool,
    removal_behavior: i64,
    removal_scene: Option<InstanceId>,
    resource: Option<InstanceId>,
    collision: CollisionIdentity,
}

/// A block of the node, in units of its blocks: `(x, y, z, lod)`.
type BlockKey = (i32, i32, i32, u8);
/// A box of `size` around the block at `position`, the blocks being `unit`
/// wide: a larger box stays centered on the block.
fn block_debug_box(
    position: Vector3i,
    unit: f32,
    size: f32,
    color: [f32; 4],
) -> crate::debug_draw::DebugBox {
    let margin = (size - unit) * 0.5;
    crate::debug_draw::DebugBox {
        origin: [
            position.x as f32 * unit - margin,
            position.y as f32 * unit - margin,
            position.z as f32 * unit - margin,
        ],
        size: [size, size, size],
        color,
    }
}

/// What tells an instance of a block apart from the same one after a new
/// scatter: its item and where it stands.
type InstanceKey = (u32, [u32; 3]);

/// What is shown for the instances of an item.
enum ItemLook {
    MultiMesh(MultiMeshLook),
    /// The scene instantiated once per instance. Without one, nothing is.
    Scene(Option<Gd<PackedScene>>),
}

impl ItemLook {
    fn identity(&self) -> ItemIdentityLook {
        match self {
            Self::MultiMesh(look) => ItemIdentityLook::MultiMesh(look.identity()),
            Self::Scene(None) => ItemIdentityLook::Nothing,
            Self::Scene(Some(scene)) => ItemIdentityLook::Scene(scene.instance_id()),
        }
    }
}

#[derive(Debug, PartialEq)]
enum ItemIdentityLook {
    MultiMesh(MultiMeshIdentity),
    Scene(InstanceId),
    Nothing,
}

/// What tells the items of a library apart from what the instancer took last.
#[derive(Debug, PartialEq)]
struct LibraryIdentity(Vec<ItemIdentity>);

#[derive(Debug, PartialEq)]
struct ItemIdentity {
    id: i32,
    density: u32,
    min_scale: u32,
    max_scale: u32,
    snap_to_normal: bool,
    lod_index: i32,
    persistent: bool,
    look: ItemIdentityLook,
    ground: (u32, u32),
}

/// What tells whether an instance still has ground under it once the terrain
/// moved: how far along the instance's up axis the distance is read, and how
/// far from the surface counts as air.
#[derive(Debug, Clone, Copy, PartialEq)]
struct GroundCheck {
    offset: f32,
    threshold: f32,
}

impl Default for GroundCheck {
    fn default() -> Self {
        Self {
            offset: -0.1,
            threshold: 0.0,
        }
    }
}

/// What is shown for `resource`, an item of an instance library.
fn read_look(resource: &Gd<Resource>) -> ItemLook {
    if let Ok(item) = resource
        .clone()
        .try_cast::<crate::instance_library::VoxelInstanceLibraryMultiMeshItemGD>()
    {
        let bound = item.bind();
        let meshes: Vec<Option<Gd<Mesh>>> = bound
            .meshes
            .iter()
            .cloned()
            .take_while(|mesh| mesh.is_some())
            .collect();
        return ItemLook::MultiMesh(MultiMeshLook {
            meshes: if meshes.is_empty() {
                vec![None]
            } else {
                meshes
            },
            ratios: bound.distance_ratios,
            material_override: bound.material_override_value.clone(),
            render_layer: u32::try_from(bound.render_layer_value).unwrap_or(1),
            cast_shadow: bound.cast_shadow_value,
            gi_mode: bound.gi_mode_value,
            hide_beyond_max_lod: bound.hide_beyond_max_lod_value,
            removal_behavior: bound.removal_behavior_value,
            removal_scene: bound.removal_scene_value.clone(),
            resource: Some(resource.clone()),
            collision: CollisionLook {
                distance: bound.collision_distance_value,
                layer: bound.collision_layer_value as u32,
                mask: bound.collision_mask_value as u32,
                shapes: bound.collision_shape_list.clone().into(),
                groups: bound.collider_group_names.clone().into(),
            },
        });
    }
    if let Ok(item) = resource
        .clone()
        .try_cast::<crate::instance_library::VoxelInstanceLibrarySceneItemGD>()
    {
        return ItemLook::Scene(item.bind().scene_value.clone());
    }
    ItemLook::MultiMesh(MultiMeshLook {
        resource: Some(resource.clone()),
        ..MultiMeshLook::placeholder()
    })
}

/// The items of `library`, from the lowest id: how they scatter and what they
/// show. Items of another kind are skipped.
fn read_library(
    library: &Gd<crate::instance_library::VoxelInstanceLibraryGD>,
) -> (
    LibraryIdentity,
    Vec<voxel_core::instancing::InstanceLibraryItem>,
    Vec<ItemLook>,
    Vec<GroundCheck>,
) {
    let bound = library.bind();
    let mut identities = Vec::new();
    let mut items = Vec::new();
    let mut looks = Vec::new();
    let mut grounds = Vec::new();
    for id in bound.sorted_item_ids() {
        let Some(resource) = bound.item_resource(id) else {
            continue;
        };
        let Some(common) = crate::instance_library::with_instance_item(&resource, Clone::clone)
        else {
            continue;
        };
        let look = read_look(&resource);
        let scene = matches!(look, ItemLook::Scene(_));
        // The instancer spawns in the finest blocks only: an item of other
        // levels gets none.
        identities.push(ItemIdentity {
            id,
            density: (common.density * f32::from(common.lod_index == 0)).to_bits(),
            min_scale: common.min_scale.to_bits(),
            max_scale: common.max_scale.to_bits(),
            snap_to_normal: common.snap_to_normal,
            lod_index: common.lod_index,
            persistent: common.persistent,
            look: look.identity(),
            ground: (
                common.floating_sdf_offset_along_normal.to_bits(),
                common.floating_sdf_threshold.to_bits(),
            ),
        });
        grounds.push(GroundCheck {
            offset: common.floating_sdf_offset_along_normal,
            threshold: common.floating_sdf_threshold,
        });
        items.push(voxel_core::instancing::InstanceLibraryItem {
            name: common.name.to_string(),
            mesh_type: if scene {
                InstanceMeshType::Scene
            } else {
                InstanceMeshType::MultiMesh
            },
            density: common.density * f32::from(common.lod_index == 0),
            min_scale: common.min_scale,
            max_scale: common.max_scale,
            snap_to_normal: common.snap_to_normal,
            ..Default::default()
        });
        looks.push(look);
    }
    (LibraryIdentity(identities), items, looks, grounds)
}

/// A Godot `Node3D` that scatters the items of a `VoxelInstanceLibrary`
/// over a parent [`VoxelTerrain`](crate::terrain::VoxelTerrain) or
/// [`VoxelLodTerrain`](crate::lod_terrain::VoxelLodTerrainGD), using
/// [`voxel_core::instancing`].
#[derive(GodotClass)]
#[class(base = Node3D, tool, rename = VoxelInstancer)]
pub struct VoxelInstancerGD {
    base: Base<Node3D>,
    /// The items the node scatters with, by index. They come from
    /// `library` when the node has one, else from `add_item`.
    items: InstanceLibrary,
    /// The library resource the items come from, when the node has one.
    library_resource: Option<Gd<crate::instance_library::VoxelInstanceLibraryGD>>,
    /// The items as last read from the library.
    library_identity: Option<LibraryIdentity>,
    /// The id of each item: its index, unless it comes from a library.
    item_ids: Vec<i32>,
    /// What is shown for each item.
    item_looks: Vec<ItemLook>,
    /// How the ground under an instance of each item is judged.
    item_ground: Vec<GroundCheck>,
    /// Persistent library IDs indexed by scatter item. Missing when the
    /// library has no persistent LOD0 items.
    persistent_ids: Option<Vec<Option<u16>>>,
    persistence: InstancePersistence,
    /// Keep the old grid until its blocks unload, including during reparent.
    resident_mesh_size: i32,
    resolve_instance_stream: bool,
    terrain_generation: i64,
    /// Publishing scene node changes and calling scripts must wait until
    /// the terrain has finished applying edits to its children.
    surface_removals: BTreeMap<BlockKey, Vec<BlockInstanceData>>,
    /// Scatter config.
    config: ScatterConfig,
    /// Live MultiMeshInstance3D children created by the last one-shot scatter.
    uploaded_instances: Vec<Gd<MultiMeshInstance3D>>,
    /// Live scene-instance `Node3D` children created by the last one-shot
    /// scatter.
    uploaded_scene_nodes: Vec<Gd<Node3D>>,
    /// Resident per-block instance data, streamed with terrain paging.
    instance_blocks: voxel_core::instancing::InstanceBlockMap,
    /// Nodes keyed by streamed block `(x, y, z, lod)`.
    streamed_nodes: HashMap<(i32, i32, i32, u8), Vec<StreamedInstanceNode>>,
    /// Components wake us on external detach. Transform checks run at save,
    /// explicit sync and before a block could be rebuilt or unloaded.
    scene_changed: Arc<AtomicBool>,
    /// How far the last update of the mesh levels went over the sorted block
    /// keys: the next one resumes there.
    lod_update_cursor: usize,
    /// How long one update of the colliders limited to a distance may take,
    /// in microseconds, and where the last one stopped over the sorted block
    /// keys.
    collision_update_budget: i64,
    collision_cursor: usize,
    /// The blocks and items whose colliders, limited to a distance, are on.
    colliders_on: HashSet<(BlockKey, usize)>,
    /// The MultiMeshes fading in or out while fading is enabled, how long a
    /// fade takes, and whether it is.
    fading: Vec<FadingNode>,
    fading_enabled_value: bool,
    fading_duration_value: f32,
    /// The library the items come from.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "VoxelInstanceLibrary", get = get_library, set = set_library)]
    library: PhantomVar<Option<Gd<crate::instance_library::VoxelInstanceLibraryGD>>>,
    /// Where "up" is on the terrain: towards the positive Y axis, as on a
    /// plane, or away from the origin, as on a planet. It turns the instances
    /// that do not snap to the normal of their surface.
    #[export]
    #[var(hint = ENUM, hint_string = "PositiveY,Sphere", get = get_up_mode, set = set_up_mode)]
    up_mode: PhantomVar<i64>,
    /// How long one update of the mesh levels may take, in microseconds.
    mesh_lod_update_budget: i64,
    /// The pinned `mesh_lod_update_budget_microseconds` property.
    #[export]
    #[var(
        get = get_mesh_lod_update_budget_microseconds,
        set = set_mesh_lod_update_budget_microseconds
    )]
    mesh_lod_update_budget_microseconds: PhantomVar<i64>,
    /// How long one update of the colliders an item limits to a distance may
    /// take, in microseconds. An update that runs out of it goes on at the
    /// next block on the next one.
    #[export]
    #[var(
        get = get_collision_update_budget_microseconds,
        set = set_collision_update_budget_microseconds
    )]
    collision_update_budget_microseconds: PhantomVar<i64>,
    /// Whether each MultiMesh fades in when its block loads and out when it
    /// unloads. The material of its instances must fade them with the value
    /// the instancer writes to `u_lod_fade`: an `instance uniform vec2` whose
    /// X goes from 0 to 1 over the fade, and whose Y says whether the
    /// instances appear (1) or vanish (0).
    #[export]
    #[var(get = get_fading_enabled, set = set_fading_enabled)]
    fading_enabled: PhantomVar<bool>,
    /// How long a fade takes, in seconds, between 0 and 5.
    #[export]
    #[var(get = get_fading_duration, set = set_fading_duration)]
    fading_duration: PhantomVar<f32>,
    /// Density multiplier.
    #[export]
    density_multiplier: f32,
    /// Whether the no-surface-points warning has fired (one-shot).
    warned_no_surface: bool,
    /// The parent's mesh counter as last seen. When it advances, the resident
    /// blocks the terrain meshed anew are scattered again: otherwise
    /// instances would float over dug ground or stay buried under raised
    /// terrain.
    mesh_revision_seen: i64,
    /// The revision each resident block's mesh was at when it was scattered.
    /// A different one now means the terrain meshed it since.
    block_mesh_revisions: HashMap<(i32, i32, i32, u8), u64>,
    /// The wanted blocks at the last update, and the parent's mesh counter
    /// they were taken at. They are taken again only when it advances.
    wanted_blocks: HashSet<(i32, i32, i32, u8)>,
    wanted_revision: i64,
    /// Instances removed on purpose, by block. Scattering the block again
    /// does not bring them back; they are forgotten when it unloads.
    removed_instances: HashMap<BlockKey, HashSet<InstanceKey>>,
    /// The seed and the density multiplier every scatter was made with. A
    /// change of either starts over.
    scatter_settings_seen: (u32, u32),
    /// Whether the debug draw shows, and which of its flags are set.
    debug_draw_enabled: bool,
    debug_draw_flags: u32,
    /// The lines of the debug draw, while it shows something.
    debug_draw_node: Option<Gd<MeshInstance3D>>,
    /// Whether the debug draw is out of date.
    debug_draw_stale: bool,
    /// The blocks an edit of the terrain scattered again since they loaded.
    edited_blocks: HashSet<BlockKey>,
}

/// A node spawned for one streamed instance block: one `MultiMeshInstance3D`
/// per MultiMesh item, or one `Node3D` per instance for scene items. The
/// item is the one the instancer scatters with, by index.
enum StreamedInstanceNode {
    MultiMesh {
        item_index: usize,
        /// The level of detail the mesh is at.
        level: usize,
        instance: Gd<MultiMeshInstance3D>,
    },
    Scene {
        item_index: usize,
        scene: Box<StreamedScene>,
    },
    /// A collider node for one instance, of an item with collision shapes.
    Body {
        item_index: usize,
        body: Gd<VoxelInstancerRigidBodyGD>,
        /// The body's original position is still available after free().
        position: Vector3f,
    },
}

/// Keep per-scene bookkeeping out of every collider and MultiMesh node.
/// Compare against the actual assigned transform, since a quaternion round
/// trip need not give the same floating-point bits.
struct StreamedScene {
    root: Gd<Node3D>,
    component: Gd<VoxelInstanceComponentGD>,
    transform: Transform3D,
    instance: BlockInstanceData,
}

impl StreamedInstanceNode {
    fn item_index(&self) -> usize {
        match self {
            Self::MultiMesh { item_index, .. }
            | Self::Scene { item_index, .. }
            | Self::Body { item_index, .. } => *item_index,
        }
    }
}

#[godot_api]
impl INode3D for VoxelInstancerGD {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            base,
            items: InstanceLibrary::new(),
            library_resource: None,
            library_identity: None,
            item_ids: Vec::new(),
            item_looks: Vec::new(),
            item_ground: Vec::new(),
            persistent_ids: None,
            persistence: InstancePersistence::default(),
            resident_mesh_size: DATA_BLOCK_SIZE,
            resolve_instance_stream: true,
            terrain_generation: 0,
            surface_removals: BTreeMap::new(),
            config: ScatterConfig::default(),
            uploaded_instances: Vec::new(),
            uploaded_scene_nodes: Vec::new(),
            instance_blocks: voxel_core::instancing::InstanceBlockMap::new(),
            streamed_nodes: HashMap::new(),
            scene_changed: Arc::default(),
            lod_update_cursor: 0,
            density_multiplier: 1.0,
            mesh_lod_update_budget: 500,
            mesh_lod_update_budget_microseconds: PhantomVar::default(),
            collision_update_budget: 500,
            collision_cursor: 0,
            colliders_on: HashSet::new(),
            fading: Vec::new(),
            fading_enabled_value: false,
            fading_duration_value: 0.3,
            library: PhantomVar::default(),
            up_mode: PhantomVar::default(),
            collision_update_budget_microseconds: PhantomVar::default(),
            fading_enabled: PhantomVar::default(),
            fading_duration: PhantomVar::default(),
            warned_no_surface: false,
            mesh_revision_seen: -1,
            block_mesh_revisions: HashMap::new(),
            wanted_blocks: HashSet::new(),
            wanted_revision: -1,
            removed_instances: HashMap::new(),
            scatter_settings_seen: (0, 1.0f32.to_bits()),
            debug_draw_enabled: false,
            debug_draw_flags: 0,
            debug_draw_node: None,
            debug_draw_stale: false,
            edited_blocks: HashSet::new(),
        }
    }

    fn ready(&mut self) {
        self.base_mut().set_process(true);
    }

    fn exit_tree(&mut self) {
        self.capture_pending_surface_edits();
        self.flush_instance_saves();
        self.resolve_instance_stream = true;
        self.terrain_generation = self.terrain_generation.wrapping_add(1);
    }

    fn process(&mut self, delta: f64) {
        // Editor hint: no streaming work unless the scene is running (the
        // parent terrain is likewise gated by `run_stream_in_editor`).
        if godot::classes::Engine::singleton().is_editor_hint() {
            return;
        }
        let _ = self.update_stream(false);
        self.advance_fading(delta);
    }
}

#[godot_api]
impl VoxelInstancerGD {
    /// Levels of detail the instancer supports.
    #[constant]
    const MAX_LOD: i64 = 8;

    /// Up is towards the positive Y axis.
    #[constant]
    const UP_MODE_POSITIVE_Y: i64 = 0;
    /// Up is opposite from the direction of the terrain's origin, for
    /// planet-shaped terrain.
    #[constant]
    const UP_MODE_SPHERE: i64 = 1;

    /// Debug draw flag: draw every block.
    #[constant]
    const DEBUG_DRAW_ALL_BLOCKS: i64 = 0;
    /// Debug draw flag: draw only edited blocks.
    #[constant]
    const DEBUG_DRAW_EDITED_BLOCKS: i64 = 1;
    /// Number of debug draw flags.
    #[constant]
    const DEBUG_DRAW_FLAGS_COUNT: i64 = 2;

    /// The library the items come from.
    #[func]
    fn get_library(&self) -> Option<Gd<crate::instance_library::VoxelInstanceLibraryGD>> {
        self.library_resource.clone()
    }

    /// Take the items from `library`. Its items are scattered from then on,
    /// each with what it shows: the meshes of a `VoxelInstanceLibraryMultiMeshItem`,
    /// the scene of a `VoxelInstanceLibrarySceneItem`. A change in the
    /// library or in one of its items is picked up by the next update. With
    /// no library, the items are the ones `add_item` made.
    #[func]
    fn set_library(
        &mut self,
        library: Option<Gd<crate::instance_library::VoxelInstanceLibraryGD>>,
    ) {
        self.drop_everything();
        self.library_resource = library.clone();
        // Without a library there are no items until `add_item` makes some.
        if library.is_none() {
            self.library_identity = None;
            self.items = InstanceLibrary::new();
            self.item_ids.clear();
            self.item_looks.clear();
            self.item_ground.clear();
            self.persistent_ids = None;
            self.resolve_instance_stream = true;
        }
    }

    /// How long one update of the mesh levels may take, in microseconds.
    #[func]
    fn get_mesh_lod_update_budget_microseconds(&self) -> i64 {
        self.mesh_lod_update_budget
    }

    #[func]
    fn set_mesh_lod_update_budget_microseconds(&mut self, micros: i64) {
        self.mesh_lod_update_budget = micros.max(0);
    }

    /// Where "up" is on the terrain: `UP_MODE_POSITIVE_Y` or `UP_MODE_SPHERE`.
    #[func]
    fn get_up_mode(&self) -> i64 {
        match self.config.up_mode {
            UpMode::PositiveY => Self::UP_MODE_POSITIVE_Y,
            UpMode::Sphere => Self::UP_MODE_SPHERE,
        }
    }

    /// Decide where "up" is on the terrain: `UP_MODE_POSITIVE_Y` upright
    /// towards +Y, as on a plane, or `UP_MODE_SPHERE` upright away from the
    /// origin, as on a planet. The instances that do not snap to the normal
    /// of their surface turn accordingly, at the next update; the others, and
    /// the ones removed on purpose, stay as they are. Another value is
    /// refused.
    #[func]
    fn set_up_mode(&mut self, mode: i64) {
        let up_mode = match mode {
            Self::UP_MODE_POSITIVE_Y => UpMode::PositiveY,
            Self::UP_MODE_SPHERE => UpMode::Sphere,
            _ => {
                godot_error!("VoxelInstancer.set_up_mode: the mode must be UP_MODE_POSITIVE_Y or UP_MODE_SPHERE");
                return;
            }
        };
        if self.config.up_mode == up_mode {
            return;
        }
        self.capture_pending_surface_edits();
        self.config.up_mode = up_mode;
        let block_size = self.parent_block_size();
        for (position, lod) in self.instance_blocks.keys().collect::<Vec<_>>() {
            self.scatter_block_again(position, lod, block_size);
        }
    }

    /// How long one update of the colliders an item limits to a distance may
    /// take, in microseconds.
    #[func]
    fn get_collision_update_budget_microseconds(&self) -> i64 {
        self.collision_update_budget
    }

    #[func]
    fn set_collision_update_budget_microseconds(&mut self, micros: i64) {
        self.collision_update_budget = micros.max(0);
    }

    /// Whether each MultiMesh fades in when its block loads and out when it
    /// unloads.
    #[func]
    fn get_fading_enabled(&self) -> bool {
        self.fading_enabled_value
    }

    #[func]
    fn set_fading_enabled(&mut self, enabled: bool) {
        self.fading_enabled_value = enabled;
    }

    /// How long a fade takes, in seconds.
    #[func]
    fn get_fading_duration(&self) -> f32 {
        self.fading_duration_value
    }

    /// Decide how long a fade takes, in seconds, between 0 and 5. A fade can
    /// still not be shorter than one ten-thousandth of a second.
    #[func]
    fn set_fading_duration(&mut self, duration: f32) {
        if !duration.is_finite() {
            godot_error!("VoxelInstancer.set_fading_duration: the duration must be a finite number of seconds");
            return;
        }
        self.fading_duration_value = duration.clamp(0.0, 5.0);
    }

    /// The instancer calls this at the end of the frame in which the body of
    /// an instance left its tree: the instance went with it.
    #[func]
    fn _body_released(
        &mut self,
        block: godot::builtin::Vector3i,
        lod: i64,
        item_id: i64,
        position: Vector3,
        terrain_generation: i64,
    ) {
        if terrain_generation != self.terrain_generation {
            return;
        }
        let block = Vector3i::new(block.x, block.y, block.z);
        let (Ok(lod), Some(item_index)) = (u8::try_from(lod), self.item_index_of(item_id)) else {
            return;
        };
        self.release_instance(
            block,
            lod,
            item_index,
            Vector3f::new(position.x, position.y, position.z),
        );
    }

    /// Add a scatter item (returns its index). Not while the node has a
    /// library: its items are the library's.
    #[func]
    fn add_item(&mut self, name: GString, density: f64, min_scale: f64, max_scale: f64) -> i32 {
        if self.library_resource.is_some() {
            godot_error!("VoxelInstancer.add_item: the items come from the library of the node");
            return -1;
        }
        let Ok(density) = validate_finite_f64(density) else {
            godot_error!("VoxelInstancer.add_item: density must be finite and f32-representable");
            return -1;
        };
        let Ok(min_scale) = validate_finite_f64(min_scale) else {
            godot_error!(
                "VoxelInstancer.add_item: minimum scale must be finite and f32-representable"
            );
            return -1;
        };
        let Ok(max_scale) = validate_finite_f64(max_scale) else {
            godot_error!(
                "VoxelInstancer.add_item: maximum scale must be finite and f32-representable"
            );
            return -1;
        };
        if density > 1.0 {
            godot_warn!(
                "VoxelInstancer.add_item: density is a probability per surface cell in 0..=1 (upstream uses per-square-meter density); clamping {density}"
            );
        }
        let item = voxel_core::instancing::InstanceLibraryItem {
            name: name.to_string(),
            density: density.min(1.0),
            min_scale,
            max_scale,
            ..Default::default()
        };
        let Ok(index) = i32::try_from(self.items.len()) else {
            godot_error!("VoxelInstancer.add_item: too many scatter items");
            return -1;
        };
        self.items.add_item(item);
        self.item_ids.push(index);
        self.item_looks
            .push(ItemLook::MultiMesh(MultiMeshLook::placeholder()));
        self.item_ground.push(GroundCheck::default());
        self.drop_everything();
        index
    }

    /// Assign the mesh this item shows. Assigning a mesh switches the item
    /// back to MultiMesh and clears its scene.
    #[func]
    fn set_item_mesh(&mut self, index: i32, mesh: Gd<Mesh>) {
        let Some(index) = self.own_item(index, "set_item_mesh") else {
            return;
        };
        if matches!(self.item_looks[index], ItemLook::Scene(_)) {
            self.item_looks[index] = ItemLook::MultiMesh(MultiMeshLook::placeholder());
        }
        if let ItemLook::MultiMesh(look) = &mut self.item_looks[index] {
            look.meshes = vec![Some(mesh)];
        }
        self.items.items[index].mesh_type = InstanceMeshType::MultiMesh;
        self.drop_everything();
    }

    /// Assign the scene instantiated per instance of this item: every
    /// scattered instance then spawns a real `Node3D` (the scene's root,
    /// placed at the instance) instead of joining a MultiMesh. Assigning a
    /// scene clears the item's mesh. Rejected, with one error, when the scene
    /// cannot be instantiated or its root is not a `Node3D`.
    #[func]
    fn set_item_scene(&mut self, index: i32, scene: Gd<PackedScene>) {
        let Some(index) = self.own_item(index, "set_item_scene") else {
            return;
        };
        if !scene_root_is_node3d(&scene) {
            godot_error!(
                "VoxelInstancer.set_item_scene: scene root must be a Node3D; assignment rejected"
            );
            return;
        }
        self.item_looks[index] = ItemLook::Scene(Some(scene));
        self.items.items[index].mesh_type = InstanceMeshType::Scene;
        self.drop_everything();
    }

    /// The scene assigned to an item, or `null` when it has none.
    #[func]
    fn get_item_scene(&self, index: i32) -> Option<Gd<PackedScene>> {
        match self
            .item_looks
            .get(usize::try_from(index).unwrap_or(usize::MAX))
        {
            Some(ItemLook::Scene(scene)) => scene.clone(),
            _ => None,
        }
    }

    /// Get the number of items.
    #[func]
    fn get_item_count(&self) -> i32 {
        i32::try_from(self.items.len()).unwrap_or(i32::MAX)
    }

    /// Set the random seed for scatter.
    #[func]
    fn set_seed(&mut self, seed: i64) {
        let Ok(seed) = u32::try_from(seed) else {
            godot_error!("VoxelInstancer.set_seed: seed must be between zero and u32::MAX");
            return;
        };
        self.config.seed = seed;
    }

    /// Generate instances from a VoxelBufferGD's surface: where the signed
    /// distances cross zero when the buffer holds any, else where air rests
    /// on block models. Returns the total instance count. The result replaces
    /// this node's children: MultiMesh items upload one
    /// `MultiMeshInstance3D` each, scene items spawn one `Node3D` per
    /// instance.
    #[func]
    fn scatter_from_buffer(&mut self, buffer: Gd<VoxelBufferGD>) -> i32 {
        if self.items.is_empty() {
            return 0;
        }
        if !self.density_multiplier.is_finite() {
            godot_error!("VoxelInstancer.scatter_from_buffer: density multiplier must be finite");
            return 0;
        }
        // Try to cast to VoxelBufferGD for direct field access.
        if let Ok(buf_gd) = buffer.clone().try_cast::<VoxelBufferGD>() {
            let bound = buf_gd.bind();
            // A buffer holding distances is a smooth one: the surface
            // follows them. Otherwise it is blocky.
            let holds_distances =
                bound.core_buffer().channel_depth(ChannelId::Sdf.index()) != ChannelDepth::Bit8;
            let (positions, normals) =
                crate::terrain::surface_points_of(bound.core_buffer(), holds_distances);
            drop(bound);
            drop(buf_gd);

            if positions.is_empty() {
                // The contract says the result replaces this node's children:
                // an emptied surface must clear the previous scatter, not
                // keep it rendering.
                self.clear_uploads();
                return 0;
            }

            let mut total = 0i64;
            let mut by_item: Vec<Vec<voxel_core::instancing::scatter::BlockInstanceData>> =
                Vec::new();
            for (idx, item) in self.items.items.iter().enumerate() {
                let Ok(seed_offset) = u32::try_from(idx) else {
                    godot_error!("VoxelInstancer.scatter_from_buffer: too many scatter items");
                    return 0;
                };
                let gen = RandomScatterGenerator {
                    density: item.density * self.density_multiplier,
                    min_scale: item.min_scale,
                    max_scale: item.max_scale,
                    snap_to_normal: item.snap_to_normal,
                };
                let result = gen.generate(&positions, &normals, seed_offset, &self.config);
                let Ok(count) = i64::try_from(result.len()) else {
                    godot_error!(
                        "VoxelInstancer.scatter_from_buffer: instance count exceeds i64 range"
                    );
                    return 0;
                };
                let Some(next_total) = total.checked_add(count) else {
                    godot_error!("VoxelInstancer.scatter_from_buffer: instance count overflow");
                    return 0;
                };
                total = next_total;
                by_item.push(result);
            }
            self.upload_scatter_instances(&by_item);
            return i32::try_from(total).unwrap_or(i32::MAX);
        }
        godot_error!("VoxelInstancer.scatter_from_buffer: argument must be a VoxelBuffer");
        0
    }

    /// Generate instances from dummy surface positions (test/debug).
    /// Returns the total instance count.
    #[func]
    fn scatter_test(&mut self, count: i32) -> i32 {
        let Ok(count) = validate_script_item_count(count) else {
            godot_error!("VoxelInstancer.scatter_test: count must fit the script allocation limit");
            return 0;
        };
        if self.items.is_empty() {
            return 0;
        }
        if !self.density_multiplier.is_finite() {
            godot_error!("VoxelInstancer.scatter_test: density multiplier must be finite");
            return 0;
        }
        let positions: Vec<Vector3f> = (0..count)
            .map(|i| Vector3f::new(i as f32, 0.0, 0.0))
            .collect();
        let normals = vec![Vector3f::new(0.0, 1.0, 0.0); count];
        let gen = RandomScatterGenerator {
            density: self.items.items[0].density * self.density_multiplier,
            min_scale: self.items.items[0].min_scale,
            max_scale: self.items.items[0].max_scale,
            snap_to_normal: true,
        };
        let result = gen.generate(&positions, &normals, 0, &self.config);
        self.upload_scatter_instances(std::slice::from_ref(&result));
        i32::try_from(result.len()).unwrap_or(i32::MAX)
    }

    /// Stream instances for every currently paged mesh block of a parent
    /// `VoxelTerrain` / `VoxelLodTerrain`. Called from `_process`; also
    /// available as a one-shot from GDScript.
    #[func]
    fn sync_stream(&mut self) -> i32 {
        self.update_stream(true)
    }

    fn update_stream(&mut self, explicit: bool) -> i32 {
        self.take_library_if_changed();
        if self.items.is_empty() || !self.density_multiplier.is_finite() {
            return self.resident_count();
        }
        let Some(revision) = self.parent_mesh_revision() else {
            return self.resident_count();
        };
        if self.resolve_instance_stream {
            self.drop_everything();
            let stream = self
                .persistent_ids
                .as_ref()
                .and_then(|_| self.parent_instance_stream());
            if stream
                .as_ref()
                .is_some_and(|stream| !stream.supports_instance_blocks())
            {
                godot_warn!("VoxelInstancer: the assigned terrain stream does not support instance blocks. Persistent items will respawn on reload.");
            }
            if let Err(error) = self.persistence.set_stream(stream) {
                godot_error!("VoxelInstancer could not flush instance saves: {error}");
                return self.resident_count();
            }
            self.persistence.set_blocky_tops(!self.parent_is_smooth());
            self.resolve_instance_stream = false;
        }
        // The seed and the density multiplier decide every scatter: a change
        // of either starts over, rather than waiting for blocks to reload.
        let settings = (self.config.seed, self.density_multiplier.to_bits());
        if settings != self.scatter_settings_seen {
            self.scatter_settings_seen = settings;
            if !self.instance_blocks.is_empty() {
                self.drop_everything();
            }
        }
        if explicit
            || !self.surface_removals.is_empty()
            || self.scene_changed.load(Ordering::Relaxed)
        {
            self.capture_instance_changes(None);
        }
        self.present_surface_removals();
        self.scatter_edited_blocks(revision);
        // The wanted set is only taken again when a mesh block came, changed
        // or left: an idle frame costs one comparison.
        if revision != self.wanted_revision {
            let block_size = self.parent_block_size();
            self.resident_mesh_size = block_size;
            self.wanted_revision = revision;
            self.wanted_blocks = self.parent_mesh_locations().into_iter().flatten().collect();
            // Deterministic order for both lists: HashMap iteration would
            // leak random ordering into the scene-tree child order.
            let mut stale: Vec<(Vector3i, u8)> = self
                .instance_blocks
                .keys()
                .filter(|(pos, lod)| !self.wanted_blocks.contains(&(pos.x, pos.y, pos.z, *lod)))
                .collect();
            stale.sort_unstable_by_key(|(pos, lod)| (pos.x, pos.y, pos.z, *lod));
            let has_scenes = self.has_scene_items();
            let has_bodies = self.has_persistent_bodies();
            for (pos, lod) in stale {
                let key = (pos.x, pos.y, pos.z, lod);
                if has_scenes {
                    self.capture_scene_block(key, block_size);
                }
                if has_bodies {
                    self.capture_body_releases(key, block_size);
                }
                self.unload_instance_block(pos, lod);
            }
            // The instancer spawns in the finest blocks only.
            let mut missing: Vec<(Vector3i, u8)> = self
                .wanted_blocks
                .iter()
                .filter(|(.., lod)| *lod == 0)
                .map(|(x, y, z, lod)| (Vector3i::new(*x, *y, *z), *lod))
                .filter(|(pos, lod)| !self.instance_blocks.contains(*pos, *lod))
                .collect();
            missing.sort_unstable_by_key(|(pos, lod)| (pos.x, pos.y, pos.z, *lod));
            for (pos, lod) in missing {
                self.load_instance_block(pos, lod, block_size);
            }
        }
        self.update_mesh_lods();
        self.update_collision_distances();
        self.redraw_debug();
        self.resident_count()
    }

    /// Number of resident streamed instance blocks.
    #[func]
    fn get_streamed_block_count(&self) -> i32 {
        i32::try_from(self.instance_blocks.len()).unwrap_or(i32::MAX)
    }

    /// Number of instances across all streamed blocks.
    #[func]
    fn get_streamed_instance_count(&self) -> i32 {
        i32::try_from(self.instance_blocks.instance_count()).unwrap_or(i32::MAX)
    }

    /// Number of instance blocks the instancer holds.
    #[func]
    fn debug_get_block_count(&self) -> i64 {
        self.instance_blocks.len() as i64
    }

    /// How many instances each item has over the blocks the instancer holds:
    /// `{item id: count}`.
    #[func]
    fn debug_get_instance_counts(&self) -> VarDictionary {
        let mut counts: BTreeMap<i32, i64> = BTreeMap::new();
        for (position, lod) in self.instance_blocks.keys() {
            let Some(block) = self.instance_blocks.get(position, lod) else {
                continue;
            };
            for instance in &block.instances {
                if let Some(id) = self.item_ids.get(instance.item_index as usize) {
                    *counts.entry(*id).or_insert(0) += 1;
                }
            }
        }
        let mut dict = VarDictionary::new();
        for (id, count) in counts {
            dict.set(&id.to_variant(), &count.to_variant());
        }
        dict
    }

    /// What the instancer holds in the block under `world_position` for the
    /// item `item_id`: `lod_index`, `aabb`, `grid_position` and `allocated`
    /// always; then `mesh_lod`, the `instances` as transforms, the `bodies`
    /// and the `scenes` when the block is allocated. The transforms come
    /// from what the instancer generated, so they read the same with and
    /// without a renderer.
    #[func]
    fn debug_get_block_infos(&self, world_position: Vector3, item_id: i64) -> VarDictionary {
        let mut dict = VarDictionary::new();
        let Some(item_index) = self.item_index_of(item_id) else {
            godot_error!("VoxelInstancer.debug_get_block_infos: invalid item id {item_id}");
            return dict;
        };
        let Ok(block_size) = u32::try_from(self.parent_block_size().max(1)) else {
            return dict;
        };
        let shift = block_size.trailing_zeros();
        let floored = |value: f32| value.floor() as i32;
        let block_position = Vector3i::new(
            floored(world_position.x),
            floored(world_position.y),
            floored(world_position.z),
        ) >> shift;
        // A position far outside the world saturates instead of overflowing.
        let scaled = |value: i32| value.checked_mul(block_size as i32).unwrap_or(i32::MAX);
        let origin = Vector3i::new(
            scaled(block_position.x),
            scaled(block_position.y),
            scaled(block_position.z),
        );
        dict.set("lod_index", &0_i64.to_variant());
        dict.set(
            "aabb",
            &Aabb::new(
                Vector3::new(origin.x as f32, origin.y as f32, origin.z as f32),
                Vector3::splat(block_size as f32),
            )
            .to_variant(),
        );
        dict.set(
            "grid_position",
            &godot::builtin::Vector3i::new(block_position.x, block_position.y, block_position.z)
                .to_variant(),
        );
        let key = (block_position.x, block_position.y, block_position.z, 0);
        let allocated = self.instance_blocks.contains(block_position, 0);
        dict.set("allocated", &allocated.to_variant());
        if !allocated {
            return dict;
        }
        let mesh_lod = self
            .streamed_nodes
            .get(&key)
            .and_then(|nodes| {
                nodes.iter().find_map(|node| match node {
                    StreamedInstanceNode::MultiMesh {
                        item_index: index,
                        level,
                        ..
                    } if *index == item_index => Some(*level as i64),
                    _ => None,
                })
            })
            .unwrap_or(0);
        dict.set("mesh_lod", &mesh_lod.to_variant());
        let mut instances = VarArray::new();
        if let Some(block) = self.instance_blocks.get(block_position, 0) {
            for instance in block
                .instances
                .iter()
                .filter(|instance| instance.item_index as usize == item_index)
            {
                instances.push(&instance_transform(instance).to_variant());
            }
        }
        dict.set("instances", &instances);
        let scenes: VarArray = self
            .streamed_nodes
            .get(&key)
            .map(|nodes| {
                nodes
                    .iter()
                    .filter(|node| {
                        matches!(node, StreamedInstanceNode::Scene { .. })
                            && node.item_index() == item_index
                    })
                    .filter_map(|node| match node {
                        StreamedInstanceNode::Scene { scene, .. } => scene
                            .root
                            .is_instance_valid()
                            .then(|| scene.root.to_variant()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        // The collider nodes of the item in the block.
        let bodies: VarArray = self
            .streamed_nodes
            .get(&key)
            .map(|nodes| {
                nodes
                    .iter()
                    .filter(|node| node.item_index() == item_index)
                    .filter_map(|node| match node {
                        // One freed by the user has left already.
                        StreamedInstanceNode::Body { body, .. } => {
                            body.is_instance_valid().then(|| body.to_variant())
                        }
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        dict.set("bodies", &bodies);
        dict.set("scenes", &scenes);
        dict
    }

    /// Show or hide the debug draw of the node: the boxes of its blocks, as
    /// the draw flags say. Off by default.
    #[func]
    fn debug_set_draw_enabled(&mut self, enabled: bool) {
        self.debug_draw_enabled = enabled;
        self.debug_draw_stale = true;
        self.redraw_debug();
    }

    /// Whether the debug draw shows.
    #[func]
    fn debug_is_draw_enabled(&self) -> bool {
        self.debug_draw_enabled
    }

    /// Set one of the draw flags: `DEBUG_DRAW_ALL_BLOCKS` draws a box around
    /// every block the node holds, `DEBUG_DRAW_EDITED_BLOCKS` around those an
    /// edit of the terrain scattered again (green) and those with a removal
    /// nothing saved (yellow).
    #[func]
    fn debug_set_draw_flag(&mut self, flag: i64, enabled: bool) {
        let Some(bit) = Self::draw_flag_bit(flag) else {
            godot_error!(
                "VoxelInstancer.debug_set_draw_flag: flag must be one of the DEBUG_DRAW_* constants"
            );
            return;
        };
        if enabled {
            self.debug_draw_flags |= bit;
        } else {
            self.debug_draw_flags &= !bit;
        }
        self.debug_draw_stale = true;
        self.redraw_debug();
    }

    /// Whether a draw flag is set.
    #[func]
    fn debug_get_draw_flag(&self, flag: i64) -> bool {
        match Self::draw_flag_bit(flag) {
            Some(bit) => self.debug_draw_flags & bit != 0,
            None => {
                godot_error!(
                    "VoxelInstancer.debug_get_draw_flag: flag must be one of the DEBUG_DRAW_* constants"
                );
                false
            }
        }
    }

    /// Save what the node shows as a scene, at `fpath`: a root named
    /// `VoxelInstancerRoot` with one child per MultiMesh item, holding a
    /// `MultiMeshInstance3D` per block of its instances, with the mesh and
    /// the look of the item. The meshes are bundled in the file. Scene items
    /// are left out, as upstream does.
    #[func]
    fn debug_dump_as_scene(&self, fpath: GString) {
        if fpath.is_empty() {
            godot_error!("VoxelInstancer.debug_dump_as_scene: a file path is required");
            return;
        }
        let root = self.dump_nodes();
        let error = crate::debug_draw::save_scene_tree(root.upcast::<Node>(), &fpath);
        if error.ord() != 0 {
            godot_error!(
                "VoxelInstancer.debug_dump_as_scene: the scene could not be saved (error {})",
                error.ord()
            );
        }
    }

    /// Remove every instance whose origin is inside the sphere. `center` is
    /// in the node's own coordinates. What the item of each removed instance
    /// asks for happens to it. The removal survives terrain edits while the
    /// block is loaded. A persistent item's removal is also saved when its
    /// parent has a stream that supports instances.
    #[func]
    fn remove_instances_in_sphere(&mut self, center: Vector3, radius: f64) {
        if !center.is_finite() || !radius.is_finite() || radius < 0.0 {
            godot_error!(
                "VoxelInstancer.remove_instances_in_sphere: center and radius must be finite, and the radius not negative"
            );
            return;
        }
        self.capture_instance_changes(None);
        let center = Vector3f::new(center.x, center.y, center.z);
        let radius_squared = (radius * radius) as f32;
        let (changed, removed) = self.instance_blocks.retain_instances(|instance| {
            v3::length_squared(instance.position - center) >= radius_squared
        });
        let block_size = self.parent_block_size();
        let mut modified_layers = HashMap::<BlockKey, HashSet<(usize, Vector3i)>>::new();
        // What was removed on purpose must not come back when its block is
        // scattered again, as after an edit of the terrain next to it.
        for removed in &removed {
            let key = (
                removed.position_in_blocks.x,
                removed.position_in_blocks.y,
                removed.position_in_blocks.z,
                removed.lod_index,
            );
            self.removed_instances
                .entry(key)
                .or_default()
                .insert(instance_key(&removed.instance));
            let index = removed.instance.item_index as usize;
            if self.persistence.is_enabled() && self.persistent_id(index).is_some() {
                let data = self.persistence.data_position(
                    removed.position_in_blocks,
                    block_size,
                    removed.lod_index,
                    removed.instance.position,
                );
                modified_layers
                    .entry(key)
                    .or_default()
                    .insert((index, data));
            }
        }
        for (position, lod) in changed {
            let key = (position.x, position.y, position.z, lod);
            if let Some(nodes) = self.streamed_nodes.remove(&key) {
                self.free_streamed_nodes(nodes, false);
            }
            let Some(block) = self.instance_blocks.get(position, lod) else {
                continue;
            };
            let by_item = bucket_instances_by_item(&block.instances, self.items.len());
            if let Some(layers) = modified_layers.remove(&key) {
                for (index, data) in layers {
                    self.record_instance_layer(data, lod, block_size, index, &by_item[index]);
                }
            }
            let nodes = self.upload_block_instances(position, lod, &by_item, false);
            self.streamed_nodes.insert(key, nodes);
        }
        for item_index in 0..self.items.len() {
            let of_item: Vec<BlockInstanceData> = removed
                .iter()
                .filter(|removed| removed.instance.item_index as usize == item_index)
                .map(|removed| removed.instance)
                .collect();
            self.announce_removals(item_index, &of_item);
        }
        // The blocks with a removal show in the debug draw.
        self.debug_draw_stale |= !removed.is_empty();
    }
}

impl VoxelInstancerGD {
    /// Free the children created by the last one-shot scatter. Nodes are
    /// removed from the tree before `queue_free` so same-frame re-scatters
    /// never present two generations as siblings (Godot would otherwise
    /// auto-mangle the new children's names for the rest of the frame).
    fn clear_uploads(&mut self) {
        let mut instances = std::mem::take(&mut self.uploaded_instances);
        let mut scenes = std::mem::take(&mut self.uploaded_scene_nodes);
        for mut old in instances.drain(..) {
            self.base_mut().remove_child(&old);
            old.queue_free();
        }
        for mut old in scenes.drain(..) {
            if !old.is_instance_valid() || old.get_parent() != Some(self.to_gd().upcast()) {
                continue;
            }
            self.base_mut().remove_child(&old);
            old.queue_free();
        }
    }

    fn upload_scatter_instances(&mut self, by_item: &[Vec<BlockInstanceData>]) {
        self.clear_uploads();
        for (item_index, instances) in by_item.iter().enumerate() {
            if instances.is_empty() {
                continue;
            }
            if let Some(ItemLook::Scene(scene)) = self.item_looks.get(item_index) {
                let Some(scene) = scene.clone() else {
                    continue;
                };
                for (root, _) in instantiate_scene_nodes(
                    &scene,
                    &format!("scatter_scene_{item_index}"),
                    instances,
                ) {
                    self.base_mut().add_child(&root);
                    self.uploaded_scene_nodes.push(root);
                }
                continue;
            }
            let mesh = self.mesh_at(item_index, 0);
            let mut node =
                self.multimesh_node(mesh, instances, &format!("scatter_item_{item_index}"));
            self.apply_look(item_index, &mut node);
            self.base_mut().add_child(&node);
            self.uploaded_instances.push(node);
        }
    }

    fn parent_mesh_locations(&self) -> Option<Vec<(i32, i32, i32, u8)>> {
        let parent = self.base().get_parent()?;
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            return Some(unpack_mesh_locations(
                terrain.bind().get_mesh_block_locations(),
            ));
        }
        if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
            return Some(unpack_mesh_locations(
                terrain.bind().get_mesh_block_locations(),
            ));
        }
        None
    }

    /// Whether the parent terrain's surface is made of distances rather than
    /// block models. So is a terrain that is not there yet.
    fn parent_is_smooth(&self) -> bool {
        let Some(parent) = self.base().get_parent() else {
            return true;
        };
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            return terrain.bind().surface_is_smooth();
        }
        if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
            return terrain.bind().surface_is_smooth();
        }
        true
    }

    /// Whether the parent terrain's block at `position` holds voxel data.
    fn parent_block_has_models(&self, position: Vector3i) -> bool {
        let Some(parent) = self.base().get_parent() else {
            return false;
        };
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            return terrain.bind().block_has_models(position);
        }
        if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
            return terrain.bind().block_has_models(position);
        }
        false
    }

    fn parent_mesh_revision(&self) -> Option<i64> {
        let parent = self.base().get_parent()?;
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            let terrain = terrain.bind();
            terrain.core()?;
            return Some(terrain.get_mesh_revision());
        }
        if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
            let terrain = terrain.bind();
            terrain.core()?;
            return Some(terrain.get_mesh_revision());
        }
        None
    }

    fn parent_instance_stream(&self) -> Option<Arc<dyn VoxelStream>> {
        let parent = self.base().get_parent()?;
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            let terrain = terrain.bind();
            terrain.get_stream()?;
            return Some(terrain.core()?.stream().clone());
        }
        let terrain = parent
            .try_cast::<crate::lod_terrain::VoxelLodTerrainGD>()
            .ok()?;
        let terrain = terrain.bind();
        terrain.get_stream()?;
        Some(terrain.core()?.stream().clone())
    }

    /// The first half of [`Self::prepare_mesh_grid_change`]: the edits of
    /// this instancer reach its stream, and nothing else changes. The
    /// terrain asks every instancer first, so that a write that fails
    /// leaves the others as they were.
    pub(crate) fn flush_for_mesh_grid_change(&mut self, old_size: i32) -> bool {
        self.capture_instance_changes(Some(old_size));
        self.flush_instance_saves().succeeded
    }

    /// Called by the terrain after forwarding pending surface edits. Its
    /// setter still holds the parent borrow, so neither query it nor run
    /// scene exit callbacks here. A failed write keeps the old grid alive.
    pub(crate) fn prepare_mesh_grid_change(&mut self, old_size: i32) -> bool {
        if !self.flush_for_mesh_grid_change(old_size) {
            return false;
        }
        // Keep the stream available for edits made before the next process
        // tick. Only the mapping from mesh blocks to its data blocks changes.
        if self.persistence.is_enabled() {
            for (position, lod) in self.instance_blocks.keys() {
                if let Err(error) = self.persistence.unload_mesh(position, lod, old_size) {
                    godot_error!("VoxelInstancer could not unload an instance block: {error}");
                    return false;
                }
            }
        }

        // Stale deferred body releases must not hit a new block at the same
        // coordinates. Fading-out nodes have already left streamed_nodes.
        self.terrain_generation = self.terrain_generation.wrapping_add(1);
        for mut fade in self.fading.drain(..) {
            if !fade.appearing && fade.node.is_instance_valid() {
                fade.node.queue_free();
            }
        }
        for node in std::mem::take(&mut self.streamed_nodes)
            .into_values()
            .flatten()
        {
            if let Some(mut old) = self.detach_streamed_node(node, false) {
                if old.is_instance_valid() && !old.is_queued_for_deletion() {
                    old.queue_free();
                }
            }
        }
        if let Some(mut debug) = self.debug_draw_node.take() {
            if debug.is_instance_valid() {
                debug.queue_free();
            }
        }

        self.instance_blocks = Default::default();
        self.surface_removals.clear();
        self.removed_instances.clear();
        self.block_mesh_revisions.clear();
        self.wanted_blocks.clear();
        self.edited_blocks.clear();
        self.colliders_on.clear();
        self.debug_draw_stale = true;
        self.lod_update_cursor = 0;
        self.collision_cursor = 0;
        self.wanted_revision = -1;
        self.mesh_revision_seen = -1;
        true
    }

    pub(crate) fn flush_instance_saves(&mut self) -> crate::terrain::SaveFlushOutcome {
        let (total_tasks, errors) = self.persistence.flush();
        let succeeded = errors.is_empty();
        for error in errors {
            godot_error!("VoxelInstancer could not save an instance block: {error}");
        }
        crate::terrain::SaveFlushOutcome {
            total_tasks,
            succeeded,
        }
    }

    /// The revision the parent terrain's mesh block was last meshed at.
    fn parent_mesh_block_revision(&self, position: Vector3i, lod: u8) -> Option<u64> {
        let parent = self.base().get_parent()?;
        let edited_empty = |core: &voxel_core::terrain::VoxelTerrainCore| {
            // An edit can remove all geometry. In that case the terrain
            // deallocates its render node while the empty mesh is still
            // accepted by the paging core.
            if !self.persistence.is_enabled() || lod >= core.lod_count() {
                return None;
            }
            let entry = core.mesh_blocks_at_lod(lod).get(&position)?;
            (!entry.has_geometry)
                .then_some(entry.applied_revision)
                .flatten()
        };
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            let terrain = terrain.bind();
            return terrain
                .mesh_block_revision(position, lod)
                .or_else(|| terrain.core().and_then(edited_empty));
        }
        if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
            let terrain = terrain.bind();
            return terrain
                .mesh_block_revision(position, lod)
                .or_else(|| terrain.core().and_then(edited_empty));
        }
        None
    }

    fn has_persistent_bodies(&self) -> bool {
        self.persistence.is_enabled() && self.item_looks.iter().enumerate().any(|(index, look)| {
            self.persistent_id(index).is_some()
                && matches!(look, ItemLook::MultiMesh(look) if !look.collision.shapes.is_empty())
        })
    }

    /// The deferred release can arrive after a save or even after teardown.
    /// Check persistent bodies at those boundaries and leave the visual update
    /// and any callbacks to the same queue as terrain removals.
    fn capture_body_releases(&mut self, key: BlockKey, size: i32) {
        let Some(nodes) = self.streamed_nodes.get(&key) else {
            return;
        };
        let mut released = HashSet::new();
        for node in nodes {
            let StreamedInstanceNode::Body {
                item_index,
                body,
                position,
            } = node
            else {
                continue;
            };
            if self.persistent_id(*item_index).is_some()
                && (!body.is_instance_valid()
                    || body.is_queued_for_deletion()
                    || body.get_parent() != Some(self.to_gd().upcast()))
            {
                released.insert((*item_index as u32, instance_position_key(*position)));
            }
        }
        if released.is_empty() {
            return;
        }
        let position = Vector3i::new(key.0, key.1, key.2);
        let Some(block) = self.instance_blocks.get_mut(position, key.3) else {
            return;
        };
        let edits: Vec<_> = block
            .instances
            .iter()
            .enumerate()
            .filter(|(_, instance)| released.remove(&instance_key(instance)))
            .map(|(index, _)| (index, None))
            .collect();
        if edits.is_empty() {
            return;
        }
        let removed = self.persistence.edit_instances(
            block,
            size,
            self.persistent_ids.as_deref().unwrap_or_default(),
            &edits,
        );
        self.removed_instances
            .entry(key)
            .or_default()
            .extend(removed.iter().map(instance_key));
        self.surface_removals
            .entry(key)
            .or_default()
            .extend(removed);
        self.debug_draw_stale = true;
    }

    fn has_scene_items(&self) -> bool {
        self.item_looks
            .iter()
            .any(|look| matches!(look, ItemLook::Scene(Some(_))))
    }

    /// The terrain passes its block size while borrowed. Never call it back
    /// in that case. Ordinary paging checks only the affected blocks.
    fn capture_instance_changes(&mut self, size: Option<i32>) {
        self.scene_changed.store(false, Ordering::Relaxed);
        let has_scenes = self.has_scene_items();
        let has_bodies = self.has_persistent_bodies();
        if !has_scenes && !has_bodies {
            return;
        }
        let size = size.unwrap_or_else(|| self.parent_block_size());
        for key in self.streamed_nodes.keys().copied().collect::<Vec<_>>() {
            if has_scenes {
                self.capture_scene_block(key, size);
            }
            if has_bodies {
                self.capture_body_releases(key, size);
            }
        }
    }

    fn capture_scene_block(&mut self, key: BlockKey, size: i32) {
        let owner = self.to_gd().upcast::<Node>();
        let position = Vector3i::new(key.0, key.1, key.2);
        let Some(nodes) = self.streamed_nodes.get_mut(&key) else {
            return;
        };
        let Some(block) = self.instance_blocks.get_mut(position, key.3) else {
            return;
        };
        // Both collections are in item order. Surface edits may have
        // removed instances whose roots await the next tree update.
        let mut cursor = 0;
        let mut edits = Vec::new();
        nodes.retain_mut(|node| {
            let StreamedInstanceNode::Scene { scene, .. } = node else {
                return true;
            };
            while block
                .instances
                .get(cursor)
                .is_some_and(|instance| instance.item_index < scene.instance.item_index)
            {
                cursor += 1;
            }
            if block.instances.get(cursor) != Some(&scene.instance) {
                return true;
            }
            let index = cursor;
            cursor += 1;
            if !scene.root.is_instance_valid()
                || scene.root.is_queued_for_deletion()
                || scene.root.get_parent().as_ref() != Some(&owner)
                || !scene.component.is_instance_valid()
                || scene.component.is_queued_for_deletion()
                || !scene.component.bind().is_attached()
            {
                if scene.component.is_instance_valid() {
                    scene.component.bind_mut().detach();
                }
                edits.push((index, None));
                return false;
            }
            let transform = scene.root.get_transform();
            if transform != scene.transform {
                scene.transform = transform;
                if let Some(instance) = scene_instance(
                    crate::voxel_tool::to_core_transform(transform),
                    scene.instance.item_index,
                ) {
                    scene.instance = instance;
                    edits.push((index, Some(instance)));
                } else {
                    godot_warn!(
                        "VoxelInstancer: scene transforms require a finite position, rotation \
                         and uniform scale. Keeping the last supported transform."
                    );
                }
            }
            true
        });
        if edits.is_empty() {
            return;
        }
        let removed = self.persistence.edit_instances(
            block,
            size,
            self.persistent_ids.as_deref().unwrap_or_default(),
            &edits,
        );
        if !removed.is_empty() {
            self.removed_instances
                .entry(key)
                .or_default()
                .extend(removed.iter().map(instance_key));
            self.debug_draw_stale = true;
        }
    }

    /// Read live scene transforms before grounding instances in the new
    /// voxel data. Defer tree mutations and scripts until the parent returns.
    pub(crate) fn capture_surface_edits(
        &mut self,
        core: &VoxelTerrainCore,
        smooth: bool,
        edits: &HashSet<Vector3i>,
    ) {
        if self.resolve_instance_stream || !self.persistence.is_enabled() {
            return;
        }
        // The parent may have switched grids before the first mesh arrives.
        self.resident_mesh_size = core.mesh_block_size();
        self.capture_instance_changes(Some(self.resident_mesh_size));
        if edits.is_empty() {
            return;
        }
        let Some(ids) = &self.persistent_ids else {
            return;
        };
        let data = core.data();
        let size = data.block_size() as i32;
        for &position in edits {
            if !data.block_has_voxels(position, 0) {
                continue;
            }
            let surface: HashSet<_> =
                crate::terrain::surface_points_from_core(core, position, size, smooth)
                    .0
                    .into_iter()
                    .map(instance_position_key)
                    .collect();
            let mesh = mesh_position(position, self.resident_mesh_size);
            let block = self.instance_blocks.get_mut(mesh, 0);
            let resident = block.is_some();
            let result = self.persistence.edit_surface(
                position,
                self.resident_mesh_size,
                ids,
                block,
                !surface.is_empty(),
                |instance| {
                    if surface.contains(&instance_position_key(instance.position)) {
                        return true;
                    }
                    smooth
                        && self
                            .item_ground
                            .get(instance.item_index as usize)
                            .is_none_or(|ground| {
                                crate::terrain::interpolated_sdf(
                                    &data,
                                    instance.position + instance.up_axis() * ground.offset,
                                )
                                .is_none_or(|sdf| sdf <= ground.threshold)
                            })
                },
            );
            match result {
                Ok(removed) if !removed.is_empty() || !resident => {
                    let key = (mesh.x, mesh.y, mesh.z, 0);
                    self.surface_removals
                        .entry(key)
                        .or_default()
                        .extend(removed);
                }
                Ok(_) => {}
                Err(error) => {
                    godot_error!("VoxelInstancer could not read edited instances: {error}")
                }
            }
        }
    }

    /// The node can leave the tree or reset its scatter before the terrain
    /// processes this frame's edits. Leave them pending for its other children.
    fn capture_pending_surface_edits(&mut self) {
        self.capture_instance_changes(None);
        if self.resolve_instance_stream || !self.persistence.is_enabled() {
            return;
        }
        let Some(parent) = self.base().get_parent() else {
            return;
        };
        let mut capture = |core: Option<&VoxelTerrainCore>, smooth| {
            if let Some(core) = core {
                if let Some(edits) = core.edited_surface_blocks() {
                    self.capture_surface_edits(core, smooth, edits);
                }
            }
        };
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            let terrain = terrain.bind();
            capture(terrain.core(), terrain.surface_is_smooth());
        } else if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
            let terrain = terrain.bind();
            capture(terrain.core(), terrain.surface_is_smooth());
        }
    }

    fn present_surface_removals(&mut self) {
        for (key, removed) in std::mem::take(&mut self.surface_removals) {
            let position = Vector3i::new(key.0, key.1, key.2);
            let Some(block) = self.instance_blocks.get(position, key.3) else {
                // There may never be a render node to trigger a normal unload.
                if let Err(error) =
                    self.persistence
                        .unload_mesh(position, key.3, self.resident_mesh_size)
                {
                    godot_error!("VoxelInstancer could not save an exposed block: {error}");
                }
                continue;
            };
            let by_item = bucket_instances_by_item(&block.instances, self.items.len());
            if let Some(nodes) = self.streamed_nodes.remove(&key) {
                self.free_streamed_nodes(nodes, false);
            }
            let nodes = self.upload_block_instances(position, key.3, &by_item, false);
            self.streamed_nodes.insert(key, nodes);
            for (index, lost) in bucket_instances_by_item(&removed, self.items.len())
                .iter()
                .enumerate()
            {
                self.announce_removals(index, lost);
            }
        }
    }

    /// Whether the ground an instance stands on is still there, for an item
    /// of a terrain of distances: the distance is read a little along the
    /// instance's up axis, as its item says, and counts as air beyond what
    /// the item accepts. `None` when the terrain holds no distances to tell.
    fn still_grounded(&self, instance: &BlockInstanceData) -> Option<bool> {
        let ground = self.item_ground.get(instance.item_index as usize)?;
        // Where the instance's up axis points.
        let up = instance.up_axis();
        let position = Vector3f::new(
            instance.position.x + up.x * ground.offset,
            instance.position.y + up.y * ground.offset,
            instance.position.z + up.z * ground.offset,
        );
        let parent = self.base().get_parent()?;
        let distance =
            if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
                terrain.bind().interpolated_sdf(position)
            } else if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
                terrain.bind().interpolated_sdf(position)
            } else {
                None
            };
        distance.map(|sdf| sdf <= ground.threshold)
    }

    fn parent_block_size(&self) -> i32 {
        if !self.resolve_instance_stream && self.wanted_revision != -1 {
            return self.resident_mesh_size;
        }
        let Some(parent) = self.base().get_parent() else {
            return 16;
        };
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            return terrain.bind().get_mesh_block_size().max(1);
        }
        if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
            return terrain.bind().get_mesh_block_size().max(1);
        }
        16
    }

    fn parent_surface_points(
        &self,
        position: Vector3i,
        block_size: i32,
    ) -> (Vec<Vector3f>, Vec<Vector3f>) {
        let Some(parent) = self.base().get_parent() else {
            return (Vec::new(), Vec::new());
        };
        if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
            return terrain
                .bind()
                .surface_points_for_block(position, block_size);
        }
        if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
            return terrain
                .bind()
                .surface_points_for_block(position, block_size);
        }
        (Vec::new(), Vec::new())
    }

    /// The viewers of the parent terrain, where they stand in its voxels,
    /// and how far the terrain loads its finest blocks around them.
    fn parent_viewers(&self) -> (Vec<Vector3f>, f32) {
        let Some(parent) = self.base().get_parent() else {
            return (Vec::new(), 0.0);
        };
        let Ok(space) = parent.clone().try_cast::<Node3D>() else {
            return (Vec::new(), 0.0);
        };
        let (nodes, distance_cap, fixed_lod) =
            if let Ok(terrain) = parent.clone().try_cast::<crate::terrain::VoxelTerrain>() {
                let terrain = terrain.bind();
                (
                    terrain.viewer_nodes(),
                    terrain.max_view_distance_voxels(),
                    true,
                )
            } else if let Ok(terrain) = parent.try_cast::<crate::lod_terrain::VoxelLodTerrainGD>() {
                let terrain = terrain.bind();
                (
                    terrain.viewer_nodes(),
                    terrain.finest_lod_distance_voxels(),
                    false,
                )
            } else {
                return (Vec::new(), 0.0);
            };
        let to_terrain = space.get_global_transform().affine_inverse();
        let mut viewers = Vec::with_capacity(nodes.len());
        let mut distance = 0.0f32;
        for node in nodes {
            let viewer = node.bind();
            let position = to_terrain * viewer.get_world_position();
            viewers.push(Vector3f::new(position.x, position.y, position.z));
            // How far the terrain loads its finest blocks around a viewer.
            // The terrain never loads further than its own maximum, and a
            // terrain of several levels has the distance of its finest one.
            let reach = if fixed_lod {
                viewer.view_distance_voxels().min(distance_cap)
            } else {
                distance_cap
            };
            distance = distance.max(reach.max(0) as f32);
        }
        (viewers, distance)
    }

    /// How many instances the blocks of the node hold.
    fn resident_count(&self) -> i32 {
        i32::try_from(self.instance_blocks.instance_count()).unwrap_or(i32::MAX)
    }

    /// The index of the item whose id is `item_id`, or `None` with an error.
    fn item_index_of(&self, item_id: i64) -> Option<usize> {
        let id = i32::try_from(item_id).ok()?;
        let index = self.item_ids.iter().position(|item| *item == id)?;
        Some(index)
    }

    /// The index of the item `index` made by `add_item`, when the node has
    /// no library and `index` is one of its items.
    fn own_item(&self, index: i32, caller: &str) -> Option<usize> {
        if self.library_resource.is_some() {
            godot_error!("VoxelInstancer.{caller}: the items come from the library of the node");
            return None;
        }
        let index = usize::try_from(index)
            .ok()
            .filter(|index| *index < self.items.len());
        if index.is_none() {
            godot_error!("VoxelInstancer.{caller}: index is out of range");
        }
        index
    }

    /// Take the items of the library again when it or one of them changed.
    fn take_library_if_changed(&mut self) {
        let Some(library) = self.library_resource.clone() else {
            return;
        };
        let (identity, items, looks, grounds) = read_library(&library);
        if self.library_identity.as_ref() == Some(&identity) {
            return;
        }
        self.drop_everything();
        let persistent_ids: Vec<_> = identity
            .0
            .iter()
            .map(|item| {
                (item.persistent && item.lod_index == 0)
                    .then(|| u16::try_from(item.id).ok())
                    .flatten()
            })
            .collect();
        let has_persistent = persistent_ids.iter().any(Option::is_some);
        self.resolve_instance_stream |= has_persistent != self.persistent_ids.is_some();
        self.persistent_ids = has_persistent.then_some(persistent_ids);
        let ids: Vec<i32> = identity.0.iter().map(|item| item.id).collect();
        self.library_identity = Some(identity);
        let mut taken = InstanceLibrary::new();
        for item in items {
            taken.add_item(item);
        }
        self.items = taken;
        self.item_ids = ids;
        self.item_looks = looks;
        self.item_ground = grounds;
    }

    /// Release every streamed block and node. Persistent layers are saved
    /// before the next update loads them alongside fresh procedural layers.
    fn drop_everything(&mut self) {
        self.capture_pending_surface_edits();
        self.surface_removals.clear();
        self.lod_update_cursor = 0;
        let resident: Vec<(Vector3i, u8)> = self.instance_blocks.keys().collect();
        for (position, lod) in resident {
            self.unload_instance_block(position, lod);
        }
        let leftover: Vec<StreamedInstanceNode> = self
            .streamed_nodes
            .drain()
            .flat_map(|(_, nodes)| nodes)
            .collect();
        self.free_streamed_nodes(leftover, true);
        // A fresh start: the next update takes the wanted blocks and loads
        // everything as if new.
        self.wanted_revision = -1;
        self.mesh_revision_seen = -1;
    }

    /// Scatter again the resident blocks the terrain meshed since the last
    /// update. An edit remeshes them under the same keys, which the wanted
    /// set cannot tell; the revision of their mesh can.
    fn scatter_edited_blocks(&mut self, revision: i64) {
        if revision == self.mesh_revision_seen {
            return;
        }
        self.mesh_revision_seen = revision;
        let mut edited: Vec<(Vector3i, u8, u64)> = self
            .block_mesh_revisions
            .iter()
            .filter_map(|(key, seen)| {
                let position = Vector3i::new(key.0, key.1, key.2);
                let current = self.parent_mesh_block_revision(position, key.3)?;
                (current != *seen).then_some((position, key.3, current))
            })
            .collect();
        edited.sort_unstable_by_key(|(pos, lod, _)| (pos.x, pos.y, pos.z, *lod));
        let block_size = self.parent_block_size();
        let has_scenes = self.has_scene_items();
        for (position, lod, current) in edited {
            if has_scenes {
                self.capture_scene_block((position.x, position.y, position.z, lod), block_size);
            }
            self.scatter_block_again(position, lod, block_size);
            self.block_mesh_revisions
                .insert((position.x, position.y, position.z, lod), current);
            self.debug_draw_stale |= self
                .edited_blocks
                .insert((position.x, position.y, position.z, lod));
        }
    }

    /// The mesh an item shows at a level of detail: its own, or a box when
    /// it has none there.
    fn mesh_at(&self, item_index: usize, level: usize) -> Gd<Mesh> {
        let mesh = match self.item_looks.get(item_index) {
            Some(ItemLook::MultiMesh(look)) => look.meshes.get(level).cloned().flatten(),
            _ => None,
        };
        mesh.unwrap_or_else(|| BoxMesh::new_gd().upcast::<Mesh>())
    }

    /// A `MultiMeshInstance3D` drawing `instances` with `mesh`, looking as
    /// the item says.
    fn multimesh_node(
        &self,
        mesh: Gd<Mesh>,
        instances: &[BlockInstanceData],
        name: &str,
    ) -> Gd<MultiMeshInstance3D> {
        let mut multimesh = MultiMesh::new_gd();
        multimesh.set_transform_format(TransformFormat::TRANSFORM_3D);
        let Ok(count) = i32::try_from(instances.len()) else {
            return MultiMeshInstance3D::new_alloc();
        };
        multimesh.set_mesh(&mesh);
        multimesh.set_instance_count(count);
        for (i, instance) in instances.iter().enumerate() {
            let Ok(index) = i32::try_from(i) else {
                break;
            };
            multimesh.set_instance_transform(index, instance_transform(instance));
        }
        let mut node = MultiMeshInstance3D::new_alloc();
        node.set_multimesh(&multimesh);
        node.set_name(name);
        node
    }

    /// Give a MultiMesh node the look of its item: material, render layer,
    /// shadows and global illumination.
    fn apply_look(&self, item_index: usize, node: &mut Gd<MultiMeshInstance3D>) {
        use godot::classes::geometry_instance_3d::{GiMode, ShadowCastingSetting};
        let Some(ItemLook::MultiMesh(look)) = self.item_looks.get(item_index) else {
            return;
        };
        if let Some(material) = &look.material_override {
            node.set_material_override(material);
        }
        node.set_layer_mask(look.render_layer);
        let ord = |value: i64| i32::try_from(value).unwrap_or(-1);
        if let Some(mode) = ShadowCastingSetting::try_from_ord(ord(look.cast_shadow)) {
            node.set_cast_shadows_setting(mode);
        }
        if let Some(mode) = GiMode::try_from_ord(ord(look.gi_mode)) {
            node.set_gi_mode(mode);
        }
    }

    fn load_instance_block(&mut self, position: Vector3i, lod_index: u8, block_size: i32) {
        let mut restored = Vec::new();
        if self.persistence.is_enabled() {
            for data in data_blocks(position, block_size) {
                let saved = match self.persistence.load(data, lod_index) {
                    Ok(Some(saved)) => saved,
                    Ok(None) => continue,
                    Err(error) => {
                        godot_error!("VoxelInstancer could not load an instance block: {error}");
                        continue;
                    }
                };
                for layer in saved.layers {
                    let Ok(index) = self.item_ids.binary_search(&i32::from(layer.id)) else {
                        continue;
                    };
                    if self.persistent_id(index).is_some() {
                        restored.extend(restore_layer(
                            data,
                            lod_index,
                            DATA_BLOCK_SIZE,
                            index as u32,
                            layer,
                        ));
                    }
                }
            }
        }
        let mut instances = self.scatter_block(position, lod_index, block_size);
        if !restored.is_empty() {
            instances.extend(restored);
            instances.sort_by_key(|instance| instance.item_index);
        }
        let by_item = bucket_instances_by_item(&instances, self.items.len());
        let nodes = self.upload_block_instances(position, lod_index, &by_item, true);
        self.streamed_nodes
            .insert((position.x, position.y, position.z, lod_index), nodes);
        self.block_mesh_revisions.insert(
            (position.x, position.y, position.z, lod_index),
            self.parent_mesh_block_revision(position, lod_index)
                .unwrap_or(0),
        );
        self.instance_blocks
            .upsert(voxel_core::instancing::InstanceBlock::new(
                position, lod_index, instances,
            ));
    }

    fn persistent_id(&self, item_index: usize) -> Option<u16> {
        self.persistent_ids
            .as_ref()?
            .get(item_index)
            .copied()
            .flatten()
    }

    fn record_instance_layer(
        &mut self,
        position: Vector3i,
        lod: u8,
        block_size: i32,
        item_index: usize,
        instances: &[BlockInstanceData],
    ) {
        if let Some(id) = self.persistent_id(item_index) {
            self.persistence
                .record_data_layer(position, lod, block_size, id, instances);
        }
    }

    /// Untouched layers still follow scatter settings. Only an authoritative
    /// snapshot (including an empty one) suppresses generation.
    fn scatter_block(
        &mut self,
        position: Vector3i,
        lod: u8,
        block_size: i32,
    ) -> Vec<BlockInstanceData> {
        // A 32-voxel mesh groups eight independent scatter domains. Keeping
        // their local point order preserves the seed, quotas and saved layers
        // when the same stream is reopened with another mesh size.
        let mut instances = Vec::new();
        let mut has_surface = false;
        for data in data_blocks(position, block_size) {
            let (positions, normals) = self.parent_surface_points(data, DATA_BLOCK_SIZE);
            if positions.is_empty() {
                continue;
            }
            has_surface = true;
            let frozen = self.persistence.frozen_layers(data, lod);
            let scattered = scatter_selected_block_instances(
                &self.items,
                &self.config,
                self.density_multiplier,
                &positions,
                &normals,
                |index| {
                    self.persistent_id(index)
                        .is_none_or(|id| !frozen.is_some_and(|ids| ids.contains(&id)))
                },
            );
            if instances.is_empty() {
                instances = scattered;
            } else {
                instances.extend(scattered);
            }
        }
        if block_size != DATA_BLOCK_SIZE && self.items.len() > 1 {
            instances.sort_by_key(|instance| instance.item_index);
        }
        if !has_surface
            && !self.warned_no_surface
            && !self.parent_is_smooth()
            && data_blocks(position, block_size).any(|data| self.parent_block_has_models(data))
        {
            self.warned_no_surface = true;
            godot_warn!(
                "VoxelInstancer: a mesh block holds voxels but no surface points. Blocky \
                 terrain gives points on the tops of its models, where air rests on solid \
                 ground; smooth terrain along its signed distances."
            );
        }
        instances
    }

    /// Scatter a block again after the terrain meshed it anew. The instances
    /// that come back are the same ones; the others are removed, and their
    /// item is told so. Instances removed on purpose stay removed.
    fn scatter_block_again(&mut self, position: Vector3i, lod_index: u8, block_size: i32) {
        let Some(old) = self.instance_blocks.remove(position, lod_index) else {
            return;
        };
        let key = (position.x, position.y, position.z, lod_index);
        let mut instances = self.scatter_block(position, lod_index, block_size);
        let removed_here = self.removed_instances.get(&key);
        if removed_here.is_some_and(|keys| !keys.is_empty()) {
            instances.retain(|instance| {
                !removed_here.is_some_and(|keys| keys.contains(&instance_key(instance)))
            });
        }
        let still_there: HashSet<(u32, [u32; 3])> = instances.iter().map(instance_key).collect();
        let mut removed: Vec<Vec<BlockInstanceData>> = vec![Vec::new(); self.items.len()];
        let mut grounded: Vec<BlockInstanceData> = Vec::new();
        let mut persistent_grounded = Vec::new();
        let frozen = self.persistence.frozen_layers(position, lod_index);
        for instance in &old.instances {
            let item_index = instance.item_index as usize;
            if self.persistent_id(item_index).is_some_and(|id| {
                let layers = if block_size == DATA_BLOCK_SIZE {
                    frozen
                } else {
                    let data = self.persistence.data_position(
                        position,
                        block_size,
                        lod_index,
                        instance.position,
                    );
                    self.persistence.frozen_layers(data, lod_index)
                };
                layers.is_some_and(|ids| ids.contains(&id))
            }) {
                persistent_grounded.push(*instance);
                continue;
            }
            if still_there.contains(&instance_key(instance)) {
                continue;
            }
            // Its point moved or went. It stands on as it was while the
            // ground under it is still there, as its item sees it.
            if self.still_grounded(instance) == Some(true) {
                grounded.push(*instance);
            } else if let Some(slot) = removed.get_mut(instance.item_index as usize) {
                slot.push(*instance);
            }
        }
        if !grounded.is_empty() {
            // What was scattered within a voxel of them gives way to them.
            instances.retain(|instance| {
                !grounded.iter().any(|kept| {
                    kept.item_index == instance.item_index
                        && v3::length_squared(kept.position - instance.position) < 1.0
                })
            });
        }
        let sort_layers =
            !persistent_grounded.is_empty() || (!grounded.is_empty() && self.has_scene_items());
        instances.extend(grounded);
        instances.extend(persistent_grounded);
        if sort_layers {
            instances.sort_by_key(|instance| instance.item_index);
        }
        if instances == old.instances {
            self.instance_blocks.upsert(old);
            return;
        }
        let by_item = bucket_instances_by_item(&instances, self.items.len());
        if let Some(nodes) = self.streamed_nodes.remove(&key) {
            self.free_streamed_nodes(nodes, false);
        }
        let nodes = self.upload_block_instances(position, lod_index, &by_item, false);
        self.streamed_nodes.insert(key, nodes);
        self.instance_blocks
            .upsert(voxel_core::instancing::InstanceBlock::new(
                position, lod_index, instances,
            ));
        for (item_index, removed) in removed.iter().enumerate() {
            self.announce_removals(item_index, removed);
        }
    }

    /// Save a block's dirty persistent layers before releasing its instances
    /// and scene nodes. Its procedural layers are regenerated on the next load.
    fn unload_instance_block(&mut self, position: Vector3i, lod_index: u8) {
        if let Err(error) =
            self.persistence
                .unload_mesh(position, lod_index, self.resident_mesh_size)
        {
            godot_error!("VoxelInstancer could not save an instance block: {error}");
        }
        self.instance_blocks.remove(position, lod_index);
        let key = (position.x, position.y, position.z, lod_index);
        self.colliders_on.retain(|(block, _)| *block != key);
        if let Some(nodes) = self.streamed_nodes.remove(&key) {
            self.free_streamed_nodes(nodes, true);
        }
        self.removed_instances.remove(&key);
        self.block_mesh_revisions.remove(&key);
        if self.edited_blocks.remove(&key) {
            self.debug_draw_stale = true;
        }
    }

    /// The bit of a draw flag in `debug_draw_flags`, or `None` with an error
    /// when `flag` names none.
    fn draw_flag_bit(flag: i64) -> Option<u32> {
        u32::try_from(flag)
            .ok()
            .filter(|flag| *flag < Self::DEBUG_DRAW_FLAGS_COUNT as u32)
            .map(|flag| 1 << flag)
    }

    /// Bring the lines of the debug draw in step with the blocks, when they
    /// are out of date. Without the draw on, or a flag set, there are none.
    fn redraw_debug(&mut self) {
        if !self.debug_draw_stale {
            return;
        }
        self.debug_draw_stale = false;
        let shows = self.debug_draw_enabled && self.debug_draw_flags != 0;
        let boxes = if shows {
            self.debug_boxes()
        } else {
            Vec::new()
        };
        // The lines are the node's own: freed with it, or by the user.
        self.debug_draw_node
            .take_if(|node| !node.is_instance_valid());
        if let Some(mesh) = crate::debug_draw::build_line_mesh(&boxes) {
            if let Some(node) = &mut self.debug_draw_node {
                node.set_mesh(&mesh);
            } else {
                let mut node = MeshInstance3D::new_alloc();
                node.set_name("debug_blocks");
                node.set_mesh(&mesh);
                // Lines over the terrain, not shadows on it.
                node.set_cast_shadows_setting(
                    godot::classes::geometry_instance_3d::ShadowCastingSetting::OFF,
                );
                self.base_mut().add_child(&node);
                self.debug_draw_node = Some(node);
            }
        } else if let Some(mut old) = self.debug_draw_node.take() {
            self.base_mut().remove_child(&old);
            old.queue_free();
        }
    }

    /// The boxes of the debug draw, as its flags say: every block in green,
    /// orange-red when it has no instance; the blocks an edit of the terrain
    /// scattered again in green, and those with a removal nothing saved in
    /// yellow. The last two are drawn a little larger than their block, so
    /// they show over the first.
    fn debug_boxes(&self) -> Vec<crate::debug_draw::DebugBox> {
        const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
        const WITHOUT_INSTANCE: [f32; 4] = [1.0, 0.25, 0.0, 1.0];
        const UNSAVED: [f32; 4] = [1.0, 1.0, 0.0, 1.0];
        let unit = self.parent_block_size().max(1) as f32;
        let mut boxes = Vec::new();
        if self.debug_draw_flags & (1 << Self::DEBUG_DRAW_ALL_BLOCKS) != 0 {
            let mut blocks: Vec<(Vector3i, u8)> = self.instance_blocks.keys().collect();
            blocks.sort_unstable_by_key(|(pos, lod)| (pos.x, pos.y, pos.z, *lod));
            for (position, lod) in blocks {
                let size = unit * (1u32 << lod) as f32;
                let has_instances = self
                    .instance_blocks
                    .get(position, lod)
                    .is_some_and(|block| !block.instances.is_empty());
                boxes.push(block_debug_box(
                    position,
                    size,
                    size,
                    if has_instances {
                        GREEN
                    } else {
                        WITHOUT_INSTANCE
                    },
                ));
            }
        }
        if self.debug_draw_flags & (1 << Self::DEBUG_DRAW_EDITED_BLOCKS) != 0 {
            let mut unsaved: Vec<BlockKey> = self
                .removed_instances
                .iter()
                .filter(|(_, removed)| !removed.is_empty())
                .map(|(key, _)| *key)
                .collect();
            unsaved.sort_unstable();
            let mut edited: Vec<BlockKey> = self
                .edited_blocks
                .iter()
                .filter(|key| !unsaved.contains(key))
                .copied()
                .collect();
            edited.sort_unstable();
            for (key, color) in edited
                .iter()
                .map(|key| (*key, GREEN))
                .chain(unsaved.iter().map(|key| (*key, UNSAVED)))
            {
                let position = Vector3i::new(key.0, key.1, key.2);
                // A little larger than the block, about the same on each
                // side, so it shows over the box of the first flag.
                let block_size = unit * (1u32 << key.3) as f32;
                boxes.push(block_debug_box(
                    position,
                    block_size,
                    block_size + unit * 0.04,
                    color,
                ));
            }
        }
        boxes
    }

    /// The instances of the node as a tree of nodes, for
    /// `debug_dump_as_scene` and the dump of a parent terrain. The nodes
    /// belong to the caller.
    pub(crate) fn dump_nodes(&self) -> Gd<Node3D> {
        let mut root = Node3D::new_alloc();
        root.set_name("VoxelInstancerRoot");
        root.set_transform(self.base().get_transform());
        let mut blocks: Vec<(Vector3i, u8)> = self.instance_blocks.keys().collect();
        blocks.sort_unstable_by_key(|(pos, lod)| (pos.x, pos.y, pos.z, *lod));
        for (item_index, look) in self.item_looks.iter().enumerate() {
            if !matches!(look, ItemLook::MultiMesh(_)) {
                continue;
            }
            let mut layer = Node3D::new_alloc();
            layer.set_name(&format!("Item{item_index}"));
            let mut holds_any = false;
            for (position, lod) in blocks.iter().copied() {
                let instances: Vec<BlockInstanceData> = self
                    .instance_blocks
                    .get(position, lod)
                    .map(|block| {
                        block
                            .instances
                            .iter()
                            .filter(|instance| instance.item_index as usize == item_index)
                            .copied()
                            .collect()
                    })
                    .unwrap_or_default();
                if instances.is_empty() {
                    continue;
                }
                holds_any = true;
                let mut node = self.multimesh_node(
                    self.mesh_at(item_index, 0),
                    &instances,
                    &format!("block_{}_{}_{}", position.x, position.y, position.z),
                );
                self.apply_look(item_index, &mut node);
                layer.add_child(&node);
            }
            if holds_any {
                root.add_child(&layer);
            } else {
                layer.free();
            }
        }
        root
    }

    /// Do what the item asks for its removed instances: put a scene in their
    /// place, under the node, or call `_on_instance_removed` on the item.
    fn announce_removals(&mut self, item_index: usize, removed: &[BlockInstanceData]) {
        let Some(ItemLook::MultiMesh(look)) = self.item_looks.get(item_index) else {
            return;
        };
        if removed.is_empty() || look.removal_behavior == 0 {
            return;
        }
        let scene = look.removal_scene.clone();
        let item = look.resource.clone();
        if look.removal_behavior == 1 {
            let Some(scene) = scene else {
                godot_error!(
                    "VoxelInstancer: an item removes instances with a scene, and has none"
                );
                return;
            };
            let mut roots = Vec::new();
            for instance in removed {
                let Some(node) = scene.instantiate() else {
                    godot_error!("VoxelInstancer: a removal scene failed to instantiate");
                    break;
                };
                if let Ok(mut root) = node.clone().try_cast::<Node3D>() {
                    root.set_transform(instance_transform(instance));
                } else {
                    godot_error!("VoxelInstancer: the root of a removal scene is not a Node3D");
                }
                roots.push(node);
            }
            for root in roots {
                self.base_mut().add_child(&root);
            }
            return;
        }
        let Some(item) = item else {
            return;
        };
        let Ok(mut item) =
            item.try_cast::<crate::instance_library::VoxelInstanceLibraryMultiMeshItemGD>()
        else {
            return;
        };
        let instancer = self.to_gd();
        for instance in removed {
            // A removal handler may save its parent terrain, which in turn
            // flushes this instancer's completed removal.
            let _base = self.base_mut();
            // The item, or the script on it, is told through the engine,
            // which holds no borrow of the item while the handler reads it.
            if item.get_script().is_some() {
                item.call(
                    "_on_instance_removed",
                    &[
                        instancer.clone().to_variant(),
                        instance_transform(instance).to_variant(),
                    ],
                );
            }
        }
    }

    /// Whether an item has more than one level of detail to show.
    fn has_leveled_items(&self) -> bool {
        self.item_looks
            .iter()
            .any(|look| matches!(look, ItemLook::MultiMesh(look) if look.level_count() > 1))
    }

    /// The center of a block, counted in voxels like the viewers.
    fn block_center(&self, key: (i32, i32, i32, u8)) -> Vector3f {
        let block_size = self.parent_block_size().max(1) as f32;
        let half = block_size * 0.5;
        Vector3f::new(
            key.0 as f32 * block_size + half,
            key.1 as f32 * block_size + half,
            key.2 as f32 * block_size + half,
        )
    }

    /// Pick the mesh of each block by its distance to the nearest viewer, a
    /// few blocks at a time so one update stays within the budget.
    fn update_mesh_lods(&mut self) {
        let (viewers, max_distance) = self.parent_viewers();
        // Nothing to pick without a viewer or an item with levels of detail.
        if viewers.is_empty()
            || !max_distance.is_finite()
            || max_distance <= 0.0
            || !self.has_leveled_items()
        {
            return;
        }
        let started = std::time::Instant::now();
        let budget = self.mesh_lod_update_budget.max(0);
        let mut keys: Vec<(i32, i32, i32, u8)> = self.streamed_nodes.keys().copied().collect();
        keys.sort_unstable();
        if keys.is_empty() {
            return;
        }
        let start = self.lod_update_cursor.min(keys.len() - 1);
        let mut index = start;
        loop {
            let key = keys[index];
            let center = self.block_center(key);
            let Some(nodes) = self.streamed_nodes.get_mut(&key) else {
                break;
            };
            for node in nodes.iter_mut() {
                let StreamedInstanceNode::MultiMesh {
                    item_index,
                    level,
                    instance,
                } = node
                else {
                    continue;
                };
                let ItemLook::MultiMesh(look) = &self.item_looks[*item_index] else {
                    continue;
                };
                // One the user freed is gone already.
                if look.level_count() <= 1 || !instance.is_instance_valid() {
                    continue;
                }
                let wanted = level_towards(center, look, &viewers, max_distance, *level);
                if wanted == *level {
                    continue;
                }
                *level = wanted;
                show_level(look, wanted, instance);
            }
            index = (index + 1) % keys.len();
            if index == start || started.elapsed().as_micros() > budget as u128 {
                break;
            }
        }
        self.lod_update_cursor = index;
    }

    /// Detach the instancer's bookkeeping before a node leaves the tree.
    /// Bodies and scene roots a script freed or took over no longer belong
    /// to this instancer.
    fn detach_streamed_node(
        &mut self,
        node: StreamedInstanceNode,
        fading: bool,
    ) -> Option<Gd<Node3D>> {
        let old = match node {
            StreamedInstanceNode::MultiMesh { instance, .. } if !instance.is_instance_valid() => {
                return None;
            }
            StreamedInstanceNode::MultiMesh { instance, .. } => {
                if fading && self.fading_enabled_value && instance.is_visible_in_tree() {
                    self.fade_out(instance);
                    return None;
                }
                instance.upcast()
            }
            StreamedInstanceNode::Scene { mut scene, .. } => {
                if !scene.root.is_instance_valid()
                    || scene.root.get_parent() != Some(self.to_gd().upcast())
                {
                    return None;
                }
                if scene.component.is_instance_valid() {
                    scene.component.bind_mut().detach();
                }
                scene.root
            }
            // One the user freed is gone already: nothing is left to untie,
            // and the instances went with it.
            StreamedInstanceNode::Body { body, .. } if !body.is_instance_valid() => return None,
            StreamedInstanceNode::Body { mut body, .. } => {
                if body.get_parent() != Some(self.to_gd().upcast()) {
                    return None;
                }
                body.bind_mut().detach();
                body.upcast()
            }
        };
        Some(old)
    }

    /// Remove first so two generations of a block never share a name.
    fn free_streamed_nodes(&mut self, nodes: Vec<StreamedInstanceNode>, fading: bool) {
        for node in nodes {
            if let Some(mut old) = self.detach_streamed_node(node, fading) {
                self.base_mut().remove_child(&old);
                old.queue_free();
            }
        }
    }

    fn upload_block_instances(
        &mut self,
        position: Vector3i,
        lod_index: u8,
        by_item: &[Vec<BlockInstanceData>],
        loading: bool,
    ) -> Vec<StreamedInstanceNode> {
        let key = (position.x, position.y, position.z, lod_index);
        let mut nodes = Vec::new();
        // Where the viewers stand, for the items with levels of detail. Read
        // once, and only when there are any.
        let mut viewers: Option<(Vec<Vector3f>, f32)> = None;
        for (item_index, instances) in by_item.iter().enumerate() {
            if instances.is_empty() {
                continue;
            }
            if let Some(ItemLook::Scene(scene)) = self.item_looks.get(item_index) {
                let Some(scene) = scene.clone() else {
                    // A scene item without a scene has nothing to
                    // instantiate; skip it like upstream skips empty items.
                    continue;
                };
                let prefix = format!(
                    "scene_lod{lod_index}_{}_{}_{}_{item_index}",
                    position.x, position.y, position.z
                );
                for (mut root, instance) in instantiate_scene_nodes(&scene, &prefix, instances) {
                    let transform = root.get_transform();
                    let component =
                        VoxelInstanceComponentGD::attach(&mut root, &self.scene_changed);
                    self.base_mut().add_child(&root);
                    nodes.push(StreamedInstanceNode::Scene {
                        item_index,
                        scene: Box::new(StreamedScene {
                            root,
                            component,
                            transform,
                            instance,
                        }),
                    });
                }
                continue;
            }
            // A block far from the viewer starts at the mesh it should show,
            // not at the finest one for the frames an update may take.
            let level = match self.item_looks.get(item_index) {
                Some(ItemLook::MultiMesh(look)) if look.level_count() > 1 => {
                    if viewers.is_none() {
                        viewers = Some(self.parent_viewers());
                    }
                    if let Some((viewers, max_distance)) = &viewers {
                        level_towards(
                            self.block_center((position.x, position.y, position.z, lod_index)),
                            look,
                            viewers,
                            *max_distance,
                            0,
                        )
                    } else {
                        0
                    }
                }
                _ => 0,
            };
            let mesh = self.mesh_at(item_index, level);
            let name = format!(
                "inst_lod{lod_index}_{}_{}_{}_{item_index}",
                position.x, position.y, position.z
            );
            let mut node = self.multimesh_node(mesh, instances, &name);
            self.apply_look(item_index, &mut node);
            if let Some(ItemLook::MultiMesh(look)) = self.item_looks.get(item_index) {
                show_level(look, level, &mut node);
                // The colliders an item has at every distance, or that it
                // keeps on near a viewer: a block scattered again keeps them.
                let colliders = match look.collision.range() {
                    ColliderRange::Always => true,
                    ColliderRange::Within(_) => self.colliders_on.contains(&(key, item_index)),
                    ColliderRange::Never => false,
                };
                if colliders {
                    for (ordinal, instance) in instances.iter().enumerate() {
                        if let Some(body) =
                            self.make_body(item_index, instance, position, lod_index, ordinal)
                        {
                            self.base_mut().add_child(&body);
                            nodes.push(StreamedInstanceNode::Body {
                                item_index,
                                body,
                                position: instance.position,
                            });
                        }
                    }
                }
                // A block that loads fades in. One that was scattered again
                // is as visible as it was.
                if loading && self.fading_enabled_value {
                    self.fade_in(node.clone());
                }
            }
            self.base_mut().add_child(&node);
            nodes.push(StreamedInstanceNode::MultiMesh {
                item_index,
                level,
                instance: node,
            });
        }
        nodes
    }

    /// A collider node for `instance` of the item `item_index`, where the
    /// instance stands: a rigid body held still, with a `CollisionShape3D`
    /// per shape of the item on the layers and in the groups it says. `None`
    /// when the item has no shape.
    fn make_body(
        &self,
        item_index: usize,
        instance: &BlockInstanceData,
        position: Vector3i,
        lod_index: u8,
        ordinal: usize,
    ) -> Option<Gd<VoxelInstancerRigidBodyGD>> {
        let ItemLook::MultiMesh(look) = self.item_looks.get(item_index)? else {
            return None;
        };
        if look.collision.shapes.is_empty() {
            return None;
        }
        let mut body = VoxelInstancerRigidBodyGD::new_alloc();
        body.set_collision_layer(look.collision.layer);
        body.set_collision_mask(look.collision.mask);
        for (shape, local) in look.collision.shapes.iter() {
            let mut node = CollisionShape3D::new_alloc();
            node.set_shape(shape);
            node.set_transform(*local);
            body.add_child(&node);
        }
        for group in look.collision.groups.iter() {
            body.add_to_group(group);
        }
        body.set_transform(instance_transform(instance));
        body.set_name(&format!(
            "body_lod{lod_index}_{}_{}_{}_{item_index}_{ordinal}",
            position.x, position.y, position.z
        ));
        body.bind_mut().attach(Attachment {
            instancer: self.to_gd(),
            block: position,
            lod: lod_index,
            terrain_generation: self.terrain_generation,
            position: instance.position,
            item_id: i64::from(self.item_ids.get(item_index).copied().unwrap_or(-1)),
        });
        Some(body)
    }

    /// Give the instances of an item in a block their colliders.
    fn give_block_colliders(&mut self, key: BlockKey, item_index: usize) {
        let position = Vector3i::new(key.0, key.1, key.2);
        let instances: Vec<BlockInstanceData> = self
            .instance_blocks
            .get(position, key.3)
            .map(|block| {
                block
                    .instances
                    .iter()
                    .filter(|instance| instance.item_index as usize == item_index)
                    .copied()
                    .collect()
            })
            .unwrap_or_default();
        for (ordinal, instance) in instances.iter().enumerate() {
            if let Some(body) = self.make_body(item_index, instance, position, key.3, ordinal) {
                self.base_mut().add_child(&body);
                if let Some(nodes) = self.streamed_nodes.get_mut(&key) {
                    nodes.push(StreamedInstanceNode::Body {
                        item_index,
                        body,
                        position: instance.position,
                    });
                }
            }
        }
    }

    /// Take the colliders of an item in a block away.
    fn take_block_colliders(&mut self, key: BlockKey, item_index: usize) {
        let Some(nodes) = self.streamed_nodes.get_mut(&key) else {
            return;
        };
        let bodies: Vec<StreamedInstanceNode> = nodes
            .extract_if(.., |node| {
                matches!(node, StreamedInstanceNode::Body { item_index: of, .. } if *of == item_index)
            })
            .collect();
        self.free_streamed_nodes(bodies, false);
    }

    /// Give the blocks near a viewer the colliders their items limit to a
    /// distance, and take them from the others, a few blocks at a time so
    /// one update stays within its budget. The distance is from the box of a
    /// block, and a block keeps its colliders a little further than it got
    /// them.
    fn update_collision_distances(&mut self) {
        let limited: Vec<(usize, f32)> = self
            .item_looks
            .iter()
            .enumerate()
            .filter_map(|(item_index, look)| match look {
                ItemLook::MultiMesh(look) => match look.collision.range() {
                    ColliderRange::Within(distance) => Some((item_index, distance)),
                    _ => None,
                },
                ItemLook::Scene(_) => None,
            })
            .collect();
        if limited.is_empty() {
            self.collision_cursor = 0;
            return;
        }
        let unit = self.parent_block_size().max(1) as f32;
        let (viewers, _) = self.parent_viewers();
        let budget = self.collision_update_budget.max(0);
        let started = std::time::Instant::now();
        let mut keys: Vec<BlockKey> = self
            .instance_blocks
            .keys()
            .map(|(position, lod)| (position.x, position.y, position.z, lod))
            .collect();
        keys.sort_unstable();
        if keys.is_empty() {
            self.collision_cursor = 0;
            return;
        }
        let start = self.collision_cursor.min(keys.len() - 1);
        let mut index = start;
        loop {
            let key = keys[index];
            let size = unit * (1u32 << key.3) as f32;
            let origin = Vector3f::new(
                key.0 as f32 * size,
                key.1 as f32 * size,
                key.2 as f32 * size,
            );
            let distance_squared = viewers
                .iter()
                .map(|viewer| distance_squared_to_block(origin, size, *viewer))
                .fold(f32::INFINITY, f32::min);
            for (item_index, distance) in &limited {
                let active = self.colliders_on.contains(&(key, *item_index));
                let wanted = colliders_wanted(distance_squared, *distance, active);
                if wanted == active {
                    continue;
                }
                if wanted {
                    self.give_block_colliders(key, *item_index);
                    self.colliders_on.insert((key, *item_index));
                } else {
                    self.take_block_colliders(key, *item_index);
                    self.colliders_on.remove(&(key, *item_index));
                }
            }
            index = (index + 1) % keys.len();
            if index == start || started.elapsed().as_micros() > budget as u128 {
                break;
            }
        }
        self.collision_cursor = index;
    }

    /// The body of an instance left the tree: the instance goes with it, and
    /// what its item asks of a removed instance happens to it. The instance
    /// does not come back while the block stays loaded.
    fn release_instance(
        &mut self,
        block: Vector3i,
        lod: u8,
        item_index: usize,
        position: Vector3f,
    ) {
        let key = (block.x, block.y, block.z, lod);
        if self.has_scene_items() {
            self.capture_scene_block(key, self.parent_block_size());
        }
        let Some(mut instances) = self.instance_blocks.remove(block, lod) else {
            return;
        };
        let Some(index) = instances.instances.iter().position(|instance| {
            instance.item_index as usize == item_index && instance.position == position
        }) else {
            // The instance is gone already, or moved: nothing to release.
            self.instance_blocks.upsert(instances);
            return;
        };
        let removed = instances.instances.remove(index);
        self.removed_instances
            .entry(key)
            .or_default()
            .insert(instance_key(&removed));
        let by_item = bucket_instances_by_item(&instances.instances, self.items.len());
        let mesh_size = self.parent_block_size();
        self.record_instance_layer(
            self.persistence
                .data_position(block, mesh_size, lod, removed.position),
            lod,
            mesh_size,
            item_index,
            &by_item[item_index],
        );
        self.instance_blocks.upsert(instances);
        if let Some(nodes) = self.streamed_nodes.remove(&key) {
            self.free_streamed_nodes(nodes, false);
        }
        let nodes = self.upload_block_instances(block, lod, &by_item, false);
        self.streamed_nodes.insert(key, nodes);
        self.debug_draw_stale = true;
        self.announce_removals(item_index, std::slice::from_ref(&removed));
    }

    /// A block loaded: its MultiMesh fades in, over the duration.
    fn fade_in(&mut self, mut node: Gd<MultiMeshInstance3D>) {
        crate::instancer_body::set_lod_fade(&mut node, 0.0, true);
        self.fading.push(FadingNode {
            node,
            progress: 0.0,
            appearing: true,
        });
    }

    /// A block unloaded: its MultiMesh fades out where it stands, and leaves
    /// the tree when it has. One still fading in fades out from how far it
    /// had come, so what is on screen does not jump.
    fn fade_out(&mut self, mut node: Gd<MultiMeshInstance3D>) {
        let progress = self
            .fading
            .iter()
            .position(|fading| fading.appearing && fading.node == node)
            .map(|index| 1.0 - self.fading.remove(index).progress)
            .unwrap_or(0.0);
        crate::instancer_body::set_lod_fade(&mut node, progress, false);
        self.fading.push(FadingNode {
            node,
            progress,
            appearing: false,
        });
    }

    /// Bring the fading MultiMeshes one frame further. One fading in is done
    /// when it shows in full; one fading out leaves the tree then.
    fn advance_fading(&mut self, delta: f64) {
        if self.fading.is_empty() {
            return;
        }
        let step = (delta / f64::from(self.fading_duration_value.max(0.0001))) as f32;
        let mut done = Vec::new();
        for (index, fading) in self.fading.iter_mut().enumerate() {
            // One the user freed is gone already.
            if !fading.node.is_instance_valid() {
                done.push(index);
                continue;
            }
            fading.progress = (fading.progress + step).min(1.0);
            crate::instancer_body::set_lod_fade(
                &mut fading.node,
                fading.progress,
                fading.appearing,
            );
            if fading.progress >= 1.0 {
                done.push(index);
            }
        }
        for index in done.into_iter().rev() {
            let mut fading = self.fading.remove(index);
            if !fading.appearing && fading.node.is_instance_valid() {
                self.base_mut().remove_child(&fading.node);
                fading.node.queue_free();
            }
        }
    }
}

/// A MultiMesh fading in or out. `u_lod_fade` on it goes from 0 to 1 over
/// the fade; the node appears with its block or vanishes with it.
struct FadingNode {
    node: Gd<MultiMeshInstance3D>,
    progress: f32,
    appearing: bool,
}

/// The level of detail a block at `center` shows, coming from `level`: the
/// coarser mesh only takes over a little further than its distance, so a
/// viewer standing where two levels meet does not see them flip.
fn level_towards(
    center: Vector3f,
    look: &MultiMeshLook,
    viewers: &[Vector3f],
    max_distance: f32,
    level: usize,
) -> usize {
    let mut distance_squared = f32::INFINITY;
    for viewer in viewers {
        distance_squared = distance_squared.min(v3::length_squared(center - *viewer));
    }
    let level_count = look.level_count();
    let mut wanted = level.min(level_count - 1);
    while wanted + 1 < level_count
        && distance_squared > (look.ratios[wanted] * max_distance * 1.05).powi(2)
    {
        wanted += 1;
    }
    while wanted > 0 && distance_squared < (look.ratios[wanted - 1] * max_distance).powi(2) {
        wanted -= 1;
    }
    wanted
}

/// Show level `level` of an item's meshes on the MultiMesh of a block. Past
/// the last mesh is where an item that hides beyond it shows nothing.
fn show_level(look: &MultiMeshLook, level: usize, instance: &mut Gd<MultiMeshInstance3D>) {
    if level >= look.meshes.len() {
        instance.set_visible(false);
        return;
    }
    instance.set_visible(true);
    if let Some(mesh) = &look.meshes[level] {
        if let Some(mut multimesh) = instance.get_multimesh() {
            multimesh.set_mesh(mesh);
        }
    }
}

#[cfg(test)]
mod mesh_level_tests {
    use super::*;

    /// An item with `levels` meshes and the default distance ratios.
    fn look(levels: usize) -> MultiMeshLook {
        MultiMeshLook {
            meshes: vec![None; levels],
            ..MultiMeshLook::placeholder()
        }
    }

    #[test]
    fn a_block_shows_the_level_of_its_distance() {
        // Ratios 0.2, 0.35 and 0.6 of a view distance of 100 voxels.
        let look = look(4);
        let viewer = [Vector3f::new(0.0, 0.0, 0.0)];
        for (distance, level) in [(10.0, 0), (30.0, 1), (50.0, 2), (90.0, 3)] {
            assert_eq!(
                level_towards(Vector3f::new(distance, 0.0, 0.0), &look, &viewer, 100.0, 0),
                level,
                "at {distance} voxels"
            );
        }
    }

    #[test]
    fn the_coarser_mesh_gives_way_closer_than_it_takes_over() {
        let look = look(2);
        let viewer = [Vector3f::new(0.0, 0.0, 0.0)];
        let at = |distance: f32, level: usize| {
            level_towards(
                Vector3f::new(distance, 0.0, 0.0),
                &look,
                &viewer,
                100.0,
                level,
            )
        };
        // The coarse mesh takes over a little past 20 voxels, at 21.
        assert_eq!(at(21.0, 0), 0);
        assert_eq!(at(22.0, 0), 1);
        // Once it did, the same distance keeps it, so a viewer standing
        // there does not see the two flip.
        assert_eq!(at(22.0, 1), 1);
        assert_eq!(at(21.0, 1), 1);
        assert_eq!(at(19.0, 1), 0);
    }

    #[test]
    fn the_nearest_viewer_decides_and_a_level_out_of_range_comes_back() {
        let look = look(2);
        let viewers = [Vector3f::new(500.0, 0.0, 0.0), Vector3f::new(5.0, 0.0, 0.0)];
        assert_eq!(
            level_towards(Vector3f::new(0.0, 0.0, 0.0), &look, &viewers, 100.0, 0),
            0
        );
        // The item lost its meshes since the block took that level.
        assert_eq!(
            level_towards(Vector3f::new(0.0, 0.0, 0.0), &look, &viewers, 100.0, 9),
            0
        );
    }
}

fn instance_key(instance: &BlockInstanceData) -> InstanceKey {
    (
        instance.item_index,
        instance_position_key(instance.position),
    )
}

fn instance_position_key(position: Vector3f) -> [u32; 3] {
    [
        position.x.to_bits(),
        position.y.to_bits(),
        position.z.to_bits(),
    ]
}

/// Split scattered instances into one bucket per item, dropping instances
/// whose item index is out of range.
fn bucket_instances_by_item(
    instances: &[BlockInstanceData],
    library_len: usize,
) -> Vec<Vec<BlockInstanceData>> {
    let mut by_item = vec![Vec::new(); library_len];
    for instance in instances {
        if let Some(slot) = by_item.get_mut(instance.item_index as usize) {
            slot.push(*instance);
        }
    }
    by_item
}

/// Whether `scene` can back a scene-typed item: it instantiates and its root
/// is a `Node3D`. The probe instance is never parented, so it is freed
/// explicitly.
fn scene_root_is_node3d(scene: &Gd<PackedScene>) -> bool {
    let Some(probe) = scene.instantiate() else {
        return false;
    };
    match probe.try_cast::<Node3D>() {
        Ok(root) => {
            root.free();
            true
        }
        Err(orphan) => {
            orphan.free();
            false
        }
    }
}

/// Build the Godot transform of one scattered instance: quaternion rotation,
/// uniform scale, world-space position.
fn instance_transform(instance: &BlockInstanceData) -> Transform3D {
    let [qx, qy, qz, qw] = instance.rotation;
    let quat = Quaternion::new(qx, qy, qz, qw);
    let basis = Basis::from_quaternion(quat).scaled(Vector3::splat(instance.scale));
    Transform3D::new(
        basis,
        Vector3::new(
            instance.position.x,
            instance.position.y,
            instance.position.z,
        ),
    )
}

/// Instantiate `scene` once per instance data entry, naming each root
/// `{prefix}_{i}`. Scenes whose root is not a `Node3D` are reported and
/// skipped, matching upstream's requirement that instance roots are 3D.
fn instantiate_scene_nodes(
    scene: &Gd<PackedScene>,
    prefix: &str,
    instances: &[BlockInstanceData],
) -> Vec<(Gd<Node3D>, BlockInstanceData)> {
    let mut nodes = Vec::new();
    for (i, instance) in instances.iter().enumerate() {
        let Some(instantiated) = scene.instantiate() else {
            godot_error!("VoxelInstancer: scene failed to instantiate; instance {i} skipped");
            continue;
        };
        // The skipped subtree was never parented, so it must be freed
        // explicitly — dropping a manually-managed `Gd` alone would leak it.
        let mut node = match instantiated.try_cast::<Node3D>() {
            Ok(node) => node,
            Err(orphan) => {
                godot_error!(
                    "VoxelInstancer: scene root of item must be a Node3D; instance {i} skipped"
                );
                orphan.free();
                continue;
            }
        };
        node.set_transform(instance_transform(instance));
        node.set_name(&format!("{prefix}_{i}"));
        nodes.push((node, *instance));
    }
    nodes
}

fn unpack_mesh_locations(packed: PackedInt32Array) -> Vec<(i32, i32, i32, u8)> {
    let slice = packed.as_slice();
    let mut out = Vec::new();
    let mut index = 0;
    while index + 3 < slice.len() {
        let lod = u8::try_from(slice[index + 3].max(0)).unwrap_or(0);
        out.push((slice[index], slice[index + 1], slice[index + 2], lod));
        index += 4;
    }
    out
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    use std::f32::consts::FRAC_1_SQRT_2;

    #[test]
    fn validate_nonnegative_count_rejects_negative_values() {
        assert!(validate_nonnegative_count(-1).is_err());
    }

    #[test]
    fn script_item_count_rejects_oversized_allocations() {
        assert!(validate_script_item_count((MAX_SCRIPT_ITEMS + 1) as i32).is_err());
    }

    #[test]
    fn instance_transform_applies_rotation_scale_and_position() {
        // Identity rotation, scale 2, at (1, 2, 3).
        let identity = BlockInstanceData {
            position: Vector3f::new(1.0, 2.0, 3.0),
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: 2.0,
            item_index: 0,
        };
        let t = instance_transform(&identity);
        assert_eq!(t.origin, Vector3::new(1.0, 2.0, 3.0));
        assert_eq!(t.basis.col_a(), Vector3::new(2.0, 0.0, 0.0));
        assert_eq!(t.basis.col_b(), Vector3::new(0.0, 2.0, 0.0));
        assert_eq!(t.basis.col_c(), Vector3::new(0.0, 0.0, 2.0));

        // 90-degree yaw around +Y: quaternion (0, sqrt(2)/2, 0, sqrt(2)/2).
        let yawed = BlockInstanceData {
            position: Vector3f::zero(),
            rotation: [0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2],
            scale: 1.0,
            item_index: 0,
        };
        let t = instance_transform(&yawed);
        let close = |a: Vector3, b: Vector3| {
            (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6 && (a.z - b.z).abs() < 1e-6
        };
        assert!(close(t.basis.col_a(), Vector3::new(0.0, 0.0, -1.0)));
        assert!(close(t.basis.col_c(), Vector3::new(1.0, 0.0, 0.0)));
    }

    #[test]
    fn bucket_instances_by_item_splits_and_drops_out_of_range() {
        let make = |item_index: u32| BlockInstanceData {
            position: Vector3f::new(item_index as f32, 0.0, 0.0),
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: 1.0,
            item_index,
        };
        let buckets = bucket_instances_by_item(&[make(0), make(1), make(0), make(9)], 2);
        assert_eq!(buckets.len(), 2);
        assert_eq!(buckets[0].len(), 2);
        assert_eq!(buckets[1].len(), 1);
    }
}
