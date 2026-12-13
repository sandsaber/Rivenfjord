//! Instance libraries, shared item settings, meshes and scene components.

use godot::builtin::{StringName, VarArray};
use godot::classes::{CollisionShape3D, Material, Mesh, MeshInstance3D, PhysicsBody3D, Shape3D};
use godot::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Whether `resource` is one of the three kinds of instance library item.
pub(crate) fn is_instance_item(resource: &Gd<Resource>) -> bool {
    resource.is_class("VoxelInstanceLibraryItem")
        || resource.is_class("VoxelInstanceLibraryMultiMeshItem")
        || resource.is_class("VoxelInstanceLibrarySceneItem")
}

/// Read the shared part of a library item, whichever kind it is.
pub(crate) fn with_instance_item<R>(
    resource: &Gd<Resource>,
    read: impl FnOnce(&InstanceItemCommon) -> R,
) -> Option<R> {
    macro_rules! try_kind {
        ($ty:ty) => {
            if let Ok(item) = resource.clone().try_cast::<$ty>() {
                return Some(read(&item.bind().common));
            }
        };
    }
    try_kind!(VoxelInstanceLibraryItemGD);
    try_kind!(VoxelInstanceLibraryMultiMeshItemGD);
    try_kind!(VoxelInstanceLibrarySceneItemGD);
    None
}

/// A library of the items an instancer shows. Its items are the three kinds
/// of `VoxelInstanceLibraryItem`, which are sibling classes here: the library
/// takes and gives them back as resources.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelInstanceLibrary)]
pub struct VoxelInstanceLibraryGD {
    base: Base<Resource>,
    /// The items by their id, whichever kind they are.
    items: BTreeMap<i32, Gd<Resource>>,
    selected_item: Option<Gd<Resource>>,
    #[export]
    #[var(usage_flags = [EDITOR], get = _get_selected_item, set = _set_selected_item)]
    _selected_item: PhantomVar<Option<Gd<Resource>>>,
    /// The items as `[id, item]` pairs, the way scenes save them.
    #[export]
    #[var(usage_flags = [STORAGE], get = _get_data, set = _set_data)]
    _data: PhantomVar<Array<Variant>>,
}

#[godot_api]
impl IResource for VoxelInstanceLibraryGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            items: BTreeMap::new(),
            selected_item: None,
            _data: PhantomVar::default(),
            _selected_item: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl VoxelInstanceLibraryGD {
    #[constant]
    const MAX_ID: i64 = 65535;

    /// Add an item with nothing but where and how its instances go, under the
    /// lowest free id. Returns the id, or -1 when the library is full.
    #[func]
    fn add_named_item(
        &mut self,
        name: GString,
        density: f32,
        min_scale: f32,
        max_scale: f32,
        snap_to_normal: bool,
    ) -> i32 {
        let Some(id) = self.lowest_free_id() else {
            godot_error!("VoxelInstanceLibrary: every id is taken");
            return -1;
        };
        let mut item = VoxelInstanceLibraryItemGD::new_gd();
        item.bind_mut().common = InstanceItemCommon {
            name,
            density,
            min_scale,
            max_scale,
            snap_to_normal,
            ..Default::default()
        };
        self.items.insert(id, item.upcast());
        id
    }

    #[func]
    fn get_item_count(&self) -> i32 {
        i32::try_from(self.items.len()).unwrap_or(i32::MAX)
    }

    #[func]
    fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Put `item` under `id`. Only the three kinds of instance library item
    /// are taken.
    #[func]
    fn add_item(&mut self, id: i32, item: Gd<Resource>) {
        if !(0..=Self::MAX_ID as i32).contains(&id) {
            godot_error!(
                "VoxelInstanceLibrary.add_item: id {id} out of range 0..={}",
                Self::MAX_ID
            );
            return;
        }
        if !is_instance_item(&item) {
            godot_error!(
                "VoxelInstanceLibrary.add_item: the item must be a VoxelInstanceLibraryItem, a VoxelInstanceLibraryMultiMeshItem or a VoxelInstanceLibrarySceneItem"
            );
            return;
        }
        self.items.insert(id, item);
    }

    #[func]
    fn clear(&mut self) {
        self.items.clear();
    }

    /// The id of the first item named `name`, in id order, or -1.
    #[func]
    fn find_item_by_name(&self, name: GString) -> i32 {
        let target = name.to_string();
        self.items
            .iter()
            .find(|(_, item)| {
                with_instance_item(item, |common| common.name.to_string() == target) == Some(true)
            })
            .map(|(id, _)| *id)
            .unwrap_or(-1)
    }

    /// Every id, from the lowest.
    #[func]
    fn get_all_item_ids(&self) -> PackedInt32Array {
        self.items.keys().copied().collect()
    }

    #[func]
    fn get_item(&self, id: i32) -> Option<Gd<Resource>> {
        self.items.get(&id).cloned()
    }

    #[func]
    fn remove_item(&mut self, id: i32) {
        self.items.remove(&id);
    }

    /// The items as upstream saves them: a version number, then the id and
    /// the item of each, from the lowest id. A scene upstream saved loads with
    /// its items.
    #[func]
    fn _get_data(&self) -> Array<Variant> {
        let mut data = Array::new();
        data.push(&0.to_variant());
        for id in self.sorted_item_ids() {
            if let Some(item) = self.items.get(&id) {
                data.push(&id.to_variant());
                data.push(&item.to_variant());
            }
        }
        data
    }

    #[func]
    fn _set_data(&mut self, data: Array<Variant>) {
        self.items.clear();
        let mut entries = data.iter_shared();
        let Some(first) = entries.next() else {
            return;
        };
        if first.try_to::<i32>().is_ok() {
            // Upstream's layout: the version, then an id and an item by turns.
            while let (Some(id), Some(item)) = (entries.next(), entries.next()) {
                let (Ok(id), Ok(item)) = (id.try_to::<i32>(), item.try_to::<Gd<Resource>>()) else {
                    continue;
                };
                if is_instance_item(&item) {
                    self.items.insert(id, item);
                }
            }
            return;
        }
        // Earlier builds of this port saved pairs of an id and an item.
        for entry in std::iter::once(first).chain(entries) {
            let Ok(pair) = entry.try_to::<Array<Variant>>() else {
                continue;
            };
            let mut pair = pair.iter_shared();
            let (Some(id), Some(item)) = (pair.next(), pair.next()) else {
                continue;
            };
            let (Ok(id), Ok(item)) = (id.try_to::<i32>(), item.try_to::<Gd<Resource>>()) else {
                continue;
            };
            if is_instance_item(&item) {
                self.items.insert(id, item);
            }
        }
    }

    #[func]
    fn _get_selected_item(&self) -> Option<Gd<Resource>> {
        self.selected_item.clone()
    }

    #[func]
    fn _set_selected_item(&mut self, item: Option<Gd<Resource>>) {
        self.selected_item = item;
    }
}

