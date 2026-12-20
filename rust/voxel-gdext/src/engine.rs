//! Engine singleton, storage formats, save tracking and data block notifications.

use godot::prelude::*;

use std::sync::Arc;

type Vector3iGd = godot::prelude::Vector3i;

/// Channel depth configuration for a VoxelBuffer. Maps each of the 8 channels
/// to a bit depth (8/16/32/64). Wraps [`voxel_core::storage::VoxelFormat`] —
/// `set_channel_depth` configures a channel and `get_channel_depth` reports it.
#[derive(GodotClass)]
#[class(base = Resource, tool, rename = VoxelFormat)]
pub struct VoxelFormatGD {
    base: Base<Resource>,
    /// The real engine-agnostic format.
    format: voxel_core::storage::VoxelFormat,
    /// The pinned GDScript-facing `_data` property.
    #[export]
    #[var(usage_flags = [STORAGE], get = _get_data, set = _set_data)]
    _data: PhantomVar<VarArray>,
    /// The pinned GDScript-facing `type_depth` property.
    #[export]
    #[var(hint = ENUM, hint_string = "8bit,16bit,32bit", usage_flags = [EDITOR], get = get_type_depth, set = set_type_depth)]
    type_depth: PhantomVar<i32>,
    /// The pinned GDScript-facing `sdf_depth` property.
    #[export]
    #[var(hint = ENUM, hint_string = "8bit,16bit,32bit", usage_flags = [EDITOR], get = get_sdf_depth, set = set_sdf_depth)]
    sdf_depth: PhantomVar<i32>,
    /// The pinned GDScript-facing `indices_depth` property.
    #[export]
    #[var(hint = ENUM, hint_string = "8bit,16bit,32bit", usage_flags = [EDITOR], get = get_indices_depth, set = set_indices_depth)]
    indices_depth: PhantomVar<i32>,
    /// The pinned GDScript-facing `color_depth` property.
    #[export]
    #[var(hint = ENUM, hint_string = "8bit,16bit,32bit", usage_flags = [EDITOR], get = get_color_depth, set = set_color_depth)]
    color_depth: PhantomVar<i32>,
}

#[godot_api]
impl IResource for VoxelFormatGD {
    fn init(base: Base<Resource>) -> Self {
        Self {
            base,
            format: voxel_core::storage::VoxelFormat::new(),
            _data: PhantomVar::default(),
            color_depth: PhantomVar::default(),
            indices_depth: PhantomVar::default(),
            sdf_depth: PhantomVar::default(),
            type_depth: PhantomVar::default(),
        }
    }
}

#[godot_api]
impl VoxelFormatGD {
    /// The channel depths, for a terrain that uses this format.
    pub(crate) fn core_format(&self) -> voxel_core::storage::VoxelFormat {
        self.format
    }

    /// Sets the depth of channel `channel_index`. A channel keeps its depth
    /// when it cannot hold the new one: type and indices hold 8 or 16 bits,
    /// weights 16, and the others 8, 16 or 32.
    #[func]
    fn set_channel_depth(&mut self, channel_index: i32, depth: i32) {
        let (Some(channel), Some(depth)) = (channel_from_arg(channel_index), depth_from_arg(depth))
        else {
            godot_error!(
                "VoxelFormat.set_channel_depth: channel index {channel_index} and depth {depth} are out of range (0..8 and 0..4)"
            );
            return;
        };
        if !voxel_core::storage::VoxelFormat::is_depth_supported(channel, depth) {
            godot_error!(
                "Depth of {}-bits is not supported by channel `{}`",
                depth.byte_size() * 8,
                channel.name()
            );
            return;
        }
        if self.format.set_channel_depth(channel, depth) {
            self.base_mut().emit_changed();
        }
    }

    /// Gets the depth of channel `channel_index`: 0 for 8 bits, 1 for 16, 2
    /// for 32 and 3 for 64. `VoxelBuffer.DEPTH_COUNT` (4) when the index is
    /// of no channel.
    #[func]
    fn get_channel_depth(&self, channel_index: i32) -> i32 {
        match channel_from_arg(channel_index) {
            Some(channel) => i32::from(self.format.depths[channel.index()] as u8),
            None => {
                godot_error!(
                    "VoxelFormat.get_channel_depth: channel index {channel_index} is out of range (0..8)"
                );
                i32::from(voxel_core::storage::DEPTH_COUNT)
            }
        }
    }

