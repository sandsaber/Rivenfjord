extends SceneTree
## Capture the actual interactive scene. For animation, use --fixed-fps 30
## and pass -- --movie. All changes live in an isolated test world.
const World = preload("res://world.tscn")
var w
var failed := false
var folder := "user://shattered"


func _initialize() -> void:
	_run.call_deferred()


func _wait(n: int) -> void:
	for i in n:
		await process_frame


func _settle() -> void:
	var deadline := Time.get_ticks_msec() + 30000
	while w.fortress.is_busy():
		await process_frame
		if Time.get_ticks_msec() > deadline:
			failed = true
			push_error("District did not settle")
			return


func _frame(label: String) -> void:
	await RenderingServer.frame_post_draw
	var image := root.get_texture().get_image()
	if image.save_png(folder + "/" + label + ".png") != OK:
		push_error("Could not save " + label)
		failed = true


func _view(label: String, eye: Vector3, focus: Vector3, angle: int) -> void:
	w.explorer.camera.fov = angle
	w.explorer.place(eye, focus)
	await _wait(75)
	await _settle()
	await _frame(label)


func _wall(blocks: bool) -> void:
	var part = w.fortress.actor("NorthWall1")
	if not part.switch_mode(int(blocks)) or not part.stroke(0, Vector3(-51.75,31.25,-66), Vector3.ONE*1.72):
		failed = true
	await _settle()
	await _wait(55)
	await _frame("blocks" if blocks else "smooth")
	w.fortress.reset()
	await _settle()


func _collapse(movie: bool) -> void:
	w.explorer.camera.fov = 52
	w.explorer.place(Vector3(-48,39,-98), Vector3(-65,31,-55))
	await _wait(60)
	if not movie:
		await _frame("citadel")
	for i in 156:
		if i == 22:
			for id in ["RavenBase","BeaconBase","NorthFoot0","NorthFoot1","Pier1","Pier2"]:
				if not w.fortress.break_support(id):
					failed = true
		if movie:
			await _frame("fall-%04d" % i)
		elif i in [31, 39, 51, 72, 108, 155]:
			await _frame("collapse-%03d" % i)
		await process_frame
	await _settle()
	print("COLLAPSE ", w.fortress.stats())
	if w.fortress.stats().collapsed < 1:
		failed = true


func _run() -> void:
	if DisplayServer.get_name() == "headless":
		quit(1)
		return
	w = World.instantiate()
	w.set_meta("test_controls", true)
	w.args = PackedStringArray()
	root.add_child(w)
	w.demo_mode = "capture"
	while not w.playing:
		await process_frame
	DirAccess.make_dir_recursive_absolute(folder)
	w.hud.hud_hidden = true
	w.hud.visible = false
	var movie := OS.get_cmdline_user_args().has("--movie")
	if not movie:
		await _view("harbour", Vector3(-12,14,-91), Vector3(-54,24,-55), 49)
		await _view("tower", Vector3(-37,40,-101), Vector3(-63,29,-54), 46)
		await _view("court", Vector3(-40,49,-29), Vector3(-62,30,-57), 57)
		await _view("causeway", Vector3(-97,31,-60), Vector3(-66,32,-60), 53)
		await _view("bridge", Vector3(-86,21,-73), Vector3(-84,23,-59), 57)
		await _view("cliff", Vector3(-76,44,-108), Vector3(-74,26,-54), 44)
		await _view("hall", Vector3(-56,30,-53), Vector3(-56,30,-46), 74)
		await _view("wall", Vector3(-53,31,-74), Vector3(-51.75,31,-66), 47)
		await _wall(false)
		await _wall(true)
		w.hud.visible = true
		w.hud.hud_hidden = false
		w.hud.toast_time = 0.0
		await _wait(8)
		await _frame("controls")
		w._menu(true)
		await _wait(3)
		await _frame("guide")
		w._menu(false)
		w.hud.visible = false
		w.hud.hud_hidden = true
	await _collapse(movie)
	print("CAPTURES ", ProjectSettings.globalize_path(folder))
	w.stop(1 if failed or w.fortress.stats().failed else 0)
