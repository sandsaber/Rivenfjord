//! Threaded mesh block task — the engine-agnostic algorithm core.
//!
//! Ported from `meshers/mesh_block_task.{h,cpp}` minus Godot bindings
//! (`Ref<Mesh>`, `ArrayMesh`, GPU/detail-texture paths, `VoxelEngine`
//! callback dispatch). Implements the same pipeline the C++ terrain runs on
//! worker threads:
//!
//! 1. Gather the mesh block and its one-block halo into a padded
//!    `VoxelBuffer`. Missing neighbours are filled
//!    by the installed generator (the same contract as C++
//!    `copy_block_and_neighbors` with `out_boxes_to_generate = nullptr`).
//! 2. [`MeshBlockTask::run`] — calls the configured [`VoxelMesher`] against
//!    the gathered voxels and stores the [`MesherOutput`].
//!
//! A mesh covers one data block by default. A 32³ mesh over 16³ data
//! covers eight blocks and reads up to 4×4×4 blocks including the halo.
//! [`gather_voxels_cpu`] keeps its single-block interface.

use crate::constants::voxel_constants::TASK_PRIORITY_MESH_BAND2;
use crate::engine::{MeshingDependency, PriorityDependency, PriorityViewersData};
use crate::generators::base::{VoxelGenerator, VoxelQueryData};
use crate::math::{Box3i, Vector3i};
use crate::meshers::{MeshArraysPool, MesherInput, MesherOutput, VoxelMesher};
use crate::storage::{SharedVoxelData, VoxelBuffer, VoxelData};
use crate::tasks::{
    RequestCancellation, TaskPriority, TaskRequestTag, TaskRunStatus, ThreadedTask,
    ThreadedTaskContext,
};
use crate::terrain::lod_clipbox::{
    bounds_in_lod_blocks, lod_block_stride, mesh_to_data_factor, LodMathError,
};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

/// The time the tasks of a terrain took on its workers, summed by the kind of
/// task. The terrain makes one and gives it to each of its load and mesh
/// tasks; a worker adds to it as a task ends, and the terrain reads it in its
/// statistics. Off, which it is until it is turned on, no task reads a clock
/// for it.
#[derive(Debug, Default)]
pub struct TaskTimes {
    enabled: AtomicBool,
    load_nanos: Arc<AtomicU64>,
    mesh_nanos: Arc<AtomicU64>,
}

impl TaskTimes {
    /// Turns the timing of the tasks on or off. A task that starts while it
    /// is on is summed, one that starts while it is off is not.
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    /// The microseconds the load tasks took in all.
    pub fn load_usec(&self) -> u64 {
        Self::micros(&self.load_nanos)
    }

    /// The microseconds the mesh tasks took in all.
    pub fn mesh_usec(&self) -> u64 {
        Self::micros(&self.mesh_nanos)
    }

    fn micros(nanos: &AtomicU64) -> u64 {
        nanos.load(Ordering::Relaxed) / 1_000
    }

    /// Times the run of a load task that starts now, until the timer is
    /// dropped; [`None`] while the timing is off.
    pub fn load_timer(&self) -> Option<TaskTimer> {
        Self::timer(Arc::clone(&self.load_nanos), &self.enabled)
    }

    /// [`Self::load_timer`], of a mesh task.
    pub fn mesh_timer(&self) -> Option<TaskTimer> {
        Self::timer(Arc::clone(&self.mesh_nanos), &self.enabled)
    }

    fn timer(nanos: Arc<AtomicU64>, enabled: &AtomicBool) -> Option<TaskTimer> {
        if !enabled.load(Ordering::Relaxed) {
            return None;
        }
        Some(TaskTimer {
            nanos,
            started: Instant::now(),
        })
    }
}

/// The run of one task of a terrain, timed from here to the end of the scope
/// that made it — at each of its returns, and when it panics — and added to
/// the sums of [`TaskTimes`] then.
#[must_use = "the task is timed while the timer lives"]
pub struct TaskTimer {
    nanos: Arc<AtomicU64>,
    started: Instant,
}

