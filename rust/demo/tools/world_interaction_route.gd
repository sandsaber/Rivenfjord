extends Node
## From rust/: godot --headless --path demo --max-fps 60 --script tools/world_interaction_check.gd -- --profile=medium
## Omit --headless for a displayed run, with the same scripted actions.
## Uses the playable scene, normal terrain + castle queues, input and physics.
## Every invocation owns a new save directory and reloads it in a new scene.
const World := preload("res://world.tscn")
const GROUND := Vector3(-60, 8, -77)
const SAMPLE := Vector3i(-60, 7, -77)
const FAR := Vector3(520, 0, 204)
const CUT_RADIUS := 2.7
const REPAIR_RADIUS := 2.7
const TIMEOUT_MSEC := 30_000
const LOG_CHUNK_BYTES := 700

var world
var _folder := "world-interaction-%s-%s" % [OS.get_process_id(), int(Time.get_unix_time_from_system() * 1000000.0)]
var _errors: Array[String] = []
var _report := {}
var _metrics := {}
var _tracking := false
var _moving_input := false
var _last_frame := 0
var _last_eye := Vector3.ZERO
var _last_bodies := {}
var _motion := false
var _probe := GROUND
var _last_hit := {}
var _ray_ms := 0.0
var _last_stream := {}
var _stream_delta := {}
var _published := false
var _district_errors: Array[String] = []


func _ready() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> bool:
	if not ok:
		_errors.append(label)
		printerr("WORLD INTERACTION FAIL ", label)
	else:
		print("PASS ", label)
	return ok


func _key(code: Key, pressed: bool) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.physical_keycode = code
	event.pressed = pressed
	Input.parse_input_event(event)


func _flight(pressed: bool) -> void:
	_moving_input = pressed
	_key(KEY_D, pressed)


func _ray(point: Vector3) -> Dictionary:
	return world.explorer.cast(point + Vector3.UP * 14, Vector3.DOWN, 35, world.terrain.get_collision_layer())


func _mesh(point: Vector3) -> Mesh:
	var cell := (point / float(world.terrain.get_mesh_block_size())).floor()
	var block := world.terrain.get_node_or_null("mesh_lod0_%d_%d_%d" % [cell.x, cell.y, cell.z]) as MeshInstance3D
	if not block or not block.is_visible_in_tree() or not block.mesh:
		return null
	var info: Dictionary = world.terrain.debug_get_mesh_block_info(cell, 0)
	return block.mesh if info.get("visual_active", false) and info.get("collision_active", false) else null


func _place(point: Vector3) -> void:
	# Stay over the surface and aim towards it. This uses the same explorer as travel().
	world.explorer.place(point + Vector3(0, 8, 1), point)
	_last_eye = world.explorer.camera.global_position


func _bucket(label: String, elapsed: float, distance: float) -> void:
	if not _metrics.has(label):
		_metrics[label] = {"frames": 0, "ray_calls": 0, "ray_hits": 0, "total_ms": 0.0,
			"worst_ms": 0.0, "over_25_ms": 0, "flight_metres": 0.0,
			"ray_total_ms": 0.0, "ray_worst_ms": 0.0,
			"blocks_loaded": 0, "blocks_unloaded": 0, "meshes_built": 0}
	var bucket: Dictionary = _metrics[label]
	bucket.frames += 1
	bucket.ray_calls += 1
	bucket.ray_hits += int(not _last_hit.is_empty())
	bucket.total_ms += elapsed
	bucket.worst_ms = maxf(bucket.worst_ms, elapsed)
	bucket.over_25_ms += int(elapsed > 25.0)
	bucket.flight_metres += distance
	bucket.ray_total_ms += _ray_ms
	bucket.ray_worst_ms = maxf(bucket.ray_worst_ms, _ray_ms)
	for key in _stream_delta:
		bucket[key] += _stream_delta[key]


func _frame() -> void:
	await get_tree().process_frame
	if not _tracking:
		return
	var now := Time.get_ticks_usec()
	var eye: Vector3 = world.explorer.camera.global_position
	var elapsed := (now - _last_frame) * .001
	var distance := eye.distance_to(_last_eye) if _moving_input else 0.0
	_last_frame = now
	_last_eye = eye
	_motion = false
	var current := {}
	for body in world.fortress.debris.members():
		if not is_instance_valid(body) or not is_instance_valid(body.volume):
			continue
		var id := "%d:%d" % [body.get_instance_id(), body.volume.get_instance_id()]
		var center: Vector3 = body.global_position
		if _last_bodies.has(id) and center.distance_to(_last_bodies[id]) > .002:
			_motion = true
		current[id] = center
	_last_bodies = current
	# One timed physical ray per sampled frame, independent of the readiness probes.
	var ray_start := Time.get_ticks_usec()
	_last_hit = _ray(_probe)
	_ray_ms = (Time.get_ticks_usec() - ray_start) * .001
	var stats: Dictionary = world.terrain.get_statistics()
	for key in ["blocks_loaded", "blocks_unloaded", "meshes_built"]:
		_stream_delta[key] = int(stats[key]) - int(_last_stream[key])
	_last_stream = stats
	var busy: bool = world.fortress.is_busy()
	_bucket("all", elapsed, distance)
	if busy:
		_bucket("castle_busy", elapsed, distance)
	if _motion:
		_bucket("debris_moving", elapsed, distance)
	if busy and _motion:
		_bucket("busy_and_moving", elapsed, distance)
	if _published:
		_bucket("after_repair_publication", elapsed, distance)
		if not busy and world.fortress.debris.active_count() > 0:
			_bucket("after_castle_publication", elapsed, distance)