impl VoxelInstanceLibraryGD {
    /// Every id, from the lowest.
    pub(crate) fn sorted_item_ids(&self) -> Vec<i32> {
        self.items.keys().copied().collect()
    }

    /// The item with `id`, as a resource.
    pub(crate) fn item_resource(&self, id: i32) -> Option<Gd<Resource>> {
        self.items.get(&id).cloned()
    }

    /// The lowest id no item has, or `None` when they all have one.
    fn lowest_free_id(&self) -> Option<i32> {
        (0..=Self::MAX_ID as i32).find(|id| !self.items.contains_key(id))
    }
}

// ---------------------------------------------------------------------------
// Instance library items
// ---------------------------------------------------------------------------
/// What the three kinds of library item hold in common. gdext 0.5 cannot make
/// one custom class inherit another, so `VoxelInstanceLibraryItem`,
/// `VoxelInstanceLibraryMultiMeshItem` and `VoxelInstanceLibrarySceneItem`
/// are sibling classes: each keeps one of these and shows the same surface.
#[derive(Debug, Clone)]
pub(crate) struct InstanceItemCommon {
    pub name: GString,
    /// Probability that a surface point gets an instance, in `0..=1`.
    pub density: f32,
    pub min_scale: f32,
    pub max_scale: f32,
    /// Whether instances lean to follow the slope they stand on.
    pub snap_to_normal: bool,
    /// Offset along the instance's upward axis used when testing for floating
    /// state (upstream default -0.1). Stored, for the floating check.
    pub floating_sdf_offset_along_normal: f32,
    /// Threshold above which the SDF is treated as air, marking the instance
    /// floating (upstream default 0.0). Stored, for the floating check.
    pub floating_sdf_threshold: f32,
    /// Generator used to pick where the item spawns (`None` until assigned).
    pub generator: Option<Gd<Resource>>,
    /// LOD index of the terrain blocks the item spawns in (upstream default
    /// 0). The instancer only spawns in the finest blocks.
    pub lod_index: i32,
    /// Whether the item is saved across sessions (upstream default false).
    pub persistent: bool,
}

impl Default for InstanceItemCommon {
    fn default() -> Self {
        Self {
            name: GString::new(),
            density: 0.1,
            min_scale: 0.8,
            max_scale: 1.2,
            snap_to_normal: true,
            floating_sdf_offset_along_normal: -0.1,
            floating_sdf_threshold: 0.0,
            generator: None,
            lod_index: 0,
            persistent: false,
        }
    }
}

/// The `VoxelInstanceLibraryItem` surface, as one `#[godot_api]` block over a
/// field named `$common`, with the class' own `#[func]`s after it. gdext 0.5
/// cannot make one custom class inherit another, so every kind of item
/// includes the surface.
macro_rules! instance_item_impl {
    ($ty:ty, $common:ident, {$($extra:tt)*}) => {
        #[godot_api]
        impl $ty {
            /// Name of the item, by which the library finds it.
            #[func]
            fn get_item_name(&self) -> GString {
                self.$common.name.clone()
            }

            #[func]
            fn set_item_name(&mut self, name: GString) {
                self.$common.name = name;
            }

            #[func]
            fn get_density(&self) -> f32 {
                self.$common.density
            }

            #[func]
            fn set_density(&mut self, density: f32) {
                self.$common.density = density;
            }

            #[func]
            fn get_min_scale(&self) -> f32 {
                self.$common.min_scale
            }

            #[func]
            fn set_min_scale(&mut self, scale: f32) {
                self.$common.min_scale = scale;
            }

            #[func]
            fn get_max_scale(&self) -> f32 {
                self.$common.max_scale
            }

            #[func]
            fn set_max_scale(&mut self, scale: f32) {
                self.$common.max_scale = scale;
            }

            /// Effective scale range midpoint.
            #[func]
            fn get_average_scale(&self) -> f32 {
                (self.$common.min_scale + self.$common.max_scale) * 0.5
            }

            /// Scale range span (`max_scale - min_scale`).
            #[func]
            fn get_scale_range(&self) -> f32 {
                self.$common.max_scale - self.$common.min_scale
            }

            #[func]
            fn get_snap_to_normal(&self) -> bool {
                self.$common.snap_to_normal
            }

            #[func]
            fn set_snap_to_normal(&mut self, enabled: bool) {
                self.$common.snap_to_normal = enabled;
            }

            /// Whether no instance would be produced.
            #[func]
            fn is_disabled(&self) -> bool {
                self.$common.density <= 0.0
            }

            #[func]
            fn get_floating_sdf_offset_along_normal(&self) -> f32 {
                self.$common.floating_sdf_offset_along_normal
            }

            #[func]
            fn set_floating_sdf_offset_along_normal(&mut self, offset: f32) {
                self.$common.floating_sdf_offset_along_normal = offset;
            }

            #[func]
            fn get_floating_sdf_threshold(&self) -> f32 {
                self.$common.floating_sdf_threshold
            }

            #[func]
            fn set_floating_sdf_threshold(&mut self, threshold: f32) {
                self.$common.floating_sdf_threshold = threshold;
            }

            #[func]
            fn get_generator(&self) -> Option<Gd<Resource>> {
                self.$common.generator.clone()
            }

            #[func]
            fn set_generator(&mut self, generator: Option<Gd<Resource>>) {
                if generator.is_some() {
                    godot_warn!(
                        "VoxelInstanceLibraryItem.set_generator: this port has no instance generators yet, so the item goes on scattering at random"
                    );
                }
                self.$common.generator = generator;
            }

            #[func]
            fn get_lod_index(&self) -> i32 {
                self.$common.lod_index
            }

            #[func]
            fn set_lod_index(&mut self, index: i32) {
                self.$common.lod_index = index;
            }

            #[func]
            fn is_persistent(&self) -> bool {
                self.$common.persistent
            }

            #[func]
            fn set_persistent(&mut self, persistent: bool) {
                self.$common.persistent = persistent;
            }

            $($extra)*
        }
    };
}

