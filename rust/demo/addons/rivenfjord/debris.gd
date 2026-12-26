extends Node3D
## Pool for RivenVolume fragments and disconnected structural pieces. Put this
## under an unscaled world node. Keep source IDs stable across streaming loads.
## Actor batches share the install budget with the ordinary spawn queue.
# Seconds until a kept body is asked about again.
const KEPT_FOR := 5.0
const Body = preload("res://addons/rivenfjord/debris_body.gd")
const State = preload("res://addons/rivenfjord/debris_state.gd")
const Assembly = preload("res://addons/rivenfjord/debris_assembly.gd")

signal failed(reason: String)
signal retired(source_id: String, reason: String)
signal body_changed(source_id: String)
signal hard_contact(point: Vector3, normal: Vector3, material: int, energy: float)
## New independent pieces. A replacement for a consumed parent already
## occupies one slot in the district publication count.
signal moving_split(additional: int)
signal secondary_hit(source_id: String, target_id: String, generation: int)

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
## Zero disables damage from moving debris. Each piece gets one contact.
@export_range(0, 4) var chain_depth := 0
@export_range(0.1, 4.0, 0.1) var secondary_radius := 1.1

## Answers for a body whether it must not vanish yet. One that is kept does not
## expire, and makes room only once no other body at rest is left.
var keeps: Callable

# Prepared bodies remain frozen, invisible and outside all collision layers.
# Only the actor that owns a batch may publish it alongside its static tiles.
class Batch:
	var jobs: Array[Dictionary] = []
	var bodies: Array[Body] = []
	var installing: Body
	var priority := false
	var rebuilding := false
	var cancelled := false

	func ready() -> bool:
		return not cancelled and bodies.size() == jobs.size()

	# A failing layer spreads laterally as the top drops by one pitch.
	func crumble(count: int, pitch: float) -> void:
		var center := Vector3.ZERO
		for i in count:
			center += bodies[i].center_of_mass
		center /= count
		for i in count:
			var offset := bodies[i].center_of_mass - center
			var axis := offset.normalized() if not offset.is_zero_approx() else Vector3.RIGHT
			jobs[i].linear = bodies[i].global_basis * axis * sqrt(2.0 * 9.81 * pitch)

	# Split a bounded impulse between the struck bodies by mass. Near-face
	# spall comes back out, deeper material travels through the opening.
	# Pieces released by lost support receive no artificial launch velocity.
	func disperse(point: Vector3, end: Vector3, radius: float, momentum: Vector3, count: int, energy_j: float) -> void:
		if momentum.is_zero_approx() or count == 0:
			return
		var mass := 0.0
		for i in count:
			mass += bodies[i].mass
		var kinetic := 0.0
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
			var spin: Vector3 = body.global_basis.transposed() * jobs[i].angular
			kinetic += 0.5 * (body.mass * velocity.length_squared() + body.inertia.dot(spin * spin))
		# A slow heavy body can transfer a large impulse into a tiny chip.
		# Limit both translation and rotation before enabling simulation.
		if kinetic > energy_j:
			var scale_down := sqrt(energy_j / kinetic)
			for i in count:
				jobs[i].linear *= scale_down
				jobs[i].angular *= scale_down


## Source IDs resolve through the same map for new, edited and restored
## bodies. An empty map preserves the uniform-density pool policy.
var substrates: Dictionary[String, int] = {}
var structural_bias := 0.0
var foundation_areas: Dictionary[String, float] = {}
var terrain_mask := 0


func density_for(source_id: String) -> float:
	var material: int = substrates.get(source_id, 0)
	if material == 0:
		return density
	return density * float(ClassDB.class_call_static("RivenVolume", "material_density_scale", material))


## Configure before activating bodies. Reapply the same options on restore.
@export var control_contacts := false
@export var filter_chips := false
const ContactLog = preload("res://addons/rivenfjord/contact_log.gd")
var contact_log: ContactLog
var _chips := {}
var _chip_pairs := 0
var _pending_hit := {}
var _contact_slots := 0
var _contacts := {}
# Opt in to impacts outside fracture actors. Never mutate the scene in
# _integrate_forces. The owner resolves ground and other editable surfaces.
var surface_hit: Callable
var _collisions := {}
var _secondary_hits := 0
var _batches: Array[Batch] = []
var _priority_turns := 0
var _staged := 0
## Opt in before spawning. Other projects retain the direct mesh children.
var interpolate_visuals := false
var _contact_cue := {}
var _active: Array[Body] = []
var _assemblies: Array[Assembly] = []
var _breaking := {}
var _repartitioning := false
var _splits := 0
var _retained_groups := 0
var _max_split_us := 0
var _assembly_serial := 0
var _prepared_batches := []
var _prepared_groups := []
var _prepared_jobs := {}
var _prepared_hosts: Array[Assembly] = []
var _idle: Array[Body] = []
var _queued: Array[Dictionary] = []
var _shapes := {}
var _reserved := 0
var _editing := 0
var _evictions := 0
var _expired := 0
var _last_install_us := 0
var _closing := false


func _notification(what: int) -> void:
	if what == NOTIFICATION_PREDELETE:
		# The bodies go with the pool: none of them is lost.
		_closing = true


func owns(collider: Object) -> bool:
	return is_instance_valid(collider) and ((collider is Body and collider in _active) \
		or (collider is Assembly and collider in _assemblies))


func members() -> Array[Body]:
	return _active.duplicate()


func physical_body(body: Body) -> RigidBody3D:
	return body.assembly if is_instance_valid(body.assembly) else body


func member_velocity(body: Body) -> Vector3:
	var host := physical_body(body)
	return host.linear_velocity + host.angular_velocity.cross(body.to_global(body.center_of_mass)
		- host.to_global(host.center_of_mass))


func source_ids(collider: Object) -> Array[String]:
	var result: Array[String] = []
	if collider is Assembly and owns(collider):
		for body in collider.members:
			if body.source_id not in result:
				result.append(body.source_id)
	elif collider is Body and owns(collider):
		result.append(collider.source_id)
	return result


