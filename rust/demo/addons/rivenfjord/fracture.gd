@tool
extends Node3D
## A static destructible actor. Assign source_mesh in the Inspector, or add
## the actor to the tree and call setup() once. All public distances are metres.

const Compute = preload("fracture_compute.gd")
const Template = preload("fracture_template.gd")
const Debris = preload("debris.gd")
const Tiles = preload("fracture_tiles.gd")
const Effects = preload("fracture_effects.gd")
const MAX_STROKES := 128
## Where an actor processing order puts the colliders a stroke deferred:
## after the strokes of the frame, which come first.
const COLLIDING_PRIORITY := 1 << 30

## COLLIDING: the stroke is published, and the colliders it deferred are still being built.
enum Phase { COLD, PREPARING, READY, MESHING, APPLYING, COLLIDING, GROUND, HELD }
enum Activation { FIRST_HIT, EAGER, MANUAL }

signal prepared
signal scheduled
signal changed
signal failed(reason: String)
signal fragments_ready(parts: Array)

@export var source_mesh: MeshInstance3D
## Select the shapes belonging to this mesh on a shared StaticBody3D.
@export var source_shapes: Array[CollisionShape3D]
@export_flags_3d_physics var layer := 8
@export_enum("Smooth", "Cubes") var mode := 0
@export_enum("First hit", "Eager", "Manual") var activation := 0
@export_range(0.00001, 100000.0, 0.00001, "exp", "suffix:m") var pitch := 0.25
@export_range(0, 32) var margin := 0
@export var adaptive := true
@export var threaded := true
@export var prepared_resource: Template
## Optional for editor and loading-time bakes. First hits stay asynchronous on the CPU.
@export var compute_bake := false
@export_tool_button("Bake source grid", "Mesh") var bake = _editor_bake

@export_group("Structure")
## Face mask -X=1, +X=2, -Y=4, +Y=8, -Z=16, +Z=32. -1 disables splitting.
@export_range(-1, 63) var support_faces := 4
@export var anchors: Array[AABB]
## Gives the joints the piece rests on, as boxes in local space. While there is
## one, it replaces `support_faces` and `anchors`: a part that touches none of
## the joints falls, also from the bottom of the piece.
var seat_source: Callable
@export_range(0, 128) var max_fragments := 12
## Maximum physical pieces from a direct collide(). The cut keeps all its mass.
## Extra detail uses the local chip emitter. Structural releases stay separate.
@export_range(1, 16) var direct_piece_limit := 16
@export_range(1, 65536) var min_samples := 8

## Zero follows material_id. Pin a substrate when material_id is a brush selection.
@export_enum("From finish:0", "Stone:1", "Wood:2", "Brick:3", "Concrete:4", "Metal:5", "Glass:6", "Charred wood:7")
var structural_material := 0
## Optional live terrain for foundation contact. Keep a weak reference so
## a detached actor cannot extend the terrain lifetime.
var ground: WeakRef

## When set, the actor installs fragments itself. Do not also call spawn()
## from fragments_ready. Use a stable source ID for save and restore.
@export var debris_pool: Debris
@export var debris_source_id := ""

@export_group("Finish")
@export_enum("Stone:1", "Wood:2", "Brick:3", "Concrete:4", "Metal:5", "Glass:6", "Charred wood:7") var material_id := 1
@export var interior_material: Material
## Optional overrides in the order Stone, Wood, Brick, Concrete, Metal, Glass, Charred wood.
@export var build_materials: Array[Material]

## What the actors publishing in one frame aim to spend together on it. Each
## takes at least its own apply_budget_us, so a cut alone is published in
## the frame its mesh arrives, and a collapse keeps every frame short. What
## a stroke spends comes off the share of every other publisher of the
## frame. A scheduler bounds the whole: the district stops after one frame
## budget.
static var frame_budget_us := 6000
## What a stroke leaves of a frame beside the work the frame already did,
## where a cap or a display rate says how long a frame is: the nodes that
## process after it, the hand-over to the renderer and the pacing.
static var frame_margin_us := 2500
## Actors between the start and the end of a publication.
static var _publishing := 0
## The frame the strokes last took time in and what they took in it, and
## the budget of the frame before that was found out.
static var _taken_frame := -1
static var _taken_us := 0
static var _budget_frame := -1
static var _budget_us := 0
## When the current and the last frame began on the main thread, and which
## frame was noted last; how much the last frame with a stroke ran past its
## length; whether the physics tick of the frame was noted already, and
## whether the class follows the frames of the scene tree.
static var _frame_began := 0
static var _last_began := 0
static var _noted_frame := -1
static var _ran_over_us := 0
static var _ticked := false
static var _following := false

@export_group("Frame budgets")
## Soft budget of one publication step. A tile of a collapse finishes its
## geometry and collision together; a stroke shows a tile at once and builds
## its collider in the time the frame has left and in the steps after. Actors
## that publish in the same frame share frame_budget_us in addition, so one
## alone may spend all of it.
@export_range(1, 50000, 1, "suffix:us") var apply_budget_us := 1400
## Tiles at most that one publication step installs. A stroke is held by its
## budgets instead, so a cut on a large object does not wait a step per few tiles.
@export_range(1, 128) var tiles_per_frame := 8
@export_range(0, 10000, 1, "suffix:us") var effect_budget_us := 400
@export_range(0, 64) var dust_count := 9
@export_range(0, 64) var chip_count := 12
## Sample nearby interior faces. Distant hits emit at most six local chips.
@export var surface_chips := false
@export_range(0, 32) var max_emitters := 6

