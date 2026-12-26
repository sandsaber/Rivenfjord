extends Node
## Blocky parity check: cube tiles through the terrain mesh, the library's
## conventions, the surface materials of models, the raycasts of blocky
## terrain and the box mover, fluid surfaces, shadow occluders and
## tint by the color channel — the parts upstream's blocky mesher exposes.
## Exits with code 0 on success, 1 on any failure.

var failures := 0


func _ok(cond: bool, msg: String) -> void:
	if cond:
		print("  PASS: ", msg)
	else:
		print("  FAIL: ", msg)
		failures += 1


func _ready() -> void:
	print("=== voxel-gdext blocky parity test ===")
	await cube_tiles_through_the_terrain()
	await library_conventions()
	await model_round_trip()
	mesh_without_uvs()
	await raycasts()
	await surface_materials()
	fluid_surfaces()
	await shadow_occluders_and_tint()
	await box_mover()
	print("=== result: %d failure(s) ===" % failures)
	get_tree().quit(1 if failures > 0 else 0)


func settle(frames: int = 240) -> void:
	for i in frames:
		await get_tree().process_frame


func mesh_without_uvs() -> void:
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = PackedVector3Array([
		Vector3(0.25, 0.5, 0.25), Vector3(0.75, 0.5, 0.25), Vector3(0.25, 0.5, 0.75),
	])
	arrays[Mesh.ARRAY_NORMAL] = PackedVector3Array([Vector3.UP, Vector3.UP, Vector3.UP])
	arrays[Mesh.ARRAY_INDEX] = PackedInt32Array([0, 1, 2])
	var source := ArrayMesh.new()
	source.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var model := VoxelBlockyModelMesh.new()
	model.mesh = source
	var library := VoxelBlockyLibrary.new()
	library.models = [VoxelBlockyModelEmpty.new(), model]
	library.bake()
	var mesher := VoxelMesherBlocky.new()
	mesher.library = library
	var buffer := VoxelBuffer.new()
	buffer.create(3, 3, 3)
	buffer.set_voxel(1, 1, 1, 1, VoxelBuffer.CHANNEL_TYPE)
	var baked: Mesh = mesher.build_mesh(buffer, [], {})
	_ok(baked != null and baked.get_surface_count() == 1
		and baked.surface_get_arrays(0)[Mesh.ARRAY_TEX_UV] == PackedVector2Array([Vector2.ZERO, Vector2.ZERO, Vector2.ZERO]),
		"an indexed model without UVs bakes with zero UVs")


func flat_terrain(height: float = 8.0) -> Resource:
	var generator: Resource = VoxelGeneratorFlat.new()
	generator.channel = VoxelBuffer.CHANNEL_TYPE
	generator.voxel_type = 1
	generator.height = height
	return generator


## A blocky terrain showing `library`, flat at `height`, ready to query.
func blocky_terrain(library: Resource, height: float = 8.0) -> Node3D:
	var terrain: Node3D = VoxelTerrain.new()
	var mesher: Resource = VoxelMesherBlocky.new()
	mesher.library = library
	# The properties upstream's terrains inherit from VoxelNode: a scene sets
	# them as properties, and they read back.
	terrain.mesher = mesher
	terrain.generator = flat_terrain(height)
	_ok(terrain.get_mesher() == mesher, "the terrain reads back the mesher it was given")
	var viewer: Node3D = VoxelViewer.new()
	viewer.name = "Viewer"
	viewer.view_distance = 48
	terrain.add_child(viewer)
	add_child(terrain)
	await settle()
	return terrain


# --- A cube's tiles reach the faces it shows ---------------------------------------
## Where the top tile (2, 3), the +X tile (1, 0) and the tile of the other
## faces (3, 1) of a 4x8 atlas land, as world positions.
func scan(terrain: Node3D) -> Dictionary:
	var top: Array[Vector3] = []
	var side := 0
	var rest := 0
	var other := 0
	var tangents := false
	for child in terrain.get_children():
		if child is MeshInstance3D and child.mesh != null:
			for s in child.mesh.get_surface_count():
				var arrays: Array = child.mesh.surface_get_arrays(s)
				var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
				var uvs: PackedVector2Array = arrays[Mesh.ARRAY_TEX_UV]
				var tans: PackedFloat32Array = arrays[Mesh.ARRAY_TANGENT]
				if tans.size() == vertices.size() * 4:
					tangents = true
				for i in vertices.size():
					var uv: Vector2 = uvs[i]
					if uv.x > 0.5 and uv.x < 0.75 and uv.y > 0.375 and uv.y < 0.5:
						top.append(child.position + vertices[i])
					elif uv.x > 0.25 and uv.x < 0.5 and uv.y < 0.125:
						side += 1
					elif uv.x > 0.75 and uv.x < 1.0 and uv.y > 0.125 and uv.y < 0.25:
						rest += 1
					else:
						other += 1
	return {"top": top, "side": side, "rest": rest, "other": other, "tangents": tangents}


