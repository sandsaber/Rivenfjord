//! Block ray hits, character motion and grid pathfinding.

use godot::classes::Node;
use godot::prelude::*;

// ---------------------------------------------------------------------------
// VoxelBlockRaycastResultGD — blocky ray hit
// ---------------------------------------------------------------------------
/// Result of a blocky/non-SDF voxel raycast.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelBlockRaycastResult)]
pub struct VoxelBlockRaycastResultGD {
    base: Base<RefCounted>,
    #[export]
    voxel_id: i64,
    #[export]
    hit_x: i32,
    #[export]
    hit_y: i32,
    #[export]
    hit_z: i32,
}
#[godot_api]
impl IRefCounted for VoxelBlockRaycastResultGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            voxel_id: 0,
            hit_x: 0,
            hit_y: 0,
            hit_z: 0,
        }
    }
}

#[godot_api]
impl VoxelBlockRaycastResultGD {
    /// Whether this result hit a non-air voxel.
    #[func]
    fn did_hit(&self) -> bool {
        self.voxel_id != 0
    }

    /// The hit position as a packed array [x, y, z].
    #[func]
    fn get_hit_position(&self) -> PackedInt32Array {
        PackedInt32Array::from(&[self.hit_x, self.hit_y, self.hit_z][..])
    }
}

// ---------------------------------------------------------------------------
// VoxelBoxMoverGD — move-and-slide against voxel boxes
// ---------------------------------------------------------------------------
/// Move-and-slide against the boxes of blocky voxels, like Minecraft physics.
/// Keep one per character and ask it, every frame, how far the character may
/// move:
///
/// ```gdscript
/// var motion = Vector3(0, 0, -10 * delta) # move forward
/// motion = box_mover.get_motion(character_position, motion, character_aabb, terrain)
/// character_position += motion
/// ```
///
/// Wraps [`voxel_core::edition::box_mover::BoxMover`]. The terrain's mesher
/// decides what is solid: the collision boxes of blocky models, or a full
/// cube for every non-empty voxel of the cubes mesher. A smooth terrain has no
/// boxes, so nothing stops the box there.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelBoxMover)]
pub struct VoxelBoxMoverGD {
    base: Base<RefCounted>,
    mover: voxel_core::edition::box_mover::BoxMover,
}
#[godot_api]
impl IRefCounted for VoxelBoxMoverGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            mover: voxel_core::edition::box_mover::BoxMover::new(),
        }
    }
}

/// How the terrain's voxels get in the way, when they do.
fn box_mover_source(
    collision: &crate::voxel_tool::TerrainCollision,
) -> Option<voxel_core::edition::box_mover::CollisionSource<'_>> {
    use voxel_core::edition::box_mover::CollisionSource;
    match collision {
        crate::voxel_tool::TerrainCollision::Blocky(library) => {
            Some(CollisionSource::Blocky(library))
        }
        crate::voxel_tool::TerrainCollision::FullCubes { channel } => {
            Some(CollisionSource::FullCubes { channel: *channel })
        }
        crate::voxel_tool::TerrainCollision::Smooth => {
            godot_error!(
                "VoxelBoxMover: the terrain's mesher gives no boxes to collide with; use blocky or cubes voxels"
            );
            None
        }
    }
}

fn report_box_mover_error(error: voxel_core::edition::box_mover::BoxMoverError, caller: &str) {
    use voxel_core::edition::box_mover::BoxMoverError;
    match error {
        BoxMoverError::NonFiniteInput => {
            godot_error!(
                "VoxelBoxMover.{caller}: the box, its motion or the step height is not a number"
            );
        }
        BoxMoverError::QueryTooLarge => {
            godot_error!(
    "VoxelBoxMover.{caller}: the box, its motion and the step height reach over more voxels than one query may read"
    );
        }
        BoxMoverError::SingularTransform => {
            godot_error!("VoxelBoxMover.{caller}: the terrain's transform cannot be inverted");
        }
    }
}

