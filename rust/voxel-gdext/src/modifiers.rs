//! Scene nodes that add or remove shapes from a variable-LOD terrain.

use std::sync::Arc;

use crate::lod_terrain::VoxelLodTerrainGD;
use crate::mesh_sdf::VoxelMeshSDFGD;
use godot::classes::notify::Node3DNotification;
use godot::classes::Node;
use godot::prelude::*;
use voxel_core::edition::mesh_sdf::MeshSdf;
use voxel_core::math::{Transform3f, Vector3f};
use voxel_core::modifiers::{
    MeshModifier, ModifierStack, SdfOperation, SphereModifier, VoxelModifier,
};

// ---------------------------------------------------------------------------
// VoxelModifierGD — Node3D base for SDF modifiers
// ---------------------------------------------------------------------------
/// Base class of the modifier nodes. Modifiers extend the generator: each
/// one blends a shape into the terrain its parent `VoxelLodTerrain`
/// generates, without editing it, so hand edits override them and the
/// terrain returns to the generator's output where they move away. Only
/// smooth terrain (SDF) is affected. The base class itself does nothing.
#[derive(GodotClass)]
#[class(base = Node3D, tool, rename = VoxelModifier)]
pub struct VoxelModifierGD {
    base: Base<Node3D>,
    #[export]
    #[var(hint = ENUM, hint_string = "Add,Remove")]
    operation: i32,
    #[export]
    #[var(hint = RANGE, hint_string = "0.0, 100.0, 0.1")]
    smoothness: f32,
}
#[godot_api]
impl INode3D for VoxelModifierGD {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            base,
            operation: 0,
            smoothness: 0.0,
        }
    }
}

#[godot_api]
impl VoxelModifierGD {
    /// Operation: performs SDF union (canonical `OPERATION_ADD`).
    #[constant]
    const OPERATION_ADD: i64 = 0;
    /// Operation: performs SDF subtraction (canonical `OPERATION_REMOVE`).
    #[constant]
    const OPERATION_REMOVE: i64 = 1;

    /// The modifier category name (base type).
    #[func]
    fn get_category(&self) -> GString {
        "modifier".to_godot()
    }
}

/// A modifier node's entry in its parent terrain.
struct ModifierLink {
    terrain: Gd<VoxelLodTerrainGD>,
    /// `None` while the node has nothing to apply, such as a mesh modifier
    /// whose resource is not baked.
    entry: Option<Arc<dyn VoxelModifier>>,
}

/// What the modifier nodes share. gdext 0.5 cannot make one custom class
/// inherit another, so each concrete node owns this instead of extending
/// [`VoxelModifierGD`].
#[derive(Default)]
struct ModifierState {
    /// `0` adds, `1` removes: the values of `VoxelModifier.Operation`.
    operation: i32,
    smoothness: f32,
    link: Option<ModifierLink>,
}

impl ModifierState {
    fn operation(&self) -> SdfOperation {
        if self.operation == 1 {
            SdfOperation::Subtract
        } else {
            SdfOperation::Add
        }
    }

    /// Whether the node is attached to a terrain.
    fn linked(&self) -> bool {
        self.link.is_some()
    }

    /// Registers `entry` with the terrain this node is a child of. The
    /// parent must be a `VoxelLodTerrain`: under any other node a modifier
    /// does nothing.
    fn attach(&mut self, parent: Option<Gd<Node>>, entry: Option<Arc<dyn VoxelModifier>>) {
        self.detach();
        let parent = parent.and_then(|node| node.try_cast::<VoxelLodTerrainGD>().ok());
        self.link = parent.map(|mut terrain| {
            if let Some(entry) = &entry {
                let stack = terrain.bind().modifier_stack();
                stack.push(Arc::clone(entry));
                terrain.bind_mut().refresh_modifiers(entry.aabb());
            }
            ModifierLink { terrain, entry }
        });
    }

    /// Unregisters the node's entry and brings back the terrain it covered.
    fn detach(&mut self) {
        let Some(link) = self.link.take() else {
            return;
        };
        let mut terrain = link.terrain;
        if !terrain.is_instance_valid() {
            return;
        }
        if let Some(entry) = &link.entry {
            let stack = terrain.bind().modifier_stack();
            stack.remove(entry);
            terrain.bind_mut().refresh_modifiers(entry.aabb());
        }
    }

