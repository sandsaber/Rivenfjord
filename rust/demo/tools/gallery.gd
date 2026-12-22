extends Node3D
## Retract two piers under a loaded timber gallery, keeping its left end fixed.
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const Pool = preload("res://addons/rivenfjord/debris.gd")
const Beam = preload("res://addons/rivenfjord/beam.gd")
const Citadel = preload("res://fortress/citadel.gd")
const Atmosphere = preload("res://art/atmosphere.gd")
const STEPS := 360
const FLOOR := 1.5
const SOFFIT := 5.0
const PROPS := [-.75, 3.5]
const REMOVE := [60, 150]
var castle := Citadel.new()
var pool := Pool.new()
var beam := Beam.new()
var actor := Actor.new()
var piers: Array[Node3D] = []
var cargo: RigidBody3D
var socket := StreamPeerTCP.new()
var trial := "thin"
var film := false
var tick := 0
var legacy_ratio := 0.0
var legacy_strain := 0.0
var report := {"stages":[], "failed_at":-1, "released_at":-1, "pieces":0, "errors":[]}


func _ready() -> void:
	_run.call_deferred()


func _box(parent: Node3D, at: Vector3, size: Vector3, finish: String) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = castle._solids.box(size)
	part.material_override = castle._finish.paint[finish]
	part.position = at
	parent.add_child(part)
	return part


func _shape(parent: CollisionObject3D, size: Vector3, at := Vector3.ZERO) -> void:
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = size
	shape.shape = box
	shape.position = at
	parent.add_child(shape)


func _harbour(posts: Array = PROPS) -> void:
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	castle.position = Vector3(69, -25, 19)
	add_child(castle)
	castle.setup(field)
	var camera := Camera3D.new()
	camera.position = Vector3(4.5, 8.3, 14.8)
	camera.fov = 34
	add_child(camera)
	camera.look_at(Vector3(-.6, 4.65, 0))
	var quay := StaticBody3D.new()
	add_child(quay)
	_box(quay, Vector3(0, .45, 0), Vector3(17, 2.1, 6), "granite")
	_shape(quay, Vector3(17, 2.1, 6), Vector3(0, .45, 0))
	var abutment := _box(quay, Vector3(-5.65, 5, 0), Vector3(3.3, 7, 4), "granite")
	_shape(quay, Vector3(3.3, 7, 4), abutment.position)
	_box(quay, Vector3(-5.65, 8.6, 0), Vector3(3.6, .28, 4.35), "pale")
	for i in 3:
		_box(quay, Vector3(-6.9 + 1.23*i, 9.1, 1.84), Vector3(.65, .85, .62), "granite")
	for y in [2., 4.65, 7.8]:
		_box(quay, Vector3(-5.65, y, 0), Vector3(3.32, .22, 4.22), "pale")
	castle._trim.begin(abutment)
	castle._trim.standard(Vector3(.5, 2.65, 2.05), Vector3.BACK)
	castle._trim.lantern(Vector3(1.1, -1.4, 2.28))
	castle._trim.end()
	for x in posts:
		var pier := StaticBody3D.new()
		pier.position = Vector3(x, SOFFIT, 0)
		add_child(pier)
		piers.append(pier)
		_box(pier, Vector3(0, -1.85, 0), Vector3(.67, 3.3, 1.55), "oak")
		_box(pier, Vector3(0, -.14, 0), Vector3(1.04, .28, 1.95), "tar")
		for y in [-.42, -.62, -3.1]:
			_box(pier, Vector3(0, y, 0), Vector3(.75, .12, 1.64), "copper")
		_shape(pier, Vector3(.67, 3.5, 1.55), Vector3(0, -1.75, 0))
		_box(quay, Vector3(x, FLOOR - .01, 0), Vector3(1.3, .04, 2.12), "iron")


func _setup(depth: float) -> void:
	_harbour()
	add_child(pool)
	pool.substrates["Gallery"] = 2
	pool.lifetime = 0
	var wood: ArrayMesh = castle._solids.box(Vector3(8, depth, 2)).duplicate()
	wood.surface_set_material(0, castle._finish.paint.oak)
	var source := MeshInstance3D.new()
	source.mesh = wood
	source.position = Vector3(0, SOFFIT + depth * .5, 0)
	add_child(source)
	actor.pitch = .125
	actor.adaptive = false
	actor.material_id = 2
	actor.support_faces = 1
	actor.debris_source_id = "Gallery"
	actor.debris_pool = pool
	actor.max_fragments = 4
	actor.threaded = false
	actor.interior_material = castle._finish.paint.wood_core
	actor.failed.connect(_error)
	pool.failed.connect(_error)
	actor.fragments_ready.connect(_released)
	add_child(actor)
	if not actor.setup(source) or not actor.prepare():
		_error("Failed to prepare timber")
	cargo = RigidBody3D.new()
	cargo.mass = 400.
	cargo.collision_mask = 9
	cargo.position = Vector3(2.25, SOFFIT + depth + .61, 0)
	add_child(cargo)
	_shape(cargo, Vector3(1.6, 1.2, 1.4))
	var crate := _box(cargo, Vector3.ZERO, Vector3(1.6, 1.2, 1.4), "cedar")
	for x in [-.66, .66]:
		_box(cargo, Vector3(x,0,0), Vector3(.12, 1.22, 1.44), "iron")
	castle._trim.begin(crate)
	for z in [-.71, .71]:
		for side in [-1, 1]:
			castle._trim.beam(Vector3(-.61, -.49*side, z), Vector3(.61,.49*side,z), .08, .11, Color("f0b767"))
	castle._trim.end()


