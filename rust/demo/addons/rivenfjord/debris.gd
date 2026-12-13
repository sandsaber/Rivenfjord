extends Node3D
## Pool for RivenVolume fragments and disconnected structural pieces. Put this
## under an unscaled world node. Keep source IDs stable across streaming loads.
## Actor batches share the install budget with the ordinary spawn queue.
const Body = preload("res://addons/rivenfjord/debris_body.gd")
const State = preload("res://addons/rivenfjord/debris_state.gd")

signal failed(reason: String)
signal retired(source_id: String, reason: String)
signal body_changed(source_id: String)

@export_range(1, 1024) var max_bodies := 64
@export_range(0, 3600, 1, "suffix:s") var lifetime := 90.0
@export_range(1, 256) var shape_budget := 32
@export_range(0, 256) var max_fragments := 8
@export_range(1, 1024) var min_samples := 4
@export_range(1, 64) var spawns_per_frame := 4
@export_range(1, 50000, 1, "suffix:us") var activation_budget_us := 1500
@export_range(1, 20000, 1, "suffix:kg/m³") var density := 1600.0
@export_flags_3d_physics var collision_mask := 0xffffffff
@export var threaded := true

# Prepared bodies remain frozen, invisible and outside all collision layers.
# Only the actor that owns a batch may publish it alongside its static tiles.
class Batch:
	var jobs: Array[Dictionary] = []
	var bodies: Array[Body] = []
	var cancelled := false

	func ready() -> bool:
		return not cancelled and bodies.size() == jobs.size()

	# Split a bounded impulse between the struck bodies by mass. Near-face
	# spall comes back out, deeper material travels through the opening.
	# Pieces released by lost support receive no artificial launch velocity.
	func disperse(point: Vector3, end: Vector3, radius: float, momentum: Vector3, count: int) -> void:
		if momentum.is_zero_approx() or count == 0:
			return
		var mass := 0.0
		for i in count:
			mass += bodies[i].mass
		var speed := minf(12.0, momentum.length() / mass)
		var axis := point.direction_to(end) if point != end else momentum.normalized()
		for i in count:
			var body := bodies[i]
			var offset := body.to_global(body.center_of_mass) - point
			var depth := axis.dot(offset)
			var radial := (offset - axis * depth).normalized()
			var normal := -axis if depth < radius * 0.98 else momentum.normalized()
			var velocity := (normal + radial * 0.25).normalized() * speed
			jobs[i].linear = velocity
			jobs[i].angular = (velocity.cross(offset) / maxf(0.01, radius * radius)).limit_length(5.0)


var _batches: Array[Batch] = []
var _staged := 0
var _active: Array[Body] = []
var _idle: Array[Body] = []
var _queued: Array[Dictionary] = []
var _shapes := {}
var _reserved := 0
var _editing := 0
var _evictions := 0
var _expired := 0
var _last_install_us := 0


func owns(collider: Object) -> bool:
	return collider is Body and collider.get_parent() == self and collider.volume != null and collider.visible


func active_count() -> int:
	return _active.size()


func available_count() -> int:
	return maxi(0, max_bodies - _active.size() - _queued.size() - _reserved - _staged)


func is_busy() -> bool:
	return _editing > 0 or _staged > 0 or not _queued.is_empty()


func stats() -> Dictionary:
	var asleep := 0
	for body in _active:
		asleep += int(body.sleeping)
	return {"active": _active.size(), "sleeping": asleep, "idle": _idle.size(),
		"queued": _queued.size(), "staged": _staged, "editing": _editing, "expired": _expired,
		"evictions": _evictions, "install_us": _last_install_us}


## Resolve every slot while the original actor is alive, including the cut
## and build slots which may first appear after the actor streams out.
func _palette(materials: Callable) -> Dictionary:
	var result := {}
	if materials.is_valid():
		var actor := materials.get_object()
		var count: int = actor.material_count() if actor and actor.has_method("material_count") else 1
		for i in range(-7, count):
			result[i] = materials.call(i)
	return result