## An external scheduler can share one main-thread budget across many actors.
var managed := false
## A district can hold completed edits until all affected actors are ready.
## It owns the final collision swap, rollback and notification order.
var coordinated := false
var _input_field
var _held_pose := Transform3D.IDENTITY
var _prepared_delta := ""
var _notification_parts := []
var _notification_pool: Debris
var _committing := false
var volume
var initial_solid_count := -1
var _phase := Phase.COLD
var _source_scale := Vector3.ONE
## Optional snapshot of this static mesh and its exact scaled vertices.
var preparation_source: Callable
var _slots: Array[Material] = []
var _tiles: Tiles
var _pending: Array[Array] = []
# Zero preserves the original unseeded impact and axial load API.
var pattern_seed := 0
var _impact := {}
var _parts: Array = []
var _batch: Debris.Batch
var _publisher: Debris
var _with_pool := false
var _saved := PackedByteArray()
var _rollback
# The edited field before detachment. Re-use it if the terrain changes
# while the worker is running or while hidden tiles wait for publication.
var _ground_input
var _ground_faces := 0
var _ground_frame := -1
var _ground_deadline := 0
var _ground_transform := Transform3D.IDENTITY
var _visible_grid := false
var _encoded := ""
var _resume := {}
var _dying := false
var _redraw := false
var _pumping := false
var _release_once := false
var _counted := false
var _eager := false
var _stroke_prepares := false
var _release_generation := 0
# What keeps its place in the release under way, instead of the joints.
var _hold: Array[AABB] = []
var last_generation := 0
var _last_error := ""
var _bursts: Array[Array] = []
var _particles: Node3D
var _stats := {"prepare_us": 0, "mesh_us": 0, "cache_hit": false, "collider_us": 0,
	"apply_us": 0, "tiles": 0, "effects_us": 0, "prepared_resource": false,
	"impact_pieces": 0, "impact_samples": 0}


func _ready() -> void:
	set_process(false)
	if Engine.is_editor_hint() or not source_mesh or _tiles:
		return
	if _resume.is_empty():
		setup(source_mesh)
	else:
		# Back in the tree: what the actor took comes back with it.
		var saved := _resume
		_resume = {}
		setup(source_mesh, saved)


func _exit_tree() -> void:
	# A freed actor keeps nothing. One that leaves the tree takes a snapshot
	# of its edits along, and readies itself again when it returns.
	if not _dying and source_mesh and not Engine.is_editor_hint():
		if _visible_grid and volume:
			_resume = {"delta": _encoded, "mode": volume.get_mode(),
				"baked_scale": [_source_scale.x, _source_scale.y, _source_scale.z]}
		request_ready()
	_release()


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		_dying = true


func _cancel_batch() -> void:
	if _batch and is_instance_valid(_publisher):
		_publisher.cancel(_batch)
	_batch = null
	_publisher = null
	_with_pool = false
	_impact.clear()
	_parts = []


func _release() -> void:
	_input_field = null
	_prepared_delta = ""
	_notification_parts = []
	_notification_pool = null
	_committing = false
	_ground_input = null
	_count_publication(false)
	_cancel_batch()
	if _tiles:
		_tiles.release()
	_tiles = null
	_slots.clear()
	_pending.clear()
	_bursts.clear()
	_saved.clear()
	_visible_grid = false
	_redraw = false
	_eager = false
	process_priority = 0
	_rollback = null
	volume = null
	initial_solid_count = -1
	if is_instance_valid(_particles):
		_particles.queue_free()
		_particles = null
	_phase = Phase.COLD


func _error(reason: String) -> bool:
	_last_error = reason
	failed.emit(reason)
	return false


func setup(source: MeshInstance3D, saved: Dictionary = {}) -> bool:
	if _tiles or not is_inside_tree() or not is_instance_valid(source) or not source.is_inside_tree() \
			or not source.mesh or is_ancestor_of(source) or layer < 0 or layer > 0xffffffff:
		return _error("Expected a live static source outside the actor and a valid layer")
	if not ClassDB.class_exists("RivenVolume") or not ClassDB.class_has_method("RivenVolume", "rebuild_overload") \
			or not ClassDB.class_has_method("RivenVolume", "section_stress") \
			or not ClassDB.class_has_method("RivenVolume", "material_at") \
			or not ClassDB.class_has_method("RivenVolume", "poll_wait") \
			or (coordinated and not ClassDB.class_has_method("RivenVolume", "stage_publication")):
		return _error("Install matching RivenVolume and Rivenfjord add-on versions")
	var pose_scale := Compute.scale_of(source.global_transform)
	if pose_scale == Vector3.ZERO:
		return _error("The source transform is singular or sheared")
	_source_scale = pose_scale
	_follow_frames()
	_saved.clear()
	if not saved.is_empty():
		var encoded: Variant = saved.get("delta")
		if not encoded is String or encoded.is_empty() or encoded.length() > 64 * 1024 * 1024:
			return _error("Invalid destruction snapshot")
		_saved = Marshalls.base64_to_raw(encoded)
		if _saved.is_empty() or saved.get("mode", mode) not in [0, 1, 0.0, 1.0]:
			return _error("Invalid delta or mesh mode")
		if saved.has("baked_scale"):
			var values: Variant = saved.baked_scale
			if not values is Array or values.size() != 3:
				return _error("Invalid saved scale")
			for value in values:
				if not (value is int or value is float):
					return _error("Invalid saved scale")
			var baked := Vector3(values[0], values[1], values[2])
			if not Compute.matches_scale(pose_scale, baked):
				return _error("Source scale does not match the saved edits")
			_source_scale = baked
		mode = int(saved.get("mode", mode))
	top_level = true
	global_transform = source.global_transform * Transform3D(Basis.from_scale(Vector3.ONE / pose_scale), Vector3.ZERO)
	var tiles := Tiles.new()
	var reason := tiles.attach(self, source, _source_scale, layer, source_shapes)
	if not reason.is_empty():
		return _error(reason)
	_tiles = tiles
	source_mesh = source
	for i in source.mesh.get_surface_count():
		_slots.append(source.get_active_material(i))
	if activation == Activation.EAGER or not _saved.is_empty():
		if not prepare():
			_release()
			return false
	return true


func material_count() -> int:
	return _slots.size()


func material_for(slot: int) -> Material:
	if slot >= 0:
		return _slots[slot] if slot < _slots.size() else null
	if slot == -1 and interior_material:
		return interior_material
	var id := substrate() if slot == -1 else -slot - 1
	if id < 1 or id > 7:
		return null
	if id <= build_materials.size() and build_materials[id - 1]:
		return build_materials[id - 1]
	return Effects.finish(id)


