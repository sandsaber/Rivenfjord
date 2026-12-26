//! Godot mesh extraction, SDF baking and asynchronous bake completion.

use std::sync::{Arc, Mutex, RwLock};

use godot::classes::Mesh;
use godot::prelude::*;
use voxel_core::edition::mesh_sdf::{
    bake_mesh_sdf, check_mesh_sdf, BakeMode, MeshGeometry, MeshSdf, MeshSdfBakeSettings,
    MeshSdfError, MAX_CELL_COUNT, MAX_MARGIN_RATIO, MAX_PARTITION_SUBDIV, MIN_CELL_COUNT,
    MIN_MARGIN_RATIO, MIN_PARTITION_SUBDIV,
};
use voxel_core::math::Vector3f;

/// A bake running on another thread, and the tree whose frames poll it. It
/// holds no reference to the resource: one nobody keeps is freed while its
/// bake runs, and the bake's result is then dropped with it.
struct PendingBake {
    handle: std::thread::JoinHandle<Result<Arc<MeshSdf>, MeshSdfError>>,
    scene_tree: Gd<SceneTree>,
}

type Vector3iGd = godot::builtin::Vector3i;

fn to_godot_vec3(v: Vector3f) -> Vector3 {
    Vector3::new(v.x, v.y, v.z)
}

/// Read a lock whatever happened to the thread that held it: the data is
/// plain memory, which a panic cannot leave half-written in a way a later
/// reader could not handle.
fn locked<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn locked_mut<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn locked_mutex<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Triangles of the first surface of a Godot mesh, the one a bake uses.
/// `None` (reported) when that surface cannot be read.
fn mesh_geometry_from_godot(mesh: &Gd<Mesh>) -> Option<MeshGeometry> {
    let surface_count = mesh.get_surface_count();
    if surface_count <= 0 {
        godot_error!("VoxelMeshSDF: the mesh has no surface");
        return None;
    }
    if surface_count > 1 {
        godot_warn!("VoxelMeshSDF: the mesh has more than one surface. Only the first is used.");
    }
    use godot::classes::mesh::ArrayType;
    let arrays = mesh.surface_get_arrays(0);
    let vertex_array = arrays
        .get(ArrayType::VERTEX.ord() as usize)
        .unwrap_or_else(Variant::nil);
    if vertex_array.get_type() != godot::builtin::VariantType::PACKED_VECTOR3_ARRAY {
        godot_error!("VoxelMeshSDF: the first surface has no vertex array");
        return None;
    }
    let positions = vertex_array
        .try_to::<PackedVector3Array>()
        .unwrap_or_default();
    let positions = positions.as_slice();
    let vertex_count = u32::try_from(positions.len()).ok()?;
    let index_array = arrays
        .get(ArrayType::INDEX.ord() as usize)
        .unwrap_or_else(Variant::nil);
    let index_array = if index_array.get_type() == godot::builtin::VariantType::PACKED_INT32_ARRAY {
        PackedInt32Array::try_from_variant(&index_array).unwrap_or_default()
    } else {
        PackedInt32Array::new()
    };
    let indexed = !index_array.is_empty();
    let mut indices = Vec::with_capacity(if indexed {
        index_array.len()
    } else {
        positions.len()
    });
    if indexed {
        for index in index_array.as_slice() {
            let Some(index) = u32::try_from(*index)
                .ok()
                .filter(|index| *index < vertex_count)
            else {
                godot_error!("VoxelMeshSDF: the first surface has an index outside its vertices");
                return None;
            };
            indices.push(index);
        }
    } else {
        // Non-indexed geometry: triangles follow each other.
        indices.extend(0..vertex_count);
    }
    let vertices = positions
        .iter()
        .map(|position| Vector3f::new(position.x, position.y, position.z))
        .collect();
    Some(MeshGeometry { vertices, indices })
}

