extends Node3D
## A VoxelInstancer takes its items from a VoxelInstanceLibrary: what a
## MultiMesh item shows, what a scene item spawns, the levels of detail of
## its meshes by the distance to the viewer, what happens to removed
## instances, and how instances survive an edit of the terrain.
##
## The terrain is flat at y = 32, so every surface point is known: one per
## column of the block, a 16 x 16 grid. The viewer stands at the center of
## block (0, 0), two voxels above the ground.

const SETTLE_FRAMES := 40

var failures := 0
var terrain: Node3D
var viewer: Node3D
var instancer: Node3D
var library: Resource
var mesh_item: Resource


func _ok(cond: bool, msg: String) -> void:
	if cond:
		print("[instancer_library] PASS: ", msg)
	else:
		print("[instancer_library] FAIL: ", msg)
		failures += 1


func settle(frames: int = SETTLE_FRAMES) -> void:
	for i in frames:
		await get_tree().process_frame


func multimesh_children() -> Array[MultiMeshInstance3D]:
	var out: Array[MultiMeshInstance3D] = []
	for child in instancer.get_children():
		if child is MultiMeshInstance3D:
			out.append(child)
	return out


## The MultiMesh of an item over the block at `x`, `z`, or null.
func block_multimesh(x: int, z: int) -> MultiMeshInstance3D:
	for node in multimesh_children():
		var parts := String(node.name).split("_")
		if int(parts[2]) == x and int(parts[4]) == z:
			return node
	return null


## How many children of the instancer come from the scene `kind` says.
func spawned(kind: String) -> int:
	var count := 0
	for child in instancer.get_children():
		if child.has_meta("kind") and child.get_meta("kind") == kind:
			count += 1
	return count


func _ready() -> void:
	terrain = ClassDB.instantiate("VoxelTerrain")
	var generator: Resource = ClassDB.instantiate("VoxelGeneratorFlat")
	generator.set("height", 32.0)
	terrain.set_generator(generator)
	viewer = ClassDB.instantiate("VoxelViewer")
	viewer.set("view_distance", 48)
	viewer.position = Vector3(8.0, 34.0, 8.0)
	terrain.add_child(viewer)
	instancer = ClassDB.instantiate("VoxelInstancer")
	terrain.add_child(instancer)
	add_child(terrain)
	await settle(30)

	library = ClassDB.instantiate("VoxelInstanceLibrary")
	mesh_item = ClassDB.instantiate("VoxelInstanceLibraryMultiMeshItem")
	mesh_item.mesh = BoxMesh.new()
	mesh_item.material_override = StandardMaterial3D.new()
	mesh_item.render_layer = 3
	mesh_item.cast_shadow = 0
	mesh_item.gi_mode = 2
	mesh_item.density = 1.0
	mesh_item.name = "boxes"
	mesh_item.persistent = true # The terrain has no stream and still scatters after edits.
	var scene_item: Resource = ClassDB.instantiate("VoxelInstanceLibrarySceneItem")
	var scene_root := Node3D.new()
	scene_root.set_meta("kind", "tree")
	var packed := PackedScene.new()
	packed.pack(scene_root)
	scene_root.free()
	scene_item.scene = packed
	scene_item.density = 0.1
	scene_item.name = "scenes"
	library.add_item(4, mesh_item)
	library.add_item(9, scene_item)

	await _check_library_items()
	await _check_scatter_settings()
	await _check_mesh_levels()
	await _check_removals()
	await _check_edits()
	await _check_debug_draw_and_dump()
	await _check_template_and_callback()
	terrain.queue_free()
	await settle(2)
	await _check_persistent_items()
	await _check_large_instance_blocks()
	await _check_live_grid_change("VoxelTerrain")
	await _check_live_grid_change("VoxelLodTerrain")
	await _check_blocky_boundary()
	await _check_save_before_remesh("VoxelTerrain", -0.5)
	await _check_save_before_remesh("VoxelLodTerrain", 0.5)
	await _check_persistent_scenes()
	await _check_persistent_body_release()

	print("=== instancer library result: %d failure(s) ===" % failures)
	get_tree().quit(1 if failures > 0 else 0)


## The items of the library are scattered with what they show, a change in
## an item is picked up, and the node's own items give way to the library.
func _check_library_items() -> void:
	_ok(
		int(library.get_item_count()) == 2
			and int(library.find_item_by_name("scenes")) == 9
			and library.get_item(4) == mesh_item,
		"the library holds both kinds of item, by id and by name")
	_ok(
		library.get_item(4) is VoxelInstanceLibraryMultiMeshItem
			and library.get_item(9) is VoxelInstanceLibrarySceneItem,
		"the items come back with their class")
	instancer.library = library
	await settle()
	var counts: Dictionary = instancer.debug_get_instance_counts()
	_ok(
		counts.has(4) and counts.has(9) and int(counts[4]) > 0 and int(counts[9]) > 0,
		"both items scatter, counted by id (%s)" % str(counts))
	_ok(multimesh_children().size() > 0, "the MultiMesh item draws MultiMeshes")
	_ok(
		spawned("tree") == int(counts[9]),
		"the scene item spawns one node per instance (%d)" % spawned("tree"))
	var attached := true
	for child in instancer.get_children():
		if child.get_meta("kind", "") == "tree":
			attached = attached and child.get_child_count() == 1 and child.get_child(0) is VoxelInstanceComponent
	_ok(attached, "a scene without an instance component gets one on its root")
	var look_ok := true
	for node in multimesh_children():
		if node.material_override == null or node.layers != 3 or node.cast_shadow != 0 or node.gi_mode != 2:
			look_ok = false
	_ok(look_ok, "the MultiMeshes take the look of their item: material, render layer, shadows, GI")
	_ok(
		int(instancer.add_item("x", 1.0, 1.0, 1.0)) == -1,
		"add_item is refused while the node has a library")

	mesh_item.density = 0.25
	await settle()
	var after: Dictionary = instancer.debug_get_instance_counts()
	_ok(
		int(after[4]) < int(counts[4]) and int(after[4]) > 0,
		"a change of density in the library scatters again (%d -> %d)" % [int(counts[4]), int(after[4])])


