extends Node3D
## `VoxelLodTerrain` members that read or save what the terrain shows: the
## region extent around a viewer, the look upstream `VoxelNode` gives it,
## collision by level of detail, the debug draw of voxels with metadata and
## of edited blocks, the debug flags that linger, the collider update delay,
## the process callback, the settings this port refuses, the scene dump, and
## that nothing loads until a viewer is there.
## Exits with code 0 on success, 1 on any failure.

const SETTLE_FRAMES := 120
const WAIT_TIMEOUT_MSEC := 10_000
const OVERLAY := "__voxel_debug_draw"

var failures := 0
var terrain: Node3D
var viewer: Node3D


func _ok(cond: bool, msg: String) -> void:
	if cond:
		print("  PASS: ", msg)
	else:
		print("  FAIL: ", msg)
		failures += 1


func settle(frames: int = SETTLE_FRAMES) -> void:
	for i in frames:
		await get_tree().process_frame


## The children that draw a mesh block of the terrain.
func mesh_blocks() -> Array[Node]:
	var out: Array[Node] = []
	for child in terrain.get_children():
		if child is MeshInstance3D and String(child.name).begins_with("mesh_lod"):
			out.append(child)
	return out


func is_finest(node: Node) -> bool:
	return String(node.name).begins_with("mesh_lod0")


## Whether a block draws an active collider.
func has_collider(node: Node) -> bool:
	for child in node.get_children():
		if child is StaticBody3D and child.collision_layer != 0:
			return true
	return false


func count_colliders(finest: bool) -> int:
	var count := 0
	for node in mesh_blocks():
		if is_finest(node) == finest and has_collider(node):
			count += 1
	return count


## Vertices of the lines of the debug draw: a box of 12 edges holds 24.
func overlay_vertices() -> int:
	var overlay := terrain.get_node_or_null(OVERLAY)
	if overlay == null:
		return 0
	return overlay.mesh.surface_get_array_len(0)


## Of the nodes a terrain converted to: its blocks, those of them that are
## hidden, and whether they all carry a material.
func _converted(nodes: Node3D) -> Array:
	var blocks := 0
	var hidden := 0
	var with_material := true
	for level in nodes.get_children():
		for block in level.get_children():
			if block is MeshInstance3D:
				blocks += 1
				if not block.visible:
					hidden += 1
				if block.material_override == null:
					with_material = false
	return [blocks, hidden, with_material]


## A flat terrain of `lod_count` levels with its ground at y = 10 and a
## viewer reaching 96 voxels.
func flat_terrain(lod_count: int) -> Node3D:
	var flat := ClassDB.instantiate("VoxelLodTerrain") as Node3D
	var generator := ClassDB.instantiate("VoxelGeneratorFlat") as Resource
	generator.set("height", 10)
	flat.set_lod_count(lod_count)
	flat.set_generator(generator)
	var flat_viewer := ClassDB.instantiate("VoxelViewer") as Node3D
	flat_viewer.set_view_distance(96)
	flat.add_child(flat_viewer)
	return flat


func block_instance(of: Node3D, block: Vector3i) -> MeshInstance3D:
	for child in of.get_children():
		if child is MeshInstance3D and String(child.name) == "mesh_lod0_%d_%d_%d" % [block.x, block.y, block.z]:
			return child
	return null


func check_lod_depths() -> void:
	for levels in [1, 7, 23]:
		var field := flat_terrain(levels)
		field.set_generate_collision(false)
		field.set_view_distance(32)
		field.set_lod_distance(16.0)
		field.set_secondary_lod_distance(16.0)
		field.set_threaded_update_enabled(true)
		field.set_lod_count(24)
		_ok(field.get_lod_count() == levels, "out-of-range LOD count leaves %d levels intact" % levels)
		add_child(field)
		var deadline := Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
		var home := block_instance(field, Vector3i.ZERO)
		while (home == null or not home.visible) and Time.get_ticks_msec() < deadline:
			await get_tree().process_frame
			home = block_instance(field, Vector3i.ZERO)
		_ok(home != null and home.visible and home.mesh != null,
			"the finest surface becomes visible with %d levels" % levels)
		field.free()
		await settle(2)


