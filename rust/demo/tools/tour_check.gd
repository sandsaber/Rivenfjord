extends SceneTree
## The demo as a player starts it: it flies past every place by itself, touches
## no wall, hands over a walker and takes the camera back.
const Scene = preload("res://world.tscn")
const LENS := .5
## Degrees in a second. A quicker turn is hard to watch.
const TURN_LIMIT := 60.0
## The skylight of the grotto. The flight leaves the ground through it.
const WELL := Vector3(-104, 14, -36)
var _failed := false
var _folder := "tour-check-%d" % OS.get_process_id()


func _initialize() -> void:
	create_timer(100.0).timeout.connect(func():
		push_error("The check took too long")
		quit(1))
	_run.call_deferred()


func _check(condition: bool, label: String) -> void:
	print("PASS " if condition else "FAIL ", label)
	_failed = _failed or not condition


func _press(code: Key, down: bool) -> void:
	var event := InputEventKey.new()
	event.keycode = code
	event.physical_keycode = code
	event.pressed = down
	Input.parse_input_event(event)


func _tap(code: Key) -> void:
	_press(code, true)
	_press(code, false)
	# The event waits for the next frame, and the picture for the one after.
	for i in 4:
		await process_frame


func _open(visitor: bool) -> Node3D:
	var world: Node3D = Scene.instantiate()
	world.set_meta("test_directory", _folder)
	if visitor:
		world.set_meta("visitor", true)
	root.add_child(world)
	while not world.playing:
		await process_frame
	return world


func _close(world: Node3D) -> void:
	world.terrain.shutdown_and_flush()
	world.queue_free()
	await create_timer(.5).timeout


func _wait(condition: Callable, seconds: float) -> bool:
	var end := Time.get_ticks_msec() + seconds * 1000.0
	while not condition.call():
		if Time.get_ticks_msec() > end:
			return false
		await physics_frame
	return true


func _route(world: Node3D) -> void:
	var tour = world.tour
	# Only the ground near the camera has colliders, and the skylight is the one
	# place where the height of the coast says nothing.
	world.touring = false
	world.explorer.place(WELL, WELL + Vector3.LEFT)
	var column := func(): return not world.explorer.cast(WELL + Vector3.LEFT * 4, Vector3.DOWN, 30.0, 1).is_empty()
	_check(await _wait(column, 20.0), "the ground of the skylight loads")
	for i in 60:
		await physics_frame
	var ball := SphereShape3D.new()
	ball.radius = LENS
	var query := PhysicsShapeQueryParameters3D.new()
	query.shape = ball
	query.collision_mask = 15
	var touched := []
	var fastest := 0.0
	var before := Quaternion.IDENTITY
	var distance := 0.0
	while distance < tour.length:
		tour.travelled = distance
		var pose: Array = tour.at(distance)
		var eye: Vector3 = pose[0]
		query.transform = Transform3D(Basis.IDENTITY, eye)
		var under_ground := eye.x < -28.0 and eye.x > -116.0 and absf(eye.z + 31.0) < 13.0
		if not world.get_world_3d().direct_space_state.intersect_shape(query, 1).is_empty() \
				or (not under_ground and eye.y < world.field.height_at(eye.x, eye.z) + 1.0):
			touched.append(eye.snapped(Vector3.ONE * .1))
		var look := Basis.looking_at(pose[1] - eye).get_rotation_quaternion()
		if distance > 0.0:
			fastest = maxf(fastest, rad_to_deg(look.angle_to(before)) * tour._pace() / .5)
		before = look
		distance += .5
	_check(touched.is_empty(), "the flight touches nothing: %s" % [touched.slice(0, 5)])
	_check(fastest < TURN_LIMIT, "the camera turns by %.0f degrees a second at most" % fastest)
	tour.travelled = 0.0
	world.touring = true


func _run() -> void:
	var world := await _open(true)
	var walker = world.explorer
	_check(world.touring and world.town != null, "the demo starts with the flight, and with the town")
	var from: Vector3 = walker.position
	for i in 60:
		await process_frame
	_check(walker.position.distance_to(from) > .5, "the camera moves by itself")
	_check(not walker.figure.visible and Input.mouse_mode != Input.MOUSE_MODE_CAPTURED, "the flight leaves the mouse alone")
	await _route(world)
	await _tap(KEY_ENTER)
	_check(not world.touring, "Enter starts free play")
	_check(await _wait(func(): return walker.is_on_floor(), 15.0), "the walker lands")
	_check(walker.figure.visible and walker.position.distance_to(world.START) < 20.0, "and is seen at the start")
	var ground: float = world.field.height_at(walker.position.x, walker.position.z)
	_check(absf(walker.position.y - .9 - ground) < .6, "and stands on the ground")
	from = walker.position
	_press(KEY_W, true)
	for i in 60:
		await physics_frame
	_press(KEY_W, false)
	_check(walker.position.distance_to(from) > 2.5 and walker.is_on_floor(), "W walks")
	await _tap(KEY_X)
	_check(not walker.figure.visible and walker.sight().is_equal_approx(walker.camera.global_position), "X looks through their eyes")
	await _tap(KEY_X)
	for i in 10:
		await physics_frame
	_check(not world.dirty, "neither flight nor walk marks the world as changed")
	from = walker.position
	await _tap(KEY_ENTER)
	_check(world.touring and not walker.figure.visible, "Enter returns to the flight")
	for i in 30:
		await process_frame
	world.save_world(true)
	_check(await _wait(func(): return not world.ticket and world.archive.serial == 1, 10.0), "a save during the flight")
	await _close(world)
	world = await _open(true)
	walker = world.explorer
	_check(world.touring, "the next start flies again")
	world._command("mode")
	_check(await _wait(func(): return walker.is_on_floor(), 15.0), "the menu starts free play as well")
	_check(walker.position.distance_to(from) < .5, "the walker is where they were left: %s" % walker.position.distance_to(from))
	await _close(world)
	world = await _open(false)
	_check(not world.touring and world.town == null, "a check gets the coast without either")
	await _close(world)
	print("TOUR FAIL" if _failed else "TOUR PASS")
	quit(int(_failed))