## The density multiplier and the seed of the node decide every scatter: a
## change of either scatters again at once, not when a block reloads.
func _check_scatter_settings() -> void:
	mesh_item.density = 1.0
	await settle()
	var full: int = instancer.get_streamed_instance_count()
	var first_block: Array = instancer.debug_get_block_infos(Vector3(8, 40, 8), 4)["instances"]
	instancer.density_multiplier = 0.5
	await settle()
	var halved: int = instancer.get_streamed_instance_count()
	# About half, give or take what the draws decide.
	_ok(
		halved * 10 > full * 4 and halved * 10 < full * 6,
		"a density multiplier of 0.5 scatters about half again (%d -> %d)" % [full, halved])
	instancer.set_seed(77)
	await settle()
	var reseeded: Array = instancer.debug_get_block_infos(Vector3(8, 40, 8), 4)["instances"]
	var same := 0
	for transform in reseeded:
		if first_block.has(transform):
			same += 1
	_ok(
		reseeded.size() != first_block.size() or same < reseeded.size() / 2,
		"a new seed scatters again, with other draws (%d of %d as before)" % [same, reseeded.size()])
	instancer.density_multiplier = 1.0
	instancer.set_seed(0)
	await settle(60)
	_ok(
		instancer.get_streamed_instance_count() == full,
		"back at 1.0 with the first seed, every point has its instance again")


## Levels of detail follow the distance from the viewer to a block: the
## finest mesh up to 0.3 of the view distance, the next up to 0.6, and
## nothing beyond the last mesh when the item hides there.
func _check_mesh_levels() -> void:
	mesh_item.density = 1.0
	mesh_item.mesh_lod1 = BoxMesh.new()
	mesh_item.mesh_lod0_distance_ratio = 0.3
	mesh_item.mesh_lod1_distance_ratio = 0.6
	await settle(60)
	var center_lod: int = instancer.debug_get_block_infos(Vector3(8, 40, 8), 4)["mesh_lod"]
	var ring_lod: int = instancer.debug_get_block_infos(Vector3(24, 40, 8), 4)["mesh_lod"]
	var far_lod: int = instancer.debug_get_block_infos(Vector3(40, 40, 8), 4)["mesh_lod"]
	_ok(
		center_lod == 0 and ring_lod == 1 and far_lod == 1,
		"blocks show the fine mesh near the viewer and the coarse one from the first ring out (%d, %d, %d)" % [center_lod, ring_lod, far_lod])
	var far_node := block_multimesh(2, 0)
	_ok(
		far_node != null and far_node.multimesh.mesh == mesh_item.mesh_lod1,
		"a far block draws the coarse mesh")
	mesh_item.hide_beyond_max_lod = true
	await settle()
	far_node = block_multimesh(2, 0)
	_ok(far_node != null and not far_node.visible, "beyond the coarsest mesh, the item hides its instances")
	_ok(
		int(instancer.debug_get_block_infos(Vector3(40, 40, 8), 4)["mesh_lod"]) == 2,
		"a hidden block reports one level past the last mesh")
	_ok(
		int(instancer.debug_get_block_infos(Vector3(8, 40, 8), 4)["mesh_lod"]) == 0,
		"the nearest block still shows its finest mesh")
	mesh_item.hide_beyond_max_lod = false
	await settle()
	far_node = block_multimesh(2, 0)
	_ok(far_node != null and far_node.visible, "back within range, the instances show again")
	viewer.position = Vector3(40.0, 34.0, 8.0)
	await settle()
	_ok(
		int(instancer.debug_get_block_infos(Vector3(40, 40, 8), 4)["mesh_lod"]) == 0,
		"when the viewer comes near, the block shows the fine mesh again")
	viewer.position = Vector3(8.0, 34.0, 8.0)
	await settle(60)


## A removal scene takes the place of an instance removed in a sphere, and
## of one an edit takes the ground from. The viewer leaving is no removal.
func _check_removals() -> void:
	mesh_item.removal_behavior = VoxelInstanceLibraryMultiMeshItem.REMOVAL_BEHAVIOR_INSTANTIATE
	var stump_template := Node3D.new()
	stump_template.set_meta("kind", "stump")
	var stump := PackedScene.new()
	stump.pack(stump_template)
	stump_template.free()
	mesh_item.removal_scene = stump
	await settle(20)
	# The world has no bounds, so the viewer leaves by rising far above the
	# ground: nothing is in view there, while off to the side other ground is.
	viewer.position = Vector3(8.0, 4096.0, 8.0)
	await settle(60)
	_ok(
		spawned("stump") == 0 and instancer.get_streamed_block_count() == 0,
		"when the viewer leaves, no removal scene takes the place of the instances (%d stumps, %d blocks)" % [
			spawned("stump"), int(instancer.get_streamed_block_count())])
	viewer.position = Vector3(8.0, 34.0, 8.0)
	await settle(60)

	var before: int = (instancer.debug_get_block_infos(Vector3(8, 40, 8), 4)["instances"] as Array).size()
	instancer.remove_instances_in_sphere(Vector3(8.5, 32.0, 8.5), 6.0)
	var kept: int = (instancer.debug_get_block_infos(Vector3(8, 40, 8), 4)["instances"] as Array).size()
	_ok(
		kept < before and kept > 0,
		"the sphere removes the instances inside it (%d -> %d)" % [before, kept])
	_ok(spawned("stump") == before - kept, "each removed instance gets its removal scene")
	var placed_well := true
	for stump_node in instancer.get_children():
		if stump_node.has_meta("kind") and stump_node.get_meta("kind") == "stump":
			var reach := Vector2(stump_node.position.x - 8.5, stump_node.position.z - 8.5).length()
			if reach >= 6.0 or absf(stump_node.position.y - 32.0) > 0.01:
				placed_well = false
	_ok(placed_well, "a removal scene stands where its instance stood")