impl Drop for TaskTimer {
    fn drop(&mut self) {
        let spent = u64::try_from(self.started.elapsed().as_nanos()).unwrap_or(u64::MAX);
        self.nanos.fetch_add(spent, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MeshBuildFeatures {
    pub visuals: bool,
    pub collisions: bool,
    pub variable_lod: bool,
}

impl MeshBuildFeatures {
    pub const fn contains(self, required: Self) -> bool {
        (!required.visuals || self.visuals)
            && (!required.collisions || self.collisions)
            && (!required.variable_lod || self.variable_lod)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PayloadState {
    NotBuilt,
    Empty,
    NonEmpty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshBlockLocation {
    pub position_in_blocks: Vector3i,
    pub lod_index: u8,
}

impl MeshBlockLocation {
    pub const fn new(position_in_blocks: Vector3i, lod_index: u8) -> Self {
        Self {
            position_in_blocks,
            lod_index,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MeshBlockKey {
    pub location: MeshBlockLocation,
    pub revision: u64,
}

/// Directly submitted mesh output before terrain admission. The payload and
/// its originating pool remain together so a rejected caller-owned output can
/// return pooled Transvoxel arrays without reconstruction.
pub struct BlockMeshOutput {
    key: MeshBlockKey,
    features: MeshBuildFeatures,
    output: Option<Box<MesherOutput>>,
    pool: Arc<MeshArraysPool>,
    dropped: bool,
}

impl BlockMeshOutput {
    pub fn new(
        key: MeshBlockKey,
        features: MeshBuildFeatures,
        output: MesherOutput,
        pool: Arc<MeshArraysPool>,
        dropped: bool,
    ) -> Self {
        Self {
            key,
            features,
            output: Some(Box::new(output)),
            pool,
            dropped,
        }
    }

    pub const fn key(&self) -> MeshBlockKey {
        self.key
    }

    pub const fn features(&self) -> MeshBuildFeatures {
        self.features
    }

    pub const fn dropped(&self) -> bool {
        self.dropped
    }

    pub fn output(&self) -> &MesherOutput {
        self.output
            .as_ref()
            .expect("block mesh output payload exists until normalization")
    }

    pub fn pool(&self) -> &Arc<MeshArraysPool> {
        &self.pool
    }

    pub(crate) fn into_upload(mut self) -> MeshBlockTaskOutput {
        let output = *self
            .output
            .take()
            .expect("block mesh output payload exists until normalization");
        MeshBlockTaskOutput {
            upload: Arc::new(MeshUploadSnapshot::new(
                self.key,
                self.features,
                output,
                self.pool.clone(),
                false,
            )),
            dropped: self.dropped,
            request_tag: None,
        }
    }
}

impl std::fmt::Debug for BlockMeshOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockMeshOutput")
            .field("key", &self.key)
            .field("features", &self.features)
            .field("dropped", &self.dropped)
            .finish_non_exhaustive()
    }
}

impl Drop for BlockMeshOutput {
    fn drop(&mut self) {
        if let Some(mut output) = self.output.take() {
            if let Some(arrays) = output.take_first_transvoxel_arrays() {
                self.pool.release(arrays);
            }
        }
    }
}

pub struct MeshUploadSnapshot {
    key: MeshBlockKey,
    features: MeshBuildFeatures,
    visual_state: PayloadState,
    collision_state: PayloadState,
    /// Whether an edit asked for this mesh: the terrain changed under the
    /// block. The terrain applies such a result ahead of what its stream
    /// brings, which no one is waiting for.
    edited: bool,
    /// Whether `output` still holds the arrays the mesher built. A terrain
    /// that does not retain the geometry of its meshes keeps a mesh without
    /// them, see [`Self::without_geometry`].
    geometry_released: bool,
    output: MesherOutput,
    pool: Arc<MeshArraysPool>,
}

impl MeshUploadSnapshot {
    fn new(
        key: MeshBlockKey,
        features: MeshBuildFeatures,
        output: MesherOutput,
        pool: Arc<MeshArraysPool>,
        edited: bool,
    ) -> Self {
        let visual_state = classify_payload(features.visuals, !output.is_empty());
        let collision_nonempty = !output.collision_surface.positions.is_empty()
            || !output.collision_surface.indices.is_empty()
            || output.collision_surface.submesh_vertex_end > 0
            || output.collision_surface.submesh_index_end > 0;
        let collision_state = classify_payload(features.collisions, collision_nonempty);
        Self {
            key,
            features,
            visual_state,
            collision_state,
            edited,
            geometry_released: false,
            output,
            pool,
        }
    }

    /// This mesh without its geometry: its key, features, what its payloads
    /// hold and where it comes from, and no arrays. It is what a terrain
    /// keeps for a resident block when it does not retain the geometry of its
    /// meshes: the arrays go with the event to whoever publishes them, and
    /// whoever needs them again has the block meshed again.
    #[must_use]
    pub(crate) fn without_geometry(&self) -> Self {
        Self {
            key: self.key,
            features: self.features,
            visual_state: self.visual_state,
            collision_state: self.collision_state,
            edited: self.edited,
            geometry_released: true,
            output: MesherOutput::default(),
            pool: Arc::clone(&self.pool),
        }
    }

    /// Whether the arrays the mesher built are still in this mesh.
    pub const fn retains_geometry(&self) -> bool {
        !self.geometry_released
    }

    /// The arrays the mesher built, or `None` in a mesh that lost them.
    pub const fn geometry(&self) -> Option<&MesherOutput> {
        if self.geometry_released {
            None
        } else {
            Some(&self.output)
        }
    }

    pub const fn key(&self) -> MeshBlockKey {
        self.key
    }

    pub const fn features(&self) -> MeshBuildFeatures {
        self.features
    }

    /// Whether an edit asked for this mesh: the terrain changed under the
    /// block, and gives its result to the scene ahead of what its stream
    /// brings, which no one is waiting for.
    pub const fn edited(&self) -> bool {
        self.edited
    }

    pub const fn visual_state(&self) -> PayloadState {
        self.visual_state
    }

    pub const fn collision_state(&self) -> PayloadState {
        self.collision_state
    }

    /// The arrays the mesher built. A mesh that lost its geometry, which
    /// [`Self::retains_geometry`] says, holds empty ones.
    pub const fn output(&self) -> &MesherOutput {
        &self.output
    }

    #[cfg(test)]
    pub(crate) fn set_edited_for_test(&mut self) {
        self.edited = true;
    }

    pub(crate) const fn has_built_payload(&self) -> bool {
        matches!(self.visual_state, PayloadState::NonEmpty)
            || matches!(self.collision_state, PayloadState::NonEmpty)
    }
}

impl std::fmt::Debug for MeshUploadSnapshot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MeshUploadSnapshot")
            .field("key", &self.key)
            .field("features", &self.features)
            .field("visual_state", &self.visual_state)
            .field("collision_state", &self.collision_state)
            .finish_non_exhaustive()
    }
}

impl Drop for MeshUploadSnapshot {
    fn drop(&mut self) {
        if let Some(arrays) = self.output.take_first_transvoxel_arrays() {
            self.pool.release(arrays);
        }
    }
}

const fn classify_payload(built: bool, nonempty: bool) -> PayloadState {
    if !built {
        PayloadState::NotBuilt
    } else if nonempty {
        PayloadState::NonEmpty
    } else {
        PayloadState::Empty
    }
}

pub struct MeshBlockTaskOutput {
    upload: Arc<MeshUploadSnapshot>,
    dropped: bool,
    request_tag: Option<TaskRequestTag>,
}

impl MeshBlockTaskOutput {
    pub fn upload(&self) -> &Arc<MeshUploadSnapshot> {
        &self.upload
    }

    pub const fn dropped(&self) -> bool {
        self.dropped
    }

    /// Exact physical request identity for runner-produced outputs. Direct
    /// compatibility uploads intentionally carry no tag and remain guarded by
    /// their mesh revision at the terrain admission boundary.
    pub const fn request_tag(&self) -> Option<TaskRequestTag> {
        self.request_tag
    }

    pub(crate) fn into_parts(self) -> (Arc<MeshUploadSnapshot>, bool) {
        (self.upload, self.dropped)
    }
}

impl std::fmt::Debug for MeshBlockTaskOutput {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MeshBlockTaskOutput")
            .field("upload", &self.upload)
            .field("dropped", &self.dropped)
            .field("request_tag", &self.request_tag)
            .finish()
    }
}

/// Configuration for [`MeshBlockTask::new`].
#[derive(Clone)]
pub struct MeshBlockTaskParams {
    pub key: MeshBlockKey,
    pub data: Arc<SharedVoxelData>,
    pub meshing_dependency: Arc<MeshingDependency>,
    /// Hint that collision geometry is wanted (passed to the mesher).
    pub collision_hint: bool,
    /// Hint that the mesh will be used in a variable-LOD context.
    pub lod_hint: bool,
    /// Optional free-list pool for reusable `MeshArrays` buffers (audit §9.6-B3).
    /// When set, meshers acquire a cleared buffer instead of allocating fresh;
    /// the terrain core returns the previous block's arrays on re-mesh/unload.
    pub mesh_arrays_pool: Option<Arc<MeshArraysPool>>,
}

/// Threaded task: gathers voxels and runs a [`VoxelMesher`] against them.
///
/// Ported from C++ `MeshBlockTask`. Synchronous CPU-only path: no GPU
/// generation, no detail-texture baking, no `VoxelEngine` callback dispatch.
/// Callers drain [`MeshBlockTaskOutput`] via [`MeshBlockTask::take_output`].
pub struct MeshBlockTask {
    key: MeshBlockKey,
    mesh_block_size: i32,
    data: Arc<SharedVoxelData>,
    meshing_dependency: Arc<MeshingDependency>,
    collision_hint: bool,
    lod_hint: bool,
    mesh_arrays_pool: Option<Arc<MeshArraysPool>>,
    priority_dependency: Option<PriorityDependency>,
    request_tag: Option<TaskRequestTag>,
    request_cancellation: Option<Arc<RequestCancellation>>,
    edited: bool,
    has_run: bool,
    output: Option<MeshBlockTaskOutput>,
    /// The sums of the terrain the time of each run goes to, for a task of a
    /// terrain that times them.
    task_times: Option<Arc<TaskTimes>>,
}

impl MeshBlockTask {
    pub fn new(params: MeshBlockTaskParams) -> Self {
        Self {
            key: params.key,
            mesh_block_size: params.data.block_size() as i32,
            data: params.data,
            meshing_dependency: params.meshing_dependency,
            collision_hint: params.collision_hint,
            lod_hint: params.lod_hint,
            mesh_arrays_pool: params.mesh_arrays_pool,
            priority_dependency: None,
            request_tag: None,
            request_cancellation: None,
            edited: false,
            has_run: false,
            output: None,
            task_times: None,
        }
    }

    /// Sums the time [`Self::run`](ThreadedTask::run) takes on a worker into
    /// these, while they are enabled.
    #[must_use]
    pub fn with_task_times(mut self, task_times: Arc<TaskTimes>) -> Self {
        self.task_times = Some(task_times);
        self
    }

    /// Marks the request as one an edit asked for, which its output's
    /// [`MeshUploadSnapshot::edited`] then says.
    #[must_use]
    pub fn with_edited(mut self, edited: bool) -> Self {
        self.edited = edited;
        self
    }

    /// Set the edge length in samples at this LOD. Unsupported mesh/data
    /// combinations produce a dropped task before any generator or mesher runs.
    pub fn with_mesh_block_size(mut self, mesh_block_size: i32) -> Self {
        self.mesh_block_size = mesh_block_size;
        self
    }

    pub(crate) fn with_priority_viewers(mut self, viewers: Arc<PriorityViewersData>) -> Self {
        self.priority_dependency = Some(PriorityDependency::for_paging_block(
            viewers,
            self.position_in_blocks(),
            self.mesh_block_size,
            self.lod_index(),
        ));
        self
    }

    pub const fn position_in_blocks(&self) -> Vector3i {
        self.key.location.position_in_blocks
    }

    pub const fn lod_index(&self) -> u8 {
        self.key.location.lod_index
    }

    pub const fn key(&self) -> MeshBlockKey {
        self.key
    }

    pub const fn has_run(&self) -> bool {
        self.has_run
    }

    /// Attaches the exact entry-owned physical request identity and shared
    /// cancellation state without changing the compatibility constructor.
    pub fn with_request_control(
        mut self,
        tag: TaskRequestTag,
        cancellation: Arc<RequestCancellation>,
    ) -> Self {
        self.request_tag = Some(tag);
        self.request_cancellation = Some(cancellation);
        self
    }

    pub const fn request_tag(&self) -> Option<TaskRequestTag> {
        self.request_tag
    }

    fn request_is_cancelled(&self) -> bool {
        self.request_cancellation
            .as_deref()
            .is_some_and(RequestCancellation::is_cancelled)
    }

    pub fn take_output(&mut self) -> Option<MeshBlockTaskOutput> {
        self.output.take()
    }

    pub(crate) fn output_ref(&self) -> Option<&MeshBlockTaskOutput> {
        self.output.as_ref()
    }

    /// Run the gather+mesh pipeline synchronously. Equivalent to the C++
    /// `MeshBlockTask::run` CPU branch (gather_voxels_cpu + build_mesh).
    pub fn run_meshing(&mut self) {
        self.output = None;

        if self.request_is_cancelled() || !self.meshing_dependency.is_valid() {
            // The terrain swapped the mesher/generator mid-flight; emit a
            // dropped output so the caller knows to requeue.
            self.complete_dropped();
            return;
        }

        let mesher_handle = self.meshing_dependency.mesher();
        let mesher: &dyn VoxelMesher = mesher_handle.as_ref();
        let Ok(min_padding) = i32::try_from(mesher.minimum_padding()) else {
            self.complete_dropped();
            return;
        };
        let Ok(max_padding) = i32::try_from(mesher.maximum_padding()) else {
            self.complete_dropped();
            return;
        };
        let channels_mask = mesher.used_channels_mask();

        let generator_handle = self.meshing_dependency.generator();

        let Ok(data_block_size) = i32::try_from(self.data.block_size()) else {
            self.complete_dropped();
            return;
        };
        let Ok(layout) = GatherLayout::new(
            self.position_in_blocks(),
            self.lod_index(),
            data_block_size,
            self.mesh_block_size,
        ) else {
            self.complete_dropped();
            return;
        };

        // Where a bypass of a block uniform by sign, its field with its halo
        // all of one sign, would decide: before the neighbours are gathered.
        // No check and no counter of it stands here. Nothing has read a
        // sample yet, and the gather copies rows whole, so the sign of a block
        // is known only by reading its samples again, a second pass over
        // every block.
        let mut voxels = VoxelBuffer::with_size(Vector3i::zero());
        let Some(gather_plan) = gather_voxels_cpu_shared_snapshot(
            &mut voxels,
            min_padding,
            max_padding,
            channels_mask,
            generator_handle.is_some(),
            &self.data,
            layout,
        ) else {
            self.complete_dropped();
            return;
        };
        if self.request_is_cancelled() {
            self.complete_dropped();
            return;
        }
        if let Some(generator) = generator_handle.as_deref() {
            generate_missing_voxel_regions(&mut voxels, generator, &gather_plan, self.lod_index());
        }
        if self.request_is_cancelled() {
            self.complete_dropped();
            return;
        }

        // Build the mesh. The padded buffer is what the mesher sees; the
        // origin reported to the mesher is the world-space corner of the
        // *unpadded* mesh block (matching C++ build_mesh).
        debug_assert_eq!(
            voxels.size() - Vector3i::splat(min_padding + max_padding),
            Vector3i::splat(self.mesh_block_size)
        );

        let mut surfaces = MesherOutput::default();
        let input = MesherInput {
            voxels: &voxels,
            generator: generator_handle.as_deref(),
            origin_in_voxels: layout.world_origin,
            lod_index: self.lod_index(),
            collision_hint: self.collision_hint,
            lod_hint: self.lod_hint,
            mesh_arrays_pool: self.mesh_arrays_pool.as_deref(),
        };
        mesher.build(&mut surfaces, &input);
        if input.collision_hint
            && !mesher.is_generating_collision_surface()
            && !surfaces.copy_visuals_to_collision()
        {
            self.complete_dropped();
            return;
        }

        // MESH-1 parity: re-check dependency validity AFTER build. If the
        // mesher/generator was swapped mid-flight (between the initial check
        // and now), drop the output so the terrain re-queues with the new
        // dependency.
        let dropped = self.request_is_cancelled() || !self.meshing_dependency.is_valid();

        self.has_run = true;
        self.output = Some(self.snapshot_output(surfaces, dropped));
    }

    fn complete_dropped(&mut self) {
        self.has_run = true;
        self.output = Some(self.snapshot_output(MesherOutput::default(), true));
    }

    fn snapshot_output(&self, output: MesherOutput, dropped: bool) -> MeshBlockTaskOutput {
        let features = MeshBuildFeatures {
            visuals: true,
            collisions: self.collision_hint,
            variable_lod: self.lod_hint,
        };
        let pool = self
            .mesh_arrays_pool
            .clone()
            .unwrap_or_else(|| Arc::new(MeshArraysPool::new()));
        MeshBlockTaskOutput {
            upload: Arc::new(MeshUploadSnapshot::new(
                self.key,
                features,
                output,
                pool,
                self.edited,
            )),
            dropped,
            request_tag: self.request_tag,
        }
    }
}

impl ThreadedTask for MeshBlockTask {
    fn run(&mut self, _ctx: ThreadedTaskContext) -> TaskRunStatus {
        let _timer = self.task_times.as_deref().and_then(TaskTimes::mesh_timer);
        self.run_meshing();
        TaskRunStatus::Complete {
            follow_up_tasks: Vec::new(),
        }
    }

    fn priority(&mut self) -> TaskPriority {
        self.priority_dependency.as_ref().map_or_else(
            || TaskPriority::new(0, 0, TASK_PRIORITY_MESH_BAND2, 0),
            |dependency| dependency.paging_priority(self.lod_index(), TASK_PRIORITY_MESH_BAND2),
        )
    }

    fn is_cancelled(&mut self) -> bool {
        self.request_is_cancelled() || !self.meshing_dependency.is_valid()
    }

    fn debug_name(&self) -> &'static str {
        "MeshBlockTask"
    }
}

/// Gathers a 3×3×3 neighbourhood of data blocks into a padded `dst` buffer.
///
/// Ported from C++ `copy_block_and_neighbors` for `mesh_block_size_factor == 1`.
/// `dst` is configured to `(block_size + min_padding + max_padding)³` with the
/// caller's [`VoxelFormat`], matching C++ which configures the buffer before
/// copying/generating the neighbour regions. The function:
///
/// 1. Copies each neighbour's channel data into the matching sub-region of
///    `dst` (skipping empty/missing blocks).
/// 2. For missing blocks inside the volume bounds, runs `generator` to fill
///    the corresponding region of `dst` directly.
///
/// Compatibility wrapper returning the world-space origin of the *padded*
/// buffer. New checked callers should use [`try_gather_voxels_cpu`]. If legacy
/// input cannot be represented, this wrapper leaves generator work unstarted
/// and returns the zero origin instead of wrapping or panicking.
#[allow(clippy::too_many_arguments)]
pub fn gather_voxels_cpu(
    dst: &mut VoxelBuffer,
    min_padding: i32,
    max_padding: i32,
    channels_mask: u32,
    generator: Option<&dyn VoxelGenerator>,
    voxel_data: &VoxelData,
    lod_index: u8,
    mesh_block_pos: Vector3i,
) -> Vector3i {
    try_gather_voxels_cpu(
        dst,
        min_padding,
        max_padding,
        channels_mask,
        generator,
        voxel_data,
        lod_index,
        mesh_block_pos,
    )
    .unwrap_or_default()
}

/// Checked gather variant. The returned padded-buffer origin is expressed in
/// world voxels, including the `2^lod` scale for both block position and
/// padding.
///
/// Returns [`LodMathError`] before generator work starts when padding, LOD
/// scaling, a neighbour origin, or finite bounds are unrepresentable.
#[allow(clippy::too_many_arguments)]
pub fn try_gather_voxels_cpu(
    dst: &mut VoxelBuffer,
    min_padding: i32,
    max_padding: i32,
    channels_mask: u32,
    generator: Option<&dyn VoxelGenerator>,
    voxel_data: &VoxelData,
    lod_index: u8,
    mesh_block_pos: Vector3i,
) -> Result<Vector3i, LodMathError> {
    let data_block_size =
        i32::try_from(voxel_data.block_size()).map_err(|_| LodMathError::InvalidBlockSize)?;
    let layout = GatherLayout::new(mesh_block_pos, lod_index, data_block_size, data_block_size)?;
    let lod_scale = i64::from(lod_block_stride(1, lod_index)?);
    let negative_padding = min_padding
        .checked_neg()
        .ok_or(LodMathError::CoordinateOverflow)?;
    let padded_origin = checked_add_scaled_vector(
        layout.world_origin,
        Vector3i::splat(negative_padding),
        lod_scale,
    )?;
    if usize::from(lod_index) >= voxel_data.lod_count() {
        return Err(LodMathError::InvalidLodCount);
    }
    let gather_plan = gather_voxels_cpu_snapshot(
        dst,
        min_padding,
        max_padding,
        channels_mask,
        generator.is_some(),
        layout,
        voxel_data.format(),
        voxel_data.bounds(),
        |position| voxel_data.get_block(position, lod_index as usize),
    )?;
    if let Some(generator) = generator {
        generate_missing_voxel_regions(dst, generator, &gather_plan, lod_index);
    }
    Ok(padded_origin)
}

#[derive(Debug, Clone, Copy)]
struct MissingVoxelRegion {
    dst_offset: Vector3i,
    size: Vector3i,
    origin_in_voxels: Vector3i,
}

#[derive(Debug)]
struct GatherVoxelPlan {
    format: crate::storage::VoxelFormat,
    channels: Vec<usize>,
    missing_regions: Vec<MissingVoxelRegion>,
}

fn checked_vector3i(values: [i64; 3]) -> Result<Vector3i, LodMathError> {
    Ok(Vector3i::new(
        i32::try_from(values[0]).map_err(|_| LodMathError::CoordinateOverflow)?,
        i32::try_from(values[1]).map_err(|_| LodMathError::CoordinateOverflow)?,
        i32::try_from(values[2]).map_err(|_| LodMathError::CoordinateOverflow)?,
    ))
}

fn checked_scaled_vector(position: Vector3i, scale: i64) -> Result<Vector3i, LodMathError> {
    let values = [
        i64::from(position.x)
            .checked_mul(scale)
            .ok_or(LodMathError::CoordinateOverflow)?,
        i64::from(position.y)
            .checked_mul(scale)
            .ok_or(LodMathError::CoordinateOverflow)?,
        i64::from(position.z)
            .checked_mul(scale)
            .ok_or(LodMathError::CoordinateOverflow)?,
    ];
    checked_vector3i(values)
}

fn checked_add_scaled_vector(
    origin: Vector3i,
    offset: Vector3i,
    scale: i64,
) -> Result<Vector3i, LodMathError> {
    let values = [
        i64::from(origin.x)
            .checked_add(
                i64::from(offset.x)
                    .checked_mul(scale)
                    .ok_or(LodMathError::CoordinateOverflow)?,
            )
            .ok_or(LodMathError::CoordinateOverflow)?,
        i64::from(origin.y)
            .checked_add(
                i64::from(offset.y)
                    .checked_mul(scale)
                    .ok_or(LodMathError::CoordinateOverflow)?,
            )
            .ok_or(LodMathError::CoordinateOverflow)?,
        i64::from(origin.z)
            .checked_add(
                i64::from(offset.z)
                    .checked_mul(scale)
                    .ok_or(LodMathError::CoordinateOverflow)?,
            )
            .ok_or(LodMathError::CoordinateOverflow)?,
    ];
    checked_vector3i(values)
}

fn checked_offset_position(position: Vector3i, offset: Vector3i) -> Option<Vector3i> {
    Some(Vector3i::new(
        position.x.checked_add(offset.x)?,
        position.y.checked_add(offset.y)?,
        position.z.checked_add(offset.z)?,
    ))
}

fn checked_block_world_origin(
    block_position: Vector3i,
    block_size: i32,
    lod_index: u8,
) -> Result<Vector3i, LodMathError> {
    let stride = i64::from(lod_block_stride(block_size, lod_index)?);
    checked_scaled_vector(block_position, stride)
}

fn checked_box_from_i64(min: [i64; 3], max: [i64; 3]) -> Result<Box3i, LodMathError> {
    if max
        .iter()
        .zip(min)
        .any(|(&max_axis, min_axis)| max_axis <= min_axis)
    {
        return Ok(Box3i::default());
    }
    let position = checked_vector3i(min)?;
    let size = checked_vector3i([
        max[0]
            .checked_sub(min[0])
            .ok_or(LodMathError::CoordinateOverflow)?,
        max[1]
            .checked_sub(min[1])
            .ok_or(LodMathError::CoordinateOverflow)?,
        max[2]
            .checked_sub(min[2])
            .ok_or(LodMathError::CoordinateOverflow)?,
    ])?;
    Ok(Box3i::new(position, size))
}

/// The task key is in mesh blocks, the storage map in data blocks, and
/// spatial locks and generator origins in LOD0 voxels.
#[derive(Clone, Copy)]
struct GatherLayout {
    lod_index: u8,
    data_block_size: i32,
    mesh_block_size: i32,
    factor: i32,
    data_origin: Vector3i,
    world_origin: Vector3i,
}

impl GatherLayout {
    fn new(
        mesh_position: Vector3i,
        lod_index: u8,
        data_block_size: i32,
        mesh_block_size: i32,
    ) -> Result<Self, LodMathError> {
        let factor = mesh_to_data_factor(data_block_size, mesh_block_size)?;
        let data_origin = if factor == 1 {
            mesh_position
        } else {
            checked_scaled_vector(mesh_position, i64::from(factor))?
        };
        let world_origin = checked_block_world_origin(mesh_position, mesh_block_size, lod_index)?;
        Ok(Self {
            lod_index,
            data_block_size,
            mesh_block_size,
            factor,
            data_origin,
            world_origin,
        })
    }

    /// Intersect in i64 before converting back: the outer halo may cross
    /// i32::MIN even when every in-bounds data block is representable.
    fn clipped_read_box(self, bounds: Box3i) -> Result<Box3i, LodMathError> {
        if bounds.is_empty() {
            return Ok(Box3i::default());
        }
        let halo = i64::from(lod_block_stride(self.data_block_size, self.lod_index)?);
        let edge = i64::from(self.factor) * halo;
        let origin = self.world_origin;
        let mut min = [0; 3];
        let mut max = [0; 3];
        for (axis, (start, low, size)) in [
            (origin.x, bounds.position.x, bounds.size.x),
            (origin.y, bounds.position.y, bounds.size.y),
            (origin.z, bounds.position.z, bounds.size.z),
        ]
        .into_iter()
        .enumerate()
        {
            let high = low
                .checked_add(size)
                .ok_or(LodMathError::CoordinateOverflow)?;
            let start = i64::from(start);
            let end = start + edge;
            // A halo alone does not make an out-of-bounds mesh valid.
            if start >= i64::from(high) || end <= i64::from(low) {
                return Ok(Box3i::default());
            }
            min[axis] = (start - halo).max(i64::from(low));
            max[axis] = (end + halo).min(i64::from(high));
        }
        checked_box_from_i64(min, max)
    }
}

fn gather_voxels_cpu_shared_snapshot(
    dst: &mut VoxelBuffer,
    min_padding: i32,
    max_padding: i32,
    channels_mask: u32,
    queue_missing_regions: bool,
    voxel_data: &SharedVoxelData,
    layout: GatherLayout,
) -> Option<GatherVoxelPlan> {
    let lod_index = layout.lod_index;
    if usize::from(lod_index) >= voxel_data.lod_count() {
        return None;
    }
    let settings = voxel_data.settings_snapshot();
    let read_box = layout.clipped_read_box(settings.bounds_in_voxels).ok()?;
    if read_box.is_empty() {
        return None;
    }
    let _region = voxel_data.read_region(lod_index as usize, read_box);
    voxel_data
        .with_lod_map(lod_index as usize, |map| {
            gather_voxels_cpu_snapshot(
                dst,
                min_padding,
                max_padding,
                channels_mask,
                queue_missing_regions,
                layout,
                settings.format,
                settings.bounds_in_voxels,
                |position| map.get_block(position),
            )
        })
        .ok()
}

// Convert a world-space boundary to the first sample at or beyond it. Use
// i64 because the padded origin itself may lie outside the i32 world.
fn boundary_in_buffer(
    boundary: Vector3i,
    origin: Vector3i,
    lod_stride: i64,
    min_padding: i32,
    padded_size: i32,
) -> Vector3i {
    let coordinate = |value: i32, base: i32| {
        let samples = (i64::from(base) - i64::from(value)).div_euclid(lod_stride);
        (i64::from(min_padding) - samples).clamp(0, i64::from(padded_size)) as i32
    };
    Vector3i::new(
        coordinate(boundary.x, origin.x),
        coordinate(boundary.y, origin.y),
        coordinate(boundary.z, origin.z),
    )
}

#[allow(clippy::too_many_arguments)]
fn gather_voxels_cpu_snapshot<'a>(
    dst: &mut VoxelBuffer,
    min_padding: i32,
    max_padding: i32,
    channels_mask: u32,
    queue_missing_regions: bool,
    layout: GatherLayout,
    format: crate::storage::VoxelFormat,
    bounds: Box3i,
    get_block: impl Fn(Vector3i) -> Option<&'a crate::storage::VoxelDataBlock>,
) -> Result<GatherVoxelPlan, LodMathError> {
    if min_padding < 0 || max_padding < 0 {
        return Err(LodMathError::NegativeDistance);
    }
    let data_block_size = layout.data_block_size;
    let lod_index = layout.lod_index;
    let padded_size = layout
        .mesh_block_size
        .checked_add(min_padding)
        .and_then(|size| size.checked_add(max_padding))
        .ok_or(LodMathError::CoordinateOverflow)?;
    if min_padding > data_block_size || max_padding > data_block_size {
        // The task only holds a read lock on one layer of neighbours.
        return Err(LodMathError::InvalidBlockSize);
    }
    let central_origin = layout.world_origin;
    let lod_stride = i64::from(lod_block_stride(1, lod_index)?);
    let bounds_in_blocks = bounds_in_lod_blocks(bounds, data_block_size, lod_index)?;
    let local = |p| boundary_in_buffer(p, central_origin, lod_stride, min_padding, padded_size);
    let in_bounds = if bounds_in_blocks.is_empty() {
        Box3i::default()
    } else {
        Box3i::from_min_max(local(bounds.position), local(bounds.position + bounds.size))
    };

    dst.create(Vector3i::splat(padded_size));
    format.configure_buffer(dst);
    let channels: Vec<usize> = (0..8u32)
        .filter(|ci| (channels_mask & (1u32 << ci)) != 0)
        .map(|ci| ci as usize)
        .collect();
    let mut missing_regions = Vec::new();

    // Data blocks partition the padded buffer. Clip each partition once,
    // so generation never overlaps a resident block or crosses a world face.
    let padding = Vector3i::splat(min_padding);
    for offset in
        Box3i::new(Vector3i::splat(-1), Vector3i::splat(layout.factor + 2)).iter_cells_zxy()
    {
        let Some(position) = checked_offset_position(layout.data_origin, offset) else {
            continue;
        };
        if !bounds_in_blocks.contains_point(position) {
            continue;
        }
        let dst_offset = offset * data_block_size + padding;
        let region = Box3i::new(dst_offset, Vector3i::splat(data_block_size)).clipped(in_bounds);
        if region.is_empty() {
            continue;
        }
        if let Some(block) = get_block(position).filter(|block| block.has_voxels()) {
            let src_min = region.position - dst_offset;
            for &channel_index in &channels {
                dst.copy_channel_from_area(
                    block.voxels(),
                    src_min,
                    src_min + region.size,
                    region.position,
                    channel_index,
                );
            }
        } else if queue_missing_regions {
            let origin_in_voxels =
                checked_add_scaled_vector(central_origin, region.position - padding, lod_stride)?;
            missing_regions.push(MissingVoxelRegion {
                dst_offset: region.position,
                size: region.size,
                origin_in_voxels,
            });
        }
    }

    Ok(GatherVoxelPlan {
        format,
        channels,
        missing_regions,
    })
}

fn generate_missing_voxel_regions(
    dst: &mut VoxelBuffer,
    generator: &dyn VoxelGenerator,
    gather_plan: &GatherVoxelPlan,
    lod_index: u8,
) {
    if gather_plan.missing_regions.is_empty() {
        return;
    }
    let mut scratch = VoxelBuffer::with_size(Vector3i::zero());
    for region in &gather_plan.missing_regions {
        // Reset to a clean buffer so leftover data from the previous neighbour
        // does not leak into channels the generator leaves at their default.
        scratch.create(region.size);
        gather_plan.format.configure_buffer(&mut scratch);
        {
            let _generating = crate::tasks::Generating::start();
            generator.generate_block(VoxelQueryData {
                buffer: &mut scratch,
                origin_in_voxels: region.origin_in_voxels,
                lod: lod_index as u32,
            });
        }
        for &channel_index in &gather_plan.channels {
            dst.copy_channel_from_area(
                &scratch,
                Vector3i::zero(),
                scratch.size(),
                region.dst_offset,
                channel_index,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        try_gather_voxels_cpu, MeshBlockKey, MeshBlockLocation, MeshBlockTask, MeshBlockTaskParams,
    };
    use crate::engine::MeshingDependency;
    use crate::generators::base::{GenResult, VoxelGenerator, VoxelQueryData};
    use crate::math::{Box3i, Vector3i};
    use crate::meshers::{MesherInput, MesherOutput, Surface, SurfaceArrays, VoxelMesher};
    use crate::storage::{ChannelId, SharedVoxelData, VoxelBuffer, VoxelData, VoxelDataBlock};
    use crate::tasks::{RequestCancellation, TaskRequestTag, ThreadedTask};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Condvar, Mutex, Weak};
    use std::time::{Duration, Instant};

    /// A generator that writes a constant raw value into the SDF channel of
    /// every voxel it sees. Lets us verify the gather step fills missing
    /// neighbours with generator output.
    struct ConstantSdfGenerator {
        value: f32,
    }

    impl VoxelGenerator for ConstantSdfGenerator {
        fn generate_block(&self, input: VoxelQueryData<'_>) -> GenResult {
            input
                .buffer
                .clear_channel_f(ChannelId::Sdf.index(), self.value);
            GenResult::default()
        }
    }

    /// Writes a distinct SDF value per call (`-(call_index + 1)`), so tests
    /// can detect value mixing across neighbour regions. On the first call it
    /// also writes a marker into the Type channel and leaves Type untouched
    /// afterwards: the gather scratch must be reset between regions, or the
    /// marker leaks into every later region's Type data — the documented B4
    /// regression (leftover data leaking into channels the generator leaves
    /// at their default).
    struct CountingDistinctSdfGenerator {
        calls: Arc<AtomicUsize>,
    }

    impl VoxelGenerator for CountingDistinctSdfGenerator {
        fn generate_block(&self, input: VoxelQueryData<'_>) -> GenResult {
            let n = self.calls.fetch_add(1, Ordering::SeqCst);
            input
                .buffer
                .clear_channel_f(ChannelId::Sdf.index(), -((n as f32) + 1.0));
            if n == 0 {
                input.buffer.clear_channel(ChannelId::Type.index(), 7);
            }
            GenResult::default()
        }
    }

    struct CountingGenerator {
        calls: Arc<AtomicUsize>,
    }

    impl VoxelGenerator for CountingGenerator {
        fn generate_block(&self, _input: VoxelQueryData<'_>) -> GenResult {
            self.calls.fetch_add(1, Ordering::SeqCst);
            GenResult::default()
        }
    }

    struct CancellingMesher {
        cancellation: Arc<RequestCancellation>,
        build_calls: Arc<AtomicUsize>,
    }

    impl VoxelMesher for CancellingMesher {
        fn build(&self, _output: &mut MesherOutput, _input: &MesherInput<'_>) {
            self.build_calls.fetch_add(1, Ordering::SeqCst);
            self.cancellation.cancel();
        }

        fn used_channels_mask(&self) -> u32 {
            0
        }
    }

    struct VoxelDataLockProbeGenerator {
        data: Weak<SharedVoxelData>,
        calls: Arc<AtomicUsize>,
    }

    impl VoxelGenerator for VoxelDataLockProbeGenerator {
        fn generate_block(&self, input: VoxelQueryData<'_>) -> GenResult {
            let data = self.data.upgrade().expect("voxel data still alive");
            let guard = data
                .try_lod_map_write(input.lod as usize)
                .expect("VoxelData lock must be released before generator calls");
            drop(guard);
            let _region = data
                .try_write_region(input.lod as usize, data.bounds())
                .expect("spatial read lock must be released before generator calls");
            self.calls.fetch_add(1, Ordering::SeqCst);

            input.buffer.clear_channel_f(ChannelId::Sdf.index(), -0.25);
            GenResult::default()
        }
    }

    struct VoxelDataLockProbeMesher {
        data: Weak<SharedVoxelData>,
        build_calls: Arc<Mutex<usize>>,
    }

    impl VoxelMesher for VoxelDataLockProbeMesher {
        fn minimum_padding(&self) -> u32 {
            1
        }

        fn build(&self, _output: &mut MesherOutput, input: &MesherInput<'_>) {
            let data = self.data.upgrade().expect("voxel data still alive");
            let guard = data
                .try_lod_map_write(input.lod_index as usize)
                .expect("VoxelData lock must be released before mesher calls");
            drop(guard);
            let _region = data
                .try_write_region(input.lod_index as usize, data.bounds())
                .expect("spatial read lock must be released before mesher calls");
            *self.build_calls.lock().unwrap() += 1;
        }

        fn used_channels_mask(&self) -> u32 {
            1 << ChannelId::Sdf.index()
        }
    }

    struct OverlapProbeMesher {
        entered: Arc<(Mutex<usize>, Condvar)>,
        inside: Arc<AtomicUsize>,
        max_inside: Arc<AtomicUsize>,
    }

    struct InsideBuildGuard<'a>(&'a AtomicUsize);

    impl Drop for InsideBuildGuard<'_> {
        fn drop(&mut self) {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
    }

    impl VoxelMesher for OverlapProbeMesher {
        fn build(&self, _output: &mut MesherOutput, _input: &MesherInput<'_>) {
            let current = self.inside.fetch_add(1, Ordering::SeqCst) + 1;
            let _guard = InsideBuildGuard(&self.inside);
            self.max_inside.fetch_max(current, Ordering::SeqCst);

            let (lock, cvar) = &*self.entered;
            let mut entered = lock.lock().unwrap();
            *entered += 1;
            cvar.notify_all();

            let deadline = Instant::now() + Duration::from_secs(2);
            while *entered < 2 {
                let now = Instant::now();
                assert!(
                    now < deadline,
                    "mesh tasks did not overlap inside the shared mesher"
                );
                let timeout = deadline.saturating_duration_since(now);
                let (next, wait) = cvar.wait_timeout(entered, timeout).unwrap();
                entered = next;
                assert!(
                    !wait.timed_out() || *entered >= 2,
                    "mesh tasks did not overlap inside the shared mesher"
                );
            }
        }

        fn used_channels_mask(&self) -> u32 {
            0
        }
    }

    /// A mesher that emits a single transvoxel surface with one dummy
    /// triangle, proving the gather→build pipeline ran end-to-end.
    struct DummyMesher {
        build_calls: Arc<Mutex<usize>>,
    }
    impl VoxelMesher for DummyMesher {
        fn build(&self, output: &mut MesherOutput, _input: &MesherInput<'_>) {
            *self.build_calls.lock().unwrap() += 1;
            let mut arrays = crate::meshers::transvoxel::structures::MeshArrays::default();
            let a = arrays.add_vertex(
                crate::math::Vector3f::zero(),
                crate::math::Vector3f::new(0.0, 1.0, 0.0),
                0,
                0,
                0,
                crate::math::Vector3f::zero(),
            );
            arrays.indices.extend_from_slice(&[a, a, a]);
            output
                .surfaces
                .push(Surface::new(SurfaceArrays::Transvoxel(arrays), 0));
        }

        fn used_channels_mask(&self) -> u32 {
            1 << ChannelId::Sdf.index()
        }
    }

    fn shared_data_with_central_block(block_size: i32) -> Arc<SharedVoxelData> {
        let mut data = VoxelData::new();
        data.set_bounds(Box3i::new(
            Vector3i::splat(-block_size * 4),
            Vector3i::splat(block_size * 8),
        ));
        data.set_streaming_enabled(false);
        data.set_full_load_completed(true);
        // Force-residence of the central block by writing one voxel into it.
        data.try_set_voxel(1, Vector3i::new(1, 1, 1), ChannelId::Type.index());
        Arc::new(SharedVoxelData::new(data))
    }

    fn shared_data_for_three_lod_task() -> Arc<SharedVoxelData> {
        let mut data = VoxelData::new();
        data.set_bounds(Box3i::new(Vector3i::splat(-1024), Vector3i::splat(4096)));
        data.set_lod_count(3).unwrap();
        Arc::new(SharedVoxelData::new(data))
    }

    #[test]
    fn gather_voxels_cpu_fills_padded_buffer_from_central_block_and_generates_neighbours() {
        let mut data = VoxelData::new();
        let bs = data.block_size() as i32;
        data.set_bounds(Box3i::new(
            Vector3i::splat(-bs * 4),
            Vector3i::splat(bs * 8),
        ));
        data.set_streaming_enabled(false);
        data.set_full_load_completed(true);
        // Materialise the central block with a recognisable raw value.
        data.try_set_voxel(7, Vector3i::new(1, 1, 1), ChannelId::Type.index());

        let generator = ConstantSdfGenerator { value: -0.5 };

        let mut dst = VoxelBuffer::with_size(Vector3i::zero());
        try_gather_voxels_cpu(
            &mut dst,
            1,
            1,
            1u32 << ChannelId::Type.index() | 1u32 << ChannelId::Sdf.index(),
            Some(&generator),
            &data,
            0,
            Vector3i::zero(),
        )
        .unwrap();

        // Padded size is bs + 2 (1+1 padding on every axis).
        assert_eq!(dst.size(), Vector3i::splat(bs + 2));
        // The central block wrote Type=7 at local (1,1,1) world; in dst that
        // voxel sits at (min_padding + 1, min_padding + 1, min_padding + 1).
        assert_eq!(dst.get_voxel(2, 2, 2, ChannelId::Type.index()), 7);
        // A voxel in a missing neighbour region (just outside the central
        // block) was filled by the generator with a near -0.5 SDF. The exact
        // value runs through the SDF channel's signed-normalised quantiser
        // (default 16-bit), so check the sign and rough magnitude instead of
        // an exact equality.
        let sdf = dst.get_voxel_f(0, 0, 0, ChannelId::Sdf.index());
        assert!(sdf < 0.0, "expected negative SDF, got {sdf}");
        assert!(
            (sdf - (-0.5)).abs() < 0.05,
            "expected SDF near -0.5, got {sdf}"
        );
    }

    #[test]
    fn checked_gather_origin_scales_block_and_padding_at_lod1() {
        let mut data = VoxelData::new();
        data.set_bounds(Box3i::new(Vector3i::splat(-1024), Vector3i::splat(2048)));
        data.set_lod_count(2).unwrap();
        let mut dst = VoxelBuffer::with_size(Vector3i::zero());

        let origin =
            try_gather_voxels_cpu(&mut dst, 1, 1, 0, None, &data, 1, Vector3i::new(2, -3, 4))
                .unwrap();

        assert_eq!(origin, Vector3i::new(62, -98, 126));
    }

    struct CoordinateGenerator {
        samples: AtomicUsize,
    }

    impl CoordinateGenerator {
        fn value(p: Vector3i) -> u64 {
            1 + (p.x + 7 * p.y + 31 * p.z).rem_euclid(241) as u64
        }
    }

    impl VoxelGenerator for CoordinateGenerator {
        fn generate_block(&self, input: VoxelQueryData<'_>) -> GenResult {
            let size = input.buffer.size();
            self.samples
                .fetch_add(size.volume_u64() as usize, Ordering::Relaxed);
            for p in Box3i::new(Vector3i::zero(), size).iter_cells_zxy() {
                let world = input.origin_in_voxels + (p << input.lod);
                input
                    .buffer
                    .set_voxel(Self::value(world), p.x, p.y, p.z, ChannelId::Type.index());
            }
            GenResult::default()
        }
    }

    #[test]
    fn both_gathers_generate_exactly_the_missing_in_bounds_samples() {
        let channel = ChannelId::Type.index();
        let block = Vector3i::new(-2, 1, -3);
        for (lod, min_pad, max_pad, clipped, resident) in [
            (0, 1, 2, false, true),
            (1, 2, 1, true, true),
            (2, 1, 2, false, false),
            (0, 0, 0, false, true),
        ] {
            let stride = 1 << lod;
            let center = block * (16 * stride);
            let origin = center - Vector3i::splat(min_pad * stride);
            let bounds = if clipped {
                // Include one negative X sample, no negative Y or positive Z.
                // The lower X and upper Y faces fall between LOD samples.
                Box3i::new(
                    center - Vector3i::new(1, 0, 2) * stride - Vector3i::new(1, 0, 0),
                    Vector3i::new(18, 17, 18) * stride + Vector3i::new(1, -1, 0),
                )
            } else {
                Box3i::new(Vector3i::splat(-1024), Vector3i::splat(2048))
            };
            let mut data = VoxelData::new();
            data.set_bounds(bounds);
            data.set_lod_count(3).unwrap();
            if resident {
                let mut voxels = VoxelBuffer::with_size(Vector3i::splat(16));
                data.format().configure_buffer(&mut voxels);
                voxels.clear_channel(channel, 250);
                assert!(data.try_set_block(block, VoxelDataBlock::with_voxels(voxels, lod)));
            }
            if clipped {
                // The negative X neighbour contributes only its last slice.
                let mut voxels = VoxelBuffer::with_size(Vector3i::splat(16));
                data.format().configure_buffer(&mut voxels);
                for y in 0..16 {
                    for z in 0..16 {
                        voxels.set_voxel(251, 15, y, z, channel);
                    }
                }
                assert!(data.try_set_block(
                    block - Vector3i::new(1, 0, 0),
                    VoxelDataBlock::with_voxels(voxels, lod),
                ));
            }
            let generator = CoordinateGenerator {
                samples: AtomicUsize::new(0),
            };
            let check = |dst: &VoxelBuffer| {
                assert_eq!(dst.size(), Vector3i::splat(16 + min_pad + max_pad));
                let mut expected_samples = 0;
                for p in Box3i::new(Vector3i::zero(), dst.size()).iter_cells_zxy() {
                    let world = origin + p * stride;
                    let expected = if !bounds.contains_point(world) {
                        0
                    } else if resident
                        && Box3i::new(center, Vector3i::splat(16 * stride)).contains_point(world)
                    {
                        250
                    } else if clipped
                        && Box3i::new(
                            center - Vector3i::new(stride, 0, 0),
                            Vector3i::new(1, 16, 16) * stride,
                        )
                        .contains_point(world)
                    {
                        251
                    } else {
                        expected_samples += 1;
                        CoordinateGenerator::value(world)
                    };
                    assert_eq!(
                        dst.get_voxel(p.x, p.y, p.z, channel),
                        expected,
                        "{world:?} at LOD {lod}"
                    );
                }
                assert_eq!(
                    generator.samples.swap(0, Ordering::Relaxed),
                    expected_samples
                );
            };

            let mut dst = VoxelBuffer::with_size(Vector3i::zero());
            let actual_origin = try_gather_voxels_cpu(
                &mut dst,
                min_pad,
                max_pad,
                1 << channel,
                Some(&generator),
                &data,
                lod,
                block,
            )
            .unwrap();
            assert_eq!(actual_origin, origin);
            check(&dst);

            let shared = SharedVoxelData::new(data);
            dst.clear_channel(channel, 255);
            let plan = super::gather_voxels_cpu_shared_snapshot(
                &mut dst,
                min_pad,
                max_pad,
                1 << channel,
                true,
                &shared,
                super::GatherLayout::new(block, lod, 16, 16).unwrap(),
            )
            .unwrap();
            super::generate_missing_voxel_regions(&mut dst, &generator, &plan, lod);
            check(&dst);
        }
    }

    struct InspectLargeMesh {
        origin: Vector3i,
        lod: u8,
        bounds: Box3i,
        generator: Arc<CoordinateGenerator>,
        builds: AtomicUsize,
    }

    impl InspectLargeMesh {
        // Distinct markers for all 64 regions. At LOD 1 leave holes both
        // inside the mesh and in the halo, including the anchor block.
        fn marker(&self, offset: Vector3i) -> Option<u64> {
            let i = offset + Vector3i::splat(1);
            let index = i.x + 4 * i.y + 16 * i.z;
            (self.lod == 0 || index % 3 != 0).then_some((index + 1) as u64)
        }
    }

    impl VoxelMesher for InspectLargeMesh {
        fn minimum_padding(&self) -> u32 {
            1
        }

        fn maximum_padding(&self) -> u32 {
            2
        }

        fn used_channels_mask(&self) -> u32 {
            1 << ChannelId::Type.index()
        }

        fn build(&self, _output: &mut MesherOutput, input: &MesherInput<'_>) {
            assert_eq!(input.origin_in_voxels, self.origin);
            assert_eq!(input.lod_index, self.lod);
            assert_eq!(input.voxels.size(), Vector3i::splat(35));
            let mut generated = 0;
            for p in Box3i::new(Vector3i::zero(), input.voxels.size()).iter_cells_zxy() {
                let local = p - Vector3i::splat(1);
                let world = self.origin + local * (1 << self.lod);
                let expected = if !self.bounds.contains_point(world) {
                    0
                } else if let Some(marker) = self.marker(local.floordiv_scalar(16)) {
                    marker
                } else {
                    generated += 1;
                    CoordinateGenerator::value(world)
                };
                assert_eq!(
                    input
                        .voxels
                        .get_voxel(p.x, p.y, p.z, ChannelId::Type.index()),
                    expected,
                    "world sample {world:?} at LOD {}",
                    self.lod
                );
            }
            assert_eq!(self.generator.samples.load(Ordering::Relaxed), generated);
            assert_eq!(generated == 0, self.lod == 0);
            self.builds.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn mesh_32_reads_eight_blocks_and_their_halo_at_the_mesh_origin() {
        let position = Vector3i::new(-3, 1, -2);
        for lod in [0, 1] {
            let origin = position * (32 << lod);
            let stride = 1 << lod;
            let bounds = if lod == 0 {
                Box3i::new(Vector3i::splat(-512), Vector3i::splat(1024))
            } else {
                // Clip the first few X slices and part of the positive Z halo.
                Box3i::new(
                    origin + Vector3i::new(3, -1, -1) * stride,
                    Vector3i::new(31, 35, 34) * stride,
                )
            };
            let mut data = VoxelData::new();
            data.set_lod_count(2).unwrap();
            data.set_bounds(bounds);
            let generator = Arc::new(CoordinateGenerator {
                samples: AtomicUsize::new(0),
            });
            let mesher = Arc::new(InspectLargeMesh {
                origin,
                lod,
                bounds,
                generator: generator.clone(),
                builds: AtomicUsize::new(0),
            });
            for offset in Box3i::new(Vector3i::splat(-1), Vector3i::splat(4)).iter_cells_zxy() {
                if let Some(marker) = mesher.marker(offset) {
                    let mut voxels = VoxelBuffer::with_size(Vector3i::splat(16));
                    data.format().configure_buffer(&mut voxels);
                    voxels.clear_channel(ChannelId::Type.index(), marker);
                    assert!(data.try_set_block(
                        position * 2 + offset,
                        VoxelDataBlock::with_voxels(voxels, lod)
                    ));
                }
            }
            let key = MeshBlockKey {
                location: MeshBlockLocation::new(position, lod),
                revision: 42,
            };
            let mut task = MeshBlockTask::new(MeshBlockTaskParams {
                key,
                data: Arc::new(SharedVoxelData::new(data)),
                meshing_dependency: MeshingDependency::new(mesher.clone(), Some(generator)),
                collision_hint: false,
                lod_hint: lod != 0,
                mesh_arrays_pool: None,
            })
            .with_mesh_block_size(32);
            task.run_meshing();
            let output = task.take_output().unwrap();
            assert!(!output.dropped());
            assert_eq!(output.upload().key(), key);
            assert_eq!(mesher.builds.load(Ordering::Relaxed), 1);
        }
    }

    #[test]
    fn mesh_32_lock_covers_the_data_halo_and_clips_at_world_edges() {
        let position = Vector3i::new(-3, 1, -2);
        let layout = super::GatherLayout::new(position, 2, 16, 32).unwrap();
        let bounds = Box3i::new(Vector3i::splat(-1024), Vector3i::splat(2048));
        let expected = Box3i::new(position * 128 - Vector3i::splat(64), Vector3i::splat(256));
        assert_eq!(layout.clipped_read_box(bounds).unwrap(), expected);
        let partial = Box3i::new(position * 128 + Vector3i::splat(64), Vector3i::splat(32));
        assert_eq!(layout.clipped_read_box(partial).unwrap(), partial);
        let halo_only = Box3i::new(position * 128 + Vector3i::splat(128), Vector3i::splat(16));
        assert!(layout.clipped_read_box(halo_only).unwrap().is_empty());
        let min = Vector3i::splat(i32::MIN);
        let edge = super::GatherLayout::new(min >> 6, 1, 16, 32).unwrap();
        assert_eq!(
            edge.clipped_read_box(Box3i::new(min, Vector3i::splat(128)))
                .unwrap(),
            Box3i::new(min, Vector3i::splat(96))
        );
    }

    #[test]
    fn invalid_mesh_sizes_and_unrepresentable_mesh_origins_drop_before_generation() {
        let data = shared_data_for_three_lod_task();
        let calls = Arc::new(AtomicUsize::new(0));
        let builds = Arc::new(Mutex::new(0));
        let dep = MeshingDependency::new(
            Arc::new(DummyMesher {
                build_calls: builds.clone(),
            }),
            Some(Arc::new(CountingGenerator {
                calls: calls.clone(),
            })),
        );
        for (size, pos) in [
            (0, 0),
            (8, 0),
            (24, 0),
            (64, 0),
            (32, i32::MAX),
            (32, 1 << 26),
        ] {
            let mut task = MeshBlockTask::new(MeshBlockTaskParams {
                key: MeshBlockKey {
                    location: MeshBlockLocation::new(Vector3i::splat(pos), 1),
                    revision: 1,
                },
                data: data.clone(),
                meshing_dependency: dep.clone(),
                collision_hint: false,
                lod_hint: true,
                mesh_arrays_pool: None,
            })
            .with_mesh_block_size(size);
            task.run_meshing();
            assert!(task.take_output().unwrap().dropped());
        }
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert_eq!(*builds.lock().unwrap(), 0);
    }

    #[test]
    fn generate_missing_regions_fills_every_missing_neighbour_with_one_scratch() {
        // Only the central block is resident; all 26 neighbours are missing
        // and must be generated. The per-call distinct SDF guards against
        // generated values mixing across neighbour regions; the scratch-reset
        // regression itself is caught by the Type-channel marker below
        // (written by the first generator call only).
        let mut data = VoxelData::new();
        let bs = data.block_size() as i32;
        data.set_bounds(Box3i::new(
            Vector3i::splat(-bs * 4),
            Vector3i::splat(bs * 8),
        ));
        data.set_streaming_enabled(false);
        data.set_full_load_completed(true);
        data.try_set_voxel(0, Vector3i::zero(), ChannelId::Type.index());

        let calls = Arc::new(AtomicUsize::new(0));
        let generator = CountingDistinctSdfGenerator {
            calls: calls.clone(),
        };

        let mut dst = VoxelBuffer::with_size(Vector3i::zero());
        try_gather_voxels_cpu(
            &mut dst,
            1,
            1,
            (1u32 << ChannelId::Sdf.index()) | (1u32 << ChannelId::Type.index()),
            Some(&generator),
            &data,
            0,
            Vector3i::zero(),
        )
        .unwrap();

        // Each neighbour intersects the padded box, including all eight corners.
        let total_calls = calls.load(Ordering::SeqCst);
        assert_eq!(total_calls, 26);
        // The scratch buffer is reused across regions (B4) and must be reset
        // between them. Two independent guards:
        // 1. Each region is generated by one call writing a single distinct
        //    negative SDF, so every neighbour region of `dst` must hold
        //    exactly one distinct negative SDF, and no two regions may share
        //    it (value mixing across regions).
        // 2. The generator marks the Type channel only on its first call: a
        //    missing per-region reset would leak that marker into every later
        //    region's Type data, so exactly one region may contain it.
        let dst_size = dst.size();
        let type_default = dst.channel_default(ChannelId::Type.index());
        let mut region_values: Vec<f32> = Vec::new();
        let mut marker_regions = 0usize;
        for dz in -1..=1 {
            for dx in -1..=1 {
                for dy in -1..=1 {
                    if dx == 0 && dy == 0 && dz == 0 {
                        continue;
                    }
                    let region_box = Box3i::new(
                        Vector3i::new(dx, dy, dz) * bs + Vector3i::splat(1),
                        Vector3i::splat(bs),
                    )
                    .clipped(Box3i::new(Vector3i::zero(), dst_size));
                    if region_box.is_empty() {
                        continue;
                    }
                    let mut distinct: Vec<f32> = Vec::new();
                    let mut has_marker = false;
                    for p in region_box.iter_cells_zxy() {
                        let v = dst.get_voxel_f(p.x, p.y, p.z, ChannelId::Sdf.index());
                        if v < 0.0 && !distinct.contains(&v) {
                            distinct.push(v);
                        }
                        if dst.get_voxel(p.x, p.y, p.z, ChannelId::Type.index()) != type_default {
                            has_marker = true;
                        }
                    }
                    assert_eq!(
                        distinct.len(),
                        1,
                        "neighbour region at ({dx},{dy},{dz}) holds {distinct:?} negative SDF \
                         values; more than one means generated values mixed across regions"
                    );
                    let value = distinct[0];
                    assert!(
                        !region_values.contains(&value),
                        "negative SDF {value} appears in more than one neighbour region"
                    );
                    region_values.push(value);
                    if has_marker {
                        marker_regions += 1;
                    }
                }
            }
        }
        assert_eq!(
            region_values.len(),
            total_calls,
            "every generator call's value must land in exactly one distinct neighbour region"
        );
        assert_eq!(
            marker_regions, 1,
            "the Type marker written by the first generator call must survive in exactly one \
             neighbour region; more means stale scratch data leaked across regions, zero means \
             the marker was lost"
        );
    }

    #[test]
    fn mesh_block_task_produces_non_empty_output_for_resident_central_block() {
        let data = shared_data_with_central_block(16);
        let build_calls = Arc::new(Mutex::new(0));
        let mesher: Arc<dyn VoxelMesher> = Arc::new(DummyMesher {
            build_calls: build_calls.clone(),
        });
        let generator: Arc<dyn VoxelGenerator> = Arc::new(ConstantSdfGenerator { value: -1.0 });
        let meshing_dep = MeshingDependency::new(mesher, Some(generator));

        let mut task = MeshBlockTask::new(MeshBlockTaskParams {
            key: MeshBlockKey {
                location: MeshBlockLocation::new(Vector3i::zero(), 0),
                revision: 0,
            },
            data: data.clone(),
            meshing_dependency: meshing_dep,
            collision_hint: false,
            lod_hint: false,
            mesh_arrays_pool: None,
        });

        task.run_meshing();
        let output = task.take_output().expect("task produced output");

        assert!(!output.dropped);
        assert_eq!(
            output.upload().key().location.position_in_blocks,
            Vector3i::zero()
        );
        assert_eq!(output.upload().key().location.lod_index, 0);
        assert!(output.upload().output().total_triangle_count() > 0);
        assert_eq!(*build_calls.lock().unwrap(), 1);
    }

    #[test]
    fn mesh_block_task_clips_i32_min_boundary_without_generating_outside_world() {
        let block_size = 16;
        let bounds = Box3i::new(Vector3i::splat(i32::MIN), Vector3i::splat(64));
        let min_block = Vector3i::splat(i32::MIN.div_euclid(block_size));
        let mut data = VoxelData::new();
        data.set_bounds(bounds);
        for dz in 0..=1 {
            for dx in 0..=1 {
                for dy in 0..=1 {
                    let position = min_block + Vector3i::new(dx, dy, dz);
                    assert!(data.try_set_block(
                        position,
                        VoxelDataBlock::with_voxels(
                            VoxelBuffer::with_size(Vector3i::splat(block_size)),
                            0,
                        ),
                    ));
                }
            }
        }
        let data = Arc::new(SharedVoxelData::new(data));
        let build_calls = Arc::new(Mutex::new(0));
        let generator_calls = Arc::new(AtomicUsize::new(0));
        let mesher: Arc<dyn VoxelMesher> = Arc::new(DummyMesher {
            build_calls: build_calls.clone(),
        });
        let generator: Arc<dyn VoxelGenerator> = Arc::new(CountingGenerator {
            calls: generator_calls.clone(),
        });
        let mut task = MeshBlockTask::new(MeshBlockTaskParams {
            key: MeshBlockKey {
                location: MeshBlockLocation::new(min_block, 0),
                revision: 1,
            },
            data,
            meshing_dependency: MeshingDependency::new(mesher, Some(generator)),
            collision_hint: false,
            lod_hint: false,
            mesh_arrays_pool: None,
        });

        task.run_meshing();

        let output = task.take_output().expect("boundary task produced output");
        assert!(!output.dropped);
        assert_eq!(*build_calls.lock().unwrap(), 1);
        assert_eq!(generator_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn mesh_block_task_releases_data_lock_before_generator_fallback() {
        for (size, lod, data) in [
            (16, 0, shared_data_with_central_block(16)),
            (32, 1, shared_data_for_three_lod_task()),
        ] {
            let build_calls = Arc::new(Mutex::new(0));
            let generator_calls = Arc::new(AtomicUsize::new(0));
            let mesher: Arc<dyn VoxelMesher> = Arc::new(VoxelDataLockProbeMesher {
                data: Arc::downgrade(&data),
                build_calls: build_calls.clone(),
            });
            let generator: Arc<dyn VoxelGenerator> = Arc::new(VoxelDataLockProbeGenerator {
                data: Arc::downgrade(&data),
                calls: generator_calls.clone(),
            });
            let meshing_dep = MeshingDependency::new(mesher, Some(generator));

            let mut task = MeshBlockTask::new(MeshBlockTaskParams {
                key: MeshBlockKey {
                    location: MeshBlockLocation::new(Vector3i::zero(), lod),
                    revision: 0,
                },
                data,
                meshing_dependency: meshing_dep,
                collision_hint: false,
                lod_hint: false,
                mesh_arrays_pool: None,
            })
            .with_mesh_block_size(size);

            task.run_meshing();
            let output = task.take_output().expect("task produced output");

            assert!(!output.dropped);
            assert!(generator_calls.load(Ordering::SeqCst) > 0);
            assert_eq!(*build_calls.lock().unwrap(), 1);
        }
    }

    #[test]
    fn mesh_block_task_releases_data_lock_before_mesher_build() {
        let data = shared_data_with_central_block(16);
        let build_calls = Arc::new(Mutex::new(0));
        let mesher: Arc<dyn VoxelMesher> = Arc::new(VoxelDataLockProbeMesher {
            data: Arc::downgrade(&data),
            build_calls: build_calls.clone(),
        });
        let generator: Arc<dyn VoxelGenerator> = Arc::new(ConstantSdfGenerator { value: -1.0 });
        let meshing_dep = MeshingDependency::new(mesher, Some(generator));

        let mut task = MeshBlockTask::new(MeshBlockTaskParams {
            key: MeshBlockKey {
                location: MeshBlockLocation::new(Vector3i::zero(), 0),
                revision: 0,
            },
            data,
            meshing_dependency: meshing_dep,
            collision_hint: false,
            lod_hint: false,
            mesh_arrays_pool: None,
        });

        task.run_meshing();
        let output = task.take_output().expect("task produced output");

        assert!(!output.dropped);
        assert_eq!(*build_calls.lock().unwrap(), 1);
    }

    #[test]
    fn mesh_block_tasks_can_overlap_inside_shared_mesher() {
        let data = shared_data_with_central_block(16);
        let entered = Arc::new((Mutex::new(0), Condvar::new()));
        let inside = Arc::new(AtomicUsize::new(0));
        let max_inside = Arc::new(AtomicUsize::new(0));
        let mesher: Arc<dyn VoxelMesher> = Arc::new(OverlapProbeMesher {
            entered,
            inside,
            max_inside: max_inside.clone(),
        });
        let meshing_dep = MeshingDependency::new(mesher, None);

        let make_task = |position_in_blocks| {
            MeshBlockTask::new(MeshBlockTaskParams {
                key: MeshBlockKey {
                    location: MeshBlockLocation::new(position_in_blocks, 0),
                    revision: 0,
                },
                data: data.clone(),
                meshing_dependency: meshing_dep.clone(),
                collision_hint: false,
                lod_hint: false,
                mesh_arrays_pool: None,
            })
        };
        let mut first = make_task(Vector3i::zero());
        let mut second = make_task(Vector3i::new(1, 0, 0));

        let first = std::thread::spawn(move || {
            first.run_meshing();
            first.take_output().expect("first task produced output")
        });
        let second = std::thread::spawn(move || {
            second.run_meshing();
            second.take_output().expect("second task produced output")
        });

        let first = first.join().expect("first mesh task completed");
        let second = second.join().expect("second mesh task completed");

        assert!(!first.dropped);
        assert!(!second.dropped);
        assert_eq!(max_inside.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn mesh_block_task_emits_dropped_output_when_dependency_invalidated() {
        let data = shared_data_with_central_block(16);
        let build_calls = Arc::new(Mutex::new(0));
        let mesher: Arc<dyn VoxelMesher> = Arc::new(DummyMesher {
            build_calls: build_calls.clone(),
        });
        let meshing_dep = MeshingDependency::new(mesher, None);

        let mut task = MeshBlockTask::new(MeshBlockTaskParams {
            key: MeshBlockKey {
                location: MeshBlockLocation::new(Vector3i::zero(), 0),
                revision: 0,
            },
            data: data.clone(),
            meshing_dependency: meshing_dep.clone(),
            collision_hint: false,
            lod_hint: false,
            mesh_arrays_pool: None,
        });

        // Invalidate the dependency before running; the task must not call
        // the mesher and must emit a dropped output.
        meshing_dep.invalidate();
        task.run_meshing();
        let output = task.take_output().expect("task produced output");

        assert!(output.dropped);
        assert!(output.upload().output().is_empty());
        assert_eq!(*build_calls.lock().unwrap(), 0);
    }

    #[test]
    fn mesh_block_task_request_cancellation_is_checked_before_and_after_work() {
        let pre_cancelled = Arc::new(RequestCancellation::new());
        pre_cancelled.cancel();
        let pre_build_calls = Arc::new(Mutex::new(0));
        let mut pre_cancelled_task = MeshBlockTask::new(MeshBlockTaskParams {
            key: MeshBlockKey {
                location: MeshBlockLocation::new(Vector3i::zero(), 0),
                revision: 3,
            },
            data: shared_data_with_central_block(16),
            meshing_dependency: MeshingDependency::new(
                Arc::new(DummyMesher {
                    build_calls: pre_build_calls.clone(),
                }),
                None,
            ),
            collision_hint: false,
            lod_hint: false,
            mesh_arrays_pool: None,
        })
        .with_request_control(TaskRequestTag::new(5, 3), pre_cancelled);

        assert_eq!(
            pre_cancelled_task.request_tag(),
            Some(TaskRequestTag::new(5, 3))
        );
        assert!(pre_cancelled_task.is_cancelled());
        pre_cancelled_task.run_meshing();
        assert!(pre_cancelled_task.take_output().unwrap().dropped());
        assert_eq!(*pre_build_calls.lock().unwrap(), 0);

        let during_build = Arc::new(RequestCancellation::new());
        let during_build_calls = Arc::new(AtomicUsize::new(0));
        let mut during_build_task = MeshBlockTask::new(MeshBlockTaskParams {
            key: MeshBlockKey {
                location: MeshBlockLocation::new(Vector3i::zero(), 0),
                revision: 4,
            },
            data: shared_data_with_central_block(16),
            meshing_dependency: MeshingDependency::new(
                Arc::new(CancellingMesher {
                    cancellation: during_build.clone(),
                    build_calls: during_build_calls.clone(),
                }),
                None,
            ),
            collision_hint: false,
            lod_hint: false,
            mesh_arrays_pool: None,
        })
        .with_request_control(TaskRequestTag::new(5, 4), during_build);

        during_build_task.run_meshing();
        assert!(during_build_task.take_output().unwrap().dropped());
        assert_eq!(during_build_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn mesh_block_task_implements_threaded_task_contract() {
        let data = shared_data_for_three_lod_task();
        let mesher: Arc<dyn VoxelMesher> = Arc::new(DummyMesher {
            build_calls: Arc::new(Mutex::new(0)),
        });
        let meshing_dep = MeshingDependency::new(mesher, None);

        let mut task = MeshBlockTask::new(MeshBlockTaskParams {
            key: MeshBlockKey {
                location: MeshBlockLocation::new(Vector3i::new(3, 4, 5), 2),
                revision: 0,
            },
            data,
            meshing_dependency: meshing_dep,
            collision_hint: true,
            lod_hint: true,
            mesh_arrays_pool: None,
        });

        use crate::tasks::ThreadedTaskContext;
        assert_eq!(task.position_in_blocks(), Vector3i::new(3, 4, 5));
        assert_eq!(task.lod_index(), 2);
        assert_eq!(task.debug_name(), "MeshBlockTask");
        assert!(!task.is_cancelled());

        // Run via the trait method (the threaded-task entry point).
        let outcome = task.run(ThreadedTaskContext::new(
            0,
            crate::tasks::TaskPriority::max(),
        ));
        assert!(matches!(
            outcome,
            crate::tasks::TaskRunStatus::Complete { .. }
        ));

        // Separate run via run_meshing to assert the output struct shape.
        let mut fresh = MeshBlockTask::new(MeshBlockTaskParams {
            key: MeshBlockKey {
                location: MeshBlockLocation::new(Vector3i::new(3, 4, 5), 2),
                revision: 0,
            },
            data: shared_data_for_three_lod_task(),
            meshing_dependency: MeshingDependency::new(
                Arc::new(DummyMesher {
                    build_calls: Arc::new(Mutex::new(0)),
                }),
                None,
            ),
            collision_hint: true,
            lod_hint: true,
            mesh_arrays_pool: None,
        });
        fresh.run_meshing();
        let worker_upload = fresh.output_ref().unwrap().upload().clone();
        let output = fresh.take_output().unwrap();
        assert!(!output.dropped);
        assert!(Arc::ptr_eq(&worker_upload, output.upload()));
        assert_eq!(
            output.upload().features(),
            super::MeshBuildFeatures {
                visuals: true,
                collisions: true,
                variable_lod: true,
            }
        );
        assert_eq!(
            output.upload().visual_state(),
            super::PayloadState::NonEmpty
        );
        assert_eq!(
            output.upload().collision_state(),
            super::PayloadState::NonEmpty
        );
        assert!(output
            .upload()
            .features()
            .contains(super::MeshBuildFeatures {
                visuals: true,
                collisions: true,
                variable_lod: false,
            }));
        assert!(!super::MeshBuildFeatures {
            visuals: true,
            collisions: false,
            variable_lod: false,
        }
        .contains(super::MeshBuildFeatures {
            visuals: true,
            collisions: true,
            variable_lod: false,
        }));
    }
}
