extends SceneTree
## Fixed-step regression of the same physical support cuts as CASTLE_MOTION.md.
## From rust/: godot --headless --path demo --fixed-fps 60 --script tools/castle_motion_check.gd
## Optional user arguments after --: --single, --bridge, --footing, --ten,
## --cascade, --long (900 ticks), --move-viewer, --trace=/absolute/path.jsonl,
## --single --without=ActorName (diagnostic static-collider omission only).
## A MOTION_JSON line always contains the summary and per-body extremes.
## The fixture loads fresh terrain and the real district, without a player save or audio.
const District := preload("res://fortress/district.gd")
const Quality := preload("res://quality.gd")
const Bench := preload("res://tools/coast_bench.gd")
const SUPPORTS := ["RavenBase", "BeaconBase", "NorthFoot0", "NorthFoot1", "Pier1", "Pier2"]
# The capture camera does not page all six foundations in at collision LOD.
# Place the medium-profile viewer over the full collapse fixture.
const EYE := Vector3(-67, 24, -65)
const HZ := 60
const DT := 1.0 / HZ
const OBSERVE_TICKS := 180
const TIMEOUT_MSEC := 30_000
const FIRST_LIMIT := 0.10
const UPWARD_LIMIT := 0.10
const RISE_LIMIT := 0.25
## A toppling tower carried a bunk up by 0.99 m at most in 40 runs.
const CARRY_LIMIT := 1.5
const GRAVITY := 9.8
const MIN_FALL := 0.25
const ESCAPE_DEPTH := 5.0
const ESCAPE_TICKS := 30

var district: District
var terrain: VoxelLodTerrain
var _viewer := VoxelViewer.new()
var _viewer_moved := false
var _hosts := {}
var _lifts := {}
var _field := VoxelGeneratorFjord.new()
var _trace: FileAccess
var _observation := OBSERVE_TICKS
var _mode := "six"
var _cascade := false
var _without := ""
var _controls := {}
var _cut_terrain := {}
var _support_ledger := {}
var _cuts := {}
var _summary := {}
var _secondary: Array[Dictionary] = []
var _tracks: Array[Dictionary] = []
var _live := {}
var _tick := 0
var _last_release := 0
var _last_busy := 0
var _retired := {}
var _errors: PackedStringArray = []


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		_errors.append(label)


func _json_value(value: Variant) -> Variant:
	if value is Vector3 or value is Vector3i:
		return [value.x, value.y, value.z]
	if value is Quaternion:
		return [value.x, value.y, value.z, value.w]
	if value is Dictionary:
		var result := {}
		for key in value:
			result[str(key)] = _json_value(value[key])
		return result
	if value is Array:
		var result := []
		for item in value:
			result.append(_json_value(item))
		return result
	return value


func _emit_trace(event: String, data: Dictionary) -> void:
	if _trace:
		_trace.store_line(JSON.stringify({"event": event, "data": _json_value(data)}))


func _enable_contact_observation(body: RigidBody3D) -> void:
	# Preserve the production reporting limit for armed damage bodies. Once
	# disarmed, restore observation only; the pool's generation and spent
	# checks still govern secondary damage. This does not change collisions.
	if body.max_contacts_reported == 0:
		body.max_contacts_reported = 4


func _partner(collider: Object) -> String:
	if not is_instance_valid(collider):
		return "unknown"
	if "members" in collider and district.debris.owns(collider):
		return "assembly:" + ",".join(district.debris.source_ids(collider))
	if "source_id" in collider:
		return "debris:" + str(collider.source_id)
	if collider is Node:
		var parent: Node = collider.get_parent()
		if parent and "debris_source_id" in parent:
			return "static:" + str(parent.debris_source_id)
		return str(collider.name)
	return collider.get_class()


func _body_contacts(body: RigidBody3D) -> Array:
	var contacts := []
	var state := PhysicsServer3D.body_get_direct_state(body.get_rid())
	if state:
		for i in state.get_contact_count():
			contacts.append({"partner": _partner(state.get_contact_collider_object(i)),
				"position": state.get_contact_collider_position(i),
				"local_normal": state.get_contact_local_normal(i), "impulse": state.get_contact_impulse(i),
				"local_shape": state.get_contact_local_shape(i), "other_shape": state.get_contact_collider_shape(i)})
	return contacts