func cube_tiles_through_the_terrain() -> void:
	print("[cube tiles]")
	var cube: Resource = VoxelBlockyModelCube.new()
	cube.set_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Y, Vector2i(2, 3))
	cube.set_tile(VoxelBlockyModelCube.SIDE_POSITIVE_X, Vector2i(1, 0))
	cube.atlas_size_in_tiles = Vector2i(4, 8)
	_ok(cube.get_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Y) == Vector2i(2, 3), "a tile set on a side reads back")
	_ok(cube.color == Color.WHITE, "a cube is white by default, as upstream")
	cube.color = Color(1.0, 0.0, 0.0)
	_ok(cube.get_color() == Color(1.0, 0.0, 0.0), "and its accessors agree with its property")
	_ok(int(cube.collision_mask) == 1, "it collides with layer 1 by default")
	cube.set_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Z, Vector2i(-3, 1))
	_ok(cube.get_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Z) == Vector2i(0, 1), "a negative tile is clamped into the atlas, as upstream")
	cube.set("tile_top", Vector2i(5, 6))
	_ok(cube.get_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Y) == Vector2i(5, 6), "the `tile_top` property a scene saves reaches the top face")
	cube.set_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Y, Vector2i(2, 3))
	# Every other face shows a third tile, so a face can be told apart by its UVs.
	for side in [VoxelBlockyModelCube.SIDE_NEGATIVE_X, VoxelBlockyModelCube.SIDE_NEGATIVE_Y, VoxelBlockyModelCube.SIDE_NEGATIVE_Z, VoxelBlockyModelCube.SIDE_POSITIVE_Z]:
		cube.set_tile(side, Vector2i(3, 1))
	_ok(cube.get_tile(9) == Vector2i.ZERO, "an unknown side reads as the first tile")
	cube.height = 0.5
	_ok(is_equal_approx(cube.height, 0.5), "the height is kept")
	_ok(is_equal_approx((cube.collision_aabbs as Array)[0].size.y, 0.5), "and so is the collision box")
	cube.height = 5.0
	_ok(is_equal_approx(cube.height, 1.0), "a taller cube is capped at a voxel")
	cube.height = 1.0

	# Upstream convention: a model's index is the voxel value that places it,
	# and 0 is air.
	var library: Resource = VoxelBlockyLibrary.new()
	library.models = [VoxelBlockyModelEmpty.new(), cube]
	library.bake()
	var terrain: Node3D = await blocky_terrain(library)
	# The top tile (2, 3) of a 4x8 atlas is the cell u in (0.5, 0.75), v in
	# (0.375, 0.5); the +X tile (1, 0) is u in (0.25, 0.5), v in (0, 0.125).
	var flat: Dictionary = scan(terrain)
	var top_vertices: Array = flat["top"]
	_ok(
		top_vertices.size() >= 8
		and top_vertices.all(func(v: Vector3) -> bool: return is_equal_approx(v.y, 8.0)),
		"the top faces sample the top tile, on the surface plane (%d vertices)" % top_vertices.size()
	)
	_ok(int(flat["side"]) == 0, "a flat ground shows no side face")
	_ok(int(flat["other"]) == 0, "no face samples outside its tile cell")
	_ok(bool(flat["tangents"]), "the mesh carries tangents")

	# A hole in the ground shows the side faces of the cubes around it.
	var tool: RefCounted = terrain.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_TYPE
	tool.mode = VoxelTool.MODE_REMOVE
	tool.do_box(Vector3i(20, 3, 20), Vector3i(23, 8, 23))
	await settle()
	var holed: Dictionary = scan(terrain)
	top_vertices = holed["top"]
	# The hole is 5 deep, so its floor shows the top tile at y = 3 too.
	_ok(
		top_vertices.size() >= 8
		and top_vertices.all(func(v: Vector3) -> bool: return is_equal_approx(v.y, 8.0) or is_equal_approx(v.y, 3.0)),
		"after an edit the top faces still sample their tile (%d vertices)" % top_vertices.size()
	)
	_ok(int(holed["side"]) >= 8, "the +X walls of the hole show their tile (%d vertices)" % int(holed["side"]))
	_ok(int(holed["rest"]) >= 8, "the other walls of the hole show theirs (%d vertices)" % int(holed["rest"]))
	_ok(int(holed["other"]) == 0, "and nothing samples outside the tiles (%d)" % int(holed["other"]))
	terrain.free()