func _error(reason: String) -> void:
	report.errors.append(reason)
	push_error(reason)


func _released(parts: Array) -> void:
	report.released_at = tick
	report.pieces = parts.size()
	var total := actor.solid_count()
	for part in parts:
		total += part.solid_count()
	report.accounted = total
	if total != actor.initial_solid_count or parts.size() != pool.active_count():
		_error("Material or ownership mismatch")


func _step(depth: float, loads: PackedVector2Array) -> void:
	var active := PackedFloat32Array()
	for i in piers.size():
		var offset := clampf((tick - REMOVE[i] + 1) / 30., 0., 1.)
		piers[i].position.y = SOFFIT - offset * 4.
		if piers[i].position.y >= SOFFIT:
			active.append(piers[i].position.x)
	if report.failed_at >= 0:
		return
	if report.stages.size() != 3 - active.size():
		var start := Time.get_ticks_usec()
		var old: Dictionary = actor.volume.section_stress(2, 650., cargo.mass, Vector3(loads[0].x, depth * .5, 0))
		if not beam.assess(actor, active, loads) or old.is_empty():
			_error("Missing beam solution")
			return
		legacy_ratio = old.ratio
		legacy_strain = 0.
		var r := beam.result
		report.stages.append({"tick":tick, "props":Array(active), "props_n":Array(r.props_n),
			"mass_kg":r.mass_kg, "root_n":r.root_n, "root_nm":r.root_nm, "peak":r.peak,
			"first_x":r.first_x, "pitch":r.pitch, "ratios":Array(r.ratios), "legacy":old.ratio,
			"assess_us":Time.get_ticks_usec()-start})
	if trial == "legacy":
		if legacy_ratio > 1.:
			legacy_strain += 1. / (60. * clampf(.65 / sqrt(legacy_ratio - 1.), .18, 1.2))
			if legacy_strain >= 1. and actor.crush_overload(cargo.mass, 0, Vector3(loads[0].x, depth * .5, 0)):
				report.failed_at = tick
	elif beam.advance(actor, active, loads, 1./60.):
		report.failed_at = tick


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	if socket.put_data(data) != OK:
		_error("Gallery stream interrupted")


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var probe := "--gallery-audit" in args
	if probe:
		if socket.connect_to_host("127.0.0.1", 42910) != OK:
			get_tree().quit(2)
			return
		var deadline := Time.get_ticks_msec() + 10000
		while socket.get_status() != StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes() < 2:
			socket.poll()
			if Time.get_ticks_msec() > deadline:
				get_tree().quit(2)
				return
			OS.delay_msec(1)
		var index := socket.get_u8()
		if index > 2:
			get_tree().quit(2)
			return
		trial = ["legacy", "thin", "deep"][index]
		film = socket.get_u8() == 1
	elif "--deep" in args:
		trial = "deep"
	elif "--legacy" in args:
		trial = "legacy"
	var depth := 2. if trial == "deep" else 1.
	_setup(depth)
	for i in 50:
		await get_tree().process_frame
	if actor.is_busy() or not actor.volume or not report.errors.is_empty():
		get_tree().quit(2)
		return
	var loads := PackedVector2Array([Vector2(cargo.position.x, cargo.mass)])
	report.trial = trial
	report.depth = depth
	report.platform = OS.get_name()
	report.godot = Engine.get_version_info().string
	report.solver = get_world_3d().direct_space_state.get_class()
	report.revision = VoxelEngine.get_version_git_hash()
	report.initial = actor.initial_solid_count
	report.cargo_x = cargo.position.x
	report.heights = []
	report.cargo_kg = cargo.mass
	var first := Engine.get_physics_frames()
	for i in STEPS:
		tick = i
		if Engine.get_physics_frames() != first + tick:
			_error("Clock drift")
			break
		_step(depth, loads)
		report.heights.append(cargo.position.y)
		if film and i % 2 == 0:
			await RenderingServer.frame_post_draw
			_send(i, get_viewport().get_texture().get_image().save_jpg_to_buffer(.9))
		await get_tree().process_frame
	report.drop = report.heights[0] - report.heights[-1]
	report.end = Engine.get_physics_frames() - first
	report.busy = actor.is_busy() or pool.is_busy()
	print("GALLERY ", trial, " ", report.failed_at, " ", report.released_at, " ", report.drop, " m ", report.initial)
	for stage in report.stages:
		print("LOAD ", stage.tick, " ", stage.props_n, " ", stage.ratios[stage.peak], " ", stage.legacy)
	if probe:
		_send(-1, JSON.stringify(report).to_utf8_buffer())
		await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty() or report.busy or (trial == "thin") != (report.drop > 1.)))