func _ground_at(center: Vector3) -> Dictionary:
	# The fixture never edits the shore. Generator SDF describes the original
	# solid even in an unpaged cell; a separate ray proves collision coverage.
	var height: float = _field.height_at(center.x, center.z)
	var sdf: float = _field.sdf_at(center.x, center.y, center.z)
	var ray := PhysicsRayQueryParameters3D.create(Vector3(center.x, maxf(100, height + 40), center.z),
		Vector3(center.x, minf(-100, height - 100), center.z), terrain.get_collision_layer())
	var hit := terrain.get_world_3d().direct_space_state.intersect_ray(ray)
	var cell := terrain.voxel_to_data_block_position(center, 0)
	var loaded := terrain.debug_get_data_block_info(Vector3(cell), 0)
	var result := {"generator_height": height, "generator_sdf": sdf,
		"coverage": not hit.is_empty(), "surface_y": null, "collider": "",
		"body_lod0_data_block": cell, "body_lod0_data_loaded": loaded.get("loading_state", 0) == 2}
	if not hit.is_empty():
		result.surface_y = hit.position.y
		result.collider = _partner(hit.collider)
	return result


func _observe_ground(record: Dictionary, sample: Dictionary) -> void:
	var position: Vector3 = sample.position
	var ground: Dictionary = sample.ground
	if position.y < record.lowest.y:
		record.lowest = position
	if not ground.coverage:
		record.missing_coverage_ticks += 1
		if record.first_missing_coverage.is_empty():
			record.first_missing_coverage = sample.duplicate(true)
	var depth: float = float(ground.generator_height) - position.y
	if depth > record.deepest_metres and ground.generator_sdf < 0.0:
		record.deepest_metres = depth
		record.deepest = sample.duplicate(true)
	# A cave can legitimately have air below the surface. Only count sustained
	# descent deep inside the untouched solid, well beyond a contact margin.
	if depth > ESCAPE_DEPTH and ground.generator_sdf < -1.0:
		record.deep_ticks += 1
		if record.deep_ticks >= ESCAPE_TICKS and record.escape.is_empty():
			record.escape = sample.duplicate(true)
	else:
		record.deep_ticks = 0


func _control_body(position: Vector3) -> RigidBody3D:
	var body := RigidBody3D.new()
	var shape := CollisionShape3D.new()
	shape.shape = BoxShape3D.new()
	body.add_child(shape)
	body.position = position
	body.max_contacts_reported = 4
	root.add_child(body)
	return body


func _run_controls() -> void:
	var platform := StaticBody3D.new()
	var collider := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(4, 1, 4)
	collider.shape = box
	platform.add_child(collider)
	platform.position = Vector3(0, 100, 0)
	root.add_child(platform)
	var resting := _control_body(Vector3(0, 100.75, 0))
	var dropped := _control_body(Vector3(10, 100, 0))
	# The body's default box size is 1 m. Start at its actual resting height.
	resting.position.y = platform.position.y + box.size.y * 0.5 + 0.5
	var start := dropped.position
	var at_rest := resting.position
	var first := 0.0
	var first_v := 0.0
	var maximum_resting_step := 0.0
	var supported_contact := false
	for i in 30:
		await physics_frame
		var fall := start.y - dropped.position.y
		if first == 0.0 and fall > 0.00001:
			first = fall
			first_v = dropped.linear_velocity.y
		maximum_resting_step = maxf(maximum_resting_step, resting.position.distance_to(at_rest))
		supported_contact = supported_contact or not _body_contacts(resting).is_empty()
	_controls = {"free_first": first, "free_first_vy": first_v,
		"free_fall": start.y - dropped.position.y, "free_contacts": _body_contacts(dropped).size(),
		"supported_displacement": maximum_resting_step, "supported_contact": supported_contact}
	_check(first >= 0.002 and first <= 0.0035, "free drop first step was not approximately 2.7 mm")
	_check(_controls.free_fall > 0.5 and _controls.free_contacts == 0, "free fall did not progress without contact")
	_check(maximum_resting_step <= 0.025 and supported_contact, "supported control failed to remain on its platform")
	print("MOTION controls ", _controls)
	_emit_trace("controls", _controls)
	platform.queue_free()
	resting.queue_free()
	dropped.queue_free()
	await process_frame


