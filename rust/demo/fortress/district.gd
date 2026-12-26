extends Node3D
## Runtime for one streamable district. The intact architecture is cached.
## Damage fields, collision objects and debris are resident only near the player.
const Citadel = preload("citadel.gd")
const Structure = preload("structure.gd")
const Combustion = preload("combustion.gd")
const Feedback = preload("feedback.gd")
const Attachments = preload("attachments.gd")
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const Debris = preload("res://addons/rivenfjord/debris.gd")
const LAYER := 8
const CENTER := Vector3(-65, 24, -54)
const MATERIALS := ["stone", "wood", "brick", "concrete", "metal", "glass"]
# A body this large that is still this near to where it was built hangs there.
const HANGING_SHARE := 0.25
const HANGING_DISTANCE := 0.5
const MAX_JOBS := 10
const PITCH := 0.25
const FURNITURE_PITCH := 0.1
const MARGIN := 2
const WARM_JOBS := 4
const AIM_DELAY_MS := 100
const MAX_LOOKAHEAD := 3

signal changed
signal failed(reason: String)

## Reference captures can isolate a fixed set of contacts.
var cascading := true
var split_debris := false
var surface_chips := false
# The rockfall replay installs a clock after initial streaming has settled.
const PublicationClock = preload("publication_clock.gd")
var publication_clock: PublicationClock
var include_yard := false
var debris := Debris.new()
var feedback: Feedback
var fire := Combustion.new()
var citadel := Citadel.new()
var _graph := Structure.new()
var _terrain: WeakRef
var _warm_index := 0
var _warming: Array[RivenVolume] = []
var _warmed := 0
# Layouts 1 and 2 retain their original meshes, and layout 3 the grid of its
# furniture, so existing volume deltas still match.
var _layout := Structure.CURRENT_LAYOUT
# Bounded lookahead for a player who stays near a structure. Actual
# ground requests and moving pieces keep their own residency guarantees.
var _nearby: Array[String] = []
var _aim_id := ""
var _aim_since := 0
var _approach := Vector3.INF
var _approach_at := -1
var _collision_viewers: Dictionary[Vector3i, VoxelViewer] = {}
var _ground_edits := {}
var _pieces := {}
var _actors := {}
var _pending := {}
var _times := {}
var _edited := {}
var _falling: Array[String] = []
var _in_flight := {}
var _recheck := false
var _overloads := {}
var _waiting_slots := 0
## The field and the joints each piece was last searched for loose parts with.
var _settled := {}
# The contacts nothing was found out of balance at.
var _balanced_at: RefCounted
var _ratios := {}
var _load: Array[String] = []
var _restoring := false
var _restore_bodies: Array = []
var _restore_batch: Debris.Batch
var _generation := 0
var _crushing := ""
var _world_seed := 0
var _pattern_seed := 0
var _load_queue: Array[String] = []
var _loads := {}
var _next_overloads := {}
var _last_failure := {}
var _saved := {}
var _resident := true
var _snapshot_blocker := ""
var _loading_error := false
var _planned := false
var _selected := {}
var _burst_frame := -1
var _waited_for_release := false
var _promoted: Array[Debris.Batch] = []
var _affected := {}
var _plan_generation := 0
var _root_edits := {}
var _plan_contacts: RefCounted
var _committed_contacts := {}
var _preview_started := 0
var _ready_ids: Array[String] = []
var _batches := {}
var _groups_ready := false
var _groups := []
var _planning_failure := ""
var _capacity_frames := 0
var _publishing := false
var _cursor := 0
var _started_tick := 0
var _batch_stats := {"max_commit_us": 0, "max_track_us": 0, "commits": 0, "rejected": 0, "groups": 0, "largest_group": 0,
	"max_swap_us": 0, "max_queue_ticks": 0, "max_skew": 0, "last_members": []}
var _stats := {"crushed": 0, "peak_queued": 0, "edits": 0, "collapsed": 0, "prepared": 0, "cache_hits": 0,
	"failed": 0, "prepare_us": 0, "mesh_us": 0, "apply_us": 0, "collider_us": 0,
	"visible_us": 0, "unloads": 0, "loads": 0}


func setup(generator: VoxelGeneratorFjord, saved: Dictionary, terrain: VoxelLodTerrain = null) -> void:
	_world_seed = generator.seed & 0xffffffff
	if terrain:
		_terrain = weakref(terrain)
		debris.terrain_mask = terrain.get_collision_layer()
	# Only this district opts into structural contact tuning. The finer
	# budget matters on foundations whose lower face follows an SDF.
	debris.structural_bias = 0.005
	debris.shape_budget = 128
	# Keep the time budget, but a cheap retained mesh should not cost
	# a quarter of the available slots for an entire frame.
	debris.spawns_per_frame = 16
	debris.activation_budget_us = 2600
	add_child(fire)
	add_child(citadel)
	var layout := Structure.layout_of(saved)
	if layout > 0:
		_layout = layout
	citadel.setup(generator, _layout)
	if include_yard:
		citadel.timber_yard()
	for child in citadel.get_children():
		if child.has_meta("destructible"):
			var id := String(child.name)
			_pieces[id] = child
			if child.get_meta("foundation", false):
				var extents: Vector3 = (child.global_transform * child.get_aabb()).size
				debris.foundation_areas[id] = extents.x * extents.z
			debris.substrates[id] = 1 + MATERIALS.find(child.get_meta("destructible"))
	_graph.build(_pieces, debris.substrates)
	debris.chain_depth = 2 if cascading else 0
	add_child(debris)
	if feedback:
		add_child(feedback)
		debris.hard_contact.connect(feedback.landing)
	debris.keeps = _hangs
	debris.failed.connect(_failure)
	debris.body_changed.connect(_body_changed)
	debris.moving_split.connect(func(additional: int): _stats.collapsed += additional)
	debris.retired.connect(func(_id: String, _reason: String): changed.emit())
	if not restore(saved):
		_saved = saved.duplicate(true)
		_loading_error = true
		_failure("Invalid district save")


