extends SceneTree
## Exercise the same public input path as the playable scene. Keep the fixture
## outside the normal player save, even when run directly by a developer.
const Archive = preload("res://archive.gd")
var world
var failed := false


func _initialize() -> void:
	test.call_deferred()


func check(condition: bool, label: String) -> void:
	print("PASS " if condition else "FAIL ", label)
	if not condition:
		failed = true


func pause_for(seconds: float) -> void:
	await create_timer(seconds, true, false, true).timeout


func key(code: Key) -> void:
	for pressed in [true, false]:
		var event := InputEventKey.new()
		event.keycode = code
		event.physical_keycode = code
		event.pressed = pressed
		Input.parse_input_event(event)


func click(pressed: bool, pos: Vector2) -> void:
	var event := InputEventMouseButton.new()
	event.button_index = MOUSE_BUTTON_LEFT
	event.position = pos
	event.pressed = pressed
	root.push_input(event, true)


func test() -> void:
	world = load("res://world.tscn").instantiate()
	world.set_meta("test_controls", true)
	root.add_child(world)
	var deadline := Time.get_ticks_msec()+15000
	while not world.playing and Time.get_ticks_msec()<deadline:
		await process_frame
	if not world.playing:
		quit(1)
		return
	key(KEY_1)
	await pause_for(.65)
	check(world.on_cabin(world.hit), "first landmark aims at the house")
	key(KEY_ESCAPE)
	await pause_for(.1)
	check(world.hud.menu, "guide opens")
	var p: Vector2 = world.hud.hit_boxes["resume"].get_center()
	p = world.hud.get_global_transform_with_canvas()*p
	click(true,p)
	await pause_for(.15)
	click(false,p)
	await pause_for(.07)
	check(not world.hud.menu and world.cabin.snapshot().cells.is_empty(), "resume does not edit")
	click(true,p)
	await pause_for(.03)
	click(false,p)
	await pause_for(.15)
	var cut: Dictionary = world.cabin.snapshot()
	check(cut.cells.size() > 0, "click removes wood")
	world.cabin.setup({})
	check(world.cabin.snapshot().cells.is_empty(), "reloading a fresh cabin clears old edits")
	world.cabin.setup(cut)
	check(world.cabin.get_child_count() == 1 and world.cabin.snapshot() == cut,
			"reloading an edited cabin restores one collision body and its changes")
	key(KEY_F5)
	await pause_for(.3)
	check(world.archive.serial==1 and not world.ticket, "manual save")
	var folder: String = world.archive.directory
	# Block publication in the unused slot without touching the good one.
	var obstacle := folder+"/state0.json"
	check(DirAccess.make_dir_absolute(obstacle)==OK,"set up a failed write")
	key(KEY_F5)
	await pause_for(.3)
	check(world.save_failed and world.archive.serial==1, "failed write reported")
	DirAccess.remove_absolute(obstacle)
	# Cut a gable that came from the triangle stamp, away from the first edit.
	var from := Vector3(2.9,13,3.8)
	var face: Dictionary = world.explorer.cast(from,Vector3.FORWARD,3.8,2)
	check(world.sculpt(face,false,.6), "cut through converted triangle geometry")
	await pause_for(2.5)
	check(world.explorer.cast(from,Vector3.FORWARD,3.8,2).is_empty(),"gable collision updated")
	check(not world.save_failed and world.archive.serial==2, "autosave recovers on next edit")
	var broken := FileAccess.open(folder+"/state0.json",FileAccess.WRITE)
	var data: Dictionary = world.journal.duplicate(true)
	data.pose[0] = null
	broken.store_string(JSON.stringify(data))
	broken.close()
	var backup := Archive.new()
	backup.open(folder.get_file(),world.SEED)
	check(backup.serial==1 and not backup.error.is_empty(), "fallback for damaged newest metadata")
	key(KEY_3)
	await pause_for(.6)
	check(world.atmosphere.lamp.visible, "travel turns on cave lamp")
	key(KEY_F)
	await pause_for(.55)
	check(not world.explorer.flying and world.explorer.is_on_floor(), "standing on cave floor")
	key(KEY_SPACE)
	await pause_for(.14)
	check(world.explorer.velocity.y>0, "jump")
	key(KEY_F3)
	await pause_for(.35)
	check(world.hud.metrics and world.hud.perf.contains("FPS"), "metrics")
	key(KEY_M)
	await pause_for(.1)
	check(world.hud.muted, "audio mute")
	key(KEY_8)
	await pause_for(.65)
	var wall = world.fortress.owner_of(world.hit.get("collider"))
	check(wall != null, "north wall view aims at a structural piece")
	var strike := InputEventMouseButton.new()
	strike.button_index = MOUSE_BUTTON_MIDDLE
	strike.pressed = true
	root.push_input(strike, true)
	strike.pressed = false
	root.push_input(strike, true)
	await pause_for(.15)
	var limit := Time.get_ticks_msec() + 5000
	while world.fortress.is_busy() and Time.get_ticks_msec() < limit:
		await process_frame
	check(wall and wall.solid_count() < wall.initial_solid_count and world.fortress.debris.active_count() > 0,
		"middle click releases physical pieces")
	print("CONTROLS ", "FAIL" if failed else "PASS")
	if failed:
		world.stop(1)
	else:
		world.notification(Node.NOTIFICATION_WM_CLOSE_REQUEST)
		check(world.pending_exit, "window close awaits the last save")
		await pause_for(.2)
		if not world.exiting or world.archive.serial != 3:
			push_error("Close did not save the latest sidecar")
			quit(1)
		else:
			print("PASS close checkpoint")