    // ----- Canonical pinned methods (upstream 5828cbeb: VoxelFormat.xml) -----

    /// Clears and formats the `VoxelBuffer` using the current format. Should be
    /// used on a buffer that hasn't been modified yet. Matches
    /// `VoxelFormat::configure_buffer`.
    #[func]
    fn configure_buffer(&self, mut buffer: Gd<crate::voxel_buffer::VoxelBufferGD>) {
        let mut bound = buffer.bind_mut();
        self.format.configure_buffer(bound.core_buffer_mut());
    }

    /// Creates a new `VoxelBuffer` of `size` voxels using the current format.
    /// A size that is zero everywhere gives a buffer of the format that holds
    /// no voxels yet, and a negative component gives none. Matches
    /// `VoxelFormat::create_buffer`.
    #[func]
    fn create_buffer(
        &self,
        size: godot::prelude::Vector3i,
    ) -> Option<Gd<crate::voxel_buffer::VoxelBufferGD>> {
        if !is_valid_size(size) {
            godot_error!("VoxelFormat.create_buffer: a size must not have a negative component");
            return None;
        }
        let core_size = voxel_core::math::Vector3i::new(size.x, size.y, size.z);
        let format = self.format;
        Some(Gd::from_init_fn(|base| {
            let mut buffer = voxel_core::storage::VoxelBuffer::with_size(core_size);
            format.configure_buffer(&mut buffer);
            crate::voxel_buffer::VoxelBufferGD::from_core(base, buffer)
        }))
    }

    // ----- Canonical pinned properties (upstream 5828cbeb: VoxelFormat.xml) -----
    // Each depth property delegates to the channel-aware get/set_channel_depth
    // funcs, exactly as the upstream XML declares (setter/getter attributes).

    /// Depth of `CHANNEL_TYPE` (canonical `type_depth`). Matches the upstream
    /// `type_depth` property.
    #[func]
    fn get_type_depth(&self) -> i32 {
        // ChannelId::Type == 0
        self.get_channel_depth(0)
    }

    #[func]
    fn set_type_depth(&mut self, depth: i32) {
        self.set_channel_depth(0, depth);
    }

    /// Depth of `CHANNEL_SDF` (canonical `sdf_depth`).
    #[func]
    fn get_sdf_depth(&self) -> i32 {
        // ChannelId::Sdf == 1
        self.get_channel_depth(1)
    }

    #[func]
    fn set_sdf_depth(&mut self, depth: i32) {
        self.set_channel_depth(1, depth);
    }

    /// Depth of `CHANNEL_COLOR` (canonical `color_depth`).
    #[func]
    fn get_color_depth(&self) -> i32 {
        // ChannelId::Color == 2
        self.get_channel_depth(2)
    }

    #[func]
    fn set_color_depth(&mut self, depth: i32) {
        self.set_channel_depth(2, depth);
    }

    /// Depth of `CHANNEL_INDICES` (canonical `indices_depth`).
    #[func]
    fn get_indices_depth(&self) -> i32 {
        // ChannelId::Indices == 3
        self.get_channel_depth(3)
    }

    #[func]
    fn set_indices_depth(&mut self, depth: i32) {
        self.set_channel_depth(3, depth);
    }

    /// The depths as a scene saves them (canonical `_data` property getter):
    /// the version of the form, 0, then the depth of each channel.
    #[func]
    fn _get_data(&self) -> VarArray {
        let mut array = VarArray::new();
        for entry in self.format.to_data() {
            array.push(entry);
        }
        array
    }

    /// Reads the form `_get_data` gives. A form of another version or length
    /// is not read; eight entries are read as depths alone, the form this
    /// port saved before it had the version entry. A depth that is none is
    /// left out, and its channel keeps the one it had.
    #[func]
    fn _set_data(&mut self, data: VarArray) {
        let entries: Vec<i64> = data
            .iter_shared()
            .map(|value| value.try_to::<i64>().unwrap_or(i64::MIN))
            .collect();
        let skipped = match self.format.apply_data(&entries) {
            Ok(skipped) => skipped,
            Err(error) => {
                godot_error!("VoxelFormat._data is not read: {error}");
                return;
            }
        };
        for index in skipped {
            let channel = voxel_core::storage::voxel_buffer::channel_id_from_index(index)
                .map_or("<error>", |channel| channel.name());
            godot_error!("VoxelFormat._data: the depth of channel `{channel}` is not a depth");
        }
    }
}

