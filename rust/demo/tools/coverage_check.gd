extends SceneTree
## Move an actual viewer with irregular steps across nested clipbox boundaries.
## The parent test runner also checks the engine log for rejected updates.
const LOOKOUT := Vector3(-52, 31.5, -76)
const STEPS := 120
const HOLD := 40

var terrain := VoxelLodTerrain.new()
var viewer := VoxelViewer.new()


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	var stream := VoxelStreamRegionFiles.new()
	stream.directory = "user://test-%s/terrain" % OS.get_process_id()
	stream.region_size_po2 = 4
	VoxelEngine.set_thread_count(0)
	terrain.voxel_bounds = AABB(Vector3(-8192,-256,-8192), Vector3(16384,512,16384))
	terrain.set_generator(field)
	terrain.set_stream(stream)
	terrain.set_lod_count(5)
	terrain.set_lod_distance(24)
	terrain.set_secondary_lod_distance(24)
	terrain.set_threaded_update_enabled(true)
	terrain.set_collision_lod_count(2)
	terrain.set_collision_update_delay(0)
	terrain.set_mesh_upload_budget(6)
	viewer.view_distance = 192
	viewer.view_distance_vertical_ratio = .4
	viewer.position = Vector3(11,24,20)
	terrain.add_child(viewer)
	root.add_child(terrain)
	seed(77)
	var travel := 0.0
	for tick in range(-60, 2 * (STEPS + HOLD)):
		if tick % (STEPS + HOLD) <= HOLD:
			travel = 0.0
		else:
			travel += randf_range(.55, 1.45) / STEPS
		if tick >= 0:
			var u := minf(travel, 1.0)
			var angle := u * TAU
			viewer.position = LOOKOUT + Vector3(-320 * sin(angle), 92 * sin(PI * u), 320 * (cos(angle) - 1))
		# Give the planner and meshing workers time to complete between submissions.
		OS.delay_msec(12)
		await process_frame
	var previous: Dictionary = terrain.get_statistics()
	# Visit a new region so a permanently frozen frontier cannot pass on the
	# strength of the first circuit. Wait for both active features to arrive.
	viewer.position = Vector3(1024, 8, 1024)
	var block := (viewer.position / 16).floor()
	var complete := false
	var until := Time.get_ticks_msec() + 12000
	while Time.get_ticks_msec() < until:
		await process_frame
		var info: Dictionary = terrain.debug_get_mesh_block_info(block, 0)
		if info.get("visual_active", false) and info.get("collision_active", false):
			complete = true
			break
	var current: Dictionary = terrain.get_statistics()
	complete = complete and current.blocks_loaded > previous.blocks_loaded \
		and current.blocks_unloaded > previous.blocks_unloaded and current.meshes_built > previous.meshes_built
	terrain.queue_free()
	await process_frame
	if complete:
		print("COVERAGE PASS ", current.blocks_loaded, " loads, ", current.blocks_unloaded,
			" unloads, ", root.world_3d.direct_space_state.get_class())
	else:
		push_error("Viewer coverage did not recover after two circuits and a teleport")
	quit(0 if complete else 1)
