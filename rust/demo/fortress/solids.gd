extends RefCounted
## Closed solids in metres. The same profile at different sites shares one mesh.
## UVs are also in metres, so stone courses line up even across different spans.

var _cache: Dictionary[Array, ArrayMesh] = {}
var _surface := SurfaceTool.new()
var _horizontal := false
var _volume := 0.0


func box(size: Vector3) -> ArrayMesh:
	var x := size.x * .5
	var y := size.y * .5
	return extrude(PackedVector2Array([
		Vector2(-x, -y), Vector2(x, -y), Vector2(x, y), Vector2(-x, y)
	]), size.z)


## Profile vertices run counterclockwise in the XY plane. Keep the caps and
## side faces separate for flat shading, with matching positions at every seam.
func extrude(profile: PackedVector2Array, depth: float, horizontal := false) -> ArrayMesh:
	var key := [profile, depth, horizontal]
	if _cache.has(key):
		return _cache[key]
	var indices := Geometry2D.triangulate_polygon(profile)
	assert(indices.size() == 3 * (profile.size() - 2))
	_begin()
	_horizontal = horizontal
	var z := depth * .5
	for i in range(0, indices.size(), 3):
		var a := profile[indices[i]]
		var b := profile[indices[i + 1]]
		var c := profile[indices[i + 2]]
		_vertex(Vector3(a.x, a.y, -z), a)
		_vertex(Vector3(b.x, b.y, -z), b)
		_vertex(Vector3(c.x, c.y, -z), c)
		_vertex(Vector3(a.x, a.y, z), a)
		_vertex(Vector3(c.x, c.y, z), c)
		_vertex(Vector3(b.x, b.y, z), b)
	var twice_area := 0.0
	for i in profile.size():
		var a := profile[i - 1]
		var b := profile[i]
		twice_area += a.cross(b)
		var length := a.distance_to(b)
		var vertical := absf(b.y - a.y) > absf(b.x - a.x)
		for point: Vector3 in [Vector3(a.x, a.y, -z), Vector3(a.x, a.y, z), Vector3(b.x, b.y, z),
				Vector3(b.x, b.y, z), Vector3(b.x, b.y, -z), Vector3(a.x, a.y, -z)]:
			if vertical:
				_vertex(point, Vector2(point.z, point.y))
			else:
				var u := 0.0 if point.x == a.x else length
				_vertex(point, Vector2(u, point.z))
	return _end(key, absf(twice_area) * 0.5 * depth)


# Revolve an eave or a capped spire around the open roof interior.
# Keep the copper shell at least two cells thick near the point.
func roof_shell(lower: float, upper: float, height: float, eave: bool) -> ArrayMesh:
	var key := ["roof", lower, upper, height, eave]
	if _cache.has(key):
		return _cache[key]
	_begin()
	var ring := PackedVector3Array()
	for i in 8:
		var theta := TAU * (i + .5) / 8
		ring.append(Vector3(cos(theta), 0, sin(theta)) / cos(PI / 8))
	var top := Vector3.UP * (height * .5)
	var ceiling := top if eave else top - Vector3.UP * (height * .24)
	for i in 8:
		var a := ring[i - 1]
		var b := ring[i]
		var inner := 2.19 if eave else 2.65
		var neck := 2.5 if eave else .38
		_quad(a * lower - top, b * lower - top, b * upper + top, a * upper + top)
		_quad(b * inner - top, a * inner - top, a * neck + ceiling, b * neck + ceiling)
		_quad(a * inner - top, b * inner - top, b * lower - top, a * lower - top)
		if eave:
			_quad(a * upper + top, b * upper + top, b * neck + top, a * neck + top)
		else:
			var u := a * upper + top
			var v := b * upper + top
			var w := a * neck + ceiling
			var x := b * neck + ceiling
			for point in [top, u, v, ceiling, x, w]:
				_vertex(point, Vector2(point.x, point.z))
			_volume -= (top.dot(u.cross(v)) + ceiling.dot(x.cross(w))) / 6.
	return _end(key, _volume)