func _setup(cascade: bool) -> void:
	_field.seed = 731
	terrain = VoxelLodTerrain.new()
	var viewer := _viewer
	terrain.voxel_bounds = AABB(Vector3(-8192, -256, -8192), Vector3(16384, 512, 16384))
	terrain.set_generator(_field)
	terrain.set_stream(VoxelStreamMemory.new())
	Quality.apply("medium", terrain, viewer, root)
	terrain.set_threaded_update_enabled(true)
	terrain.set_collision_update_delay(0)
	terrain.set_mesh_upload_time_budget_usec(8000)
	viewer.position = EYE
	terrain.add_child(viewer)
	root.add_child(terrain)
	district = District.new()
	district.cascading = cascade
	district.failed.connect(func(reason: String): _check(false, reason))
	root.add_child(district)
	district.setup(_field, {}, terrain)


func _wait_ready() -> bool:
	var end := Time.get_ticks_msec() + TIMEOUT_MSEC
	var quiet_since := Time.get_ticks_msec()
	var last_meshes := 0
	while Time.get_ticks_msec() < end:
		# Fixed-step iterations can run far faster than the workers. Wait for
		# wall-clock quiet so LOD activation is published as well as meshes.
		OS.delay_msec(2)
		await process_frame
		var meshes := terrain.get_mesh_block_count()
		if meshes > 0 and meshes == last_meshes and not district.is_busy() \
				and VoxelEngine.get_pending_count() == 0:
			if Time.get_ticks_msec() - quiet_since >= 500:
				return district.can_edit()
		else:
			quiet_since = Time.get_ticks_msec()
		last_meshes = meshes
	return false


# Observe the transform at publication, before the physics solver gets a turn.
# A pool can reuse a body node for another fragment, even from the same actor.
# Track the volume too so that reuse never looks like a metre-scale step.
func _note_releases(_source: String = "") -> void:
	var current := {}
	for body in district.debris.members():
		if not is_instance_valid(body) or not is_instance_valid(body.volume):
			_check(false, "active debris without a valid volume")
			continue
		var id: int = body.get_instance_id()
		var volume: int = body.volume.get_instance_id()
		if _live.has(id) and _live[id].volume == volume:
			current[id] = _live[id]
			continue
		var center: Vector3 = body.to_global(body.center_of_mass)
		var host := district.debris.physical_body(body)
		var velocity: Vector3 = district.debris.member_velocity(body)
		_enable_contact_observation(host)
		var gravity_only: bool = velocity.length() < 0.001 and host.angular_velocity.length() < 0.001
		var record := {"source": body.source_id, "body": id, "volume": volume,
			"release_host": host.get_instance_id(), "generation": body.generation, "volume_revision": body.volume.revision(), "gravity_only": gravity_only,
			"release_cause": "gravity" if gravity_only else "propelled",
			"initial_linear": velocity, "initial_angular": host.angular_velocity,
			"angular": host.angular_velocity, "first_contact": {}, "first_motion": {}, "first_step": {}, "partners": {},
			"worst_step": {}, "worst_rotation": {}, "worst_upward": {},
			"highest": {}, "fastest_ascent": {}, "ascent_speed": 0.0,
			"lowest": center, "deepest": {}, "deepest_metres": 0.0, "deep_ticks": 0,
			"missing_coverage_ticks": 0, "first_missing_coverage": {}, "escape": {},
			"release_tick": _tick, "release": center, "previous": center, "velocity": velocity,
			"orientation": body.global_basis.get_rotation_quaternion(), "samples": 0,
			"first": 0.0, "initial_gap": 0.0, "up": 0.0, "up_early": 0.0,
			"unexplained_up": 0.0, "pushed": 0.0, "rise": 0.0, "fall": 0.0,
			"step_error": 0.0, "rotation_step": 0.0, "sleep_tick": -1, "max_speed": 0.0,
			"contacts": 0, "contact_reporting": false, "collision_shapes": 0, "valid": true,
			"early_fall": 0.0, "early_rise": 0.0}
		_check(not host.freeze and (host.collision_layer & District.LAYER) != 0 \
			and (host.collision_mask & (terrain.get_collision_layer() | District.LAYER)) == \
			(terrain.get_collision_layer() | District.LAYER), body.source_id + " missing release collision or simulation")
		_emit_trace("release", record.duplicate(true))
		_tracks.append(record)
		current[id] = record
		_last_release = _tick
	_live = current