func _wait(condition: Callable) -> bool:
	var deadline := Time.get_ticks_msec() + TIMEOUT_MSEC
	while Time.get_ticks_msec() < deadline:
		await _frame()
		if condition.call():
			return true
	return false


func _check_restored_bodies(saved_bodies: Array) -> void:
	var live := {}
	for body in world.fortress.debris.members():
		var record: Dictionary = body.snapshot()
		var key := [record.source_id, record.delta, int(record.generation), record.impact_hull]
		live[key] = int(live.get(key, 0)) + 1
	var matched := 0
	for record in saved_bodies:
		var key := [record.source_id, record.delta, int(record.generation), record.impact_hull]
		if live.get(key, 0) > 0:
			matched += 1
			live[key] -= 1
	_report.matched_saved_bodies = matched
	_check(matched == saved_bodies.size() and matched == world.fortress.debris.members().size(),
		"all saved fragment records have matching live debris")


func _spawn(saved_bodies: Array = []) -> bool:
	world = World.instantiate()
	world.set_meta("test_directory", _folder)
	world.fortress.failed.connect(func(reason: String): _district_errors.append(reason))
	add_child(world)
	if not saved_bodies.is_empty():
		# The district publishes the whole batch in _process. Inspect it before
		# the next physics step can split a saved piece while terrain loads.
		var deadline := Time.get_ticks_msec() + TIMEOUT_MSEC
		while not world.fortress.can_edit():
			if Time.get_ticks_msec() >= deadline:
				return _check(false, "saved district published before timeout")
			await get_tree().physics_frame
		_check_restored_bodies(saved_bodies)
	return _check(await _wait(func(): return world.playing), "playable world entered")


func _ground_ready() -> bool:
	var hit := _ray(GROUND)
	return not hit.is_empty() and _mesh(hit.position) != null \
		and world.tool.is_area_editable(AABB(hit.position - Vector3.ONE * 6, Vector3.ONE * 12))


func _ground_height() -> float:
	var hit := _ray(GROUND)
	return float(hit.position.y) if not hit.is_empty() else -INF


func _edited_mesh(point: Vector3, previous: Mesh) -> bool:
	var current := _mesh(point)
	return current != null and current != previous


func _save() -> bool:
	var previous: int = world.archive.serial
	var start := Time.get_ticks_usec()
	world.save_world(true)
	var complete := await _wait(func(): return world.archive.serial > previous and not world.ticket \
		and not world._save_waiting and not world.archive.write_pending() and not world.dirty and not world.save_failed)
	_report.save_ms = (Time.get_ticks_usec() - start) * .001
	_report.serial = world.archive.serial
	return _check(complete, "late checkpoint committed")


