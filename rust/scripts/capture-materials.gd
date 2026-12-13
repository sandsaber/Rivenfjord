extends SceneTree
## Six identical contact tests in a single Godot world. Run the Jolt demo
## at 16:9 with --fixed-fps 60. Headless checks do not write images.
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const Pool = preload("res://addons/rivenfjord/debris.gd")
const Finish = preload("res://fortress/finishes.gd")
const Solids = preload("res://fortress/solids.gd")
const FRAMES := 240
const TITLES := ["Glass", "Wood", "Brick", "Stone", "Concrete", "Metal"]
const IDS := [6, 2, 3, 1, 4, 5]
const TINT := ["83e1ea", "f7c18b", "ed916f", "b6c5dc", "e2d9be", "9fbdec"]
const SIZE := Vector3(3.65, 2.1, 0.34)
const OUTPUT := "user://materials"

class Ball extends RigidBody3D:
	var wall: Node3D
	var hit: Callable
	var incoming := Vector3.ZERO
	var spent := false

	func _integrate_forces(state: PhysicsDirectBodyState3D) -> void:
		if spent:
			return
		if not state.get_contact_count():
			incoming = state.linear_velocity
			return
		spent = true
		var point := state.get_contact_collider_position(0)
		var inward := -state.get_contact_local_normal(0)
		hit.call_deferred(wall, state.get_contact_collider_object(0), point, inward,
				mass, incoming.dot(inward))


var studio := Node3D.new()
var pool := Pool.new()
var camera := Camera3D.new()
var walls: Array[Actor] = []
var labels: Array[Label] = []
var counts := {}
var hits := 0
var failed := false
var clock := 0
var overlay := CanvasLayer.new()
var bold := FontVariation.new()


func _initialize() -> void:
	_run.call_deferred()


func _paint(color: String, metallic: float = 0.0) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(color)
	mat.metallic = metallic
	mat.roughness = 0.65
	return mat


func _box(center: Vector3, size: Vector3, mat: Material, solid := false) -> void:
	var model := MeshInstance3D.new()
	var shape := BoxMesh.new()
	shape.size = size
	shape.material = mat
	model.mesh = shape
	model.position = center
	studio.add_child(model)
	if solid:
		var floor_body := StaticBody3D.new()
		var collider := CollisionShape3D.new()
		var block := BoxShape3D.new()
		block.size = size
		collider.shape = block
		floor_body.add_child(collider)
		floor_body.position = center
		studio.add_child(floor_body)


func _label(text: String, pos: Vector2, width: float, size: int, color: String, right := false) -> Label:
	var label := Label.new()
	label.position = pos
	label.size = Vector2(width, size * 1.5)
	label.text = text
	label.add_theme_font_override("font", bold)
	label.add_theme_font_size_override("font_size", size)
	label.add_theme_color_override("font_color", Color(color))
	if right:
		label.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
	overlay.add_child(label)
	return label


func _setup() -> void:
	root.add_child(studio)
	studio.add_child(pool)
	studio.add_child(overlay)
	root.msaa_3d = Viewport.MSAA_4X
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.keep_aspect = Camera3D.KEEP_WIDTH
	camera.size = 15.6
	camera.position = Vector3(2.2, 6.7, 24)
	studio.add_child(camera)
	camera.look_at(Vector3(0, 4.4, 0))
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("101e29")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("dbedff")
	env.ambient_light_energy = 0.55
	camera.environment = env
	var key := DirectionalLight3D.new()
	key.light_color = Color("ffe6cb")
	key.light_energy = 1.3
	key.shadow_enabled = true
	key.directional_shadow_max_distance = 36
	key.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	key.shadow_bias = 0.05
	studio.add_child(key)
	key.look_at(Vector3(0.55, -0.84, -0.59))
	var rim := DirectionalLight3D.new()
	rim.light_color = Color("b2e8ff")
	rim.light_energy = 0.85
	studio.add_child(rim)
	rim.look_at(Vector3(-0.3, -0.18, 1.0))
	bold.base_font = ThemeDB.fallback_font
	bold.variation_embolden = 0.55
	var screen := root.get_visible_rect().size
	var scale := screen.x / 1920.0
	_label("RIVENFJORD    /    MATERIAL RESPONSE", Vector2(70, 36) * scale,
		1000 * scale, roundi(32 * scale), "ffce81")
	_label("200 kg     ·     20 m/s     ·     40 kJ", Vector2(1000, 36) * scale,
		840 * scale, roundi(30 * scale), "c0dce5", true)
	var paint := Finish.new()
	var glass := _paint("61beca", 0.22)
	glass.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glass.albedo_color.a = 0.66
	glass.roughness = 0.16
	var mats := [glass, paint.paint.pine, paint.paint.brick, paint.paint.granite,
		_paint("c8c0af"), _paint("9badc5", 0.58)]
	var solids := Solids.new()
	var shelf := _paint("364f60")
	var back := _paint("172e3b")
	for i in IDS.size():
		var at := Vector3((i % 3 - 1) * 4.95, 5.84 if i < 3 else 2.16, 0)
		_box(at + Vector3(0, -1.16, 0.40), Vector3(4.5, 0.22, 4.92), shelf, true)
		_box(at + Vector3(0, -1.2, 2.88), Vector3(4.45, 0.035, 0.02), _paint(TINT[i]))
		_box(at + Vector3(0, 0.1, -2.0), Vector3(4.5, 2.8, 0.16), back, true)
		var source := MeshInstance3D.new()
		source.mesh = solids.box(SIZE)
		source.material_override = mats[i]
		source.position = at
		studio.add_child(source)
		var panel := Actor.new()
		panel.material_id = IDS[i]
		panel.debris_source_id = TITLES[i]
		panel.debris_pool = pool
		panel.pitch = 0.065
		panel.threaded = false
		panel.tiles_per_frame = 128
		panel.apply_budget_us = 50000
		panel.activation = Actor.Activation.EAGER
		panel.dust_count = 0
		panel.chip_count = 0
		panel.fragments_ready.connect(_pieces.bind(panel, i))
		studio.add_child(panel)
		if not panel.setup(source):
			failed = true
		walls.append(panel)
		var line := camera.unproject_position(at + Vector3(0, 1.56, 0))
		_label(TITLES[i], line - Vector2(232 * scale, 0), 255 * scale, roundi(34 * scale), "f6f5ee")
		labels.append(_label("", line, 225 * scale, roundi(26 * scale), TINT[i], true))