/// A mesh baked into a signed distance field, which voxel tools apply as a
/// brush (`VoxelTool.do_mesh`). Port of upstream `VoxelMeshSDF`.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelMeshSDF)]
pub struct VoxelMeshSDFGD {
    base: Base<Resource>,
    bake_mode_value: i64,
    boundary_sign_fix_enabled_value: bool,
    cell_count_value: i32,
    margin_ratio_value: f32,
    mesh_resource: Option<Gd<Mesh>>,
    partition_subdiv_value: i32,
    /// The baked field. Shared, so a tool may keep reading it while a new
    /// bake runs.
    baked: RwLock<Option<Arc<MeshSdf>>>,
    /// The buffer `get_voxel_buffer` handed out for the current bake.
    voxel_buffer: RwLock<Option<Gd<crate::voxel_buffer::VoxelBufferGD>>>,
    /// A bake started by `bake_async` and not collected yet.
    pending: Mutex<Option<PendingBake>>,
    /// The pinned GDScript-facing `mesh` property.
    #[export]
    #[var(hint = RESOURCE_TYPE, hint_string = "Mesh", get = get_mesh, set = set_mesh)]
    mesh: PhantomVar<Option<Gd<Mesh>>>,
    /// The pinned GDScript-facing `cell_count` property.
    #[export]
    #[var(hint = RANGE, hint_string = "2,256,1", get = get_cell_count, set = set_cell_count)]
    cell_count: PhantomVar<i32>,
    /// The pinned GDScript-facing `margin_ratio` property.
    #[export]
    #[var(hint = RANGE, hint_string = "0,1,0.01", get = get_margin_ratio, set = set_margin_ratio)]
    margin_ratio: PhantomVar<f32>,
    /// The pinned GDScript-facing `bake_mode` property.
    #[export]
    #[var(hint = ENUM, hint_string = "AccurateNaive,AccuratePartitioned,ApproxInterp,FloodFill", get = get_bake_mode, set = set_bake_mode)]
    bake_mode: PhantomVar<i64>,
    /// The pinned GDScript-facing `partition_subdiv` property.
    #[export]
    #[var(hint = RANGE, hint_string = "2,255,1", get = get_partition_subdiv, set = set_partition_subdiv)]
    partition_subdiv: PhantomVar<i32>,
    /// The pinned GDScript-facing `boundary_sign_fix_enabled` property.
    #[export]
    #[var(get = is_boundary_sign_fix_enabled, set = set_boundary_sign_fix_enabled)]
    boundary_sign_fix_enabled: PhantomVar<bool>,
    /// The pinned GDScript-facing `_data` property.
    #[export]
    #[var(usage_flags = [STORAGE], get = _get_data, set = _set_data)]
    _data: PhantomVar<VarDictionary>,
}

#[godot_api]
impl IResource for VoxelMeshSDFGD {
    fn init(base: Base<Resource>) -> Self {
        // Upstream defaults.
        Self {
            base,
            bake_mode_value: Self::BAKE_MODE_ACCURATE_PARTITIONED,
            boundary_sign_fix_enabled_value: true,
            cell_count_value: 64,
            margin_ratio_value: 0.25,
            mesh_resource: None,
            partition_subdiv_value: 32,
            baked: RwLock::new(None),
            voxel_buffer: RwLock::new(None),
            pending: Mutex::new(None),
            _data: PhantomVar::default(),
            bake_mode: PhantomVar::default(),
            boundary_sign_fix_enabled: PhantomVar::default(),
            cell_count: PhantomVar::default(),
            margin_ratio: PhantomVar::default(),
            mesh: PhantomVar::default(),
            partition_subdiv: PhantomVar::default(),
        }
    }
}

impl VoxelMeshSDFGD {
    /// The bake settings currently set on the resource.
    fn settings(&self) -> MeshSdfBakeSettings {
        MeshSdfBakeSettings {
            cell_count: self.cell_count_value,
            margin_ratio: self.margin_ratio_value,
            mode: BakeMode::from_upstream_value(self.bake_mode_value)
                .unwrap_or(BakeMode::AccuratePartitioned),
            partition_subdiv: self.partition_subdiv_value,
            boundary_sign_fix_enabled: self.boundary_sign_fix_enabled_value,
        }
    }