func _exercise() -> bool:
	if not await _spawn():
		return false
	if not _check(world.archive.serial == 0 and world.archive.error.is_empty(), "fresh isolated save"):
		return false
	_key(KEY_8, true)
	_key(KEY_8, false)
	await _frame()
	if not _check(world.explorer.camera.global_position.distance_to(world.VIEWS[8][0]) < .1, "landmark input moved the player camera"):
		return false
	_place(GROUND)
	if not _check(await _wait(func(): return _ground_ready() and world.fortress.can_edit() and not world.fortress.is_busy()),
		"nearby terrain collider, visible mesh and district are ready"):
		return false
	var ground_hit := _ray(GROUND)
	var point: Vector3 = ground_hit.position
	var initial_y: float = point.y
	var initial_sdf: float = world.tool.get_voxel_f(SAMPLE)
	var initial_mesh := _mesh(point)
	_report.ground = {"initial_y": initial_y, "initial_sdf": initial_sdf}
	if not _check(initial_mesh != null and initial_sdf < -.5, "initial surface and solid voxel observed"):
		return false
	var work_start := Time.get_ticks_usec()
	_last_frame = work_start
	_last_eye = world.explorer.camera.global_position
	_last_stream = world.terrain.get_statistics()
	_tracking = true
	# The real support cuts keep their static colliders until the district publishes a batch.
	if not _check(world.fortress.break_support("Pier1") and world.fortress.break_support("Pier2"), "both bridge support cuts accepted"):
		return false
	var cut_start := Time.get_ticks_usec()
	if not _check(world.fortress.is_busy() and world.sculpt(ground_hit, false, CUT_RADIUS), "terrain stroke accepted while castle work is pending"):
		return false
	_report.ground.cut_call_ms = (Time.get_ticks_usec() - cut_start) * .001
	_report.ground.cut_sdf = world.tool.get_voxel_f(SAMPLE)
	_flight(true)
	var cut_ready := await _wait(func(): return _ground_height() < initial_y - 1.5 and is_finite(_ground_height()) \
		and _edited_mesh(point, initial_mesh))
	_report.ground.cut_publish_ms = (Time.get_ticks_usec() - cut_start) * .001
	_report.ground.cut_y = _ground_height()
	_flight(false)
	if not _check(cut_ready and _report.ground.cut_sdf > .5, "excavation changed SDF, visible mesh and live physics ray"):
		return false
	# Wait for motion, not for the castle to become idle: launch the second real stroke on its first observed moving frame.
	if not _check(await _wait(func(): return _motion and world.fortress.debris.active_count() > 0), "bridge yielded moving physical debris"):
		return false
	_place(GROUND + Vector3(-4.2, 0, 0))
	var cut_mesh := _mesh(point)
	var repair_hit := _ray(GROUND)
	if not _check(cut_mesh != null and not repair_hit.is_empty() and world.fortress.break_support("RavenBase"),
		"second castle support cut accepted during observed debris motion"):
		return false
	var repair_start := Time.get_ticks_usec()
	if not _check(world.fortress.is_busy() and world.sculpt(repair_hit, true, REPAIR_RADIUS), "terrain repair accepted while castle work and debris overlap"):
		return false
	_report.ground.repair_call_ms = (Time.get_ticks_usec() - repair_start) * .001
	_report.ground.repair_sdf = world.tool.get_voxel_f(SAMPLE)
	world.save_world(true)
	if not _check(world._save_waiting, "save requested during pending castle publication"):
		return false
	_flight(true)
	var repair_ready := await _wait(func(): return absf(_ground_height() - initial_y) < .8 and _edited_mesh(point, cut_mesh))
	_report.ground.repair_publish_ms = (Time.get_ticks_usec() - repair_start) * .001
	_report.ground.repair_y = _ground_height()
	_published = repair_ready
	if not _check(repair_ready and _report.ground.repair_sdf < -.1, "repair restored solid voxel and surface within 0.8 m of initial height"):
		return false
	# Keep flying with real input after the repair. Measurement starts at publication, not after a quiet period.
	var after_start := Time.get_ticks_msec()
	while Time.get_ticks_msec() - after_start < 350:
		await _frame()
	_flight(false)
	if not _check(await _wait(func(): return not world.fortress.is_busy() and not world.ticket and not world._save_waiting \
		and not world.archive.write_pending() and world.archive.serial > 0 and not world.save_failed), "queued save and district publication drained"):
		return false
	if not _check(world.fortress.actor("Span1").solid_count() == 0 and world.fortress.stats().collapsed > 0,
		"bridge span disappeared and real castle fragments published"):
		return false
	_report.district = world.fortress.stats()
	# Keep interacting after the batch itself has committed, with debris still in the world.
	_flight(true)
	for i in 8:
		await _frame()
	_flight(false)
	var ready_sdf: float = world.tool.get_voxel_f(SAMPLE)
	var far_point := Vector3(FAR.x, world.field.height_at(FAR.x, FAR.z), FAR.z)
	var before: Dictionary = world.terrain.get_statistics()
	var stream_start := Time.get_ticks_usec()
	_probe = far_point
	_place(far_point)
	var far_ready := await _wait(func():
		var hit := _ray(far_point)
		return not hit.is_empty() and _mesh(hit.position) != null \
			and not world.fortress.stats().resident and (_last_eye - world.viewer.position).length() < .1)
	var distant: Dictionary = world.terrain.get_statistics()
	_report.streaming = {"far_ms": (Time.get_ticks_usec() - stream_start) * .001, "loads": distant.blocks_loaded - before.blocks_loaded,
		"unloads": distant.blocks_unloaded - before.blocks_unloaded, "meshes": distant.meshes_built - before.meshes_built}
	if not _check(far_ready and _report.streaming.loads > 0 and _report.streaming.unloads > 0 and _report.streaming.meshes > 0,
		"viewer advanced to new real terrain and paged out district"):
		return false
	stream_start = Time.get_ticks_usec()
	_probe = GROUND
	_place(GROUND)
	if not _check(await _wait(func(): return _ground_ready() and world.fortress.can_edit() and not world.fortress.is_busy()),
		"return streamed edited land and district back in"):
		return false
	_report.streaming.return_ms = (Time.get_ticks_usec() - stream_start) * .001
	if not _check(absf(world.tool.get_voxel_f(SAMPLE) - ready_sdf) < .001 \
		and absf(_ground_height() - _report.ground.repair_y) < .01 and world.fortress.actor("Span1").solid_count() == 0,
		"terrain repair and castle damage survived viewer reentry"):
		return false
	if not await _save():
		return false
	var saved_serial: int = world.archive.serial
	var saved_pose: Vector3 = world.explorer.camera.global_position
	var saved_bodies: Array = world.journal.fortress.bodies
	var raven_samples: int = world.fortress.actor("Raven").solid_count()
	_report.saved_bodies = saved_bodies.size()
	if not _check(not saved_bodies.is_empty(), "checkpoint includes physical debris"):
		return false
	_tracking = false
	world.queue_free()
	await get_tree().process_frame
	await get_tree().process_frame
	if not await _spawn(saved_bodies):
		return false
	if not _check(world.archive.serial == saved_serial and world.archive.error.is_empty() \
		and world.archive.cuts.size() == 2 and world.explorer.camera.global_position.distance_to(saved_pose) < .01,
		"new scene restored latest checkpoint and player pose from disk"):
		return false
	if not _check(await _wait(func(): return _ground_ready() and world.fortress.can_edit() and not world.fortress.is_busy()),
		"saved meshes and colliders published after reload"):
		return false
	var restored_sdf: float = world.tool.get_voxel_f(SAMPLE)
	var restored_y := _ground_height()
	_report.ground.restored_sdf = restored_sdf
	_report.ground.restored_y = restored_y
	return _check(absf(restored_sdf - ready_sdf) < .001 and absf(restored_y - _report.ground.repair_y) < .01 \
		and world.fortress.actor("Span1").solid_count() == 0 and world.fortress.actor("Raven").solid_count() == raven_samples \
		and world.fortress.debris.active_count() > 0,
		"reloaded terrain SDF, physics ray, detached span and physical debris agree with the checkpoint")