func stats() -> Dictionary:
	return _stats.duplicate()


func is_busy() -> bool:
	return _committing or _phase in [Phase.PREPARING, Phase.MESHING, Phase.APPLYING, Phase.COLLIDING, Phase.GROUND, Phase.HELD] \
		or not _pending.is_empty() or _redraw


func solid_count() -> int:
	if not volume or _phase == Phase.PREPARING:
		return -1
	return volume.solid_count()


func snapshot() -> Dictionary:
	if not _visible_grid or is_busy():
		return {}
	return {"delta": _encoded, "mode": volume.get_mode(),
		"baked_scale": [_source_scale.x, _source_scale.y, _source_scale.z]}


func bake_resource(source: MeshInstance3D) -> Template:
	if not is_instance_valid(source) or not source.mesh or not source.is_inside_tree() \
			or not ClassDB.class_exists("RivenVolume"):
		_error("Baking requires RivenVolume and a live mesh source")
		return null
	if compute_bake:
		var device := Compute.new()
		var result := device.bake_resource(source, pitch, margin, adaptive)
		device.close()
		if not result:
			_error(device.stats().reason)
		return result
	var size := Compute.scale_of(source.global_transform)
	var baker = ClassDB.instantiate("RivenVolume")
	if size == Vector3.ZERO or not baker.prepare(source.mesh, size, pitch, margin, adaptive, false) or baker.poll() != 1:
		_error("Could not bake mesh. " + baker.error_message())
		return null
	var resource := Template.new()
	resource.data = baker.prepared_data()
	if resource.data.is_empty():
		_error(baker.error_message())
		return null
	resource.pitch = pitch
	resource.margin = margin
	resource.adaptive = adaptive
	resource.baked_scale = size
	return resource


func _editor_bake() -> void:
	var resource := bake_resource(source_mesh)
	if not resource:
		push_error(_last_error)
		return
	prepared_resource = resource
	notify_property_list_changed()
	if Engine.is_editor_hint() and Engine.has_singleton("EditorInterface"):
		Engine.get_singleton("EditorInterface").mark_scene_as_unsaved()


func prepare() -> bool:
	var for_stroke := _stroke_prepares
	_stroke_prepares = false
	if not _tiles or not is_instance_valid(source_mesh) or not source_mesh.mesh:
		return _abort("Call setup with a static mesh first")
	if _phase != Phase.COLD:
		return true
	var cached := prepared_resource
	if cached and (cached.pitch != pitch or cached.margin != margin or cached.adaptive != adaptive):
		cached = null
	if cached and cached.baked_scale != Vector3.ZERO:
		if not Compute.matches_scale(_source_scale, cached.baked_scale):
			return _abort("Source scale does not match the prepared template")
		# Native mesh fingerprints include the exact scaled vertex bits.
		# Rebuild from the saved scale if this bake used another rounding.
		if not _saved.is_empty() and _source_scale != cached.baked_scale:
			cached = null
		else:
			_source_scale = cached.baked_scale
	var snapshot = null
	if not cached and preparation_source.is_valid():
		snapshot = preparation_source.call(source_mesh.mesh, _source_scale)
	if snapshot and snapshot.has_method("fork_preparation"):
		volume = snapshot.fork_preparation(pitch, margin, adaptive, threaded)
		if not volume:
			return _abort("Could not start preparation from the structural mesh")
	else:
		volume = ClassDB.instantiate("RivenVolume")
		if not cached and not volume.prepare(source_mesh.mesh, _source_scale, pitch, margin, adaptive, threaded):
			return _abort(volume.error_message())
	if cached:
		if not volume.load_prepared(source_mesh.mesh, _source_scale, cached.data):
			return _abort(volume.error_message())
		_stats.prepared_resource = true
	_phase = Phase.PREPARING
	if for_stroke:
		# The stroke is served first from here on, and waits for this job
		# where the frame has time to spare: a template from the cache is
		# read in about two milliseconds.
		_eager = true
	return _advance()


func sculpt(world_hit: Vector3, normal: Vector3, radius: float, add: bool) -> bool:
	if not normal.is_normalized():
		return false
	var step := pitch
	if volume and _phase == Phase.READY:
		step = volume.actual_pitch()
	var offset := normal * minf(step * 0.5, radius * 0.5)
	return stroke(1 if add else 0, world_hit + (offset if add else -offset), Vector3.ONE * radius)


## Operations: cut, build, restore, heat, water, burn char. Shapes: sphere, box, capsule, mesh stamp.
## Box half-extents and stamp scales follow the actor axes.
func stroke(operation: int, world_point: Vector3, extent: Vector3, shape: int = 0,
		world_end: Vector3 = Vector3.ZERO, stamp: Mesh = null) -> bool:
	if not _impact.is_empty() or not _tiles or operation not in [0, 1, 2, 3, 4, 5] or shape not in [0, 1, 2, 3] \
			or not world_point.is_finite() or not world_end.is_finite() or not extent.is_finite() \
			or extent.x <= 0 or (shape in [1, 3] and (extent.y <= 0 or extent.z <= 0)) \
			or (shape == 3 and not stamp) or material_id < 1 or material_id > 7:
		return false
	if _phase == Phase.COLD and activation == Activation.MANUAL:
		return _error("Manual activation requires prepare() before editing")
	if _pending.size() >= MAX_STROKES:
		return _error("Stroke queue is full")
	var material := substrate() if operation in [3, 4, 5] else material_id
	_pending.append([operation, shape, to_local(world_point), extent, to_local(world_end), material, stamp])
	if held():
		return _reopen()
	if _phase == Phase.COLD:
		_stroke_prepares = true
		return prepare()
	# A stroke whose colliders are still being built takes the next request at once.
	return _advance() if _phase in [Phase.READY, Phase.COLLIDING] else true


## A stroke is in flight, or the colliders it deferred are being built: a
## scheduler that asks this serves the actor before the rest of its queue,
## and asks is_colliding() to serve a stroke made in the meantime first.
func is_eager() -> bool:
	return _eager


## The stroke is published, and the colliders it deferred are still being
## built.
func is_colliding() -> bool:
	return _phase == Phase.COLLIDING