## A bump in the corner of a block: what was removed on purpose stays
## removed, the instances away from it do not move, the ones it covers give
## way to instances of its own, and no other block is built again.
func _check_edits() -> void:
	var before_edit: Array = instancer.debug_get_block_infos(Vector3(8, 40, 8), 4)["instances"].duplicate()
	var before_nodes := {}
	for node in multimesh_children():
		before_nodes[String(node.name)] = node.get_instance_id()

	var tool = terrain.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	tool.mode = 0
	tool.do_sphere(Vector3(0.5, 35.0, 0.5), 2.5)
	await settle()

	var after_edit: Array = instancer.debug_get_block_infos(Vector3(8, 40, 8), 4)["instances"]
	var still_removed := true
	for transform in after_edit:
		if Vector2(transform.origin.x - 8.5, transform.origin.z - 8.5).length() < 6.0:
			still_removed = false
	_ok(still_removed, "an edit of the terrain does not bring back what was removed on purpose")
	var away_kept := true
	for transform in before_edit:
		if Vector2(transform.origin.x - 0.5, transform.origin.z - 0.5).length() > 4.0 and not after_edit.has(transform):
			away_kept = false
	_ok(away_kept, "the instances away from the edit stay exactly as they were")
	var on_top := false
	for transform in after_edit:
		if transform.origin.x < 4.0 and transform.origin.z < 4.0 and transform.origin.y > 32.5:
			on_top = true
	_ok(on_top, "the bump gets instances of its own on top of it")
	# The brush overlaps the four blocks around the corner.
	var rebuilt_elsewhere := 0
	for node in multimesh_children():
		var parts := String(node.name).split("_")
		var x := int(parts[2])
		var z := int(parts[4])
		var in_brush := (x == 0 or x == -1) and (z == 0 or z == -1)
		if not in_brush and before_nodes.has(String(node.name)):
			if before_nodes[String(node.name)] != node.get_instance_id():
				rebuilt_elsewhere += 1
	_ok(
		rebuilt_elsewhere == 0,
		"an edit builds again the blocks the brush overlaps, and no other (%d elsewhere)" % rebuilt_elsewhere)
	_ok(
		instancer.get_streamed_instance_count() > 0 and instancer.get_streamed_block_count() > 1,
		"the rest of the terrain keeps its instances")


## Vertices of the lines of the debug draw: a box of 12 edges holds 24.
func debug_vertices() -> int:
	var node = instancer.get_node_or_null("debug_blocks")
	if node == null:
		return 0
	return node.mesh.surface_get_array_len(0)


## How many vertices of the debug draw are yellow, and how many green.
func debug_colors() -> Vector2i:
	var node = instancer.get_node_or_null("debug_blocks")
	if node == null:
		return Vector2i.ZERO
	var colors: PackedColorArray = node.mesh.surface_get_arrays(0)[Mesh.ARRAY_COLOR]
	var yellow := 0
	var green := 0
	for color in colors:
		if color.r > 0.9 and color.g > 0.9:
			yellow += 1
		elif color.g > 0.9 and color.r < 0.1:
			green += 1
	return Vector2i(green, yellow)


## The debug draw shows a box per block the node holds, and, of those, the
## blocks an edit of the terrain built again (green) and the ones holding a
## removal nothing saved (yellow). The dump saves what the node shows.
func _check_debug_draw_and_dump() -> void:
	var blocks: int = instancer.get_streamed_block_count()
	_ok(
		not instancer.debug_is_draw_enabled()
			and not instancer.debug_get_draw_flag(instancer.DEBUG_DRAW_ALL_BLOCKS)
			and instancer.get_node_or_null("debug_blocks") == null,
		"the debug draw is off by default")
	instancer.debug_set_draw_enabled(true)
	_ok(
		instancer.debug_is_draw_enabled() and debug_vertices() == 0,
		"on, without a flag, the debug draw shows nothing")
	instancer.debug_set_draw_flag(instancer.DEBUG_DRAW_ALL_BLOCKS, true)
	_ok(
		debug_vertices() == 24 * blocks,
		"a box per block of the node (%d of %d)" % [debug_vertices() / 24, blocks])
	instancer.debug_set_draw_flag(instancer.DEBUG_DRAW_ALL_BLOCKS, false)
	_ok(debug_vertices() == 0, "a flag taken back takes its boxes away")
	instancer.debug_set_draw_flag(instancer.DEBUG_DRAW_EDITED_BLOCKS, true)
	# The brush of the last check reached the four blocks around its corner,
	# one of which also holds the removals of the one before.
	var colors := debug_colors()
	_ok(
		debug_vertices() == 24 * 4 and colors == Vector2i(3 * 24, 1 * 24),
		"the four blocks an edit built again, the one with a removal in yellow (%s)" % str(colors))
	instancer.debug_set_draw_flag(instancer.DEBUG_DRAW_ALL_BLOCKS, true)
	_ok(
		debug_vertices() == 24 * (blocks + 4),
		"both flags draw both sets (%d)" % debug_vertices())
	instancer.debug_set_draw_flag(7, true)
	_ok(
		not instancer.debug_get_draw_flag(7) and debug_vertices() == 24 * (blocks + 4),
		"an unknown flag is refused")
	instancer.debug_set_draw_enabled(false)
	_ok(
		not instancer.debug_is_draw_enabled() and instancer.get_node_or_null("debug_blocks") == null,
		"off takes the lines away")

	var path := ProjectSettings.globalize_path("user://instancer_dump.tscn")
	if FileAccess.file_exists(path):
		DirAccess.remove_absolute(path)
	instancer.debug_dump_as_scene("")
	_ok(not FileAccess.file_exists(path), "a dump needs a file path")
	instancer.debug_dump_as_scene(path)
	var saved := FileAccess.file_exists(path)
	_ok(saved, "the dump is saved")
	if saved:
		var dumped: Node = (load(path) as PackedScene).instantiate()
		var multimeshes := 0
		var instances := 0
		var of_the_item := true
		for layer in dumped.get_children():
			for child in layer.get_children():
				if child is MultiMeshInstance3D:
					multimeshes += 1
					instances += child.multimesh.instance_count
					if not (child.multimesh.mesh is BoxMesh) or child.layers != 3 \
							or child.cast_shadow != 0 or child.gi_mode != 2 \
							or child.material_override == null:
						of_the_item = false
		var live: Dictionary = instancer.debug_get_instance_counts()
		_ok(
			String(dumped.name) == "VoxelInstancerRoot"
				and multimeshes == instancer.get_streamed_block_count()
				and of_the_item,
			"the dump holds one MultiMesh per block of the item, with its mesh and look (%d)" % multimeshes)
		_ok(
			instances == int(live[4]),
			"with every instance of the item (%d of %d)" % [instances, live[4]])
		dumped.free()
		DirAccess.remove_absolute(path)