func spawn(parts: Array, pose: Transform3D, materials: Callable, layer: int = 8,
		source_id: String = "") -> void:
	if not State.valid_pose(pose) or layer < 0 or layer > 0xffffffff:
		failed.emit("Debris needs a rigid world transform and a valid collision layer")
		return
	var colors := _palette(materials)
	var actor := materials.get_object() if materials.is_valid() else null
	var paint := 1
	if actor and "material_id" in actor:
		paint = clampi(actor.material_id, 1, 6)
	for part in parts:
		if not part is Object or not is_instance_valid(part) or not part.is_class("RivenVolume") \
				or not part.is_ready():
			failed.emit("Cannot queue incomplete debris")
			continue
		_queue({"volume": part, "pose": pose, "palette": colors, "layer": layer,
			"source_id": source_id, "remaining": maxf(0.0, lifetime), "paint": paint})


func stage(parts: Array, actor: Node3D, source_id: String, strikes: int) -> Batch:
	if parts.is_empty() or parts.size() > available_count() or not is_inside_tree() \
			or strikes < 0 or strikes > parts.size() or actor.layer < 0 or actor.layer > 0xffffffff \
			or not State.valid_pose(actor.global_transform):
		return null
	var batch := Batch.new()
	var colors := _palette(actor.material_for)
	for part in parts:
		if not part is Object or not is_instance_valid(part) or not part.is_class("RivenVolume") \
				or not part.is_ready() or part.solid_count() < 1:
			return null
		batch.jobs.append({"volume": part, "pose": actor.global_transform, "palette": colors,
			"layer": actor.layer, "source_id": source_id, "remaining": maxf(0.0, lifetime),
			"paint": clampi(actor.material_id, 1, 6), "impact_hull": batch.jobs.size() < strikes})
	_staged += parts.size()
	_batches.append(batch)
	return batch


func cancel(batch: Batch) -> void:
	if batch not in _batches:
		return
	_batches.erase(batch)
	_staged -= batch.jobs.size()
	batch.cancelled = true
	for body in batch.bodies:
		body.retire()
		_idle.append(body)


func publish(batch: Batch) -> bool:
	if batch not in _batches or not batch.ready() or _active.size() + _staged > max_bodies:
		return false
	_staged -= batch.jobs.size()
	_batches.erase(batch)
	for i in batch.jobs.size():
		_enable(batch.bodies[i], batch.jobs[i])
	return true


func _queue(job: Dictionary) -> void:
	# A caller can reserve enough space before cutting with available_count().
	# On overload, retire older bodies first and report every retirement.
	if _queued.size() >= maxi(1, max_bodies):
		var lost: Dictionary = _queued.pop_front()
		_evictions += 1
		retired.emit(lost.source_id, "budget")
	_queued.append(job)


func _retire(body: Body, reason: String) -> void:
	var id := body.source_id
	_active.erase(body)
	_reserved -= body.reserved
	_editing -= int(body.pending != null)
	body.retire()
	_idle.append(body)
	if reason == "budget":
		_evictions += 1
	elif reason == "expired":
		_expired += 1
	if reason != "clear":
		retired.emit(id, reason)


func _evict() -> bool:
	var candidate: Body
	for body in _active:
		if body.pending:
			continue
		if body.sleeping:
			candidate = body
			break
		if not candidate:
			candidate = body
	if not candidate:
		return false
	_retire(candidate, "budget")
	return true


func clear() -> void:
	while not _batches.is_empty():
		cancel(_batches.back())
	_queued.clear()
	while not _active.is_empty():
		_retire(_active.back(), "clear")


func _activate(job: Dictionary) -> void:
	var body := _install(job)
	if body:
		_enable(body, job)
		body_changed.emit(body.source_id)


func _install(job: Dictionary) -> Body:
	var part = job.volume
	var samples: int = part.solid_count()
	if samples == 0:
		return null
	# A whole structural piece may have had its tiles drained by a static actor.
	if part.tiles_left() == 0:
		part.invalidate_all()
		if not part.rebuild(false, -1, 0, 0, []) or part.poll() != 1:
			failed.emit(part.error_message())
			return null
	var body: Body
	if _idle.is_empty():
		body = Body.new()
		body.visible = false
		add_child(body)
	else:
		body = _idle.pop_back()
	body.source_id = job.source_id
	body.remaining = job.remaining
	body.paint = job.paint
	body.palette = job.palette
	body.global_transform = job.pose
	body.install(part, samples, shape_budget, density, _shapes, job.get("impact_hull", false))
	return body


func _enable(body: Body, job: Dictionary) -> void:
	body.collision_layer = job.layer
	body.collision_mask = collision_mask
	body.visible = true
	body.freeze = false
	body.set_motion(job.get("linear", Vector3.ZERO), job.get("angular", Vector3.ZERO),
		job.get("center", body.center_of_mass), job.get("sleeping", false))
	body.reset_physics_interpolation()
	_active.append(body)