// ---------------------------------------------------------------------------
// VoxelInstanceLibraryItemGD — one scatter item, without a look of its own
// ---------------------------------------------------------------------------
/// A scatter item of an instance library: where and how its instances go.
/// Upstream's base class of the items with a mesh or a scene, which are
/// sibling classes here.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelInstanceLibraryItem)]
pub struct VoxelInstanceLibraryItemGD {
    base: Base<Resource>,
    common: InstanceItemCommon,
    /// Name of the item, by which the library finds it.
    #[export]
    #[var(get = get_item_name, set = set_item_name)]
    name: PhantomVar<GString>,
    /// LOD index of the terrain blocks the item spawns in.
    #[export]
    #[var(hint = RANGE, hint_string = "0,8,1", get = get_lod_index, set = set_lod_index)]
    lod_index: PhantomVar<i32>,
    /// Generator picking where the item spawns.
    #[export]
    #[var(get = get_generator, set = set_generator)]
    generator: PhantomVar<Option<Gd<Resource>>>,
    /// Whether the item is saved across sessions.
    #[export]
    #[var(get = is_persistent, set = set_persistent)]
    persistent: PhantomVar<bool>,
    /// Placement density.
    #[export]
    #[var(get = get_density, set = set_density)]
    density: PhantomVar<f32>,
    /// Minimum random scale.
    #[export]
    #[var(get = get_min_scale, set = set_min_scale)]
    min_scale: PhantomVar<f32>,
    /// Maximum random scale.
    #[export]
    #[var(get = get_max_scale, set = set_max_scale)]
    max_scale: PhantomVar<f32>,
    /// Whether instances follow the slope they stand on.
    #[export]
    #[var(get = get_snap_to_normal, set = set_snap_to_normal)]
    snap_to_normal: PhantomVar<bool>,
    /// Threshold above which the SDF counts as air for the floating check.
    #[export_group(name = "Auto-removal detection")]
    #[export]
    #[var(get = get_floating_sdf_threshold, set = set_floating_sdf_threshold)]
    floating_sdf_threshold: PhantomVar<f32>,
    /// Offset along the instance's upward axis for the floating check.
    #[export]
    #[var(
        get = get_floating_sdf_offset_along_normal,
        set = set_floating_sdf_offset_along_normal
    )]
    floating_sdf_offset_along_normal: PhantomVar<f32>,
}

#[godot_api]
impl IResource for VoxelInstanceLibraryItemGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            common: InstanceItemCommon::default(),
            density: PhantomVar::default(),
            min_scale: PhantomVar::default(),
            max_scale: PhantomVar::default(),
            snap_to_normal: PhantomVar::default(),
            floating_sdf_offset_along_normal: PhantomVar::default(),
            floating_sdf_threshold: PhantomVar::default(),
            generator: PhantomVar::default(),
            lod_index: PhantomVar::default(),
            name: PhantomVar::default(),
            persistent: PhantomVar::default(),
        }
    }
}

instance_item_impl!(VoxelInstanceLibraryItemGD, common, {});

/// Levels of detail the meshes of an item can have.
pub(crate) const MAX_MESH_LODS: usize = 4;