## The scene of a MultiMesh item gives it its meshes, by the names of the
## template's parts. An item whose removal behavior is a callback is told of
## each instance it loses, with the instancer and where the instance stood.
func _check_template_and_callback() -> void:
	var template := Node3D.new()
	for i in 4:
		var part := MeshInstance3D.new()
		part.mesh = BoxMesh.new()
		part.name = "PartLOD%d" % i if i < 3 else "Part"
		template.add_child(part)
		part.owner = template
	var template_scene := PackedScene.new()
	template_scene.pack(template)
	template.free()
	var template_item: Resource = ClassDB.instantiate("VoxelInstanceLibraryMultiMeshItem")
	template_item.scene = template_scene
	_ok(
		template_item.get_mesh(0) != null
			and template_item.get_mesh(1) != null
			and template_item.get_mesh(2) != null
			and template_item.get_mesh(3) == null,
		"the scene property takes the meshes of a template by their names")
	_ok(
		template_item._get_mesh_lod1() == template_item.get_mesh(1)
			and template_item.get_scene() == template_scene,
		"the item keeps its scene and its levels side by side")

	var callback_script := GDScript.new()
	callback_script.source_code = "\n".join([
		"extends VoxelInstanceLibraryMultiMeshItem",
		"var removed: Array = []",
		"var removed_from: Node = null",
		"var read_name: String = ''",
		"func _on_instance_removed(instancer, transform):",
		"\tremoved.append(transform)",
		"\tremoved_from = instancer",
		"\t# The handler reads the item it is on.",
		"\tread_name = get_item_name()",
	])
	callback_script.reload()
	var callback_item: Resource = ClassDB.instantiate("VoxelInstanceLibraryMultiMeshItem")
	callback_item.set_script(callback_script)
	callback_item.mesh = BoxMesh.new()
	callback_item.density = 1.0
	callback_item.removal_behavior = VoxelInstanceLibraryMultiMeshItem.REMOVAL_BEHAVIOR_CALLBACK
	callback_item.name = "callback"
	library.add_item(20, callback_item)
	await settle()
	var lost_before: int = (instancer.debug_get_block_infos(Vector3(24, 40, 24), 20)["instances"] as Array).size()
	instancer.remove_instances_in_sphere(Vector3(24.5, 32.0, 24.5), 4.0)
	var lost_after: int = (instancer.debug_get_block_infos(Vector3(24, 40, 24), 20)["instances"] as Array).size()
	var told: Array = callback_item.get("removed")
	_ok(
		lost_before > lost_after and told.size() == lost_before - lost_after,
		"the item is told of each instance it lost (%d)" % told.size())
	_ok(
		callback_item.get("removed_from") == instancer
			and not told.is_empty()
			and told[0] is Transform3D,
		"with the instancer, and where the instance stood")
	var all_inside := true
	for transform in told:
		if Vector2(transform.origin.x - 24.5, transform.origin.z - 24.5).length() >= 4.0:
			all_inside = false
	_ok(all_inside, "every instance it is told of stood inside the sphere")
	_ok(
		callback_item.get("read_name") == callback_item.get_item_name(),
		"the handler reads the item it is on")


func _persistence_terrain(kind: String, stream: Resource, items: Resource, height := -0.5,
		mesh_size := 16, blocky := false) -> Node3D:
	var field := ClassDB.instantiate(kind) as Node3D
	field.set_mesh_block_size(mesh_size)
	var flat: Resource = ClassDB.instantiate("VoxelGeneratorFlat")
	flat.height = height
	if blocky:
		var models: Resource = ClassDB.instantiate("VoxelBlockyLibrary")
		flat.channel = VoxelBuffer.CHANNEL_TYPE
		flat.voxel_type = models.add_solid_model(0.6, 0.4, 0.2)
		models.bake()
		var cubes: Resource = ClassDB.instantiate("VoxelMesherBlocky")
		cubes.set_library(models)
		field.set_mesher(cubes)
	field.set_generator(flat)
	field.set_stream(stream)
	if kind == "VoxelLodTerrain":
		field.set_lod_count(2)
		field.set_view_distance(32)
	else:
		field.set_max_view_distance(32)
	var camera_viewer := ClassDB.instantiate("VoxelViewer") as Node3D
	camera_viewer.name = "Viewer"
	camera_viewer.set("view_distance", 32)
	camera_viewer.position = Vector3(0, 2, 0)
	field.add_child(camera_viewer)
	var scatter := ClassDB.instantiate("VoxelInstancer") as Node3D
	scatter.name = "Instancer"
	scatter.set_library(items)
	field.add_child(scatter)
	add_child(field)
	return field


func _saved_block_transforms(scatter: Node3D, position: Vector3, id: int) -> Array:
	return scatter.debug_get_block_infos(position, id).get("instances", [])


func _same_transforms(actual: Array, expected: Array) -> bool:
	if actual.size() != expected.size():
		return false
	for index in actual.size():
		var current: Transform3D = actual[index]
		if not current.is_equal_approx(expected[index]):
			return false
	return true


