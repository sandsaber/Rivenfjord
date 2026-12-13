extends Node3D
## Optional Forward+ check. Observe real framebuffers after split, join and
## teleport, including a return to a previously unloaded region.

const POSITIONS := [0, 32, 256, -256, 0]
const SIZE := Vector2i(320, 240)

var failures := 0


func _ready() -> void:
	print("Renderer: ", RenderingServer.get_video_adapter_name())
	if RenderingServer.get_rendering_device() == null:
		push_error("The LOD render check requires a rendering device")
		get_tree().quit(1)
		return
	var flat := VoxelGeneratorFlat.new()
	flat.height = 5
	var waves := VoxelGeneratorWaves.new()
	waves.set_height_start(-8.0)
	waves.set_height_range(26.0)
	waves.set_pattern_size(Vector2(32, 32))
	waves.set_channel(VoxelBuffer.CHANNEL_SDF)
	for legacy in [false, true]:
		for mesh_size in [16, 32]:
			await check_surface(flat, mesh_size, legacy)
			await check_surface(waves, mesh_size, legacy)
	print("=== LOD render result: %d failure(s) ===" % failures)
	get_tree().quit(1 if failures > 0 else 0)


func check_surface(generator: Resource, mesh_size: int, legacy: bool) -> void:
	var viewport := SubViewport.new()
	viewport.size = SIZE
	viewport.own_world_3d = true
	viewport.render_target_update_mode = SubViewport.UPDATE_ALWAYS
	add_child(viewport)
	var terrain := VoxelLodTerrain.new()
	var viewer := VoxelViewer.new()
	var camera := Camera3D.new()
	var material := StandardMaterial3D.new()
	material.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	material.albedo_color = Color(0.9, 0.02, 0.01)
	terrain.set_material(material)
	terrain.set_lod_count(3)
	terrain.set_mesh_block_size(mesh_size)
	terrain.set_lod_distance(48.0 if legacy else 16.0)
	if legacy:
		terrain.set_view_distance(96)
		terrain.set_streaming_system(VoxelLodTerrain.STREAMING_SYSTEM_LEGACY_OCTREE)
	terrain.set_threaded_update_enabled(true)
	terrain.set_lod_fade_duration(0.2)
	terrain.set_generate_collision(false)
	terrain.set_generator(generator)
	viewer.view_distance = 128
	terrain.add_child(viewer)
	viewport.add_child(terrain)
	camera.projection = Camera3D.PROJECTION_ORTHOGONAL
	camera.size = 120
	camera.rotation_degrees = Vector3(-90, 0, 0)
	viewport.add_child(camera)
	camera.make_current()
	for x in ([0, 128, 256, -256, 0] if legacy else POSITIONS):
		viewer.position = Vector3(x, 6, 0)
		camera.position = Vector3(x, 100, 0)
		var start := Time.get_ticks_msec()
		var last_fade := start
		var saw_fade := false
		while Time.get_ticks_msec() - start < 10000:
			await get_tree().process_frame
			for child in terrain.get_children():
				if child is MeshInstance3D and child.visible and child.transparency > 0.0:
					saw_fade = true
					last_fade = Time.get_ticks_msec()
					break
			if saw_fade and Time.get_ticks_msec() - last_fade > 500:
				break
		await RenderingServer.frame_post_draw
		var image := viewport.get_texture().get_image()
		var hits := 0
		if image != null and image.get_size() == SIZE:
			for py in SIZE.y:
				for px in SIZE.x:
					var pixel := image.get_pixel(px, py)
					if pixel.r > 0.6 and pixel.g < 0.35:
						hits += 1
		var passed := hits == SIZE.x * SIZE.y and saw_fade
		print("  %s: %s %s mesh=%d x=%d, terrain pixels %d/%d, fade %s" % [
			"PASS" if passed else "FAIL", generator.get_class(), "octree" if legacy else "clipbox",
			mesh_size, x, hits, SIZE.x * SIZE.y, saw_fade])
		if not passed:
			failures += 1
	viewport.queue_free()
	await get_tree().process_frame
