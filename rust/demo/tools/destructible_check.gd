extends SceneTree
## Verify the portable addon in an otherwise empty physics world.
const Destructible = preload("res://addons/rivenfjord/destructible.gd")
const PITCH := 0.25
const LAYER := 4
const RADIUS := 0.8


func _initialize() -> void:
	_run.call_deferred()


func _panel() -> ArrayMesh:
	var box := BoxMesh.new()
	box.size = Vector3(4, 3, 0.5)
	var arrays := box.get_mesh_arrays()
	var indices: PackedInt32Array = arrays[Mesh.ARRAY_INDEX]
	var split := indices.size() >> 1
	var panel := ArrayMesh.new()
	arrays[Mesh.ARRAY_INDEX] = indices.slice(0, split)
	panel.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var triangles := []
	triangles.resize(Mesh.ARRAY_MAX)
	triangles[Mesh.ARRAY_VERTEX] = box.get_faces().slice(split)
	panel.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, triangles)
	return panel


func _spawn() -> Destructible:
	var wall := Destructible.new()
	wall.position = Vector3(7, 3, -5)
	wall.rotation = Vector3(0.2, 0.9, 0)
	root.add_child(wall)
	return wall


func _sync() -> void:
	for i in 3:
		await physics_frame


func _ray(wall: Node3D, x := 0.125) -> Dictionary:
	var query := PhysicsRayQueryParameters3D.create(
			wall.to_global(Vector3(x, 0.125, 2)), wall.to_global(Vector3(x, 0.125, -2)), LAYER)
	return wall.get_world_3d().direct_space_state.intersect_ray(query)


func _check() -> String:
	var huge := BoxMesh.new()
	huge.size = Vector3(100, 1, 1)
	for invalid in [null, huge]:
		var probe := _spawn()
		var accepted := probe.build_from_mesh(invalid, PITCH, Color.WHITE)
		probe.free()
		if accepted:
			return "Accepted invalid mesh %s" % invalid

	var panel := _panel()
	var wall := _spawn()
	if not wall.build_from_mesh(panel, PITCH, Color.WHITE, {}, LAYER):
		return "Could not build the two-surface panel"
	if wall.build_from_mesh(panel, PITCH, Color.WHITE):
		return "An existing object accepted a second grid"
	await _sync()
	var hit := _ray(wall)
	if hit.is_empty():
		return "Missing initial collision"
	if wall.sculpt(hit.position, hit.normal, -1.0, false) or not wall.snapshot().cells.is_empty():
		return "Invalid radius changed the object"
	if not wall.sculpt(hit.position, hit.normal, RADIUS, false):
		return "Cut changed no cells"
	await _sync()
	if not _ray(wall).is_empty() or _ray(wall, 1.375).is_empty():
		return "Expected a hole with solid wall beside it"
	var saved: Dictionary = JSON.parse_string(JSON.stringify(wall.snapshot()))
	if saved.get("cells", []).is_empty():
		return "Missing cut in snapshot"
	wall.free()
	wall = _spawn()
	if not wall.build_from_mesh(panel, PITCH, Color.WHITE, saved, LAYER):
		return "Could not restore the panel"
	await _sync()
	if not _ray(wall).is_empty() or _ray(wall, 1.375).is_empty():
		return "Panel collision changed after JSON round trip"
	if not wall.sculpt(hit.position, -hit.normal, RADIUS, true):
		return "Repair changed no cells"
	await _sync()
	if _ray(wall).is_empty():
		return "Missing collision after repair"
	return ""


func _run() -> void:
	var failure := await _check()
	if not failure.is_empty():
		push_error(failure)
		quit(1)
		return
	print("DESTRUCTIBLE PASS")
	quit(0)