func member_at_contact(contact: Dictionary) -> Body:
	var collider = contact.get("collider")
	if not collider is Object or not owns(collider):
		return null
	if collider is Assembly:
		var index = contact.get("shape")
		return collider.member_for_shape(index) if index is int else null
	return collider


func active_count() -> int:
	return _active.size()


func available_count(for_actor: Node = null) -> int:
	var held := _contact_slots
	if for_actor and _pending_hit.get("id") == for_actor.get_instance_id():
		held = 0
	return maxi(0, max_bodies - _active.size() - _queued.size() - _reserved - _staged - held)


## Retire bodies at rest, the lightest first and kept ones last, until `slots`
## are free or none is left at rest. Call it before a hit that should not be refused for what
## earlier ones left behind. Moving bodies, edited ones and `struck` stay.
## Returns the free slots.
func make_room(slots: int, struck: Body = null) -> int:
	if available_count() >= slots or is_busy():
		return available_count()
	var resting: Array[Body] = []
	for body in _active:
		if body != struck and not body.pending and physical_body(body).sleeping \
				and not (struck and body.assembly and body.assembly == struck.assembly):
			resting.append(body)
	resting.sort_custom(func(a: Body, b: Body) -> bool: return a.mass < b.mass)
	if keeps.is_valid():
		var kept := resting.filter(keeps)
		resting = resting.filter(func(body: Body) -> bool: return not kept.has(body))
		resting.append_array(kept)
	for body in resting:
		if available_count() >= slots:
			break
		_retire(body, "budget")
	return available_count()


func is_busy() -> bool:
	return _editing > 0 or _other_work()


func _other_work() -> bool:
	return _repartitioning or _staged > 0 or not _queued.is_empty() or not _contacts.is_empty() \
		or not _collisions.is_empty() or not _pending_hit.is_empty() or not _breaking.is_empty()


func stats() -> Dictionary:
	var asleep := 0
	for body in _active:
		asleep += int(physical_body(body).sleeping)
	return {"chip_pairs": _chip_pairs, "active": _active.size(), "sleeping": asleep, "idle": _idle.size(),
		"assemblies": _assemblies.size(),
		"splits": _splits, "retained_groups": _retained_groups, "max_split_us": _max_split_us,
		"contacts": _contacts.size() + _collisions.size(), "secondary_hits": _secondary_hits,
		"queued": _queued.size(), "staged": _staged, "editing": _editing, "expired": _expired,
		"evictions": _evictions, "install_us": _last_install_us}


## Resolve every slot while the original actor is alive, including the cut
## and build slots which may first appear after the actor streams out.
func _palette(materials: Callable) -> Dictionary:
	var result := {}
	if materials.is_valid():
		var actor := materials.get_object()
		var count: int = actor.material_count() if actor and actor.has_method("material_count") else 1
		for i in range(-8, count):
			result[i] = materials.call(i)
	return result


func spawn(parts: Array, pose: Transform3D, materials: Callable, layer: int = 8,
		source_id: String = "", generation: int = 0) -> void:
	if not State.valid_pose(pose) or layer < 0 or layer > 0xffffffff or generation < 0 or generation > 4:
		failed.emit("Debris needs a rigid world transform and a valid collision layer")
		return
	var colors := _palette(materials)
	var actor := materials.get_object() if materials.is_valid() else null
	var paint := 1
	if actor and "material_id" in actor:
		paint = clampi(actor.material_id, 1, 7)
	for part in parts:
		if not part is Object or not is_instance_valid(part) or not part.is_class("RivenVolume") \
				or not part.is_ready():
			failed.emit("Cannot queue incomplete debris")
			continue
		_queue({"volume": part, "pose": pose, "palette": colors, "layer": layer,
			"source_id": source_id, "remaining": maxf(0.0, lifetime), "paint": paint, "generation": generation})


func stage(parts: Array, actor: Node3D, source_id: String, strikes: int, generation: int = 0,
		authored := false) -> Batch:
	if _pending_hit.get("id") == actor.get_instance_id():
		_contact_slots = 0
	if parts.is_empty() or parts.size() > available_count() or not is_inside_tree() \
			or generation < 0 or generation > 4 or strikes < 0 or strikes > parts.size() or actor.layer < 0 or actor.layer > 0xffffffff \
			or not State.valid_pose(actor.global_transform):
		return null
	var batch := Batch.new()
	batch.priority = actor.has_method("release_only") and actor.release_only()
	var colors := _palette(actor.material_for)
	for part in parts:
		if not part is Object or not is_instance_valid(part) or not part.is_class("RivenVolume") \
				or not part.is_ready() or part.solid_count() < 1:
			return null
		batch.jobs.append({"volume": part, "pose": actor.global_transform, "palette": colors, "authored": authored,
			"layer": actor.layer, "source_id": source_id, "remaining": maxf(0.0, lifetime),
			"paint": clampi(actor.material_id, 1, 7), "impact_hull": batch.jobs.size() < strikes,
			"generation": generation})
	_staged += parts.size()
	_batches.append(batch)
	return batch


func cancel(batch: Batch) -> void:
	if batch not in _batches:
		return
	if batch in _prepared_batches:
		discard_groups()
	_batches.erase(batch)
	_staged -= batch.jobs.size()
	batch.cancelled = true
	if is_instance_valid(batch.installing):
		batch.installing.retire()
		_idle.append(batch.installing)
		batch.installing = null
	for body in batch.bodies:
		body.retire()
		_idle.append(body)


func publish(batch: Batch) -> bool:
	return publish_all([batch], [])


func can_publish_all(batches: Array) -> bool:
	var seen := {}
	if batches.is_empty() or _active.size() + _staged > max_bodies:
		return false
	for batch in batches:
		if not batch is Batch or batch not in _batches or not batch.ready() or seen.has(batch):
			return false
		seen[batch] = true
	return true