    /// The assigned mesh as triangle geometry, when one is assigned and
    /// readable.
    fn mesh_geometry(&self) -> Option<MeshGeometry> {
        let mesh = self
            .mesh_resource
            .as_ref()
            .filter(|mesh| mesh.is_instance_valid())?;
        mesh_geometry_from_godot(mesh)
    }

    /// Store a finished bake. The voxel buffer of the previous one is
    /// dropped, so it cannot be handed out for the new field.
    fn store_baked(&self, baked: Arc<MeshSdf>) {
        *locked_mut(&self.baked) = Some(baked);
        *locked_mut(&self.voxel_buffer) = None;
    }

    /// Take over the result of a successful asynchronous bake. The caller
    /// announces it once it can let signal handlers re-enter the resource.
    fn collect_bake(&self) -> bool {
        let pending = {
            let mut slot = locked_mutex(&self.pending);
            if !slot.as_ref().is_some_and(|bake| bake.handle.is_finished()) {
                return false;
            }
            slot.take()
        };
        let Some(pending) = pending else {
            return false;
        };
        // The thread is done: joining does not block.
        match pending.handle.join() {
            Ok(Ok(baked)) => {
                self.store_baked(baked);
                return true;
            }
            Ok(Err(error)) => report_bake_error(error),
            Err(_) => {
                godot_error!("VoxelMeshSDF: the asynchronous bake panicked");
            }
        }
        false
    }

    /// The baked field, collecting a finished asynchronous bake first.
    pub(crate) fn baked_sdf(&self) -> Option<Arc<MeshSdf>> {
        if self.collect_bake() {
            // A tool or modifier may also be bound while it reads the field.
            self.to_gd()
                .call_deferred("emit_signal", &[StringName::from("baked").to_variant()]);
        }
        locked(&self.baked).clone()
    }
}

fn report_bake_error(error: MeshSdfError) {
    let reason = match error {
        MeshSdfError::EmptyMesh => "the mesh has no triangle",
        MeshSdfError::InvalidIndices => "the mesh indices are inconsistent",
        MeshSdfError::NonFiniteVertex => "a vertex coordinate is not finite",
        MeshSdfError::DegenerateMesh => "every vertex of the mesh is at the same position",
        MeshSdfError::MeshTooLarge => "the mesh is too large to bake",
        MeshSdfError::InvalidCellCount => "cell_count must be in 2..=256",
        MeshSdfError::InvalidMarginRatio => "margin_ratio must be in 0..=1",
        MeshSdfError::InvalidPartitionSubdiv => "partition_subdiv must be in 2..=255",
        MeshSdfError::InvalidGridData => "the stored data is inconsistent",
    };
    godot_error!("VoxelMeshSDF: {reason}");
}

#[godot_api]
impl VoxelMeshSDFGD {
    /// Emitted when baking with `bake_async` is complete.
    #[signal]
    fn baked();

    /// Bakes the SDF on the calling thread, using the first surface of the
    /// assigned `mesh`. Might cause the game to stall if done on the main
    /// thread.
    #[func]
    fn bake(&mut self) {
        let Some(geometry) = self.mesh_geometry() else {
            godot_error!("VoxelMeshSDF.bake: assign a `mesh` with triangles first");
            return;
        };
        match bake_mesh_sdf(&geometry, self.settings()) {
            Ok(baked) => self.store_baked(Arc::new(baked)),
            Err(error) => report_bake_error(error),
        }
    }

