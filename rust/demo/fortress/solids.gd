extends RefCounted
## Closed solids in metres. The same profile at different sites shares one mesh.
## UVs are also in metres, so stone courses line up even across different spans.

var _cache: Dictionary[Array, ArrayMesh] = {}
var _surface := SurfaceTool.new()
var _horizontal := false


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
