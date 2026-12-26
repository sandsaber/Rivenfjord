extends SceneTree
## The write run empties the save directory first, so that the pair can run
## again. Use a fresh shared XDG_DATA_HOME to keep other saves apart.
const World = preload("res://world.tscn")
const Archive = preload("res://archive.gd")
const SAVE := "district-check"
const NORTH := "NorthWall1"
var world
var broken := false


func _initialize() -> void:
	_run.call_deferred()


func _assert(ok: bool, label: String) -> void:
	if not ok:
		broken = true
		push_error(label)
	else:
		print("PASS ", label)


func _wait_idle() -> void:
	var deadline := Time.get_ticks_msec() + 30000
	# A chip still in flight strikes a wall in a physics tick of its own and
	# keeps the district busy again. Idle holds only when three of them pass.
	var idle := false
	while Time.get_ticks_msec() < deadline and not idle:
		while world.fortress.is_busy() and Time.get_ticks_msec() < deadline:
			await process_frame
		for i in 3:
			await physics_frame
		idle = not world.fortress.is_busy()
	_assert(idle, "all fracture jobs drained")


func _spawn() -> void:
	world = World.instantiate()
	world.set_meta("test_directory", SAVE)
	root.add_child(world)
	var deadline := Time.get_ticks_msec() + 30000
	while not world.playing and Time.get_ticks_msec() < deadline:
		await process_frame
	_assert(world.playing, "player entered the district")
	world.demo_mode = "test-district"
	world.travel(8)
	await _wait_idle()


func _wall_hit(x := -51.75) -> Dictionary:
	return world.explorer.cast(Vector3(x, 31.25, -75), Vector3.BACK, 14, 8)


func _legacy() -> void:
	var a := Archive.new()
	a.open("legacy-check", 731)
	var path := a.directory + "/state1.json"
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_string(JSON.stringify({"format":1, "serial":1, "seed":731, "muted":true,
		"pose":[1,2,3,4,0], "cuts":[], "cabin":{"cells":[[1,1,1,0]]}}))
	file.close()
	var reopened := Archive.new()
	reopened.open("legacy-check", 731)
	_assert(reopened.serial == 1 and reopened.restored.get("fortress") == {} and reopened.restored.muted,
			"existing cabin and terrain metadata upgrades without a district")


func _impact_balance() -> void:
	var wall = world.fortress.actor("NorthWall0")
	var samples: int = wall.solid_count()
	var pieces := 0
	var hulls := 0
	for body in world.fortress.debris.members():
		if body.source_id == "NorthWall0" and world.fortress.debris.owns(body):
			pieces += 1
			samples += body.volume.solid_count()
			hulls += int(body.snapshot().impact_hull)
	_assert(pieces > 1 and hulls > 0 and samples == wall.initial_solid_count,
		"struck wall and saved bodies account for every solid sample")


func _check_restored(saved: Array) -> void:
	# Physics resumes before the first playable frame. An airborne chip can
	# already have broken more masonry. Account for each original exactly
	# once and require a matching release for every additional body.
	var pool = world.fortress.debris
	var live := {}
	for body in pool.members():
		if pool.owns(body):
			var item: Dictionary = body.snapshot()
			var key := [item.source_id, item.delta, int(item.generation), item.impact_hull]
			live[key] = live.get(key, 0) + 1
	for item: Dictionary in saved:
		var key := [item.source_id, item.delta, int(item.generation), item.impact_hull]
		if not live.get(key, 0):
			_assert(false, "Missing saved fragment from " + item.source_id)
			return
		live[key] -= 1
	var released: int = world.fortress.stats().collapsed
	_assert(saved.size() > 0 and pool.active_count() == saved.size() + released,
		"all saved fragments accounted for, plus %d new releases" % released)