    /// Bakes the SDF on a separate thread, using the first surface of the
    /// assigned `mesh`. The result is taken over on the main thread, which
    /// emits `baked`; until then `is_baking` is true. The bake is polled
    /// once a frame of `scene_tree`, so the game keeps running meanwhile.
    #[func]
    fn bake_async(&mut self, scene_tree: Gd<SceneTree>) {
        if !scene_tree.is_instance_valid() {
            godot_error!("VoxelMeshSDF.bake_async: scene_tree is null");
            return;
        }
        if self.is_baking() {
            godot_error!("VoxelMeshSDF.bake_async: a bake is already running");
            return;
        }
        let Some(geometry) = self.mesh_geometry() else {
            godot_error!("VoxelMeshSDF.bake_async: assign a `mesh` with triangles first");
            return;
        };
        let settings = self.settings();
        let spawned = std::thread::Builder::new()
            .name("voxel-mesh-sdf-bake".into())
            .spawn(move || bake_mesh_sdf(&geometry, settings).map(Arc::new));
        match spawned {
            Ok(handle) => {
                *locked_mutex(&self.pending) = Some(PendingBake { handle, scene_tree });
                self.poll_next_frame();
            }
            Err(error) => {
                godot_error!("VoxelMeshSDF.bake_async: cannot start a thread: {error}");
            }
        }
    }

    /// Takes over a finished asynchronous bake on the main thread, or asks
    /// to be called again on the next frame until it is. Connected to
    /// `process_frame` by `bake_async` and by itself.
    #[func(gd_self)]
    fn _poll_bake(this: Gd<Self>) {
        let completed = this.bind().collect_bake();
        if completed {
            this.signals().baked().emit();
        } else {
            this.bind().poll_next_frame();
        }
    }

    /// Asks for [`Self::_poll_bake`] on the next frame of the tree a bake
    /// was started with, if there is a bake and the tree is still there.
    /// Not `call_deferred`: a deferred call made while deferred calls are
    /// run is run at once, in the same idle time, so a method that defers
    /// itself spins there until it is done.
    fn poll_next_frame(&self) {
        let Some(tree) = locked_mutex(&self.pending)
            .as_ref()
            .map(|pending| pending.scene_tree.clone())
        else {
            return;
        };
        if !tree.is_instance_valid() {
            return;
        }
        let callable = Callable::from_object_method(&self.to_gd(), "_poll_bake");
        let frame = tree.signals().process_frame().to_untyped();
        if frame.connect_flags(&callable, godot::classes::object::ConnectFlags::ONE_SHOT)
            != godot::global::Error::OK
        {
            godot_warn!(
                "VoxelMeshSDF.bake_async: the bake cannot be polled on the next frame; `is_baked` takes its result over"
            );
        }
    }

    /// Checks the baked SDF for errors: the distances of two neighboring
    /// grid points cannot differ by more than the distance between them.
    /// This holds for the accurate bake modes, not for the approximate ones
    /// or a rescaled field. When an error is found, returns
    /// `[position0, a0, b0, c0, position1, a1, b1, c1]`: the two grid
    /// positions and the triangle of `mesh` closest to each. Empty if none
    /// is found.
    #[func]
    fn debug_check_sdf(&self, mesh: Gd<Mesh>) -> Array<Variant> {
        let mut result = Array::new();
        let Some(baked) = self.baked_sdf() else {
            godot_error!("VoxelMeshSDF.debug_check_sdf: the resource is not baked");
            return result;
        };
        let Some(geometry) = mesh_geometry_from_godot(&mesh) else {
            return result;
        };
        match check_mesh_sdf(&baked, &geometry) {
            Ok(None) => {}
            Ok(Some(error)) => {
                for point in [error.first, error.second] {
                    result.push(&to_godot_vec3(point.position).to_variant());
                    for corner in point.triangle {
                        result.push(&to_godot_vec3(corner).to_variant());
                    }
                }
            }
            Err(error) => report_bake_error(error),
        }
        result
    }

    /// The reference bounding box of the baked shape, in the space of the
    /// source mesh. This may be a bit larger than the original mesh's AABB
    /// because of `margin_ratio`. Empty when not baked.
    #[func]
    fn get_aabb(&self) -> Aabb {
        match self.baked_sdf() {
            Some(baked) => {
                let (min, max) = baked.aabb();
                Aabb::new(to_godot_vec3(min), to_godot_vec3(max - min))
            }
            None => Aabb::new(Vector3::ZERO, Vector3::ZERO),
        }
    }