fn report_terrain_query_error(error: crate::voxel_tool::TerrainQueryError, caller: &str) {
    use crate::voxel_tool::TerrainQueryError;
    match error {
        TerrainQueryError::NotATerrain => {
            godot_error!(
                "VoxelBoxMover.{caller}: the terrain must be a VoxelTerrain or a VoxelLodTerrain"
            );
        }
        TerrainQueryError::NotReady => {
            godot_error!("VoxelBoxMover.{caller}: the terrain is not in the tree or not ready yet");
        }
    }
}

fn is_finite_vector(v: Vector3) -> bool {
    v.x.is_finite() && v.y.is_finite() && v.z.is_finite()
}

#[godot_api]
impl VoxelBoxMoverGD {
    /// Bits a model's `collision_mask` must share with this one for the model
    /// to block the box. Upstream default: every bit.
    #[func]
    fn get_collision_mask(&self) -> i32 {
        self.mover.collision_mask() as i32
    }

    #[func]
    fn set_collision_mask(&mut self, mask: i32) {
        self.mover.set_collision_mask(mask as u32);
    }

    /// Highest step the box climbs when step climbing is enabled. Upstream
    /// default 0.5.
    #[func]
    fn get_max_step_height(&self) -> f32 {
        self.mover.max_step_height()
    }

    #[func]
    fn set_max_step_height(&mut self, height: f32) {
        if !height.is_finite() || height < 0.0 {
            godot_error!(
                "VoxelBoxMover.set_max_step_height: height must be finite and non-negative"
            );
            return;
        }
        self.mover.set_max_step_height(height);
    }

    /// Whether the box climbs steps up to `max_step_height`. Off by default.
    #[func]
    fn is_step_climbing_enabled(&self) -> bool {
        self.mover.is_step_climbing_enabled()
    }

    #[func]
    fn set_step_climbing_enabled(&mut self, enabled: bool) {
        self.mover.set_step_climbing_enabled(enabled);
    }

    /// Whether the last `get_motion` climbed a step. The motion then points
    /// up too, so the box lands on top of the step.
    #[func]
    fn has_stepped_up(&self) -> bool {
        self.mover.has_stepped_up()
    }

    /// How far the box may move. `aabb` is the character's box around the
    /// origin and `pos` places it in the world; `motion` is what it wants to
    /// move this frame. The result is the part of `motion` that is free: the
    /// box slides along what blocks it, in world space, and stops a hair
    /// short of it. On an invalid input nothing moves.
    #[func]
    fn get_motion(
        &mut self,
        pos: Vector3,
        motion: Vector3,
        aabb: Aabb,
        terrain: Option<Gd<Node>>,
    ) -> Vector3 {
        self.mover.forget_step();
        if !is_finite_vector(pos)
            || !is_finite_vector(motion)
            || !is_finite_vector(aabb.position)
            || !is_finite_vector(aabb.size)
        {
            godot_error!("VoxelBoxMover.get_motion: position, motion and box must be finite");
            return Vector3::ZERO;
        }
        let low = aabb.position + pos;
        let core_box = voxel_core::meshers::blocky::Aabb::new(
            crate::voxel_tool::to_core_vec3(low),
            crate::voxel_tool::to_core_vec3(low + aabb.size),
        );
        let wanted = crate::voxel_tool::to_core_vec3(motion);
        let Some(terrain) = terrain else {
            godot_error!("VoxelBoxMover.get_motion: the terrain is missing; nothing moves");
            return Vector3::ZERO;
        };
        let result =
            crate::voxel_tool::with_terrain_query(&terrain, |access, collision, to_world| {
                match box_mover_source(&collision) {
                    Some(source) => self
                        .mover
                        .get_motion(core_box, wanted, access, source, to_world),
                    // Nothing to collide with: the motion goes on unopposed.
                    None => Ok(wanted),
                }
            });
        match result {
            Ok(Ok(motion)) => Vector3::new(motion.x, motion.y, motion.z),
            Ok(Err(error)) => {
                report_box_mover_error(error, "get_motion");
                Vector3::ZERO
            }
            Err(error) => {
                report_terrain_query_error(error, "get_motion");
                Vector3::ZERO
            }
        }
    }