func _restore_groups(jobs: Array, bodies: Array) -> Array:
	var tokens := {}
	var slots := {}
	for i in jobs.size():
		var token: String = jobs[i].get("assembly", "")
		if not token.is_empty():
			if not tokens.has(token):
				tokens[token] = []
			tokens[token].append(bodies[i])
			if jobs[i].has("joint_slot"):
				slots[bodies[i]] = jobs[i].joint_slot
	var result := []
	for group in tokens.values():
		if group.size() > 1:
			if slots.has(group[0]):
				group.sort_custom(func(a, b): return slots[a] < slots[b])
			result.append(group)
	return result


func _valid_groups(groups: Array, jobs: Dictionary) -> bool:
	var assigned := {}
	for group in groups:
		if not group is Array or group.size() < 2:
			return false
		var layer := -1
		var linked := 0
		for body in group:
			if not body is Body or not jobs.has(body) or assigned.has(body):
				return false
			if body._hull:
				return false
			if layer != -1 and jobs[body].layer != layer:
				return false
			if jobs[body].has("joints"):
				if not jobs[body].joints is PackedInt32Array:
					return false
				linked += 1
			layer = jobs[body].layer
			assigned[body] = true
		if linked != 0 and linked != group.size():
			return false
	return true


func _publication(batches: Array, groups: Array) -> Dictionary:
	if not can_publish_all(batches):
		return {}
	var jobs := {}
	var restored := []
	for batch: Batch in batches:
		for i in batch.jobs.size():
			jobs[batch.bodies[i]] = batch.jobs[i].duplicate()
		restored.append_array(_restore_groups(batch.jobs, batch.bodies))
	var all_groups := groups + restored
	if not _valid_groups(all_groups, jobs):
		return {}
	return {"jobs": jobs, "groups": all_groups}


func _matches_plan(batches: Array, plan: Dictionary) -> bool:
	return _prepared_batches == batches and _prepared_groups == plan.groups and _prepared_jobs == plan.jobs


func _prepared_ready() -> bool:
	return _prepared_hosts.size() == _prepared_groups.size() \
		and (_prepared_hosts.is_empty() or _prepared_hosts.back().ready())


## Validate and install compound geometry under the ordinary activation
## budget, leaving all source and replacement colliders unpublished.
## -1 means the reservation is invalid, 0 means more work, 1 means ready.
func prepare_groups(batches: Array, groups: Array) -> int:
	var plan := _publication(batches, groups)
	if plan.is_empty():
		discard_groups()
		return -1
	if not _matches_plan(batches, plan):
		discard_groups()
		_prepared_batches = batches.duplicate()
		_prepared_groups = plan.groups.duplicate(true)
		_prepared_jobs = plan.jobs
	var frame_start := Time.get_ticks_usec()
	for i in maxi(1, spawns_per_frame):
		if _prepared_ready():
			return 1
		var start := Time.get_ticks_usec()
		var host: Assembly
		if _prepared_hosts.is_empty() or _prepared_hosts.back().ready():
			host = _new_host(_prepared_groups[_prepared_hosts.size()], _prepared_jobs)
			_prepared_hosts.append(host)
		else:
			host = _prepared_hosts.back()
		host.prepare_next()
		_last_install_us = Time.get_ticks_usec() - start
		if Time.get_ticks_usec() - frame_start >= activation_budget_us:
			break
	return int(_prepared_ready())


func _new_host(group: Array, jobs: Dictionary) -> Assembly:
	var host := Assembly.new()
	add_child(host)
	_assembly_serial += 1
	host.prepare(group, jobs, self, str(_assembly_serial))
	return host


func _build_hosts(groups: Array, jobs: Dictionary) -> Array[Assembly]:
	var result: Array[Assembly] = []
	for group in groups:
		var host := _new_host(group, jobs)
		while not host.ready():
			host.prepare_next()
		result.append(host)
	return result


func _take_prepared() -> Array[Assembly]:
	var result := _prepared_hosts
	_prepared_hosts = []
	_prepared_batches.clear()
	_prepared_groups.clear()
	_prepared_jobs.clear()
	return result


func discard_groups() -> void:
	_discard_prepared()


func _discard_prepared(except_host: Assembly = null, except_body: Body = null) -> void:
	for host in _take_prepared():
		if host == except_host or not is_instance_valid(host) or host.deleting:
			continue
		for body in host.members:
			if body != except_body and is_instance_valid(body) and body.assembly == host:
				body.leave_staged_assembly()
		host.members.clear()
		host.queue_free()


func _activate_plan(jobs: Dictionary, hosts: Array[Assembly]) -> void:
	for body: Body in jobs:
		var job: Dictionary = jobs[body]
		if is_instance_valid(body.assembly):
			body.generation = job.get("generation", 0)
			body.spent = job.get("spent", false)
			_active.append(body)
		else:
			_enable(body, job)
	for host in hosts:
		host.activate()
		_assemblies.append(host)


## Validate every reservation and group before enabling any collider. The
## district uses the same boundary to turn off all replaced static tiles.
func publish_all(batches: Array, groups: Array) -> bool:
	var plan := _publication(batches, groups)
	if plan.is_empty():
		discard_groups()
		return false
	var hosts: Array[Assembly]
	if _matches_plan(batches, plan) and _prepared_ready():
		hosts = _take_prepared()
	else:
		discard_groups()
		hosts = _build_hosts(plan.groups, plan.jobs)
	for batch: Batch in batches:
		_staged -= batch.jobs.size()
		_batches.erase(batch)
	_activate_plan(plan.jobs, hosts)
	return true


func queue_assembly_break(host: Assembly, struck: Body = null) -> void:
	if host not in _assemblies or (struck and struck.assembly != host):
		return
	if not _breaking.has(host):
		_breaking[host] = {}
	if struck:
		_breaking[host][struck] = true
	else:
		# Explicit whole-assembly requests from older callers.
		for body in host.members:
			_breaking[host][body] = true


# Queue only the loaded edge. A conventional member strike can still
# remove its incident edges in the same handoff.
func queue_seam_break(host: Assembly, index: int) -> void:
	if host not in _assemblies or not host.landing or index < 0 or index + 1 >= host.joints.size() \
			or not host.joints[index].has(index + 1):
		return
	if not _breaking.has(host):
		_breaking[host] = {}
	_breaking[host][Vector2i(index, index + 1)] = true