# --- The library indexes models as upstream does -----------------------------------
func library_conventions() -> void:
	print("[library]")
	var library: Resource = VoxelBlockyLibrary.new()
	var air: Resource = VoxelBlockyModelEmpty.new()
	var cube: Resource = VoxelBlockyModelCube.new()
	_ok(int(library.get_model_count()) == 0, "a new library is empty")
	library.models = [air, null, cube]
	_ok(int(library.get_model_count()) == 3, "a null entry keeps its slot")
	_ok(library.get_model(2) == cube and library.get_model(1) == null, "and the models keep their indices")
	cube.resource_name = "stone"
	_ok(int(library.get_model_index_from_resource_name("stone")) == 2, "a model is found by its name, at its index")
	var mesher := VoxelMesherBlocky.new()
	mesher.library = library
	var buffer := VoxelBuffer.new()
	buffer.create(3, 3, 3)
	buffer.set_voxel(1, 1, 1, 1, VoxelBuffer.CHANNEL_TYPE)
	_ok(mesher.build_vertex_count(buffer) == 0, "an empty slot emits no geometry")
	buffer.set_voxel(2, 1, 1, 1, VoxelBuffer.CHANNEL_TYPE)
	for tint in [Color.RED, Color.GREEN]:
		cube.color = tint
		library.bake()
		var mesh: Mesh = mesher.build_mesh(buffer, [], {})
		_ok(mesh != null and every_color(mesh.surface_get_arrays(0)[Mesh.ARRAY_COLOR], tint),
			"rebaking an edited model keeps its ID and updates its vertex color")

	var next: Resource = VoxelBlockyModelCube.new()
	_ok(int(library.add_model(next)) == 3, "add_model returns the index it appends at")
	_ok(int(library.get_model_count()) == 4, "and appends there")
	var convenience: Resource = VoxelBlockyLibrary.new()
	var first := int(convenience.add_solid_model(1.0, 0.0, 0.0))
	_ok(first == 1, "this port's add_solid_model keeps 0 for air")
	_ok(convenience.get_model(0) is VoxelBlockyModelEmpty, "by putting the empty model first")
	_ok(convenience.get_model(1).color == Color(1.0, 0.0, 0.0), "and the cube keeps its color")
	var listed: Variant = library.get_materials()
	_ok(listed is Array and (listed as Array).size() >= 1, "get_materials lists the materials the models refer to")
	_ok((listed as Array)[0] == null, "the default material has a slot")

	# A blocky type holds the concrete models and attributes, which are
	# siblings of their base classes here.
	var type: Resource = VoxelBlockyType.new()
	type.base_model = VoxelBlockyModelCube.new()
	type.attributes = [VoxelBlockyAttributeDirection.new()]
	_ok(type.get_base_model() is VoxelBlockyModelCube, "a blocky type holds a concrete model")
	_ok((type.get_attributes() as Array).size() == 1, "and concrete attributes")
	type.base_model = StandardMaterial3D.new()
	_ok(type.get_base_model() is VoxelBlockyModelCube, "it refuses a resource that is no blocky model")


# --- A resource saved with every property comes back with all of them --------------
func model_round_trip() -> void:
	print("[model round trip]")
	var material := StandardMaterial3D.new()
	material.albedo_color = Color(0.9, 0.1, 0.3)
	var cube: Resource = VoxelBlockyModelCube.new()
	cube.color = Color(0.2, 0.4, 0.6, 1.0)
	cube.set_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Y, Vector2i(2, 3))
	cube.collision_mask = 5
	cube.transparency_index = 300
	cube.set("material_override_0", material)
	cube.set("collision_enabled_0", false)
	cube.set("tile_front", Vector2i(7, 1))
	var mesh_model: Resource = VoxelBlockyModelMesh.new()
	# Upstream lists a mesh model's surfaces only once it has a mesh.
	mesh_model.mesh = BoxMesh.new()
	mesh_model.set("material_override_0", material)
	mesh_model.culls_neighbors = false
	var library: Resource = VoxelBlockyLibrary.new()
	library.models = [VoxelBlockyModelEmpty.new(), cube, mesh_model]
	var path := "user://blocky_round_trip.tres"
	var err := ResourceSaver.save(library, path)
	_ok(err == OK, "the library saves (%d)" % err)
	var loaded: Resource = load(path)
	_ok(loaded != null and loaded is VoxelBlockyLibrary, "and loads back as a VoxelBlockyLibrary")
	DirAccess.remove_absolute(path)
	if loaded == null:
		return
	var models: Array = loaded.models
	_ok(models.size() == 3 and models[0] is VoxelBlockyModelEmpty and models[1] is VoxelBlockyModelCube and models[2] is VoxelBlockyModelMesh, "with its three models of the right classes")
	if models.size() != 3:
		return
	var back: Resource = models[1]
	_ok(back.color == Color(0.2, 0.4, 0.6, 1.0), "the cube keeps its color")
	_ok(back.get_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Y) == Vector2i(2, 3), "its top tile")
	_ok(back.get_tile(VoxelBlockyModelCube.SIDE_POSITIVE_Z) == Vector2i(7, 1), "and the tile of its front face")
	_ok(int(back.collision_mask) == 5, "its collision mask")
	_ok(int(back.transparency_index) == 255, "and its transparency index, clamped to a byte")
	var back_material: Material = back.get_material_override(0)
	_ok(back_material is StandardMaterial3D and back_material.albedo_color.is_equal_approx(Color(0.9, 0.1, 0.3)), "the material override of its surface")
	_ok(back.is_mesh_collision_enabled(0) == false, "and the collision switch of its surface")
	_ok(int(back.get_mesh_ortho_rotation_index()) == 0, "it starts unrotated")
	back.rotate_90(Vector3.AXIS_Y, true)
	_ok(int(back.get_mesh_ortho_rotation_index()) != 0, "and rotate_90 turns it")
	_ok(models[2].get_material_override(0) is StandardMaterial3D, "the mesh model keeps its surface material")
	_ok(models[2].culls_neighbors == false, "and its culling switch")


