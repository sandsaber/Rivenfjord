extends SceneTree
## Wall-clock time from adding a flat fixed terrain to receiving all visible
## ground meshes, then from a one-voxel edit to replacing its mesh. Run with
## --headless --fixed-fps 120 to avoid waiting for a display or frame timer.

const WARMUPS := 2
const SAMPLES := 10
const TIMEOUT_US := 10_000_000
const DISTANCE := 64


func _initialize() -> void:
	call_deferred("run_benchmark")


func run_benchmark() -> void:
	var loads := {16: [], 32: []}
	var edits := {16: [], 32: []}
	for iteration in WARMUPS + SAMPLES:
		# Alternate the order so one configuration does not always go first.
		for size in ([16, 32] if iteration % 2 == 0 else [32, 16]):
			var result := await measure(size)
			if result.is_empty():
				push_error("Failed to load or remesh the terrain at mesh size %d" % size)
				quit(1)
				return
			if iteration >= WARMUPS:
				loads[size].append(result[0])
				edits[size].append(result[1])
	for size in [16, 32]:
		print("size %d, median load %.3f ms, median remesh %.3f ms (%d samples)" % [
			size, median_ms(loads[size]), median_ms(edits[size]), SAMPLES])
	quit()


func median_ms(samples: Array) -> float:
	samples.sort()
	var mid := samples.size() >> 1
	return (samples[mid - 1] + samples[mid]) / 2000.0


func measure(size: int) -> Array:
	var field := VoxelTerrain.new()
	var generator := VoxelGeneratorFlat.new()
	generator.height = 7
	var viewer := VoxelViewer.new()
	viewer.view_distance = DISTANCE
	field.set_generator(generator)
	field.set_mesh_block_size(size)
	field.add_child(viewer)
	if field.get_mesh_block_size() != size:
		field.free()
		return []
	var start := Time.get_ticks_usec()
	root.add_child(field)
	var span := int(2.0 * DISTANCE / size)
	var expected := span * span
	var shown := 0
	while shown < expected and Time.get_ticks_usec() - start < TIMEOUT_US:
		await process_frame
		shown = 0
		for child in field.get_children():
			if child is MeshInstance3D and child.mesh and child.visible:
				shown += 1
	var load_us := Time.get_ticks_usec() - start
	var block := field.get_node_or_null("mesh_lod0_0_0_0") as MeshInstance3D
	if shown != expected or block == null:
		field.free()
		return []
	var tool := field.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	var before := block.mesh
	start = Time.get_ticks_usec()
	tool.set_voxel_f(Vector3i(7, 7, 7), 5.0)
	while block.mesh == before and Time.get_ticks_usec() - start < TIMEOUT_US:
		await process_frame
	var remesh_us := Time.get_ticks_usec() - start
	var changed := block.mesh != before
	tool = null
	field.free()
	await process_frame
	return [load_us, remesh_us] if changed else []