func _retirement(source: String, reason: String) -> void:
	_retired[reason] = int(_retired.get(reason, 0)) + 1
	print("MOTION retired tick=%d source=%s reason=%s" % [_tick, source, reason])
	_emit_trace("retired", {"tick": _tick, "source": source, "reason": reason})
	_note_releases()


func _omit_static_collider() -> void:
	if _without.is_empty():
		return
	var actor := district.actor(_without)
	if not actor or not actor._tiles or not is_instance_valid(actor._tiles._original):
		_check(false, "diagnostic actor has no original static collider: " + _without)
		return
	var shapes := 0
	for child in actor._tiles._original.get_children():
		if child is CollisionShape3D and not child.disabled:
			child.disabled = true
			shapes += 1
	_check(shapes == 1, "expected one original static shape for diagnostic omission: " + _without)
	print("MOTION diagnostic omitted actor=%s static_shapes=%d" % [_without, shapes])


## A member of a toppling host rises while the rest of the host falls, and a
## toppling tower carries a bunk up at walking pace. Neither is a push. A push
## gives the centre of mass of a host the upward speed that throws it so high.
## Two faults pass: a slow push below CARRY_LIMIT, and a push on a piece that
## already fell, which looks like a bounce on the hill.
func _sample_hosts() -> void:
	for body in district.debris.members():
		if not is_instance_valid(body) or not _live.has(body.get_instance_id()):
			continue
		var host := district.debris.physical_body(body)
		var center: Vector3 = host.to_global(host.center_of_mass)
		var throw := pow(maxf(host.linear_velocity.y, 0.0), 2.0) / (2.0 * GRAVITY)
		var id := host.get_instance_id()
		# A host that lost a member has another centre of mass.
		if not _hosts.has(id) or _hosts[id].mass != host.mass:
			_hosts[id] = {"mass": host.mass, "source": body.source_id, "start": center.y + throw, "throw": 0.0}
		_hosts[id].throw = maxf(_hosts[id].throw, throw)
		var rise: float = center.y - _hosts[id].start
		var lift: float = rise if rise > CARRY_LIMIT else minf(rise, _hosts[id].throw)
		if lift > float(_lifts.get(_hosts[id].source, 0.0)):
			_lifts[_hosts[id].source] = lift


