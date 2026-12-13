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

var debris := Debris.new()
var citadel := Citadel.new()
var _graph := Structure.new()
var _pieces := {}
var _actors := {}
var _pending := {}
var _times := {}
var _edited := {}
var _falling: Array[String] = []
var _in_flight := {}
var _recheck := false
var _load: Array[String] = []
var _restoring := false
var _restore_bodies: Array = []
var _saved := {}
var _resident := true
var _loading_error := false
var _retries := {}
var _stats := {"peak_queued": 0, "edits": 0, "collapsed": 0, "prepared": 0, "cache_hits": 0,
	"failed": 0, "prepare_us": 0, "mesh_us": 0, "apply_us": 0, "collider_us": 0,
	"visible_us": 0, "unloads": 0, "loads": 0}


func setup(generator: VoxelGeneratorFjord, saved: Dictionary) -> void:
	add_child(citadel)
	citadel.setup(generator)
	for child in citadel.get_children():
		if child.has_meta("destructible"):
			_pieces[String(child.name)] = child
	_graph.build(_pieces)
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
	part.material_id = 1 + MATERIALS.find(source.get_meta("destructible"))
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
	return _restoring or _recheck or not _pending.is_empty() or not _falling.is_empty() \
		or not _in_flight.is_empty() or debris.is_busy()


func stats() -> Dictionary:
	var output := _stats.duplicate()
	output.merge({"active_bodies": debris.active_count(), "queued": _pending.size() + _falling.size(),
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


func _pump() -> void:
	var start := Time.get_ticks_usec()
	for id: String in _pending.keys():
		var part := actor(id)
		part.advance_work()
		if not part.is_busy():
			_pending.erase(id)
			_times.erase(id)
		if Time.get_ticks_usec() - start > 2400:
			break
	if _restoring:
		_load_step()
		return
	# Resolve one support wave only after the previous wave has published.
	if _recheck and _in_flight.is_empty() and _pending.is_empty():
		_recheck = false
		_falling = _graph.newly_unsupported()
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
		if not part.release_supports():
			_in_flight.erase(id)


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
	return {"version":1, "objects":objects, "bodies":debris.snapshot()}


func _resolve(id: String) -> Dictionary:
	var part := actor(id)
	if not part:
		return {}
	return {"volume":part.volume, "materials":part.material_for, "layer":LAYER}


func restore(saved: Dictionary) -> bool:
	if is_busy():
		return false
	var objects = saved.get("objects", {})
	var bodies = saved.get("bodies", [])
	if not saved.is_empty() and (saved.get("version") != 1 or not objects is Dictionary \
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
	_loading_error = false
	citadel.visible = true
	_graph.clear()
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
		_pieces[id].visible = true
		_spawn(id, _saved.get("objects", {}).get(id, {}))
		if Time.get_ticks_usec() - start > 1400:
			return
	if not _pending.is_empty() or not _load.is_empty():
		return
	if debris.is_busy():
		return
	if not _restore_bodies.is_empty():
		var item = _restore_bodies.pop_front()
		if not debris.restore([item], _resolve, true):
			_failure("Could not restore a saved fragment")
		return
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