func _write() -> void:
	_legacy()
	_assert(world.archive.serial == 0, "fresh save")
	_assert(not _wall_hit().is_empty(), "intact curtain blocks a physical ray")
	var actor = world.fortress.actor(NORTH)
	_assert(actor.stroke(0, Vector3(-51.75,31.25,-66), Vector3.ONE * 1.68), "first-hit excavation")
	await _wait_idle()
	_assert(_wall_hit().is_empty(), "ray crosses a new opening")
	var sample: int = actor.solid_count()
	_assert(sample > 0 and sample < actor.initial_solid_count, "partial damage is retained")
	_assert(world.impact(_wall_hit(-60.25), 1.0), "impact on a neighbouring wall")
	await _wait_idle()
	_impact_balance()
	_assert(world.fortress.break_support("Pier1") and world.fortress.break_support("Pier2"), "cut both physical bridge piers")
	await _wait_idle()
	_assert(world.fortress.actor("Span1").solid_count() == 0, "unsupported span detached")
	_assert(world.fortress.debris.active_count() > 0, "bridge generated real physics bodies")
	# A missing edited object cannot be omitted from a restorable snapshot.
	actor._visible_grid = false
	for i in 2:
		world.fortress.stream(Vector3(820,120,-100))
	_assert(world.fortress.stats().resident and world.fortress.actor(NORTH) == actor
		and world.fortress._snapshot_blocker == NORTH, "failed snapshot retains the intact district")
	actor._visible_grid = true
	var poses: Array = world.fortress.debris.snapshot()
	world.explorer.place(Vector3(820,120,-100), Vector3(810,75,-120))
	await process_frame
	await process_frame
	_assert(not world.fortress.stats().resident and not world.fortress.actor(NORTH), "district collision and actors paged out")
	world.travel(8)
	await process_frame
	await process_frame
	_assert(world.fortress.is_busy() and not world.fortress.can_edit(), "incomplete restore blocks edits")
	await _wait_idle()
	actor = world.fortress.actor(NORTH)
	_assert(actor.solid_count() == sample and _wall_hit().is_empty(), "same cut after paging")
	_impact_balance()
	_check_restored(poses)
	world.save_world(true)
	var deadline := Time.get_ticks_msec()+20000
	while world.ticket and Time.get_ticks_msec()<deadline:
		await process_frame
	_assert(world.archive.serial == 1 and not world.save_failed, "checkpoint written asynchronously")
	# A second F5 is in flight when the player starts editing and closes. A chip
	# can strike a wall while the first checkpoint writes, and a save asked for
	# then waits for the district: it is drained first, in the frame of the request.
	await _wait_idle()
	world.save_world(true)
	_assert(world.ticket != null, "previous checkpoint still active")
	world.hud.muted = not world.hud.muted
	_assert(actor.switch_mode(1) and actor.stroke(0, Vector3(-54.7,30.5,-66), Vector3.ONE * 0.8), "edit queued during mode switch")
	world._command("exit")
	_assert(world.pending_exit and not world.exiting, "close waits for outstanding edit")
	deadline = Time.get_ticks_msec()+20000
	while not world.exiting and Time.get_ticks_msec()<deadline:
		await process_frame
	_assert(world.archive.serial >= 3 and world.exiting and actor.solid_count() < sample, "final generation includes queued edit")
	if not broken:
		print("DISTRICT WRITE PASS")
	else:
		quit(1)


func _read() -> void:
	_impact_balance()
	_assert(world.archive.serial >= 3 and world.hud.muted, "latest district generation and audio setting selected")
	var actor = world.fortress.actor(NORTH)
	_assert(actor.mode == 1 and actor.solid_count() > 0 and _wall_hit().is_empty(), "blocky wall damage survived process restart")
	_assert(world.fortress.actor("Span1").solid_count() == 0, "detached span stays absent")
	_check_restored(world.archive.restored.fortress.bodies)
	var path: String = world.archive.directory + "/state%d.json" % (world.archive.serial % 2)
	var file := FileAccess.open(path, FileAccess.READ)
	var data: Dictionary = JSON.parse_string(file.get_as_text())
	file.close()
	data.district += " "
	file = FileAccess.open(path, FileAccess.WRITE)
	file.store_string(JSON.stringify(data))
	file.close()
	var older := Archive.new()
	older.open(SAVE, 731)
	_assert(older.serial == world.archive.serial - 1 and not older.error.is_empty(), "corrupt newest district falls back to previous checkpoint")
	var earlier = actor.volume.fork_delta(Marshalls.base64_to_raw(older.restored.fortress.objects[NORTH].delta))
	_assert(earlier and actor.solid_count() < earlier.solid_count(), "last stroke changed stored geometry")
	if not broken:
		print("DISTRICT READ PASS")
	world.stop(1 if broken else 0)


## Everything under `directory`, and the directory.
func _wipe(directory: String) -> void:
	if not DirAccess.dir_exists_absolute(directory):
		return
	for entry in DirAccess.get_directories_at(directory):
		_wipe(directory + "/" + entry)
	for entry in DirAccess.get_files_at(directory):
		DirAccess.remove_absolute(directory + "/" + entry)
	DirAccess.remove_absolute(directory)


func _run() -> void:
	if OS.get_cmdline_user_args().has("--write"):
		_wipe("user://" + SAVE)
	await _spawn()
	# The shaders of a cut are drawn once behind the loading screen, under the
	# materials of the pieces, the core and the finishes.
	var materials: Array = world.fortress.publication_materials()
	_assert(not materials.is_empty() and materials.all(func(item): return item is Material),
		"the district names the materials of a publication")
	if OS.get_cmdline_user_args().has("--write"):
		await _write()
	else:
		_read()
