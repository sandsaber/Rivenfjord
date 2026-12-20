extends Node3D
## R9: a terrain leaves its tree while its flush cannot write. The stream of
## the terrain is a `VoxelStreamRegionFiles` over a directory the driver has
## made read-only (`VOXEL_R9_SAVE_DIR`), an edit gives the flush something to
## write, and the node leaves its tree: the shutdown reports its failure in
## the log (the driver asks for the `shutdown failed` line in this check
## alone, and refuses it in every other) and nothing is written. The core
## the failure keeps refuses its updates until a shutdown attempt succeeds,
## and the block it could not write stays in its save journal, not as
## resident data. With the directory made writable again and the node put
## back and taken out once more, the same core flushes what it held, and
## the region file it wrote carries the edit. The scene quits either way:
## nothing hangs, and a Rust panic or a GDScript error fails the check on
## its own.
## Exits with code 0 on success, 1 on any failure.

const WAIT_TIMEOUT_MSEC := 20_000
const SETTLE_FRAMES := 5

var failures := 0


func _ok(condition: bool, message: String) -> void:
	if condition:
		print("  PASS: ", message)
	else:
		print("  FAIL: ", message)
		failures += 1


func settle(frames: int) -> void:
	for i in frames:
		await get_tree().process_frame


## Awaits `condition` until it holds or the wait runs out; a run out counts
## as one failure and the scene moves on to report the rest.
func _await_until(condition: Callable, what: String) -> bool:
	var started := Time.get_ticks_msec()
	while not condition.call():
		if Time.get_ticks_msec() - started > WAIT_TIMEOUT_MSEC:
			_ok(false, "%s: the wait ran out" % what)
			return false
		await get_tree().process_frame
	_ok(true, what)
	return true


## How many files a directory tree holds, 0 when it is not there.
func count_files(directory: String) -> int:
	var dir := DirAccess.open(directory)
	if dir == null:
		return 0
	var count := 0
	dir.list_dir_begin()
	var entry := dir.get_next()
	while entry != "":
		if dir.current_is_dir():
			count += count_files(directory.path_join(entry))
		else:
			count += 1
		entry = dir.get_next()
	dir.list_dir_end()
	return count


func _ready() -> void:
	print("=== voxel-gdext shutdown failure test (R9) ===")
	var save_dir := OS.get_environment("VOXEL_R9_SAVE_DIR")
	if not _premises(save_dir):
		print("=== result: %d failure(s) ===" % failures)
		get_tree().quit(1)
		return
	await _run(save_dir)


## The driver makes the directory and takes the write bit off it; a scene run
## without those premises is a run without its check, and says so.
func _premises(save_dir: String) -> bool:
	_ok(
		save_dir != "" and DirAccess.dir_exists_absolute(save_dir),
		"the driver gives a save directory for the stream: %s" % save_dir
	)
	if save_dir == "" or not DirAccess.dir_exists_absolute(save_dir):
		return false
	# A root process is refused by no mode bit; the driver skips this check
	# for root, and a run that finds the directory writable here has lost
	# its premise and fails instead of passing vacuously.
	var probe := FileAccess.open(save_dir.path_join(".r9_write_probe"), FileAccess.WRITE)
	if probe != null:
		probe.close()
		DirAccess.remove_absolute(save_dir.path_join(".r9_write_probe"))
	_ok(probe == null, "the save directory refuses a write, as the driver made it")
	return probe == null


func _run(save_dir: String) -> void:
	var terrain := ClassDB.instantiate("VoxelTerrain") as Node3D
	var generator := ClassDB.instantiate("VoxelGeneratorFlat") as Resource
	var stream := ClassDB.instantiate("VoxelStreamRegionFiles") as Resource
	var viewer := ClassDB.instantiate("VoxelViewer") as Node3D
	_ok(
		terrain != null and generator != null and stream != null and viewer != null,
		"the terrain, its generator, its stream and its viewer instantiate"
	)
	if terrain == null or generator == null or stream == null or viewer == null:
		print("=== result: %d failure(s) ===" % failures)
		get_tree().quit(1)
		return
	generator.set("height", 10)
	stream.set("directory", save_dir)
	terrain.set("generator", generator)
	terrain.set("stream", stream)
	viewer.set("view_distance", 96)
	terrain.add_child(viewer)
	add_child(terrain)

	var loaded := await _await_until(
		func() -> bool: return terrain.has_data_block(Vector3i.ZERO),
		"the terrain holds the block at the origin"
	)
	var tool: Object = terrain.get_voxel_tool()
	_ok(tool != null, "the terrain gives its voxel tool")
	if not loaded or tool == null:
		print("=== result: %d failure(s) ===" % failures)
		get_tree().quit(1)
		return
	# The edit is an obligation to save, so the flush of the shutdown has
	# something to write. Its value is another than the one the voxel holds,
	# so the read-back below tells the saved edit from what the generator
	# gives.
	var edited := Vector3i(8, 8, 8)
	var before: int = tool.get_voxel(edited)
	var value: int = 1 if before != 1 else 2
	_ok(value != before, "the edit changes the voxel, from %d to %d" % [before, value])
	tool.set_voxel(edited, value)
	await settle(SETTLE_FRAMES)
	_ok(count_files(save_dir) == 0, "nothing is written while the terrain runs")

	# The terrain leaves its tree: the flush cannot write, and the failure
	# is reported. The driver asks for that line of the log in this check
	# alone, and refuses it in every other; the assertions below hold what
	# the check is of. The core the failure retains is one whose updates are
	# refused until a shutdown attempt succeeds (the driver asks for that
	# line of the log too, below), and the block it could not write left the
	# resident data for the save journal.
	remove_child(terrain)
	_ok(
		not terrain.is_inside_tree(),
		"the terrain left its tree, and its shutdown could not flush"
	)
	_ok(count_files(save_dir) == 0, "the refused flush wrote nothing")
	_ok(
		not terrain.has_data_block(Vector3i.ZERO),
		"the block the flush could not write is not resident data of the core the failure keeps"
	)

	# The directory takes writes again, and the same terrain, put back and
	# taken out once more, flushes what it held. While the node is back in
	# its tree with the core the failure kept, every update of it is refused,
	# which the log says.
	_ok(
		OS.execute("chmod", ["u+w", save_dir]) == 0,
		"the save directory is made writable again"
	)
	add_child(terrain)
	await settle(SETTLE_FRAMES)
	remove_child(terrain)
	var written := await _await_until(
		func() -> bool: return count_files(save_dir) > 0,
		"the flush the directory takes writes what the first one held"
	)
	# The write the refused flush could not make is the edit: the region
	# file the retry wrote holds it.
	var readback := ClassDB.instantiate("VoxelStreamRegionFiles") as Resource
	readback.set("directory", save_dir)
	var buffer := ClassDB.instantiate("VoxelBuffer") as RefCounted
	var found := int(readback.load_voxel_block(buffer, Vector3i.ZERO, 0))
	_ok(
		found == int(ClassDB.class_get_integer_constant("VoxelStream", "RESULT_BLOCK_FOUND"))
			and int(buffer.get_voxel(edited.x, edited.y, edited.z, 0)) == value,
		"the region file the retry wrote holds the edit the failed flush held, %d" % value
	)
	terrain.queue_free()
	await settle(SETTLE_FRAMES)
	if written:
		print("  PASS: the failed shutdown is a recoverable state, not a wedge")
	print("=== result: %d failure(s) ===" % failures)
	get_tree().quit(1 if failures > 0 else 0)
