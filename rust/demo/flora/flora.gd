extends Node3D

# Two independent spatial grids. The Y component of a key selects the grid.
enum { SPRUCE, BIRCH, ROCK, GRASS, FLOWER, FERN }
const SIZE := [32, 16]
const ROWS := [10, 19]
const RANGE := [152.0, 38.0]
const STEP := 6.0
const BUDGET_US := 800
# Keep an asymmetric frame around the opening view, irrespective of forest seed.
const LANDMARKS := [
	Vector3(-9.2, BIRCH, 7.8), Vector3(-12.2, SPRUCE, 4.3),
	Vector3(14.5, SPRUCE, 9.0), Vector3(12.4, BIRCH, 0.6),
	Vector3(-8.1, ROCK, 10.1), Vector3(12.1, ROCK, 10.2),
]

var _field: Resource
var _seed: int
var _meshes: Array[ArrayMesh]
# The rows and the range as the quality profile asks for them: a share of each.
var _rows := ROWS.duplicate()
var _range := RANGE.duplicate()
var _noise := FastNoiseLite.new()
var _rng := RandomNumberGenerator.new()
var _cells: Dictionary[Vector3i, Node3D] = {}
var _cuts := {}
var _last := Vector2.INF
var _jobs: Array[Vector3i] = []

# Only one partially populated cell at a time. Yield between small batches.
var _tile: Vector3i
var _cursor := -1
var _transforms := [[], [], []]
var _tints := [[], [], []]


# Keep edits on the CPU. Reading back a MultiMesh can stall the renderer and
# the headless rendering driver returns identity transforms.
class Batch extends MultiMeshInstance3D:
	var kind: int
	var poses: Array
	var tints: Array

	func remove_roots(center: Vector3, radius_squared: float) -> void:
		for i in range(poses.size() - 1, -1, -1):
			var pose: Transform3D = poses[i]
			if pose.origin.distance_squared_to(center) > radius_squared:
				continue
			var last_pose: Transform3D = poses.pop_back()
			var last_tint: Color = tints.pop_back()
			if i != poses.size():
				poses[i] = last_pose
				tints[i] = last_tint
				multimesh.set_instance_transform(i, last_pose)
				multimesh.set_instance_custom_data(i, last_tint)
		multimesh.visible_instance_count = poses.size()


## `share` is what a quality profile asks of the flora, of the rows a cell
## plants and of the range around the viewer they stand in: one is every plant
## as far as `ROWS` and `RANGE` say. The foliage shrinks away with the range.
func setup(generator: Resource, seed_value: int, share: float) -> void:
	_field = generator
	_seed = seed_value
	_noise.seed = seed_value
	_noise.frequency = 0.044
	_noise.fractal_octaves = 2
	_meshes = preload("res://flora/botany.gd").new().build(share)
	for layer in 2:
		_rows[layer] = maxi(1, roundi(ROWS[layer] * share))
		_range[layer] = RANGE[layer] * share


func _center(key: Vector3i) -> Vector2:
	return Vector2(key.x + 0.5, key.z + 0.5) * SIZE[key.y]


func _update_detail(cell: Node3D, distance: float) -> void:
	# Hysteresis keeps whole groves from switching repeatedly at a boundary.
	if distance > 78.0 and distance < 90.0:
		return
	for node: Batch in cell.get_children():
		if node.kind in [SPRUCE, BIRCH]:
			var mesh := _meshes[node.kind + (6 if distance >= 90.0 else 0)]
			if node.multimesh.mesh != mesh:
				node.multimesh.mesh = mesh


func _schedule(pos: Vector2) -> void:
	_last = pos
	_jobs.clear()
	for key: Vector3i in _cells.keys():
		var distance := _center(key).distance_to(pos)
		if distance > _range[key.y] + 1.5 * SIZE[key.y]:
			_cells[key].queue_free()
			_cells.erase(key)
		elif key.y == 0:
			_update_detail(_cells[key], distance)
	# Bucket by distance so the nearest cells in both grids arrive first.
	var rings := {}
	for layer in 2:
		var size: int = SIZE[layer]
		var radius: float = _range[layer] + size * 0.71 + STEP
		var origin := Vector2i((pos / size).floor())
		var span := ceili(radius / size)
		for z in range(origin.y - span, origin.y + span + 1):
			for x in range(origin.x - span, origin.x + span + 1):
				var key := Vector3i(x, layer, z)
				if key in _cells or (_cursor >= 0 and key == _tile):
					continue
				var distance := _center(key).distance_to(pos)
				if distance < radius:
					var ring := floori(distance / 10)
					if not rings.has(ring):
						rings[ring] = []
					rings[ring].append(key)
	var distances := rings.keys()
	distances.sort()
	for ring in distances:
		_jobs.append_array(rings[ring])


