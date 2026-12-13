extends Node3D
## A resident voxel object. Attach to a unit-scale node and call build_from_mesh
## once. The mesh origin is preserved, including for off-centre geometry.
const MeshStamp = preload("res://addons/rivenfjord/mesh_stamp.gd")
const CHANNEL := VoxelBuffer.CHANNEL_COLOR
const PADDING := Vector3i.ONE
const TILE := 24

var _buffer: VoxelBuffer
var _mesher := VoxelMesherCubes.new()
var _body: StaticBody3D
var _visuals: Dictionary[Vector3i, MeshInstance3D] = {}
var _colliders: Dictionary[Vector3i, CollisionShape3D] = {}
var _changes: Dictionary[Vector3i, int] = {}
var _size: Vector3i
var _offset: Vector3i
var _anchor: Vector3
var _pitch: float
var _repair: int


## Bake a closed static model in its local coordinates. Tint is opaque.
## The source mesh stays untouched and the caller controls its visibility.
func build_from_mesh(mesh: Mesh, pitch: float, tint: Color, saved: Dictionary = {}, layer: int = 1) -> bool:
	if _body or layer < 0 or layer > 0xffffffff:
		return false
	var cells := MeshStamp.occupied_cells(mesh, pitch)
	if cells.is_empty():
		return false
	var bounds := mesh.get_aabb()
	var start := Vector3i((bounds.position / pitch).floor())
	var size := Vector3i((bounds.end / pitch).ceil()) - start
	var padded := size + 2 * PADDING
	var buffer := VoxelBuffer.new()
	buffer.create(padded.x, padded.y, padded.z)
	for p in cells:
		buffer.set_voxel_v(1, p - start + PADDING, CHANNEL)
	var palette := VoxelColorPalette.new()
	palette.set_color(0, Color.TRANSPARENT)
	palette.set_color(1, Color(tint, 1.0))
	_install_grid(buffer, size, -start, Vector3.ZERO, pitch, palette, 1, saved, layer)
	return true


## Shared by mesh imports and procedurally authored, multi-colour objects.
func _install_grid(buffer: VoxelBuffer, size: Vector3i, offset: Vector3i, anchor: Vector3,
		pitch: float, palette: VoxelColorPalette, repair: int, saved: Dictionary, layer: int) -> void:
	_buffer = buffer
	_size = size
	_offset = offset
	_anchor = anchor
	_pitch = pitch
	_repair = repair
	_mesher.palette = palette
	_mesher.color_mode = VoxelMesherCubes.COLOR_MESHER_PALETTE
	var paint := StandardMaterial3D.new()
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	paint.roughness = 0.94
	_mesher.opaque_material = paint
	# A procedural owner may reload its grid on the same node. Retire
	# all old tiles, even when the replacement has a different extent.
	if _body:
		_body.free()
		_visuals.clear()
		_colliders.clear()
	_changes.clear()
	_body = StaticBody3D.new()
	_body.name = "VoxelCollision"
	_body.collision_layer = layer
	_body.position = anchor - Vector3(offset) * pitch
	add_child(_body)
	var cells = saved.get("cells", [])
	if cells is Array:
		for entry in cells:
			if not _valid_entry(entry):
				continue
			var p := Vector3i(int(entry[0]), int(entry[1]), int(entry[2]))
			var id := int(entry[3])
			if p == p.clamp(Vector3i.ZERO, size - Vector3i.ONE) and id in [0, repair]:
				_buffer.set_voxel_v(id, p + PADDING, CHANNEL)
				_changes[p] = id
	_rebuild(Vector3i.ZERO, size)


func _valid_entry(entry: Variant) -> bool:
	if not entry is Array or entry.size() != 4:
		return false
	for v in entry:
		if not (v is int or v is float) or not is_finite(v) or v < 0 or v > 65535 or v != int(v):
			return false
	return true


func snapshot() -> Dictionary:
	var cells := []
	for p in _changes:
		cells.append([p.x, p.y, p.z, _changes[p]])
	return {"cells": cells}


## Both the hit point and normal are in world space. Radius is in metres.
func sculpt(world_hit: Vector3, normal: Vector3, radius: float, add: bool) -> bool:
	if not _body or not is_inside_tree() or not world_hit.is_finite() or not normal.is_finite():
		return false
	if not is_finite(radius) or radius <= 0.0 or not normal.is_normalized():
		return false
	var basis_world := global_transform.basis
	if not basis_world.is_equal_approx(basis_world.orthonormalized()):
		return false
	var outward := (basis_world.transposed() * normal) * (0.5 if add else -0.5)
	var center := (to_local(world_hit) - _anchor) / _pitch + Vector3(_offset) + outward
	var reach := maxf(radius / _pitch, 0.9)
	var color := _repair if add else 0
	var changes := _buffer.edit_color_sphere(center, reach, color, PADDING.x)
	if changes.is_empty():
		return false
	for cell in changes:
		_changes[Vector3i(cell)] = color
	var start := Vector3i((center - Vector3.ONE * reach).floor().max(Vector3.ZERO))
	var end := Vector3i((center + Vector3.ONE * reach).ceil().min(Vector3(_size)))
	_rebuild(start, end)
	return true


## Only a tile touching the changed cells or their negative neighbor can
## own a modified face. The original, padded color grid is authoritative.
func _rebuild(start: Vector3i, end: Vector3i) -> void:
	var first := (start - Vector3i.ONE).max(Vector3i.ZERO) / TILE
	var last := (end - Vector3i.ONE) / TILE
	for z in range(first.z, last.z + 1):
		for x in range(first.x, last.x + 1):
			for y in range(first.y, last.y + 1):
				_tile(Vector3i(x, y, z) * TILE)


func _tile(origin: Vector3i) -> void:
	var padded := (_size - origin).min(Vector3i.ONE * TILE) + 2 * PADDING
	var voxels := VoxelBuffer.new()
	voxels.create(padded.x, padded.y, padded.z)
	voxels.copy_channel_from_area(_buffer, origin, origin + padded, Vector3i.ZERO, CHANNEL)
	# The cubes mesher compares both padding faces. At an internal seam the
	# lower tile emits the face, so mirror the upper tile's first row to
	# avoid drawing the same triangles twice.
	for axis in 3:
		if origin[axis] > 0:
			var begin := origin
			begin[axis] += 1
			var limit := origin + padded
			limit[axis] = begin[axis] + 1
			voxels.copy_channel_from_area(_buffer, begin, limit, Vector3i.ZERO, CHANNEL)
	var geometry := _mesher.build_mesh(voxels, [], {})
	if not geometry or geometry.get_surface_count() == 0:
		if origin in _visuals:
			_visuals[origin].mesh = null
			_colliders[origin].shape = null
		return
	if origin not in _visuals:
		var mesh := MeshInstance3D.new()
		mesh.scale = Vector3.ONE * _pitch
		mesh.position = Vector3(origin) * _pitch
		var collider := CollisionShape3D.new()
		collider.position = mesh.position
		_body.add_child(mesh)
		_body.add_child(collider)
		_visuals[origin] = mesh
		_colliders[origin] = collider
	_visuals[origin].mesh = geometry
	var shape := ConcavePolygonShape3D.new()
	shape.set_faces(Transform3D.IDENTITY.scaled(Vector3.ONE * _pitch) * geometry.get_faces())
	_colliders[origin].shape = shape
