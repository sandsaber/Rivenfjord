extends SceneTree
## Render the Blender panel before a hit and after two real brush operations.
## Supply the path of panel.glb after --. Use a wide viewport such as 1920x720.
## Add --movie after the path and use --fixed-fps 30 to record the full cycle.
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const Debris = preload("res://addons/rivenfjord/debris.gd")
const OUTPUT := "user://panel-comparison.png"
var _studio := Node3D.new()
var _walls: Array[Actor] = []
var _debris := Debris.new()


func _initialize() -> void:
	_run.call_deferred()


func _setup() -> void:
	root.add_child(_studio)
	root.msaa_3d = Viewport.MSAA_4X
	var cam := Camera3D.new()
	cam.projection = Camera3D.PROJECTION_ORTHOGONAL
	cam.keep_aspect = Camera3D.KEEP_WIDTH
	cam.size = 15.15
	cam.position = Vector3(0, 6.5, 17)
	_studio.add_child(cam)
	cam.look_at(Vector3(0, 1.53, 0))
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("233448")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("c2d7ff")
	env.ambient_light_energy = 0.51
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	env.tonemap_exposure = 0.84
	cam.environment = env
	var floor_node := MeshInstance3D.new()
	var floor_mesh := PlaneMesh.new()
	floor_mesh.size = Vector2(90, 90)
	var floor_material := StandardMaterial3D.new()
	floor_material.albedo_color = Color("10202e")
	floor_material.roughness = 0.88
	floor_mesh.material = floor_material
	floor_node.mesh = floor_mesh
	_studio.add_child(floor_node)
	var floor_body := StaticBody3D.new()
	var floor_collision := CollisionShape3D.new()
	var slab := BoxShape3D.new()
	slab.size = Vector3(90, 1, 90)
	floor_collision.shape = slab
	floor_body.add_child(floor_collision)
	floor_body.position.y = -0.5
	_studio.add_child(floor_body)
	_studio.add_child(_debris)
	var key := DirectionalLight3D.new()
	key.light_color = Color("ffecd3")
	key.light_energy = 1.27
	key.shadow_enabled = true
	key.directional_shadow_max_distance = 28
	key.light_angular_distance = 0.0
	key.directional_shadow_mode = DirectionalLight3D.SHADOW_ORTHOGONAL
	key.shadow_bias = .04
	key.shadow_normal_bias = 0.6
	_studio.add_child(key)
	key.look_at(Vector3(-0.2, -1.0, -0.84))
	var rim := DirectionalLight3D.new()
	rim.light_color = Color("c7ecff")
	rim.light_energy = 0.62
	_studio.add_child(rim)
	rim.look_at(Vector3(-0.2, -0.22, 1))


func _panels(path: String, movie: bool) -> bool:
	var loader := GLTFDocument.new()
	var data := GLTFState.new()
	if loader.append_from_file(path, data) != OK:
		return false
	var scene := loader.generate_scene(data)
	if not scene:
		return false
	var sources := scene.find_children("*", "MeshInstance3D", true, false)
	if scene is MeshInstance3D:
		sources.append(scene)
	if sources.size() != 1:
		scene.free()
		return false
	var model: Mesh = sources[0].mesh
	scene.free()
	var inside := StandardMaterial3D.new()
	inside.albedo_color = Color("dbac75")
	for i in 3:
		var source := MeshInstance3D.new()
		source.mesh = model
		source.rotation.y = -0.34
		source.position.x = (i - 1) * 4.77
		_studio.add_child(source)
		var actor := Actor.new()
		actor.pitch = 0.08
		actor.mode = maxi(0, i - 1)
		actor.interior_material = inside
		actor.support_faces = -1
		_studio.add_child(actor)
		if not actor.setup(source) or actor.solid_count() != -1:
			return false
		if i == 0:
			continue
		if movie:
			actor.support_faces = 4
			actor.threaded = false
			actor.tiles_per_frame = 128
			actor.apply_budget_us = 50000
			actor.fragments_ready.connect(_spawn.bind(actor))
			_walls.append(actor)
			continue
		var point := source.to_global(Vector3(0, 1.52, 0))
		if not actor.stroke(0, point, Vector3.ONE * 0.91):
			return false
		var deadline := Time.get_ticks_msec() + 60000
		while actor.is_busy() and Time.get_ticks_msec() < deadline:
			await process_frame
		if actor.is_busy() or actor.solid_count() <= 0 or actor.solid_count() >= actor.initial_solid_count:
			return false
		print("Panel ", i, " remaining ", actor.solid_count(), "/", actor.initial_solid_count)
	return true


func _spawn(parts: Array, wall: Actor) -> void:
	_debris.spawn(parts, wall.global_transform, wall.material_for, wall.layer, wall.name)


func _stroke(operation: int, center: Vector3, extent: Vector3, shape := 0) -> bool:
	for wall in _walls:
		if wall.is_busy() or not wall.stroke(operation, wall.to_global(center), extent, shape):
			return false
	return true


func _record() -> bool:
	var folder := "user://panel-frames"
	if DirAccess.make_dir_recursive_absolute(folder) != OK:
		return false
	var moved := false
	var center := Vector3(0, 1.52, 0)
	for frame in 240:
		if frame in [16, 29, 42]:
			var radius := 0.31 + (frame - 16) * 0.60 / 26.0
			if not _stroke(0, center, Vector3.ONE * radius):
				return false
		if frame in [76, 222]:
			_debris.clear()
			if not _stroke(2, center, Vector3.ONE * 6.0):
				return false
		if frame in [95, 109, 123]:
			var x := -1.26 if frame == 95 else (1.26 if frame == 109 else 0.0)
			if not _stroke(0, Vector3(x, 0.72, 0), Vector3(0.94, 0.24, 1.0), 1):
				return false
		if frame == 126:
			if _debris.active_count() != 2:
				return false
			for body in _debris.get_children():
				if _debris.owns(body):
					# A push above the centre of mass tips each detached upper piece.
					body.apply_impulse(Vector3.BACK * body.mass * 0.72, Vector3.UP * 2.7)
		if frame == 209:
			var fallen := 0
			for body in _debris.get_children():
				if _debris.owns(body) and body.to_global(body.center_of_mass).y < 1.5:
					fallen += 1
			moved = fallen == 2
		await RenderingServer.frame_post_draw
		if root.get_texture().get_image().save_png(folder + "/panel-%04d.png" % frame) != OK:
			return false
		await process_frame
	for wall in _walls:
		if wall.is_busy() or wall.solid_count() != wall.initial_solid_count:
			return false
	print("Panel simulation ", root.world_3d.direct_space_state.get_class(), " fall=", moved)
	return moved


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or DisplayServer.get_name() == "headless":
		quit(2)
		return
	_setup()
	var movie := args.has("--movie")
	if not await _panels(args[0], movie):
		push_error("Panel import or damage failed")
		quit(1)
		return
	if movie:
		if not await _record():
			push_error("Panel capture, detachment or restoration failed")
			quit(1)
			return
		print("PANEL MOVIE PASS ", ProjectSettings.globalize_path("user://panel-frames"))
		quit()
		return
	await create_timer(1.0).timeout
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	if image.save_png(OUTPUT) != OK:
		quit(1)
		return
	print("PANEL PASS ", ProjectSettings.globalize_path(OUTPUT))
	quit()