    /// The `VoxelBuffer` containing the baked distance field, in its SDF
    /// channel. It should not be modified. `null` until baked.
    #[func]
    fn get_voxel_buffer(&self) -> Option<Gd<crate::voxel_buffer::VoxelBufferGD>> {
        let baked = self.baked_sdf()?;
        if let Some(buffer) = locked(&self.voxel_buffer).clone() {
            return Some(buffer);
        }
        let size = baked.size();
        let sdf = voxel_core::storage::ChannelId::Sdf.index();
        let mut core = voxel_core::storage::VoxelBuffer::with_size(size);
        let mut format = voxel_core::storage::VoxelFormat::new();
        format.depths[sdf] = voxel_core::storage::ChannelDepth::Bit32;
        format.configure_buffer(&mut core);
        for z in 0..size.z {
            for y in 0..size.y {
                for x in 0..size.x {
                    if let Some(distance) = baked.distance(x, y, z) {
                        core.set_voxel_f(distance, x, y, z, sdf);
                    }
                }
            }
        }
        let mut buffer = crate::voxel_buffer::VoxelBufferGD::new_gd();
        *buffer.bind_mut().core_buffer_mut() = core;
        let buffer = buffer.clone();
        *locked_mut(&self.voxel_buffer) = Some(buffer.clone());
        Some(buffer)
    }

    /// Whether the resource contains baked SDF data.
    #[func]
    fn is_baked(&self) -> bool {
        self.baked_sdf().is_some()
    }

    /// Whether an asynchronous baking operation is pending.
    #[func]
    fn is_baking(&self) -> bool {
        locked_mutex(&self.pending).is_some()
    }

    // ----- Pinned properties -----

    #[func]
    fn get_bake_mode(&self) -> i64 {
        self.bake_mode_value
    }

    #[func]
    fn set_bake_mode(&mut self, mode: i64) {
        if !(0..Self::BAKE_MODE_COUNT).contains(&mode) {
            godot_error!(
                "VoxelMeshSDF.set_bake_mode: mode must be in 0..={}",
                Self::BAKE_MODE_COUNT - 1
            );
            return;
        }
        self.bake_mode_value = mode;
    }

    #[func]
    fn is_boundary_sign_fix_enabled(&self) -> bool {
        self.boundary_sign_fix_enabled_value
    }

    #[func]
    fn set_boundary_sign_fix_enabled(&mut self, enabled: bool) {
        self.boundary_sign_fix_enabled_value = enabled;
    }

    #[func]
    fn get_cell_count(&self) -> i32 {
        self.cell_count_value
    }

    #[func]
    fn set_cell_count(&mut self, count: i32) {
        self.cell_count_value = count.clamp(MIN_CELL_COUNT, MAX_CELL_COUNT);
    }

    #[func]
    fn get_margin_ratio(&self) -> f32 {
        self.margin_ratio_value
    }

    #[func]
    fn set_margin_ratio(&mut self, ratio: f32) {
        if ratio.is_nan() {
            godot_error!("VoxelMeshSDF.set_margin_ratio: ratio must not be NaN");
            return;
        }
        self.margin_ratio_value = ratio.clamp(MIN_MARGIN_RATIO, MAX_MARGIN_RATIO);
    }

    /// The mesh `bake` reads the first surface of. Setting it back to null
    /// keeps the baked result, so the mesh is not needed to use the SDF.
    #[func]
    fn get_mesh(&self) -> Option<Gd<Mesh>> {
        self.mesh_resource.clone()
    }

    #[func]
    fn set_mesh(&mut self, mesh: Option<Gd<Mesh>>) {
        self.mesh_resource = mesh;
    }

    #[func]
    fn get_partition_subdiv(&self) -> i32 {
        self.partition_subdiv_value
    }

    #[func]
    fn set_partition_subdiv(&mut self, subdiv: i32) {
        if !(MIN_PARTITION_SUBDIV..=MAX_PARTITION_SUBDIV).contains(&subdiv) {
            godot_error!(
                "VoxelMeshSDF.set_partition_subdiv: subdiv must be in {MIN_PARTITION_SUBDIV}..={MAX_PARTITION_SUBDIV}"
            );
            return;
        }
        self.partition_subdiv_value = subdiv;
    }