func _failure(reason: String) -> void:
	_stats.failed += 1
	_loading_error = _loading_error or _restoring
	failed.emit(reason)
	push_error("Shattered Coast: " + reason)


func _spawn(id: String, saved: Dictionary) -> void:
	var source: MeshInstance3D = _pieces[id]
	Attachments.reset(source)
	var part := Actor.new()
	part.name = id + "Actor"
	part.layer = LAYER
	part.managed = true
	part.coordinated = true
	part.preparation_source = _graph.preparation_source.bind(id)
	part.pitch = _pitch_of(source)
	part.margin = MARGIN
	part.tiles_per_frame = 12
	part.apply_budget_us = 650
	part.material_id = debris.substrates[id]
	if source.get_meta("foundation", false):
		part.ground = _terrain
	else:
		part.seat_source = _graph.seats.bind(id)
	part.structural_material = part.material_id
	part.build_materials.resize(7)
	part.build_materials[6] = citadel.charred_wood()
	part.interior_material = citadel.cut_finish(part.substrate())
	part.min_samples = 12
	part.max_fragments = 4
	part.surface_chips = surface_chips
	if split_debris:
		part.direct_piece_limit = 5
	part.debris_pool = debris
	part.debris_source_id = id
	part.pattern_seed = maxi(1, (id.hash() ^ _pattern_seed) & 0xffffffff)
	part.scheduled.connect(_schedule.bind(id))
	part.prepared.connect(_prepared.bind(id))
	part.changed.connect(_published.bind(id))
	part.failed.connect(_actor_failed.bind(id))
	part.fragments_ready.connect(_count_parts)
	add_child(part)
	_actors[id] = part
	if not part.setup(source, saved):
		return
	if not saved.is_empty():
		_edited[id] = true


func _pitch_of(piece: MeshInstance3D) -> float:
	return FURNITURE_PITCH if _layout >= 4 and piece.has_meta("furniture") else PITCH


## Every material a publication of the district draws: the outside of each
## piece, the core under the stone and the seven finishes. Their shaders are
## compiled while the game loads, not in the frame of the first cut.
func publication_materials() -> Array:
	var materials: Array = []
	var seen := {}
	var add := func(material: Material) -> void:
		if is_instance_valid(material) and not seen.has(material):
			seen[material] = true
			materials.append(material)
	for source: MeshInstance3D in _pieces.values():
		for surface in source.mesh.get_surface_count():
			add.call(source.get_active_material(surface))
	for id in range(1, 5):
		add.call(citadel.cut_finish(id))
	if feedback:
		add.call(Feedback.overlay())
	add.call(citadel.charred_wood())
	for id in range(1, 8):
		add.call(Actor.Effects.finish(id))
	return materials


# Keep collision residency independent of the camera. Share a small set
# of collision-only viewers across the district, including sleeping bodies.
func _track_ground(now := Time.get_ticks_msec()) -> void:
	var aimed := not _aim_id.is_empty() and now - _aim_since >= AIM_DELAY_MS
	if not _terrain or (not aimed and _nearby.is_empty() and _pending.is_empty() \
			and debris.active_count() == 0 and _collision_viewers.is_empty()):
		return
	var terrain := _terrain.get_ref() as VoxelLodTerrain
	if not terrain:
		return
	var local := terrain.global_transform.affine_inverse()
	var needed := {}
	if _resident:
		var demand := _pending.keys() + _nearby
		if aimed and _aim_id not in demand:
			if _nearby.size() >= MAX_LOOKAHEAD:
				demand.pop_back()
			demand.append(_aim_id)
		for id: String in demand:
			var part := actor(id)
			if is_instance_valid(part) and part.ground:
				# Keep the entire footing and its SDF halo inside the finest LOD.
				var p := local * part.global_position
				needed[Vector3i((p / 16.0).floor() * 16.0) + Vector3i(8, 8, 8)] = true
		for member in debris.members():
			var center: Vector3 = member.to_global(member.center_of_mass)
			var p := local * center
			needed[Vector3i((p / 32.0).floor() * 32.0) + Vector3i(16, 16, 16)] = true
			if not debris.physical_body(member).sleeping:
				var next := local * (center + debris.member_velocity(member) * .5 + Vector3.DOWN * 5)
				needed[Vector3i((next / 32.0).floor() * 32.0) + Vector3i(16, 16, 16)] = true
	for cell: Vector3i in needed:
		if not _collision_viewers.has(cell):
			var viewer := VoxelViewer.new()
			viewer.requires_visuals = false
			viewer.requires_collisions = true
			viewer.position = Vector3(cell)
			viewer.view_distance = 48
			terrain.add_child(viewer)
			_collision_viewers[cell] = viewer
	for cell: Vector3i in _collision_viewers.keys():
		if not needed.has(cell):
			if is_instance_valid(_collision_viewers[cell]):
				_collision_viewers[cell].queue_free()
			_collision_viewers.erase(cell)


func _exit_tree() -> void:
	_resident = false
	_track_ground()