## Contact is the result of PhysicsDirectSpaceState3D.intersect_ray().
func sculpt(contact: Dictionary, radius: float, add: bool) -> bool:
	if not contact.get("collider") is Object or not owns(contact.collider) \
			or not is_finite(radius) or radius <= 0.0:
		return false
	var body: Body = contact.collider
	if body.pending or not contact.get("position") is Vector3 or not contact.get("normal") is Vector3:
		return false
	var point: Vector3 = contact.position
	var normal: Vector3 = contact.normal
	if not point.is_finite() or not normal.is_normalized():
		return false
	# Edit a copy-on-write branch so a failed mesh job cannot change the
	# published collision, geometry or save state.
	var branch = body.volume.fork_edit()
	if not branch:
		return false
	var offset: float = branch.actual_pitch() * (0.5 if add else -0.5)
	var local := body.to_local(point + normal * offset)
	var changed: int = branch.edit(int(add), 0, local, Vector3.ONE * radius, Vector3.ZERO, body.paint, null)
	if changed <= 0:
		return false
	var slots := clampi(max_fragments, 0, available_count())
	if not branch.rebuild(threaded, 64, slots, min_samples, []):
		failed.emit(branch.error_message())
		return false
	body.pending = branch
	body.reserved = slots
	_reserved += slots
	_editing += 1
	return true


func _poll_edit(body: Body) -> void:
	var field = body.pending
	var status: int = field.poll()
	if status == 0:
		return
	body.pending = null
	_editing -= 1
	_reserved -= body.reserved
	body.reserved = 0
	if status < 0:
		failed.emit(field.error_message())
		return
	var old_center := body.center_of_mass
	var linear := body.linear_velocity
	var angular := body.angular_velocity
	for child in field.take_fragments():
		_queue({"volume": child, "pose": body.global_transform,
			"palette": body.palette, "layer": body.collision_layer,
			"source_id": body.source_id, "remaining": body.remaining, "paint": body.paint,
			"linear": linear, "angular": angular, "center": old_center})
	var samples: int = field.solid_count()
	if samples == 0:
		_retire(body, "destroyed")
		return
	body.install(field, samples, shape_budget, density, _shapes)
	body.set_motion(linear, angular, old_center, false)
	body_changed.emit(body.source_id)


func _process(delta: float) -> void:
	for i in range(_active.size() - 1, -1, -1):
		var body := _active[i]
		if body.pending:
			_poll_edit(body)
		elif body.remaining > 0:
			body.remaining -= delta
			if body.remaining <= 0:
				_retire(body, "expired")
	while _active.size() > maxi(1, max_bodies):
		if not _evict():
			break
	if _queued.is_empty() and _batches.is_empty():
		return
	var frame_start := Time.get_ticks_usec()
	for i in maxi(1, spawns_per_frame):
		var start := Time.get_ticks_usec()
		var pending: Batch
		for batch in _batches:
			if not batch.ready():
				pending = batch
				break
		if pending:
			var body := _install(pending.jobs[pending.bodies.size()])
			if body:
				pending.bodies.append(body)
			else:
				cancel(pending)
		elif _queued.is_empty() or _staged >= max_bodies:
			break
		elif _active.size() + _staged >= max_bodies and not _evict():
			break
		else:
			_activate(_queued.pop_front())
		_last_install_us = Time.get_ticks_usec() - start
		if Time.get_ticks_usec() - frame_start >= activation_budget_us:
			break


## Wait for is_busy() to clear before saving. Earlier calls signal failure
## and return an empty array which must not replace a previous save.
func snapshot() -> Array:
	if is_busy():
		failed.emit("Wait for debris jobs before saving")
		return []
	var result := []
	for body in _active:
		result.append(body.snapshot())
	return result


## Validate and rebuild the entire batch before altering the live pool.
## Set append to true to stream in another group without removing existing bodies.
func restore(saved: Array, source_resolver: Callable, append: bool = false) -> bool:
	if is_busy() or saved.size() > (available_count() if append else max_bodies):
		return false
	var batch: Array[Dictionary] = []
	for record in saved:
		var job := State.decode(record, source_resolver)
		if job.is_empty():
			return false
		job.palette = _palette(job.materials)
		job.erase("materials")
		batch.append(job)
	if not append:
		clear()
	for job in batch:
		_activate(job)
	return true