func check_octree_streaming() -> void:
	var field := flat_terrain(3)
	var eye := field.get_child(0) as Node3D
	field.set_view_distance(48)
	field.set_lod_distance(24)
	field.set_streaming_system(field.STREAMING_SYSTEM_LEGACY_OCTREE)
	field.set_threaded_update_enabled(true)
	add_child(field)
	await settle()
	var forest: Array = field.debug_get_octrees_detailed()
	var structured := forest.size() == 16
	var ready := 0
	var split := 0
	for i in range(0, forest.size(), 2):
		if not (forest[i] is Vector3i and forest[i + 1] is Array):
			structured = false
			break
		var node: Array = forest[i + 1]
		if node[0] == 2:
			ready += 1
		if node[1] is Array and node[1].size() == 8:
			split += 1
	_ok(structured and ready == 8 and split == 8 and field.get_octree_node_count() > 8,
		"the legacy forest exposes eight ready roots, each split into eight children")
	var tool = field.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	var pos := Vector3i(6, 9, 6)
	tool.set_voxel_f(pos, 5.0)
	field.set_mesh_block_size(32)
	_ok(field.get_mesh_block_size() == 32 and absf(tool.get_voxel_f(pos) - 5.0) < 0.02,
		"a live octree grid change retains dirty voxels")
	await settle()
	_ok(field.get_mesh_block_count() > 0, "the resized forest publishes geometry")
	field.set_mesh_block_size(16)
	field.set_streaming_system(field.STREAMING_SYSTEM_CLIPBOX)
	await settle()
	var clipboxes: Array = field.debug_get_octrees_detailed()
	_ok(not clipboxes.is_empty() and clipboxes[0] is Dictionary
			and absf(tool.get_voxel_f(pos) - 5.0) < 0.02,
		"switching to clipboxes retains the edit and publishes clipbox diagnostics")
	field.set_streaming_system(field.STREAMING_SYSTEM_LEGACY_OCTREE)
	eye.position.x = -192
	await settle()
	_ok(block_instance(field, Vector3i(-12, 0, 0)) != null
			and block_instance(field, Vector3i.ZERO) == null,
		"the legacy forest follows the viewer across negative roots")
	var second := VoxelViewer.new()
	second.view_distance = 48
	field.add_child(second)
	field.move_child(second, 0)
	await settle()
	_ok(block_instance(field, Vector3i(-12, 0, 0)) != null
			and block_instance(field, Vector3i.ZERO) == null,
		"legacy octrees follow the last eligible child even when its ID is older")
	field.move_child(eye, 0)
	await settle()
	_ok(block_instance(field, Vector3i.ZERO) != null
			and block_instance(field, Vector3i(-12, 0, 0)) == null,
		"reordering viewers changes legacy priority without changing IDs")
	second.free()
	eye.free()
	await settle()
	_ok(field.get_mesh_block_count() == 0 and field.debug_get_octrees_detailed().is_empty(),
		"the last legacy viewer releases its forest")
	tool = null
	field.free()
	await settle(2)


func check_mesh_grid() -> void:
	var invalid := flat_terrain(3)
	invalid.set_mesh_block_size(32)
	invalid.voxel_bounds = AABB(Vector3.ZERO, Vector3(64, 64, 64))
	add_child(invalid)
	await settle(4)
	_ok(invalid.get_data_block_region_extent() == 0 and invalid.debug_get_data_block_count() == 0,
		"an unaligned volume cannot start an unlimited terrain")
	invalid.free()
	for kind in ["VoxelTerrain", "VoxelLodTerrain"]:
		var field := ClassDB.instantiate(kind) as Node3D
		var generator := VoxelGeneratorFlat.new()
		generator.height = 7
		var watching := VoxelViewer.new()
		watching.view_distance = 64
		field.add_child(watching)
		field.set_generator(generator)
		field.set("mesh_block_size", 32)
		var variable: bool = kind == "VoxelLodTerrain"
		if variable:
			field.set_lod_count(3)
			field.set_threaded_update_enabled(true)
		_ok(field.get_data_block_size() == 16 and field.get_mesh_block_size() == 32,
			"%s has separate mesh and storage grids" % kind)
		var probe := Vector3(-33, 7, 26)
		if variable:
			_ok(field.voxel_to_data_block_position(probe, 0) == Vector3i(-3, 0, 1)
					and field.voxel_to_mesh_block_position(probe, 0) == Vector3i(-2, 0, 0)
					and field.voxel_to_mesh_block_position(probe, 1) == Vector3i(-1, 0, 0),
				"LOD coordinates floor negative positions on the right grid")
		else:
			_ok(field.voxel_to_data_block(probe) == Vector3i(-3, 0, 1)
					and field.data_block_to_voxel(Vector3i(-3, 0, 1)) == Vector3i(-48, 0, 16),
				"fixed terrain conversions keep their storage units")
		add_child(field)
		var mesh_pos := Vector3i(-1, 0, 0)
		var pos := Vector3i(-24, 7, 24)
		var area := AABB(Vector3(pos), Vector3.ONE)
		var tool = field.get_voxel_tool()
		var deadline := Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
		# A mesh may be uploaded before the planner activates its frontier.
		var block := block_instance(field, mesh_pos)
		while Time.get_ticks_msec() < deadline and (
				block == null or not block.visible or not has_collider(block)
				or not tool.is_area_editable(area)):
			await get_tree().process_frame
			block = block_instance(field, mesh_pos)
		if block == null or block.mesh == null:
			_ok(false, "%s loads the 32-voxel mesh" % kind)
			field.free()
			continue
		var drawn: bool = field.is_area_meshed(area, 0) if variable else field.is_area_meshed(area)
		_ok(drawn and block.position == Vector3(-32, 0, 0)
				and block.mesh.get_aabb().size.x >= 31.9 and has_collider(block),
			"%s renders one wide mesh and collider over eight data blocks" % kind)
		var before := block.mesh
		tool.channel = VoxelBuffer.CHANNEL_SDF
		tool.set_voxel_f(pos, 5.0)
		deadline = Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
		while block.mesh == before and Time.get_ticks_msec() < deadline:
			await get_tree().process_frame
		_ok(block.mesh != before and absf(tool.get_voxel_f(pos) - 5.0) < 0.02,
			"%s remeshes the correct large block on edit" % kind)
		field.free()
		await settle(2)


