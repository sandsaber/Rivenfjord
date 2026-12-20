extends Node3D
## Presentation observes confirmed changes only. No physics objects, timers
## affecting support, or references to a staged generation.
const Effects = preload("res://addons/rivenfjord/fracture_effects.gd")
const Section = preload("section.gdshader")
const MAX_EMITTERS := 24

signal sound(point: Vector3, material: int, strength: float, landing: bool)
var warnings := {}
var breaks := 0
var contacts := 0
var _recent := []


static func overlay() -> ShaderMaterial:
	var mat := ShaderMaterial.new()
	mat.shader = Section
	return mat


func forget(id: String) -> void:
	if not warnings.has(id):
		return
	var current: Dictionary = warnings[id]
	for tile in current.tiles:
		if is_instance_valid(tile) and tile.material_overlay == current.material:
			tile.material_overlay = null
	warnings.erase(id)


func clear() -> void:
	for id: String in warnings.keys():
		forget(id)
	_recent.clear()
	for child in get_children():
		child.queue_free()


func sync(district) -> void:
	for id: String in warnings.keys():
		if not district._overloads.has(id):
			forget(id)
	for id: String in district._overloads:
		var actor = district.actor(id)
		var stress: Dictionary = district._ratios[id]
		if warnings.has(id) and warnings[id].revision == stress.revision and warnings[id].row == stress.row:
			continue
		forget(id)
		var mat := overlay()
		var dir: Vector3 = stress.direction
		var axis := Vector2(dir.x, dir.z).normalized()
		mat.set_shader_parameter("centre", stress.center)
		mat.set_shader_parameter("axis", Vector2.RIGHT if axis.is_zero_approx() else axis)
		mat.set_shader_parameter("phase", float(actor.pattern_seed % 997) / 997.0)
		var tiles := []
		for pair: Array in actor._tiles._tiles.values():
			var mesh: MeshInstance3D = pair[0]
			var box := mesh.get_aabb()
			if mesh.material_overlay or box.end.y < stress.center.y - 1.0 or box.position.y > stress.center.y + 1.0:
				continue
			mesh.material_overlay = mat
			tiles.append(mesh)
		warnings[id] = {"material": mat, "tiles": tiles, "row": stress.row, "revision": stress.revision}
		progress(id, district._overloads[id].strain)


func progress(id: String, strain: float) -> void:
	if warnings.has(id):
		warnings[id].material.set_shader_parameter("strain", clampf(strain, 0.0, 1.0))


func release(actor, stress: Dictionary) -> void:
	breaks += 1
	var dir: Vector3 = actor.global_basis * stress.direction
	if dir.is_zero_approx():
		dir = actor.global_basis.x
	var box: AABB = actor.source_mesh.get_aabb()
	var local_axis: Vector3 = actor.global_basis.inverse() * dir
	# Vent at the open edge of the notch. Its centroid can be several
	# metres inside an opaque pier, well below the exposed upper lip.
	var edge = box.intersects_ray(stress.center + local_axis * box.size.length(), -local_axis)
	var at: Vector3 = actor.to_global(stress.center if edge == null else edge)
	# Scale by the gravitational work through one cell of settlement.
	var strength := clampf(sqrt(stress.above_kg * 9.81 * actor.pitch / 2.0e6), .20, 1.)
	var radius := clampf(minf(box.size.length() * .15, maxf(box.size.x, box.size.z) * .5), .55, 2.8)
	_emit(at + Vector3.UP * actor.pitch, dir, actor.substrate(), radius, strength, false)


func landing(at: Vector3, normal: Vector3, material: int, energy: float) -> void:
	var now := Engine.get_physics_frames()
	while not _recent.is_empty() and now - _recent.front().tick > 8:
		_recent.pop_front()
	for entry in _recent:
		if at.distance_squared_to(entry.point) < 25.0:
			return
	_recent.append({"tick": now, "point": at})
	contacts += 1
	var strength := clampf(sqrt(energy / 4.0e6), .15, 1.)
	_emit(at, normal, material, .45 + 2.0 * strength, strength, true)


func _emit(at: Vector3, axis: Vector3, id: int, radius: float, strength: float, landing_hit: bool) -> void:
	sound.emit(at, id, strength, landing_hit)
	if get_child_count() + 2 > MAX_EMITTERS:
		return
	var count := roundi(9.0 + strength * 24.0)
	Effects.burst(self, at, id, radius, count, true, axis, strength)
	Effects.burst(self, at, id, radius, count, false, axis, strength)