func substrate() -> int:
	return structural_material if structural_material else material_id


## Use the incoming speed along the surface normal in m/s. Pass a unit
## vector into the solid. A sub-threshold hit does not start voxelization.
func collide(point: Vector3, inward: Vector3, mass_kg: float, closing_speed: float,
		radius_limit: float, piece_limit: int = 8, generation: int = 0) -> bool:
	if not _tiles or is_busy() or not inward.is_normalized() or piece_limit < 1 \
			or generation < 0 or generation > 4 or not is_instance_valid(debris_pool):
		return false
	var material := substrate()
	if volume and volume.is_ready():
		material = volume.material_at(to_local(point + inward * volume.actual_pitch() * 0.25), material)
	var hit: Dictionary = ClassDB.class_call_static("RivenVolume", "impact_response",
		material, mass_kg, closing_speed, radius_limit)
	if hit.is_empty():
		return false
	var requested := mini(hit.pieces, mini(piece_limit, debris_pool.available_count(self)))
	var pieces := mini(requested, clampi(direct_piece_limit, 1, 16)) if generation == 0 else requested
	return _strike(point, point + inward * hit.depth, hit.radius, pieces, inward * hit.momentum,
		generation, hit.energy_j, requested - pieces)


## Standing supports are evaluated along local -Y. Supply the mass carried
## from other actors in kg, excluding this volume's own weight.
func load_ratio(carried_kg: float = 0.0) -> float:
	if is_busy() or not volume or not is_instance_valid(debris_pool):
		return 0.0
	return volume.load_ratio(substrate(), debris_pool.density_for(debris_source_id), carried_kg)


func crush_overload(carried_kg: float = 0.0, generation: int = 0, load_point: Variant = null) -> bool:
	if not _visible_grid or is_busy() or not is_instance_valid(debris_pool) or support_faces < 0 \
			or max_fragments < 1 or debris_pool.available_count(self) == 0 or not is_finite(carried_kg) or carried_kg < 0:
		return false
	if load_point != null and (not load_point is Vector3 or not load_point.is_finite()):
		return false
	_impact = {"carried_kg": carried_kg, "material": substrate(), "generation": clampi(generation, 0, 4),
		"point_local": load_point if load_point != null else Vector3.ZERO, "seed": pattern_seed if load_point != null else 0}
	_redraw = true
	return _advance()


## Split and transfer the struck material, then release unsupported islands.
## Momentum is a world-space impulse in kg m/s. A zero impulse leaves the
## pieces to gravity. The pool must have room for the entire handoff.
func impact(world_point: Vector3, world_end: Vector3, radius: float, pieces: int,
		momentum: Vector3 = Vector3.ZERO) -> bool:
	return _strike(world_point, world_end, radius, pieces, momentum, 0)


func _strike(world_point: Vector3, world_end: Vector3, radius: float, pieces: int,
		momentum: Vector3, generation: int, energy_j: float = INF, detail: int = 0) -> bool:
	if not _tiles or is_busy() or not is_instance_valid(debris_pool) or not debris_pool.is_inside_tree() \
			or debris_pool.available_count(self) == 0 or pieces < 1 or pieces > 16 \
			or material_id < 1 or material_id > 7 or substrate() < 1 or substrate() > 7 \
			or not world_point.is_finite() or not world_end.is_finite() or not momentum.is_finite() \
			or not is_finite(momentum.length()) or not is_finite(radius) or radius <= 0.0:
		return false
	if _phase == Phase.COLD and activation == Activation.MANUAL:
		return _error("Manual activation requires prepare() before editing")
	_impact = {"point": world_point, "end": world_end, "radius": radius,
		"pieces": pieces, "detail": detail, "momentum": momentum, "material": substrate(),
		"generation": generation, "energy_j": energy_j}
	_redraw = true
	if _phase == Phase.COLD:
		_stroke_prepares = true
		return prepare()
	return _advance()


func switch_mode(new_mode: int) -> bool:
	if new_mode not in [0, 1]:
		return false
	mode = new_mode
	if _phase == Phase.READY and volume.get_mode() != mode:
		_redraw = _visible_grid or _redraw
		return _advance()
	return true


func _abort(reason: String, notify := true) -> bool:
	_input_field = null
	_prepared_delta = ""
	_ground_input = null
	_count_publication(false)
	_stats.impact_pieces = 0
	_stats.impact_samples = 0
	_cancel_batch()
	if _tiles:
		_tiles.discard()
		# The tiles a publication left stay as they are shown. Their deferred
		# colliders are built now: no step follows that would build them.
		_tiles.build_collision(0, true)
	_release_once = false
	_release_generation = 0
	_hold = []
	_pending.clear()
	_bursts.clear()
	_redraw = false
	_eager = false
	process_priority = 0
	set_process(false)
	if _rollback:
		volume = _rollback
		_rollback = null
		mode = volume.get_mode()
		_phase = Phase.READY
	elif not _visible_grid:
		volume = null
		_phase = Phase.COLD
	else:
		_phase = Phase.READY
	return _error(reason) if notify else false


func cancel_contact(pool: Debris) -> void:
	if _publisher == pool and _impact.get("generation", 0) > 0 and _impact.has("point"):
		_abort("Contact cancelled by the debris pool")


func recheck_ground() -> bool:
	if is_busy() or not ground or not _tiles:
		return false
	_redraw = true
	return prepare() if _phase == Phase.COLD else _advance()


func release_supports(generation: int = 0) -> bool:
	if is_busy() or not _tiles:
		return false
	_release_once = true
	_release_generation = clampi(generation, 0, 4)
	_redraw = true
	if _phase == Phase.COLD:
		return prepare()
	return _advance()


## Look for parts that lost what held them since the last rebuild, though the
## piece itself was not touched. With `hold` only the parts in these boxes stay,
## also where another one still has a joint.
func release_loose(generation: int = 0, hold: Array[AABB] = []) -> bool:
	if is_busy() or not _tiles or max_fragments < 1:
		return false
	_hold = hold
	_release_generation = clampi(generation, 0, 4)
	_redraw = true
	return prepare() if _phase == Phase.COLD else _advance()


