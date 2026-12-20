extends Node3D
## Runtime for one streamable district. The intact architecture is cached.
## Damage fields, collision objects and debris are resident only near the player.
const Citadel = preload("citadel.gd")
const Structure = preload("structure.gd")
const Attachments = preload("attachments.gd")
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const Debris = preload("res://addons/rivenfjord/debris.gd")
const LAYER := 8
const CENTER := Vector3(-65, 24, -54)
const MATERIALS := ["stone", "wood", "brick", "concrete", "metal", "glass"]
const MAX_JOBS := 10

signal changed
signal failed(reason: String)

## Reference captures can isolate a fixed set of contacts.
var cascading := true
var debris := Debris.new()
var citadel := Citadel.new()
var _graph := Structure.new()
var _terrain: WeakRef
# Layout 1 keeps the original meshes so existing volume deltas still match.
var _layout := 2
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
var _ratios := {}
var _load: Array[String] = []
var _restoring := false
var _restore_bodies: Array = []
var _restore_batch: Debris.Batch
var _generation := 0
var _crushing := ""
var _saved := {}
var _resident := true
var _loading_error := false
var _retries := {}
var _stats := {"crushed": 0, "peak_queued": 0, "edits": 0, "collapsed": 0, "prepared": 0, "cache_hits": 0,
	"failed": 0, "prepare_us": 0, "mesh_us": 0, "apply_us": 0, "collider_us": 0,
	"visible_us": 0, "unloads": 0, "loads": 0}


func setup(generator: VoxelGeneratorFjord, saved: Dictionary, terrain: VoxelLodTerrain = null) -> void:
	if terrain:
		_terrain = weakref(terrain)
	# Only this district opts into structural contact tuning. The finer
	# budget matters on foundations whose lower face follows an SDF.
	debris.structural_bias = 0.005
	debris.shape_budget = 128
	add_child(citadel)
	if not saved.is_empty() and saved.get("layout", 1) in [1, 1.0]:
		_layout = 1
	citadel.setup(generator, _layout == 1)
	for child in citadel.get_children():
		if child.has_meta("destructible"):
			var id := String(child.name)
			_pieces[id] = child
			debris.substrates[id] = 1 + MATERIALS.find(child.get_meta("destructible"))
	_graph.build(_pieces, debris.substrates)
	debris.chain_depth = 2 if cascading else 0
	add_child(debris)
	debris.failed.connect(_failure)
	debris.body_changed.connect(_dress)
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
	part.pitch = 0.25
	part.margin = 2
	part.tiles_per_frame = 12
	part.apply_budget_us = 650
	part.material_id = debris.substrates[id]
	if source.get_meta("foundation", false):
		part.ground = _terrain
	part.structural_material = part.material_id
	if part.material_id == 1:
		part.interior_material = citadel.stone_core()
	part.min_samples = 12
	part.max_fragments = 4
	part.debris_pool = debris
	part.debris_source_id = id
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


## Every material a publication of the district draws: the outside of each
## piece, the core under the stone and the six finishes. Their shaders are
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
	add.call(citadel.stone_core())
	for id in range(1, 7):
		add.call(Actor.Effects.finish(id))
	return materials


# Keep collision residency independent of the camera. Share a small set
# of collision-only viewers across the district, including sleeping bodies.
func _hold_ground(point: Vector3, needed: Dictionary) -> void:
	var terrain := _terrain.get_ref() as VoxelLodTerrain
	if not terrain:
		return
	var cell := Vector3i((terrain.to_local(point) / 32.0).floor())
	needed[cell] = true
	if _collision_viewers.has(cell):
		return
	var viewer := VoxelViewer.new()
	viewer.requires_visuals = false
	viewer.requires_collisions = true
	viewer.position = Vector3(cell) * 32.0 + Vector3.ONE * 16.0
	viewer.view_distance = 48
	terrain.add_child(viewer)
	_collision_viewers[cell] = viewer


func _track_ground() -> void:
	if not _terrain or (_pending.is_empty() and debris.active_count() == 0 and _collision_viewers.is_empty()):
		return
	var needed := {}
	if _resident:
		for id: String in _pending:
			if actor(id).ground:
				_hold_ground(actor(id).global_position, needed)
		for body in debris.get_children():
			if debris.owns(body):
				var position_m: Vector3 = body.to_global(body.center_of_mass)
				_hold_ground(position_m, needed)
				if not body.sleeping:
					_hold_ground(position_m + body.linear_velocity * 0.5 + Vector3.DOWN * 5, needed)
	for cell: Vector3i in _collision_viewers.keys():
		if not needed.has(cell):
			if is_instance_valid(_collision_viewers[cell]):
				_collision_viewers[cell].queue_free()
			_collision_viewers.erase(cell)