## Distances to the flats, not the corners. The first face looks along +X.
func drum(lower: float, upper: float, height: float, sides := 12) -> ArrayMesh:
	var key := [lower, upper, height, sides]
	if _cache.has(key):
		return _cache[key]
	_begin()
	var half := Vector3.UP * height * .5
	var ring := PackedVector3Array()
	for i in sides:
		var theta := TAU * (i + .5) / sides
		ring.append(Vector3(cos(theta), 0, sin(theta)) / cos(PI / sides))
	for i in sides:
		var a := ring[i - 1] * lower - half
		var b := ring[i] * lower - half
		var c := ring[i] * upper + half
		var d := ring[i - 1] * upper + half
		var x := a.distance_to(b) * .5
		var w := d.distance_to(c) * .5
		var y := a.distance_to(d)
		_vertex(a, Vector2(-x, 0))
		_vertex(b, Vector2(x, 0))
		_vertex(c, Vector2(w, y))
		_vertex(c, Vector2(w, y))
		_vertex(d, Vector2(-w, y))
		_vertex(a, Vector2(-x, 0))
		for p: Vector3 in [half, d, c, -half, b, a]:
			_vertex(p, Vector2(p.x, p.z))
	# The radii are apothems of regular polygons.
	var area_factor := sides * tan(PI / sides)
	return _end(key, area_factor * height * (lower * lower + lower * upper + upper * upper) / 3.0)


func _begin() -> void:
	_volume = 0.0
	_surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	_surface.set_smooth_group(-1)


func _vertex(pos: Vector3, uv: Vector2) -> void:
	_surface.set_uv(Vector2(uv.x, -uv.y))
	_surface.add_vertex(Vector3(pos.x, -pos.z, pos.y) if _horizontal else pos)


func _end(key: Array, cubic_metres: float) -> ArrayMesh:
	_horizontal = false
	_surface.generate_normals()
	_surface.index()
	_surface.generate_tangents()
	var mesh := _surface.commit()
	mesh.set_meta("solid_m3", cubic_metres)
	_cache[key] = mesh
	return mesh


# Emit just the boundary of each masonry course. Sharing the exact ring
# vertices keeps the reveals watertight, including where a door wraps at 0.
func tower_wall(radius: float, height: float, sides: int, door: int) -> ArrayMesh:
	var key := ["wall", radius, height, sides, door]
	if _cache.has(key):
		return _cache[key]
	var ring := PackedVector3Array()
	for i in sides * 2:
		var angle := PI * i / sides
		ring.append(Vector3(cos(angle), 0, sin(angle)) / cos(PI * (i % 2) / sides))
	var levels := [0., 1., 2.25, 2.75, 3.5, 4.5, height] if height >= 5 else [0., height]
	var rows := []
	for j in levels.size() - 1:
		var row := []
		for i in ring.size():
			var offset := posmod(i - door, ring.size())
			var entrance: bool = offset in [0, ring.size() - 1] and levels[j] < 2.75
			var window := j in [1, 4] and offset in [4, 5, sides - 1, sides, ring.size() - 6, ring.size() - 5]
			row.append(not entrance and not window)
		rows.append(row)
	_begin()
	for j in rows.size():
		var low := Vector3.UP * float(levels[j])
		var high := Vector3.UP * float(levels[j + 1])
		for i in ring.size():
			if not rows[j][i]:
				continue
			var next := (i + 1) % ring.size()
			var a := ring[i] * radius
			var b := ring[next] * radius
			var c := ring[next] * (radius - .75)
			var d := ring[i] * (radius - .75)
			_quad(a + low, b + low, b + high, a + high)
			_quad(c + low, d + low, d + high, c + high)
			if not rows[j][i - 1]:
				_quad(d + low, a + low, a + high, d + high)
			if not rows[j][next]:
				_quad(b + low, c + low, c + high, b + high)
			if j == 0 or not rows[j - 1][i]:
				_quad(d + low, c + low, b + low, a + low)
			if j + 1 == rows.size() or not rows[j + 1][i]:
				_quad(a + high, b + high, c + high, d + high)
	return _end(key, _volume)