    /// Swaps the entry for a rebuilt one, bringing back the terrain the old
    /// one covered and changing the terrain the new one covers.
    fn replace(&mut self, entry: Option<Arc<dyn VoxelModifier>>) {
        let Some(link) = self.link.as_mut() else {
            return;
        };
        if !link.terrain.is_instance_valid() {
            self.link = None;
            return;
        }
        let stack = link.terrain.bind().modifier_stack();
        let previous = std::mem::replace(&mut link.entry, entry);
        if let Some(previous) = &previous {
            stack.remove(previous);
        }
        if let Some(entry) = &link.entry {
            stack.push(Arc::clone(entry));
        }
        let mut terrain = link.terrain.clone();
        if let Some(previous) = &previous {
            terrain.bind_mut().refresh_modifiers(previous.aabb());
        }
        if let Some(entry) = &link.entry {
            terrain.bind_mut().refresh_modifiers(entry.aabb());
        }
    }
}

/// [`Transform3D`] to the engine-agnostic [`Transform3f`], in voxel units.
fn core_transform(transform: Transform3D) -> Transform3f {
    let rows = transform.basis.rows;
    Transform3f {
        basis: voxel_core::math::Basis3f {
            rows: [
                Vector3f::new(rows[0].x, rows[0].y, rows[0].z),
                Vector3f::new(rows[1].x, rows[1].y, rows[1].z),
                Vector3f::new(rows[2].x, rows[2].y, rows[2].z),
            ],
        },
        origin: Vector3f::new(transform.origin.x, transform.origin.y, transform.origin.z),
    }
}

/// Port extension shared by the modifier nodes: blend one modifier into the
/// SDF channel of `buffer`, whose first voxel is at `origin`. Returns how
/// many voxels changed, or `-1` when `buffer` is not a `VoxelBuffer` or the
/// origin is not finite.
fn apply_modifier_to_buffer(
    entry: Arc<dyn VoxelModifier>,
    buffer: Gd<RefCounted>,
    origin: Vector3,
) -> i64 {
    if !origin.x.is_finite() || !origin.y.is_finite() || !origin.z.is_finite() {
        godot_error!("VoxelModifier.apply_to_buffer: the origin must be finite");
        return -1;
    }
    let Ok(mut buffer) = buffer.try_cast::<crate::voxel_buffer::VoxelBufferGD>() else {
        return -1;
    };
    let origin = voxel_core::math::Vector3i::new(
        origin.x.floor() as i32,
        origin.y.floor() as i32,
        origin.z.floor() as i32,
    );
    let changed = ModifierStack::with_modifiers(vec![entry]).apply_to_block(
        buffer.bind_mut().core_buffer_mut(),
        origin,
        0,
    );
    i64::try_from(changed).unwrap_or(i64::MAX)
}

// ---------------------------------------------------------------------------
// VoxelModifierSphereGD — Node3D for sphere SDF modifier
// ---------------------------------------------------------------------------
/// A sphere blended into the terrain of its parent `VoxelLodTerrain`: added
/// to it, or removed from it (the default). The sphere is centered on the
/// node, in the terrain's coordinates.
#[derive(GodotClass)]
#[class(base = Node3D, tool, rename = VoxelModifierSphere)]
pub struct VoxelModifierSphereGD {
    base: Base<Node3D>,
    radius_value: f32,
    state: ModifierState,
    /// The pinned GDScript-facing `operation` property.
    #[export]
    #[var(hint = ENUM, hint_string = "Add,Remove", get = get_operation, set = set_operation)]
    operation: PhantomVar<i32>,
    /// The pinned GDScript-facing `smoothness` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0, 100.0, 0.1", get = get_smoothness, set = set_smoothness)]
    smoothness: PhantomVar<f32>,
    /// The pinned GDScript-facing `radius` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0, 100.0, 0.1", get = get_radius, set = set_radius)]
    radius: PhantomVar<f32>,
}

#[godot_api]
impl INode3D for VoxelModifierSphereGD {
    fn init(base: Base<Node3D>) -> Self {
        // Upstream default radius.
        Self {
            base,
            radius_value: 10.0,
            state: ModifierState::default(),
            radius: PhantomVar::default(),
            operation: PhantomVar::default(),
            smoothness: PhantomVar::default(),
        }
    }

    fn enter_tree(&mut self) {
        // Godot reports transform changes from the tree on: one made outside
        // of it is picked up now.
        self.base_mut().set_notify_local_transform(true);
        self.state.replace(self.entry());
    }

    fn on_notification(&mut self, what: Node3DNotification) {
        match what {
            Node3DNotification::PARENTED => {
                self.state.attach(self.base().get_parent(), self.entry())
            }
            Node3DNotification::UNPARENTED => self.state.detach(),
            Node3DNotification::LOCAL_TRANSFORM_CHANGED => self.state.replace(self.entry()),
            _ => {}
        }
    }
}

#[godot_api]
impl VoxelModifierSphereGD {
    /// How the shape combines with the terrain: `OPERATION_ADD` (union)
    /// or `OPERATION_REMOVE` (subtraction).
    #[func]
    fn get_operation(&self) -> i32 {
        self.state.operation
    }