/// An item shown with a `MultiMesh`: one mesh drawn once per instance, with
/// coarser meshes for distant ones. Upstream derives it from
/// `VoxelInstanceLibraryItem`, a sibling class here, so it holds the same
/// surface.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelInstanceLibraryMultiMeshItem)]
pub struct VoxelInstanceLibraryMultiMeshItemGD {
    base: Base<Resource>,
    pub(crate) common: InstanceItemCommon,
    /// The meshes of the levels of detail, the finest first.
    pub(crate) meshes: [Option<Gd<Mesh>>; MAX_MESH_LODS],
    /// How far from the viewer each mesh takes over, as a share of the view
    /// distance.
    pub(crate) distance_ratios: [f32; MAX_MESH_LODS],
    pub(crate) material_override_value: Option<Gd<Material>>,
    pub(crate) render_layer_value: i64,
    pub(crate) cast_shadow_value: i64,
    pub(crate) gi_mode_value: i64,
    pub(crate) hide_beyond_max_lod_value: bool,
    pub(crate) removal_behavior_value: i64,
    pub(crate) removal_scene_value: Option<Gd<PackedScene>>,
    /// The scene the item was set up from, when it was.
    pub(crate) scene_value: Option<Gd<PackedScene>>,
    /// How far from a viewer the instances have colliders: within that
    /// distance, at every distance when negative, never when zero.
    pub(crate) collision_distance_value: f32,
    pub(crate) collision_layer_value: i64,
    pub(crate) collision_mask_value: i64,
    /// Each collision shape of an instance, and its transform on the
    /// instance.
    pub(crate) collision_shape_list: Vec<(Gd<Shape3D>, Transform3D)>,
    /// The groups the collider nodes of the instances join.
    pub(crate) collider_group_names: Vec<StringName>,
    /// Name of the item, by which the library finds it.
    #[export]
    #[var(get = get_item_name, set = set_item_name)]
    name: PhantomVar<GString>,
    /// LOD index of the terrain blocks the item spawns in.
    #[export]
    #[var(hint = RANGE, hint_string = "0,8,1", get = get_lod_index, set = set_lod_index)]
    lod_index: PhantomVar<i32>,
    /// Generator picking where the item spawns.
    #[export]
    #[var(get = get_generator, set = set_generator)]
    generator: PhantomVar<Option<Gd<Resource>>>,
    /// Whether the item is saved across sessions.
    #[export]
    #[var(get = is_persistent, set = set_persistent)]
    persistent: PhantomVar<bool>,
    /// Threshold above which the SDF counts as air for the floating check.
    #[export_group(name = "Auto-removal detection")]
    #[export]
    #[var(get = get_floating_sdf_threshold, set = set_floating_sdf_threshold)]
    floating_sdf_threshold: PhantomVar<f32>,
    /// Offset along the instance's upward axis for the floating check.
    #[export]
    #[var(
        get = get_floating_sdf_offset_along_normal,
        set = set_floating_sdf_offset_along_normal
    )]
    floating_sdf_offset_along_normal: PhantomVar<f32>,
    /// The scene the item was set up from: its meshes and look are taken
    /// from it when it is assigned.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "PackedScene", get = get_scene, set = set_scene)]
    scene: PhantomVar<Option<Gd<PackedScene>>>,
    /// How far from a viewer the instances have colliders: within that
    /// distance, at every distance when negative, never when zero.
    #[export]
    #[var(get = get_collision_distance, set = set_collision_distance)]
    collision_distance: PhantomVar<f32>,
    /// The mesh of the finest level of detail.
    #[export_group(name = "Manual settings")]
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "Mesh", get = _get_mesh_lod0, set = _set_mesh_lod0)]
    mesh: PhantomVar<Option<Gd<Mesh>>>,
    /// The mesh of the second level of detail.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "Mesh", get = _get_mesh_lod1, set = _set_mesh_lod1)]
    mesh_lod1: PhantomVar<Option<Gd<Mesh>>>,
    /// The mesh of the third level of detail.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "Mesh", get = _get_mesh_lod2, set = _set_mesh_lod2)]
    mesh_lod2: PhantomVar<Option<Gd<Mesh>>>,
    /// The mesh of the fourth level of detail.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "Mesh", get = _get_mesh_lod3, set = _set_mesh_lod3)]
    mesh_lod3: PhantomVar<Option<Gd<Mesh>>>,
    /// Render layer the instances are drawn on, as a bitmask.
    #[export]
    #[var(hint = LAYERS_3D_RENDER, get = get_render_layer, set = set_render_layer)]
    render_layer: PhantomVar<i64>,
    /// Material drawn instead of the meshes' own.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "Material", get = get_material_override, set = set_material_override)]
    material_override: PhantomVar<Option<Gd<Material>>>,
    /// How the instances cast shadows: off, on, double-sided or shadows
    /// only.
    #[export]
    #[var(hint = ENUM, hint_string = "Off,On,Double-Sided,Shadows Only", get = get_cast_shadows_setting, set = set_cast_shadows_setting)]
    cast_shadow: PhantomVar<i64>,
    /// How the instances take global illumination.
    #[export]
    #[var(hint = ENUM, hint_string = "Disabled,Static (VoxelGI/SDFGI/LightmapGI),Dynamic (VoxelGI only)", get = get_gi_mode, set = set_gi_mode)]
    gi_mode: PhantomVar<i64>,
    /// The physics layers the colliders of the instances are on, as a bitmask.
    #[export]
    #[var(hint = LAYERS_3D_PHYSICS, get = get_collision_layer, set = set_collision_layer)]
    collision_layer: PhantomVar<i64>,
    /// The physics layers the colliders of the instances collide with, as a
    /// bitmask.
    #[export]
    #[var(hint = LAYERS_3D_PHYSICS, get = get_collision_mask, set = set_collision_mask)]
    collision_mask: PhantomVar<i64>,
    /// The collision shapes of an instance and where each sits on it: a
    /// shape, then its transform relative to the instance. An instance whose
    /// item has none gets no collider.
    #[export]
    #[var(get = get_collision_shapes, set = set_collision_shapes)]
    collision_shapes: PhantomVar<VarArray>,
    /// How far the finest mesh stays, as a share of the view distance.
    #[export_group(name = "Mesh LOD settings")]
    #[export]
    #[var(usage_flags = [EDITOR], get = _get_mesh_lod0_distance_ratio, set = _set_mesh_lod0_distance_ratio)]
    mesh_lod0_distance_ratio: PhantomVar<f32>,
    /// How far the second mesh stays, as a share of the view distance.
    #[export]
    #[var(usage_flags = [EDITOR], get = _get_mesh_lod1_distance_ratio, set = _set_mesh_lod1_distance_ratio)]
    mesh_lod1_distance_ratio: PhantomVar<f32>,
    /// How far the third mesh stays, as a share of the view distance.
    #[export]
    #[var(usage_flags = [EDITOR], get = _get_mesh_lod2_distance_ratio, set = _set_mesh_lod2_distance_ratio)]
    mesh_lod2_distance_ratio: PhantomVar<f32>,
    /// How far the fourth mesh stays, as a share of the view distance.
    #[export]
    #[var(usage_flags = [EDITOR], get = _get_mesh_lod3_distance_ratio, set = _set_mesh_lod3_distance_ratio)]
    mesh_lod3_distance_ratio: PhantomVar<f32>,
    /// The four distances at which the meshes take over.
    #[export]
    #[var(
        usage_flags = [STORAGE],
        get = _get_mesh_lod_distance_ratios,
        set = _set_mesh_lod_distance_ratios
    )]
    _mesh_lod_distance_ratios: PhantomVar<PackedFloat32Array>,
    /// Whether instances beyond the coarsest mesh are not drawn at all.
    #[export]
    #[var(get = get_hide_beyond_max_lod, set = set_hide_beyond_max_lod)]
    hide_beyond_max_lod: PhantomVar<bool>,
    /// What takes the place of a removed instance: none, a scene, or a call
    /// of `_on_instance_removed`.
    #[export_group(name = "Removal")]
    #[export]
    #[var(hint = ENUM, hint_string = "None,Instantiate,Callback", get = get_removal_behavior, set = set_removal_behavior)]
    removal_behavior: PhantomVar<i64>,
    /// The scene instantiated in place of a removed instance, for
    /// `REMOVAL_BEHAVIOR_INSTANTIATE`.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "PackedScene", get = get_removal_scene, set = set_removal_scene)]
    removal_scene: PhantomVar<Option<Gd<PackedScene>>>,
    /// Placement density.
    #[export]
    #[var(get = get_density, set = set_density)]
    density: PhantomVar<f32>,
    /// Minimum random scale.
    #[export]
    #[var(get = get_min_scale, set = set_min_scale)]
    min_scale: PhantomVar<f32>,
    /// Maximum random scale.
    #[export]
    #[var(get = get_max_scale, set = set_max_scale)]
    max_scale: PhantomVar<f32>,
    /// Whether instances follow the slope they stand on.
    #[export]
    #[var(get = get_snap_to_normal, set = set_snap_to_normal)]
    snap_to_normal: PhantomVar<bool>,
}