# --- Rays hit blocky terrain where its boxes are ------------------------------------
func raycasts() -> void:
	print("[raycasts]")
	var library: Resource = VoxelBlockyLibrary.new()
	var slab: Resource = VoxelBlockyModelCube.new()
	slab.height = 0.5
	var wall: Resource = VoxelBlockyModelCube.new()
	wall.collision_mask = 2
	library.models = [VoxelBlockyModelEmpty.new(), VoxelBlockyModelCube.new(), slab, wall]
	var terrain: Node3D = await blocky_terrain(library)
	var tool: RefCounted = terrain.get_voxel_tool()
	# A slab step, and a wall the default mask does not match.
	tool.channel = VoxelBuffer.CHANNEL_TYPE
	tool.mode = VoxelTool.MODE_SET
	tool.value = 2
	tool.do_box(Vector3i(20, 8, 20), Vector3i(27, 8, 27))
	tool.value = 3
	tool.do_box(Vector3i(4, 8, 20), Vector3i(7, 11, 23))
	await settle()

	var hit: RefCounted = tool.raycast(Vector3(8.5, 30.0, 8.5), Vector3.DOWN, 100.0)
	_ok(hit != null and hit.position == Vector3i(8, 7, 8) and hit.previous_position == Vector3i(8, 8, 8), "the terrain tool's raycast hits the ground")
	_ok(hit != null and absf(hit.distance - 22.0) < 1e-3, "where the ray meets the cube, not where it enters the voxel (%s)" % [hit.distance if hit else null])
	_ok(hit != null and hit.normal == Vector3.UP, "with the top face's normal")
	var missed: RefCounted = tool.raycast(Vector3(8.5, 30.0, 8.5), Vector3.UP, 100.0)
	_ok(missed == null, "a ray into the sky hits nothing")
	_ok(tool.raycast(Vector3(8.5, 30.0, 8.5), Vector3.DOWN, 100.0, 0) == null, "a mask of 0 matches no model")
	_ok(tool.raycast(Vector3(8.5, 30.0, 8.5), Vector3.DOWN, 100.0, 2) == null, "and the ground's mask is 1")
	_ok(tool.raycast(Vector3(8.5, 30.0, 8.5), Vector3.DOWN, 100.0, 4) == null, "which bit 2 does not match either")
	var slab_hit: RefCounted = tool.raycast(Vector3(23.5, 30.0, 23.5), Vector3.DOWN, 100.0)
	_ok(slab_hit != null and absf(slab_hit.distance - 21.5) < 1e-3, "a half-height cube is hit half a voxel up (%s)" % [slab_hit.distance if slab_hit else null])
	# The wall's model matches bit 2 only.
	_ok(tool.raycast(Vector3(12.5, 9.5, 21.5), Vector3.LEFT, 100.0, 1) == null, "a model is not hit by a mask it does not match")
	var side: RefCounted = tool.raycast(Vector3(12.5, 9.5, 21.5), Vector3.LEFT, 100.0, 2)
	_ok(side != null and side.normal == Vector3.RIGHT and absf(side.distance - 4.5) < 1e-3, "a model matched by its mask is hit on the side (%s)" % [side.normal if side else null])
	_ok(tool.raycast(Vector3(NAN, 0, 0), Vector3.DOWN, 10.0) == null, "an invalid ray is refused")

	# This port's own VoxelTerrain.raycast, in the terrain's voxel space.
	var down: PackedFloat32Array = terrain.raycast(8.5, 30.0, 8.5, 0.0, -1.0, 0.0, 100.0)
	_ok(down.size() == 4 and down[3] == 1.0 and is_equal_approx(down[1], 8.0), "VoxelTerrain.raycast reports where the ray meets the ground (%s)" % [down])
	var up: PackedFloat32Array = terrain.raycast(8.5, 30.0, 8.5, 0.0, 1.0, 0.0, 100.0)
	_ok(up.size() == 4 and up[3] == 0.0, "and a miss as zeros")
	_ok(terrain.raycast(0.0, 30.0, 0.0, 0.0, -1.0, 0.0, -1.0).is_empty(), "an invalid ray gives an empty array")
	terrain.free()