    #[func]
    fn set_operation(&mut self, operation: i32) {
        self.state.operation = operation;
        let entry = self.entry();
        self.state.replace(entry);
    }

    /// How far the shape blends with its surroundings. `0` is a hard
    /// edge.
    #[func]
    fn get_smoothness(&self) -> f32 {
        self.state.smoothness
    }

    #[func]
    fn set_smoothness(&mut self, smoothness: f32) {
        if !smoothness.is_finite() {
            godot_error!("VoxelModifier.set_smoothness: smoothness must be finite");
            return;
        }
        self.state.smoothness = smoothness;
        let entry = self.entry();
        self.state.replace(entry);
    }

    /// Operation: performs SDF union.
    #[constant]
    const OPERATION_ADD: i64 = 0;
    /// Operation: performs SDF subtraction.
    #[constant]
    const OPERATION_REMOVE: i64 = 1;
    fn entry(&self) -> Option<Arc<dyn VoxelModifier>> {
        let center = self.base().get_position();
        Some(Arc::new(SphereModifier {
            center: Vector3f::new(center.x, center.y, center.z),
            radius: self.radius_value,
            operation: self.state.operation(),
            smoothness: self.state.smoothness,
        }))
    }

    /// Radius of the sphere, in voxels. The default is `10.0`.
    #[func]
    fn get_radius(&self) -> f32 {
        self.radius_value
    }

    #[func]
    fn set_radius(&mut self, radius: f32) {
        if !radius.is_finite() || radius < 0.0 {
            godot_error!("VoxelModifierSphere.set_radius: radius must be finite and non-negative");
            return;
        }
        self.radius_value = radius;
        self.state.replace(self.entry());
    }

    /// Port extension: blend this sphere into the SDF channel of `buffer`,
    /// whose first voxel is at `origin_x/y/z`, in this node's coordinates.
    /// Returns how many voxels changed, or `-1` when `buffer` is not a
    /// `VoxelBuffer`.
    #[func]
    fn apply_to_buffer(
        &self,
        buffer: Gd<RefCounted>,
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
    ) -> i64 {
        let Some(entry) = self.entry() else {
            return -1;
        };
        apply_modifier_to_buffer(entry, buffer, Vector3::new(origin_x, origin_y, origin_z))
    }
}

// ---------------------------------------------------------------------------
// VoxelModifierMeshGD — Node3D for mesh SDF modifier
// ---------------------------------------------------------------------------
/// A mesh baked with [`VoxelMeshSDF`], placed by this node's transform and
/// blended into the terrain of its parent `VoxelLodTerrain`. The bake area
/// bounds where the terrain changes.
#[derive(GodotClass)]
#[class(base = Node3D, tool, rename = VoxelModifierMesh)]
pub struct VoxelModifierMeshGD {
    base: Base<Node3D>,
    isolevel_value: f32,
    mesh_sdf_resource: Option<Gd<VoxelMeshSDFGD>>,
    /// The baked field the current entry was built from.
    baked: Option<Arc<MeshSdf>>,
    state: ModifierState,
    /// The pinned GDScript-facing `operation` property.
    #[export]
    #[var(hint = ENUM, hint_string = "Add,Remove", get = get_operation, set = set_operation)]
    operation: PhantomVar<i32>,
    /// The pinned GDScript-facing `smoothness` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0.0, 100.0, 0.1", get = get_smoothness, set = set_smoothness)]
    smoothness: PhantomVar<f32>,
    /// The pinned GDScript-facing `mesh_sdf` property.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "VoxelMeshSDF", get = get_mesh_sdf, set = set_mesh_sdf)]
    mesh_sdf: PhantomVar<Option<Gd<VoxelMeshSDFGD>>>,
    /// The pinned GDScript-facing `isolevel` property.
    #[export]
    #[var(hint = RANGE, hint_string = "-100.0, 100.0, 0.01", get = get_isolevel, set = set_isolevel)]
    isolevel: PhantomVar<f32>,
}

#[godot_api]
impl INode3D for VoxelModifierMeshGD {
    fn init(base: Base<Node3D>) -> Self {
        Self {
            base,
            isolevel_value: 0.0,
            mesh_sdf_resource: None,
            baked: None,
            state: ModifierState::default(),
            isolevel: PhantomVar::default(),
            mesh_sdf: PhantomVar::default(),
            operation: PhantomVar::default(),
            smoothness: PhantomVar::default(),
        }
    }

    fn enter_tree(&mut self) {
        // Godot reports transform changes from the tree on: one made outside
        // of it is picked up now.
        self.base_mut().set_notify_local_transform(true);
        let entry = self.entry();
        self.state.replace(entry);
    }