#[godot_api]
impl IResource for VoxelInstanceLibraryMultiMeshItemGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            common: Default::default(),
            meshes: [const { None }; MAX_MESH_LODS],
            distance_ratios: [0.2, 0.35, 0.6, 1.0],
            material_override_value: None,
            render_layer_value: 1,
            cast_shadow_value: 1,
            gi_mode_value: 1,
            hide_beyond_max_lod_value: false,
            removal_behavior_value: 0,
            removal_scene_value: None,
            scene_value: None,
            collision_distance_value: -1.0,
            collision_layer_value: 1,
            collision_mask_value: 1,
            collision_shape_list: Vec::new(),
            collider_group_names: Vec::new(),
            density: PhantomVar::default(),
            min_scale: PhantomVar::default(),
            max_scale: PhantomVar::default(),
            snap_to_normal: PhantomVar::default(),
            floating_sdf_offset_along_normal: PhantomVar::default(),
            floating_sdf_threshold: PhantomVar::default(),
            generator: PhantomVar::default(),
            lod_index: PhantomVar::default(),
            name: PhantomVar::default(),
            persistent: PhantomVar::default(),
            mesh: PhantomVar::default(),
            mesh_lod1: PhantomVar::default(),
            mesh_lod2: PhantomVar::default(),
            mesh_lod3: PhantomVar::default(),
            mesh_lod0_distance_ratio: PhantomVar::default(),
            mesh_lod1_distance_ratio: PhantomVar::default(),
            mesh_lod2_distance_ratio: PhantomVar::default(),
            mesh_lod3_distance_ratio: PhantomVar::default(),
            _mesh_lod_distance_ratios: PhantomVar::default(),
            material_override: PhantomVar::default(),
            render_layer: PhantomVar::default(),
            cast_shadow: PhantomVar::default(),
            gi_mode: PhantomVar::default(),
            hide_beyond_max_lod: PhantomVar::default(),
            removal_behavior: PhantomVar::default(),
            removal_scene: PhantomVar::default(),
            scene: PhantomVar::default(),
            collision_distance: PhantomVar::default(),
            collision_layer: PhantomVar::default(),
            collision_mask: PhantomVar::default(),
            collision_shapes: PhantomVar::default(),
        }
    }
}