/// A channel a script names by index, when it is one of the eight.
fn channel_from_arg(channel_index: i32) -> Option<voxel_core::storage::ChannelId> {
    usize::try_from(channel_index)
        .ok()
        .and_then(voxel_core::storage::voxel_buffer::channel_id_from_index)
}

/// A depth a script names by index, when it is one of the four.
fn depth_from_arg(depth: i32) -> Option<voxel_core::storage::ChannelDepth> {
    u8::try_from(depth)
        .ok()
        .and_then(voxel_core::storage::ChannelDepth::from_index)
}

/// Whether no component of a size is negative. Matches `Vector3iUtil::is_valid_size`.
fn is_valid_size(size: Vector3iGd) -> bool {
    size.x >= 0 && size.y >= 0 && size.z >= 0
}

// ---------------------------------------------------------------------------
// VoxelEngineGD — Object singleton for task orchestration
// ---------------------------------------------------------------------------

/// The voxel engine: the threads the terrains work with, and what they do.
///
/// Upstream has one pool of threads for all its volumes, which a script
/// reaches through the `VoxelEngine` singleton. A terrain of this port has a
/// pool of its own. This is where they all take the same count from, and
/// where what they do is added up. The extension registers an instance as
/// that singleton, and one made with `new` answers the same.
#[derive(GodotClass)]
#[class(base = Object, tool, rename = VoxelEngine)]
pub struct VoxelEngineGD {
    base: Base<Object>,
}

#[godot_api]
impl IObject for VoxelEngineGD {
    fn init(base: Base<Object>) -> Self {
        Self { base }
    }
}

#[godot_api]
impl VoxelEngineGD {
    /// Tasks the terrains have waiting or running, altogether. Not
    /// upstream's.
    #[func]
    fn get_pending_count(&self) -> i32 {
        count_as_i32(voxel_core::tasks::runners_stats().tasks)
    }

    /// Waits until no terrain has a task waiting or running. Not upstream's.
    #[func]
    fn wait_for_all(&mut self) {
        voxel_core::tasks::wait_for_all_runners();
    }

    /// Returns the number of threads a terrain works with. Zero when none was
    /// set and a terrain takes the automatic count: half the threads of the
    /// machine, rounded, where there are three or more, which is what upstream
    /// picks for its pool. `set_thread_count` changes it.
    #[func]
    fn get_thread_count(&self) -> i32 {
        count_as_i32(voxel_core::engine::set_thread_count_value().unwrap_or(0))
    }

    /// Sets the number of threads each terrain works with. A terrain that is
    /// already there takes it on its next update, and no task is waited for:
    /// where fewer threads are wanted, the ones too many leave as the task
    /// they run ends. A terrain made from then on starts with it. `count` is
    /// a number from 1 to 128, or zero, which sets none and returns the
    /// terrains to the automatic count.
    #[func]
    fn set_thread_count(&mut self, count: i32) {
        let Some(count) = usize::try_from(count).ok().filter(|&count| {
            (0..=voxel_core::tasks::ThreadedTaskRunner::MAX_THREADS).contains(&count)
        }) else {
            godot_error!(
                "Thread count must be a number from 0 to {}: got {count}",
                voxel_core::tasks::ThreadedTaskRunner::MAX_THREADS
            );
            return;
        };
        voxel_core::engine::set_thread_count(count);
    }

    /// The threads the machine gives this process: within the CPU affinity
    /// mask and the quota of its cgroup, which `OS.get_processor_count()`
    /// leaves out of account. The automatic count is half of them, rounded.
    /// Not upstream's.
    #[func]
    fn get_hardware_threads(&self) -> i32 {
        count_as_i32(voxel_core::engine::hardware_threads())
    }

    /// Tells if the voxel engine is able to create graphics resources from
    /// different threads. This port builds its meshes on the thread that
    /// updates the terrain, so it reports `false`.
    #[func]
    fn get_threaded_graphics_resource_building_enabled(&self) -> bool {
        false
    }

    /// Major version number of the voxel engine.
    #[func]
    fn get_version_major(&self) -> i32 {
        Self::VOXEL_VERSION_MAJOR
    }

    /// Minor version number of the voxel engine.
    #[func]
    fn get_version_minor(&self) -> i32 {
        Self::VOXEL_VERSION_MINOR
    }