# --- Surfaces keep the material their model asks for ---------------------------------
func surface_materials() -> void:
	print("[materials]")
	var library: Resource = VoxelBlockyLibrary.new()
	var moss: Resource = VoxelBlockyModelCube.new()
	moss.color = Color(0.2, 0.8, 0.2)
	var moss_material := StandardMaterial3D.new()
	moss.set_material_override(0, moss_material)
	library.models = [VoxelBlockyModelEmpty.new(), VoxelBlockyModelCube.new(), moss]
	var listed: Array = library.get_materials()
	_ok(listed.size() == 2 and listed[0] == null and listed[1] == moss_material, "get_materials lists the default material and the override")
	var terrain: Node3D = await blocky_terrain(library)
	var blocks := 0
	var all_default := true
	var surfaces := 0
	for child in terrain.get_children():
		if child is MeshInstance3D and child.mesh != null:
			blocks += 1
			surfaces += child.mesh.get_surface_count()
			for s in child.mesh.get_surface_count():
				if child.get_surface_override_material(s) != null:
					all_default = false
	_ok(blocks > 0, "the terrain shows blocky meshes (%d blocks)" % blocks)
	_ok(surfaces == blocks and all_default, "a model without a material makes one surface with the terrain's material")
	# Place the mossy model: its faces take its own material and color.
	var tool: RefCounted = terrain.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_TYPE
	tool.mode = VoxelTool.MODE_SET
	tool.value = 2
	tool.do_box(Vector3i(20, 8, 20), Vector3i(20, 10, 20))
	await settle()
	var moss_surfaces := 0
	var moss_vertices_green := false
	for child in terrain.get_children():
		if child is MeshInstance3D and child.mesh != null:
			for s in child.mesh.get_surface_count():
				if child.get_surface_override_material(s) == moss_material:
					moss_surfaces += 1
					var colors: PackedColorArray = child.mesh.surface_get_arrays(s)[Mesh.ARRAY_COLOR]
					for c in colors:
						if c.g > 0.7 and c.r < 0.3:
							moss_vertices_green = true
	_ok(moss_surfaces >= 1, "the surfaces of a model with a material get it (%d)" % moss_surfaces)
	_ok(moss_vertices_green, "and its color reaches its vertices")
	terrain.free()


# --- Fluid surfaces ---------------------------------------------------------------
func fluid_surfaces() -> void:
	print("[fluid surfaces]")
	var water := VoxelBlockyFluid.new()
	var water_material := StandardMaterial3D.new()
	water.material = water_material
	var low := VoxelBlockyModelFluid.new()
	low.fluid = water
	low.level = 2
	low.transparency_index = 1
	low.color = Color8(64, 128, 255)
	var full := VoxelBlockyModelFluid.new()
	full.fluid = water
	full.level = 8
	full.transparency_index = 1
	var library := VoxelBlockyLibrary.new()
	library.models = [VoxelBlockyModelEmpty.new(), low, full]
	var mesher := VoxelMesherBlocky.new()
	mesher.library = library
	mesher.set_occlusion_enabled(false)
	_ok(not mesher.get_bake_occlusion() and not mesher.is_baking_occlusion(),
		"both legacy occlusion getters follow the canonical setting")
	var buffer := VoxelBuffer.new()
	buffer.create(1, 3, 3)
	_ok(mesher.build_vertex_count(buffer) == 0 and mesher.build_mesh(buffer, [], {}) == null,
		"a buffer smaller than the blocky padding has no surface")
	buffer.create(3, 3, 3)
	var channel := VoxelBuffer.CHANNEL_TYPE
	buffer.set_voxel(1, 1, 1, 1, channel)
	buffer.set_voxel(2, 0, 1, 1, channel)
	buffer.set_voxel(2, 1, 1, 0, channel)
	var mesh: Mesh = mesher.build_mesh(buffer, [], {})
	_ok(mesh != null and mesh.get_surface_count() == 1, "fluid levels bake into one rendered surface")
	if mesh == null or mesh.get_surface_count() == 0:
		return
	var surface := mesh.surface_get_arrays(0)
	var vertices: PackedVector3Array = surface[Mesh.ARRAY_VERTEX]
	var normals: PackedVector3Array = surface[Mesh.ARRAY_NORMAL]
	var uvs: PackedVector2Array = surface[Mesh.ARRAY_TEX_UV]
	var colors: PackedColorArray = surface[Mesh.ARRAY_COLOR]
	var top_heights: Array[float] = []
	var diagonal_flow := true
	for index in vertices.size():
		if normals[index].y > 0.999:
			top_heights.append(vertices[index].y)
			diagonal_flow = diagonal_flow and uvs[index].is_equal_approx(Vector2(1, 7))
	top_heights.sort()
	_ok(
		vertices.size() == 16 and top_heights == [0.28125, 0.9375, 0.9375, 0.9375] and diagonal_flow,
		"padding shapes the exposed water quad and gives it diagonal flow (%s)" % [top_heights]
	)
	_ok(
		mesh.surface_get_material(0) == water_material and every_color(colors, low.color),
		"the surface carries the fluid's shared material and the voxel's color"
	)

	var override := StandardMaterial3D.new()
	var overridden := mesher.build_mesh(buffer, [override], {})
	_ok(overridden != null and overridden.surface_get_material(0) == override,
		"an explicit material wins over the baked fluid material")
	buffer.set_voxel(0, 0, 1, 1, channel)
	buffer.set_voxel(0, 1, 1, 0, channel)
	mesh = mesher.build_mesh(buffer, [], {})
	_ok(mesh != null and is_equal_approx(mesh.get_aabb().size.y, 0.28125), "an isolated voxel follows its level")
	water.dip_when_flowing_down = true
	var replacement := StandardMaterial3D.new()
	water.material = replacement
	mesh = mesher.build_mesh(buffer, [], {})
	_ok(
		mesh != null and is_equal_approx(mesh.get_aabb().size.y, 0.0625)
		and mesh.surface_get_material(0) == replacement,
		"changing the fluid rebakes its material and dips unsupported low water"
	)
	buffer.set_voxel(2, 1, 2, 1, channel)
	mesh = mesher.build_mesh(buffer, [], {})
	_ok(
		mesh != null and mesh.get_aabb().size.y == 1.0
		and mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX].size() == 20,
		"same fluid in the block above fills the column and hides the top"
	)

	var rock := VoxelBlockyModelCube.new()
	rock.set_material_override(0, replacement)
	library.models = [VoxelBlockyModelEmpty.new(), low, full, rock]
	buffer.create(5, 3, 3)
	buffer.set_voxel(1, 1, 1, 1, channel)
	buffer.set_voxel(3, 3, 1, 1, channel)
	mesh = mesher.build_mesh(buffer, [], {})
	_ok(
		mesh != null and mesh.get_surface_count() == 1
		and mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX].size() == 48
		and mesh.surface_get_arrays(0)[Mesh.ARRAY_TANGENT].size() == 48 * 4,
		"fluid and cube vertices can share a material's tangent array"
	)

	var deep_type := VoxelBlockyType.new()
	deep_type.unique_name = &"deep_water"
	deep_type.base_model = full
	var shallow_type := VoxelBlockyType.new()
	shallow_type.unique_name = &"shallow_water"
	shallow_type.base_model = low
	var typed_library := VoxelBlockyTypeLibrary.new()
	typed_library.types = [deep_type, shallow_type]
	mesher.library = typed_library
	buffer.create(3, 3, 3)
	buffer.set_voxel(typed_library.get_model_index_default("deep_water"), 1, 1, 1, channel)
	mesh = mesher.build_mesh(buffer, [], {})
	_ok(
		mesh != null and is_equal_approx(mesh.get_aabb().size.y, 0.9375)
		and mesh.surface_get_material(0) == replacement,
		"the type library bakes the same fluid levels and shared material"
	)


