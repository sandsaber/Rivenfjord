extends SceneTree
## Render a real voxel body and a trim marker. Read pixels independently
## of the physical transform. Run once per --fixed-fps value on a display.
const Pool = preload("res://addons/rivenfjord/debris.gd")
const SPEED := 4.0
const START := -2.4
class Source extends Node3D:
	var material_id := 1
	var layer := 8
	var material: Material

	func material_for(_slot: int) -> Material:
		return material


var pool := Pool.new()
var camera := Camera3D.new()
var white := StandardMaterial3D.new()
var prior
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		push_error(label)
		failed = true


func _material(_slot: int) -> Material:
	return white


func _centre(image: Image, y: int) -> float:
	var first := -1
	var last := -1
	for x in image.get_width():
		if image.get_pixel(x, y).r > .8:
			if first < 0:
				first = x
			last = x
	if first == -1:
		return -1
	return (first + last + 1) * .5


func _pass(rate: int, pan: bool) -> void:
	camera.position = Vector3(0, 0, 5)
	var box := BoxMesh.new()
	box.size = Vector3(.8, .8, .8)
	var field := RivenVolume.new()
	_check(field.prepare(box, Vector3.ONE, .1, 2, false, false), "prepare")
	field.invalidate_all()
	_check(field.rebuild(false, -1, 0, 0, []), "mesh")
	pool.spawn([field], Transform3D(Basis.IDENTITY, Vector3(START, 0, 0)), _material)
	while pool.is_busy():
		await process_frame
	var body = pool.members()[0]
	if pan:
		_check(prior == body, "pool did not reuse the previous body")
	prior = body
	body.gravity_scale = 0.0
	body.linear_damp_mode = RigidBody3D.DAMP_MODE_REPLACE
	body.linear_damp = 0
	body.linear_velocity = Vector3.RIGHT * SPEED
	_trim(body)
	var edit_done := false
	var edit := OS.get_cmdline_user_args().has("--edit")
	var count: int = field.solid_count()
	var last := 0.0
	var repeats := 0
	var jump := 0.0
	var max_error := 0.0
	var separated := 0.0
	var first_error := 0.0
	var tick := Engine.get_physics_frames()
	for i in rate:
		if i == rate / 3 and edit:
			pool.body_changed.connect(func(_id: String): _trim(body), CONNECT_ONE_SHOT)
			var hit := {"collider": body, "normal": Vector3.UP, "position": body.to_global(Vector3.UP * .4)}
			_check(pool.sculpt(hit, .15, false), "Moving brush missed")
		if edit and body.volume.solid_count() < count:
			edit_done = true
		camera.position.x = 0.8 * i / rate if pan else 0.0
		await RenderingServer.frame_post_draw
		var image := root.get_texture().get_image()
		var scale := image.get_height() / camera.size
		var x := _centre(image, image.get_height() / 2)
		var pin := _centre(image, roundi(image.get_height() / 2.0 - .7 * scale))
		if x < 0 or pin < 0:
			_check(false, "Missing tile or trim at frame %d" % i)
			break
		separated = maxf(separated, absf(pin - x))
		var at := (x - image.get_width() * .5) / scale + camera.position.x
		if i == 0:
			first_error = absf(at - START)
		if i > 4:
			var step := at - last
			repeats += int(absf(step) < .45 / scale)
			jump = maxf(jump, absf(step))
			max_error = maxf(max_error, absf(step - SPEED / rate))
		last = at
		await process_frame
	var ticks := Engine.get_physics_frames() - tick
	print("FRAME_CHECK ", JSON.stringify({"rate":rate,"pan":pan,"ticks":ticks,
		"edit_done":edit_done,"interpolation":physics_interpolation,"repeats":repeats,"max_step":jump,
		"step_error":max_error,"trim_px":separated,"spawn_error":first_error}))
	_check(not edit or edit_done, "Moving edit did not publish")
	_check(absi(ticks - 60) <= 1 and separated <= 1.5 and first_error < .1, "Handoff discontinuity")
	if not OS.get_cmdline_user_args().has("--reference"):
		_check(physics_interpolation and repeats == 0 and max_error < .025, "Uneven rendered motion")
	await physics_frame
	body.linear_velocity = Vector3.ZERO
	body.sleeping = true
	var rest: Vector3 = body.global_position
	for i in 4:
		await physics_frame
	_check(body.sleeping and body.global_position.is_equal_approx(rest), "Sleep drift")
	pool.clear()


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or DisplayServer.get_name() == "headless":
		quit(2)
		return
	var rate := int(args[0])
	_check(Engine.physics_ticks_per_second == 60 and rate in [60, 90, 120, 144], "Invalid timing")
	camera.physics_interpolation_mode = Node.PHYSICS_INTERPOLATION_MODE_OFF
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 4
	root.add_child(camera)
	camera.make_current()
	white.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	if "interpolate_visuals" in pool:
		pool.interpolate_visuals = true
	root.add_child(pool)
	for i in 12:
		await process_frame
	await _pass(rate, false)
	await _pass(rate, true)
	if not OS.get_cmdline_user_args().has("--reference"):
		await _assembly()
	pool.free()
	quit(int(failed))


func _trim(body: RigidBody3D) -> void:
	var trim := MeshInstance3D.new()
	trim.mesh = BoxMesh.new()
	trim.mesh.size = Vector3(.28, .28, .28)
	trim.material_override = white
	trim.position.y = .7
	body.set_detail(trim)


func _assembly() -> void:
	camera.position.x = 0.0
	var source := Source.new()
	source.material = white
	root.add_child(source)
	var batches := []
	var pieces := []
	for i in 3:
		source.position.x = -2.0 + i
		var field := RivenVolume.new()
		_check(field.prepare(BoxMesh.new(), Vector3.ONE, .1, 2, false, false), "prepare assembly")
		var batch := pool.stage([field], source, "block", 0)
		batch.jobs[0].joints = PackedInt32Array([i + 1] if i < 2 else [])
		batches.append(batch)
	for batch in batches:
		while not batch.ready():
			await process_frame
		pieces.append(batch.bodies[0])
	_check(pieces.has(prior), "Assembly needs a recycled member")
	while pool.prepare_groups(batches, [pieces]) == 0:
		await process_frame
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	_check(_centre(image, image.get_height() / 2) < 0, "Hidden batch became visible")
	_check(pool.publish_all(batches, [pieces]), "Assembly handoff")
	var host: RigidBody3D = pieces[0].assembly
	host.gravity_scale = 0.0
	for part in pieces:
		_check(part._model.global_transform.is_equal_approx(part.global_transform), "Stale assembly pose")
	host.linear_velocity = Vector3.RIGHT * SPEED
	for i in 6:
		await physics_frame
	var first = pieces[0]
	var ray := PhysicsRayQueryParameters3D.create(first.global_position + Vector3.UP * 2,
		first.global_position, 8)
	var contact := root.world_3d.direct_space_state.intersect_ray(ray)
	_check(pool.member_at_contact(contact) == first and pool.sculpt(contact, .18, false), "Assembly ray edit")
	while pool.is_busy():
		await process_frame
	await RenderingServer.frame_post_draw
	_check(first.assembly == null and pieces[1].assembly != null and pieces[1].assembly == pieces[2].assembly,
		"Split lost the remaining joint")
	var span: float = pieces[1]._model.global_position.distance_to(pieces[2]._model.global_position)
	_check(absf(span - 1.0) < .001, "Connected trim moved independently")
	pool.clear()
	source.free()