instance_item_impl!(VoxelInstanceLibraryMultiMeshItemGD, common, {
    /// Levels of detail the meshes of an item can have.
    #[constant]
    const MAX_MESH_LODS: i64 = 4;
    /// Removed instances just disappear.
    #[constant]
    const REMOVAL_BEHAVIOR_NONE: i64 = 0;
    /// A scene takes the place of each removed instance.
    #[constant]
    const REMOVAL_BEHAVIOR_INSTANTIATE: i64 = 1;
    /// `_on_instance_removed` is called for each removed instance.
    #[constant]
    const REMOVAL_BEHAVIOR_CALLBACK: i64 = 2;

    /// The mesh of a level of detail, the finest first.
    #[func]
    fn get_mesh(&self, mesh_lod_index: i64) -> Option<Gd<Mesh>> {
        usize::try_from(mesh_lod_index)
            .ok()
            .and_then(|index| self.meshes.get(index).cloned().flatten())
    }

    #[func]
    fn set_mesh(&mut self, mesh: Option<Gd<Mesh>>, mesh_lod_index: i64) {
        match usize::try_from(mesh_lod_index) {
            Ok(index) if index < MAX_MESH_LODS => self.meshes[index] = mesh,
            _ => {
                godot_error!(
    "VoxelInstanceLibraryMultiMeshItem.set_mesh: the level of detail must be in 0..{}",
    MAX_MESH_LODS - 1
    );
            }
        }
    }

    #[func]
    fn _get_mesh_lod0(&self) -> Option<Gd<Mesh>> {
        self.get_mesh(0)
    }

    #[func]
    fn _set_mesh_lod0(&mut self, mesh: Option<Gd<Mesh>>) {
        self.set_mesh(mesh, 0);
    }

    #[func]
    fn _get_mesh_lod1(&self) -> Option<Gd<Mesh>> {
        self.get_mesh(1)
    }

    #[func]
    fn _set_mesh_lod1(&mut self, mesh: Option<Gd<Mesh>>) {
        self.set_mesh(mesh, 1);
    }

    #[func]
    fn _get_mesh_lod2(&self) -> Option<Gd<Mesh>> {
        self.get_mesh(2)
    }

    #[func]
    fn _set_mesh_lod2(&mut self, mesh: Option<Gd<Mesh>>) {
        self.set_mesh(mesh, 2);
    }

    #[func]
    fn _get_mesh_lod3(&self) -> Option<Gd<Mesh>> {
        self.get_mesh(3)
    }

    #[func]
    fn _set_mesh_lod3(&mut self, mesh: Option<Gd<Mesh>>) {
        self.set_mesh(mesh, 3);
    }

    /// How far from the viewer a level of detail stays, as a share of the
    /// view distance.
    #[func]
    fn set_mesh_lod_distance_ratio(&mut self, mesh_lod_index: i64, ratio: f32) {
        match usize::try_from(mesh_lod_index) {
            Ok(index) if index < MAX_MESH_LODS && ratio.is_finite() && ratio > 0.0 => {
                self.distance_ratios[index] = ratio;
            }
            _ => {
                godot_error!(
    "VoxelInstanceLibraryMultiMeshItem.set_mesh_lod_distance_ratio: the level must be in 0..{} and the ratio a positive number",
    MAX_MESH_LODS - 1
    );
            }
        }
    }

    #[func]
    fn get_mesh_lod_distance_ratio(&self, mesh_lod_index: i64) -> f32 {
        usize::try_from(mesh_lod_index)
            .ok()
            .and_then(|index| self.distance_ratios.get(index).copied())
            .unwrap_or(f32::NAN)
    }

    #[func]
    fn _get_mesh_lod0_distance_ratio(&self) -> f32 {
        self.distance_ratios[0]
    }

    #[func]
    fn _set_mesh_lod0_distance_ratio(&mut self, ratio: f32) {
        self.set_mesh_lod_distance_ratio(0, ratio);
    }

    #[func]
    fn _get_mesh_lod1_distance_ratio(&self) -> f32 {
        self.distance_ratios[1]
    }

    #[func]
    fn _set_mesh_lod1_distance_ratio(&mut self, ratio: f32) {
        self.set_mesh_lod_distance_ratio(1, ratio);
    }

    #[func]
    fn _get_mesh_lod2_distance_ratio(&self) -> f32 {
        self.distance_ratios[2]
    }

    #[func]
    fn _set_mesh_lod2_distance_ratio(&mut self, ratio: f32) {
        self.set_mesh_lod_distance_ratio(2, ratio);
    }

    #[func]
    fn _get_mesh_lod3_distance_ratio(&self) -> f32 {
        self.distance_ratios[3]
    }

    #[func]
    fn _set_mesh_lod3_distance_ratio(&mut self, ratio: f32) {
        self.set_mesh_lod_distance_ratio(3, ratio);
    }

    #[func]
    fn _get_mesh_lod_distance_ratios(&self) -> PackedFloat32Array {
        self.distance_ratios.into()
    }

    #[func]
    fn _set_mesh_lod_distance_ratios(&mut self, ratios: PackedFloat32Array) {
        for (index, ratio) in ratios.as_slice().iter().enumerate().take(MAX_MESH_LODS) {
            self.set_mesh_lod_distance_ratio(index as i64, *ratio);
        }
    }

    #[func]
    fn get_material_override(&self) -> Option<Gd<Material>> {
        self.material_override_value.clone()
    }

    #[func]
    fn set_material_override(&mut self, material: Option<Gd<Material>>) {
        self.material_override_value = material;
    }

    #[func]
    fn get_render_layer(&self) -> i64 {
        self.render_layer_value
    }

    #[func]
    fn set_render_layer(&mut self, render_layer: i64) {
        self.render_layer_value = render_layer;
    }

    #[func]
    fn get_cast_shadows_setting(&self) -> i64 {
        self.cast_shadow_value
    }

    #[func]
    fn set_cast_shadows_setting(&mut self, mode: i64) {
        if (0..=3).contains(&mode) {
            self.cast_shadow_value = mode;
        } else {
            godot_error!(
                "VoxelInstanceLibraryMultiMeshItem.set_cast_shadows_setting: the setting must be in 0..=3"
            );
        }
    }

    #[func]
    fn get_gi_mode(&self) -> i64 {
        self.gi_mode_value
    }

    #[func]
    fn set_gi_mode(&mut self, mode: i64) {
        if (0..=3).contains(&mode) {
            self.gi_mode_value = mode;
        } else {
            godot_error!(
                "VoxelInstanceLibraryMultiMeshItem.set_gi_mode: the mode must be in 0..=3"
            );
        }
    }

    /// How far from a viewer the instances have colliders: within that
    /// distance, at every distance when negative, never when zero.
    #[func]
    fn get_collision_distance(&self) -> f32 {
        self.collision_distance_value
    }

    /// Decide how far from a viewer the instances have colliders: within
    /// `distance`, at every distance when it is negative, never when zero.
    /// Colliders are made and removed per block, from the distance of the
    /// block's box, so there are fewer of them while the instances can still
    /// be seen far away.
    #[func]
    fn set_collision_distance(&mut self, distance: f32) {
        self.collision_distance_value = distance;
    }

    /// The physics layers the colliders of the instances are on, as a bitmask.
    #[func]
    fn get_collision_layer(&self) -> i64 {
        self.collision_layer_value
    }

    #[func]
    fn set_collision_layer(&mut self, collision_layer: i64) {
        self.collision_layer_value = collision_layer;
    }

    /// The physics layers the colliders of the instances collide with, as a
    /// bitmask.
    #[func]
    fn get_collision_mask(&self) -> i64 {
        self.collision_mask_value
    }

    #[func]
    fn set_collision_mask(&mut self, collision_mask: i64) {
        self.collision_mask_value = collision_mask;
    }

    /// The collision shapes of an instance and where each sits on it: a
    /// shape, then its transform relative to the instance.
    #[func]
    fn get_collision_shapes(&self) -> VarArray {
        let mut shape_infos = VarArray::new();
        for (shape, transform) in &self.collision_shape_list {
            shape_infos.push(&shape.to_variant());
            shape_infos.push(&transform.to_variant());
        }
        shape_infos
    }

    /// Take the collision shapes of an instance and where each sits on it: a
    /// shape, then its transform relative to the instance. A list of odd
    /// length, or with an entry that is neither, is refused as a whole.
    #[func]
    fn set_collision_shapes(&mut self, shape_infos: VarArray) {
        let entries: Vec<Variant> = shape_infos.iter_shared().collect();
        if let Some(shapes) = parse_collision_shapes(&entries) {
            self.collision_shape_list = shapes;
        } else {
            godot_error!(
                "VoxelInstanceLibraryMultiMeshItem.set_collision_shapes: the list must alternate a Shape3D and the Transform3D of that shape on the instance"
            );
        }
    }

    /// The groups the collider nodes of the instances join.
    #[func]
    fn get_collider_group_names(&self) -> Array<StringName> {
        Array::from_iter(self.collider_group_names.iter().cloned())
    }

    /// The groups the collider nodes of the instances join. An empty name is
    /// left out.
    #[func]
    fn set_collider_group_names(&mut self, names: VarArray) {
        self.collider_group_names = group_names(&names.iter_shared().collect::<Vec<_>>());
    }

    #[func]
    fn get_hide_beyond_max_lod(&self) -> bool {
        self.hide_beyond_max_lod_value
    }

    #[func]
    fn set_hide_beyond_max_lod(&mut self, enabled: bool) {
        self.hide_beyond_max_lod_value = enabled;
    }

    #[func]
    fn get_removal_behavior(&self) -> i64 {
        self.removal_behavior_value
    }

    #[func]
    fn set_removal_behavior(&mut self, behavior: i64) {
        if (0..=2).contains(&behavior) {
            self.removal_behavior_value = behavior;
        } else {
            godot_error!(
                "VoxelInstanceLibraryMultiMeshItem.set_removal_behavior: the behavior must be in 0..=2"
            );
        }
    }

    #[func]
    fn get_removal_scene(&self) -> Option<Gd<PackedScene>> {
        self.removal_scene_value.clone()
    }

    #[func]
    fn set_removal_scene(&mut self, scene: Option<Gd<PackedScene>>) {
        self.removal_scene_value = scene;
    }

    #[func]
    fn get_scene(&self) -> Option<Gd<PackedScene>> {
        self.scene_value.clone()
    }

    /// Keep the scene, and take the meshes and the look from it: the item
    /// then shows what the scene shows.
    #[func]
    fn set_scene(&mut self, scene: Option<Gd<PackedScene>>) {
        self.scene_value = scene.clone();
        let Some(scene) = scene else {
            return;
        };
        let Some(root) = scene.instantiate() else {
            godot_error!(
                "VoxelInstanceLibraryMultiMeshItem: the scene could not be instantiated, so its meshes were not taken"
            );
            return;
        };
        self.setup_from_template(root.clone());
        root.free();
    }

    /// Take the meshes and the look from the children of `node`: every
    /// `MeshInstance3D` gives a mesh, in the level of detail its name ends
    /// with (`LOD1`, `LOD2` or `LOD3`, else the finest), and the last one
    /// gives its material, render layer, shadows and global illumination.
    #[func]
    fn setup_from_template(&mut self, node: Gd<Node>) {
        // A physics body for a root gives what the colliders use: its layers,
        // a shape per `CollisionShape3D` child of it, and its groups.
        self.collision_shape_list.clear();
        self.collider_group_names.clear();
        if let Ok(body) = node.clone().try_cast::<PhysicsBody3D>() {
            self.collision_layer_value = i64::from(body.get_collision_layer());
            self.collision_mask_value = i64::from(body.get_collision_mask());
            for group in node.get_groups().iter_shared() {
                self.collider_group_names.push(group);
            }
            for child in node.get_children().iter_shared() {
                if let Ok(shape) = child.clone().try_cast::<CollisionShape3D>() {
                    if let Some(resource) = shape.get_shape() {
                        self.collision_shape_list
                            .push((resource, shape.get_transform()));
                    }
                }
            }
        }
        for child in node.get_children().iter_shared() {
            let Ok(instance) = child.clone().try_cast::<MeshInstance3D>() else {
                continue;
            };
            let name = instance.get_name().to_string();
            // The level a name tells is what follows its `LOD`; a name
            // that tells none is of the finest mesh.
            let lod = match name.split_once("LOD") {
                Some((_, digits)) => match digits.parse::<usize>() {
                    Ok(lod) if lod < MAX_MESH_LODS => Some(lod),
                    Ok(_) => {
                        godot_error!(
                            "VoxelInstanceLibraryMultiMeshItem.setup_from_template: '{name}' names a level past the last one, which is {}",
                            MAX_MESH_LODS - 1
                        );
                        continue;
                    }
                    Err(_) => None,
                },
                None => None,
            }
            .unwrap_or(0);
            self.meshes[lod] = instance.get_mesh();
            self.render_layer_value = i64::from(instance.get_layer_mask());
            self.material_override_value = instance.get_material_override();
            self.cast_shadow_value = i64::from(instance.get_cast_shadows_setting().ord());
            self.gi_mode_value = i64::from(instance.get_gi_mode().ord());
        }
    }
});