## The memory stream owns writes independently of the terrain and instancer.
## Saving an empty layer must suppress spawning just like a nonempty one.
func _check_persistent_items() -> void:
	var stream: Resource = ClassDB.instantiate("VoxelStreamMemory")
	var items: Resource = ClassDB.instantiate("VoxelInstanceLibrary")
	var persistent: Resource = ClassDB.instantiate("VoxelInstanceLibraryMultiMeshItem")
	var procedural: Resource = ClassDB.instantiate("VoxelInstanceLibraryMultiMeshItem")
	for item in [persistent, procedural]:
		item.mesh = BoxMesh.new()
		item.density = 1.0
		item.min_scale = 0.75
		item.max_scale = 1.25
	persistent.persistent = true
	items.add_item(43, persistent)
	items.add_item(97, procedural)
	var first := _persistence_terrain("VoxelTerrain", stream, items)
	var scatter := first.get_node("Instancer") as Node3D
	var probe := Vector3(-8, -8, -8)
	var empty_probe := Vector3(8, -8, 8)
	await settle(60)
	var original := _saved_block_transforms(scatter, probe, 43)
	var original_procedural := _saved_block_transforms(scatter, probe, 97)
	var empty_before := _saved_block_transforms(scatter, empty_probe, 43)
	var counts := [original.size(), original_procedural.size(), empty_before.size()]
	_ok(original.size() > 1 and not empty_before.is_empty(),
		"persistent and procedural layers scatter before removal (%d, %d, %d)" % counts)
	if original.size() <= 1 or empty_before.is_empty():
		first.queue_free()
		return
	var target: Transform3D = original[0]
	_ok(is_equal_approx(target.origin.y, -0.5)
			and _saved_block_transforms(scatter, probe + Vector3(0, 16, 0), 43).is_empty(),
		"a fractional crossing belongs only to its lower block across y = 0")
	scatter.remove_instances_in_sphere(target.origin, 0.1)
	var kept := _saved_block_transforms(scatter, probe, 43)
	var procedural_kept := _saved_block_transforms(scatter, probe, 97)
	_ok(kept.size() == original.size() - 1 and procedural_kept.size() == original_procedural.size() - 1,
		"removal affects both persistent and procedural layers while loaded")
	var tracker = first.save_modified_blocks()
	_ok(tracker.is_complete() and not tracker.is_aborted() and tracker.get_total_tasks() == 1,
		"the terrain save tracker includes the single dirty instance block")
	_ok(first.save_modified_blocks().get_total_tasks() == 0,
		"acknowledged instance writes are not counted again")
	var edited_probe := Vector3(8, -8, -8)
	var before_edit := _saved_block_transforms(scatter, edited_probe, 43)
	var tool = first.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	tool.mode = tool.MODE_REMOVE
	tool.do_sphere(Vector3(8, -0.5, -8), 3.0)
	tool = null
	await settle()
	var after_edit := _saved_block_transforms(scatter, edited_probe, 43)
	_ok(after_edit.size() > 0 and after_edit.size() < before_edit.size()
			and after_edit.all(func(transform): return before_edit.has(transform)),
		"digging removes persistent instances above the hole and adds none inside it")
	scatter.remove_instances_in_sphere(Vector3(7.5, -0.5, 7.5), 11.0)
	_ok(_saved_block_transforms(scatter, empty_probe, 43).is_empty(),
		"the second persistent block becomes empty")
	var edited_survivors := _saved_block_transforms(scatter, edited_probe, 43)
	var camera_viewer := first.get_node("Viewer") as Node3D
	camera_viewer.position.y = 4096
	await settle(60)
	_ok(scatter.get_streamed_block_count() == 0, "viewer departure unloads instance blocks")

	# Changing item order gives the saved layers different scatter indices.
	# Keep the first terrain alive with its viewer out of range. The second
	# can only see the instance changes already written by block unload.
	var inserted: Resource = ClassDB.instantiate("VoxelInstanceLibraryMultiMeshItem")
	inserted.density = 0.0
	items.add_item(7, inserted)
	var second := _persistence_terrain("VoxelLodTerrain", stream, items)
	scatter = second.get_node("Instancer") as Node3D
	await settle(60)
	var loaded := _saved_block_transforms(scatter, probe, 43)
	_ok(_same_transforms(loaded, kept),
		"a new terrain restores the surviving transforms by stable library ID")
	_ok(_same_transforms(_saved_block_transforms(scatter, edited_probe, 43), edited_survivors),
		"the terrain edit's persistent layer is restored with the same survivors")
	var control := _saved_block_transforms(scatter, probe, 97)
	_ok(control.size() == original_procedural.size(),
		"procedural items from the same blocks respawn after terrain recreation")
	var empty: Dictionary = scatter.debug_get_block_infos(empty_probe, 43)
	_ok(empty.get("allocated", false) and _saved_block_transforms(scatter, empty_probe, 43).is_empty(),
		"the reloaded empty persistent layer suppresses procedural spawning")
	first.queue_free()
	second.queue_free()
	await settle(2)


func _persistent_item() -> Resource:
	var item: Resource = ClassDB.instantiate("VoxelInstanceLibraryMultiMeshItem")
	item.mesh = BoxMesh.new()
	item.density = 1.0
	item.persistent = true
	item.snap_to_normal = false
	return item


## A 32-cube render block owns four independent 16-cube scatter layers on
## this flat surface. Neither the seed nor saved coordinates depend on the
## render grid a later terrain chooses for the same stream.
func _check_large_instance_blocks() -> void:
	var stream: Resource = ClassDB.instantiate("VoxelStreamMemory")
	var items: Resource = ClassDB.instantiate("VoxelInstanceLibrary")
	items.add_item(43, _persistent_item())
	var first := _persistence_terrain("VoxelTerrain", stream, items, -0.5, 32)
	var focus := Vector3(-16, 2, 16)
	first.get_node("Viewer").position = focus
	var scatter := first.get_node("Instancer") as Node3D
	var probe := Vector3(-24, -8, 8)
	var cut := Vector3(-8, -0.5, 24)
	var removed := Vector3(-20, -0.5, 8)
	await settle(80)
	var info: Dictionary = scatter.debug_get_block_infos(probe, 43)
	var before: Array = info.get("instances", [])
	_ok(info.grid_position == Vector3i(-1, -1, 0) and info.aabb.size == Vector3.ONE * 32
			and before.size() == 1024 and before.all(func(t): return info.aabb.has_point(t.origin)),
		"one 32-cube mesh holds the four surface quadrants at negative coordinates")
	if before.size() != 1024:
		first.free()
		return
	scatter.remove_instances_in_sphere(removed, 0.1)
	_ok(first.save_modified_blocks().get_total_tasks() == 1,
		"a removal in a large mesh writes only the affected 16-cube data block")
	scatter.up_mode = VoxelInstancer.UP_MODE_SPHERE
	var turned := _saved_block_transforms(scatter, probe, 43)
	var upright := turned.filter(func(t): return t.basis.y.normalized().is_equal_approx(Vector3.UP))
	_ok(turned.size() == 1023 and upright.size() == 255
			and upright.all(func(t): return t.origin.x < -16 and t.origin.z < 16)
			and first.save_modified_blocks().get_total_tasks() == 0,
		"only the saved quadrant is frozen when the scatter settings change")
	scatter.up_mode = VoxelInstancer.UP_MODE_POSITIVE_Y
	var tool = first.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	tool.mode = tool.MODE_REMOVE
	tool.do_sphere(cut, 3.0)
	tool = null
	var tracker = first.save_modified_blocks()
	var kept := _saved_block_transforms(scatter, cut, 43)
	var dug := kept.filter(func(t): return t.origin.x >= -16 and t.origin.z >= 16)
	_ok(not tracker.is_aborted() and dug.size() > 0 and dug.size() < 256
			and kept.size() == 767 + dug.size()
			and dug.all(func(t): return t.origin.distance_to(cut) >= 2.5),
		"a same-frame terrain edit removes only unsupported points in its quadrant")
	first.free()

	var small := _persistence_terrain("VoxelTerrain", stream, items)
	small.get_node("Viewer").position = focus
	scatter = small.get_node("Instancer") as Node3D
	await settle(80)
	_ok(_same_transforms(_saved_block_transforms(scatter, probe, 43), upright)
			and _same_transforms(_saved_block_transforms(scatter, cut, 43), dug),
		"the 16-cube terrain reads both independent layers from a 32-cube mesh")
	var another := Vector3(-24, -0.5, 24)
	scatter.remove_instances_in_sphere(another, 0.1)
	_ok(small.save_modified_blocks().get_total_tasks() == 1,
		"a third quadrant can be edited on the 16-cube grid")
	small.free()

	var large := _persistence_terrain("VoxelLodTerrain", stream, items, -0.5, 32)
	large.get_node("Viewer").position = focus
	scatter = large.get_node("Instancer") as Node3D
	await settle(100)
	var loaded := _saved_block_transforms(scatter, probe, 43)
	_ok(loaded.size() == kept.size() - 1
			and not loaded.any(func(t): return t.origin == removed or t.origin == another)
			and _same_transforms(loaded.filter(func(t): return t.origin.x >= -16 and t.origin.z >= 16), dug)
			and large.save_modified_blocks().get_total_tasks() == 0,
		"the 32-cube LOD terrain merges saved and procedural layers without duplicates")
	large.free()