func check_threaded_update() -> void:
	var flat := flat_terrain(3)
	var moving := flat.get_child(0) as Node3D
	flat.set_threaded_update_enabled(true)
	add_child(flat)
	var deadline := Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
	while block_instance(flat, Vector3i.ZERO) == null and Time.get_ticks_msec() < deadline:
		await get_tree().process_frame
	_ok(flat.is_threaded_update_enabled() and block_instance(flat, Vector3i.ZERO) != null,
		"a terrain configured before ready loads its finest blocks in threaded mode")
	for step in range(1, 13):
		moving.position.x = step * 32
		await get_tree().process_frame
	flat.set_lod_distance(32.0)
	var pos := Vector3i(24, 0, 0)
	deadline = Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
	while Time.get_ticks_msec() < deadline and (
			block_instance(flat, pos) == null or block_instance(flat, Vector3i.ZERO) != null):
		await get_tree().process_frame
	var block := block_instance(flat, pos)
	_ok(block != null and block_instance(flat, Vector3i.ZERO) == null,
		"the planner catches up with a moving viewer and a new LOD distance")
	if block != null:
		var before := block.mesh
		var tool = flat.get_voxel_tool()
		tool.channel = VoxelBuffer.CHANNEL_SDF
		tool.set_voxel(Vector3i(392, 9, 8), 1)
		deadline = Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
		while Time.get_ticks_msec() < deadline and block.mesh == before:
			await get_tree().process_frame
		_ok(block.mesh != before, "threaded planning publishes the edited mesh")
	moving.free()
	deadline = Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
	while flat.get_mesh_block_count() != 0 and Time.get_ticks_msec() < deadline:
		await get_tree().process_frame
	_ok(flat.get_mesh_block_count() == 0, "threaded planning releases the last viewer")
	flat.free()


## Corners of the collider of a block.
func collider_faces(block: MeshInstance3D) -> PackedVector3Array:
	if block == null:
		return PackedVector3Array()
	for child in block.get_children():
		if child is StaticBody3D:
			for shape in child.get_children():
				if shape is CollisionShape3D and shape.shape != null:
					return shape.shape.get_faces()
	return PackedVector3Array()