func advance(camera_position: Vector3) -> void:
	var deadline := Time.get_ticks_usec() + BUDGET_US
	var pos := Vector2(camera_position.x, camera_position.z)
	if pos.distance_squared_to(_last) >= STEP * STEP:
		_schedule(pos)
	while Time.get_ticks_usec() < deadline:
		if _cursor < 0:
			if _jobs.is_empty():
				return
			_tile = _jobs.pop_front()
			_rng.seed = hash(_tile) ^ _seed
			_cursor = 0
		var rows: int = _rows[_tile.y]
		var spacing: float = float(SIZE[_tile.y]) / rows
		var end := mini(_cursor + 8, rows * rows)
		for index in range(_cursor, end):
			var x := (_tile.x * rows + index % rows + _rng.randf_range(0.08, 0.92)) * spacing
			var z := (_tile.z * rows + floori(float(index) / rows) + _rng.randf_range(0.08, 0.92)) * spacing
			_plant(x, z)
		_cursor = end
		if end == rows * rows:
			if _tile.y == 0:
				for p in LANDMARKS:
					if floori(p.x / SIZE[0]) == _tile.x and floori(p.z / SIZE[0]) == _tile.z:
						_plant(p.x, p.z, int(p.y))
			_publish()
			_cursor = -1


func ready_near(center: Vector3) -> bool:
	return _cursor < 0 and _jobs.is_empty() and _last.distance_to(Vector2(center.x, center.z)) < STEP


func _reserved(x: float, z: float, meadow: bool) -> bool:
	# Reserve the castle court, bridge deck and both approach stairways.
	if (x > -74 and x < -38 and z > -73 and z < -39) \
			or (x > -106 and x < -68 and absf(z + 60) < 4) \
			or (x > -115 and x < -97 and z > -60 and z < -34) \
			or (x > -45 and x < -29 and z > -77 and z < -53):
		return true
	if absf(x) > 60 or absf(z) > 34:
		return false
	if absf(x) < 6.0 and absf(z) < 5.0:
		return true
	if (absf(x) < 1.7 and z > 0 and z < 9) or (x > 0 and x < 10.5 and absf(z - 7) < 1.6):
		return true
	# Follow the painted trail to the western rock face and clear the cave mouth.
	var trail := absf(z + 4 + clampf((-x - 7) * 0.84, 0, 21))
	if x < -5 and x > -55 and trail < (1.45 if meadow else 5.3):
		return true
	if meadow:
		return z < -4 and absf(x) < 0.9
	if Vector2(x + 40, z + 25).length_squared() < 49:
		return true
	if x > -3.0 and x < 12.0 and z < -15.0:
		return true
	if absf(x) < 8.6 and (absf(z) < 8 or (z < -6 and absf(x) < 4.5)):
		return true
	if z > 0 and z < 24:
		var t := clampf((z - 4.0) / 17.0, 0.0, 1.0)
		if absf(x - 10 * t) < lerpf(9.8, 3.5, t):
			return true
	for p in LANDMARKS:
		if Vector2(p.x - x, p.z - z).length_squared() < 10:
			return true
	return false