func _invalidate_plan() -> void:
	if publication_clock:
		publication_clock.invalidate()
	_graph.discard_preview()
	for batch in _promoted:
		batch.priority = false
	_promoted.clear()
	_selected.clear()
	_affected.clear()
	_root_edits = {}
	_plan_contacts = null
	_preview_started = 0
	if not _ready_ids.is_empty():
		debris.discard_groups()
		_ready_ids.clear()
		_groups_ready = false
	_planned = false


func _schedule(id: String) -> void:
	if not _load_queue.is_empty():
		# A new publication will supply a coherent replacement graph.
		_load_queue.clear()
		_next_overloads.clear()
		_loads.clear()
		_recheck = true
	if _pending.is_empty():
		_started_tick = Engine.get_physics_frames()
		_burst_frame = Engine.get_process_frames() if not _restoring and _in_flight.is_empty() else -1
		_waited_for_release = false
	elif not _pending.has(id) and _burst_frame != Engine.get_process_frames():
		# Later input cannot overtake a ready edit from an earlier frame.
		_burst_frame = -1
	if not _in_flight.has(id) or not actor(id).release_only():
		if _selected.has(id):
			if not actor(id).field_ready():
				_invalidate_plan()
		elif not _selected.is_empty() and not _pending.has(id):
			for key in _graph.affected_by(id):
				if _affected.has(key):
					_invalidate_plan()
					break
		if _in_flight.erase(id):
			_invalidate_plan()
	if not _pending.has(id):
		_pending[id] = true
		if publication_clock:
			publication_clock.accept(id)
		_times[id] = Time.get_ticks_usec()
		_stats.peak_queued = maxi(_stats.peak_queued, _pending.size() + _falling.size())


func _actor_failed(reason: String, id: String) -> void:
	# A rejected stroke can arrive while a different stroke is still baking.
	# Leave the accepted work scheduled until its last tile is published.
	var part := actor(id)
	if part and part.is_busy():
		_schedule(id)
		failed.emit(id + " " + reason)
		return
	_pending.erase(id)
	_times.erase(id)
	if _crushing == id:
		_crushing = ""
		_recheck = true
	if not _restoring and not _pending.is_empty():
		_planning_failure = id + " " + reason
		_invalidate_plan()
	_in_flight.erase(id)
	_failure(id + " " + reason)


func _prepared(id: String) -> void:
	_stats.prepared += 1
	_stats.cache_hits += int(actor(id).stats().cache_hit)


func _published(id: String) -> void:
	var part := actor(id)
	if feedback:
		feedback.forget(id)
	_edited[id] = true
	_generation = maxi(_generation, part.last_generation)
	if _crushing == id:
		_stats.crushed += 1
		_last_failure = _ratios.get(id, {}).duplicate()
		_last_failure["source"] = id
		_crushing = ""
		if feedback and not _restoring and _last_failure.has("center"):
			feedback.release(part, _last_failure)
	_in_flight.erase(id)
	if not _committed_contacts.erase(id):
		_graph.update_contacts(id, part)
	part.source_mesh.visible = not _graph.is_gone(id)
	if _restoring:
		return
	_dress(id)
	var timings := part.stats()
	for key in ["prepare_us", "mesh_us", "apply_us", "collider_us"]:
		_stats[key] = timings[key]
	_stats.visible_us = Time.get_ticks_usec() - int(_times.get(id, Time.get_ticks_usec()))
	_stats.edits += 1
	_recheck = true
	changed.emit()


func _body_changed(id: String) -> void:
	_dress(id)
	if not _restoring:
		changed.emit()


func _dress(id: String) -> void:
	if _restoring or not _actors.has(id) or not actor(id).volume:
		return
	var bodies := []
	for body in debris.members():
		if body.source_id == id and debris.owns(body):
			bodies.append(body)
	Attachments.attach(actor(id), bodies)


func published_fragments() -> int:
	# Monotonic within a wave even if a separate brush removes debris.
	return _stats.collapsed


func _count_parts(parts: Array) -> void:
	_stats.collapsed += parts.size()


func actor(id: String) -> Actor:
	var part = _actors.get(id)
	return part if is_instance_valid(part) else null


func owner_of(body: Variant) -> Actor:
	if is_instance_valid(body) and body is StaticBody3D and body.get_parent() is Actor:
		var part := body.get_parent() as Actor
		if actor(part.debris_source_id) == part:
			return part
	return null


func can_edit() -> bool:
	return _resident and not _restoring and not _loading_error


func owns(body: Variant) -> bool:
	return is_instance_valid(body) and (debris.owns(body) or owner_of(body) != null)


func is_busy() -> bool:
	return _publishing or _restoring or _recheck or not _load_queue.is_empty() or not _ground_edits.is_empty() or not _overloads.is_empty() or not _pending.is_empty() or not _falling.is_empty() \
		or not _in_flight.is_empty() or debris.is_busy()


func stats() -> Dictionary:
	var output := _stats.duplicate()
	output.handoff = _batch_stats.duplicate(true)
	output.last_failure = _last_failure.duplicate()
	output.merge({"overloaded": _overloads.size(), "active_bodies": debris.active_count(), "queued": _pending.size() + _falling.size(),
		"edited": _edited.size(), "resident": _resident, "debris": debris.stats()})
	return output


