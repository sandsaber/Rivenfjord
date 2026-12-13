extends RefCounted

const MeshStamp = preload("res://addons/rivenfjord/mesh_stamp.gd")
const PITCH := 1.0 / 6.0
const CHANNEL := VoxelBuffer.CHANNEL_COLOR
enum {
	AIR, TIMBER, LOG_END, SHADOW, CREAM, OCHRE, RED, CORAL, BRICK, SLATE, BLUE,
	TILE, STONE, GRANITE, TEAL, AQUA, LIGHT, BRASS, LEAVES, BLOOM
}

var _buffer: VoxelBuffer
var _origin: Vector3i


static func palette() -> VoxelColorPalette:
	var colors := [
		"00000000", "88412c", "be7041", "4b2824", "ffe3ac", "e99537",
		"b73427", "de4d2e", "c53c29", "223249", "304661", "3e5671",
		"7c7472", "a09182", "126269", "208483", "ffca63bb", "ffb236", "47824a", "ff8290",
	]
	var result := VoxelColorPalette.new()
	for i in colors.size():
		result.set_color(i, Color(colors[i]))
	return result


func build(buffer: VoxelBuffer, origin: Vector3i) -> void:
	_buffer = buffer
	_origin = origin
	# All dimensions below are in cells relative to ground level. Upper
	# corners are exclusive. The front of the house faces positive Z.
	_box(STONE, -24, -4, -22, 24, 1, 18)
	for z in range(-22, 18, 2):
		_box(LOG_END if z % 4 else TIMBER, -24, 1, z, 24, 2, z + 2)
	_walls()
	_porch()
	_roof()
	_hearth()


func _box(id: int, x: int, y: int, z: int, x2: int, y2: int, z2: int) -> void:
	_buffer.fill_area(id, _origin + Vector3i(x, y, z), _origin + Vector3i(x2, y2, z2), CHANNEL)


## Extrude a five-sided gable into a conventional closed triangle mesh.
## This is the source geometry of both end walls, including their lofts.
func _gable_mesh() -> ArrayMesh:
	var vertices := PackedVector3Array()
	var faces := PackedInt32Array([0, 1, 2, 0, 2, 3, 0, 3, 4, 5, 7, 6, 5, 8, 7, 5, 9, 8])
	for z in [0, 2]:
		for corner in [Vector2(-24, 2), Vector2(24, 2), Vector2(24, 22),
				Vector2(0, 42), Vector2(-24, 22)]:
			vertices.append(Vector3(corner.x, corner.y, z) * PITCH)
	for i in 5:
		var j := (i + 1) % 5
		faces.append_array([i, i + 5, j, j, i + 5, j + 5])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = vertices
	arrays[Mesh.ARRAY_INDEX] = faces
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	return mesh


func _walls() -> void:
	var paint := [RED, CORAL, BRICK, CORAL, RED, BRICK]
	var cells := MeshStamp.occupied_cells(_gable_mesh(), PITCH)
	for p in cells:
		var color: int = paint[p.y % paint.size()]
		_buffer.set_voxel_v(color, _origin + p + Vector3i(0, 0, 16), CHANNEL)
		_buffer.set_voxel_v(color, _origin + p + Vector3i(0, 0, -22), CHANNEL)
	for y in range(2, 23):
		_box(paint[y % paint.size()], -24, y, -20, -22, y + 1, 16)
		_box(paint[y % paint.size()], 22, y, -20, 24, y + 1, 16)
	for x in [-25, 22]:
		for z in [-23, 16]:
			_box(SHADOW, x, 1, z, x + 3, 23, z + 3)
			_box(LOG_END, x, 3, z, x + 3, 21, z + 3)
	for z in [-23, 16]:
		_box(SHADOW, -24, 20, z, 24, 22, z + 3)
		_box(OCHRE, -24, 21, z, 24, 22, z + 3)
		_box(TIMBER, -1, 22, z, 1, 41, z + 3)
		_window(0, 24, z, false)
		# Painted shutters on the loft window.
		for x in [-9, 6]:
			_box(TEAL, x, 24, z, x + 3, 34, z + 3)
			for y in [25, 31]:
				_box(AQUA, x, y, z, x + 3, y + 1, z + 3)
	for x in [-14, 14]:
		_window(x, 7, 16, false)
		_window(x, 7, -23, false)
	for x in [-25, 22]:
		_window(-13, 7, x, true)
		_window(0, 7, x, true)