    /// Patch version number of the voxel engine.
    #[func]
    fn get_version_patch(&self) -> i32 {
        Self::VOXEL_VERSION_PATCH
    }

    /// Major (x), minor (y) and patch (z) version numbers as a vector.
    #[func]
    fn get_version_v(&self) -> Vector3iGd {
        Vector3iGd::new(
            Self::VOXEL_VERSION_MAJOR,
            Self::VOXEL_VERSION_MINOR,
            Self::VOXEL_VERSION_PATCH,
        )
    }

    /// Edition of the voxel engine (`module` or `extension`). This binding is
    /// a GDExtension.
    #[func]
    fn get_version_edition(&self) -> GString {
        "extension".to_godot()
    }

    /// Version status (`dev` or `release`).
    #[func]
    fn get_version_status(&self) -> GString {
        "dev".to_godot()
    }

    /// The commit this engine was built from, or `not-a-git-checkout` when
    /// it was built from sources no working git names a commit of.
    #[func]
    fn get_version_git_hash(&self) -> GString {
        env!("VOXEL_GIT_HASH").to_godot()
    }

    /// Debug information about the voxel processing of every terrain:
    /// `thread_pools` with its `general` pool (`tasks`, `active_threads`,
    /// `thread_count`, and `task_names`, the name of what each thread runs),
    /// `tasks` (`streaming`, `generation` and `meshing` running, and
    /// `main_thread`), and `memory_pools`, which this port leaves at zero,
    /// and at -1 for what it does not count.
    #[func]
    fn get_stats(&self) -> VarDictionary {
        let stats = voxel_core::tasks::runners_stats();
        let mut general = VarDictionary::new();
        general.set("tasks", count_as_i64(stats.tasks));
        general.set("active_threads", count_as_i64(stats.active_threads));
        general.set("thread_count", count_as_i64(stats.thread_count));
        // One name a thread, empty where the thread is idle. A pool resized
        // down keeps running what its surplus threads started.
        let mut task_names = PackedStringArray::new();
        task_names.resize(stats.thread_count.max(stats.running_task_names.len()));
        for (index, name) in stats.running_task_names.iter().enumerate() {
            task_names[index] = name.to_godot();
        }
        general.set("task_names", &task_names);
        let mut thread_pools = VarDictionary::new();
        thread_pools.set("general", &general);

        let mut tasks = VarDictionary::new();
        tasks.set("streaming", count_as_i64(stats.streaming_tasks));
        tasks.set(
            "generation",
            count_as_i64(voxel_core::tasks::generating_count()),
        );
        tasks.set("meshing", count_as_i64(stats.meshing_tasks));
        // What a terrain does on its thread is done by the time it is counted.
        tasks.set("main_thread", 0_i64);

        // Buffers take their memory straight from the system, which is not
        // counted here.
        let mut memory_pools = VarDictionary::new();
        memory_pools.set("voxel_total", 0_i64);
        memory_pools.set("voxel_used", 0_i64);
        memory_pools.set("block_count", 0_i64);
        memory_pools.set("std_allocated", -1_i64);
        memory_pools.set("std_deallocated", -1_i64);
        memory_pools.set("std_current", -1_i64);

        let mut dict = VarDictionary::new();
        dict.set("thread_pools", &thread_pools);
        dict.set("tasks", &tasks);
        dict.set("memory_pools", &memory_pools);
        dict
    }

    /// Runs internal unit tests. This engine's tests are `cargo test`, which
    /// needs no Godot: this says so and runs none.
    #[func]
    fn run_tests(&mut self, _options: VarDictionary) {
        godot_print!("VoxelEngine.run_tests: this engine's tests are `cargo test`");
    }

    /// The version of upstream whose API this port follows. Not upstream's.
    #[constant]
    const VOXEL_VERSION_MAJOR: i32 = 1;
    /// Not upstream's.
    #[constant]
    const VOXEL_VERSION_MINOR: i32 = 7;
    /// Not upstream's.
    #[constant]
    const VOXEL_VERSION_PATCH: i32 = 1;
}