func break_support(id: String) -> bool:
	var part := actor(id)
	if not part or part.is_busy() or _restoring:
		return false
	# Remove an actual band across the lower section, leaving an anchored stump.
	var bounds := part.source_mesh.get_aabb()
	var cut := bounds.get_center()
	cut.y = bounds.position.y + bounds.size.y * 0.23
	var extent := Vector3(bounds.size.x, minf(0.5, bounds.size.y * 0.15), bounds.size.z)
	return part.stroke(0, part.to_global(cut), extent, 1)


func terrain_edited(area: AABB) -> void:
	if not _terrain or not _resident:
		return
	for i in _graph.foundations:
		var id := _graph.ids[i]
		var piece: MeshInstance3D = _pieces[id]
		if area.intersects(piece.global_transform * piece.get_aabb()):
			_ground_edits[id] = true


func _pump() -> void:
	var start := Time.get_ticks_usec()
	# Prioritize input when forming the queue. Every participant keeps
	# its current colliders until the district commits the complete set.
	var priority: Array[String] = []
	var order: Array[String] = []
	var colliders: Array[String] = []
	var later: Array[String] = []
	var collect := _burst_frame >= 0 and _pending.size() > 1 and _selected.is_empty()
	for id: String in _pending:
		var part := actor(id)
		if not is_instance_valid(part) or not part.is_inside_tree() or part.is_queued_for_deletion():
			if not _selected.has(id):
				_invalidate_plan()
			_reject("A participating actor left the scene")
			return
		if part.held():
			continue
		if _selected.has(id):
			priority.append(id)
		elif not part.is_eager():
			later.append(id)
		elif part.is_colliding():
			colliders.append(id)
		else:
			order.append(id)
	order.append_array(colliders)
	order.append_array(later)
	# A long mobile frame can have no spare time according to the display
	# interval. Rotate through the ready jobs and guarantee bounded progress.
	var offset := _cursor % maxi(1, order.size())
	for i in priority.size() + order.size():
		var id: String
		if i < priority.size():
			id = priority[i]
		else:
			var j := (i - priority.size() + offset) % order.size()
			id = order[j]
			_cursor = j + 1
		var part := actor(id)
		part.advance_work(collect)
		if not part.is_busy():
			# A terrain stamp may leave the entire fault embedded. An empty
			# result publishes nothing and must not tag a later brush edit.
			if _crushing == id:
				_crushing = ""
			_pending.erase(id)
			_times.erase(id)
		# Every actor publishing in this frame gets its share of the budget,
		# and none starts a step that the frame has no time for.
		if Time.get_ticks_usec() - start >= Actor.frame_budget_us:
			break
	if _restoring:
		_load_step()
		return
	if not _planning_failure.is_empty():
		_reject(_planning_failure)
		return
	for id: String in _ground_edits.keys():
		var part := actor(id)
		if part.held():
			# The stamp on a provisional cut handles this excavation.
			_ground_edits.erase(id)
		elif not part.is_busy():
			_ground_edits.erase(id)
			if not _graph.is_gone(id):
				part.recheck_ground()
	if not _pending.is_empty() or _recheck or not _falling.is_empty():
		_plan_handoff()


func _forget_plan() -> void:
	_invalidate_plan()
	_falling.clear()
	_batches.clear()
	_groups.clear()
	_in_flight.clear()
	_planning_failure = ""
	_capacity_frames = 0


func _reject(reason: String) -> void:
	# Leave independent user requests and their reserved bodies alone.
	# Failure before selection still invalidates the whole provisional set.
	var rejected := _selected.keys() if not _selected.is_empty() else _pending.keys()
	_invalidate_plan()
	for id: String in rejected:
		var part := actor(id)
		if is_instance_valid(part) and part.is_inside_tree():
			part.cancel_publication()
		_pending.erase(id)
		_times.erase(id)
		if _crushing == id:
			_crushing = ""
	_recheck = not _pending.is_empty()
	_forget_plan()
	_batch_stats.rejected += 1
	failed.emit(reason)


# All candidate edits still have their original visible tiles and collision.
# Compute the entire affected component against those proposed fields before
# starting any of the induced releases. A repair invalidates this decision.
func _prepare_groups() -> void:
	if _groups_ready:
		return
	var status := 1 if _groups.is_empty() else debris.prepare_groups(_batches.values(), _groups)
	if status < 0:
		_reject("A reserved member was lost before activation")
	else:
		_groups_ready = status == 1
		if _groups_ready and publication_clock:
			publication_clock.prepared()


func _select_inputs() -> bool:
	if not _selected.is_empty() or _pending.is_empty():
		return true
	# After a repair, first reconcile all work that is already reserved.
	var sets := _graph.release_sets(_pending.keys())
	# Only the first component in a burst can pass a ready edit. Then
	# return to input order, including for continuously arriving strokes.
	var prefer_release := _burst_frame >= 0 and _in_flight.is_empty() and sets.size() > 1
	var scheduled := publication_clock and publication_clock.delay > 0
	if scheduled:
		prefer_release = false
	var choice := {}
	var least_tiles := 0
	var detaching := false
	var waiting := false
	for group: Dictionary in sets:
		# A terrain revision or repair can reopen a prepared component.
		# Revalidate its own reserved descendants, not unrelated inputs.
		if not _in_flight.is_empty() and not group.affected.has(_in_flight.keys()[0]):
			continue
		var ready := true
		var releases := false
		var tiles := 0
		for id: String in group.roots:
			var part := actor(id)
			if not part.field_ready():
				ready = false
				waiting = true
				break
			if prefer_release:
				releases = releases or part.reservation() != null
				tiles += part.volume.tiles_left()
		if not ready:
			# In a replay, a faster worker cannot pass an earlier request.
			if scheduled:
				return false
			continue
		if choice.is_empty():
			choice = group
			if not prefer_release:
				break
		if releases and (not detaching or tiles < least_tiles):
			choice = group
			detaching = true
			least_tiles = tiles
	if choice.is_empty():
		return false
	# The first completed edit may leave only a static stump. Give the
	# other workers one more poll, never an unbounded wait for a release.
	if prefer_release and waiting and not detaching and not _waited_for_release:
		_waited_for_release = true
		return false
	_burst_frame = -1
	_affected = choice.affected
	for id: String in choice.roots:
		_selected[id] = true
		var batch := actor(id).reservation()
		if detaching and batch and not batch.priority:
			batch.priority = true
			_promoted.append(batch)
	return true