func _sample() -> void:
	_tick += 1
	_note_releases()
	_sample_hosts()
	for body in district.debris.members():
		if not is_instance_valid(body) or not _live.has(body.get_instance_id()):
			continue
		var record: Dictionary = _live[body.get_instance_id()]
		_enable_contact_observation(district.debris.physical_body(body))
		var center: Vector3 = body.to_global(body.center_of_mass)
		var host := district.debris.physical_body(body)
		var velocity: Vector3 = district.debris.member_velocity(body)
		var angular: Vector3 = host.angular_velocity
		var orientation: Quaternion = body.global_basis.get_rotation_quaternion()
		if not center.is_finite() or not velocity.is_finite() or not angular.is_finite() or not orientation.is_finite():
			record.valid = false
			continue
		var delta: Vector3 = center - record.previous
		var contact := _body_contacts(host)
		var ground := _ground_at(center)
		var shapes := 0
		for owner in host.get_shape_owners():
			shapes += host.shape_owner_get_shape_count(owner)
		var rotation_deg := rad_to_deg(orientation.angle_to(record.orientation))
		var change: Quaternion = orientation * record.orientation.inverse()
		if change.w < 0.0:
			change = -change
		var rotation_vector := Vector3.ZERO
		if change.get_angle() > 0.00001:
			rotation_vector = change.get_axis() * change.get_angle()
		var sample := {"tick": _tick, "host": host.get_instance_id(), "body": record.body, "volume": record.volume, "source": record.source,
			"generation": record.generation, "position": center, "previous_position": record.previous,
			"delta": delta, "linear_before": record.velocity, "linear_after": velocity,
			"angular_before": record.angular, "angular_after": angular, "rotation": orientation,
			"rotation_deg": rotation_deg, "angular_motion_before_deg": rad_to_deg(record.angular.length() * DT),
			"angular_motion_after_deg": rad_to_deg(angular.length() * DT),
			"rotation_vector_rad": rotation_vector, "angular_residual_before_rad": rotation_vector - record.angular * DT,
			"angular_residual_after_rad": rotation_vector - angular * DT,
			"residual_before": delta - record.velocity * DT, "residual_after": delta - velocity * DT,
			"contacts": contact, "ground": ground, "sleeping": host.sleeping,
			"collision_shapes": shapes, "volume_revision": body.volume.revision()}
		if record.first_motion.is_empty() and delta.length() > 0.00001:
			record.first_motion = sample.duplicate(true)
		if not contact.is_empty():
			if record.first_contact.is_empty():
				record.first_contact = sample.duplicate(true)
			for item in contact:
				record.partners[item.partner] = int(record.partners.get(item.partner, 0)) + 1
		_observe_ground(record, sample)
		_emit_trace("tick", sample)
		if record.samples == 0:
			# Normally this is the unchanged release pose. Count any motion before
			# the first physics sample as well as the first sampled interval.
			record.initial_gap = delta.length()
			if record.initial_gap > 0.00001:
				record.first_step = sample.duplicate(true)
		elif record.samples == 1:
			record.first = delta.length()
			if record.first >= record.initial_gap:
				record.first_step = sample.duplicate(true)
		record.up = maxf(record.up, delta.y)
		if record.samples <= 30:
			record.up_early = maxf(record.up_early, delta.y)
			record.early_fall = maxf(record.early_fall, record.release.y - center.y)
			record.early_rise = maxf(record.early_rise, center.y - record.release.y)
		# An upward step can be explained by upward velocity after an impact.
		# Use the larger of the bounding velocities to allow the full interval.
		var explained := maxf(0.0, maxf(velocity.y, record.velocity.y)) * DT
		if delta.y - explained > record.unexplained_up:
			record.unexplained_up = delta.y - explained
			record.worst_upward = sample.duplicate(true)
		# A piece can sink into its neighbour as deep as it moved in a tick. The
		# solver may push it out by that much. A piece at rest has no such depth.
		record.pushed = maxf(record.pushed, delta.y - explained - record.velocity.length() * DT)
		var error: float = sample.residual_after.length()
		if error > record.step_error:
			record.step_error = error
			record.worst_step = sample.duplicate(true)
		# A piece may roll or be launched long after the largest solver
		# correction. Retain the actual ascent and apex for those failures.
		if center.y - record.release.y > record.rise:
			record.rise = center.y - record.release.y
			record.highest = sample
		if velocity.y > record.ascent_speed:
			record.ascent_speed = velocity.y
			record.fastest_ascent = sample
		record.fall = maxf(record.fall, record.release.y - center.y)
		if rotation_deg > record.rotation_step:
			record.rotation_step = rotation_deg
			record.worst_rotation = sample.duplicate(true)
		record.max_speed = maxf(record.max_speed, velocity.length())
		record.contact_reporting = record.contact_reporting or host.max_contacts_reported > 0
		record.contacts = maxi(record.contacts, contact.size())
		record.collision_shapes = maxi(record.collision_shapes, shapes)
		if host.sleeping and record.sleep_tick < 0:
			record.sleep_tick = _tick - int(record.release_tick)
		record.previous = center
		record.velocity = velocity
		record.angular = angular
		record.orientation = orientation
		record.samples += 1


# Measure the intentional removal on an independent copy of the input.
# Read the first publication before a later impact can overwrite its stats.
func _cut_input(id: String) -> void:
	var actor := district.actor(id)
	var bounds := actor.source_mesh.get_aabb()
	var cut := bounds.get_center()
	cut.y = bounds.position.y + bounds.size.y * .23
	var extent := Vector3(bounds.size.x, minf(.5, bounds.size.y * .15), bounds.size.z)
	var copy = actor.volume.fork_edit()
	_check(copy.edit(0, 1, cut, extent, Vector3.ZERO, 1, null) > 0, "empty reference cut for " + id)
	_cuts[id] = {"expected": copy.solid_count(), "removed": actor.initial_solid_count - copy.solid_count()}


func _cut_output(id: String) -> void:
	var actor := district.actor(id)
	var stats := actor.stats()
	var samples := actor.solid_count()
	for body in district.debris.members():
		if body.source_id == id:
			samples += body.volume.solid_count()
	_check(_cuts.has(id) and samples == _cuts[id].expected, "unbalanced cut for " + id)
	if _cuts.has(id):
		_cuts[id].merge({"embedded": stats.get("embedded_samples", 0), "ground_lod": stats.get("ground_lod", -1),
			"parent": actor.solid_count(), "actual": samples})