    /// Whether the world-space box `aabb` overlaps any voxel collision box.
    /// Boxes that merely touch do not overlap: floating-point error can make
    /// a box resting exactly on the ground count as touching it, so shrink
    /// it a little if that is unwanted.
    #[func]
    fn intersects(&self, aabb: Aabb, terrain: Option<Gd<Object>>) -> bool {
        if !is_finite_vector(aabb.position) || !is_finite_vector(aabb.size) {
            godot_error!("VoxelBoxMover.intersects: the box must be finite");
            return false;
        }
        let core_box = voxel_core::meshers::blocky::Aabb::new(
            crate::voxel_tool::to_core_vec3(aabb.position),
            crate::voxel_tool::to_core_vec3(aabb.position + aabb.size),
        );
        let Some(terrain) = terrain.filter(|terrain| terrain.is_instance_valid()) else {
            godot_error!("VoxelBoxMover.intersects: the terrain is missing");
            return false;
        };
        let Ok(node) = terrain.try_cast::<Node>() else {
            godot_error!("VoxelBoxMover.intersects: the terrain must be a node");
            return false;
        };
        match crate::voxel_tool::with_terrain_query(&node, |access, collision, to_world| {
            match box_mover_source(&collision) {
                Some(source) => self.mover.intersects(core_box, access, source, to_world),
                None => Ok(false),
            }
        }) {
            Ok(Ok(hit)) => hit,
            Ok(Err(error)) => {
                report_box_mover_error(error, "intersects");
                false
            }
            Err(error) => {
                report_terrain_query_error(error, "intersects");
                false
            }
        }
    }
}

// ---------------------------------------------------------------------------
// VoxelAStarGrid3DGD — RefCounted for 3D pathfinding
// ---------------------------------------------------------------------------

/// How long one frame may spend on a search started with `find_path_async`.
const ASYNC_SEARCH_SLICE: std::time::Duration = std::time::Duration::from_millis(4);

/// A* pathfinding for agents walking on blocky terrain. Wraps
/// [`voxel_core::terrain::VoxelAStarGrid3D`]: voxels whose Type channel is
/// non-zero are solid. Agents are 2 voxels tall and 1 wide, climb 1 voxel and
/// step down up to 3. Positions are in voxels.
///
/// `find_path_async` spreads the search over frames of the main thread rather
/// than using a separate thread, so the terrain is only read by the thread
/// that owns it. The result is the same.
#[derive(GodotClass)]
#[class(base = RefCounted, tool, rename = VoxelAStarGrid3D)]
pub struct VoxelAStarGrid3DGD {
    base: Base<RefCounted>,
    /// The terrain searched, once `set_terrain` was called.
    pathfinder: Option<voxel_core::terrain::VoxelAStarGrid3D>,
    /// Maximum search area in voxels.
    region: Aabb,
    /// Whether a search started with `find_path_async` is not finished.
    running_async: bool,
    /// The `process_frame` signal the next slice is queued on, and the
    /// one-shot callback queued on it.
    poll: Option<(Signal, Callable)>,
}

#[godot_api]
impl IRefCounted for VoxelAStarGrid3DGD {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            pathfinder: None,
            // Upstream's default region is empty; a 50³ box is already
            // expensive, so pick a moderate one that works out of the box.
            region: Aabb::new(Vector3::ZERO, Vector3::new(50.0, 50.0, 50.0)),
            running_async: false,
            poll: None,
        }
    }
}

impl Drop for VoxelAStarGrid3DGD {
    fn drop(&mut self) {
        let Some((signal, callable)) = self.poll.take() else {
            return;
        };
        // The queued callback would otherwise run once against a freed object.
        // Contain a panic here: one escaping `Drop` aborts the process.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if let Some(mut object) = signal.object() {
                let name = signal.name();
                if object.is_connected(&name, &callable) {
                    object.disconnect(&name, &callable);
                }
            }
        }));
    }
}