func _exit_tree() -> void:
	_resident = false
	_track_ground()


func _schedule(id: String) -> void:
	if not _pending.has(id):
		_pending[id] = true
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
	if _in_flight.erase(id):
		_retries[id] = int(_retries.get(id, 0)) + 1
		_recheck = true
	_failure(id + " " + reason)


func _prepared(id: String) -> void:
	_stats.prepared += 1
	_stats.cache_hits += int(actor(id).stats().cache_hit)


func _published(id: String) -> void:
	var part := actor(id)
	_edited[id] = true
	_generation = maxi(_generation, part.last_generation)
	if _crushing == id:
		_stats.crushed += 1
		_crushing = ""
	_in_flight.erase(id)
	_retries.erase(id)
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


func _dress(id: String) -> void:
	if _restoring or not _actors.has(id) or not actor(id).volume:
		return
	var bodies := []
	for body in debris.get_children():
		if body.source_id == id and debris.owns(body):
			bodies.append(body)
	Attachments.attach(actor(id), bodies)


func _count_parts(parts: Array) -> void:
	_stats.collapsed += parts.size()


func actor(id: String) -> Actor:
	return _actors.get(id)


func owner_of(body: Variant) -> Actor:
	if is_instance_valid(body) and body is StaticBody3D and body.get_parent() is Actor:
		return body.get_parent()
	return null


func can_edit() -> bool:
	return _resident and not _restoring and not _loading_error


func owns(body: Variant) -> bool:
	return is_instance_valid(body) and (debris.owns(body) or owner_of(body) != null)


func is_busy() -> bool:
	return _restoring or _recheck or not _ground_edits.is_empty() or not _overloads.is_empty() or not _pending.is_empty() or not _falling.is_empty() \
		or not _in_flight.is_empty() or debris.is_busy()


func stats() -> Dictionary:
	var output := _stats.duplicate()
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
	# A stroke waits on no other publication, whatever its place in the queue.
	# The colliders a stroke deferred come after a stroke made in the meantime.
	var order: Array[String] = []
	var colliders: Array[String] = []
	var later: Array[String] = []
	for id: String in _pending:
		var part := actor(id)
		if not part.is_eager():
			later.append(id)
		elif part.is_colliding():
			colliders.append(id)
		else:
			order.append(id)
	order.append_array(colliders)
	order.append_array(later)
	for id: String in order:
		var part := actor(id)
		part.advance_work()
		if not part.is_busy():
			_pending.erase(id)
			_times.erase(id)
		# Every actor publishing in this frame gets its share of the budget,
		# and none starts a step that the frame has no time for.
		if Time.get_ticks_usec() - start > Actor.frame_budget_us or Actor.publishing_left_us() <= 0:
			break
	if _restoring:
		_load_step()
		return
	for id: String in _ground_edits.keys():
		if _pending.size() >= MAX_JOBS:
			return
		var part := actor(id)
		if not part.is_busy():
			_ground_edits.erase(id)
			if not _graph.is_gone(id):
				part.recheck_ground()
	# Resolve one support wave only after the previous wave has published.
	if _recheck and _in_flight.is_empty() and _pending.is_empty():
		_recheck = false
		_falling = _graph.newly_unsupported()
		if cascading and _falling.is_empty():
			_assess_loads()
		if _falling.is_empty() and _overloads.is_empty() and not _waiting_slots:
			_generation = 0
		_stats.peak_queued = maxi(_stats.peak_queued, _pending.size() + _falling.size())
	# Revalidate unsent requests when a new repair changes the support graph.
	if _pending.size() > _in_flight.size():
		return
	for i in mini(_falling.size(), 3):
		if _pending.size() >= MAX_JOBS:
			break
		var id: String = _falling.pop_front()
		var part := actor(id)
		if int(_retries.get(id, 0)) >= 3:
			_loading_error = true
			continue
		if part.is_busy():
			_falling.push_back(id)
			continue
		_in_flight[id] = true
		if not part.release_supports(_generation):
			_in_flight.erase(id)


