extends RefCounted

const MeshStamp = preload("res://addons/rivenfjord/mesh_stamp.gd")
const PITCH := 1.0 / 6.0
const CHANNEL := VoxelBuffer.CHANNEL_COLOR
enum {
	AIR, TIMBER, LOG_END, SHADOW, CREAM, OCHRE, RED, CORAL, BRICK, SLATE, BLUE,
	TILE, STONE, GRANITE, TEAL, AQUA, LIGHT, BRASS, LEAVES, BLOOM,
	OAK, HONEY, LINEN, WOOL, NAVY
}
const HEARTH_LIGHT_CELL := Vector3i(-14, 4, -11)
const LANTERN_LIGHT_CELL := Vector3i(0, 18, -2)

var _buffer: VoxelBuffer
var _origin: Vector3i


static func palette() -> VoxelColorPalette:
	var colors := [
		"00000000", "88412c", "be7041", "4b2824", "ffe3ac", "e99537",
		"b73427", "de4d2e", "c53c29", "223249", "304661", "3e5671",
		"7c7472", "a09182", "126269", "208483", "ffca63bb", "ffb236", "47824a", "ff8290",
		"936043", "c88c54", "f1e4ce", "9f5747", "35495f",
	]
	var result := VoxelColorPalette.new()
	for i in colors.size():
		result.set_color(i, Color(colors[i]))
	return result


func build(buffer: VoxelBuffer, origin: Vector3i, layout := 2) -> void:
	_buffer = buffer
	_origin = origin
	# All dimensions below are in cells relative to ground level. Upper
	# corners are exclusive. The front of the house faces positive Z.
	_box(STONE, -24, -4, -22, 24, 1, 18)
	for z in range(-22, 18, 2):
		_box(LOG_END if z % 4 else TIMBER, -24, 1, z, 24, 2, z + 2)
	_walls()
	_porch(layout == 1)
	_roof()
	_hearth()
	if layout == 2:
		_interior()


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


func _porch(legacy: bool) -> void:
	_box(STONE, -22, -3, 18, 22, 1, 26)
	for z in range(18, 26, 2):
		_box(LOG_END if z % 4 else TIMBER, -22, 1, z, 22, 2, z + 2)
	_box(LOG_END, -8, -1, 26, 8, 1, 29)
	# Paneled green door, high glass inset and brass latch.
	_box(CREAM, -5, 2, 16, 5, 18, 19)
	if legacy:
		_box(TEAL, -4, 2, 16, 4, 17, 19)
		_box(AQUA, -3, 3, 18, 3, 9, 19)
		_box(LIGHT, -2, 11, 16, 2, 15, 19)
		_box(BRASS, 2, 8, 19, 3, 9, 20)
	else:
		_box(AIR, -4, 2, 15, 4, 17, 19)
		# The leaf is folded back against the front wall, leaving its frame and floor intact.
		_box(TEAL, -13, 2, 19, -5, 17, 20)
		_box(AQUA, -12, 3, 19, -6, 9, 20)
		_box(LIGHT, -11, 11, 19, -7, 15, 20)
		_box(BRASS, -12, 8, 20, -11, 9, 21)
		_box(OAK, -8, -1, 29, 8, 0, 32)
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