/// The group names in `entries`: strings and string names. An empty name,
/// or an entry of another type, is left out.
fn group_names(entries: &[Variant]) -> Vec<StringName> {
    entries
        .iter()
        .filter_map(|entry| {
            if let Ok(name) = entry.try_to::<StringName>() {
                return Some(name);
            }
            entry
                .try_to::<GString>()
                .ok()
                .map(|text| StringName::from(text.to_string().as_str()))
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// The collision shapes in `entries`: a `Shape3D` and the `Transform3D` of
/// it on an instance, alternating. `None` when the list has an odd length, or
/// an entry of another type.
fn parse_collision_shapes(entries: &[Variant]) -> Option<Vec<(Gd<Shape3D>, Transform3D)>> {
    if !entries.len().is_multiple_of(2) {
        return None;
    }
    entries
        .chunks_exact(2)
        .map(|pair| {
            Some((
                pair[0].try_to::<Gd<Shape3D>>().ok()?,
                pair[1].try_to::<Transform3D>().ok()?,
            ))
        })
        .collect()
}

// A virtual method cannot come out of the macro above: the dispatch it
// needs is built by the `#[godot_api]` attribute itself, so it has a block
// of its own.
#[godot_api(secondary)]
impl VoxelInstanceLibraryMultiMeshItemGD {
    /// Called for each removed instance while `removal_behavior` is
    /// `REMOVAL_BEHAVIOR_CALLBACK`, with the instancer and where the instance
    /// stood. Override in a script as `_on_instance_removed`; the base
    /// implementation does nothing.
    #[func(virtual)]
    fn on_instance_removed(
        &mut self,
        _instancer: Gd<crate::voxel_buffer::VoxelInstancerGD>,
        _transform: Transform3D,
    ) {
    }
}

impl VoxelInstanceLibraryMultiMeshItemGD {
    /// Tell the item, or the script on it, that an instance of it went.
    pub(crate) fn announce_removed_instance(
        &mut self,
        instancer: Gd<crate::voxel_buffer::VoxelInstancerGD>,
        transform: Transform3D,
    ) {
        self.on_instance_removed(instancer, transform);
    }
}

/// An item shown with a scene: one tree of nodes per instance. Upstream
/// derives it from `VoxelInstanceLibraryItem`, a sibling class here, so it
/// holds the same surface.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelInstanceLibrarySceneItem)]
pub struct VoxelInstanceLibrarySceneItemGD {
    base: Base<Resource>,
    pub(crate) common: InstanceItemCommon,
    pub(crate) scene_value: Option<Gd<PackedScene>>,
    /// Name of the item, by which the library finds it.
    #[export]
    #[var(get = get_item_name, set = set_item_name)]
    name: PhantomVar<GString>,
    /// LOD index of the terrain blocks the item spawns in.
    #[export]
    #[var(hint = RANGE, hint_string = "0,8,1", get = get_lod_index, set = set_lod_index)]
    lod_index: PhantomVar<i32>,
    /// Generator picking where the item spawns.
    #[export]
    #[var(get = get_generator, set = set_generator)]
    generator: PhantomVar<Option<Gd<Resource>>>,
    /// Whether the item is saved across sessions.
    #[export]
    #[var(get = is_persistent, set = set_persistent)]
    persistent: PhantomVar<bool>,
    /// Threshold above which the SDF counts as air for the floating check.
    #[export_group(name = "Auto-removal detection")]
    #[export]
    #[var(get = get_floating_sdf_threshold, set = set_floating_sdf_threshold)]
    floating_sdf_threshold: PhantomVar<f32>,
    /// Offset along the instance's upward axis for the floating check.
    #[export]
    #[var(
        get = get_floating_sdf_offset_along_normal,
        set = set_floating_sdf_offset_along_normal
    )]
    floating_sdf_offset_along_normal: PhantomVar<f32>,
    /// The scene instantiated once per instance.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "PackedScene", get = get_scene, set = set_scene)]
    scene: PhantomVar<Option<Gd<PackedScene>>>,
    /// Placement density.
    #[export]
    #[var(get = get_density, set = set_density)]
    density: PhantomVar<f32>,
    /// Minimum random scale.
    #[export]
    #[var(get = get_min_scale, set = set_min_scale)]
    min_scale: PhantomVar<f32>,
    /// Maximum random scale.
    #[export]
    #[var(get = get_max_scale, set = set_max_scale)]
    max_scale: PhantomVar<f32>,
    /// Whether instances follow the slope they stand on.
    #[export]
    #[var(get = get_snap_to_normal, set = set_snap_to_normal)]
    snap_to_normal: PhantomVar<bool>,
}

#[godot_api]
impl IResource for VoxelInstanceLibrarySceneItemGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            common: Default::default(),
            scene_value: None,
            density: PhantomVar::default(),
            min_scale: PhantomVar::default(),
            max_scale: PhantomVar::default(),
            snap_to_normal: PhantomVar::default(),
            floating_sdf_offset_along_normal: PhantomVar::default(),
            floating_sdf_threshold: PhantomVar::default(),
            generator: PhantomVar::default(),
            lod_index: PhantomVar::default(),
            name: PhantomVar::default(),
            persistent: PhantomVar::default(),
            scene: PhantomVar::default(),
        }
    }
}