func _ready() -> void:
	print("=== voxel-gdext LOD terrain API test ===")
	terrain = ClassDB.instantiate("VoxelLodTerrain") as Node3D
	viewer = ClassDB.instantiate("VoxelViewer") as Node3D
	var generator := ClassDB.instantiate("VoxelGeneratorFlat") as Resource
	if terrain == null or viewer == null or generator == null:
		_ok(false, "the LOD terrain, a viewer and a flat generator exist")
		get_tree().quit(1)
		return
	terrain.name = "LodTerrain"
	terrain.set_lod_count(2)
	terrain.set_generator(generator)
	terrain.render_layers_mask = 3
	terrain.gi_mode = 2
	terrain.cast_shadow = 2
	viewer.set_view_distance(96)
	viewer.position = Vector3(0.0, 34.0, 0.0)
	terrain.add_child(viewer)
	terrain.add_child(ClassDB.instantiate("VoxelInstancer") as Node3D)
	add_child(terrain)
	await settle()

	# The look: set before the terrain was in the tree, so every block is born with it.
	var with_look := true
	for node in mesh_blocks():
		if node.layers != 3 or node.gi_mode != 2 or node.cast_shadow != 2:
			with_look = false
	_ok(not mesh_blocks().is_empty() and with_look, "every mesh is born with the look of the terrain")
	terrain.render_layers_mask = 5
	var layers_follow := true
	for node in mesh_blocks():
		if node.layers != 5:
			layers_follow = false
	_ok(layers_follow, "a change of the look reaches every mesh at once")

	# Collision by level: every level by default, then the finest one only.
	var finest_before := count_colliders(true)
	var coarse_before := count_colliders(false)
	_ok(
		finest_before > 0 and coarse_before > 0,
		"every level gets colliders by default (%d and %d)" % [finest_before, coarse_before])
	terrain.set_collision_lod_count(1)
	_ok(
		count_colliders(true) == finest_before and count_colliders(false) == 0,
		"the other levels lose their colliders at once")
	viewer.position = Vector3(512.0, 34.0, 0.0)
	await settle()
	var coarse_bodies := 0
	for node in mesh_blocks():
		if not is_finest(node):
			for child in node.get_children():
				if child is StaticBody3D:
					coarse_bodies += 1
	_ok(
		count_colliders(true) > 0 and coarse_bodies == 0,
		"blocks loaded since get a collider on the finest level only")

	# How far around a viewer the terrain loads its finest blocks.
	var extent: int = terrain.get_data_block_region_extent()
	var packed: PackedInt32Array = terrain.get_mesh_block_locations()
	var viewer_block := Vector3i(32, 2, 0)
	var finest := 0
	var outside := 0
	for i in range(0, packed.size(), 4):
		if packed[i + 3] != 0:
			continue
		finest += 1
		for axis in 3:
			if absi(packed[i + axis] - viewer_block[axis]) > extent:
				outside += 1
				break
	_ok(extent > 0, "the region extent is set once the terrain is ready (%d)" % extent)
	_ok(
		finest > 0 and outside == 0,
		"the finest blocks all lie within that extent of the viewer (%d blocks)" % finest)

	# A top-down slice of the signed distance, one image per level: 9 by 9
	# for extents of 4, opaque where the block is loaded, at every level.
	var slices: Array = terrain.debug_print_sdf_top_down(Vector3i(520, 20, 5), Vector3i(4, 4, 4))
	var slices_right := slices.size() == 2
	var opaque := 0
	for image: Image in slices:
		if image.get_width() != 9 or image.get_height() != 9 or image.get_format() != Image.FORMAT_LA8:
			slices_right = false
		for y in 9:
			for x in 9:
				if image.get_pixel(x, y).a8 > 0:
					opaque += 1
	_ok(slices_right and opaque > 0, "a slice of the distance per level, opaque where loaded (%d pixels)" % opaque)

	# The debug draw: voxels with metadata, and edited blocks, each with its flag.
	var tool = terrain.get_voxel_tool()
	tool.set_voxel_metadata(Vector3i(520, 20, 5), 7)
	await settle(10)
	terrain.debug_set_draw_enabled(true)
	_ok(overlay_vertices() == 0, "on, without a flag, the debug draw shows nothing")
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_VOXEL_METADATA, true)
	_ok(overlay_vertices() == 24, "a box per voxel with metadata")
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_VOXEL_METADATA, false)
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_VIEWER_CLIPBOXES, true)
	_ok(overlay_vertices() == 48, "a box per level around the viewer")
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_VIEWER_CLIPBOXES, false)
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_EDITED_BLOCKS, true)
	_ok(overlay_vertices() == 24, "the edited flag draws the edited block alone")
	terrain.debug_set_draw_enabled(false)
	_ok(terrain.get_node_or_null(OVERLAY) == null, "off takes the lines away")
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_EDITED_BLOCKS, false)

	# The bounds of a modifier, and the two flags that linger ten frames: an
	# edited area and the meshes its edit rebuilt. The modifier stands far
	# above the ground so it rebuilds nothing.
	var modifier := ClassDB.instantiate("VoxelModifierSphere") as Node3D
	modifier.position = Vector3(520.0, 300.0, 5.0)
	terrain.add_child(modifier)
	terrain.debug_set_draw_enabled(true)
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_MODIFIER_BOUNDS, true)
	_ok(overlay_vertices() == 24, "the bounds of a modifier")
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_MODIFIER_BOUNDS, false)
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_EDIT_BOXES, true)
	terrain.debug_set_draw_flag(terrain.DEBUG_DRAW_MESH_UPDATES, true)
	_ok(overlay_vertices() == 0, "nothing lingers before an edit")
	tool.channel = int(VoxelBuffer.CHANNEL_SDF)
	tool.set_voxel(Vector3i(520, 9, 5), 1)
	await settle(4)
	var lingered := overlay_vertices()
	_ok(lingered >= 48, "the edited area and the meshes it rebuilt (%d vertices)" % lingered)
	await settle(15)
	_ok(overlay_vertices() == 0, "and gone after their ten frames")
	terrain.debug_set_draw_enabled(false)

	# The conversion upstream `VoxelNode` gives the terrain: the shown blocks
	# as plain nodes, and what each flag brings. One shown block is hidden by
	# hand so there is one the flags must bring.
	var material := StandardMaterial3D.new()
	terrain.material = material
	var hide_me: Node3D = null
	for node in mesh_blocks():
		if node.visible and node.mesh != null:
			hide_me = node
			break
	hide_me.visible = false
	var shown := 0
	var hidden := 0
	for node in mesh_blocks():
		if node.mesh != null:
			if node.visible:
				shown += 1
			else:
				hidden += 1
	var nodes: Node3D = terrain.convert_to_nodes(0)
	var counts := _converted(nodes)
	_ok(
		String(nodes.name) == "LodTerrain" and counts[0] == shown and counts[1] == 0
		and nodes.get_node_or_null("VoxelInstancerRoot") == null,
		"the terrain converts to nodes holding its shown blocks alone (%d)" % counts[0])
	nodes.free()
	nodes = terrain.convert_to_nodes(
		terrain.NODE_CONVERSION_INCLUDE_INVISIBLE_BLOCKS
		| terrain.NODE_CONVERSION_INCLUDE_INSTANCER
		| terrain.NODE_CONVERSION_INCLUDE_MATERIAL_OVERRIDES)
	counts = _converted(nodes)
	_ok(
		counts[0] == shown + hidden and counts[1] == hidden and counts[2]
		and nodes.get_node_or_null("VoxelInstancerRoot") != null,
		"the flags bring the %d hidden blocks, the material and the instancer (%d blocks)" % [counts[1], counts[0]])
	nodes.free()
	hide_me.visible = true

	# The dump.
	var path := ProjectSettings.globalize_path("user://lod_terrain_dump.tscn")
	if FileAccess.file_exists(path):
		DirAccess.remove_absolute(path)
	_ok(
		terrain.debug_dump_as_scene("", false) != 0 and not FileAccess.file_exists(path),
		"a dump needs a file path")
	var code: int = terrain.debug_dump_as_scene(path, true)
	_ok(code == 0 and FileAccess.file_exists(path), "the terrain is saved as a scene")
	if FileAccess.file_exists(path):
		var scene: Node = (load(path) as PackedScene).instantiate()
		var levels := []
		var blocks := 0
		for child in scene.get_children():
			if String(child.name).begins_with("LOD"):
				levels.append(String(child.name))
				for block in child.get_children():
					if block is MeshInstance3D and block.mesh != null:
						blocks += 1
		_ok(
			String(scene.name) == "LodTerrain" and levels.has("LOD0") and levels.has("LOD1") and blocks > 0,
			"the scene holds the blocks of each level under the terrain's name")
		_ok(scene.get_node_or_null("VoxelInstancerRoot") != null, "with what the instancer shows")
		scene.free()
		DirAccess.remove_absolute(path)

	# What this port refuses, it says, and keeps what it does.
	print("=== LOD terrain: settings refused ===")
	_ok(
		int(terrain.get_streaming_system()) == terrain.STREAMING_SYSTEM_CLIPBOX,
		"it streams with clipboxes, and says so")
	terrain.set_streaming_system(-1)
	_ok(terrain.get_streaming_system() == terrain.STREAMING_SYSTEM_CLIPBOX,
		"an unknown streaming system does not replace the active planner")
	await check_lod_depths()
	await check_octree_streaming()
	terrain.set_threaded_update_enabled(true)
	_ok(terrain.is_threaded_update_enabled(), "a live terrain can start its LOD planner")
	terrain.set_threaded_update_enabled(false)
	_ok(not terrain.is_threaded_update_enabled(), "a live terrain can stop its LOD planner")
	await check_threaded_update()
	await check_mesh_grid()
	terrain.set_full_load_mode_enabled(true)
	_ok(not terrain.is_full_load_mode_enabled(), "a live terrain cannot change its storage mode")
	await check_lod_fading()

	await check_collider_update_delay()
	await check_process_callback()
	await check_late_viewer()
	await check_full_load()

	print("=== result: %d failure(s) ===" % failures)
	get_tree().quit(1 if failures > 0 else 0)