# --- Shadow occluders and the tint ------------------------------------------------
## Whether every color of `colors` is `wanted`.
func every_color(colors: PackedColorArray, wanted: Color) -> bool:
	for c in colors:
		if not c.is_equal_approx(wanted):
			return false
	return true


## The shadow occluder of each block of `terrain` that has one: how many
## vertices its mesh has and how it casts, by the name of its block.
func occluders_of(terrain: Node3D) -> Dictionary:
	var found: Dictionary = {}
	for block in terrain.get_children():
		if not block is MeshInstance3D:
			continue
		for child in block.get_children():
			if child.name == "shadow_occluder":
				var count: int = child.mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX].size()
				found[block.name] = [count, child.cast_shadow]
	return found


func shadow_occluders_and_tint() -> void:
	print("[shadow occluders]")
	var library: Resource = VoxelBlockyLibrary.new()
	library.models = [VoxelBlockyModelEmpty.new(), VoxelBlockyModelCube.new()]
	library.bake()
	var mesher: Resource = VoxelMesherBlocky.new()
	mesher.library = library
	_ok(not mesher.shadow_occluder_positive_y, "no side gets an occluder by default, as upstream")
	for side in 6:
		mesher.set_shadow_occluder_side(side, true)
	_ok(
		mesher.get_shadow_occluder_side(0) and mesher.shadow_occluder_positive_x
		and mesher.shadow_occluder_negative_y and mesher.shadow_occluder_positive_y
		and mesher.shadow_occluder_negative_z and mesher.shadow_occluder_positive_z,
		"the six sides read back from the mesher"
	)
	mesher.set_shadow_occluder_side(VoxelMesherBlocky.SIDE_NEGATIVE_Z, false)
	_ok(not mesher.shadow_occluder_negative_z and mesher.shadow_occluder_positive_z, "and one of them alone turns off")
	mesher.set_shadow_occluder_side(VoxelMesherBlocky.SIDE_NEGATIVE_Z, true)

	# A ground flat at y = 24: each block of its surface has the ground under
	# it whole, and air over the rest of its sides.
	var terrain: Node3D = VoxelTerrain.new()
	terrain.mesher = mesher
	terrain.generator = flat_terrain(24.0)
	var viewer: Node3D = VoxelViewer.new()
	viewer.view_distance = 32
	terrain.add_child(viewer)
	add_child(terrain)
	await settle()
	var occluders: Dictionary = occluders_of(terrain)
	var surface_blocks := 0
	var one_quad := true
	for child in terrain.get_children():
		if child is MeshInstance3D and child.name.begins_with("mesh_lod0_") and int(child.name.split("_")[3]) == 1:
			surface_blocks += 1
	one_quad = not occluders.is_empty()
	for block in occluders:
		if occluders[block][0] != 4:
			one_quad = false
	_ok(
		surface_blocks == occluders.size() and one_quad,
		"every block of the surface has one occluder under it (%d of %d blocks)" % [occluders.size(), surface_blocks]
	)

	# A room in the block under the origin: its block shows walls again, and
	# the ground is whole over every one of its sides.
	var tool: RefCounted = terrain.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_TYPE
	tool.mode = VoxelTool.MODE_REMOVE
	tool.do_box(Vector3i(4, 2, 4), Vector3i(11, 9, 11))
	await settle()
	occluders = occluders_of(terrain)
	var buried: Node3D = terrain.get_node_or_null("mesh_lod0_0_0_0")
	_ok(
		occluders.has("mesh_lod0_0_0_0") and int(occluders["mesh_lod0_0_0_0"][0]) == 24,
		"a room dug in a block gives it an occluder over each of its six sides (%s)" % [occluders.get("mesh_lod0_0_0_0", [])]
	)
	if buried != null:
		var quad: Node3D = buried.get_node_or_null("shadow_occluder")
		var vertices: PackedVector3Array = quad.mesh.surface_get_arrays(0)[Mesh.ARRAY_VERTEX]
		var on_the_sides := true
		for v in vertices:
			on_the_sides = on_the_sides and (v.x == 0.0 or v.x == 16.0 or v.y == 0.0 or v.y == 16.0 or v.z == 0.0 or v.z == 16.0)
			on_the_sides = on_the_sides and v.x >= 0.0 and v.x <= 16.0 and v.y >= 0.0 and v.y <= 16.0 and v.z >= 0.0 and v.z <= 16.0
		_ok(
			quad.mesh.surface_get_arrays(0)[Mesh.ARRAY_INDEX].size() == 36 and on_the_sides,
			"six quads over the sides of the block's interior"
		)
		_ok(
			quad.cast_shadow == GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY
			and quad.gi_mode == GeometryInstance3D.GI_MODE_DISABLED
			and quad.position == Vector3.ZERO and quad.layers == 1 and quad.visible,
			"the occluder casts shadows and shows nothing else, at the block's origin on its layer"
		)
	terrain.debug_draw_shadow_occluders = true
	var drawn := not occluders.is_empty()
	for block in occluders:
		drawn = drawn and occluders_of(terrain)[block][1] == GeometryInstance3D.SHADOW_CASTING_SETTING_ON
	_ok(
		drawn and terrain.debug_get_draw_shadow_occluders(),
		"debug_draw_shadow_occluders makes every occluder a plain mesh (%d blocks)" % occluders.size()
	)
	terrain.debug_draw_shadow_occluders = false
	_ok(
		occluders_of(terrain)["mesh_lod0_0_0_0"][1] == GeometryInstance3D.SHADOW_CASTING_SETTING_SHADOWS_ONLY,
		"and off again, it casts shadows only"
	)

	# The room breaks through the +X side of the block: the ground no longer
	# covers that side, and the occluder follows the edit.
	tool.do_box(Vector3i(4, 2, 4), Vector3i(15, 9, 11))
	await settle()
	occluders = occluders_of(terrain)
	_ok(
		int(occluders["mesh_lod0_0_0_0"][0]) == 20,
		"a side the room breaks through loses its quad (%s)" % [occluders["mesh_lod0_0_0_0"]]
	)
	terrain.free()

	print("[tint]")
	var tint: Resource = VoxelMesherBlocky.new()
	tint.library = library
	_ok(tint.tint_mode == VoxelMesherBlocky.TINT_NONE, "a mesher tints nothing by default")
	tint.tint_mode = VoxelMesherBlocky.TINT_RAW_COLOR
	_ok(tint.get_tint_mode() == VoxelMesherBlocky.TINT_RAW_COLOR, "and takes the raw color mode")
	var buffer := VoxelBuffer.new()
	buffer.create(18, 18, 18)
	buffer.set_channel_depth(VoxelBuffer.CHANNEL_COLOR, VoxelBuffer.DEPTH_32_BIT)
	buffer.set_voxel(1, 9, 9, 9, VoxelBuffer.CHANNEL_TYPE)
	buffer.set_voxel(0x804020ff, 9, 9, 9, VoxelBuffer.CHANNEL_COLOR)
	var mesh: Mesh = tint.build_mesh(buffer, [], {})
	var colors: PackedColorArray = mesh.surface_get_arrays(0)[Mesh.ARRAY_COLOR]
	_ok(
		colors.size() == 24 and every_color(colors, Color8(128, 64, 32, 255)),
		"the color channel multiplies the model's color into every vertex (%s)" % [colors[0]]
	)
	var plain: Resource = VoxelMesherBlocky.new()
	plain.library = library
	var untinted: PackedColorArray = plain.build_mesh(buffer, [], {}).surface_get_arrays(0)[Mesh.ARRAY_COLOR]
	_ok(
		untinted.size() == 24 and every_color(untinted, Color.WHITE),
		"and without the tint the vertices keep the model's white (%s)" % [untinted[0]]
	)
	buffer.set_channel_depth(VoxelBuffer.CHANNEL_COLOR, VoxelBuffer.DEPTH_16_BIT)
	buffer.set_voxel(1, 9, 9, 9, VoxelBuffer.CHANNEL_TYPE)
	buffer.set_voxel(0xf840, 9, 9, 9, VoxelBuffer.CHANNEL_COLOR)
	colors = tint.build_mesh(buffer, [], {}).surface_get_arrays(0)[Mesh.ARRAY_COLOR]
	_ok(
		colors.size() == 24 and every_color(colors, Color8(255, 136, 68, 0)),
		"a 16-bit color channel holds four components of four bits (%s)" % [colors[0]]
	)


