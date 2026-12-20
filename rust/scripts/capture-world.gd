extends SceneTree
## Record the playable world with a fresh save and 60 fixed ticks per second.
## Pass an absolute, new output directory after --. The AVI carries game audio.
const World = preload("res://world.tscn")
const FRAMES := 1080
const CARGO := "YardCargo1"
var world
var overlay := Control.new()
var clock := 0
var failed := false
var caption := ""
var colour := Color.WHITE
var marker := Vector3.ZERO
var pulse := -100


func _initialize() -> void:
	_run.call_deferred()


func _draw() -> void:
	var size := root.get_visible_rect().size
	var scale := size.y / 900.
	var font: Font = world.hud.bold
	var pt := roundi(26 * scale)
	var width := font.get_string_size(caption, HORIZONTAL_ALIGNMENT_LEFT, -1, pt).x
	var box := StyleBoxFlat.new()
	box.bg_color = Color("0d222bf2")
	box.set_corner_radius_all(roundi(13 * scale))
	var extent := Vector2(width + 56 * scale, 63 * scale)
	var at := Vector2(42 * scale, size.y - 100 * scale)
	overlay.draw_style_box(box, Rect2(at, extent))
	overlay.draw_string(font, at + Vector2(28, 41) * scale, caption, HORIZONTAL_ALIGNMENT_LEFT, -1, pt, colour)
	if clock - pulse < 28:
		var t := float(clock - pulse) / 28.
		overlay.draw_arc(world.explorer.camera.unproject_position(marker), (16 + t * 38) * scale,
			0., TAU, 60, Color(colour, 1. - t), 3 * scale, true)


func _mark(contact: Dictionary) -> void:
	marker = contact.get("position", Vector3.ZERO)
	pulse = clock


func _check(ok: bool) -> void:
	if not ok:
		push_error("World action failed at frame %d" % clock)
		failed = true


func _post(id: String) -> Dictionary:
	var actor = world.fortress.actor(id)
	var point: Vector3 = actor.global_position + Vector3.UP * .55
	var hit: Dictionary = world.explorer.cast(point + Vector3.FORWARD * 2., Vector3.BACK, 4., 8)
	_mark(hit)
	return hit


func _chip() -> Dictionary:
	var pool = world.fortress.debris
	var best := {}
	var count := 0
	for body in pool.members():
		if body.source_id != CARGO or body.volume.solid_count() <= count:
			continue
		var point: Vector3 = body.to_global(body.center_of_mass)
		for axis in [Vector3.BACK, Vector3.UP, Vector3.RIGHT, Vector3.LEFT]:
			var contact: Dictionary = world.explorer.cast(point + axis * .55, -axis, 1.2, 8)
			if pool.member_at_contact(contact) == body:
				best = contact
				count = body.volume.solid_count()
				break
	return best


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
	var camera: Camera3D = world.explorer.camera
	var deadline := Time.get_ticks_msec() + 30000
	while (not world.playing or fort.is_busy()) and Time.get_ticks_msec() < deadline:
		await process_frame
	if not world.playing or fort.is_busy():
		world.stop(1)
		return
	world.hud.visible = false
	world.hud.hud_hidden = true
	camera.fov = 52
	var tree := Vector3(-9.2, world.field.height_at(-9.2, 7.8), 7.8)
	world.explorer.place(tree + Vector3(7, 4, 8), tree + Vector3.UP * 3)
	for id in [CARGO, "YardPostE", "YardPostW"]:
		_check(fort.actor(id).prepare())
	for i in 100:
		await process_frame
	var layer := CanvasLayer.new()
	root.add_child(layer)
	layer.add_child(overlay)
	overlay.draw.connect(_draw)
	var start := Engine.get_physics_frames()
	for i in FRAMES:
		clock = i
		if i < 204:
			var t := smoothstep(0., 204., i)
			world.explorer.place(tree + Vector3(6 + 2*t, 4.7 + 1.8*t, 6 - 6*t), tree + Vector3(-t, 3.2 - 2*t, -t))
		elif i < 456:
			var t := smoothstep(204., 456., i)
			world.explorer.place(Vector3(15.8 - 4.2*t, 14.5 - .65*t, -3.2 - 1.6*t), Vector3(12.85, 12.65 - .9*t, -9))
		elif i < 852:
			var t := smoothstep(456., 852., i)
			world.explorer.place(Vector3(15 + 2*t, 14.2 + .6*t, -18.4), Vector3(16, 13.55 - 1.3*t, -12))
		else:
			var t := smoothstep(852., FRAMES, i)
			world.explorer.place(Vector3(11 - 7*t, 19.2 + 3*t, 13), Vector3(7, 11.6, 5))
		match i:
			0:
				caption = "Left click    /    Fell a tree"
				colour = Color("9cf3cd")
			45:
				var hit: Dictionary = world.flora.pick(tree + Vector3(0, 1.1, 2), tree + Vector3(0, 1.1, -1))
				_mark(hit)
				_check(world.sculpt(hit, false, .3))
			204:
				caption = "P    /    Timber yard"
			240:
				caption = "Middle click    /    Fracture the crate"
				colour = Color("ffce79")
			280:
				var point: Vector3 = fort.actor(CARGO).global_position + Vector3.UP * .15
				var hit: Dictionary = world.explorer.cast(point + Vector3.BACK * 3., Vector3.FORWARD, 5., 8)
				_mark(hit)
				_check(world.impact(hit, .6))
			315:
				caption = "Middle click    /    Strike a loose piece"
				colour = Color("9cf3cd")
			335:
				var hit := _chip()
				_mark(hit)
				_check(world.impact(hit, .35))
			456:
				caption = "G    /    Ignite both timber posts"
				colour = Color("ffce79")
			489:
				_check(world.expose_wood(_post("YardPostW"), 1.3, false, true))
			510:
				_check(world.expose_wood(_post("YardPostE"), 1.3, false, true))
			550:
				caption = "Y    /    Save the left post with water"
				colour = Color("85e1f3")
			579:
				_check(world.expose_wood(_post("YardPostE"), 1.3, true))
			678:
				_check(fort.actor("YardPostW").solid_count() < fort.actor("YardPostW").initial_solid_count)
				_check(fort.actor("YardPostE").solid_count() == fort.actor("YardPostE").initial_solid_count)
				caption = "Left click    /    Cut the last support"
				colour = Color("ffce79")
			713:
				_check(world.sculpt(_post("YardPostE"), false, 1.8))
			852:
				caption = "Left click    /    Dig into the hillside"
			898, 932:
				var hit: Dictionary = world.explorer.cast(Vector3(7, 26, 5), Vector3.DOWN, 36., 1)
				_mark(hit)
				_check(world.sculpt(hit, false, 3.))
			961:
				caption = "Right click    /    Build the ground back up"
				colour = Color("9cf3cd")
			990, 1026:
				var hit: Dictionary = world.explorer.cast(Vector3(7, 26, 5), Vector3.DOWN, 36., 1)
				_mark(hit)
				_check(world.sculpt(hit, true, 3.))
		overlay.queue_redraw()
		await RenderingServer.frame_post_draw
		var frame := root.get_texture().get_image()
		if i == 0:
			print("CAPTURE frames=", FRAMES, " size=", frame.get_size(), " first_draw=", Engine.get_frames_drawn())
		if Engine.get_physics_frames() != start + i or frame.save_jpg(args[0].path_join("%04d.jpg" % i), .96) != OK:
			world.stop(1)
			return
		await process_frame
	print("WORLD END ", fort.stats())
	world.stop(1 if failed or fort.stats().failed else 0)