func advance_work(collect_only := false) -> void:
	if managed and is_busy():
		_advance(collect_only)


func _process(_delta: float) -> void:
	_advance()


func _advance(collect_only := false) -> bool:
	if _pumping or _committing:
		return true
	_pumping = true
	# Keep the selected destination through preparation, meshing and upload,
	# and from a stroke made while the colliders of the stroke before are
	# still built. A freed pool must never silently turn a job into
	# signal-only delivery.
	if not _with_pool and is_instance_valid(debris_pool) \
			and (_phase in [Phase.PREPARING, Phase.READY] or (_phase == Phase.COLLIDING and not _pending.is_empty())):
		_publisher = debris_pool
		_with_pool = true
	var ok := _step(collect_only)
	if not is_busy():
		_publisher = null
		_with_pool = false
	_pumping = false
	set_process(not managed and is_busy())
	if managed and is_busy():
		scheduled.emit()
	return ok


func _step(collect_only := false) -> bool:
	var restoring := false
	if not is_instance_valid(source_mesh):
		return _abort("Source mesh was freed")
	if _phase == Phase.GROUND:
		return _sample_ground()
	if _phase == Phase.PREPARING or _phase == Phase.MESHING:
		var result: int = _await(_job_wait_us())
		if result < 0:
			if _ground_input and _ground_status() < 0:
				return _retry_ground()
			return _abort(volume.error_message())
		if result == 0:
			return true
		_stats.merge(volume.stats(), true)
		if _phase == Phase.PREPARING:
			_phase = Phase.READY
			initial_solid_count = volume.solid_count()
			if not _saved.is_empty():
				restoring = true
				if not volume.restore_delta(_saved):
					return _abort(volume.error_message())
				_saved.clear()
				_redraw = true
			prepared.emit()
		else:
			if not _stage():
				return false
			# During a burst let the district inspect every finished field
			# before the first tile upload can exhaust this frame's budget.
			if _phase != Phase.APPLYING or (collect_only and _input_field):
				return true
	if _phase == Phase.APPLYING:
		return _apply()
	if _phase == Phase.COLLIDING and _build_colliders():
		return true
	if _phase != Phase.READY:
		return true
	if _visible_grid and not _rollback and (_redraw or not _pending.is_empty() or volume.get_mode() != mode):
		_rollback = volume.fork_edit()
		if not _rollback:
			return _abort(volume.error_message())
	if volume.get_mode() != mode:
		if not volume.set_mode(mode):
			return _abort(volume.error_message())
		_redraw = _visible_grid or _redraw
	if not _pending.is_empty():
		# A stroke submitted while a dependent was baking supersedes
		# the provisional release. Preview the edited support again.
		_release_once = false
		_release_generation = 0
		_hold = []
	for request in _pending:
		restoring = false
		var count: int = volume.callv("edit", request)
		_stats.field_at_us = Time.get_ticks_usec()
		if count < 0:
			return _abort(volume.error_message())
		if count > 0:
			_redraw = true
			_eager = true
			if request[0] == 0 and _bursts.size() < max_emitters:
				_bursts.append([to_global(request[2]), substrate(), request[3].x, Vector3.UP, 0.0, 0, null])
	_pending.clear()
	if _redraw:
		if not _visible_grid:
			volume.invalidate_all()
		var faces := 0 if _release_once or not _holds().is_empty() else support_faces
		if restoring and _impact.is_empty() and not _release_once:
			# The saved bodies already own the detached material.
			faces = -1
		if ground and faces >= 0 and max_fragments > 0:
			_ground_input = volume.fork_edit()
			if not _ground_input:
				return _abort(volume.error_message())
			_ground_faces = faces
			_ground_frame = Engine.get_process_frames()
			_ground_deadline = Time.get_ticks_msec() + 10000
			_phase = Phase.GROUND
			return _sample_ground()
		return _dispatch(faces)
	_rollback = null
	_eager = false
	return true


## What holds the parts of the piece: its joints, and the details which the
## field is too coarse to join to the wall they are on.
func seats() -> Array[AABB]:
	var result: Array[AABB] = []
	if seat_source.is_valid():
		result.assign(seat_source.call())
	if volume and not result.is_empty():
		result.append_array(volume.unjoined(result))
	return result


func _holds() -> Array[AABB]:
	return seats() if _hold.is_empty() else _hold


func _sample_ground() -> bool:
	var terrain := ground.get_ref() as VoxelLodTerrain
	if not terrain or Time.get_ticks_msec() > _ground_deadline:
		return _abort("No current terrain collision at foundation")
	_ground_transform = terrain.global_transform.affine_inverse() * global_transform
	if not volume.stage_ground(terrain, _ground_transform):
		return true
	if volume.ground_status(terrain) != 1:
		return true
	return _dispatch(_ground_faces)


func _ground_status() -> int:
	var terrain := ground.get_ref() as VoxelLodTerrain
	if not terrain or terrain.global_transform.affine_inverse() * global_transform != _ground_transform:
		return -1
	return volume.ground_status(terrain)


func _retry_ground() -> bool:
	_count_publication(false)
	if _batch and is_instance_valid(_publisher):
		_publisher.cancel(_batch)
	_batch = null
	_parts = []
	_tiles.discard()
	volume = _ground_input.fork_edit()
	if not volume:
		return _abort("Could not retry foundation edit")
	_phase = Phase.GROUND
	_stats.ground_retries = _stats.get("ground_retries", 0) + 1
	return true