func can_break_connection(body: Body, delivered_mass: float, speed: float, bed_area := 0.0) -> bool:
	var material: int = substrates.get(body.source_id, 0)
	if material == 0:
		material = body.paint
	var response: Dictionary = ClassDB.class_call_static("RivenVolume", "impact_response",
		material, delivered_mass, speed, 64.0 if bed_area > 0 else secondary_radius)
	if response.is_empty():
		return false
	# A broad foundation joint parts when the impact can crush one
	# layer across the joint. Local spalling alone leaves the bed intact.
	return bed_area <= 0.0 or pow(response.radius, 3) >= bed_area * body.volume.actual_pitch()


## No extra impulse is added. Releasing every source at its current center
## with the host's rigid velocity field preserves linear and angular momentum.
func _part_joints(host: Assembly, struck: Dictionary) -> void:
	if host not in _assemblies or host.deleting:
		return
	_repartitioning = true
	var start := Time.get_ticks_usec()
	_rebuild_components(host, struck)
	_max_split_us = maxi(_max_split_us, Time.get_ticks_usec() - start)
	_splits += 1
	_repartitioning = false


func _rebuild_components(host: Assembly, struck: Dictionary) -> void:
	if host.joints.is_empty() or host.members.size() == 2:
		_separate(host)
		return
	var broken := PackedInt32Array()
	var links := PackedInt32Array()
	for i in host.members.size():
		if struck.has(host.members[i]):
			broken.append(i)
		for other in host.joints[i]:
			if struck.has(Vector2i(i, other)):
				continue
			links.append(i)
			links.append(other)
	var groups: Array = ClassDB.class_call_static("RivenVolume", "joint_components",
		host.members.size(), links, broken)
	if groups.is_empty() or groups.size() == host.members.size():
		_separate(host)
		return
	var jobs := {}
	var connected := []
	var free_parts: Array[Body] = []
	var spin := host.angular_velocity
	var asleep := host.sleeping
	for group: PackedInt32Array in groups:
		var remap := {}
		for i in group.size():
			remap[group[i]] = i
		var parts: Array[Body] = []
		for i in group:
			var body := host.members[i]
			var neighbours := PackedInt32Array()
			for other in host.joints[i]:
				if remap.has(other) and not struck.has(Vector2i(i, other)):
					neighbours.append(remap[other])
			jobs[body] = {"linear": host.velocity_at(body.to_global(body.center_of_mass)),
				"angular": spin, "sleeping": asleep, "layer": host.collision_layer, "joints": neighbours}
			parts.append(body)
		if group.size() == 1:
			free_parts.append(parts[0])
		else:
			connected.append(parts)
	# All replacements use the same poses. Children stay frozen on layer
	# zero while their shape owners are copied to the new rigid hosts.
	_assemblies.erase(host)
	_breaking.erase(host)
	host.freeze = true
	host.collision_layer = 0
	host.collision_mask = 0
	for parts in connected:
		for body: Body in parts:
			body.restore_shape_owners()
	var replacements := _build_hosts(connected, jobs)
	_retained_groups += replacements.size()
	for body in free_parts:
		body.leave_assembly(jobs[body].linear, spin, asleep)
	host.members.clear()
	host.queue_free()
	for replacement in replacements:
		replacement.activate()
		_assemblies.append(replacement)


func _separate(host: Assembly, except: Body = null) -> void:
	if host not in _assemblies or host.deleting:
		return
	_assemblies.erase(host)
	_breaking.erase(host)
	var asleep := host.sleeping
	var angular := host.angular_velocity
	var linear := host.linear_velocity
	var center := host.to_global(host.center_of_mass)
	host.freeze = true
	host.collision_layer = 0
	host.collision_mask = 0
	for body in host.members:
		if body != except and is_instance_valid(body):
			body.leave_assembly(linear + angular.cross(body.to_global(body.center_of_mass) - center), angular, asleep)
	host.members.clear()
	host.queue_free()


func forget_assembly(host: Assembly) -> void:
	if not _closing:
		if host in _prepared_hosts:
			_discard_prepared(host)
		_assemblies.erase(host)
		_breaking.erase(host)


func _physics_process(_delta: float) -> void:
	for host in _breaking.keys():
		if _breaking.has(host):
			_part_joints(host, _breaking[host])


func _queue(job: Dictionary) -> void:
	# A caller can reserve enough space before cutting with available_count().
	# On overload, retire older bodies first and report every retirement.
	if _queued.size() >= maxi(1, max_bodies):
		var lost: Dictionary = _queued.pop_front()
		_evictions += 1
		retired.emit(lost.source_id, "budget")
	_queued.append(job)


func _retire(body: Body, reason: String) -> void:
	_remove_chip(body)
	if is_instance_valid(body.assembly):
		_separate(body.assembly)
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


## A body freed outside the pool tells while its state can still be read.
## Its reservation, its pending edit and its place in a batch leave with it.
func forget(body: Body) -> void:
	if _closing:
		return
	_remove_chip(body)
	_idle.erase(body)
	for batch in _batches.duplicate():
		if not batch.cancelled and (body in batch.bodies or body == batch.installing):
			# What was staged with it cannot publish. The owner rolls back.
			if batch in _prepared_batches:
				_discard_prepared(null, body)
			batch.bodies.erase(body)
			if body == batch.installing:
				batch.installing = null
			cancel(batch)
	if body in _active:
		if is_instance_valid(body.assembly):
			_separate(body.assembly, body)
		var id: String = body.source_id
		_active.erase(body)
		_reserved -= body.reserved
		_editing -= int(body.pending != null)
		retired.emit(id, "freed")


func _evict() -> bool:
	var candidate: Body
	for body in _active:
		if body.pending:
			continue
		if physical_body(body).sleeping:
			candidate = body
			break
		if not candidate:
			candidate = body
	if not candidate:
		return false
	_retire(candidate, "budget")
	return true