## Move one coarse cell across a flat surface. The overlap changes its
## stitching mask without changing the mesh. Only the half in front of the
## camera (negative Z) should fade.
func check_lod_fading() -> void:
	print("=== LOD terrain: visual transitions ===")
	var camera := Camera3D.new()
	add_child(camera)
	camera.make_current()
	var flat := flat_terrain(2)
	var eye := flat.get_child(0) as Node3D
	add_child(flat)
	await settle()
	var plain := int(flat.debug_get_mesh_block_count()) > 0
	var stitches := 0
	var masks_match := true
	for block in flat.get_children():
		if not block is MeshInstance3D:
			continue
		if block.get_instance_shader_parameter("u_lod_fade") != null:
			plain = false
		if block.visible and is_finest(block):
			var info: Dictionary = flat.debug_get_mesh_block_info(block.position / 16.0, 0)
			var mask: int = block.get_instance_shader_parameter("u_transition_mask")
			if mask != 0:
				stitches += 1
			if mask != info.transition_mask or mask != info.recomputed_transition_mask:
				masks_match = false
	_ok(plain, "no fade parameter is written by default")
	_ok(stitches > 0 and masks_match, "active seam masks agree with the visual frontier")
	flat.lod_fade_duration = 1.5
	_ok(is_equal_approx(flat.lod_fade_duration, 1.0), "the duration is capped at one second")
	eye.position.x = 32
	var paired := false
	var in_front := true
	var physics_free := true
	var incoming: MeshInstance3D
	var outgoing: MeshInstance3D
	for frame in 100:
		await get_tree().process_frame
		var masks := {}
		for block in flat.get_children():
			if not (block is MeshInstance3D and block.visible and block.mesh != null):
				continue
			var fade: Variant = block.get_instance_shader_parameter("u_lod_fade")
			if not fade is Vector2:
				continue
			in_front = in_front and block.position.z < 0
			if fade.y == 1 and fade.x > 0 and fade.x < 1:
				incoming = block
			if fade.y == 0 and fade.x > 0 and fade.x < 1:
				outgoing = block
				physics_free = physics_free and block.get_child_count() == 0
			var mask: int = block.get_instance_shader_parameter("u_transition_mask")
			if masks.has(block.mesh) and masks[block.mesh] != mask:
				paired = true
			masks[block.mesh] = mask
		if paired and is_instance_valid(incoming) and is_instance_valid(outgoing):
			break
	_ok(paired, "a live mask change retains the old mask on the same mesh")
	_ok(in_front, "blocks behind the camera switch immediately")
	_ok(is_instance_valid(incoming) and incoming.transparency > 0 and incoming.transparency < 1,
		"a new visual fades in with built-in transparency")
	_ok(is_instance_valid(outgoing) and outgoing.transparency > 0 and outgoing.transparency < 1
		and physics_free, "the previous visual fades out without duplicating collision")
	flat.lod_fade_duration = -1.0
	await settle(2)
	_ok(is_zero_approx(flat.lod_fade_duration) and not is_instance_valid(outgoing)
		and is_instance_valid(incoming) and is_zero_approx(incoming.transparency)
		and incoming.get_instance_shader_parameter("u_lod_fade") == Vector2.ZERO,
		"disabling fading during a transition restores opaque blocks and removes old visuals")

	flat.lod_fade_duration = 1.0
	eye.position.y = 3000
	for frame in 100:
		await get_tree().process_frame
		if int(flat.debug_get_mesh_block_count()) == 0:
			break
	_ok(int(flat.debug_get_mesh_block_count()) == 0 and flat.get_child_count() > 1,
		"paging retires the blocks while their visuals are fading out")
	flat.lod_fade_duration = 0.0001
	await settle(3)
	_ok(flat.get_child_count() == 1, "completed fade-outs free every retained visual")
	flat.free()
	camera.free()