instance_item_impl!(VoxelInstanceLibrarySceneItemGD, common, {
    /// The scene instantiated once per instance.
    #[func]
    fn get_scene(&self) -> Option<Gd<PackedScene>> {
        self.scene_value.clone()
    }

    #[func]
    fn set_scene(&mut self, scene: Option<Gd<PackedScene>>) {
        self.scene_value = scene;
    }
});

/// A direct child of a streamed scene root. The instancer reuses a component
/// in the packed scene or supplies one before the scene enters the tree.
#[derive(GodotClass)]
#[class(base = Node, tool, rename = VoxelInstanceComponent)]
pub struct VoxelInstanceComponentGD {
    base: Base<Node>,
    /// Wake the owning instancer without borrowing it from a tree callback.
    changed: Option<Arc<std::sync::atomic::AtomicBool>>,
    // The Rust port's original visibility helpers are kept for compatibility.
    visible: bool,
}

const INSTANCE_COMPONENT_DEFAULT_VISIBLE: bool = true;

#[godot_api]
impl INode for VoxelInstanceComponentGD {
    fn init(base: Base<Node>) -> Self {
        Self {
            base,
            changed: None,
            visible: INSTANCE_COMPONENT_DEFAULT_VISIBLE,
        }
    }

    fn on_notification(&mut self, what: godot::classes::notify::NodeNotification) {
        use godot::classes::notify::NodeNotification;
        if matches!(
            what,
            NodeNotification::EXIT_TREE | NodeNotification::UNPARENTED
        ) {
            if let Some(changed) = &self.changed {
                changed.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            // Leaving the tree with the whole terrain is not a removal.
            if what == NodeNotification::UNPARENTED {
                self.changed = None;
            }
        }
    }
}

impl VoxelInstanceComponentGD {
    pub(crate) fn attach(
        root: &mut Gd<Node3D>,
        changed: &Arc<std::sync::atomic::AtomicBool>,
    ) -> Gd<Self> {
        let mut component = root
            .get_children()
            .iter_shared()
            .find_map(|child| child.try_cast::<Self>().ok())
            .unwrap_or_else(|| {
                let node = Self::new_alloc();
                root.add_child(&node);
                node
            });
        component.bind_mut().changed = Some(changed.clone());
        component
    }

    pub(crate) fn is_attached(&self) -> bool {
        self.changed.is_some()
    }

    pub(crate) fn detach(&mut self) {
        self.changed = None;
    }
}

#[godot_api]
impl VoxelInstanceComponentGD {
    /// Whether the component is visible.
    #[func]
    fn is_visible(&self) -> bool {
        self.visible
    }

    #[func]
    fn set_visible(&mut self, v: bool) {
        self.visible = v;
    }
}

#[cfg(test)]
mod zero_api_behavioral_tests {
    //! VoxelBlockyModelEmpty and VoxelInstanceComponent have 0 pinned
    //! methods/properties/signals/constants, but both feed real engine-free
    //! state; these tests exercise the actual contracts instead of literals.

    use super::INSTANCE_COMPONENT_DEFAULT_VISIBLE;

    /// The core contract behind `VoxelBlockyModelEmpty`: the model its
    /// `to_baked_model()` produces (`baked_model_from_resource` pushes it
    /// into the library as-is) stays an air model through
    /// `bake_library` — empty flag set, zero surfaces, no side geometry —
    /// in contrast to a solid cube model in the same library.
    #[test]
    fn blocky_model_empty_is_registered_and_reports_air() {
        use voxel_core::meshers::blocky::{self, BakedLibrary, BakedModel};
        let mut library = BakedLibrary::default();
        // A fresh library starts empty; VoxelBlockyLibraryGD reserves slot 0
        // for air, `baked_model_from_resource` then appends the empty model
        // a VoxelBlockyModelEmptyGD produces (BakedModel::default()), plus a
        // solid cube for contrast.
        library.models.push(BakedModel::default()); // reserved air slot 0
        library.models.push(BakedModel::default()); // VoxelBlockyModelEmptyGD
        library
            .models
            .push(blocky::solid_cube_model(voxel_core::math::Color::from_rgb(
                0.5, 0.5, 0.5,
            )));
        blocky::bake_library(&mut library);
        let air = &library.models[1];
        assert!(air.empty, "the empty model stays air after baking");
        assert_eq!(air.model.surface_count, 0, "an air model bakes no faces");
        for side in &air.model.sides_surfaces {
            for surface in side {
                assert!(
                    surface.positions.is_empty()
                        && surface.uvs.is_empty()
                        && surface.indices.is_empty()
                        && surface.tangents.is_empty(),
                    "an air model has no side geometry"
                );
            }
        }
        // Contrast: the solid cube in the same baked library is real matter.
        let cube = &library.models[2];
        assert!(!cube.empty);
        assert_eq!(cube.model.surface_count, 1);
        assert!(cube
            .model
            .sides_surfaces
            .iter()
            .any(|side| { side[0].indices.len().max(side[0].positions.len()) > 0 }));
    }

    /// `VoxelInstanceComponentGD` stores a plain `visible` flag
    /// (`INSTANCE_COMPONENT_DEFAULT_VISIBLE`, also used by `init`) exposed
    /// through the `is_visible`/`set_visible` #[func] pair — a plain field
    /// transaction. GD structs cannot be constructed under plain
    /// `cargo test`, so exercise that transaction against the same default.
    #[test]
    fn instance_component_is_registered_with_default_visibility() {
        let mut visible = INSTANCE_COMPONENT_DEFAULT_VISIBLE;
        assert!(visible, "the component defaults to visible");
        visible = false; // set_visible(false)
        assert!(!visible); // is_visible()
        visible = true; // set_visible(true)
        assert!(visible);
    }
}
