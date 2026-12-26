extends Node3D
## R9: a failed shutdown retains edits when a terrain leaves the tree.
## Re-entry tries once, and paging stays paused if the stream remains
## unwritable. After repair, an explicit shutdown or the next entry
## persists the retained edits, and a fresh core pages them back in.
## Exits with code 0 on success, 1 on any failure.

const WAIT_TIMEOUT_MSEC := 20_000
const SETTLE_FRAMES := 5

var failures := 0


func _ok(condition: bool, message: String) -> bool:
	if condition:
		print("  PASS: ", message)
	else:
		print("  FAIL: ", message)
		failures += 1
	return condition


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
	await _run(save_dir, "VoxelTerrain")
	var lod_dir := save_dir.path_join("lod")
	if _ok(DirAccess.make_dir_absolute(lod_dir) == OK
			and OS.execute("chmod", ["u-w", lod_dir]) == 0,
			"the LOD test has its own read-only directory") and _premises(lod_dir):
		await _run(lod_dir, "VoxelLodTerrain")
	print("=== result: %d failure(s) ===" % failures)
	get_tree().quit(1 if failures > 0 else 0)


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


func _run(save_dir: String, terrain_class: String) -> void:
	var terrain := ClassDB.instantiate(terrain_class) as Node3D
	var variable_lod := terrain_class == "VoxelLodTerrain"
	var generator := ClassDB.instantiate("VoxelGeneratorFlat") as Resource
	var stream := ClassDB.instantiate("VoxelStreamRegionFiles") as Resource
	var viewer := ClassDB.instantiate("VoxelViewer") as Node3D
	_ok(
		terrain != null and generator != null and stream != null and viewer != null,
		"%s, its generator, its stream and its viewer instantiate" % terrain_class
	)
	if terrain == null or generator == null or stream == null or viewer == null:
		return
	_ok(terrain.get_indeterminate_persistence().is_empty()
		and not terrain.resolve_indeterminate_persistence("stale", "confirm"),
		"an absent operation cannot be confirmed")
	generator.set("height", 10)
	stream.set("directory", save_dir)
	terrain.set("generator", generator)
	terrain.set("stream", stream)
	if variable_lod:
		terrain.set("lod_count", 2)
	viewer.set("view_distance", 96)
	terrain.add_child(viewer)
	add_child(terrain)

	var edited := Vector3i(8, 8, 8)
	var edit_area := AABB(Vector3(edited), Vector3.ONE)
	var tool: Object = terrain.get_voxel_tool()
	_ok(tool != null, "the terrain gives its voxel tool")
	if tool == null or not await _await_until(
		func() -> bool: return tool.is_area_editable(edit_area),
		"the terrain holds the blocks needed for the edit"
	):
		return
	# The edit is an obligation to save, so the flush of the shutdown has
	# something to write. Its value is another than the one the voxel holds,
	# so the read-back below tells the saved edit from what the generator
	# gives.
	var before: int = tool.get_voxel(edited)
	var value: int = 1 if before != 1 else 2
	_ok(value != before, "the edit changes the voxel, from %d to %d" % [before, value])
	tool.set_voxel(edited, value)
	await settle(SETTLE_FRAMES)
	_ok(count_files(save_dir) == 0, "nothing is written while the terrain runs")

	remove_child(terrain)
	_ok(
		not terrain.is_inside_tree(),
		"the terrain left its tree, and its shutdown could not flush"
	)
	_ok(count_files(save_dir) == 0, "the refused flush wrote nothing")
	if not variable_lod:
		_ok(not terrain.has_data_block(Vector3i.ZERO), "the edit is owned by the save journal")

	add_child(terrain)
	await settle(SETTLE_FRAMES)
	_ok(count_files(save_dir) == 0, "the entry retry also failed")
	_ok(terrain.get_mesh_block_count() == 0, "paging stays paused after a failed entry retry")
	if variable_lod:
		# The exit retry is still refused. Only the next entry can write.
		remove_child(terrain)
	if not _ok(
		OS.execute("chmod", ["u+w", save_dir]) == 0,
		"the save directory is made writable again"
	):
		terrain.queue_free()
		return
	if variable_lod:
		add_child(terrain)
	else:
		await settle(SETTLE_FRAMES)
		_ok(count_files(save_dir) == 0, "frames do not retry shutdown after the directory is fixed")
		_ok(terrain.shutdown_and_flush(), "an explicit shutdown retries the retained journal")
		remove_child(terrain)
		add_child(terrain)
	_ok(count_files(save_dir) > 0, "the retry immediately writes the retained edit")
	var readback := ClassDB.instantiate("VoxelStreamRegionFiles") as Resource
	readback.set("directory", save_dir)
	var buffer := ClassDB.instantiate("VoxelBuffer") as RefCounted
	var found := int(readback.load_voxel_block(buffer, Vector3i.ZERO, 0))
	_ok(
		found == int(ClassDB.class_get_integer_constant("VoxelStream", "RESULT_BLOCK_FOUND"))
			and int(buffer.get_voxel(edited.x, edited.y, edited.z, 0)) == value,
		"the region file the retry wrote holds the edit the failed flush held, %d" % value
	)
	await _await_until(
		func() -> bool: return tool.is_area_editable(edit_area) and tool.get_voxel(edited) == value,
		"the same node re-enters with working paging and loads the saved edit"
	)
	terrain.queue_free()
	await settle(SETTLE_FRAMES)