## A LOD terrain loads nothing while there is no viewer. One that comes long
## after the terrain began processing brings the blocks of every level, with
## none stuck coarse, and its leaving takes them (upstream 5c13111d, #917).
func check_late_viewer() -> void:
	print("=== LOD terrain: a viewer that comes late ===")
	var late := ClassDB.instantiate("VoxelLodTerrain") as Node3D
	var generator := ClassDB.instantiate("VoxelGeneratorFlat") as Resource
	generator.set("height", 10)
	late.set_lod_count(3)
	late.set_generator(generator)
	add_child(late)
	await settle()
	_ok(
		int(late.get_mesh_block_count()) == 0 and late.get_child_count() == 0,
		"nothing loads while there is no viewer"
	)
	var late_viewer := ClassDB.instantiate("VoxelViewer") as Node3D
	late_viewer.set_view_distance(96)
	late_viewer.position = Vector3(100.0, 34.0, 100.0)
	late.add_child(late_viewer)
	# Until the meshes stop coming: a quarter of a second without a new one.
	var started := Time.get_ticks_msec()
	var changed_at := started
	var count := -1
	while Time.get_ticks_msec() - started < WAIT_TIMEOUT_MSEC + 5_000:
		await get_tree().process_frame
		var now := int(late.get_mesh_block_count())
		if now != count:
			count = now
			changed_at = Time.get_ticks_msec()
		elif now > 0 and Time.get_ticks_msec() - changed_at >= 250:
			break
	# The block of ground under the viewer, 16 voxels a mesh block: the flat
	# ground is at y = 10, in the first row of blocks.
	var home := block_instance(late, Vector3i(6, 0, 6))
	_ok(
		count > 0 and home != null,
		"a viewer that comes late brings %d blocks, the finest under it" % count
	)
	late_viewer.queue_free()
	await settle()
	_ok(int(late.get_mesh_block_count()) == 0, "and they go when the viewer leaves")
	late.queue_free()
	await settle(10)