func _plan_handoff() -> void:
	if not _ready_ids.is_empty():
		_prepare_groups()
		return
	if not _select_inputs():
		return
	var roots := {}
	var generation := _generation
	var slots := MAX_JOBS
	for id: String in _selected.keys():
		var part := actor(id)
		if not part.field_ready():
			if _in_flight.has(id):
				slots -= 1
				continue
			_invalidate_plan()
			return
		if not part.refresh_ground():
			_invalidate_plan()
			return
		if not part.release_only():
			roots[id] = part
			generation = maxi(generation, part.pending_generation())
		if part.required_slots() > 0 and not part.reservation():
			_reject("No room for the complete fracture. The previous structure was retained.")
			return
	if not _planned:
		_plan_generation = generation
		_falling.clear()
		var needed := {}
		if _preview_started == 0:
			_preview_started = Time.get_ticks_msec()
		if not _graph.stage_preview(roots, Actor.frame_budget_us):
			if Time.get_ticks_msec() - _preview_started > 5000:
				_reject("Could not measure a complete set of contacts")
			return
		_root_edits = roots
		_plan_contacts = _graph.contact_revision()
		var components := _graph.preview_groups(roots)
		for component in components:
			for id: String in component:
				needed[id] = true
				if not _pending.has(id):
					_falling.append(id)
				elif not _selected.has(id):
					_invalidate_plan()
					return
		for id: String in _in_flight.keys():
			if not needed.has(id):
				actor(id).cancel_publication()
				_in_flight.erase(id)
				_selected.erase(id)
				_pending.erase(id)
				_times.erase(id)
		_planned = true
		_recheck = false
		_stats.peak_queued = maxi(_stats.peak_queued, _pending.size() + _falling.size())
	if not _falling.is_empty():
		# Every dependent needs at least one slot. Never evict existing
		# material or leave an impossible reservation blocking the queue.
		if _falling.size() + MAX_JOBS - slots > debris.available_count():
			_capacity_frames += 1
			if _falling.size() > debris.max_bodies or _capacity_frames >= 3:
				_reject("Insufficient debris capacity for the connected structure")
			return
		for i in mini(_falling.size(), maxi(0, slots)):
			var id: String = _falling.pop_front()
			_in_flight[id] = true
			_selected[id] = true
			if not actor(id).release_supports(_plan_generation):
				_reject("Could not stage " + id)
				return
		return
	if _pending.is_empty():
		_forget_plan()
		if _drop_loose() or _drop_tipping():
			return
		if cascading:
			_assess_loads()
		if _load_queue.is_empty() and _overloads.is_empty() and not _waiting_slots:
			_generation = 0
		return
	for id: String in _selected:
		if not actor(id).held():
			return
	_batches.clear()
	# Authored order makes assembly membership independent of worker order.
	for id in _graph.ids:
		if _selected.has(id):
			_ready_ids.append(id)
			if actor(id).reservation():
				_batches[id] = actor(id).reservation()
	# A cut foundation can still carry its upper wall if a full
	# masonry bed survived. Loose chips cannot weld two neighbours.
	var falling_bodies := {}
	for id in _batches:
		if _in_flight.has(id) or actor(id).ground:
			falling_bodies[id] = _batches[id]
	_groups = _graph.body_groups(falling_bodies)
	_prepare_groups()


# No physics integration or callbacks run between installing the new bodies
# and dropping all old colliders. Notify observers only after the whole swap.
func _commit_handoff() -> void:
	if _ready_ids.is_empty() or not _groups_ready:
		return
	if publication_clock and publication_clock.now() < publication_clock.due(_root_edits.keys()):
		return
	for id in _ready_ids:
		var part := actor(id)
		if not is_instance_valid(part) or not part.is_inside_tree():
			_reject("A staged actor was removed")
			return
		if not part.refresh_ground():
			_invalidate_plan()
			return
		if not part.valid_publication():
			_reject("The prepared structure changed before activation")
			return
	if _plan_contacts != _graph.contact_revision() or not _graph.preview_ready(_root_edits):
		_reject("The structural inputs changed before activation")
		return
	var start := Time.get_ticks_usec()
	var participants := _ready_ids.duplicate()
	var tick := Engine.get_physics_frames()
	if not _batches.is_empty() and not debris.publish_all(_batches.values(), _groups):
		_reject("The debris reservation expired before activation")
		return
	_publishing = true
	# Commit the exact root snapshots used for the plan. Induced releases
	# update their empty fields during notification, after the swap.
	if _graph.commit_preview(_root_edits):
		_committed_contacts = _root_edits
	for id in participants:
		actor(id).install_publication()
		_pending.erase(id)
	_batch_stats.commits += 1
	_batch_stats.groups += _groups.size()
	for group in _groups:
		_batch_stats.largest_group = maxi(_batch_stats.largest_group, group.size())
	_batch_stats.max_skew = maxi(_batch_stats.max_skew, Engine.get_physics_frames() - tick)
	_batch_stats.max_queue_ticks = maxi(_batch_stats.max_queue_ticks, tick - _started_tick)
	if publication_clock:
		publication_clock.committed(_root_edits.keys(), participants)
	_batch_stats.last_members = participants
	_batch_stats.max_swap_us = maxi(_batch_stats.max_swap_us, Time.get_ticks_usec() - start)
	_forget_plan()
	for id in participants:
		var part := actor(id)
		if is_instance_valid(part):
			part.notify_publication()
			if part.is_busy():
				_schedule(id)
			else:
				_times.erase(id)
	_committed_contacts.clear()
	_publishing = false
	_batch_stats.max_commit_us = maxi(_batch_stats.max_commit_us, Time.get_ticks_usec() - start)