func _dispatch(faces: int) -> bool:
	if coordinated and faces >= 0:
		_input_field = _ground_input if _ground_input else volume.fork_edit()
		if not _input_field:
			return _abort("Cannot preserve the staged cut")
		_held_pose = global_transform
		if _with_pool:
			if not is_instance_valid(_publisher):
				return _abort("Debris destination was removed")
			if not volume.stage_publication(_release_once and _impact.is_empty(), _publisher.shape_budget,
					_publisher.substrates.get(debris_source_id, 0), _publisher.density,
					0.08 if _publisher.structural_bias > 0 else 0.0):
				return _abort(volume.error_message())
	var boxes := []
	if not _release_once:
		var held := _holds()
		boxes.assign(anchors if held.is_empty() else held)
	var accepted: bool
	if _impact.is_empty():
		accepted = volume.rebuild(threaded, faces, max_fragments, min_samples, boxes)
	elif _impact.has("carried_kg"):
		# The pool of an overload can go in a handler of the publication before.
		if not is_instance_valid(_publisher):
			return _abort("Debris destination was removed")
		accepted = volume.rebuild_overload(_impact.material, _publisher.density_for(debris_source_id), _impact.carried_kg,
			threaded, faces, max_fragments, min_samples, boxes, _impact.seed, _impact.point_local)
	else:
		accepted = volume.rebuild_impact(to_local(_impact.point), to_local(_impact.end),
			_impact.radius, _impact.pieces, threaded, faces, max_fragments, min_samples, boxes, pattern_seed, substrate())
	if not accepted:
		return _abort(volume.error_message())
	_phase = Phase.MESHING
	_redraw = false
	if not threaded:
		return _step()
	# A stroke waits for its mesh where the frame has time to spare,
	# and the cut shows in the frame it was made in.
	if _eager and _await(_job_wait_us()) != 0:
		return _step()
	return true


func _stage() -> bool:
	_parts = volume.take_fragments()
	if not _impact.is_empty() and _parts.is_empty():
		_ground_input = null
		_input_field = null
		# A cold start can be eager even when the impact misses.
		_eager = false
		_impact.clear()
		if _rollback:
			volume = _rollback
			_rollback = null
		_redraw = _visible_grid and volume.get_mode() != mode
		_phase = Phase.READY
		return true
	if not _parts.is_empty() and _with_pool:
		if not is_instance_valid(_publisher) or not _publisher.is_inside_tree():
			return _abort("Debris destination was removed")
		# The worker keeps an intact released field dirty for the first
		# later brush edit and leaves the original mesh to the district.
		var authored: bool = coordinated and _release_once and _impact.is_empty() and _parts.size() == 1 \
			and volume.solid_count() == 0 and _parts[0].matches_source()
		_batch = _publisher.stage(_parts, self, debris_source_id, _stats.impact_pieces,
			_impact.get("generation", _release_generation), authored)
	if not _impact.is_empty() and not _batch and not _input_field:
		return _abort("Insufficient debris capacity for the impact")
	if surface_chips and chip_count > 0 and effect_budget_us > 0 and _impact.has("point"):
		var camera := get_viewport().get_camera_3d()
		if camera:
			_impact.surface = Effects.CutSurface.new(self, camera, _impact, volume.actual_pitch())
	_phase = Phase.APPLYING
	_tiles.stage(self, _input_field != null or _ground_input != null or (_with_pool and not _parts.is_empty()))
	_count_publication(true)
	_stats.apply_us = 0
	_stats.collider_us = 0
	_stats.tiles = 0
	return true


func _apply() -> bool:
	if (_batch and _batch.cancelled) or (_with_pool and not _parts.is_empty() \
			and (not is_instance_valid(_publisher) or not _publisher.is_inside_tree())):
		return _abort("Debris handoff cancelled")
	if not _apply_tiles() or (_batch and not _batch.ready()):
		return true
	# On the first uncapped stroke the intact source can cover the
	# remaining collision work. Keep it until the hidden tiles are
	# ready. Short slices and live edits retain progressive publication.
	if not _visible_grid and not _batch and not _ground_input and not _input_field \
			and _tiles.collision_left() and frame_budget_us >= apply_budget_us and frame_interval_us() == 0:
		if _stroke_left_us() > 0:
			_install_colliders()
		if _tiles.collision_left():
			return true
	if _ground_input:
		var status := _ground_status()
		if status != 1:
			if Time.get_ticks_msec() > _ground_deadline:
				return _abort("Timed out waiting for terrain collision")
			if status < 0 or _stats.get("ground_lod", -1) > 0:
				return _retry_ground()
			return true
	if _input_field and not _pending.is_empty():
		return _reopen()
	if _batch:
		if _impact.has("carried_kg"):
			_batch.crumble(_stats.impact_pieces, volume.actual_pitch())
		elif not _impact.is_empty():
			_batch.disperse(_impact.point, _impact.end, _impact.radius,
				_impact.momentum, _stats.impact_pieces, _impact.energy_j)
	if _input_field:
		_prepared_delta = Debris.State.encoded_delta(volume)
		_count_publication(false)
		_phase = Phase.HELD
		return true
	if _batch and not _publisher.publish(_batch):
		return _abort("Debris capacity changed during handoff")
	install_publication()
	return notify_publication()


# Once the worker has produced the field, its contacts can be examined
# while the owner installs hidden tiles and the pool prepares the bodies.
func field_ready() -> bool:
	return _phase in [Phase.APPLYING, Phase.HELD] and _input_field != null and _pending.is_empty()


func held() -> bool:
	return _phase == Phase.HELD


func pending_generation() -> int:
	return _impact.get("generation", _release_generation)


func release_only() -> bool:
	return _release_once


func reservation() -> Debris.Batch:
	return _batch


func required_slots() -> int:
	return _parts.size()


func valid_publication() -> bool:
	return held() and not is_queued_for_deletion() and is_instance_valid(source_mesh) \
		and not source_mesh.is_queued_for_deletion() and global_transform == _held_pose \
		and is_instance_valid(_publisher) and _publisher.is_inside_tree() \
		and (_parts.is_empty() or (_batch and _batch.ready() and not _batch.cancelled)) \
		and (not _ground_input or _ground_status() == 1)


func refresh_ground() -> bool:
	if not held() or not _ground_input:
		return true
	var status := _ground_status()
	if status == 1:
		return true
	# A collision-only viewer can replace the active LOD1 collider with
	# LOD0 without changing the coarser data revision. Recapture it.
	if Time.get_ticks_msec() > _ground_deadline:
		_abort("Ground was unavailable during handoff")
	elif status < 0 or _stats.get("ground_lod", -1) > 0:
		_retry_ground()
	return false