## A collider changes at once the first time a block is meshed after an edit,
## then waits for `collision_update_delay` while the mesh shows at once.
func check_collider_update_delay() -> void:
	print("=== LOD terrain: collider update delay ===")
	var delayed := flat_terrain(2)
	delayed.set_collision_update_delay(400)
	add_child(delayed)
	await settle()
	delayed.set_collision_update_delay(5000)
	_ok(int(delayed.get_collision_update_delay()) == 4000, "the delay is capped at 4000 ms, as upstream")
	delayed.set_collision_update_delay(400)
	var tool = delayed.get_voxel_tool()
	tool.channel = int(VoxelBuffer.CHANNEL_SDF)
	var block := block_instance(delayed, Vector3i.ZERO)
	var faces0 := collider_faces(block)
	tool.set_voxel(Vector3i(8, 9, 8), 1)
	var deadline := Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
	while Time.get_ticks_msec() < deadline and collider_faces(block) == faces0:
		await get_tree().process_frame
	var faces1 := collider_faces(block)
	_ok(faces1 != faces0, "the first edit reaches the collider")
	var mesh1: Mesh = block.mesh
	tool.set_voxel(Vector3i(9, 9, 9), 1)
	var start := Time.get_ticks_msec()
	while block.mesh == mesh1 and Time.get_ticks_msec() - start < WAIT_TIMEOUT_MSEC:
		await get_tree().process_frame
	_ok(block.mesh != mesh1, "the second edit shows in the mesh at once")
	_ok(collider_faces(block) == faces1, "while the collider keeps the first edit")
	# Applying a delayed shape must respect a later change of collision policy.
	delayed.set_generate_collisions(false)
	_ok(not has_collider(block), "disabling collisions silences the existing body")
	while collider_faces(block) == faces1 and Time.get_ticks_msec() - start < WAIT_TIMEOUT_MSEC:
		await get_tree().process_frame
	var waited := Time.get_ticks_msec() - start
	_ok(
		collider_faces(block) != faces1 and waited >= 200,
		"and gets the second edit once the delay passed (%d ms)" % waited)
	_ok(not has_collider(block), "the deferred shape stays inactive while collisions are disabled")
	delayed.set_generate_collisions(true)
	deadline = Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
	while not has_collider(block) and Time.get_ticks_msec() < deadline:
		await get_tree().process_frame
	_ok(has_collider(block), "the updated collider can be enabled again")
	delayed.free()


## The terrain updates on the callback it is given: physics, or none.
func check_process_callback() -> void:
	print("=== LOD terrain: process callback ===")
	var physics := flat_terrain(2)
	physics.set_process_callback(physics.PROCESS_CALLBACK_PHYSICS)
	add_child(physics)
	for i in 150:
		await get_tree().physics_frame
	_ok(int(physics.debug_get_mesh_block_count()) > 0, "the terrain streams on the physics callback")
	physics.free()
	var still := flat_terrain(2)
	still.set_process_callback(still.PROCESS_CALLBACK_DISABLED)
	add_child(still)
	await settle()
	_ok(int(still.debug_get_mesh_block_count()) == 0, "a disabled terrain loads nothing")
	still.set_process_callback(still.PROCESS_CALLBACK_IDLE)
	await settle()
	_ok(int(still.debug_get_mesh_block_count()) > 0, "and loads again once back on idle")
	still.free()