# The support graph lets go of whole pieces. A part of one can lose every
# joint while the rest still stands: the middle of a beam cut twice, or a half
# whose own lintel is gone. Look for such parts once the contacts are settled.
func _drop_loose() -> bool:
	var dropped := false
	var room := debris.available_count()
	for id: String in _graph.ids:
		var part := actor(id) if _edited.has(id) else null
		if not part or part.ground or _graph.is_gone(id):
			continue
		var joints := _graph.seats(id)
		var state := [part.volume.revision(), joints]
		if joints.is_empty() or _settled.get(id) == state:
			continue
		if part.volume.loose_samples(part.seats()) > 0:
			if room < part.max_fragments:
				_waiting_slots = maxi(_waiting_slots, part.max_fragments)
				continue
			if not part.release_loose(_generation):
				continue
			room -= part.max_fragments
			dropped = true
		_settled[id] = state
	return dropped


# A part can keep a joint and still have nothing under its weight: half of a
# beam, or a span without one of its piers. Whole pieces go with all that
# rests on them, through the same wave as after a cut.
func _drop_tipping() -> bool:
	if _edited.is_empty() or _balanced_at == _graph.contact_revision():
		return false
	# Try once for each state of the contacts. A release that comes through
	# changes them, and one that fails must not come back on every tick.
	_balanced_at = _graph.contact_revision()
	var tipping: Dictionary = _graph.tipping(debris.density)
	var room := debris.available_count()
	var whole: Array[String] = []
	var dropped := false
	for id: String in tipping:
		var part := actor(id)
		if tipping[id].is_empty():
			whole.append(id)
		elif room < part.max_fragments:
			_balanced_at = null
			_waiting_slots = maxi(_waiting_slots, part.max_fragments)
		elif part.release_loose(_generation, tipping[id]):
			room -= part.max_fragments
			dropped = true
	if dropped:
		return true
	var going: Array[String] = []
	for id in whole:
		var one: Array[String] = [id]
		if _slots_for(going + one) <= room:
			going.append(id)
			continue
		# More than the pool holds at all would never fit. It stays.
		var needed := _slots_for(one)
		if needed <= debris.max_bodies:
			_balanced_at = null
			_waiting_slots = maxi(_waiting_slots, needed)
	_graph.let_go(going)
	_recheck = not going.is_empty()
	return _recheck


# Neighbours can jam a piece where it was built, as two spans that lean on
# each other. It is a body now, but must not vanish from its place.
func _hangs(body: Debris.Body) -> bool:
	var built: Array = _graph.built_as(body.source_id)
	if built.is_empty() or body.mass < HANGING_SHARE * built[1] * debris.density:
		return false
	var center := body.center_of_mass
	return (body.global_transform * center).distance_to(built[0] * center) < HANGING_DISTANCE


func _slots_for(pieces: Array[String]) -> int:
	var needed := 0
	for group: Array in _graph.let_go(pieces):
		for id: String in group:
			needed += actor(id).max_fragments if _edited.has(id) else 1
	return needed


# Recompute the contact resultants once per settled wave. Carry a bounded
# number of uncached sections over to the next tick. Publish only a complete
# set, so actor order never gives the first pier an extra head start.
func _assess_loads() -> void:
	_loads = _graph.reactions(debris.density)
	_next_overloads.clear()
	_load_queue.assign(_edited.keys())
	_load_queue.sort()
	_load_queue.reverse()
	_continue_loads()


func _continue_loads() -> void:
	var budget := 4
	while not _load_queue.is_empty() and budget > 0:
		var id: String = _load_queue.pop_back()
		var part := actor(id)
		if _graph.is_gone(id) or not _loads.has(id) or not part:
			_ratios.erase(id)
			continue
		var force: Vector4 = _loads[id]
		var point := part.to_local(Vector3(force.x, force.y, force.z))
		var revision: int = part.volume.revision()
		var cached: Dictionary = _ratios.get(id, {})
		if cached.is_empty() or cached.revision != revision or cached.kg != force.w \
				or cached.point != point or cached.material != part.substrate() or cached.density != debris.density:
			budget -= 1
			cached = part.volume.section_stress(part.substrate(), debris.density_for(id), force.w, point)
			if cached.is_empty():
				_ratios.erase(id)
				_failure("Invalid section load on " + id)
				continue
			cached.merge({"revision": revision, "kg": force.w, "point": point,
				"material": part.substrate(), "density": debris.density})
			_ratios[id] = cached
		if cached.ratio <= 1.0:
			continue
		var delay := clampf(0.65 / sqrt(cached.ratio - 1.0), 0.18, 1.2)
		var strain := 0.0
		if _overloads.has(id) and _overloads[id].row == cached.row:
			strain = _overloads[id].strain
		_next_overloads[id] = {"kg": force.w, "point": point, "row": cached.row, "strain": strain, "delay": delay}
	if _load_queue.is_empty():
		_overloads = _next_overloads
		_next_overloads = {}
		if feedback:
			feedback.sync(self)
		_loads.clear()
		if _overloads.is_empty() and not _waiting_slots:
			_generation = 0


