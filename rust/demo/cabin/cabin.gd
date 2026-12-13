extends Node3D
## A small, fully resident voxel building. The Rust cubes mesher consumes
## one empty cell of padding on all six sides and returns grid-space geometry.
const Lodge = preload("res://cabin/lodge.gd")
const CHANNEL := VoxelBuffer.CHANNEL_COLOR
const SIZE := Vector3i(72, 60, 66)
const GROUND := Vector3(0, 12, 0)
const OFFSET := Vector3i(36, 5, 33)
const PADDING := Vector3i.ONE
const TILE := 24

var _buffer: VoxelBuffer
var _mesher := VoxelMesherCubes.new()
var _body := StaticBody3D.new()
var _visuals: Dictionary[Vector3i, MeshInstance3D] = {}
var _colliders: Dictionary[Vector3i, CollisionShape3D] = {}
var _changes: Dictionary[Vector3i, int] = {}


func setup(saved: Dictionary) -> void:
	_buffer = VoxelBuffer.new()
	var padded_size := SIZE + 2 * PADDING
	_buffer.create(padded_size.x, padded_size.y, padded_size.z)
	Lodge.new().build(_buffer, OFFSET + PADDING)
	if not _body.get_parent():
		_setup_body()
	_changes.clear()
	for entry in saved.get("cells", []):
		if entry is Array and entry.size() == 4:
			var p := Vector3i(int(entry[0]), int(entry[1]), int(entry[2]))
			var id := int(entry[3])
			if p == p.clamp(Vector3i.ZERO, SIZE - Vector3i.ONE) and id in [0, Lodge.TIMBER]:
				_set_cell(p, id)
	_rebuild(Vector3i.ZERO, SIZE)


func _setup_body() -> void:
	_mesher.palette = Lodge.palette()
	_mesher.color_mode = VoxelMesherCubes.COLOR_MESHER_PALETTE
	var paint := StandardMaterial3D.new()
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	paint.roughness = 0.94
	_mesher.opaque_material = paint

	# Sub-opaque palette entries get their own surface. Draw those panes
	# solid, with a warm glow, so all of them share one additional draw call.
	var pane := StandardMaterial3D.new()
	pane.albedo_color = Color("ffc362")
	pane.emission_enabled = true
	pane.emission = Color("ffac38")
	pane.emission_energy_multiplier = 1.15
	_mesher.transparent_material = pane

	_body.name = "CabinWalls"
	_body.collision_layer = 2
	_body.position = GROUND - Vector3(OFFSET) * Lodge.PITCH
	add_child(_body)


func snapshot() -> Dictionary:
	# Store only edited cells, independent of generator or rendering state.
	var cells := []
	for p in _changes:
		cells.append([p.x, p.y, p.z, _changes[p]])
	return {"cells": cells}


func sculpt(world_hit: Vector3, normal: Vector3, radius: float, add: bool) -> bool:
	var outward := normal * (0.5 if add else -0.5)
	var center := (to_local(world_hit) - GROUND) / Lodge.PITCH + Vector3(OFFSET) + outward
	var reach := maxf(radius / Lodge.PITCH, 0.9)
	var start := Vector3i((center - Vector3.ONE * reach).floor()).max(Vector3i.ZERO)
	var end := Vector3i((center + Vector3.ONE * reach).ceil()).min(SIZE)
	var changed := false
	for z in range(start.z, end.z):
		for x in range(start.x, end.x):
			for y in range(start.y, end.y):
				var p := Vector3i(x, y, z)
				if (Vector3(p) + Vector3.ONE * 0.5).distance_squared_to(center) > reach * reach:
					continue
				var previous := _buffer.get_voxel_v(p + PADDING, CHANNEL)
				if (previous == 0) == add:
					_set_cell(p, Lodge.TIMBER if add else 0)
					changed = true
	if changed:
		_rebuild(start, end)
	return changed


func _set_cell(p: Vector3i, id: int) -> void:
	_buffer.set_voxel_v(id, p + PADDING, CHANNEL)
	_changes[p] = id


## Only a tile touching the changed cells or their negative neighbor can
## own a modified face. The original, padded color grid is authoritative.
func _rebuild(start: Vector3i, end: Vector3i) -> void:
	var first := (start-Vector3i.ONE).max(Vector3i.ZERO) / TILE
	var last := (end-Vector3i.ONE) / TILE
	for z in range(first.z, last.z+1):
		for x in range(first.x, last.x+1):
			for y in range(first.y, last.y+1):
				_tile(Vector3i(x,y,z) * TILE)


func _tile(origin: Vector3i) -> void:
	var padded := (SIZE-origin).min(Vector3i.ONE*TILE) + 2 * PADDING
	var voxels := VoxelBuffer.new()
	voxels.create(padded.x,padded.y,padded.z)
	voxels.copy_channel_from_area(_buffer,origin,origin+padded,Vector3i.ZERO,CHANNEL)
	# The cubes mesher compares both padding faces. At an internal seam the
	# lower tile emits the face, so mirror the upper tile's first row to
	# avoid drawing the same triangles twice.
	for axis in 3:
		if origin[axis] > 0:
			var begin := origin
			begin[axis] += 1
			var limit := origin+padded
			limit[axis] = begin[axis]+1
			voxels.copy_channel_from_area(_buffer,begin,limit,Vector3i.ZERO,CHANNEL)
	var geometry := _mesher.build_mesh(voxels, [], {})
	if not geometry or geometry.get_surface_count() == 0:
		if origin in _visuals:
			_visuals[origin].mesh = null
			_colliders[origin].shape = null
		return
	if origin not in _visuals:
		var mesh := MeshInstance3D.new()
		mesh.scale = Vector3.ONE * Lodge.PITCH
		mesh.position = Vector3(origin) * Lodge.PITCH
		var collider := CollisionShape3D.new()
		collider.position = mesh.position
		_body.add_child(mesh)
		_body.add_child(collider)
		_visuals[origin] = mesh
		_colliders[origin] = collider
	_visuals[origin].mesh = geometry
	var shape := ConcavePolygonShape3D.new()
	shape.set_faces(Transform3D.IDENTITY.scaled(Vector3.ONE * Lodge.PITCH) * geometry.get_faces())
	_colliders[origin].shape = shape


func chimney_intact() -> bool:
	return _buffer.get_voxel_v(OFFSET+PADDING+Vector3i(-14,50,-15),CHANNEL) != 0