## Keep one terrain, stream and instancer alive through both changes. Move
## a scene and remove an instance immediately before the first change, then
## dig immediately before the second. Neither change waits for a save tick.
func _check_live_grid_change(kind: String) -> void:
	var stream: Resource = ClassDB.instantiate("VoxelStreamMemory")
	var items: Resource = ClassDB.instantiate("VoxelInstanceLibrary")
	var trees := _persistent_item()
	trees.removal_behavior = VoxelInstanceLibraryMultiMeshItem.REMOVAL_BEHAVIOR_INSTANTIATE
	var stump := Node3D.new()
	stump.set_meta("grid_stump", true)
	var stump_scene := PackedScene.new()
	stump_scene.pack(stump)
	stump.free()
	trees.removal_scene = stump_scene
	items.add_item(43, trees)
	var scene_item: Resource = ClassDB.instantiate("VoxelInstanceLibrarySceneItem")
	var root := Node3D.new()
	var packed := PackedScene.new()
	packed.pack(root)
	root.free()
	scene_item.scene = packed
	scene_item.density = 0.05
	scene_item.persistent = true
	items.add_item(75, scene_item)

	var field := _persistence_terrain(kind, stream, items)
	field.get_node("Viewer").position = Vector3(8, 2, 8)
	var scatter := field.get_node("Instancer") as Node3D
	var probe := Vector3(8, -8, 8)
	var target := Vector3(4, -0.5, 4)
	await settle(80)
	scatter.remove_instances_in_sphere(target, 0.1)
	var survivors := _saved_block_transforms(scatter, probe, 43)
	var roots: Array = scatter.debug_get_block_infos(probe, 75).get("scenes", [])
	_ok(survivors.size() == 255 and not roots.is_empty(),
		"%s has a modified 16-cube layer and live scenes before resizing" % kind)
	if roots.is_empty():
		field.free()
		return
	var moved := Vector3(3.125, -0.5, 4.125)
	var old := roots[0] as Node3D
	old.position = moved
	var exit_sizes: Array[int] = []
	old.tree_exiting.connect(func(): exit_sizes.append(field.get_mesh_block_size()), CONNECT_ONE_SHOT)
	scatter.fading_enabled = true
	scatter.fading_duration = 5.0
	field.set_mesh_block_size(32)
	_ok(field.get_mesh_block_size() == 32 and scatter.get_streamed_block_count() == 0,
		"%s retires old instance keys during the live change to 32" % kind)
	await settle(100)
	var large := _saved_block_transforms(scatter, probe, 43)
	var scenes := _saved_block_transforms(scatter, probe, 75)
	var stumps := scatter.get_children().filter(func(node): return node.has_meta("grid_stump"))
	_ok(large.size() == 1023 and not large.any(func(t): return t.origin == target)
			and scenes.any(func(t): return t.origin.is_equal_approx(moved))
			and stumps.size() == 1 and exit_sizes == [32] and not is_instance_valid(old),
		"%s restores the move and removal without firing extra removals or early scene exits" % kind)

	var cut := Vector3(24, -0.5, 24)
	var tool = field.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	tool.mode = tool.MODE_REMOVE
	tool.do_sphere(cut, 3.0)
	tool = null
	field.set_mesh_block_size(16)
	await settle(100)
	var dug := _saved_block_transforms(scatter, cut, 43)
	scenes = _saved_block_transforms(scatter, probe, 75)
	_ok(field.get_mesh_block_size() == 16 and scatter.get_parent() == field
			and _same_transforms(_saved_block_transforms(scatter, probe, 43), survivors)
			and scenes.any(func(t): return t.origin.is_equal_approx(moved))
			and not dug.is_empty() and dug.size() < 256
			and dug.all(func(t): return is_equal_approx(t.origin.y, -0.5) and t.origin.distance_to(cut) >= 2.5),
		"%s keeps a same-frame dig and the earlier edits on returning to 16" % kind)
	field.free()


