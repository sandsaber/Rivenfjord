extends Node3D
## Re-entrancy smoke test. While a terrain tells what a tick of its paging
## loaded, unloaded, entered and exited, Godot runs the handlers of its four
## signals inside the terrain's own update: each reads the terrain and sets a
## property of it. A script on a `VoxelTerrain` overrides
## `_on_data_block_entered` and `_on_area_edited`, and reads the terrain and
## takes its tool there. A read that finds the terrain borrowed comes back
## wrong, and the driver fails the check on the panic it logs.
## A handler of `mesh_block_entered` also takes the terrain out of its tree,
## once and for all, and once putting it back at once: the mesh events that
## waited were made for the scene that is gone, and none of them may reach
## the node after that.
## A flush of the saves while blocks stream in takes no `block_loaded` away.
## Exits with code 0 on success, 1 on any failure.

const SETTLE_FRAMES := 150
const LEAVE_FRAMES := 60


## A terrain whose script reads it from the two virtuals.
class Reading extends VoxelTerrain:
	var entered := 0
	var areas := 0
	var failed := 0

	func _on_data_block_entered(info: Object) -> void:
		entered += 1
		var block: Vector3i = info.get_position()
		if not has_data_block(block) or get_voxel_tool() == null:
			failed += 1

	func _on_area_edited(origin: Vector3i, size: Vector3i) -> void:
		areas += 1
		if not is_instance_valid(get_voxel_tool()):
			failed += 1


var failures := 0


func _ok(condition: bool, msg: String) -> void:
	if condition:
		print("  PASS: ", msg)
	else:
		print("  FAIL: ", msg)
		failures += 1


func settle(frames: int) -> void:
	for i in frames:
		await get_tree().process_frame


## Whether the terrain answers its readers: a block that just came is held
## and one that went is not, and a setter takes the terrain.
func read(terrain: Node3D, block: Vector3i, arrived: bool) -> bool:
	var held := true
	if terrain.has_method("has_data_block"):
		held = terrain.has_data_block(block) == arrived
	terrain.set_collision_mask(terrain.get_collision_mask())
	return held


func check(terrain: Node3D) -> void:
	var viewer := ClassDB.instantiate("VoxelViewer") as Node3D
	var generator := ClassDB.instantiate("VoxelGeneratorFlat") as Resource
	generator.set("height", 10)
	# The terrain of fixed LOD has one level, and refuses another.
	if terrain.get_class() == "VoxelLodTerrain":
		terrain.set_lod_count(2)
	terrain.set_generator(generator)
	viewer.set_view_distance(96)
	terrain.add_child(viewer)
	if terrain is Reading:
		terrain.set("block_enter_notification_enabled", true)
		terrain.set("area_edit_notification_enabled", true)
	add_child(terrain)
	var name := terrain.get_class()
	if terrain is Reading:
		name = "VoxelTerrain with a script"
	# A handler that captures what emits it keeps it alive past exit, so the
	# handlers reach the terrain through its parent.
	var reads := [0, 0, 0, 0]
	var wrong := [0]
	terrain.connect("block_loaded", func(block: Vector3i) -> void:
		reads[0] += 1
		if not read(terrain, block, true):
			wrong[0] += 1)
	terrain.connect("mesh_block_entered", func(block: Vector3i) -> void:
		reads[2] += 1
		if not read(terrain, block, true):
			wrong[0] += 1)
	terrain.connect("block_unloaded", func(block: Vector3i) -> void:
		reads[1] += 1
		if not read(terrain, block, false):
			wrong[0] += 1)
	terrain.connect("mesh_block_exited", func(block: Vector3i) -> void:
		reads[3] += 1
		if not read(terrain, block, false):
			wrong[0] += 1)
	await settle(SETTLE_FRAMES)
	_ok(reads[0] > 0 and reads[2] > 0 and wrong[0] == 0,
			"%s: %d loads and %d entries were read back from their handlers" % [name, reads[0], reads[2]])
	if terrain is Reading:
		_ok(terrain.entered > 0 and terrain.failed == 0,
				"%s: _on_data_block_entered read the terrain %d times" % [name, terrain.entered])
		var tool: Object = terrain.get_voxel_tool()
		tool.set_voxel(Vector3i(8, 20, 8), 1)
		await settle(30)
		_ok(terrain.areas > 0 and terrain.failed == 0,
				"%s: _on_area_edited read the terrain %d times" % [name, terrain.areas])
	# The viewer leaves, and the blocks go while the handlers read the terrain.
	viewer.position = Vector3(0, 0, 1_000_000)
	await settle(LEAVE_FRAMES)
	_ok(reads[1] > 0 and reads[3] > 0 and wrong[0] == 0,
			"%s: %d unloads and %d exits were read back from their handlers" % [name, reads[1], reads[3]])
	terrain.queue_free()
	await settle(5)


## How many `MeshInstance3D` the terrain holds, of the scene and of the debug
## draw alike.
func mesh_nodes(terrain: Node3D) -> int:
	var nodes := 0
	for child in terrain.get_children():
		if child is MeshInstance3D:
			nodes += 1
	return nodes