func cancel_publication() -> void:
	_abort("Discarded provisional handoff", false)


# Apply a repair to the unsplit field. Cancelling a planned gravity
# release leaves all its material available for the new brush.
func _reopen() -> bool:
	_count_publication(false)
	if _batch and is_instance_valid(_publisher):
		_publisher.cancel(_batch)
	_batch = null
	_parts = []
	_tiles.discard()
	volume = _input_field
	_input_field = null
	_prepared_delta = ""
	_ground_input = null
	_release_once = false
	_release_generation = 0
	_hold = []
	_phase = Phase.READY
	_redraw = true
	if _pumping:
		return true
	return _advance()


# District calls this for every participant before the first callback.
func install_publication() -> void:
	_committing = true
	_tiles.publish()
	if _tiles.collision_left() == 0:
		_stats.collision_at_us = Time.get_ticks_usec()
	_ground_input = null
	_release_once = false
	_count_publication(false)
	_eager = _tiles.collision_left() != 0
	_visible_grid = true
	_encoded = _prepared_delta if _input_field else Debris.State.encoded_delta(volume)
	_prepared_delta = ""
	_input_field = null
	_rollback = null
	_phase = Phase.READY
	_redraw = volume.get_mode() != mode
	_notification_parts = _parts
	_parts = []
	last_generation = _impact.get("generation", _release_generation)
	_release_generation = 0
	_hold = []
	_notification_pool = _publisher if _impact.has("point") and last_generation > 0 else null
	if _impact.has("point"):
		var normal: Vector3 = _impact.end.direction_to(_impact.point)
		var strength := clampf(sqrt(_impact.energy_j / 60000.0), .15, 1.0) if is_finite(_impact.energy_j) else .5
		_bursts.append([_impact.point, _impact.material, _impact.radius, normal, strength, _impact.detail, _impact.get("surface")])
	_impact.clear()
	if not _batch and _with_pool and not _notification_parts.is_empty():
		# Preserve the queue's eviction policy for ordinary brush cuts.
		_publisher.spawn(_notification_parts, global_transform, material_for, layer, debris_source_id, last_generation)
	_batch = null
	_publisher = null
	_with_pool = false
	# The colliders the stroke deferred go on in the steps to come, behind
	# the strokes made in the meantime. Set before a handler runs: a handler
	# of the signals below may queue the actor for freeing.
	if _tiles.collision_left() != 0:
		_phase = Phase.COLLIDING
		process_priority = COLLIDING_PRIORITY


func notify_publication() -> bool:
	var parts := _notification_parts
	var contact_pool := _notification_pool
	_notification_parts = []
	_notification_pool = null
	_committing = false
	_emit_effects()
	changed.emit()
	# What the frame has left of the stroke builds the colliders now, so
	# that the cut is drawn with them. The rest go on in the steps to come.
	if _phase == Phase.COLLIDING and _stroke_left_us() > 0:
		_build_colliders()
	if is_instance_valid(contact_pool):
		contact_pool.contact_published(self)
	# Last: a handler may queue the actor for freeing, and nothing may
	# follow that.
	if not parts.is_empty():
		fragments_ready.emit(parts)
	return true


## The colliders a stroke deferred: one tile at least, and more for what the
## frame has to spare for the stroke. Answers whether any are left. The
## phase is entered eager and left when the last collider is built.
func _build_colliders() -> bool:
	_install_colliders()
	if _tiles.collision_left() == 0:
		_stats.collision_at_us = Time.get_ticks_usec()
		_phase = Phase.READY
		_eager = false
		process_priority = 0
	return _phase == Phase.COLLIDING


func _install_colliders() -> void:
	var elapsed: int = _tiles.build_collision(_stroke_left_us())
	_enter_frame()
	_taken_us += elapsed
	_stats.collider_us += elapsed


func _count_publication(entering: bool) -> void:
	if _counted == entering:
		return
	_counted = entering
	_publishing += 1 if entering else -1


## The length of a frame where a cap or a display rate says it, else zero.
static func frame_interval_us() -> int:
	var interval := 0
	if Engine.max_fps > 0:
		interval = 1000000 / Engine.max_fps
	if DisplayServer.window_get_vsync_mode() != DisplayServer.VSYNC_DISABLED:
		var rate := DisplayServer.screen_get_refresh_rate()
		if rate > 0.0:
			interval = maxi(interval, int(1000000.0 / rate))
	return interval


## Notes when each frame of the scene tree begins. The first actor to set
## up connects this once.
static func _follow_frames() -> void:
	if _following or Engine.is_editor_hint():
		return
	var tree := Engine.get_main_loop() as SceneTree
	if tree == null:
		return
	tree.process_frame.connect(_note_process)
	tree.physics_frame.connect(_note_physics)
	_following = true


static func _note_physics() -> void:
	# The ticks of a frame run before its process step, and a new tick means
	# the frame before is over: the first one begins the work of its frame.
	if not _ticked:
		_ticked = true
		_frame_begins()


static func _note_process() -> void:
	if not _ticked:
		_frame_begins()
	_ticked = false


static func _frame_begins() -> void:
	_last_began = _frame_began
	_frame_began = Time.get_ticks_usec()
	_noted_frame = Engine.get_process_frames()


## What the current frame spent of its length so far. Before the beginning of
## a frame was noted, nothing of it was spent: a subscriber that runs ahead
## of the notes, on the first tick or at the start of the process step, is
## the first work of its frame.
static func _frame_spent_us() -> int:
	if _frame_began <= 0 or _noted_frame != Engine.get_process_frames():
		return 0
	return maxi(0, Time.get_ticks_usec() - _frame_began)