func clear() -> void:
	_contact_cue.clear()
	discard_groups()
	_priority_turns = 0
	for hit: Dictionary in _contacts.values():
		_record("actor", "cancelled", hit)
	for hit: Dictionary in _collisions.values():
		_record("pair", "cancelled", hit)
	if not _pending_hit.is_empty():
		_record("actor", "cancelled", _pending_hit)
	_contacts.clear()
	_collisions.clear()
	_contact_slots = 0
	if not _pending_hit.is_empty():
		var target = instance_from_id(_pending_hit.id)
		_pending_hit = {}
		if is_instance_valid(target):
			target.cancel_contact(self)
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
	if part.tiles_left() == 0 and not job.get("authored", false):
		part.invalidate_all()
		if not part.rebuild(false, -1, 0, 0, []) or part.poll() != 1:
			failed.emit(part.error_message())
			return null
	var body := _take_body(job)
	body.install(part, samples, shape_budget, density, _shapes, job.get("impact_hull", false),
		substrates.get(body.source_id, 0), structural_bias)
	return body


func _take_body(job: Dictionary) -> Body:
	var body: Body
	if _idle.is_empty():
		body = Body.new()
		body.pool = self
		body.visible = false
		add_child(body)
	else:
		body = _idle.pop_back()
	body.lease += 1
	body.source_id = job.source_id
	body.contact_heard = false
	body.remaining = job.remaining
	body.paint = job.paint
	body.palette = job.palette
	body.global_transform = job.pose
	return body


## Both priority classes stay FIFO. A waiting ordinary batch gets at
## least every fourth install turn even during consecutive releases.
func _next_batch() -> Batch:
	var ordinary: Batch
	var priority: Batch
	for batch in _batches:
		if batch.ready():
			continue
		if batch.priority:
			if not priority:
				priority = batch
		elif not ordinary:
			ordinary = batch
		if ordinary and priority:
			break
	if priority and (not ordinary or _priority_turns < 3):
		_priority_turns = mini(_priority_turns + 1, 3)
		return priority
	_priority_turns = 0
	return ordinary


## A replay may give a staged batch extra preparation time before the
## next physics step. Never dispatch contacts or activate live bodies here.
func advance_reservations(deadline: int) -> void:
	var batch := _next_batch()
	if batch:
		_advance_batch(batch, deadline)


## A batch's current body is not in bodies until its archive, uploads,
## contact geometry and physics space are all prepared.
func _advance_batch(batch: Batch, deadline: int) -> bool:
	var index := batch.bodies.size()
	var job := batch.jobs[index]
	if not batch.installing:
		if job.has("record"):
			job = _decode(job.record, job.resolver)
			if batch.cancelled:
				return true
			if job.is_empty():
				cancel(batch)
				return true
			batch.jobs[index] = job
			if Time.get_ticks_usec() >= deadline:
				return false
		var part = job.volume
		if not batch.rebuilding and part.tiles_left() == 0 and not job.get("authored", false):
			part.invalidate_all()
			if not part.rebuild(threaded, -1, 0, 0, []):
				cancel(batch)
				failed.emit(part.error_message())
				return true
			batch.rebuilding = true
		if batch.rebuilding:
			var status: int = part.poll()
			if status == 0:
				return false
			batch.rebuilding = false
			if status != 1:
				cancel(batch)
				failed.emit(part.error_message())
				return true
		var samples: int = part.solid_count()
		if samples <= 0:
			cancel(batch)
			return true
		batch.installing = _take_body(job)
		batch.installing.begin_install(part, samples, shape_budget, density, _shapes,
			job.get("impact_hull", false), substrates.get(job.source_id, 0), structural_bias, true)
		if Time.get_ticks_usec() >= deadline:
			return false
	while true:
		if batch.installing.advance_install():
			batch.bodies.append(batch.installing)
			batch.installing = null
			return true
		if Time.get_ticks_usec() >= deadline:
			return false
	return false


# Only independent, convex impact pieces from the same named source.
# The two limits cover both dense stone and low-density timber.
func _register_chip(body: Body) -> void:
	if not (filter_chips or contact_log) or not body._hull or body.source_id.is_empty() or body.mass > 800.0:
		return
	var pitch: float = body.volume.actual_pitch()
	if body.volume.solid_count() * pitch * pitch * pitch > 0.5:
		return
	var peers: Array[Body] = []
	for other: Body in _chips:
		if other.source_id != body.source_id:
			continue
		if filter_chips:
			body.add_collision_exception_with(other)
			other.add_collision_exception_with(body)
			_chips[other].append(body)
			peers.append(other)
		_chip_pairs += 1
	_chips[body] = peers


func _remove_chip(body: Body) -> void:
	if not _chips.has(body):
		return
	for other: Body in _chips[body]:
		other.remove_collision_exception_with(body)
		body.remove_collision_exception_with(other)
		_chips[other].erase(body)
	_chips.erase(body)


func _enable(body: Body, job: Dictionary) -> void:
	body.collision_layer = job.layer
	body.collision_mask = collision_mask
	body.visible = true
	body.freeze = false
	body.set_motion(job.get("linear", Vector3.ZERO), job.get("angular", Vector3.ZERO),
		job.get("center", body.center_of_mass), job.get("sleeping", false))
	body.arm(job.get("generation", 0), job.get("spent", false), chain_depth)
	body.reset_visual()
	_register_chip(body)
	_active.append(body)


## Contact is the result of PhysicsDirectSpaceState3D.intersect_ray().
func sculpt(contact: Dictionary, radius: float, add: bool, material := 0) -> bool:
	if not contact.get("collider") is Object or not owns(contact.collider) \
			or not is_finite(radius) or radius <= 0.0:
		return false
	var body := member_at_contact(contact)
	if not body or body.pending or not contact.get("position") is Vector3 or not contact.get("normal") is Vector3:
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
	var paint: int = material if add and material else body.paint
	var changed: int = branch.edit(int(add), 0, local, Vector3.ONE * radius, Vector3.ZERO, paint, null)
	if changed <= 0:
		return false
	var slots := clampi(max_fragments, 0, available_count())
	if not branch.stage_publication(false, shape_budget, substrates.get(body.source_id, 0),
			density, 0.08 if structural_bias > 0.0 else 0.0):
		failed.emit(branch.error_message())
		return false
	if not branch.rebuild(threaded, 64, slots, min_samples, []):
		failed.emit(branch.error_message())
		return false
	body.pending = branch
	body.reserved = slots
	_reserved += slots
	_editing += 1
	return true