/// A count for a script, as large as one goes where it is larger.
fn count_as_i32(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

fn count_as_i64(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

/// A read-only view of the save generations captured by a terrain.
/// Manual counters are independent of the worker-owned tasks.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelSaveCompletionTracker)]
pub struct VoxelSaveCompletionTrackerGD {
    base: Base<RefCounted>,
    progress: Option<Arc<voxel_core::terrain::SaveProgress>>,
    pending_count: i32,
    total_tasks: i32,
    aborted: bool,
}

#[godot_api]
impl IRefCounted for VoxelSaveCompletionTrackerGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            progress: None,
            pending_count: 0,
            total_tasks: 0,
            aborted: false,
        }
    }
}

#[godot_api]
impl VoxelSaveCompletionTrackerGD {
    #[func]
    pub(crate) fn mark_pending(&mut self) {
        self.pending_count = self.pending_count.saturating_add(1);
        self.total_tasks = self.total_tasks.saturating_add(1);
    }

    #[func]
    pub(crate) fn mark_done(&mut self) {
        if self.pending_count > 0 {
            self.pending_count -= 1;
        }
    }

    #[func]
    fn get_pending_count(&self) -> i32 {
        self.get_remaining_tasks()
    }

    #[func]
    fn get_is_done(&self) -> bool {
        self.is_complete()
    }

    pub(crate) fn record_save(
        &mut self,
        instances: crate::terrain::SaveFlushOutcome,
        progress: Option<Arc<voxel_core::terrain::SaveProgress>>,
    ) {
        self.total_tasks = count_as_i32(instances.total_tasks);
        self.aborted = !instances.succeeded;
        self.progress = progress;
    }

    #[func]
    fn get_remaining_tasks(&self) -> i32 {
        let remaining = self
            .progress
            .as_ref()
            .map_or(0, |progress| progress.remaining());
        self.pending_count.saturating_add(count_as_i32(remaining))
    }

    #[func]
    fn get_total_tasks(&self) -> i32 {
        let total = self
            .progress
            .as_ref()
            .map_or(0, |progress| progress.total());
        self.total_tasks.saturating_add(count_as_i32(total))
    }

    #[func]
    fn is_aborted(&self) -> bool {
        self.aborted
            || self
                .progress
                .as_ref()
                .is_some_and(|progress| progress.aborted())
    }

    #[func]
    fn is_complete(&self) -> bool {
        self.get_remaining_tasks() == 0
    }
}

// ---------------------------------------------------------------------------
// VoxelDataBlockEnterInfoGD — RefCounted for block enter events
// ---------------------------------------------------------------------------

/// Information about a data block entering the resident set.
/// Emitted as part of terrain lifecycle events.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelDataBlockEnterInfo)]
pub struct VoxelDataBlockEnterInfoGD {
    base: Base<RefCounted>,
    #[export]
    block_x: i32,
    #[export]
    block_y: i32,
    #[export]
    block_z: i32,
    #[export]
    lod: i32,
    #[export]
    original_position: bool,
    /// Network peer ID of the viewer that caused the block to be referenced
    /// (canonical `get_network_peer_id`).
    network_peer_id: i32,
    /// Whether the block's voxels have ever been edited (canonical
    /// `are_voxels_edited`).
    voxels_edited: bool,
    /// Copy of the block's voxels taken when the notification was built.
    voxels: Option<Gd<crate::voxel_buffer::VoxelBufferGD>>,
}

#[godot_api]
impl IRefCounted for VoxelDataBlockEnterInfoGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            block_x: 0,
            block_y: 0,
            block_z: 0,
            lod: 0,
            original_position: false,
            network_peer_id: 0,
            voxels_edited: false,
            voxels: None,
        }
    }
}

impl VoxelDataBlockEnterInfoGD {
    /// A notification about the data block at `position`: whether its voxels
    /// were edited, and a copy of them.
    pub(crate) fn new(
        position: Vector3iGd,
        network_peer_id: i32,
        voxels_edited: bool,
        voxels: Option<Gd<crate::voxel_buffer::VoxelBufferGD>>,
    ) -> Gd<Self> {
        Gd::from_init_fn(|base| Self {
            base,
            block_x: position.x,
            block_y: position.y,
            block_z: position.z,
            lod: 0,
            original_position: false,
            network_peer_id,
            voxels_edited,
            voxels,
        })
    }
}

#[godot_api]
impl VoxelDataBlockEnterInfoGD {
    /// Whether this block is at the world origin (0,0,0).
    #[func]
    fn is_at_origin(&self) -> bool {
        self.block_x == 0 && self.block_y == 0 && self.block_z == 0
    }