# Recompute the support graph after a wave, then scan only changed volumes
# or those whose carried mass changed. Physics ticks only age overloaded posts.
func _assess_loads() -> void:
	var loads := _graph.carried(debris.density)
	var next := {}
	for id: String in _edited:
		var part := actor(id)
		if _graph.is_gone(id) or not loads.has(id):
			_ratios.erase(id)
			continue
		var carried: float = loads[id]
		var revision: int = part.volume.revision()
		var cached: Dictionary = _ratios.get(id, {})
		if cached.is_empty() or cached.revision != revision or cached.kg != carried \
				or cached.material != part.substrate() or cached.density != debris.density:
			cached = {"revision": revision, "kg": carried, "ratio": part.load_ratio(carried),
				"material": part.substrate(), "density": debris.density}
			_ratios[id] = cached
		if cached.ratio <= 1.0:
			continue
		var delay := clampf(0.65 / sqrt(cached.ratio - 1.0), 0.18, 1.2)
		if _overloads.has(id):
			delay = minf(delay, _overloads[id].remaining)
		next[id] = {"kg": carried, "remaining": delay}
	_overloads = next


func _physics_process(delta: float) -> void:
	_track_ground()
	if not _resident or _restoring or _recheck or not _pending.is_empty() or not _falling.is_empty():
		return
	if _waiting_slots and debris.available_count() >= _waiting_slots:
		_waiting_slots = 0
		_recheck = true
		return
	for id: String in _overloads:
		var item: Dictionary = _overloads[id]
		item.remaining -= delta
		if item.remaining > 0.0:
			continue
		var part := actor(id)
		# Reserve room for the crushed layer plus unsupported islands.
		# At capacity, allow saves and check again when space opens up.
		if debris.available_count() < 3 + part.max_fragments:
			_waiting_slots = 3 + part.max_fragments
			_overloads.clear()
			return
		_overloads.erase(id)
		_crushing = id
		if not part.crush_overload(item.kg, _generation):
			_crushing = ""
			_recheck = true
		return


func _process(_delta: float) -> void:
	if _resident and is_busy():
		_pump()


func snapshot() -> Dictionary:
	if not _resident:
		return _saved.duplicate(true)
	if is_busy() or _loading_error:
		return {}
	var objects := {}
	for id in _edited:
		var data := actor(id).snapshot()
		if data.is_empty():
			return {}
		objects[id] = data
	return {"version":1, "layout":_layout, "objects":objects, "bodies":debris.snapshot(), "generation": _generation}


func _resolve(id: String) -> Dictionary:
	var part := actor(id)
	if not part:
		return {}
	return {"volume":part.volume, "materials":part.material_for, "layer":LAYER}


func restore(saved: Dictionary) -> bool:
	if is_busy():
		return false
	var generation = saved.get("generation", 0)
	if generation not in [0, 1, 2, 3, 4, 0.0, 1.0, 2.0, 3.0, 4.0]:
		return false
	var objects = saved.get("objects", {})
	var bodies = saved.get("bodies", [])
	if not saved.is_empty() and (saved.get("version") != 1 or saved.get("layout", 1) != _layout \
			or not objects is Dictionary \
			or not bodies is Array or bodies.size() > debris.max_bodies):
		return false
	for id in objects:
		if not _pieces.has(id) or not objects[id] is Dictionary or not objects[id].get("delta") is String:
			return false
	for record in bodies:
		if not record is Dictionary or not objects.has(record.get("source_id")):
			return false
	_saved = saved.duplicate(true)
	_resident = true
	_restoring = true
	_generation = int(generation)
	_crushing = ""
	_loading_error = false
	citadel.visible = true
	_graph.clear()
	_overloads.clear()
	_ratios.clear()
	_waiting_slots = 0
	_stats.crushed = 0
	_retries.clear()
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
		_saved.clear()
		_recheck = not _edited.is_empty()


func reset() -> void:
	restore({})


func stream(eye: Vector3) -> void:
	if is_busy() or _loading_error:
		return
	var distance := eye.distance_squared_to(CENTER)
	if _resident and distance > 435.0 * 435.0:
		_saved = snapshot()
		if _saved.is_empty():
			return
		_resident = false
		_stats.unloads += 1
		debris.clear()
		for part in _actors.values():
			part.free()
		_actors.clear()
		citadel.visible = false
	elif not _resident and distance < 350.0 * 350.0:
		restore(_saved)