    /// The baked field, so the resource can be saved and loaded without the
    /// mesh. Uses the upstream keys (`res`, `sdf_f32`, `min_pos`,
    /// `max_pos`), plus `origin` and `cell_size`: where this port's grid
    /// points are. Empty when not baked.
    #[func]
    fn _get_data(&self) -> VarDictionary {
        let mut data = VarDictionary::new();
        let Some(baked) = self.baked_sdf() else {
            return data;
        };
        let size = baked.size();
        let (min, max) = baked.aabb();
        data.set("v", &0i64.to_variant());
        data.set("res", &Vector3iGd::new(size.x, size.y, size.z).to_variant());
        data.set(
            "sdf_f32",
            &PackedFloat32Array::from(baked.distances()).to_variant(),
        );
        data.set("min_pos", &to_godot_vec3(min).to_variant());
        data.set("max_pos", &to_godot_vec3(max).to_variant());
        data.set("origin", &to_godot_vec3(baked.origin()).to_variant());
        data.set("cell_size", &to_godot_vec3(baked.cell_size()).to_variant());
        data
    }

    /// Restore a baked field written by `_get_data`, or by upstream
    /// `VoxelMeshSDF` (whose grid points sit at the centers of the cells of
    /// `min_pos..max_pos`). Inconsistent data is refused and leaves the
    /// resource unchanged.
    #[func]
    fn _set_data(&mut self, data: VarDictionary) {
        if self.is_baking() {
            godot_warn!(
                "VoxelMeshSDF: setting data while baking; it is overwritten when the bake completes"
            );
        }
        if data.is_empty() {
            godot_error!("VoxelMeshSDF._set_data: the data is empty");
            return;
        }
        let entry =
            |key: &str| -> Option<Variant> { data.get(key).filter(|value| !value.is_nil()) };
        let size = entry("res")
            .and_then(|value| Vector3iGd::try_from_variant(&value).ok())
            .map(|size| voxel_core::math::Vector3i::new(size.x, size.y, size.z));
        let distances = entry("sdf_f32")
            .and_then(|value| PackedFloat32Array::try_from_variant(&value).ok())
            .map(|distances| distances.as_slice().to_vec());
        let position = |key: &str| {
            entry(key)
                .and_then(|value| Vector3::try_from_variant(&value).ok())
                .map(|value| Vector3f::new(value.x, value.y, value.z))
        };
        let min_pos = position("min_pos");
        let max_pos = position("max_pos");
        let Some(((size, distances), (min_pos, max_pos))) =
            size.zip(distances).zip(min_pos.zip(max_pos))
        else {
            godot_error!(
                "VoxelMeshSDF._set_data: the data needs `res`, `sdf_f32`, `min_pos` and `max_pos`"
            );
            return;
        };
        let cell_size = position("cell_size")
            .unwrap_or_else(|| (max_pos - min_pos) / voxel_core::math::conv::vec3i_to_vec3f(size));
        let origin = position("origin").unwrap_or_else(|| min_pos + cell_size * 0.5);
        match MeshSdf::from_grid(size, origin, cell_size, (min_pos, max_pos), distances) {
            Ok(baked) => self.store_baked(Arc::new(baked)),
            Err(error) => {
                godot_error!(
                    "VoxelMeshSDF._set_data: the data does not describe a baked field: {error:?}"
                );
            }
        }
    }

    #[constant]
    const BAKE_MODE_ACCURATE_NAIVE: i64 = 0;
    #[constant]
    const BAKE_MODE_ACCURATE_PARTITIONED: i64 = 1;
    #[constant]
    const BAKE_MODE_APPROX_INTERP: i64 = 2;
    #[constant]
    const BAKE_MODE_APPROX_FLOODFILL: i64 = 3;
    #[constant]
    const BAKE_MODE_COUNT: i64 = 4;
}