/// The integer voxel box an AABB covers, rounded outwards.
fn astar_region(box_: Aabb) -> voxel_core::math::Box3i {
    let min = box_.position;
    let max = box_.position + box_.size;
    voxel_core::math::Box3i::from_min_max(
        voxel_core::math::Vector3i::new(
            min.x.floor() as i32,
            min.y.floor() as i32,
            min.z.floor() as i32,
        ),
        voxel_core::math::Vector3i::new(
            max.x.ceil() as i32,
            max.y.ceil() as i32,
            max.z.ceil() as i32,
        ),
    )
}

fn astar_path(path: &[voxel_core::math::Vector3i]) -> Array<Vector3i> {
    let mut array = Array::new();
    for position in path {
        array.push(Vector3i::new(position.x, position.y, position.z));
    }
    array
}

#[godot_api]
impl VoxelAStarGrid3DGD {
    /// Emitted when a search started with `find_path_async` is complete.
    /// `path` is empty when there is none.
    #[signal]
    fn async_search_completed(path: Array<Vector3i>);

    /// The terrain searches read. It must be in the scene tree and ready.
    #[func]
    fn set_terrain(&mut self, terrain: Gd<crate::terrain::VoxelTerrain>) {
        if self.running_async {
            godot_error!("VoxelAStarGrid3D.set_terrain: a search is running, wait for `async_search_completed`");
            return;
        }
        let data = {
            let node = terrain.bind();
            match node.core() {
                Some(core) => core.data(),
                None => {
                    godot_error!("VoxelAStarGrid3D.set_terrain: the terrain is not in the scene tree or not ready");
                    return;
                }
            }
        };
        let mut pathfinder = voxel_core::terrain::VoxelAStarGrid3D::new(
            data,
            voxel_core::storage::ChannelId::Type.index(),
        );
        pathfinder.set_region(astar_region(self.region));
        self.pathfinder = Some(pathfinder);
    }

    /// The largest volume searched, in voxels. Endpoints outside it find no
    /// path. Searches get more expensive with the cube of its size.
    #[func]
    fn set_region(&mut self, box_: Aabb) {
        if box_.size.x < 0.0 || box_.size.y < 0.0 || box_.size.z < 0.0 {
            godot_error!("VoxelAStarGrid3D.set_region: size must be non-negative");
            return;
        }
        let region = astar_region(box_);
        if !voxel_core::terrain::region_is_searchable(region) {
            godot_error!(
                "VoxelAStarGrid3D.set_region: the region takes at most {} voxels within {} voxels of the origin",
                voxel_core::terrain::MAX_REGION_CELLS,
                voxel_core::terrain::MAX_REGION_COORDINATE
            );
            return;
        }
        self.region = box_;
        if let Some(pathfinder) = self.pathfinder.as_mut() {
            pathfinder.set_region(region);
        }
    }

    /// The largest volume searched, in voxels.
    #[func]
    fn get_region(&self) -> Aabb {
        self.region
    }

    /// Positions to walk through to get from `from_position` to
    /// `to_position`: the first step after the start, up to the destination.
    /// Both endpoints should be air voxels with room for the agent. Returns an
    /// empty array when there is no path, or when an endpoint is outside the
    /// region or the terrain was not set.
    #[func]
    fn find_path(&mut self, from_position: Vector3i, to_position: Vector3i) -> Array<Vector3i> {
        if self.running_async {
            godot_error!("VoxelAStarGrid3D.find_path: a search is running, wait for `async_search_completed`");
            return Array::new();
        }
        let Some(mut pathfinder) = self.pathfinder.take() else {
            godot_error!("VoxelAStarGrid3D.find_path: no terrain to search, use `set_terrain()`");
            return Array::new();
        };
        let result = astar_find(&mut pathfinder, from_position, to_position);
        self.pathfinder = Some(pathfinder);
        result
    }

