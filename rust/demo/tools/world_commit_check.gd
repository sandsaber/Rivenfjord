extends SceneTree
## A game killed at any moment opens the ground and the castle of one save.
##
## Each child digs a hole and breaks a wall, saves, digs and breaks again, and
## is killed: with the second damage unsaved but unloaded from memory, some
## milliseconds into the second save, or right after it. The parent opens the world and asks that
## the second hole is there exactly when the second wall is broken.
const World = preload("res://world.tscn")
const HOLES := [Vector3(1, 0, -23), Vector3(1, 0, -12)]
const WALLS := ["Court1_1", "NorthWall1"]
## Milliseconds from the start of the second save to the kill.
const UNSAVED := -1
const SAVED := -2
const KILLS := [UNSAVED, SAVED, 0, 3, 8, 15, 25, 40, 60, 90, 130, 200, 400]
const AT_ONCE := 4
var failed := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _open(folder: String) -> Node3D:
	var world := World.instantiate()
	world.set_meta("test_directory", folder)
	root.add_child(world)
	while not world.playing or world.fortress.is_busy():
		await process_frame
	world.last_edit = Time.get_ticks_msec() + 100_000_000 # No autosave.
	return world


func _close(world: Node3D) -> void:
	world.terrain.shutdown_and_flush()
	world.free()
	await process_frame


## Waits until the ground under the viewer can be read and dug.
func _visit(world: Node3D, index: int) -> void:
	world.explorer.place(HOLES[index] + Vector3(0, 30, 0), HOLES[index])
	var until := Time.get_ticks_msec() + 10_000
	while Time.get_ticks_msec() < until:
		await process_frame
		if world.tool.is_area_editable(AABB(HOLES[index] - Vector3.ONE * 6, Vector3.ONE * 12)):
			break
	for i in 5:
		await process_frame


func _damage(world: Node3D, index: int) -> void:
	await _visit(world, index)
	_check(world.tool.get_voxel_f(HOLES[index]) < 0.0, "No ground to dig")
	world.tool.mode = VoxelTool.MODE_REMOVE
	world.tool.do_sphere(HOLES[index], 3.0)
	var part = world.fortress.actor(WALLS[index])
	var box: AABB = part.source_mesh.get_aabb()
	var face := box.get_center() + Vector3(0, 0, box.size.z * .5)
	_check(part.stroke(0, part.to_global(face), Vector3.ONE * 1.3), "The wall refused the cut")
	while world.fortress.is_busy():
		await process_frame
	world.last_edit = Time.get_ticks_msec() + 100_000_000


## Whether the hole is dug and whether its wall is broken.
func _state(world: Node3D, index: int) -> Array:
	await _visit(world, index)
	return [world.tool.get_voxel_f(HOLES[index]) > 0.0, world.fortress.actor(WALLS[index]).solid_count() > 0]


func _saved(world: Node3D) -> void:
	world.save_world(true)
	while world.ticket or world._save_waiting or world.archive.write_pending():
		await process_frame


func _child(folder: String, after: int) -> void:
	var world := await _open(folder)
	await _damage(world, 0)
	await _saved(world)
	await _damage(world, 1)
	if after == SAVED:
		await _saved(world)
	elif after == UNSAVED:
		# Out of reach, so the terrain unloads the blocks and writes them.
		for i in 90:
			world.explorer.place(Vector3(i * 12., 90, 0), Vector3(i * 12. + 10, 80, 0))
			await process_frame
		for i in 60:
			await process_frame
	else:
		var killer := Thread.new()
		killer.start(func() -> void:
			OS.delay_msec(after)
			OS.kill(OS.get_process_id()))
		await _saved(world)
		while true:
			await process_frame
	OS.kill(OS.get_process_id())


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	if args.size() == 2:
		create_timer(40).timeout.connect(func() -> void: quit(2))
		await _child(args[0], int(args[1]))
		return
	create_timer(100).timeout.connect(func() -> void: quit(2))
	var names := KILLS.map(func(after: int) -> String: return "commit-%d-%d" % [OS.get_process_id(), after])
	var running := []
	for i in KILLS.size():
		while running.size() >= AT_ONCE:
			await create_timer(.05).timeout
			running = running.filter(OS.is_process_running)
		running.append(OS.create_process(OS.get_executable_path(), ["--headless", "--path",
			ProjectSettings.globalize_path("res://"), "--script", "res://tools/world_commit_check.gd",
			"--", names[i], str(KILLS[i])]))
	while not running.is_empty():
		await create_timer(.05).timeout
		running = running.filter(OS.is_process_running)
	var seconds := 0
	for i in KILLS.size():
		var world := await _open(names[i])
		var first := await _state(world, 0)
		var second := await _state(world, 1)
		var label := "killed after %d ms: save %d, holes %s %s, walls %s %s" % [KILLS[i], world.archive.serial,
			first[0], second[0], first[1], second[1]]
		print("COMMIT ", label)
		_check(world.archive.serial > 0 and first == [true, true], "The first save is not whole, " + label)
		_check(second[0] == second[1], "The ground and the castle are of two saves, " + label)
		_check(world.archive.error.is_empty(), world.archive.error)
		seconds += int(second[0])
		await _close(world)
	_check(seconds > 0 and seconds < KILLS.size(), "No kill came before the commit, or none after it")
	# The audio thread retires its loops after their players are freed.
	await create_timer(.5).timeout
	print("WORLD COMMIT PASS" if not failed else "WORLD COMMIT FAIL")
	quit(int(failed))
