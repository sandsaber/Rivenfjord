extends SceneTree
## Record two independent spots on the same cedar panel. Run from rust/
## with --fixed-fps 60 and pass a fresh, absolute output directory after --.
## Append --overload to heat a wider section and leave it under load.
const World = preload("res://world.tscn")
const FRAMES := 450
const SPOTS := [Vector3(1.0, -.625, -.20), Vector3(-1.0, -.625, -.20)]
const AMBER := Color("ffce79")
const SKY := Color("85e1f3")
const MINT := Color("90ebbf")
var radius := .48
var overload := false
var world
var panel
var overlay := Control.new()
var clock := 0
var failed := false
var centres: Array[Vector2] = []
var status := ["Dry cedar", "Dry cedar"]


func _initialize() -> void:
	_run.call_deferred()


func _badge(centre: Vector2, text: String, tint: Color, size: int) -> void:
	var font: Font = world.hud.bold
	var width := font.get_string_size(text, HORIZONTAL_ALIGNMENT_LEFT, -1, size).x
	var box := StyleBoxFlat.new()
	box.bg_color = Color("0d222bf2")
	box.set_corner_radius_all(18)
	var extent := Vector2(width + 64, size + 42)
	overlay.draw_style_box(box, Rect2(centre - extent * .5, extent))
	overlay.draw_string(font, centre + Vector2(-width * .5, size * .34), text,
		HORIZONTAL_ALIGNMENT_LEFT, -1, size, tint)


func _draw() -> void:
	var view := root.get_visible_rect().size
	var key := "Two spots on one cedar wall"
	var tint := Color.WHITE
	var start := -100
	if clock >= 36:
		start = 36
		key = "Y    Wet the right side"
		tint = SKY
	for i in 3:
		if clock >= 108 + 84 * i:
			start = 108 + 84 * i
			key = "T    Heat both sides    %d / 3" % (i + 1)
			tint = AMBER
	if overload and clock >= 276 and world.fortress.stats().crushed > 0:
		start = -100
		key = "The loaded wall gives way"
		tint = AMBER
	elif not overload and clock >= 366:
		start = 366
		key = "R  +  Click    Restore both sides"
		tint = MINT
	_badge(Vector2(view.x * .5, view.y - 90), key, tint, 42)
	for side in 2:
		var centre := centres[side]
		_badge(Vector2(centre.x, 100), status[side], AMBER if side == 0 else SKY, 39)
		var pulse := clampf((clock - start) / 36.0, 0.0, 1.0)
		if pulse < 1 and (start != 36 or side == 1):
			var ring := view.y * (radius / 3.6 + .028 * pulse)
			overlay.draw_arc(centre, ring, 0, TAU, 96, Color(tint, 1.0 - pulse), 7, true)


func _apply(operation: int, side: int) -> void:
	if not panel.stroke(operation, panel.to_global(SPOTS[side]), Vector3.ONE * radius):
		failed = true


func _check(expected: Array, labels: Array) -> void:
	if panel.is_busy() or not panel.volume:
		printerr("Panel not ready ", world.fortress.stats())
		failed = true
		return
	var actual := []
	for point in SPOTS:
		actual.append(panel.volume.material_at(point, 2))
	var states: int = panel.volume.stats().element_samples
	print("TIMBER ", clock, " materials=", actual, " states=", states)
	if actual != expected or (states > 0) != (clock < 302):
		failed = true
	status = labels


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.is_empty() or not args[0].is_absolute_path() or DisplayServer.get_name() == "headless":
		printerr("Capture requires a display and an absolute output directory")
		quit(2)
		return
	overload = args.has("--overload")
	if overload:
		radius = .63
	var output := args[0]
	if DirAccess.dir_exists_absolute(output) or DirAccess.make_dir_recursive_absolute(output) != OK:
		printerr("Choose a new directory for the recording")
		quit(2)
		return
	world = World.instantiate()
	world.set_meta("test_controls", true)
	world.args = PackedStringArray(["--profile=high"])
	root.add_child(world)
	world.demo_mode = "capture"
	world.fortress.failed.connect(func(_reason: String): failed = true)
	var deadline := Time.get_ticks_msec() + 30000
	while (not world.playing or world.fortress.is_busy()) and Time.get_ticks_msec() < deadline:
		await process_frame
	if failed or not world.playing or world.fortress.is_busy():
		world.stop(1)
		return
	world.hud.visible = false
	world.hud.hud_hidden = true
	panel = world.fortress.actor("DoorL")
	var focus: Vector3 = panel.to_global(Vector3(0, -.05, -.25))
	world.explorer.camera.fov = 40
	world.explorer.place(focus + Vector3.FORWARD * 4.9, focus)
	for i in 60:
		await process_frame
	for point in SPOTS:
		centres.append(world.explorer.camera.unproject_position(panel.to_global(point)))
	var layer := CanvasLayer.new()
	root.add_child(layer)
	layer.add_child(overlay)
	overlay.draw.connect(_draw)
	var start := Engine.get_physics_frames()
	for i in FRAMES:
		clock = i
		match i:
			36: _apply(4, 1)
			108, 192, 276:
				for side in 2:
					_apply(3, side)
			366:
				if not overload:
					for side in 2:
						_apply(2, side)
			62: _check([2, 2], ["Dry cedar", "Wet cedar"])
			134: _check([2, 2], ["Heated", "Dried"])
			218: _check([7, 2], ["Charred", "Heated"])
			302: _check([7, 7], ["Charred", "Charred"])
			392:
				if not overload:
					_check([2, 2], ["Dry cedar", "Dry cedar"])
		overlay.queue_redraw()
		await RenderingServer.frame_post_draw
		var frame := root.get_texture().get_image()
		if failed or Engine.get_physics_frames() != start + i or frame.save_jpg(output.path_join("%04d.jpg" % i), .96) != OK:
			printerr("Capture failed at frame ", i)
			world.stop(1)
			return
		await process_frame
	var stats: Dictionary = world.fortress.stats()
	if (stats.crushed > 0) != overload or stats.failed or (not overload and not panel.volume.matches_source()):
		printerr("Unexpected result ", stats)
		world.stop(1)
		return
	print("TIMBER PASS ", FRAMES, " crushed=", stats.crushed, " collapsed=", stats.collapsed)
	world.stop(0)