## A resident world keeps authored blocks, not the volume of its bounds.
## Both loading and checkpointing must work without any paging callback.
func check_full_load() -> void:
	var empty := VoxelLodTerrain.new()
	empty.full_load_mode_enabled = true
	add_child(empty)
	var immediate := empty.get_voxel_tool()
	immediate.channel = VoxelBuffer.CHANNEL_TYPE
	immediate.set_voxel(Vector3i.ZERO, 37)
	_ok(immediate.get_voxel(Vector3i.ZERO) == 37,
		"a generator-only full load is editable immediately in ready")
	empty.free()
	var stream := VoxelStreamMemory.new()
	stream.save_generator_output = true
	var pos := Vector3i(-315, 3, 5)
	var area := AABB(Vector3(pos), Vector3.ONE)
	var generator := VoxelGeneratorFlat.new()
	generator.height = 10.0
	for iteration in 2:
		var resident := VoxelLodTerrain.new()
		resident.set_lod_count(3)
		resident.set_generator(generator)
		resident.set_stream(stream)
		resident.full_load_mode_enabled = true
		resident.set_process_callback(VoxelLodTerrain.PROCESS_CALLBACK_DISABLED)
		add_child(resident)
		resident.set_lod_distance(32.0)
		var original_bounds := resident.voxel_bounds
		resident.voxel_bounds = AABB(Vector3.ZERO, Vector3(32, 32, 32))
		_ok(resident.voxel_bounds == original_bounds, "bounds cannot change during a full load")
		var deadline := Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
		while resident.get_data_block_region_extent() == 0 and Time.get_ticks_msec() < deadline:
			await get_tree().process_frame
		var tool := resident.get_voxel_tool()
		tool.channel = VoxelBuffer.CHANNEL_SDF
		_ok(resident.is_full_load_mode_enabled() and tool.is_area_editable(area)
			and resident.get_mesh_block_count() == 0,
			"a full-load terrain accepts edits without a viewer")
		var expected := -7.0 if iteration == 0 else 6.25
		_ok(absf(tool.get_voxel_f(pos) - expected) < 0.02,
			"the full-load tool reads generated or saved voxels before paging (%s)" % iteration)
		_ok(resident.debug_get_data_block_count() == iteration * 3,
			"the snapshot loads only authored blocks and their parents")
		if iteration == 0:
			tool.set_voxel_f(pos, 6.25)
			resident.voxel_bounds = AABB(Vector3.ZERO, Vector3(32, 32, 32))
			_ok(resident.voxel_bounds == original_bounds and absf(tool.get_voxel_f(pos) - 6.25) < 0.02,
				"an attempted live resize does not drop unsaved edits")
			_ok(absf(tool.get_voxel_f(pos + Vector3i.UP) + 6.0) < 0.02,
				"an edit preserves the generated surroundings")
			var ticket := resident.save_modified_blocks()
			deadline = Time.get_ticks_msec() + WAIT_TIMEOUT_MSEC
			while not ticket.is_complete() and Time.get_ticks_msec() < deadline:
				await get_tree().process_frame
			_ok(ticket.is_complete() and not ticket.is_aborted() and ticket.get_total_tasks() == 3,
				"an edit without a viewer saves all three levels")
		else:
			var camera_viewer := VoxelViewer.new()
			camera_viewer.set_view_distance(64)
			camera_viewer.position = Vector3(pos)
			resident.add_child(camera_viewer)
			resident.set_process_callback(VoxelLodTerrain.PROCESS_CALLBACK_IDLE)
			await settle()
			_ok(resident.get_mesh_block_count() > 0, "the viewer meshes the resident world")
			camera_viewer.free()
			await settle()
			_ok(stream.get_block_count() == 3 and resident.get_mesh_block_count() == 0 and resident.debug_get_data_block_count() == 3
				and absf(tool.get_voxel_f(pos) - 6.25) < 0.02,
				"the viewer leaves the edit resident but releases generated neighbors")
		tool = null
		resident.free()

	var unsupported := VoxelLodTerrain.new()
	var files := VoxelStreamRegionFiles.new()
	files.directory = "user://voxel-resident-mode-empty"
	unsupported.set_stream(files)
	unsupported.full_load_mode_enabled = true
	add_child(unsupported)
	_ok(not unsupported.is_full_load_mode_enabled() and not unsupported.get_voxel_tool().is_area_editable(area),
		"a stream without full snapshots retains normal paging constraints")
	unsupported.free()