# --- The box mover slides against the same boxes ------------------------------------
func box_mover() -> void:
	print("[box mover]")
	var library: Resource = VoxelBlockyLibrary.new()
	library.models = [VoxelBlockyModelEmpty.new(), VoxelBlockyModelCube.new()]
	var terrain: Node3D = await blocky_terrain(library)
	var tool: RefCounted = terrain.get_voxel_tool()
	tool.channel = VoxelBuffer.CHANNEL_TYPE
	tool.mode = VoxelTool.MODE_SET
	tool.value = 1
	# A step one voxel high to the +X+Z side, and a wall three high in the flat part.
	tool.do_box(Vector3i(12, 8, 12), Vector3i(31, 8, 31))
	tool.do_box(Vector3i(4, 8, 20), Vector3i(6, 11, 23))
	await settle()

	_ok(VoxelBoxMover.new() is RefCounted, "the box mover is a RefCounted, as upstream")
	var mover: RefCounted = VoxelBoxMover.new()
	_ok(int(mover.get_collision_mask()) == -1, "it collides with every mask by default")
	_ok(is_equal_approx(mover.get_max_step_height(), 0.5) and not mover.is_step_climbing_enabled(), "climbs 0.5 when asked, and is not asked by default")
	var character := AABB(Vector3.ZERO, Vector3(1.0, 2.0, 1.0))
	var landed: Vector3 = mover.get_motion(Vector3(8.0, 8.3, 8.0), Vector3(0.0, -1.0, 0.0), character, terrain)
	_ok(absf(landed.y - (-0.299)) < 1e-3, "falling stops a hair above the ground (%s)" % landed)
	_ok(not mover.has_stepped_up(), "without climbing")
	var free: Vector3 = mover.get_motion(Vector3(8.0, 20.0, 8.0), Vector3(0.4, 0.0, 0.2), character, terrain)
	_ok(free == Vector3(0.4, 0.0, 0.2), "a move in the air is returned unchanged")
	var wall: Vector3 = mover.get_motion(Vector3(2.5, 8.001, 21.0), Vector3(1.0, 0.0, 0.0), character, terrain)
	_ok(absf(wall.x - (0.5 - 0.001)) < 1e-3, "a wall stops the box a hair short (%s)" % wall)
	_ok(mover.intersects(AABB(Vector3(8.0, 7.5, 8.0), Vector3(1.0, 1.0, 1.0)), terrain), "a box sunk into the ground intersects it")
	_ok(not mover.intersects(AABB(Vector3(8.0, 8.0, 8.0), Vector3(1.0, 1.0, 1.0)), terrain), "one resting on it does not")
	# The box reaches from x=10.5 to 11.5: a move of 1 runs half a voxel into the step.
	var stepped: Vector3 = mover.get_motion(Vector3(10.5, 8.001, 13.0), Vector3(1.0, 0.0, 0.0), character, terrain)
	_ok(absf(stepped.x - (0.5 - 0.001)) < 1e-3 and not mover.has_stepped_up(), "a step is a wall while climbing is off (%s)" % stepped)
	mover.set_step_climbing_enabled(true)
	mover.set_max_step_height(1.0)
	stepped = mover.get_motion(Vector3(10.5, 8.001, 13.0), Vector3(1.0, 0.0, 0.0), character, terrain)
	_ok(stepped.x > 0.6 and absf(stepped.y - 1.0) < 1e-2 and mover.has_stepped_up(), "with it on, the box mounts the step (%s)" % stepped)
	mover.set_collision_mask(0)
	_ok(mover.get_motion(Vector3(8.0, 8.3, 8.0), Vector3(0.0, -1.0, 0.0), character, terrain) == Vector3(0.0, -1.0, 0.0), "a mask no model matches lets the box through")
	mover.set_collision_mask(-1)
	_ok(mover.get_motion(Vector3(8.0, 8.3, 8.0), Vector3(0.0, -1.0, 0.0), character, null) == Vector3.ZERO, "without a terrain nothing moves")
	terrain.free()