func _run() -> void:
	# Each condition has its own wall-clock deadline, plus a guard for script errors.
	get_tree().create_timer(180.0, true, false, true).timeout.connect(_timeout)
	var success := await _exercise()
	_flight(false)
	_check(success, "mixed-world route completed")
	for label in ["castle_busy", "debris_moving", "busy_and_moving", "after_repair_publication", "after_castle_publication"]:
		var bucket: Dictionary = _metrics.get(label, {})
		_check(bucket.get("frames", 0) > 0 and bucket.get("ray_hits", 0) > 0 \
			and bucket.get("flight_metres", 0.0) > .01, label + " observed real frame, ray and input-driven travel progress")
	_check(_district_errors.is_empty(), "no district job failures")
	_report.metrics = _metrics
	_report.errors = _errors + _district_errors
	_report.passed = _report.errors.is_empty()
	_report.engine = Engine.get_version_info().string
	_report.physics_backend = get_tree().root.world_3d.direct_space_state.get_class()
	_report.display = DisplayServer.get_name()
	_report.profile = world.profile if is_instance_valid(world) else ""
	_report.binary_revision = VoxelEngine.get_version_git_hash()
	await _emit_report(JSON.stringify(_report))
	print("WORLD INTERACTION ", "PASS" if _report.passed else "FAIL")
	if is_instance_valid(world):
		world.stop(0 if _report.passed else 1)
	else:
		get_tree().quit(0 if _report.passed else 1)


func _timeout() -> void:
	printerr("WORLD INTERACTION FAIL timeout")
	get_tree().quit(2)


func _emit_report(report: String) -> void:
	if not OS.get_cmdline_user_args().has("--log-report"):
		print("WORLD_INTERACTION_JSON ", report)
		return
	# Android truncates individual log messages. Base64 keeps the payload ASCII;
	# each indexed piece fits in the log and is emitted in a separate frame.
	var bytes := report.to_utf8_buffer()
	var encoded := Marshalls.raw_to_base64(bytes)
	var count := ceili(float(encoded.length()) / LOG_CHUNK_BYTES)
	for index in count:
		print("WORLD_INTERACTION_PART %d/%d %s" % [index + 1, count,
			encoded.substr(index * LOG_CHUNK_BYTES, LOG_CHUNK_BYTES)])
		await get_tree().process_frame
	print("WORLD_INTERACTION_END %d %d %d %s" % [count, encoded.length(), bytes.size(), report.sha256_text()])
	await get_tree().process_frame