func _plant(x: float, z: float, landmark := -1) -> void:
	var meadow := _tile.y == 1
	if landmark < 0 and _reserved(x, z, meadow):
		return
	var y: float = _field.call("height_at", x, z)
	if y < (-0.5 if not meadow else 0.9) or y > 62:
		return
	var n := _noise.get_noise_2d(x, z)
	var roll := _rng.randf()
	var kind := landmark
	if meadow:
		if roll > 0.88 + n * 0.35:
			return
		var bloom := _noise.get_noise_2d(x * 3.5, z * 3.5)
		kind = FLOWER if bloom > 0.38 else (FERN if bloom < -0.44 else GRASS)
	elif kind < 0:
		if roll < (0.32 if y < 2.4 else 0.115):
			kind = ROCK
		elif y < 2.4 or roll > 0.67 + n * 0.78:
			return
		else:
			var grove := _noise.get_noise_2d(x + 341, z + 31)
			kind = BIRCH if grove > 0.26 and y < 32 else SPRUCE
	# Reject cliff faces and roots over a cave opening.
	var dx: float = _field.call("height_at", x + 1.0, z) - y
	var dz: float = _field.call("height_at", x, z + 1.0) - y
	if dx * dx + dz * dz > (2.1 if kind == ROCK else 0.85):
		return
	if _field.call("sdf_at", x, y - 0.38, z) >= -0.12:
		return
	var radius := _rng.randf_range(0.72, 1.27)
	var height := radius * _rng.randf_range(0.75, 1.33)
	if kind == ROCK:
		height *= _rng.randf_range(0.42, 1.28)
	elif kind == SPRUCE or kind == BIRCH:
		height *= 1.0 - smoothstep(40.0, 62.0, y) * 0.48
		if landmark >= 0:
			height = 0.91
	elif kind == GRASS:
		height *= 0.97 + n * 0.6
	var basis := Basis(Vector3.UP, _rng.randf() * TAU).scaled(Vector3(radius, height, radius))
	var local := Vector3(x - _tile.x * SIZE[_tile.y], y, z - _tile.z * SIZE[_tile.y])
	var shade := _rng.randf_range(0.74, 1.0)
	var tint := Color(shade, shade, shade)
	if kind == BIRCH:
		tint.g *= _rng.randf_range(0.48, 1.0)
	elif kind == SPRUCE:
		tint.r *= _rng.randf_range(0.61, 1.0)
		tint.b *= _rng.randf_range(0.57, 1.0)
	_transforms[kind % 3].append(Transform3D(basis, local))
	_tints[kind % 3].append(tint)


func _publish() -> void:
	var cell := Node3D.new()
	cell.position = Vector3(_tile.x * SIZE[_tile.y], 0, _tile.z * SIZE[_tile.y])
	_cells[_tile] = cell
	add_child(cell)
	for i in 3:
		var poses: Array = _transforms[i]
		if poses.is_empty():
			continue
		var batch := MultiMesh.new()
		batch.transform_format = MultiMesh.TRANSFORM_3D
		batch.use_custom_data = true
		batch.mesh = _meshes[3 * _tile.y + i]
		batch.instance_count = poses.size()
		for j in poses.size():
			batch.set_instance_transform(j, poses[j])
			batch.set_instance_custom_data(j, _tints[i][j])
		var node := Batch.new()
		node.kind = 3 * _tile.y + i
		node.multimesh = batch
		node.poses = poses
		node.tints = _tints[i]
		if _tile.y == 1:
			node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		cell.add_child(node)
		_transforms[i] = []
		_tints[i] = []
	if _tile.y == 0:
		_update_detail(cell, _center(_tile).distance_to(_last))
	if _tile in _cuts:
		for cut in _cuts[_tile]:
			_remove_roots(cell, cut)


# The same cuts are applied after streaming back into an edited area. Removing
# instances after generation keeps the random sequence of every neighbor intact.
func invalidate(center: Vector3, radius: float) -> void:
	var cut := Vector4(center.x, center.y, center.z, radius + 0.45)
	for layer in 2:
		var size: int = SIZE[layer]
		for z in range(floori((center.z - cut.w) / size), floori((center.z + cut.w) / size) + 1):
			for x in range(floori((center.x - cut.w) / size), floori((center.x + cut.w) / size) + 1):
				var key := Vector3i(x, layer, z)
				if key not in _cuts:
					_cuts[key] = []
				_cuts[key].append(cut)
				if key in _cells:
					_remove_roots(_cells[key], cut)


func _remove_roots(cell: Node3D, cut: Vector4) -> void:
	var center := Vector3(cut.x, cut.y, cut.z) - cell.position
	for node: Batch in cell.get_children():
		node.remove_roots(center, cut.w * cut.w)
