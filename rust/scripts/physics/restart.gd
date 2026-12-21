extends "film.gd"
## Play two independent server traces. Hold the seam for two seconds to
## show the process change. No interpolation across the save boundary.
var proof: Dictionary
var frame_index := 0
const GOLD := Color("ffdb91")
const MINT := Color("86efd3")
const PANEL := Color("0d222bf2")
const COUNT := 900


func _panel(rect: Rect2, alpha := 1.) -> void:
	var box := StyleBoxFlat.new()
	box.bg_color = Color(PANEL, PANEL.a * alpha)
	box.set_corner_radius_all(14)
	overlay.draw_style_box(box, rect)


func _line(at: Vector2, text: String, pt: int, color: Color) -> void:
	overlay.draw_string(world.hud.bold, at, text, HORIZONTAL_ALIGNMENT_LEFT, -1, pt, color)


func _draw() -> void:
	var paused := frame_index >= 300 and frame_index < 420
	var resumed := frame_index >= 360
	var ink := MINT if resumed else GOLD
	var pid := int(proof.second_pid if resumed else proof.first_pid)
	_panel(Rect2(54, 46, 560, 78))
	_line(Vector2(82, 96), "RIVENFJORD    /    JOLT SERVER", 32, ink)
	_panel(Rect2(1416, 46, 450, 78))
	_line(Vector2(1445, 96), "PID  %d     ·     TICK  %03d" % [pid, tick], 30, Color.WHITE)
	_panel(Rect2(54, 936, 1812, 102))
	var caption := "Ten supports cut" if not resumed else "Simulation resumed"
	if paused:
		caption = "Checkpoint saved" if not resumed else "Checkpoint loaded"
	_line(Vector2(82, 978), caption, 27, ink)
	_line(Vector2(796, 978), "%d bodies   /   %d parts" % [proof.bodies, proof.members], 26, Color.WHITE)
	_line(Vector2(1690, 978), "%05.2f s" % (tick / 60.), 27, Color.WHITE)
	overlay.draw_rect(Rect2(82, 1002, 1756, 8), Color("47616a"))
	overlay.draw_rect(Rect2(82, 1002, 1756 * tick / 780., 8), ink)
	overlay.draw_rect(Rect2(82 + 1756 * 300 / 780. - 2, 994, 4, 24), Color.WHITE)
	if paused:
		_panel(Rect2(54, 355, 615, 259))
		_line(Vector2(88, 410), "SERVER RESTART    /    05.00 s", 26, ink)
		_line(Vector2(88, 481), "World restored" if resumed else "Process stopped", 46, Color.WHITE)
		var timing := "Loaded in %.0f ms" % proof.load_ms if resumed else "Saved in %.0f ms" % proof.save_ms
		_line(Vector2(88, 536), "PID %d    ·    %s" % [pid, timing], 28, ink)
		_line(Vector2(88, 580), "%d solid samples    ·    %d damage records" % [proof.samples, proof.damage_records], 23, Color.WHITE)


func _view(i: int) -> void:
	frame_index = i
	tick = i if i < 300 else maxi(300, i - 120)
	var camera: Camera3D = world.explorer.camera
	var t := smoothstep(0., 370., tick)
	var turn := smoothstep(340., 590., tick)
	var landing := smoothstep(440., 640., tick)
	var coast := smoothstep(524., 780., tick)
	camera.fov = 54 - t * 5 + turn * 6 - coast * 6
	var eye := Vector3(-22 - 15*t + 28*turn + 8*coast, 58 - 8*t - 22*landing, 5 - 8*t - 10*turn - 12*coast)
	var focus := Vector3(-52 + 16*t + 23*turn, 37 - 36*smoothstep(405., 574., tick) - 4*coast, -49 + 6*t - 12*coast)
	world.explorer.place(eye, focus)
	overlay.queue_redraw()


func _load(folder: String, file: String) -> Dictionary:
	return JSON.parse_string(FileAccess.get_file_as_string(folder.path_join(file + ".json")))


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() < 2 or DirAccess.dir_exists_absolute(args[1]) or DirAccess.make_dir_recursive_absolute(args[1]) != OK:
		quit(2)
		return
	var before := _load(args[0], "before")
	var after := _load(args[0], "after")
	proof = _load(args[0], "proof")
	if before.pid != proof.first_pid or after.pid != proof.second_pid or before.last != 300 or after.first != 300 or after.last != 780:
		quit(2)
		return
	if not await _setup_district(_load(args[0], "restart.visual"), _load(args[0], "ready")):
		return
	for i in range(0, COUNT, 30 if args.has("preview") else 1):
		_view(i)
		var states: Array = before.frames[tick] if i < 360 else after.frames[tick - 300]
		if not await _render(states, args[1], i, COUNT):
			return
	world.stop(0)