## What a stroke may take of the current frame: what its rate leaves beside
## the work of the frame so far, the overrun of the last frame with a stroke
## and a margin, and never more than two budgets. Where no rate says how
## long a frame is, the frame ends as soon as its work ends: a stroke keeps
## to one budget and waits for no worker.
static func stroke_budget_us() -> int:
	var interval := frame_interval_us()
	if interval <= 0:
		return frame_budget_us
	var frame := Engine.get_process_frames()
	if _budget_frame == frame:
		return _budget_us
	_budget_frame = frame
	_follow_frames()
	var so_far := _frame_spent_us()
	# A frame with a stroke that ran past its length leaves its overrun to the
	# next stroke: what a frame does around a stroke is not known before it
	# ends, as freeing what the stroke replaced. The overrun is forgotten
	# while frames keep their length.
	_ran_over_us = maxi(0, _ran_over_us - 500)
	if _taken_frame == frame - 1 and _last_began > 0:
		_ran_over_us = clampi(_frame_began - _last_began - interval, _ran_over_us, frame_budget_us)
	_budget_us = clampi(interval - so_far - _ran_over_us - frame_margin_us, 0, frame_budget_us * 2)
	return _budget_us


## The frame counter of the strokes starts over with each frame.
static func _enter_frame() -> void:
	var frame := Engine.get_process_frames()
	if _taken_frame != frame:
		_taken_frame = frame
		_taken_us = 0


## What the strokes have left of the current frame.
static func _stroke_left_us() -> int:
	var budget := stroke_budget_us()
	_enter_frame()
	return maxi(0, budget - _taken_us)


## What the actors publishing in the current frame have left of its budget:
## a stroke's time comes off it, and where a rate leaves the frame less time
## than the budget, the stroke takes of that time. Under a rate, what the
## frame spent is counted from its beginning: a stroke that waited in the
## frame and the publishers that ran already are in it, so neither is taken
## off a second time.
static func publishing_left_us() -> int:
	_enter_frame()
	var stroke := stroke_budget_us()
	if frame_interval_us() <= 0:
		return maxi(0, stroke - _taken_us)
	var so_far := _frame_spent_us()
	return clampi(frame_interval_us() - so_far - _ran_over_us - frame_margin_us, 0, frame_budget_us)


## How long an actor whose stroke is in flight waits for the job of its
## volume in this step; the others only poll. The preparation gets all the
## frame has to spare: a template from the cache is read in about two
## milliseconds, and a bake takes what it takes. The mesh is waited for
## twice as long as the last one took, or for all the spare time when there
## was none. What the publication at least costs is kept out of both, and a
## publication longer than what is left of the frame goes on in the next,
## from what the wait already gained.
func _job_wait_us() -> int:
	if not _eager:
		return 0
	var left := _stroke_left_us() - apply_budget_us
	if _phase == Phase.PREPARING:
		return left
	# A resident foundation can begin meshing in the input frame.
	# Avoid stacking a mesh wait on top of the bake and SDF capture.
	# A later frame that waited for terrain still has its normal slice.
	if coordinated and _ground_input and _ground_frame == Engine.get_process_frames():
		return 0
	var known: int = _stats.mesh_us
	return mini(known * 2 + 1000 if known > 0 else left, left)


## Waits up to the given microseconds for the job of the volume, as far as
## that is what the frame has to spare for a stroke, and charges the wait to
## the stroke. Answers what poll() does.
func _await(limit_us: int) -> int:
	if not threaded or frame_interval_us() <= 0 or limit_us <= 0:
		return volume.poll()
	var left := _stroke_left_us()
	if left <= 0:
		return volume.poll()
	var start := Time.get_ticks_usec()
	var result: int = volume.poll_wait(mini(limit_us, left))
	_taken_us += Time.get_ticks_usec() - start
	return result


func _apply_tiles() -> bool:
	var start := Time.get_ticks_usec()
	# Whoever publishes in this frame shares its budget: a cut alone shows in
	# the frame its mesh arrives, and a collapse keeps to its per-actor share.
	# A stroke takes what the frame has to spare for it. The others also keep
	# to tiles_per_frame, so a collapse never empties the queue in one step.
	var budget := maxf(apply_budget_us, float(publishing_left_us()) / maxi(1, _publishing))
	# A stroke installs one tile at least, and more only for what is left.
	if _eager:
		budget = float(_stroke_left_us())
		if _input_field:
			# The group is hidden. Give even a GPU-bound frame a small
			# fixed slice and never use the entire frame on one member.
			budget = clampf(budget, apply_budget_us, frame_budget_us)
	var cap := maxi(1, tiles_per_frame)
	# A grounded handoff stages its colliders with the mesh. An ordinary
	# stroke shows its tiles at once and builds their colliders in the
	# time left and in the frames after. The others install each tile whole:
	# its mesh, its collider and its nodes. The budget holds between tiles.
	var taken := 0
	while volume.tiles_left() != 0 and ((_eager and not _input_field) or taken < cap):
		for tile in volume.take_tiles(1, true):
			if _impact.has("surface"):
				_impact.surface.sample(tile)
			_stats.collider_us += _tiles.apply(tile, material_for, _eager and not _ground_input and not _input_field)
			_stats.tiles += 1
		taken += 1
		if Time.get_ticks_usec() - start >= budget:
			break
	var elapsed := Time.get_ticks_usec() - start
	if _eager:
		_enter_frame()
		_taken_us += elapsed
	_stats.apply_us += elapsed
	var complete: bool = volume.tiles_left() == 0
	if complete and taken:
		_stats.last_tile_at_us = start + elapsed
	return complete


func _emit_effects() -> void:
	_stats.visual_chips = 0
	var start := Time.get_ticks_usec()
	if effect_budget_us > 0 and not _bursts.is_empty() and not _particles:
		_particles = Node3D.new()
		_particles.name = "Impacts"
		add_child(_particles)
	for burst in _bursts:
		for dust in [true, false]:
			if Time.get_ticks_usec() - start >= effect_budget_us or _particles.get_child_count() >= max_emitters:
				break
			var count := dust_count if dust else chip_count
			if count > 0:
				if not dust:
					# One emitter even for a large hit. Zero chips disables all spall.
					count = mini(64, count + 3 * int(burst[5]))
					if burst[6] and burst[6].distant:
						count = mini(count, 6)
					_stats.visual_chips += count
				Effects.burst(_particles, burst[0], burst[1], clampf(burst[2], 0.1, 2.0), count, dust, burst[3], burst[4], burst[6])
	_bursts.clear()
	_stats.effects_us = Time.get_ticks_usec() - start