## A hit follows the struck material through worker latency. The current
## body keeps its pose, collider and volume until all children are ready.
func strike(contact: Dictionary, radius: float, mass: float, speed: float) -> bool:
	var member := member_at_contact(contact)
	if not member or not contact.get("position") is Vector3 or not contact.get("normal") is Vector3:
		return false
	var point := member.to_local(contact.position)
	var inward: Vector3 = member.global_basis.inverse() * -contact.normal
	return _strike_member(member, point, inward, radius, mass, speed, member.generation)


func _strike_member(body: Body, point: Vector3, inward: Vector3, radius: float,
		mass: float, speed: float, generation: int) -> bool:
	var slots := mini(4, available_count())
	if not owns(body) or body.pending or slots < 1 or not point.is_finite() or not inward.is_normalized():
		return false
	var substrate: int = substrates.get(body.source_id, body.paint)
	var material: int = body.volume.material_at(point + inward * body.volume.actual_pitch() * .25, substrate)
	var hit := RivenVolume.impact_response(material, mass, speed, radius)
	if hit.is_empty():
		return false
	var pieces := mini(slots, mini(3, hit.pieces))
	var branch = body.volume.fork_edit()
	if not branch or not branch.stage_publication(false, shape_budget, substrates.get(body.source_id, 0),
			density, 0.08 if structural_bias > 0.0 else 0.0):
		return false
	if not branch.rebuild_impact(point, point + inward * hit.depth, hit.radius, pieces, threaded,
			64, slots - pieces, min_samples, [], maxi(1, body.source_id.hash()), substrate):
		return false
	body.pending = branch
	body.pending_strike = generation
	body.reserved = slots
	_reserved += slots
	_editing += 1
	return true


func _poll_edit(body: Body) -> void:
	var field = body.pending
	var status: int = field.poll()
	if status == 0:
		return
	var generation := body.pending_strike
	body.pending_strike = -1
	body.pending = null
	_editing -= 1
	_reserved -= body.reserved
	body.reserved = 0
	if status < 0:
		failed.emit(field.error_message())
		return
	var children: Array = field.take_fragments()
	var prepared: Array[Body] = []
	if generation >= 0:
		if children.is_empty():
			return
		var ledger: int = field.solid_count()
		for child in children:
			ledger += child.solid_count()
		if ledger != body.volume.solid_count() or children.size() > available_count():
			failed.emit("Moving strike lost material or its reservation")
			return
		# Prepare every replacement while the original is still intact.
		# None can collide or become visible until the complete set exists.
		var direct: int = field.stats().impact_pieces
		for child in children:
			var chip := _install({"volume": child, "pose": body.global_transform,
				"source_id": body.source_id, "palette": body.palette, "paint": body.paint,
				"remaining": body.remaining, "impact_hull": prepared.size() < direct})
			if not chip:
				for staged in prepared:
					staged.retire()
					_idle.append(staged)
				failed.emit("Moving strike installation failed")
				return
			prepared.append(chip)
	if is_instance_valid(body.assembly):
		var host: Assembly = body.assembly
		var struck: Dictionary = _breaking.get(host, {})
		struck[body] = true
		_part_joints(host, struck)
	var old_center := body.center_of_mass
	var linear := body.linear_velocity
	var angular := body.angular_velocity
	if generation >= 0:
		body.generation = maxi(body.generation, generation)
	var index := 0
	for child in children:
		var job := {"volume": child, "pose": body.global_transform,
			"palette": body.palette, "layer": body.collision_layer,
			"source_id": body.source_id, "remaining": body.remaining, "paint": body.paint,
			"linear": linear, "angular": angular, "center": old_center,
			"generation": body.generation, "spent": body.spent}
		if generation >= 0:
			# Bounded to four, already meshed in the worker. No secondary
			# impulse is injected into the inherited rigid velocity field.
			_enable(prepared[index], job)
		else:
			_queue(job)
		index += 1
	var samples: int = field.solid_count()
	var source := body.source_id
	if samples == 0:
		_retire(body, "destroyed")
	else:
		_remove_chip(body)
		body.install(field, samples, shape_budget, density, _shapes, false,
			substrates.get(source, 0), structural_bias)
		body.set_motion(linear, angular, old_center, false)
	# A split listener may take a checkpoint as soon as it sees the new pieces.
	if generation >= 0:
		moving_split.emit(children.size() - int(samples == 0))
	body_changed.emit(source)


# Reciprocal reports and manifold points share one normal work budget.
# Keep points in member space while the queue drains. The volume and
# physical host together identify a live incarnation of a pooled body.
func queue_collision(body: Body, collider: Object, shape: int, point: Vector3,
		normal: Vector3, speed: float) -> void:
	if not surface_hit.is_valid() or not is_instance_valid(collider) or speed < 6.0 \
			or body.spent or body.pending or body.generation >= chain_depth:
		return
	var member := member_at_contact({"collider": collider, "shape": shape})
	var host := physical_body(body)
	var mass := body.mass
	if member:
		if member.pending or member.source_id == body.source_id or host == collider:
			return
		mass = mass * member.mass / (mass + member.mass)
		point = member.to_local(point)
		normal = member.global_basis.inverse() * normal
	elif collider is RigidBody3D or (collider is StaticBody3D and collider.get_parent() and "debris_pool" in collider.get_parent()):
		return
	var energy := .125 * mass * speed * speed
	if not is_finite(energy) or energy < (250.0 if member else 50000.0):
		return
	var a := host.get_instance_id()
	var b := collider.get_instance_id()
	var key := [Engine.get_physics_frames(), mini(a, b), maxi(a, b)]
	var hit := {"body":body, "host":host, "lease":body.lease, "volume":body.volume, "collider":collider,
		"source":body.source_id, "destination":member.source_id if member else "surface",
		"generation":body.generation + 1,
		"target":member, "other":member.volume if member else null, "point":point,
		"normal":normal, "mass":mass * .25, "speed":speed, "energy":energy}
	_record("pair", "candidate", hit)
	if _collisions.has(key):
		if _collisions[key].energy >= energy:
			_record("pair", "weaker", hit)
			return
		_record("pair", "replaced", _collisions[key])
	elif _collisions.size() >= 8:
		_record("pair", "full", hit)
		return
	_collisions[key] = hit