func _interior() -> void:
	# Flush woven rug and alternating oiled spruce boards.
	_box(AIR, -8, 2, -6, 8, 3, 6)
	for z in range(-20, 16, 2):
		_box(OAK if z % 4 else HONEY, -22, 1, z, 22, 2, z + 2)
	_box(WOOL, -6, 1, -8, 7, 2, 9)
	_box(CREAM, -5, 1, -7, 6, 2, 8)
	_box(TEAL, -4, 1, -6, 5, 2, 7)
	for z in [-5, -2, 1, 4]:
		_box(WOOL, -2, 1, z, 3, 2, z + 1)
	# Exposed timber ceiling beams, above the standing room.
	for z in [-12, -2, 12]:
		_box(OAK, -22, 22, z, 22, 24, z + 2)
	# Recess the open hearth and place the embers below its mantle.
	_box(AIR, -18, 3, -15, -10, 8, -10)
	_box(SHADOW, -18, 3, -16, -10, 8, -15)
	_box(LOG_END, -17, 3, -14, -11, 4, -11)
	_box(LIGHT, -16, 4, -13, -12, 5, -10)
	_box(OCHRE, -15, 5, -12, -13, 6, -11)
	# Rear dresser with counter, plate shelf and pottery.
	_box(OAK, -5, 2, -20, 6, 7, -16)
	_box(HONEY, -6, 7, -20, 7, 8, -15)
	for x in [-4, 2]:
		_box(TEAL, x, 3, -16, x + 3, 6, -15)
		_box(BRASS, x + 1, 4, -15, x + 2, 5, -14)
	for y in [12, 16]:
		_box(OAK, -6, y, -20, 7, y + 1, -17)
	for x in [-4, -1, 3]:
		_box(TEAL if x == -1 else LINEN, x, 13, -19, x + 2, 15, -17)
	_box(STONE, 2, 8, -19, 5, 9, -16)
	_box(CREAM, 3, 9, -19, 4, 10, -18)
	# Bed, pillow and folded wool cover on the far side of the room.
	for x in [10, 19]:
		for z in [-19, -9]:
			_box(OAK, x, 2, z, x + 1, 5, z + 1)
	_box(HONEY, 9, 4, -20, 21, 5, -8)
	_box(LINEN, 10, 5, -19, 20, 7, -9)
	_box(NAVY, 10, 7, -15, 20, 8, -9)
	_box(TEAL, 10, 7, -11, 20, 8, -10)
	_box(CREAM, 12, 7, -19, 18, 9, -16)
	_box(OAK, 9, 5, -20, 21, 11, -19)
	_box(SHADOW, 10, 2, -6, 20, 4, -3)
	_box(HONEY, 9, 4, -7, 21, 6, -2)
	_box(BRASS, 14, 4, -2, 16, 5, -1)
	# Four legs give diners room below the table on all four sides.
	for x in [-15, -10]:
		for z in [-3, 3]:
			_box(OAK, x, 2, z, x + 1, 6, z + 1)
	_box(HONEY, -16, 6, -4, -8, 7, 5)
	_box(LINEN, -15, 6, -1, -9, 7, 2)
	_vase()
	# Plates on the table and backless stools at each end.
	for z in [-3, 3]:
		_box(CREAM, -14, 7, z, -12, 8, z + 1)
	for z in [-9, 7]:
		for x in [-15, -11]:
			for edge in [z, z + 2]:
				_box(OAK, x, 2, edge, x + 1, 5, edge + 1)
		_box(HONEY, -16, 5, z, -10, 6, z + 3)
	# Window bench and a small embroidered cushion.
	_box(OAK, -21, 2, -5, -18, 4, 6)
	_box(WOOL, -21, 4, -5, -18, 5, 6)
	_box(OAK, -22, 4, -5, -21, 8, 6)
	_box(LINEN, -21, 5, -4, -18, 6, -1)
	_box(TEAL, -20, 5, -3, -19, 6, -2)
	# Split firewood beside the hearth and a book on the chest lid.
	for y in [2, 4]:
		for x in [-21, -19]:
			_box(TIMBER, x, y, -9, x + 2, y + 2, -6)
			_box(LOG_END, x, y, -6, x + 2, y + 2, -5)
	_box(NAVY, 12, 6, -6, 16, 7, -3)
	_box(CREAM, 13, 6, -6, 15, 7, -3)
	_box(NAVY, 12, 7, -6, 16, 8, -3)
	# A hanging oil lantern suspended from the central beam.
	_box(BRASS, 0, 19, -2, 1, 23, -1)
	_box(BRASS, -1, 17, -3, 2, 18, 0)
	_box(LIGHT, -1, 18, -3, 2, 19, 0)
	_box(BRASS, -1, 19, -3, 2, 20, 0)


func _vase() -> void:
	# Glazed pottery has an outlined shoulder, narrow neck and wide lip.
	_box(TEAL, -14, 7, 0, -11, 8, 1)
	_box(TEAL, -13, 7, -1, -12, 8, 2)
	_box(AQUA, -13, 8, 0, -12, 9, 1)
	_box(TEAL, -13, 9, -1, -12, 10, 2)
	# Leaves and stalks spread into three contrasting wildflower heads.
	_box(LEAVES, -13, 10, 0, -12, 13, 1)
	_box(LEAVES, -14, 10, 0, -12, 11, 1)
	_box(LEAVES, -13, 11, 0, -11, 12, 1)
	_box(BLOOM, -15, 11, 0, -13, 12, 1)
	_box(BRASS, -14, 12, 0, -13, 13, 1)
	_box(CREAM, -13, 13, -1, -12, 14, 2)
	_box(OCHRE, -11, 12, 0, -10, 13, 1)
	_box(CREAM, -11, 13, 0, -10, 14, 1)
