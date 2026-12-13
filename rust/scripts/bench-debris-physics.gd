extends SceneTree
## Fixed simulation step, no renderer. Measure elapsed time between physics
## callbacks, including the scene update. Do not interpret these as FPS.
const Debris = preload("res://addons/rivenfjord/debris.gd")
const COUNT := 64
const STEPS := 480
var _pool := Debris.new()
var _model: Mesh
var _inner := StandardMaterial3D.new()
var _failure := ""


func _initialize() -> void:
	_run.call_deferred()


func material_count() -> int:
	return _model.get_surface_count()


func _material(id: int) -> Material:
	return _inner if id < 0 else _model.surface_get_material(id)


func _load(path: String) -> bool:
	var loader := GLTFDocument.new()
	var state := GLTFState.new()
	if loader.append_from_file(path, state) != OK:
		return false
	var scene := loader.generate_scene(state)
	if not scene:
		return false
	var sources := scene.find_children("*", "MeshInstance3D", true, false)
	if scene is MeshInstance3D:
		sources.append(scene)
	if sources.size() == 1:
		_model = sources[0].mesh
	scene.free()
	return _model != null


func _spawn() -> bool:
	var base := RivenVolume.new()
	if not base.prepare(_model, Vector3.ONE, 0.125, 1, false, false) or base.poll() != 1:
		return false
	_pool.lifetime = 0
	_pool.max_bodies = COUNT
	_pool.failed.connect(func(reason: String): _failure = reason)
	root.add_child(_pool)
	# Use the same input geometry on each backend. An actual cut across
	# the lower section must disconnect one perforated upper piece.
	for i in COUNT:
		var wall := base.fork_edit()
		if wall.edit(0, 0, Vector3(0, 1.95, 0), Vector3.ONE * 0.47, Vector3.ZERO, 1, null) <= 0:
			return false
		if wall.edit(0, 1, Vector3(0, 0.66, 0), Vector3(3, 0.2, 1), Vector3.ZERO, 1, null) <= 0:
			return false
		if not wall.rebuild(false, 4, 1, 8, []) or wall.poll() != 1:
			return false
		var parts := wall.take_fragments()
		if parts.size() != 1 or parts[0].solid_count() + wall.solid_count() >= base.solid_count():
			return false
		_pool.spawn(parts, Transform3D(Basis.IDENTITY, Vector3(i * 6, 40, 0)), _material, 8, "panel")
	return true


func _measure() -> Dictionary:
	var floor_body := StaticBody3D.new()
	var floor_shape := BoxShape3D.new()
	floor_shape.size = Vector3(160,2,160)
	var collision := CollisionShape3D.new()
	collision.shape = floor_shape
	floor_body.add_child(collision)
	floor_body.position.y = -1
	root.add_child(floor_body)
	if not _spawn():
		return {}
	for i in 200:
		await physics_frame
		if not _pool.is_busy():
			break
	if _pool.is_busy() or _pool.active_count() != COUNT:
		return {}
	var bodies := _pool.get_children()
	var shape_count := 0
	var rng := RandomNumberGenerator.new()
	rng.seed = 731
	# Reset every pose and velocity at the same tick after all uploads.
	for i in COUNT:
		var body: RigidBody3D = bodies[i]
		var tilt := rng.randf_range(-0.2, 0.2)
		body.transform = Transform3D(Basis(Vector3.RIGHT, tilt),
			Vector3((i % 4 - 1.5) * 4.65, 1.8 + (i >> 4) * 3.7, ((i >> 2) % 4 - 1.5) * 2.2))
		body.linear_velocity = Vector3(rng.randf_range(-.3,.3), 0, rng.randf_range(-.7,.7))
		body.angular_velocity = Vector3(tilt * 2, 0, 0)
		body.sleeping = false
		body.reset_physics_interpolation()
		shape_count += body.get_shape_owners().size()
	var rows := []
	var ticks := Engine.get_physics_frames()
	var previous := Time.get_ticks_usec()
	var lowest := INF
	var mean_height := 0.0
	for step in STEPS:
		await physics_frame
		var now := Time.get_ticks_usec()
		var elapsed := now - previous
		previous = now
		var asleep := 0
		mean_height = 0.0
		for body: RigidBody3D in bodies:
			var center := body.to_global(body.center_of_mass)
			if not center.is_finite() or not body.linear_velocity.is_finite() or center.y < -0.5:
				return {}
			mean_height += center.y / COUNT
			lowest = minf(lowest, center.y)
			asleep += int(body.sleeping)
		rows.append([step + 1, elapsed, asleep, mean_height])
	if Engine.get_physics_frames() - ticks != STEPS or mean_height > 5.0 or lowest > 1.0 \
			or _pool.active_count() != COUNT or not _failure.is_empty():
		return {}
	return {"backend":root.world_3d.direct_space_state.get_class(), "bodies":COUNT,
		"ticks":STEPS, "shapes":shape_count, "min_center_y":lowest, "final_height":mean_height,
		"columns":["tick","wall_us","asleep","mean_center_y"], "samples":rows}


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if DisplayServer.get_name() != "headless" or Engine.physics_ticks_per_second != 60 \
			or args.is_empty() or not _load(args[0]):
		quit(2)
		return
	var result := await _measure()
	if result.is_empty():
		push_error("Debris simulation failed. " + _failure)
		quit(1)
		return
	var out := FileAccess.open("user://physics.json", FileAccess.WRITE)
	if not out:
		quit(1)
		return
	out.store_string(JSON.stringify(result))
	out.close()
	print("PHYSICS PASS ", result.backend, " bodies=", COUNT, " shapes=", result.shapes,
		" sleeping=", result.samples[-1][2], " center=", result.final_height)
	quit()