func _dispatch_collision() -> void:
	if _collisions.is_empty():
		return
	var key: Array = _collisions.keys()[0]
	var hit: Dictionary = _collisions[key]
	_collisions.erase(key)
	if not surface_hit.is_valid() or not is_instance_valid(hit.collider) or not _same_piece(hit):
		_record("pair", "stale", hit)
		return
	var body: Body = hit.body
	if body.pending or body.spent or body.generation >= chain_depth or physical_body(body) != hit.host:
		_record("pair", "stale", hit)
		return
	var accepted := false
	if hit.other:
		if not is_instance_valid(hit.target) or not owns(hit.target) or hit.target.volume != hit.other \
				or physical_body(hit.target) != hit.collider:
			_record("pair", "stale", hit)
			return
		accepted = _strike_member(hit.target, hit.point, -hit.normal, secondary_radius,
			hit.mass, hit.speed, body.generation + 1)
	else:
		accepted = surface_hit.call({"collider":hit.collider, "position":hit.point, "normal":hit.normal}, hit.energy)
	_record("pair", "accepted" if accepted else "refused", hit)
	if accepted:
		if _same_piece(hit):
			body.spent = true
			if control_contacts:
				body.max_contacts_reported = 0
		_secondary_hits += 1
		body_changed.emit(hit.source)


# Break equal-speed ties before collapsing a body's manifold to one wall.
func prefer_contact(target: Node, point: Vector3, previous: Node, old_point: Vector3) -> bool:
	if not control_contacts:
		return false
	if target.debris_source_id != previous.debris_source_id:
		return target.debris_source_id < previous.debris_source_id
	return point < old_point


func contact_target(body: Body, collider: StaticBody3D, speed: float) -> Node:
	var target := collider.get_parent()
	if not target or not target.has_method("collide") or not "debris_pool" in target \
			or target.debris_pool != self or target.debris_source_id == body.source_id \
			or body.generation >= chain_depth or body.pending or body.spent or not owns(body):
		return null
	if control_contacts:
		for queued: Dictionary in _contacts.values():
			if queued.body == body and queued.lease == body.lease:
				return null
	var response: Dictionary = ClassDB.class_call_static("RivenVolume", "impact_response",
		target.substrate(), body.mass * 0.25, speed, secondary_radius)
	return null if response.is_empty() else target


# A contact is ranked by its normal energy proxy, then stable scene data.
# Runtime IDs identify the target in memory but never decide a tie.
static func _stronger(a: Dictionary, b: Dictionary) -> bool:
	if a.energy != b.energy:
		return a.energy > b.energy
	if a.destination != b.destination:
		return a.destination < b.destination
	if a.source != b.source:
		return a.source < b.source
	if a.generation != b.generation:
		return a.generation < b.generation
	if a.point != b.point:
		return a.point < b.point
	if a.inward != b.inward:
		return a.inward < b.inward
	if a.mass != b.mass:
		return a.mass > b.mass
	return a.center < b.center


func _ranked_target(strongest: bool) -> int:
	var chosen: int = _contacts.keys()[0]
	for id: int in _contacts:
		var a: Dictionary = _contacts[id]
		var b: Dictionary = _contacts[chosen]
		var prefer := _stronger(a, b) if strongest else _stronger(b, a)
		if prefer:
			chosen = id
	return chosen


func _same_piece(hit: Dictionary) -> bool:
	return is_instance_valid(hit.body) and owns(hit.body) and hit.body.lease == hit.lease \
		and hit.body.volume == hit.volume


func _record(kind: String, result: String, hit: Dictionary) -> void:
	if contact_log:
		contact_log.record(kind, result, hit)


# The legacy path spends its strike on admission. Under contact control
# the body remains armed until the selected actor accepts the cut.
func queue_contact(body: Body, target: Node, point: Vector3, inward: Vector3, speed: float) -> bool:
	var id := target.get_instance_id()
	var hit := {"id":id, "destination":target.debris_source_id, "body":body, "volume":body.volume,
		"lease":body.lease, "center":body.center_of_mass, "energy":body.mass * speed * speed,
		"point":point, "inward":inward, "speed":speed, "mass":body.mass,
		"source":body.source_id, "generation":body.generation + 1}
	_record("actor", "candidate", hit)
	if _contacts.has(id):
		var previous: Dictionary = _contacts[id]
		var wins: bool = _stronger(hit, previous) if control_contacts else hit.energy > previous.energy
		if not wins:
			_record("actor", "weaker", hit)
			return not control_contacts
		_record("actor", "replaced", previous)
	elif _contacts.size() >= 8:
		var worst := _ranked_target(false) if control_contacts else -1
		if not control_contacts or not _stronger(hit, _contacts[worst]):
			_record("actor", "full", hit)
			return false
		_record("actor", "evicted", _contacts[worst])
		_contacts.erase(worst)
	_contacts[id] = hit
	return true


func contact_published(target: Node) -> void:
	if _pending_hit.get("id") != target.get_instance_id():
		return
	var hit := _pending_hit
	_contact_slots = 0
	_pending_hit = {}
	_record("actor", "published", hit)
	_secondary_hits += 1
	secondary_hit.emit(hit.source, target.debris_source_id, hit.generation)