## The flat ground ends on the last solid voxel of the lower block. Its
## top faces must survive paging even when all the air above has no mesh.
func _check_blocky_boundary() -> void:
	var stream: Resource = ClassDB.instantiate("VoxelStreamMemory")
	var items: Resource = ClassDB.instantiate("VoxelInstanceLibrary")
	items.add_item(43, _persistent_item())
	var ground := Vector3(8, 15, 8)
	var focus := Vector3(8, 18, 8)
	var first := _persistence_terrain("VoxelTerrain", stream, items, 16.0, 32, true)
	first.get_node("Viewer").position = focus
	var scatter := first.get_node("Instancer") as Node3D
	await settle(80)
	var tops := _saved_block_transforms(scatter, ground, 43)
	_ok(tops.size() == 1024 and tops.all(func(t): return t.origin.y == 16.0),
		"a large blocky mesh scatters once on each exposed top at its internal boundary")
	if tops.size() != 1024:
		first.free()
		return
	var removed := Vector3(8.5, 16, 8.5)
	scatter.remove_instances_in_sphere(removed, 0.1)
	_ok(first.save_modified_blocks().get_total_tasks() == 1,
		"removing a boundary instance dirties one ground block")
	var tool = first.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_TYPE
	tool.set_voxel(Vector3i(10, 16, 10), 1)
	tool = null
	var tracker = first.save_modified_blocks()
	var kept := _saved_block_transforms(scatter, ground, 43)
	var quadrant := kept.filter(func(t): return t.origin.x < 16 and t.origin.z < 16)
	_ok(not tracker.is_aborted() and kept.size() == 1022 and quadrant.size() == 254
			and not quadrant.any(func(t): return t.origin == removed or t.origin == Vector3(10.5, 16, 10.5)),
		"covering a top in the upper block removes only the newly hidden instance below")
	first.free()

	var small := _persistence_terrain("VoxelTerrain", stream, items, 16.0, 16, true)
	small.get_node("Viewer").position = focus
	scatter = small.get_node("Instancer") as Node3D
	await settle(80)
	var lower := _saved_block_transforms(scatter, ground, 43)
	var upper := _saved_block_transforms(scatter, ground + Vector3.UP * 16, 43)
	var untouched := _saved_block_transforms(scatter, ground + Vector3.RIGHT * 16, 43)
	_ok(_same_transforms(lower, quadrant) and upper.is_empty()
			and untouched.size() == 256 and untouched.all(func(t): return t.origin.y == 16.0),
		"the 16-cube grid restores edited tops on the ground and scatters under an air-only neighbor")
	small.free()


## Saving can precede the mesh update. The lower block at height 0.5 had
## no render node until the hole exposed its floor.
func _check_save_before_remesh(kind: String, height: float) -> void:
	var stream: Resource = ClassDB.instantiate("VoxelStreamMemory")
	var items: Resource = ClassDB.instantiate("VoxelInstanceLibrary")
	items.add_item(43, _persistent_item())
	var control := _persistent_item()
	control.persistent = false
	items.add_item(97, control)
	var first := _persistence_terrain(kind, stream, items, height)
	var scatter := first.get_node("Instancer") as Node3D
	var center := Vector3(8, height, 8)
	var floor_probe := Vector3(8, -8, 8)
	await settle(60)
	scatter.up_mode = VoxelInstancer.UP_MODE_SPHERE
	var radial := _saved_block_transforms(scatter, center, 43)
	_ok(not radial.is_empty() and radial.all(func(t): return t.basis.y.normalized().is_equal_approx(t.origin.normalized()))
			and first.save_modified_blocks().get_total_tasks() == 0,
		"%s rotates untouched persistent instances without saving them" % kind)
	scatter.up_mode = VoxelInstancer.UP_MODE_POSITIVE_Y
	if height > 0.0:
		_ok(not scatter.debug_get_block_infos(floor_probe, 43).get("allocated", false),
			"the future floor has no rendered block before digging")
		# A layer that was already saved must also lose unsupported points.
		scatter.remove_instances_in_sphere(Vector3(2, height, 2), 0.1)
		_ok(first.save_modified_blocks().get_total_tasks() == 1, "the prior removal is saved")
	var before := _saved_block_transforms(scatter, center, 43)
	var tool = first.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_SDF
	tool.mode = tool.MODE_REMOVE
	tool.do_sphere(center, 3.0)
	tool = null
	var tracker = first.save_modified_blocks()
	_ok(not tracker.is_aborted() and tracker.get_total_tasks() > 0
			and first.save_modified_blocks().get_total_tasks() == 0,
		"%s saves a terrain edit exactly once before the mesh update" % kind)
	var kept := _saved_block_transforms(scatter, center, 43)
	_ok(kept.size() < before.size()
			and kept.all(func(t): return before.has(t) and t.origin.distance_to(center) >= 2.5)
			and before.all(func(t): return t.origin.distance_to(center) < 4.0 or kept.has(t)),
		"%s keeps the original points outside the dig and clears the hole" % kind)
	first.free()
	_ok(tracker.is_complete() and not tracker.is_aborted() and tracker.get_remaining_tasks() == 0,
		"%s shutdown acknowledges the voxel and instance writes before reload" % kind)

	var second := _persistence_terrain(kind, stream, items, height)
	scatter = second.get_node("Instancer") as Node3D
	await settle(60)
	var after := _saved_block_transforms(scatter, center, 43)
	_ok(not after.is_empty() and _same_transforms(after, kept),
		"%s reloads only supported points from the original layer" % kind)
	var floor_control := _saved_block_transforms(scatter, floor_probe, 97)
	var floor_saved := _saved_block_transforms(scatter, floor_probe, 43)
	_ok(floor_control.any(func(t): return t.origin.y < height - 1.0)
			and not floor_saved.any(func(t): return t.origin.y < height - 1.0),
		"%s scatters only the procedural layer on the newly exposed floor" % kind)
	scatter.up_mode = VoxelInstancer.UP_MODE_SPHERE
	_ok(second.save_modified_blocks().get_total_tasks() == 0,
		"%s does not save historical edits again when up_mode changes" % kind)
	second.queue_free()
	await settle(2)