func _physics_process(delta: float) -> void:
	_commit_handoff()
	if not _resident or _restoring or _recheck or not _pending.is_empty() or not _falling.is_empty():
		return
	if not _load_queue.is_empty():
		_continue_loads()
		return
	if _waiting_slots and debris.available_count() >= _waiting_slots:
		_waiting_slots = 0
		_recheck = true
		return
	if not fire.active.is_empty():
		fire.advance(self)
		if not _pending.is_empty():
			return
	# All overloaded sections age together. Submit at most one fracture
	# before the contact graph is measured again, in stable source order.
	var selected := ""
	for id: String in _overloads:
		var item: Dictionary = _overloads[id]
		item.strain += delta / item.delay
		if feedback:
			feedback.progress(id, item.strain)
		if item.strain >= 1.0 and (selected.is_empty() or item.strain > _overloads[selected].strain):
			selected = id
	if selected.is_empty():
		return
	var part := actor(selected)
	if debris.available_count() < 3 + part.max_fragments:
		_waiting_slots = 3 + part.max_fragments
		_overloads.clear()
		if feedback:
			feedback.sync(self)
		return
	var failure: Dictionary = _overloads[selected]
	_overloads.erase(selected)
	_crushing = selected
	if not part.crush_overload(failure.kg, _generation, failure.point):
		_crushing = ""
		_recheck = true


## Optional, only during initial loading. Populate the shared Rust template
## cache without touching actor phases, support, terrain or the debris pool.
func warm_templates() -> void:
	if not _resident or _loading_error or not _pending.is_empty():
		return
	for i in range(_warming.size() - 1, -1, -1):
		var status := _warming[i].poll()
		if status != 0:
			_warmed += int(status == 1)
			_warming.remove_at(i)
	while _warming.size() < WARM_JOBS and _warm_index < _graph.ids.size():
		var id: String = _graph.ids[_warm_index]
		_warm_index += 1
		var part: MeshInstance3D = _pieces[id]
		var source := _graph.preparation_source(part.mesh, part.global_basis.get_scale(), id)
		if source and source.has_method("fork_preparation"):
			var field := source.fork_preparation(_pitch_of(part), MARGIN, true, true)
			if not field:
				break
			_warming.append(field)


func finish_warmup() -> Dictionary:
	var counts := {"attempted": _warm_index, "ready": _warmed, "outstanding": _warming.size()}
	_warming.clear()
	return counts


func _process(_delta: float) -> void:
	# Terrain consumes viewer changes in its process update. During
	# physics catch-up only the latest set can reach that update.
	var started := Time.get_ticks_usec()
	_track_ground()
	_batch_stats.max_track_us = maxi(_batch_stats.max_track_us, Time.get_ticks_usec() - started)
	if _resident and is_busy():
		_pump()
		if publication_clock and publication_clock.scheduled() and not _restoring:
			_catch_up()


# Only the fixed-step diagnostic can spend extra wall time. Advance hidden
# geometry, never physics, lifetime, contact dispatch or the final swap.
func _catch_up() -> void:
	if _groups_ready or _pending.is_empty() or _capacity_frames > 0:
		return
	var roots := _root_edits.keys() if _planned else [_pending.keys()[0]]
	var target := publication_clock.due(roots)
	if target < 0 or publication_clock.now() + 1 < target:
		return
	var start := Time.get_ticks_usec()
	var deadline := start + PublicationClock.EXTRA_BUDGET_US
	while not _groups_ready and not _pending.is_empty() and not _capacity_frames and Time.get_ticks_usec() < deadline:
		debris.advance_reservations(deadline)
		if Time.get_ticks_usec() >= deadline:
			break
		_pump()
		if not _groups_ready:
			OS.delay_usec(100)
	var end := Time.get_ticks_usec()
	publication_clock.charge(end - start, not _groups_ready and end >= deadline)


func snapshot() -> Dictionary:
	if not _resident:
		return _saved.duplicate(true)
	if is_busy() or _loading_error:
		return {}
	var objects := {}
	for id in _edited:
		var part := actor(id)
		var data := part.snapshot() if part else {}
		if data.is_empty():
			if _snapshot_blocker != str(id):
				_snapshot_blocker = str(id)
				push_warning("District snapshot waiting for edited object " + _snapshot_blocker)
			return {}
		objects[id] = data
	_snapshot_blocker = ""
	return {"version":1, "layout":_layout, "fracture_version":1, "fracture_seed":_pattern_seed,
		"fires":fire.active.duplicate(true), "objects":objects, "bodies":debris.snapshot(), "generation": _generation}


func _resolve(id: String) -> Dictionary:
	var part := actor(id)
	if not part:
		return {}
	return {"volume":part.volume, "materials":part.material_for, "layer":LAYER}


