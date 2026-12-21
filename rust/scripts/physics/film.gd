extends SceneTree
## Render recorded poses with the original district meshes. Neither engine
## gets to advance the replay while a frame is being drawn.
const World = preload("res://world.tscn")
var world
var models := {}
var overlay := Control.new()
var solver := ""
var shot := ""
var tick := 0
var device := ""
var elapsed := 0.0


func _initialize() -> void:
	_run.call_deferred()


func _draw() -> void:
	var size := root.get_visible_rect().size
	var scale := size.y / 1080.
	var font: Font = world.hud.bold
	var ink := Color("ffdb91") if solver == "jolt" else Color("83edd5")
	var panel := StyleBoxFlat.new()
	panel.bg_color = Color("0d222bf2")
	panel.set_corner_radius_all(roundi(10 * scale))
	var name := "JOLT   /   GODOT" if solver == "jolt" else "RAPIER 3D   /   SERVER"
	if device:
		name = ("JOLT" if solver == "jolt" else "RAPIER 3D") + "   /   " + device + "   ·   4 threads"
	var left := size.x * .5 - 440 * scale
	for i in 2:
		var line := name if i == 0 else "%s     /     %4.2f s" % [shot, tick / 60.]
		if device and i == 1:
			line += "     ·     360 steps in %.1f ms" % elapsed
		var at := Vector2(left, (36 if i == 0 else 978) * scale)
		var pt := roundi((31 if i == 0 else 26) * scale)
		var width := font.get_string_size(line, HORIZONTAL_ALIGNMENT_LEFT, -1, pt).x
		overlay.draw_style_box(panel, Rect2(at, Vector2(width + 48 * scale, 64 * scale)))
		overlay.draw_string(font, at + Vector2(24, 42) * scale, line, HORIZONTAL_ALIGNMENT_LEFT, -1, pt, ink if i == 0 else Color.WHITE)


func _pose(p: Array, q: Array) -> Transform3D:
	return Transform3D(Basis(Quaternion(q[0], q[1], q[2], q[3]).normalized()), Vector3(p[0], p[1], p[2]))


func _view(i: int) -> void:
	var camera: Camera3D = world.explorer.camera
	if device == "Galaxy A16" and i < 360:
		tick = i
		shot = "Salt tower"
		camera.fov = 55
		var t := smoothstep(0., 360., i)
		world.explorer.place(Vector3(-20 + 6*t, 57 - 9*t, -73 + 3*t), Vector3(-44 + 12*t*t, 39 - 2*t, -44))
	elif i < 360:
		tick = i
		shot = "Salt tower"
		camera.fov = 56
		var t := smoothstep(0., 360., i)
		world.explorer.place(Vector3(-29 + 4*t, 49 - 5*t, -3 - 3*t), Vector3(-45 + (17*t if device else 17*t*t), 39 - 4*t, -44))
	elif i < 540:
		tick = i - 360
		shot = "Watch tower" if device else "Watch tower  ·  Inside"
		camera.fov = 76
		world.explorer.place(Vector3(-66.45, 29.66, -53.88), Vector3(-68.74, 28.95, -52.38))
	else:
		tick = i - 540
		shot = "North wall"
		camera.fov = 64
		world.explorer.place(Vector3(-48.25, 36, -56.2), Vector3(-51.25, 31.7, -63.25))
	overlay.queue_redraw()


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() < 3 or args[1] not in ["jolt", "rapier"] or DirAccess.dir_exists_absolute(args[2]) or DirAccess.make_dir_recursive_absolute(args[2]) != OK:
		quit(2)
		return
	solver = args[1]
	var path := args[0].path_join("ten")
	var visual: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(path + ".visual.json"))
	var native := args.size() >= 4 and args[3] != "preview"
	var scene_path := args[0].path_join("inputs/ten") if native else path
	var scene: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(scene_path + ".json"))
	var trace: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(path + "-" + solver + "-4.json"))
	var mobile: Dictionary
	if native:
		mobile = JSON.parse_string(FileAccess.get_file_as_string(args[3].path_join("ten-" + solver + "-4.json")))
		for run in [trace, mobile]:
			if not run.engine.to_lower().begins_with(solver) or run.threads != 4 or run.frames.size() != 361 or run.times_us.size() != 360:
				push_error("Expected a complete native trace")
				quit(2)
				return
		device = "Mac M5 Pro"
		elapsed = trace.times_us.reduce(func(a, b): return a + b, 0.) / 1000.
	if not await _setup_district(visual, scene):
		return
	var stride := 30 if args.has("preview") else 1
	var count := 1080 if native else 720
	for i in range(0, count, stride):
		if native and i == 360:
			device = "Galaxy A16"
			trace = mobile
			elapsed = trace.times_us.reduce(func(a, b): return a + b, 0.) / 1000.
		_view(i - 360 if native and i >= 360 else i)
		if not await _render(trace.frames[tick], args[2], i, count):
			return
	world.stop(0)


func _setup_district(visual: Dictionary, scene: Dictionary) -> bool:
	world = World.instantiate()
	world.set_meta("test_controls", true)
	world.args = PackedStringArray(["--profile=high"])
	root.add_child(world)
	world.demo_mode = "capture"
	var fort = world.fortress
	var deadline := Time.get_ticks_msec() + 30000
	while (not world.playing or fort.is_busy()) and Time.get_ticks_msec() < deadline:
		await process_frame
	world.hud.visible = false
	world.hud.hud_hidden = true
	var layer := CanvasLayer.new()
	root.add_child(layer)
	layer.add_child(overlay)
	overlay.draw.connect(_draw)
	_view(0)
	for i in 90:
		await process_frame
	fort.cascading = false
	fort.debris.chain_depth = 0
	if not fort.restore(visual.save):
		push_error("Restore rejected")
		world.stop(1)
		return false
	while fort.is_busy() and Time.get_ticks_msec() < deadline:
		await process_frame
	fort.process_mode = Node.PROCESS_MODE_DISABLED
	var nodes := {}
	for body in fort.debris.members():
		var model := Node3D.new()
		model.physics_interpolation_mode = Node.PHYSICS_INTERPOLATION_MODE_OFF
		root.add_child(model)
		for tile in body._tiles.values():
			if tile.visible:
				model.add_child(tile.duplicate(0))
		if is_instance_valid(body._detail):
			model.add_child(body._detail.duplicate(0))
		body.visible = false
		if body._model:
			body._model.visible = false
		if not model.get_child_count() or nodes.has(body.source_id):
			push_error("Invalid visual " + body.source_id)
			world.stop(1)
			return false
		nodes[body.source_id] = model
	if nodes.size() != visual.sources.size() or fort.is_busy():
		push_error("Incomplete scenery %d of %d" % [nodes.size(), visual.sources.size()])
		world.stop(1)
		return false
	for host in scene.bodies:
		var parts := []
		for member in host.members:
			var node = nodes[visual.sources[str(int(member.key.id))]]
			parts.append([node, _pose(member.offset, member.rotation)])
		models[int(host.key.id)] = parts
	return true


func _render(states: Array, folder: String, i: int, count: int) -> bool:
	for state in states:
		var pose := _pose(state.position, state.rotation)
		for pair in models[int(state.key.id)]:
			pair[0].global_transform = pose * pair[1]
	await RenderingServer.frame_post_draw
	var frame := root.get_texture().get_image()
	if i == 0:
		print("CAPTURE frames=", count, " size=", frame.get_size(), " first_draw=", Engine.get_frames_drawn())
	if frame.save_jpg(folder.path_join("%04d.jpg" % i), .96) != OK:
		world.stop(1)
		return false
	await process_frame
	return true