func _run() -> void:
	Engine.physics_ticks_per_second = HZ
	physics_interpolation = false
	var args := OS.get_cmdline_user_args()
	var cascade := args.has("--cascade")
	_cascade = cascade
	_observation = 900 if args.has("--long") else OBSERVE_TICKS
	var supports: Array = SUPPORTS
	var mode := "six"
	if args.has("--single"):
		supports = ["RavenBase"]
		mode = "single"
	elif args.has("--bridge"):
		supports = ["Pier1", "Pier2"]
		mode = "bridge"
	elif args.has("--footing"):
		supports = ["NorthFoot1"]
		mode = "footing"
	elif args.has("--ten"):
		supports = Bench.SUPPORTS
		mode = "ten"
	_mode = mode
	for arg in args:
		if arg.begins_with("--trace="):
			_trace = FileAccess.open(arg.trim_prefix("--trace="), FileAccess.WRITE)
			_check(_trace != null, "could not open trace output")
		elif arg.begins_with("--without="):
			_without = arg.trim_prefix("--without=")
	if not _without.is_empty() and (mode != "single" or _without == "RavenBase"):
		_check(false, "--without must name another actor in the --single fixture")
		_finish()
		return
	_emit_trace("fixture", {"mode": mode, "cascade": cascade, "without": _without,
		"observation_ticks": _observation, "hz": HZ, "binary_revision": VoxelEngine.get_version_git_hash()})
	await _run_controls()
	_setup(cascade)
	if not await _wait_ready():
		_check(false, "district and terrain did not become ready")
		_finish()
		return
	print("MOTION fixture mode=%s cascade=%s hz=%d interpolation=%s meshes=%d actors=%d mask=%d" % [
		mode, cascade, HZ, physics_interpolation, terrain.get_mesh_block_count(),
		district._actors.size(), district.debris.collision_mask])
	# Require each cut to have a real terrain collider under its center.
	await physics_frame
	for id in supports:
		var part = district.actor(id)
		if not is_instance_valid(part) or not is_instance_valid(part.source_mesh):
			_check(false, "missing support actor: " + id)
			continue
		var center: Vector3 = part.to_global(part.source_mesh.get_aabb().get_center())
		var ray := PhysicsRayQueryParameters3D.create(Vector3(center.x, 70, center.z),
			Vector3(center.x, -30, center.z), terrain.get_collision_layer())
		var hit := terrain.get_world_3d().direct_space_state.intersect_ray(ray)
		_check(not hit.is_empty(), "no active terrain collision below " + id)
		_cut_terrain[id] = {"position": center, "hit_y": hit.position.y if not hit.is_empty() else null}
		print("MOTION terrain source=%s hit_y=%s" % [id, hit.position.y if not hit.is_empty() else "missing"])
	_omit_static_collider()
	for part in district._actors.values():
		part.changed.connect(_note_releases)
	district.debris.body_changed.connect(_note_releases)
	district.debris.retired.connect(_retirement)
	district.debris.secondary_hit.connect(func(source: String, target: String, generation: int):
		var hit := {"tick": _tick, "source": source, "target": target, "generation": generation}
		_secondary.append(hit)
		_emit_trace("secondary", hit))
	physics_frame.connect(_sample)
	for i in 30:
		await physics_frame
	# The public fixture method cuts the lower 23% band in every configuration.
	for id in supports:
		district.actor(id).prepared.connect(_cut_input.bind(id), CONNECT_ONE_SHOT)
		district.actor(id).changed.connect(_cut_output.bind(id), CONNECT_ONE_SHOT)
		_check(district.break_support(id), "support cut rejected: " + id)
	var end := Time.get_ticks_msec() + TIMEOUT_MSEC
	var move_viewer := args.has("--move-viewer")
	while Time.get_ticks_msec() < end:
		await process_frame
		if move_viewer and not _viewer_moved and not _tracks.is_empty() and _tracks[0].samples >= 30:
			# Remain in the district, outside the player's LOD0 collision.
			_viewer.position = EYE + Vector3(180, 0, 0)
			district.stream(_viewer.position)
			_viewer_moved = true
			_emit_trace("viewer", {"tick": _tick, "position": _viewer.position})
		if district.is_busy():
			_last_busy = _tick
		if _tick - maxi(_last_busy, _last_release) >= _observation:
			break
	physics_frame.disconnect(_sample)
	_check(not move_viewer or _viewer_moved, "viewer never moved")
	_check(not district.is_busy() and _tick - maxi(_last_busy, _last_release) >= _observation,
		"collapse did not drain followed by %d observed physics ticks" % _observation)
	_report(supports, mode, cascade)
	_finish()