func _dispatch_contact() -> void:
	if not _pending_hit.is_empty():
		var previous = instance_from_id(_pending_hit.id)
		if is_instance_valid(previous) and previous.is_busy():
			return
		_record("actor", "aborted", _pending_hit)
		_pending_hit = {}
		_contact_slots = 0
	if _contacts.is_empty():
		return
	var id: int = _ranked_target(true) if control_contacts else _contacts.keys()[0]
	var hit: Dictionary = _contacts[id]
	_contacts.erase(id)
	# A joint can break between the solver and dispatch. The point on a
	# static wall is still in world space even if the source changed host.
	if control_contacts and (not _same_piece(hit) or hit.body.pending or hit.body.spent or hit.body.generation + 1 != hit.generation):
		_record("actor", "stale", hit)
		return
	var target = instance_from_id(id)
	if not is_instance_valid(target) or not target.is_inside_tree() or target.debris_pool != self \
			or hit.generation > chain_depth:
		_record("actor", "invalid", hit)
		return
	if target.is_busy():
		_record("actor", "busy", hit)
		return
	if available_count() < 3 + target.max_fragments:
		_record("actor", "capacity", hit)
		return
	_pending_hit = hit
	_contact_slots = 3 + target.max_fragments
	if not target.collide(hit.point, hit.inward, hit.mass * 0.25, hit.speed, secondary_radius, 3, hit.generation):
		_record("actor", "refused", hit)
		_pending_hit = {}
		_contact_slots = 0
	elif control_contacts and _same_piece(hit):
		hit.body.spent = true
		hit.body.max_contacts_reported = 0


# Never emit into the scene tree from the solver callback. Coalesce
# manifold reports and use the strongest new collision this display frame.
func observe_contact(body: Body, point: Vector3, normal: Vector3, speed: float) -> void:
	if speed < 3.5 or body.contact_heard or not hard_contact.has_connections():
		return
	body.contact_heard = true
	var energy := .5 * body.mass * speed * speed
	if energy > float(_contact_cue.get("energy", 0.0)):
		_contact_cue = {"energy": energy, "point": point, "normal": normal,
			"material": substrates.get(body.source_id, body.paint)}


func _process(delta: float) -> void:
	if not _contact_cue.is_empty():
		var cue := _contact_cue
		_contact_cue = {}
		hard_contact.emit(cue.point, cue.normal, cue.material, cue.energy)
	_dispatch_contact()
	_dispatch_collision()
	# A handler of `retired` may retire, clear or add bodies inside this
	# pass. Walk a copy from the newest, and skip what left since.
	var active := _active.duplicate()
	for i in range(active.size() - 1, -1, -1):
		var body: Body = active[i]
		if _active.find(body) < 0:
			continue
		if interpolate_visuals:
			body.update_visual()
		if body.pending:
			_poll_edit(body)
		elif body.remaining > 0:
			body.remaining -= delta
			if body.remaining <= 0:
				if keeps.is_valid() and keeps.call(body):
					body.remaining = KEPT_FOR
				else:
					_retire(body, "expired")
	while _active.size() > maxi(1, max_bodies):
		if not _evict():
			break
	_trim_idle()
	if _queued.is_empty() and _batches.is_empty():
		return
	var frame_start := Time.get_ticks_usec()
	for i in maxi(1, spawns_per_frame):
		var start := Time.get_ticks_usec()
		var pending := _next_batch()
		if pending:
			if not _advance_batch(pending, frame_start + activation_budget_us):
				_last_install_us = Time.get_ticks_usec() - start
				break
		elif _queued.is_empty() or _staged + _contact_slots >= max_bodies:
			break
		elif _active.size() + _staged + _contact_slots >= max_bodies and not _evict():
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


func _decode(record: Variant, resolver: Callable) -> Dictionary:
	var job := State.decode(record, resolver)
	if not job.is_empty():
		job.palette = _palette(job.materials)
		job.erase("materials")
	return job


## The district can page bodies in over several frames. Start motion and
## contact reporting only once all saved colliders have been installed.
func stage_restore(saved: Array, resolver: Callable) -> Batch:
	if is_busy() or saved.is_empty() or saved.size() > available_count() or not State.valid_groups(saved):
		return null
	var batch := Batch.new()
	for record in saved.duplicate(true):
		batch.jobs.append({"record": record, "resolver": resolver})
	_staged += saved.size()
	_batches.append(batch)
	return batch


## Validate and rebuild the entire batch before altering the live pool.
## Set append to true to stream in another group without removing existing bodies.
func restore(saved: Array, source_resolver: Callable, append: bool = false) -> bool:
	if is_busy():
		return false
	return _restore_idle(saved, source_resolver, append)


func _restore_idle(saved: Array, source_resolver: Callable, append: bool) -> bool:
	if saved.size() > (available_count() if append else max_bodies):
		return false
	if not State.valid_groups(saved):
		return false
	var batch: Array[Dictionary] = []
	var layers := {}
	for record in saved:
		var job := _decode(record, source_resolver)
		if job.is_empty():
			return false
		var token: String = job.assembly
		if not token.is_empty():
			if job.impact_hull or (layers.has(token) and layers[token] != job.layer):
				return false
			layers[token] = job.layer
		batch.append(job)
	# All fields have already been validated and rebuilt by _decode().
	# Retire now so the restore can reuse the pool's existing body nodes.
	if not append:
		clear()
	var prepared: Array[Body] = []
	for job in batch:
		var body := _install(job)
		if not body:
			for staged in prepared:
				staged.retire()
				_idle.append(staged)
			return false
		prepared.append(body)
	var groups := _restore_groups(batch, prepared)
	var jobs := {}
	for i in batch.size():
		jobs[prepared[i]] = batch[i]
	_activate_plan(jobs, _build_hosts(groups, jobs))
	_trim_idle()
	for body in prepared:
		body_changed.emit(body.source_id)
	return true


func _trim_idle() -> void:
	var installed := _active.size()
	for batch in _batches:
		installed += batch.bodies.size()
		installed += int(is_instance_valid(batch.installing))
	while not _idle.is_empty() and installed + _idle.size() > max_bodies:
		_idle.pop_back().queue_free()
