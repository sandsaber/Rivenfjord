extends SceneTree
## Scripted tour of a fresh playable world. See INTERIORS.md for capture.
const World = preload("res://world.tscn")
const FRAMES := 2520
var world
var failed := false
var caption := ""
var overlay := Control.new()


func _initialize() -> void:
	_run.call_deferred()


func _draw() -> void:
	var size := root.get_visible_rect().size
	var scale := size.y / 900.
	var font: Font = world.hud.bold
	var pt := roundi(23 * scale)
	var width := font.get_string_size(caption, HORIZONTAL_ALIGNMENT_LEFT, -1, pt).x
	var box := StyleBoxFlat.new()
	box.bg_color = Color("0d222be8")
	box.set_corner_radius_all(roundi(9 * scale))
	var at := Vector2(38 * scale, size.y - 88 * scale)
	overlay.draw_style_box(box, Rect2(at, Vector2(width + 48 * scale, 54 * scale)))
	overlay.draw_string(font, at + Vector2(24, 35) * scale, caption, HORIZONTAL_ALIGNMENT_LEFT, -1, pt, Color("ffdfa2"))


func _view(i: int) -> void:
	var camera: Camera3D = world.explorer.camera
	camera.fov = 69
	if i < 240:
		caption = "Pine Bay    /    The open cabin"
		var t := smoothstep(0., 255., i)
		world.explorer.place(Vector3(0, 14.45 - .53*t, 11.5 - 10.15*t), Vector3(-1.6*t*t, 13.65, -2))
	elif i < 438:
		caption = "Wildflowers by the hearth"
		var t := smoothstep(240., 438., i)
		world.explorer.place(Vector3(.5 - t, 14.1, 1.55), Vector3(-2.85 + 5.65*t, 13.28, -1.7))
	elif i < 600:
		caption = "Shattered Coast    /    Five hollow towers"
		camera.fov = 53
		var t := smoothstep(438., 600., i)
		world.explorer.place(Vector3(-26 - 30*t, 60 - 2*t, -98 + 6*t), Vector3(-56, 34, -55))
	elif i < 820:
		caption = "Great Hall    /    A seat by the fire"
		var t := smoothstep(600., 820., i)
		world.explorer.place(Vector3(-56, 29.74, -58.7 + 7.25*t), Vector3(-56 - 1.85*t*t, 29.55 - .47*t, -47 - 2*t))
	elif i < 1000:
		caption = "Watch    /    Through the courtyard door"
		var t := smoothstep(820., 1000., i)
		world.explorer.place(Vector3(-61.74 - 4.96*t, 29.6, -54 + .5*t*t), Vector3(-68.8, 29.65 - .35*t, -54 + 1.72*t*t))
	elif i < 1150:
		caption = "The writing desk"
		var t := smoothstep(1000., 1150., i)
		world.explorer.place(Vector3(-66.73 - 1.04*t, 29.62, -53.33), Vector3(-68.55, 29.09, -52.02))
	elif i < 1330:
		caption = "Watch    /    Strike the desk"
		var t := smoothstep(1150., 1330., i)
		world.explorer.place(Vector3(-66.44, 29.43 - .24*t, -53.38), Vector3(-68.4, 28.77 - .38*t, -52.02))
	elif i < 1470:
		caption = "Watch    /    Timber stairs"
		var t := smoothstep(1330., 1470., i)
		world.explorer.place(Vector3(-66.33 - 3.47*t, 29.55 + 3.015*t, -54.15), Vector3(-70.62, 32.4, -54.15 - .64*t*t))
	elif i < 1620:
		caption = "Watch    /    Up to the wall walk"
		var t := smoothstep(1470., 1620., i)
		world.explorer.place(Vector3(-69.8 + 3.68*t, 32.55 + 3.015*t, -55.2), Vector3(-64, 36.95 - 2*t, -55.2))
	elif i < 1770:
		caption = "Crown    /    Entrance above the rock"
		var t := smoothstep(1620., 1770., i)
		world.explorer.place(Vector3(-68, 35.68, -51.8 + 6.47*t), Vector3(-68 + 1.42*t*t, 35.6, -43.5))
	elif i < 1950:
		caption = "Raven    /    Sleeping quarters"
		var t := smoothstep(1770., 1950., i)
		world.explorer.place(Vector3(-66.38 - 1.07*t, 29.5 - .27*t, -65.32), Vector3(-68.57, 28.94, -63.98))
	elif i < 2210:
		caption = "Raven    /    Breach the stone wall"
		var t := smoothstep(2010., 2210., i)
		world.explorer.place(Vector3(-68, 30.15 - .67*t, -74.85 + 7.02*t), Vector3(-68, 29.25, -65))
	else:
		caption = "Raven    /    Sever the stairs and walls"
		camera.fov = 58
		var t := smoothstep(2210., FRAMES, i)
		world.explorer.place(Vector3(-76 - 3*t, 35 + 2*t, -87 + 2*t), Vector3(-67, 35 - 2*t, -65))
	overlay.queue_redraw()


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or not args[0].is_absolute_path() or DisplayServer.get_name() == "headless" \
			or DirAccess.dir_exists_absolute(args[0]) or DirAccess.make_dir_recursive_absolute(args[0]) != OK:
		quit(2)
		return
	world = World.instantiate()
	world.set_meta("test_controls", true)
	world.args = PackedStringArray(["--profile=high"])
	root.add_child(world)
	world.demo_mode = "capture"
	var fort = world.fortress
	var deadline := Time.get_ticks_msec() + 30000
	while (not world.playing or fort.is_busy()) and Time.get_ticks_msec() < deadline:
		await process_frame
	if not world.playing or fort.is_busy():
		world.stop(1)
		return
	world.hud.visible = false
	world.hud.hud_hidden = true
	var layer := CanvasLayer.new()
	root.add_child(layer)
	layer.add_child(overlay)
	overlay.draw.connect(_draw)
	_view(0)
	for i in 90:
		await process_frame
	var start := Engine.get_physics_frames()
	for i in FRAMES:
		_view(i)
		if i == 1190:
			var hit: Dictionary = world.explorer.cast(Vector3(-67.84, 29.75, -52), Vector3.DOWN, 1.6, 8)
			if fort.owner_of(hit.get("collider")) != fort.actor("WatchDesk") or not world.impact(hit, .52):
				push_error("Missed desk")
				failed = true
		if i == 2000:
			var hit: Dictionary = world.explorer.cast(Vector3(-68, 29.5, -75), Vector3.BACK, 10., 8)
			if fort.owner_of(hit.get("collider")) != fort.actor("Raven") or not world.sculpt(hit, false, 1.55):
				failed = true
		if i == 2140:
			var hole: Dictionary = world.explorer.cast(Vector3(-68, 29.5, -71), Vector3.BACK, 3., 8)
			if not hole.is_empty():
				failed = true
		if i == 2260:
			for id in ["RavenStairs", "Raven"]:
				if not fort.actor(id).stroke(0, Vector3(-68, 29.59, -66), Vector3(4, 1.48, 4), 1):
					failed = true
		await RenderingServer.frame_post_draw
		var frame := root.get_texture().get_image()
		if i == 0:
			print("CAPTURE frames=", FRAMES, " size=", frame.get_size(), " first_draw=", Engine.get_frames_drawn())
		if Engine.get_physics_frames() != start + i or frame.save_jpg(args[0].path_join("%04d.jpg" % i), .96) != OK:
			world.stop(1)
			return
		await process_frame
	print("INTERIORS END ", fort.stats())
	world.stop(1 if failed or fort.stats().failed or fort.actor("RavenGallery").solid_count() != 0 else 0)