## Scene roots can be edited directly between two terrain frames. Their
## component belongs to the scene and must survive an ordinary unload.
func _check_persistent_scenes() -> void:
	var stream: Resource = ClassDB.instantiate("VoxelStreamMemory")
	var items: Resource = ClassDB.instantiate("VoxelInstanceLibrary")
	var item: Resource = ClassDB.instantiate("VoxelInstanceLibrarySceneItem")
	var root := Node3D.new()
	var component := VoxelInstanceComponent.new()
	component.name = "Attachment"
	root.add_child(component)
	component.owner = root
	var packed := PackedScene.new()
	packed.pack(root)
	root.free()
	item.scene = packed
	item.density = 0.1
	item.persistent = true
	items.add_item(43, item)
	var probe := Vector3(-8, -8, 8)
	var first := _persistence_terrain("VoxelTerrain", stream, items)
	var scatter := first.get_node("Instancer") as Node3D
	await settle(60)
	var info: Dictionary = scatter.debug_get_block_infos(probe, 43)
	var scenes: Array = info.get("scenes", [])
	_ok(scenes.size() > 5 and scenes.all(func(node): return (node.get_child_count() == 1
			and node.get_child(0) is VoxelInstanceComponent and node.get_child(0).name == "Attachment")),
		"each streamed scene uses the existing direct child component")
	if scenes.size() <= 5:
		first.free()
		return
	_ok(first.save_modified_blocks().get_total_tasks() == 0,
		"spawning scene roots leaves procedural layers unsaved")
	var expected: Array = info.instances.duplicate()
	expected[0] = Transform3D(Basis(Vector3(1, 2, 3).normalized(), 0.73).scaled(Vector3.ONE * 1.75),
			Vector3(-6.25, -0.75, 4.5))
	scenes[0].transform = expected[0]
	scenes[1].free()
	scenes[2].queue_free()
	scenes[3].get_node("Attachment").free()
	scenes[4].reparent(self)
	expected = [expected[0]] + expected.slice(5)
	var tracker = first.save_modified_blocks()
	_ok(tracker.is_complete() and not tracker.is_aborted() and tracker.get_total_tasks() == 1
			and first.save_modified_blocks().get_total_tasks() == 0,
		"a direct move, free, queued free, component removal and reparent save once in the same frame")
	info = scatter.debug_get_block_infos(probe, 43)
	_ok(_same_transforms(info.instances, expected) and info.scenes.size() == expected.size()
			and info.scenes[0] == scenes[0] and info.scenes[1] == scenes[5],
		"external edits preserve surviving scene identities and their order")
	first.free()
	_ok(is_instance_valid(scenes[4]) and scenes[4].get_parent() == self,
		"the old instancer relinquishes a reparented scene")
	scenes[4].free()
	# Restore the same scene layer behind a new MultiMesh layer.
	items.add_item(7, _persistent_item())

	var second := _persistence_terrain("VoxelLodTerrain", stream, items)
	scatter = second.get_node("Instancer") as Node3D
	await settle(60)
	info = scatter.debug_get_block_infos(probe, 43)
	_ok(_same_transforms(info.instances, expected) and info.scenes.size() == expected.size()
			and info.scenes[0].transform.is_equal_approx(expected[0]),
		"a new LOD terrain restores the edited scene basis, position and removals")
	if info.scenes.size() < 2:
		second.free()
		return
	info.scenes[0].position = Vector3(-9.5, -0.75, 7.25)
	expected[0] = info.scenes[0].transform
	# No detach signal or explicit save should be necessary for this move.
	second.get_node("Viewer").position.y = 4096
	await settle(60)
	_ok(scatter.get_streamed_block_count() == 0 and second.save_modified_blocks().get_total_tasks() == 0,
		"viewer departure flushes scene edits and detaches the remaining components")
	second.get_node("Viewer").position.y = 2
	await settle(60)
	info = scatter.debug_get_block_infos(probe, 43)
	_ok(_same_transforms(info.instances, expected) and info.scenes.size() == expected.size(),
		"ordinary paging preserves the edited roots without counting unloads as removals")
	if not info.scenes.is_empty():
		info.scenes[0].queue_free()
		await settle(3)
		_ok(_saved_block_transforms(scatter, probe, 43).size() == expected.size() - 1,
			"a component wakes the idle instancer when a scene root is freed")
	for node in info.scenes.slice(1):
		node.queue_free()
	second.free()
	var third := _persistence_terrain("VoxelTerrain", stream, items)
	scatter = third.get_node("Instancer") as Node3D
	await settle(60)
	info = scatter.debug_get_block_infos(probe, 43)
	_ok(info.allocated and info.instances.is_empty() and info.scenes.is_empty(),
		"immediate terrain teardown saves even the last queued scene removal")
	third.free()


func _check_persistent_body_release() -> void:
	var stream: Resource = ClassDB.instantiate("VoxelStreamMemory")
	var items: Resource = ClassDB.instantiate("VoxelInstanceLibrary")
	var tree := _persistent_item()
	tree.collision_shapes = [BoxShape3D.new(), Transform3D.IDENTITY]
	tree.collision_distance = 5.0
	items.add_item(43, tree)
	var first := _persistence_terrain("VoxelTerrain", stream, items)
	var scatter := first.get_node("Instancer") as Node3D
	var probe := Vector3(8, -8, 8)
	await settle(60)
	var bodies: Array = scatter.debug_get_block_infos(probe, 43).get("bodies", [])
	_ok(not bodies.is_empty(), "the persistent layer has colliders")
	if bodies.is_empty():
		first.queue_free()
		return
	var released: Vector3 = bodies[0].position
	bodies[0].queue_free_and_notify_instancer()
	_ok(first.save_modified_blocks().get_total_tasks() == 1,
		"a collider release is saved before its deferred notification")
	items.add_item(7, _persistent_item())
	scatter.sync_stream()
	await settle(5)
	_ok(first.save_modified_blocks().get_total_tasks() == 0,
		"the deferred collider release cannot save twice after library reordering")
	first.free()
	var second := _persistence_terrain("VoxelTerrain", stream, items)
	scatter = second.get_node("Instancer") as Node3D
	await settle(60)
	var original := _saved_block_transforms(scatter, probe, 43)
	var inserted := _saved_block_transforms(scatter, probe, 7)
	_ok(original.size() == 255 and not original.any(func(t): return t.origin == released)
			and inserted.size() == 256,
		"the release still belongs to item 43 after item 7 takes its old index")
	var other_stream: Resource = ClassDB.instantiate("VoxelStreamMemory")
	var other := _persistence_terrain("VoxelTerrain", other_stream, items)
	other.get_node("Instancer").free()
	await settle(60)
	bodies = scatter.debug_get_block_infos(probe, 43).get("bodies", [])
	if not bodies.is_empty():
		bodies[0].queue_free_and_notify_instancer()
		scatter.reparent(other, false)
		scatter.sync_stream()
		await settle(5)
	_ok(scatter.get_parent() == other and _saved_block_transforms(scatter, probe, 43).size() == 256
			and other.save_modified_blocks().get_total_tasks() == 0,
		"a release from the old terrain cannot modify the new terrain's stream")
	other.queue_free()
	second.queue_free()
	await settle(2)