func restore(saved: Dictionary) -> bool:
	if is_busy() or not Structure.valid_pattern(saved):
		return false
	var generation = saved.get("generation", 0)
	if generation not in [0, 1, 2, 3, 4, 0.0, 1.0, 2.0, 3.0, 4.0]:
		return false
	var objects = saved.get("objects", {})
	var bodies = saved.get("bodies", [])
	if not saved.is_empty() and (saved.get("version") != 1 or Structure.layout_of(saved) != _layout \
			or not objects is Dictionary \
			or not bodies is Array or bodies.size() > debris.max_bodies or not Debris.State.valid_groups(bodies)):
		return false
	if not Combustion.valid(saved.get("fires", {}), objects):
		return false
	for id in objects:
		if not _pieces.has(id) or not objects[id] is Dictionary or not objects[id].get("delta") is String:
			return false
	for record in bodies:
		if not record is Dictionary or not objects.has(record.get("source_id")):
			return false
	fire.clear()
	_pattern_seed = int(saved.get("fracture_seed", _world_seed))
	for id: String in _actors:
		if is_instance_valid(_actors[id]):
			_actors[id].pattern_seed = maxi(1, (id.hash() ^ _pattern_seed) & 0xffffffff)
	_last_failure = {}
	if feedback:
		feedback.clear()
	_saved = saved.duplicate(true)
	_resident = true
	_restoring = true
	_generation = int(generation)
	_crushing = ""
	_loading_error = false
	citadel.visible = true
	_graph.clear()
	_aim_id = ""
	_overloads.clear()
	_ratios.clear()
	_settled.clear()
	_balanced_at = null
	_waiting_slots = 0
	_stats.crushed = 0
	_restore_bodies = bodies.duplicate(true)
	debris.clear()
	_stats.collapsed = 0
	for id: String in _graph.ids:
		if not _actors.has(id) or _edited.has(id) or objects.has(id):
			_load.append(id)
	_edited.clear()
	_stats.loads += 1
	return true


func _load_step() -> void:
	var start := Time.get_ticks_usec()
	while not _load.is_empty() and _pending.size() < MAX_JOBS:
		var id: String = _load.pop_front()
		if _actors.has(id):
			actor(id).free()
		var saved: Dictionary = _saved.get("objects", {}).get(id, {})
		# A piece with edits stays out of sight until they are back.
		_pieces[id].visible = saved.is_empty()
		_spawn(id, saved)
		if Time.get_ticks_usec() - start > 1400:
			return
	if not _pending.is_empty() or not _load.is_empty():
		return
	if not _restore_bodies.is_empty() and not _loading_error:
		if not _restore_batch:
			_restore_batch = debris.stage_restore(_restore_bodies, _resolve)
		if not _restore_batch or _restore_batch.cancelled:
			_failure("Could not stage saved fragments")
		elif not _restore_batch.ready():
			return
		elif not debris.publish(_restore_batch):
			debris.cancel(_restore_batch)
			_failure("Could not publish saved fragments")
	_restore_bodies = []
	_restore_batch = null
	_restoring = false
	if not _loading_error:
		for id: String in _edited:
			_dress(id)
		fire.resume(self, _saved.get("fires", {}))
		_saved.clear()
		_recheck = not _edited.is_empty()


func reset() -> void:
	restore({})


# Defer optional viewers during a flyby. Reuse the same cells as a cut
# and keep their demand independent of any currently falling objects.
func _approach_ground(eye: Vector3, now: int) -> void:
	if not _resident or _restoring or _loading_error or eye.distance_squared_to(CENTER) > 108.0 * 108.0:
		_nearby.clear()
		_approach = Vector3.INF
		_approach_at = -1
		return
	# Wait until the eye stays within one metre. Once installed, keep
	# the same cells through small steps to avoid repeated LOD changes.
	var radius := 1.0 if _approach_at >= 0 else 8.0
	if eye.distance_squared_to(_approach) >= radius * radius:
		_approach = eye
		_approach_at = now + 350
		_nearby.clear()
		return
	if _approach_at < 0 or now < _approach_at or is_busy():
		return
	_approach_at = -1
	var candidates := []
	for i in _graph.foundations:
		var id: String = _graph.ids[i]
		var piece: MeshInstance3D = _pieces[id]
		var distance := piece.global_position.distance_squared_to(eye)
		if distance <= 52.0 * 52.0 and not _graph.is_gone(id):
			candidates.append([distance, id])
	candidates.sort_custom(func(a, b): return a[0] < b[0])
	for i in mini(MAX_LOOKAHEAD, candidates.size()):
		_nearby.append(candidates[i][1])


# A moving player can hold a target steady. Use the existing pick to
# request collision for that footing without preparing an edit or caching
# a ground stamp. A cut still captures and validates its own terrain.
func stream(eye: Vector3, aimed_collider: Variant = null) -> void:
	var aimed := owner_of(aimed_collider) if aimed_collider and _terrain and can_edit() else null
	var id := aimed.debris_source_id if aimed and aimed.ground else ""
	if id != _aim_id:
		_aim_id = id
		_aim_since = Time.get_ticks_msec()
	if _terrain and OS.has_feature("android"):
		_approach_ground(eye, Time.get_ticks_msec())
	if is_busy() or _loading_error:
		return
	var distance := eye.distance_squared_to(CENTER)
	if _resident and distance > 435.0 * 435.0:
		var complete := snapshot()
		if complete.is_empty():
			return
		_saved = complete
		_resident = false
		fire.clear()
		if feedback:
			feedback.clear()
		_stats.unloads += 1
		debris.clear()
		for part in _actors.values():
			part.free()
		_actors.clear()
		citadel.visible = false
	elif not _resident and distance < 350.0 * 350.0:
		restore(_saved)