# Pair three facets with each edge of the rectangular stairwell.
func gallery(radius: float) -> ArrayMesh:
	var key := ["gallery", radius]
	if _cache.has(key):
		return _cache[key]
	var corners := [Vector3(1.5, 0, -1.78), Vector3(1.5, 0, -.68),
		Vector3(-1.9, 0, -.68), Vector3(-1.9, 0, -1.78)]
	var outer := PackedVector3Array()
	var inner := PackedVector3Array()
	for i in 12:
		var angle := (i - 1.5) * PI / 6
		outer.append(Vector3(cos(angle), 0, sin(angle)) * (radius / cos(PI / 12)))
		@warning_ignore("integer_division")
		var side := i / 3
		inner.append(corners[side].lerp(corners[(side + 1) % 4], (i % 3) / 3.))
	_begin()
	var up := Vector3.UP * .5
	for i in 12:
		var a := outer[i - 1]
		var b := outer[i]
		var c := inner[i]
		var d := inner[i - 1]
		_quad(a, b, b + up, a + up)
		_quad(c, d, d + up, c + up)
		_quad(d, c, b, a)
		_quad(a + up, b + up, c + up, d + up)
	return _end(key, _volume)


# A single continuous timber stringer and landing, with a walkable slope
# under the visible treads. Sections run from the outer to the inner rail.
func tower_stairs() -> ArrayMesh:
	var key := ["stairs"]
	if _cache.has(key):
		return _cache[key]
	var sections := [
		[Vector3(1.5, .05, .32), Vector3(1.5, .05, -.62), .05],
		[Vector3(1.05, .51, .32), Vector3(1.05, .51, -.62), .5],
		[Vector3(-1.4, 3.015, .32), Vector3(-1.4, 3.015, -.62), .5],
		[Vector3(-2.39, 3.015, .32), Vector3(-1.47, 3.015, -.66), .5],
		[Vector3(-2.15, 3.015, -1.66), Vector3(-1.47, 3.015, -.7), .5],
		[Vector3(-1.4, 3.015, -1.66), Vector3(-1.4, 3.015, -.74), .5],
		[Vector3(1.5, 6.03, -1.66), Vector3(1.5, 6.03, -.74), .5],
	]
	_begin()
	for i in range(1, sections.size()):
		var a: Vector3 = sections[i - 1][0]
		var b: Vector3 = sections[i - 1][1]
		var c: Vector3 = sections[i][1]
		var d: Vector3 = sections[i][0]
		var u := Vector3.DOWN * float(sections[i - 1][2])
		var v := Vector3.DOWN * float(sections[i][2])
		_quad(a, d, c, b)
		_quad(b + u, c + v, d + v, a + u)
		_quad(a, a + u, d + v, d)
		_quad(c, c + v, b + u, b)
		if i == 1:
			_quad(b, b + u, a + u, a)
		if i == sections.size() - 1:
			_quad(d, d + v, c + v, c)
	return _end(key, _volume)


func _quad(a: Vector3, b: Vector3, c: Vector3, d: Vector3) -> void:
	var axis := a.direction_to(b)
	var rise := axis.cross(d - a).normalized().cross(axis)
	for p: Vector3 in [a, b, c, c, d, a]:
		_vertex(p, Vector2(p.dot(axis), p.dot(rise)))
	_volume -= (a.dot(b.cross(c)) + c.dot(d.cross(a))) / 6.


# The four corner cells of the apron extend to the floor. All five
# members share a closed surface, so a cut can actually sever a leg.
func table(width: float, depth: float, height: float, leg: float) -> ArrayMesh:
	var key := ["table", width, depth, height, leg]
	if _cache.has(key):
		return _cache[key]
	var x := PackedFloat32Array([-width * .5, leg - width * .5, width * .5 - leg, width * .5])
	var z := PackedFloat32Array([-depth * .5, leg - depth * .5, depth * .5 - leg, depth * .5])
	_begin()
	for i in 3:
		for j in 3:
			var corners := [Vector3(x[i], height, z[j]), Vector3(x[i+1], height, z[j]),
				Vector3(x[i+1], height, z[j+1]), Vector3(x[i], height, z[j+1])]
			var drop := Vector3.DOWN * .22
			var foot := i != 1 and j != 1
			var bottom := Vector3.DOWN * height if foot else drop
			_quad(corners[0], corners[1], corners[2], corners[3])
			_quad(corners[3] + bottom, corners[2] + bottom, corners[1] + bottom, corners[0] + bottom)
			for k in 4:
				var a: Vector3 = corners[k - 1]
				var b: Vector3 = corners[k]
				if [i == 0, j == 0, i == 2, j == 2][k]:
					_quad(a + drop, b + drop, b, a)
				if foot:
					_quad(a + bottom, b + bottom, b + drop, a + drop)
	return _end(key, _volume)