func _window(center: int, sill: int, depth: int, side: bool) -> void:
	# Two rows of panes with a wooden cross, ivory casing and projecting sill.
	for i in range(-5, 6):
		for h in range(11):
			var id := LIGHT
			if i == 0 or h == 5:
				id = SHADOW
			if absi(i) == 5 or h == 0 or h == 10:
				id = CREAM
			var x := depth if side else center + i
			var z := center + i if side else depth
			_box(id, x, sill + h, z, x + (3 if side else 1), sill + h + 1, z + (1 if side else 3))
	if side:
		_box(TIMBER, depth - 1, sill - 1, center - 6, depth + 4, sill, center + 7)
	else:
		_box(TIMBER, center - 6, sill - 1, depth - 1, center + 7, sill, depth + 4)


func _porch() -> void:
	_box(STONE, -22, -3, 18, 22, 1, 26)
	for z in range(18, 26, 2):
		_box(LOG_END if z % 4 else TIMBER, -22, 1, z, 22, 2, z + 2)
	_box(LOG_END, -8, -1, 26, 8, 1, 29)
	# Paneled green door, high glass inset and brass latch.
	_box(CREAM, -5, 2, 16, 5, 18, 19)
	_box(TEAL, -4, 2, 16, 4, 17, 19)
	_box(AQUA, -3, 3, 18, 3, 9, 19)
	_box(LIGHT, -2, 11, 16, 2, 15, 19)
	_box(BRASS, 2, 8, 19, 3, 9, 20)
	for x in [-21, 19]:
		_box(TIMBER, x, 2, 23, x + 2, 20, 25)
		_box(STONE, x - 1, 1, 22, x + 3, 5, 26)
		_box(CREAM, x, 17, 23, x + 2, 18, 25)
		_box(OCHRE, x - 1, 19, 22, x + 3, 21, 26)
	for x in [-20, 8]:
		_box(TIMBER, x, 6, 23, x + 12, 7, 25)
		for i in range(0, 12, 3):
			_box(LOG_END, x + i, 2, 24, x + i + 1, 6, 25)
		# A flower box on each railing.
		_box(TEAL, x + 2, 5, 25, x + 10, 7, 27)
		_box(LEAVES, x + 2, 7, 25, x + 10, 8, 27)
		for i in [2, 5, 8]:
			_box(BLOOM if i != 5 else BRASS, x + i, 8, 25, x + i + 2, 9, 26)
	# Sloping copper-edged canopy.
	_box(SHADOW, -22, 18, 23, 22, 19, 25)
	for i in range(4):
		_box(BLUE if i % 2 else SLATE, -23, 22 - i, 19 + 2 * i, 23, 24 - i, 21 + 2 * i)
	_box(OCHRE, -23, 18, 26, 23, 19, 27)


func _roof() -> void:
	# Interleaved slate courses, a dark soffit, and contrasting bargeboards.
	for x in range(-30, 30):
		_roof_course(x, floori(42.0 - absf(x + 0.5) * 5.0 / 6.0))
	_box(SLATE, -2, 43, -28, 2, 45, 24)
	_box(BLUE, -1, 45, -28, 1, 46, 24)


func _roof_course(x: int, y: int) -> void:
	_box(SHADOW, x, y, -27, x + 1, y + 2, 23)
	_box(BLUE, x, y + 2, -27, x + 1, y + 3, 23)
	for z in range(-24 + posmod(x * 7, 13), 18, 17):
		_box(TILE if y % 2 else SLATE, x, y + 2, z, x + 1, y + 3, z + 4)
	for z in [-27, 21]:
		_box(TIMBER, x, y - 1, z, x + 1, y + 2, z + 2)
		_box(CREAM, x, y + 1, z, x + 1, y + 2, z + 2)
		_box(SLATE, x, y + 2, z, x + 1, y + 3, z + 2)


func _hearth() -> void:
	# Stone chimney and firebox, with a hood over the flue.
	for y in range(2, 48, 2):
		_box(STONE if y % 6 else GRANITE, -17, y, -18, -11, y + 2, -12)
	_box(SHADOW, -18, 46, -19, -10, 48, -11)
	_box(BRICK, -16, 48, -17, -12, 50, -13)
	_box(SLATE, -17, 50, -18, -11, 51, -12)
	_box(GRANITE, -20, 2, -18, -8, 10, -10)
	_box(SHADOW, -18, 2, -11, -10, 8, -10)
	_box(LIGHT, -17, 2, -11, -11, 4, -10)
	_box(LOG_END, -21, 10, -19, -7, 11, -9)
	_box(BRICK, -8, 2, -6, 8, 3, 6)
	_box(OCHRE, -7, 2, -5, 7, 3, 5)
	_box(TEAL, -6, 2, -4, 6, 3, 4)