## A handler of `mesh_block_entered` takes the terrain out of its tree, at
## the first mesh block that enters, in the middle of what the terrain tells
## of that tick. Left out, the terrain shows none of the mesh events that
## waited. Put back by the same handler at once, with a core that is a new
## one and is not processed, it is told none of them either.
func check_leaving(terrain: Node3D, put_back: bool) -> void:
	var viewer := ClassDB.instantiate("VoxelViewer") as Node3D
	var generator := ClassDB.instantiate("VoxelGeneratorFlat") as Resource
	generator.set("height", 10)
	# The terrain of fixed LOD has one level, and refuses another.
	if terrain.get_class() == "VoxelLodTerrain":
		terrain.set_lod_count(2)
	terrain.set_generator(generator)
	viewer.set_view_distance(96)
	terrain.add_child(viewer)
	var name := terrain.get_class()
	if terrain is Reading:
		name = "VoxelTerrain with a script"
	# 0 until the terrain leaves, 1 from then, and one more for every mesh
	# event the terrain still tells of after it left.
	var leaves := [0]
	terrain.connect("mesh_block_entered", func(_block: Vector3i) -> void:
		if leaves[0] > 0:
			leaves[0] += 1
			return
		leaves[0] = 1
		var parent := terrain.get_parent()
		parent.remove_child(terrain)
		if put_back:
			# What comes back is told nothing by a tick of its own.
			terrain.process_mode = Node.PROCESS_MODE_DISABLED
			parent.add_child(terrain))
	add_child(terrain)
	await settle(5)
	_ok(leaves[0] >= 1, "%s: a handler of mesh_block_entered took the terrain out of its tree" % name)
	var blocks := int(terrain.get_mesh_block_count())
	var nodes := mesh_nodes(terrain)
	if put_back:
		_ok(
			terrain.is_inside_tree() and leaves[0] == 1 and blocks == 0 and nodes == 0,
			"%s: put back at once, it is shown none of the %d mesh events that waited (%d blocks, %d nodes)"
				% [name, leaves[0] - 1, blocks, nodes]
		)
		terrain.process_mode = Node.PROCESS_MODE_INHERIT
	else:
		_ok(
			not terrain.is_inside_tree() and leaves[0] == 1 and blocks == 0 and nodes == 0,
			"%s: out of its tree, it is shown none of the %d mesh events that waited (%d blocks, %d nodes)"
				% [name, leaves[0] - 1, blocks, nodes]
		)
	terrain.queue_free()
	await settle(5)


func check_grid_change(terrain: Node3D, event: String) -> void:
	var viewer := VoxelViewer.new()
	viewer.set_view_distance(96)
	var generator := VoxelGeneratorFlat.new()
	generator.height = 10
	terrain.set_generator(generator)
	terrain.add_child(viewer)
	var calls := [0]
	terrain.connect(event, func(_position: Vector3i) -> void:
		calls[0] += 1
		if calls[0] == 1:
			terrain.process_mode = Node.PROCESS_MODE_DISABLED
			terrain.set_mesh_block_size(32)
			terrain.set_mesh_block_size(16))
	add_child(terrain)
	for frame in 150:
		await settle(1)
		if calls[0] > 0:
			break
	await settle(2)
	_ok(calls[0] == 1 and mesh_nodes(terrain) == 0,
			"%s: resizing twice during %s cancels old callbacks and uploads (%d calls, %d nodes)"
			% [terrain.get_class(), event, calls[0], mesh_nodes(terrain)])
	terrain.queue_free()
	await settle(3)


## A flush of the saves waits for the workers and takes what they finished.
## The scripts still hear of every data block that came, as without it.
func check_flush(make: Callable) -> void:
	var held: Array[int] = []
	var entered: Array[int] = []
	var name := ""
	for flushes in [0, 3]:
		var terrain: Node3D = make.call()
		var generator := ClassDB.instantiate("VoxelGeneratorFlat") as Resource
		generator.set("height", 10)
		terrain.set_generator(generator)
		var viewer := ClassDB.instantiate("VoxelViewer") as Node3D
		viewer.set_view_distance(64)
		terrain.add_child(viewer)
		if terrain is Reading:
			terrain.set("block_enter_notification_enabled", true)
		name = terrain.get_class()
		var told := {}
		terrain.connect("block_loaded", func(block: Vector3i) -> void: told[block] = true)
		terrain.connect("block_unloaded", func(block: Vector3i) -> void: told.erase(block))
		add_child(terrain)
		for i in flushes:
			await get_tree().process_frame
			terrain.flush_pending_saves()
		await settle(SETTLE_FRAMES)
		held.append(told.size())
		if terrain is Reading:
			entered.append(terrain.entered)
		terrain.queue_free()
		await settle(3)
	_ok(held[0] > 0 and held[1] == held[0],
			"%s: a flush while blocks load takes no block_loaded away (%s)" % [name, held])
	if not entered.is_empty():
		_ok(entered[0] > 0 and entered[1] == entered[0],
				"%s: nor a call of _on_data_block_entered (%s)" % [name, entered])


func _ready() -> void:
	print("=== voxel-gdext re-entrancy test ===")
	await check(ClassDB.instantiate("VoxelLodTerrain"))
	await check(Reading.new())
	await check_leaving(ClassDB.instantiate("VoxelLodTerrain"), false)
	await check_leaving(Reading.new(), false)
	await check_leaving(ClassDB.instantiate("VoxelLodTerrain"), true)
	await check_leaving(Reading.new(), true)
	for event in ["block_loaded", "mesh_block_entered"]:
		await check_grid_change(VoxelLodTerrain.new(), event)
		await check_grid_change(Reading.new(), event)
	await check_flush(func() -> Node3D: return Reading.new())
	await check_flush(func() -> Node3D: return ClassDB.instantiate("VoxelLodTerrain"))
	print("=== result: %d failure(s) ===" % failures)
	get_tree().quit(1 if failures > 0 else 0)