    /// The LOD level of this block.
    #[func]
    fn get_lod_level(&self) -> i32 {
        self.lod
    }

    // -----------------------------------------------------------------
    // Canonical pinned VoxelDataBlockEnterInfo API (upstream 5828cbeb).
    // The struct is a data carrier; the canonical accessors report the
    // stored fields faithfully.
    // -----------------------------------------------------------------

    /// Gets the position of the data block, in data block coordinates.
    #[func]
    fn get_position(&self) -> Vector3iGd {
        Vector3iGd::new(self.block_x, self.block_y, self.block_z)
    }

    /// Gets which LOD index the data block is in (canonical `get_lod_index`).
    #[func]
    fn get_lod_index(&self) -> i32 {
        self.lod
    }

    /// Gets the network peer ID of the viewer that caused the block to be
    /// referenced.
    #[func]
    fn get_network_peer_id(&self) -> i32 {
        self.network_peer_id
    }

    /// Tells if voxels in the block have ever been edited.
    #[func]
    fn are_voxels_edited(&self) -> bool {
        self.voxels_edited
    }

    /// Gets the voxels the block held when the notification was sent, as a
    /// copy (upstream gives read access to the live block). `null` when the
    /// block had none yet.
    #[func]
    fn get_voxels(&self) -> Option<Gd<crate::voxel_buffer::VoxelBufferGD>> {
        self.voxels.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        channel_from_arg, count_as_i32, count_as_i64, depth_from_arg, is_valid_size, Vector3iGd,
    };

    /// A script names eight channels and four depths by index; anything else
    /// is none of them, which the format keeps as it is.
    #[test]
    fn format_arguments_name_a_channel_and_a_depth_by_index() {
        for index in 0..8 {
            assert_eq!(
                channel_from_arg(index).map(|channel| channel.index()),
                Some(index as usize)
            );
        }
        assert_eq!(channel_from_arg(-1), None);
        assert_eq!(channel_from_arg(8), None);
        assert_eq!(channel_from_arg(i32::MAX), None);
        assert_eq!(channel_from_arg(i32::MIN), None);

        for depth in 0..4 {
            assert_eq!(
                depth_from_arg(depth).map(|depth| depth as u8),
                Some(depth as u8)
            );
        }
        assert_eq!(depth_from_arg(-1), None);
        assert_eq!(depth_from_arg(4), None);
        assert_eq!(depth_from_arg(i32::MAX), None);
    }

    /// A count too large for a script ends where the script can take it, in
    /// the stats of the engine and in its thread count.
    #[test]
    fn engine_counts_end_where_a_script_can_take_them() {
        assert_eq!(count_as_i32(0), 0);
        assert_eq!(count_as_i32(16), 16);
        assert_eq!(count_as_i32(usize::MAX), i32::MAX);
        assert_eq!(count_as_i64(usize::MAX), i64::MAX);
    }

    /// A buffer size is valid while no component is negative: a zero size is
    /// one a format gives an empty buffer for.
    #[test]
    fn format_buffer_size_is_valid_without_a_negative_component() {
        assert!(is_valid_size(Vector3iGd::new(16, 16, 16)));
        assert!(is_valid_size(Vector3iGd::new(0, 0, 0)));
        assert!(is_valid_size(Vector3iGd::new(32, 0, 1)));
        assert!(!is_valid_size(Vector3iGd::new(-1, 16, 16)));
        assert!(!is_valid_size(Vector3iGd::new(16, -1, 16)));
        assert!(!is_valid_size(Vector3iGd::new(16, 16, -1)));
    }
}

#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelTaskIndicator)]
pub struct VoxelTaskIndicatorGD {
    base: Base<RefCounted>,
    #[export]
    task_count: i32,
}
#[godot_api]
impl IRefCounted for VoxelTaskIndicatorGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            task_count: 0,
        }
    }
}

#[godot_api]
impl VoxelTaskIndicatorGD {
    /// Whether any background tasks are currently pending.
    #[func]
    fn is_busy(&self) -> bool {
        self.task_count > 0
    }

    /// Increment the pending task count.
    #[func]
    fn add_task(&mut self) {
        self.task_count += 1;
    }

    /// Decrement the pending task count (clamped at 0).
    #[func]
    fn remove_task(&mut self) {
        if self.task_count > 0 {
            self.task_count -= 1;
        }
    }
}