func _report(supports: Array, mode: String, cascade: bool) -> void:
	var seen := {}
	var falling := 0
	var falling_early := 0
	var gravity := 0
	var jumped := 0
	var most_first := 0.0
	var most_up := 0.0
	var most_unexplained := 0.0
	var most_rise := 0.0
	var most_fall := 0.0
	var contacted := 0
	var escapes_covered := 0
	var escapes_uncovered := 0
	for record in _tracks:
		var source: String = record.source
		seen[source] = true
		var first := maxf(record.first, record.initial_gap)
		print("MOTION body=%s tick=%d samples=%d gravity=%s first=%.4f initial_gap=%.4f " % [
			source, record.release_tick, record.samples, record.gravity_only, first, record.initial_gap] +
			"up=%.4f early_up=%.4f unexplained_up=%.4f rise=%.4f fall=%.4f step_error=%.4f " % [
			record.up, record.up_early, record.unexplained_up, record.rise, record.fall, record.step_error] +
			"early_fall=%.4f early_rise=%.4f rotation_deg=%.3f speed=%.3f sleep_tick=%d contacts=%s shapes=%d" % [
			record.early_fall, record.early_rise, record.rotation_step, record.max_speed, record.sleep_tick,
			str(record.contacts) if record.contact_reporting else "unreported", record.collision_shapes])
		_check(record.valid, source + " had a non-finite physics transform or velocity")
		_check(record.collision_shapes > 0, source + " did not have a collision shape")
		_check(record.samples >= _observation, source + " incomplete physics trace")
		contacted += int(not record.first_contact.is_empty())
		if not record.escape.is_empty():
			escapes_covered += int(record.escape.ground.coverage)
			escapes_uncovered += int(not record.escape.ground.coverage)
			_check(false, "%s escaped deep inside terrain at %s (coverage=%s, SDF=%.3f)" % [source,
				record.escape.position, record.escape.ground.coverage, record.escape.ground.generator_sdf])
		print("MOTION position body=%s final=%s lowest=%s deep=%.3f missing_coverage_ticks=%d partners=%s" % [
			source, record.previous, record.lowest, record.deepest_metres, record.missing_coverage_ticks, record.partners])
		if not record.gravity_only:
			continue
		gravity += 1
		jumped += int(first > FIRST_LIMIT)
		falling += int(record.fall >= MIN_FALL)
		falling_early += int(record.early_fall >= MIN_FALL)
		most_first = maxf(most_first, first)
		most_up = maxf(most_up, record.up)
		most_unexplained = maxf(most_unexplained, record.unexplained_up)
		most_rise = maxf(most_rise, record.rise)
		most_fall = maxf(most_fall, record.fall)
		_check(first <= FIRST_LIMIT, "%s first step %.4f m > %.2f m" % [source, first, FIRST_LIMIT])
		_check(record.pushed <= UPWARD_LIMIT, "%s was pushed up %.4f m in a tick, beyond its own travel > %.2f m" % [
			source, record.pushed, UPWARD_LIMIT])
	for source in _lifts:
		_check(_lifts[source] <= RISE_LIMIT, "the host of %s was pushed %.4f m up > %.2f m" % [
			source, _lifts[source], RISE_LIMIT])
	var stats: Dictionary = district.stats()
	_summary = {"tick": _tick, "bodies": _tracks.size(), "gravity": gravity, "falling": falling,
		"early_falling": falling_early, "first_over_limit": jumped, "max_first": most_first,
		"max_up": most_up, "max_unexplained_up": most_unexplained, "max_rise": most_rise,
		"max_fall": most_fall, "retired": _retired, "district": stats, "contacted_bodies": contacted,
		"escapes_with_coverage": escapes_covered, "escapes_without_coverage": escapes_uncovered}
	print("MOTION summary mode=%s cascade=%s tick=%d bodies=%d gravity=%d falling=%d early_falling=%d first_over_limit=%d " % [
		mode, cascade, _tick, _tracks.size(), gravity, falling, falling_early, jumped] +
		"max_first=%.4f max_up=%.4f max_unexplained_up=%.4f max_rise=%.4f max_fall=%.4f " % [
			most_first, most_up, most_unexplained, most_rise, most_fall] +
		"contacted=%d escapes_with_coverage=%d escapes_without_coverage=%d retired=%s district=%s" % [
			contacted, escapes_covered, escapes_uncovered, _retired, stats])
	for id in supports:
		var actor = district.actor(id)
		if not is_instance_valid(actor):
			_check(false, "missing support actor after collapse: " + id)
			continue
		var initial: Dictionary = _cuts.get(id, {})
		var retained: int = initial.get("embedded", 0)
		var level: int = initial.get("ground_lod", -1)
		var parent_samples: int = actor.solid_count()
		var debris_samples := 0
		for body in district.debris.members():
			if body.source_id == id:
				debris_samples += body.volume.solid_count()
		var missing: int = actor.initial_solid_count - parent_samples - debris_samples
		_support_ledger[id] = {"cut": initial, "initial_samples": actor.initial_solid_count,
			"parent_samples": parent_samples, "active_debris_samples": debris_samples, "removed_or_missing": missing}
		print("MOTION support=%s embedded=%d lod=%d initial=%d parent=%d debris=%d removed_or_missing=%d" % [
			id, retained, level, actor.initial_solid_count, parent_samples, debris_samples, missing])
		_check(initial.get("parent", -1) >= retained and parent_samples >= 0 and missing == initial.get("removed", -1),
			"inconsistent retained/static/active sample counts for " + id)
		# A buried support can remain in the parent, but a missing body
		# cannot be counted as supported without an actual SDF decision.
		_check(level >= 0, "missing ground snapshot for " + id)
		if not seen.has(id):
			_check(mode == "ten" and retained > 0 and actor.solid_count() >= retained,
				"no release or terrain retention for " + id)
	var dependent: Array = ["Raven"] if mode == "single" else ["Span1"]
	if mode == "footing":
		dependent = ["NorthWall1"]
	if mode in ["six", "ten"]:
		dependent.append_array(["Raven", "Beacon", "NorthWall0", "NorthWall1"])
	for id in dependent:
		_check(seen.has(id), "dependent piece did not detach: " + id)
	_check(gravity > 0 and falling_early > 0, "no gravity-driven piece descended at least %.2f m in its first 30 ticks" % MIN_FALL)
	if cascade:
		_check(stats.debris.secondary_hits > 0, "cascade produced no secondary contact damage")
	else:
		_check(gravity == _tracks.size(), "unexpected launch impulse in isolated gravity fixture")
		_check(stats.debris.secondary_hits == 0, "unexpected secondary damage")
	_check(stats.handoff.max_skew == 0, "generation crossed a physics step")
	_check(stats.handoff.rejected == 0, "district rejected a handoff")
	_check(stats.failed == 0, "district reported failed jobs")
	_check(stats.debris.evictions == 0, "debris evicted by capacity budget")
	_check(_retired.is_empty(), "debris retired during the observation")
	_check(_tracks.size() == stats.collapsed and stats.active_bodies == _tracks.size(),
		"released fragments are missing from the observed/active bodies")


func _finish() -> void:
	for error in _errors:
		printerr("MOTION failure: ", error)
	print("CASTLE MOTION %s (%d failures)" % ["PASS" if _errors.is_empty() else "FAIL", _errors.size()])
	var report := {"schema": 1, "viewer_moved": _viewer_moved, "mode": _mode, "cascade": _cascade, "without": _without,
		"observation_ticks": _observation, "hz": HZ, "binary_revision": VoxelEngine.get_version_git_hash(),
		"engine": Engine.get_version_info().string, "physics_backend": root.world_3d.direct_space_state.get_class(),
		"controls": _controls, "cut_terrain": _cut_terrain, "support_ledger": _support_ledger, "summary": _summary,
		"terrain_source": "unedited_generator; ray tests live collision; collider revision unavailable",
		"bodies": _tracks, "secondary": _secondary, "errors": Array(_errors), "passed": _errors.is_empty()}
	print("MOTION_JSON ", JSON.stringify(_json_value(report)))
	_emit_trace("summary", report)
	if _trace:
		_trace.close()
		_trace = null
	if is_instance_valid(district):
		district.queue_free()
	if is_instance_valid(terrain):
		terrain.queue_free()
	await process_frame
	quit(0 if _errors.is_empty() else 1)