    fn on_notification(&mut self, what: Node3DNotification) {
        match what {
            Node3DNotification::PARENTED => {
                let entry = self.entry();
                self.state.attach(self.base().get_parent(), entry);
            }
            Node3DNotification::UNPARENTED => self.state.detach(),
            Node3DNotification::LOCAL_TRANSFORM_CHANGED => {
                let entry = self.entry();
                self.state.replace(entry);
            }
            _ => {}
        }
    }

    fn process(&mut self, _delta: f64) {
        // The resource can be baked, or baked again, after it is assigned.
        if !self.state.linked() {
            return;
        }
        let baked = self.current_bake();
        let unchanged = match (&self.baked, &baked) {
            (None, None) => true,
            (Some(previous), Some(current)) => Arc::ptr_eq(previous, current),
            _ => false,
        };
        if !unchanged {
            self.baked = baked;
            let entry = self.entry();
            self.state.replace(entry);
        }
    }
}

#[godot_api]
impl VoxelModifierMeshGD {
    /// How the shape combines with the terrain: `OPERATION_ADD` (union)
    /// or `OPERATION_REMOVE` (subtraction).
    #[func]
    fn get_operation(&self) -> i32 {
        self.state.operation
    }

    #[func]
    fn set_operation(&mut self, operation: i32) {
        self.state.operation = operation;
        let entry = self.entry();
        self.state.replace(entry);
    }

    /// How far the shape blends with its surroundings. `0` is a hard
    /// edge.
    #[func]
    fn get_smoothness(&self) -> f32 {
        self.state.smoothness
    }

    #[func]
    fn set_smoothness(&mut self, smoothness: f32) {
        if !smoothness.is_finite() {
            godot_error!("VoxelModifier.set_smoothness: smoothness must be finite");
            return;
        }
        self.state.smoothness = smoothness;
        let entry = self.entry();
        self.state.replace(entry);
    }

    /// Operation: performs SDF union.
    #[constant]
    const OPERATION_ADD: i64 = 0;
    /// Operation: performs SDF subtraction.
    #[constant]
    const OPERATION_REMOVE: i64 = 1;
    /// The field of the assigned resource, when it is assigned and baked.
    fn current_bake(&self) -> Option<Arc<MeshSdf>> {
        self.mesh_sdf_resource
            .as_ref()
            .filter(|resource| resource.is_instance_valid())
            .and_then(|resource| resource.bind().baked_sdf())
    }

    /// The entry for the resource as baked now: `None` until it is baked.
    fn entry(&mut self) -> Option<Arc<dyn VoxelModifier>> {
        let baked = self.current_bake()?;
        Some(Arc::new(MeshModifier::new(
            baked,
            core_transform(self.base().get_transform()),
            self.isolevel_value,
            self.state.operation(),
            self.state.smoothness,
        )))
    }

    /// Offsets the isolevel of the SDF mesh: a positive value makes the
    /// object appear thicker and smoother, a negative one thinner.
    #[func]
    fn get_isolevel(&self) -> f32 {
        self.isolevel_value
    }

    #[func]
    fn set_isolevel(&mut self, isolevel: f32) {
        if !isolevel.is_finite() {
            godot_error!("VoxelModifierMesh.set_isolevel: isolevel must be finite");
            return;
        }
        self.isolevel_value = isolevel;
        self.baked = self.current_bake();
        let entry = self.entry();
        self.state.replace(entry);
    }

    /// SDF mesh used for the modifier.
    #[func]
    fn get_mesh_sdf(&self) -> Option<Gd<VoxelMeshSDFGD>> {
        self.mesh_sdf_resource.clone()
    }

    #[func]
    fn set_mesh_sdf(&mut self, mesh_sdf: Option<Gd<VoxelMeshSDFGD>>) {
        self.mesh_sdf_resource = mesh_sdf;
        self.baked = self.current_bake();
        let entry = self.entry();
        self.state.replace(entry);
    }

    /// Port extension: blend this node's baked mesh into the SDF channel of
    /// `buffer`, whose first voxel is at `origin_x/y/z`, in this node's
    /// coordinates. Returns how many voxels changed, or `-1` when `buffer`
    /// is not a `VoxelBuffer` or the resource is not baked.
    #[func]
    fn apply_to_buffer(
        &mut self,
        buffer: Gd<RefCounted>,
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
    ) -> i64 {
        let Some(entry) = self.entry() else {
            godot_error!("VoxelModifierMesh.apply_to_buffer: the mesh_sdf resource is not baked");
            return -1;
        };
        apply_modifier_to_buffer(entry, buffer, Vector3::new(origin_x, origin_y, origin_z))
    }
}
