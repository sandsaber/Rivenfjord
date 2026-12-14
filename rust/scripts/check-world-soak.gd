extends SceneTree
## CPU-only checkpoint and paging endurance. This is never an FPS measurement.
## Use --headless --path <extracted demo> --script <absolute path to this file>.
const World = preload("res://world.tscn")
const Archive = preload("res://archive.gd")
const WALL := Vector3(-51.75, 31.25, -66)
var w
var failed := ""
var started := 0
var rows := []
var strokes := 0
var cycles := 0
var writes := 0
var seconds := 600
var rapid_cycles := 0


func _initialize() -> void:
	_run.call_deferred()


func _wait_idle() -> bool:
	var until := Time.get_ticks_msec() + 30000
	while w.fortress.is_busy() or w.ticket or w._save_waiting or not w.playing:
		if Time.get_ticks_msec() > until or w.save_failed or w.fortress.stats().failed:
			return false
		await process_frame
	return true


func _sample() -> void:
	var rss := 0
	var swap := 0
	var peak_rss := 0
	var proc := FileAccess.open("/proc/self/status", FileAccess.READ)
	if proc:
		while not proc.eof_reached():
			var line := proc.get_line()
			if line.begins_with("VmRSS:"):
				rss = line.get_slice(":", 1).to_int() * 1024
			elif line.begins_with("VmHWM:"):
				peak_rss = line.get_slice(":", 1).to_int() * 1024
			elif line.begins_with("VmSwap:"):
				swap = line.get_slice(":", 1).to_int() * 1024
				break
	var row := {"s": (Time.get_ticks_msec()-started)*0.001, "cycle": cycles,
		"serial": w.archive.serial, "strokes": strokes, "rss_bytes": rss,
		"swap_bytes": swap, "peak_rss_bytes": peak_rss,
		"nodes": get_node_count(), "orphans": Performance.get_monitor(Performance.OBJECT_ORPHAN_NODE_COUNT),
		"objects": Performance.get_monitor(Performance.OBJECT_COUNT),
		"blocks": w.terrain.debug_get_data_block_count(), "district": w.fortress.stats()}
	if ClassDB.class_has_method("RivenVolume", "worker_stats"):
		row.destruction = ClassDB.class_call_static("RivenVolume", "worker_stats")
	rows.append(row)
	print("SOAK ", JSON.stringify(row))


func _cycle() -> String:
	# Return to the same landmark at every checkpoint. No production save is opened.
	w.travel(8)
	for i in 3:
		await process_frame
	if not await _wait_idle():
		return "district did not load"
	var wall = w.fortress.actor("NorthWall1")
	if not wall or not wall.switch_mode(cycles % 2):
		return "missing wall"
	var until := Time.get_ticks_msec() + (120 if rapid_cycles else 4800)
	var count := 0
	while Time.get_ticks_msec() < until or count % 2 == 0:
		var op := 0 if count % 2 == 0 else 2
		if not wall.stroke(op, WALL, Vector3.ONE * 1.68) or not await _wait_idle():
			return "edit failed"
		if (op == 0) != (wall.solid_count() < wall.initial_solid_count):
			return "incorrect solid count"
		strokes += 1
		count += 1
		await create_timer(.1, true, false, true).timeout
	var samples: int = wall.solid_count()
	if not w.fortress.break_support("Pier1") or not w.fortress.break_support("Pier2"):
		return "bridge edit failed"
	w.save_world(true)
	if not await _wait_idle() or w.fortress.debris.active_count() < 1:
		return "no detached parts or checkpoint timeout"
	writes += 1
	var disk := Archive.new()
	disk.open(w.archive.directory.get_file(), w.SEED)
	if disk.serial != w.archive.serial or disk.restored.get("fortress", {}).get("bodies", []).is_empty():
		return "disk checkpoint did not include debris"
	w.explorer.place(Vector3(820,120,-100), Vector3(810,75,-120))
	await create_timer(0.7 if rapid_cycles else 2.0, true, false, true).timeout
	if w.fortress.stats().resident:
		return "district did not unload"
	w.travel(8)
	for i in 3:
		await process_frame
	if not await _wait_idle() or w.fortress.actor("NorthWall1").solid_count() != samples:
		return "streaming lost wall data"
	if not w.fortress.restore(disk.restored.fortress) or not await _wait_idle():
		return "restore failed"
	if w.fortress.actor("NorthWall1").solid_count() != samples or w.fortress.actor("Span1").solid_count() != 0:
		return "restored a different generation"
	w.fortress.reset()
	if not await _wait_idle():
		return "reset timeout"
	await create_timer(0.45 if rapid_cycles else 1.0, true, false, true).timeout
	if not await _wait_idle() or w.fortress.debris.active_count() != 0:
		return "pool did not drain"
	cycles += 1
	_sample()
	var work: Dictionary = rows[-1].get("destruction", {})
	if not work.is_empty():
		if work.queued or work.running or work.input_bytes or work.pending_mesh_bytes:
			return "destruction queue did not drain"
		if work.panicked or work.delivery_panics or work.rejected_full or work.rejected_bytes \
				or work.submitted != work.completed \
				or work.produced_mesh_bytes != work.taken_mesh_bytes + work.discarded_mesh_bytes:
			return "destruction accounting failure"
	return ""


func _run() -> void:
	if DisplayServer.get_name() != "headless":
		quit(2)
		return
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--seconds="):
			seconds = clampi(int(arg.trim_prefix("--seconds=")), 1, 7200)
		if arg.begins_with("--rapid-cycles="):
			rapid_cycles = clampi(int(arg.trim_prefix("--rapid-cycles=")), 1, 1000)
	w = World.instantiate()
	w.set_meta("test_controls", true)
	w.args = PackedStringArray()
	root.add_child(w)
	w.demo_mode = "cpu-soak"
	if not await _wait_idle():
		push_error("No playable world")
		quit(1)
		return
	started = Time.get_ticks_msec()
	while (cycles < rapid_cycles if rapid_cycles else Time.get_ticks_msec() - started < seconds * 1000):
		failed = await _cycle()
		if not failed.is_empty():
			break
	var result := {"headless": true, "godot": Engine.get_version_info().string,
		"backend": root.world_3d.direct_space_state.get_class(), "revision": VoxelEngine.get_version_git_hash(), "seconds": (Time.get_ticks_msec()-started)*0.001,
		"cycles":cycles, "writes":writes, "strokes":strokes, "error":failed, "samples":rows}
	var file := FileAccess.open("user://district-soak.json", FileAccess.WRITE)
	if not file:
		quit(1)
		return
	file.store_string(JSON.stringify(result))
	file.close()
	if failed.is_empty():
		print("SOAK PASS ", cycles, " cycles, ", strokes, " strokes")
	else:
		push_error(failed)
	w.stop(0 if failed.is_empty() else 1)