    /// Same as `find_path`, spread over frames so the game keeps running. The
    /// result is emitted as `async_search_completed`. Only one such search
    /// can run at a time; see `is_running_async`.
    #[func]
    fn find_path_async(&mut self, from_position: Vector3i, to_position: Vector3i) {
        if self.running_async {
            godot_error!(
                "VoxelAStarGrid3D.find_path_async: a search is already running, wait for `async_search_completed`"
            );
            return;
        }
        let Some(mut pathfinder) = self.pathfinder.take() else {
            godot_error!(
                "VoxelAStarGrid3D.find_path_async: no terrain to search, use `set_terrain()`"
            );
            return;
        };
        let (from, to) = (
            voxel_core::math::Vector3i::new(from_position.x, from_position.y, from_position.z),
            voxel_core::math::Vector3i::new(to_position.x, to_position.y, to_position.z),
        );
        if let Err(error) = pathfinder.start(from, to) {
            astar_report(error);
            let path = Array::new();
            self.pathfinder = Some(pathfinder);
            self.signals().async_search_completed().emit(&path);
            return;
        }
        self.pathfinder = Some(pathfinder);
        self.running_async = true;
        if !self.schedule_slice() {
            // No frame loop to queue on: finish right away.
            self._poll_async_search();
        }
    }

    /// Whether a search started with `find_path_async` is still running.
    #[func]
    fn is_running_async(&self) -> bool {
        self.running_async
    }

    /// Voxels the last search looked at. Empty until one ran.
    #[func]
    fn debug_get_visited_positions(&self) -> Array<Vector3i> {
        match self.pathfinder.as_ref() {
            Some(pathfinder) => {
                astar_path(&pathfinder.debug_visited_positions().collect::<Vec<_>>())
            }
            None => Array::new(),
        }
    }

    /// Runs one slice of the asynchronous search. Connected to the main
    /// scene tree's `process_frame` until the search is done.
    #[func]
    fn _poll_async_search(&mut self) {
        self.poll = None;
        let started = std::time::Instant::now();
        let mut running = false;
        if let Some(pathfinder) = self.pathfinder.as_mut() {
            loop {
                running = pathfinder.step();
                if !running || started.elapsed() >= ASYNC_SEARCH_SLICE {
                    break;
                }
            }
        }
        if running && self.schedule_slice() {
            return;
        }
        let path = match self.pathfinder.as_ref() {
            Some(pathfinder) => astar_path(pathfinder.path()),
            None => Array::new(),
        };
        self.running_async = false;
        self.signals().async_search_completed().emit(&path);
    }

    /// Queues the next slice on the next frame of the main scene tree.
    /// Returns `false` when there is none.
    fn schedule_slice(&mut self) -> bool {
        let Some(tree) = godot::classes::Engine::singleton()
            .get_main_loop()
            .and_then(|main_loop| main_loop.try_cast::<SceneTree>().ok())
        else {
            godot_warn!("VoxelAStarGrid3D.find_path_async: no scene tree to spread the search over, finishing it now");
            return false;
        };
        let callable = Callable::from_object_method(&self.to_gd(), "_poll_async_search");
        let frame = tree.signals().process_frame().to_untyped();
        if frame.connect_flags(&callable, godot::classes::object::ConnectFlags::ONE_SHOT)
            != godot::global::Error::OK
        {
            godot_warn!(
                "VoxelAStarGrid3D.find_path_async: could not queue the search, finishing it now"
            );
            return false;
        }
        self.poll = Some((frame, callable));
        true
    }
}

/// Run a search to completion and turn it into a typed array, reporting why
/// one could not start.
fn astar_find(
    pathfinder: &mut voxel_core::terrain::VoxelAStarGrid3D,
    from: Vector3i,
    to: Vector3i,
) -> Array<Vector3i> {
    let (from, to) = (
        voxel_core::math::Vector3i::new(from.x, from.y, from.z),
        voxel_core::math::Vector3i::new(to.x, to.y, to.z),
    );
    match pathfinder.find_path(from, to) {
        Ok(path) => astar_path(&path),
        Err(error) => {
            astar_report(error);
            Array::new()
        }
    }
}

fn astar_report(error: voxel_core::terrain::SearchError) {
    match error {
        voxel_core::terrain::SearchError::InvalidRegion => {
            godot_error!("VoxelAStarGrid3D: the region has a negative size");
        }
        voxel_core::terrain::SearchError::EndpointOutsideRegion => {
            godot_warn!(
                "VoxelAStarGrid3D: an endpoint is outside the region, no path will be found"
            );
        }
    }
}