func _launch(wall: Actor) -> void:
	var ball := Ball.new()
	ball.hit = _strike
	ball.wall = wall
	ball.mass = 200
	ball.max_contacts_reported = 4
	ball.continuous_cd = true
	ball.collision_layer = 16
	ball.collision_mask = 9
	ball.linear_damp_mode = RigidBody3D.DAMP_MODE_REPLACE
	ball.linear_damp = 0.0
	ball.physics_material_override = PhysicsMaterial.new()
	ball.physics_material_override.bounce = 0.32
	var collider := CollisionShape3D.new()
	var sphere := SphereShape3D.new()
	sphere.radius = 0.23
	collider.shape = sphere
	ball.add_child(collider)
	var visual := MeshInstance3D.new()
	var shell := SphereMesh.new()
	shell.radius = sphere.radius
	shell.height = sphere.radius * 2
	shell.material = _paint("ffbb42", 0.25)
	visual.mesh = shell
	ball.add_child(visual)
	ball.position = wall.global_position + Vector3(-1.6, 0, 10.40)
	ball.linear_velocity = Vector3(3.2, 0.25 * ProjectSettings.get_setting("physics/3d/default_gravity"), -20)
	studio.add_child(ball)


func _strike(wall: Actor, other: Object, point: Vector3, inward: Vector3, mass: float, speed: float) -> void:
	if not other or other.get_parent() != wall or absf(speed - 20.0) > 0.01:
		push_error("Unexpected specimen or closing speed %s" % speed)
		failed = true
		return
	hits += 1
	if not wall.collide(point, inward, mass, speed, 1.6, 12):
		failed = true


func _pieces(parts: Array, wall: Actor, index: int) -> void:
	var detached := 0
	for part in parts:
		detached += part.solid_count()
	if wall.solid_count() + detached != wall.initial_solid_count:
		failed = true
	counts[index] = wall.stats().impact_samples
	labels[index].text = "%d pieces" % parts.size()
	print("SPECIMEN ", TITLES[index], " ", clock, " ", counts[index], " ", parts.size())


func _run() -> void:
	_setup()
	var headless := DisplayServer.get_name() == "headless"
	if not headless and DirAccess.make_dir_recursive_absolute(OUTPUT) != OK:
		quit(1)
		return
	pool.spawns_per_frame = 64
	pool.activation_budget_us = 50000
	for i in 12:
		await process_frame
	var first := Engine.get_physics_frames()
	for i in FRAMES:
		clock = i
		if i == 42:
			for panel in walls:
				_launch(panel)
		if not headless:
			await RenderingServer.frame_post_draw
			if root.get_texture().get_image().save_png(OUTPUT + "/frame-%04d.png" % i) != OK:
				failed = true
		if Engine.get_physics_frames() != first + i:
			failed = true
		await process_frame
	if counts.size() != 6 or hits != 6 or pool.is_busy():
		failed = true
	else:
		for i in range(1, 6):
			if counts[i] >= counts[i - 1]:
				failed = true
	if not failed:
		print("MATERIALS PASS ", pool.active_count(), " bodies")
	quit(int(failed))
