extends RefCounted

# Make one reusable, opaque, vertex-painted mesh per species.
const FOLIAGE := preload("res://flora/foliage.gdshader")
const UP := Vector3.UP
var _rng := RandomNumberGenerator.new()
var _points := PackedVector3Array()
var _normals := PackedVector3Array()
var _colors := PackedColorArray()
var _flex := PackedVector2Array()


## `share` is what a quality profile asks of the range of the flora, one all
## of it. The foliage shrinks away before the range it is shown to, so that
## a cell appears beyond that range, already empty: the meadow between 26 and
## 38 m, the rest between 124 and 152 m, and the shrink follows the range.
func build(share: float) -> Array[ArrayMesh]:
	_rng.seed = 731
	var meshes: Array[ArrayMesh] = []
	for plant in [_spruce, _birch, _rocks, _grass, _flowers, _fern, _spruce.bind(true), _birch.bind(true)]:
		plant.call()
		var arrays := []
		arrays.resize(Mesh.ARRAY_MAX)
		arrays[Mesh.ARRAY_VERTEX] = _points
		arrays[Mesh.ARRAY_NORMAL] = _normals
		arrays[Mesh.ARRAY_COLOR] = _colors
		arrays[Mesh.ARRAY_TEX_UV] = _flex
		var mesh := ArrayMesh.new()
		mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
		var material := ShaderMaterial.new()
		material.shader = FOLIAGE
		var fade := Vector2(26.0, 38.0) if meshes.size() in [3, 4, 5] else Vector2(124.0, 152.0)
		material.set_shader_parameter("fade_range", fade * share)
		mesh.surface_set_material(0, material)
		meshes.append(mesh)
		_points.clear()
		_colors.clear()
		_normals.clear()
		_flex.clear()
	return meshes


func _dir(angle: float) -> Vector3:
	return Vector3(cos(angle), 0.0, sin(angle))


func _face(a: Vector3, b: Vector3, c: Vector3, pigment: Color, outward: Vector3, bend := 0.0) -> void:
	var normal := (c - a).cross(b - a).normalized()
	if normal.dot(outward) < 0:
		normal = -normal
	# Leaf blades borrow an upward normal from the tuft to soften harsh stripes.
	if bend > 0.0:
		normal = normal.lerp(UP, 0.68).normalized()
	var color := pigment.srgb_to_linear()
	for point: Vector3 in [a, b, c]:
		_points.append(point)
		_normals.append(normal)
		_colors.append(color)
		_flex.append(Vector2(bend * maxf(0.0, point.y), 0))


func _stem(base: Vector3, tip: Vector3, r0: float, r1: float, color: Color, sides := 5) -> void:
	var axis := (tip - base).normalized()
	var right := axis.cross(Vector3.FORWARD).normalized()
	for i in sides:
		var a := right.rotated(axis, TAU * i / sides)
		var b := right.rotated(axis, TAU * (i + 1) / sides)
		var bark := color.lightened(_rng.randf_range(-0.06, 0.06))
		_face(base + r0*a, base + r0*b, tip + r1*a, bark, a + b)
		_face(tip + r1*b, tip + r1*a, base + r0*b, bark, a + b)


func _spruce(distant := false) -> void:
	_rng.seed = 731
	_stem(UP * -0.85, UP * 0.6, 0.34, 0.20, Color("4a3430"), 7)
	_stem(UP * 0.6, UP * 8.5, 0.20, 0.045, Color("724432"), 7)
	for i in 5:
		var base := UP * (1.25 + 0.27*i)
		_stem(base, base + _dir(i * 2.4) * 0.7 - UP * 0.28, 0.05, 0.014, Color("53362a"), 3)
	# Shared inner points close each whorl, with two drooping side shoots and
	# a longer, upturned central shoot per bough. Stagger successive whorls.
	for layer in 6:
		var n := 9 - floori(layer * 0.6)
		var y := 1.85 + 1.28 * layer
		var radius := 2.23 - layer * 0.295
		var center := UP * y
		var apex := center + UP * (2.8 - layer * 0.15)
		var needle := Color("103f39").lerp(Color("408059"), layer / 6.0)
		var edge := PackedVector3Array()
		for i in n:
			var p := _dir(i * TAU / n + layer * 1.7)
			edge.append(center + p * radius * 0.62 + UP * _rng.randf_range(0.15, 0.45))
		for i in n:
			var a := edge[i]
			var b := edge[(i + 1) % n]
			var ray := _dir((i + 0.5) * TAU / n + layer * 1.7)
			var spread := ray.cross(UP) * radius * 1.7 / n
			var ridge := center + ray * radius * 0.69 + UP * radius * 0.36
			var end := center + ray * radius * _rng.randf_range(0.85, 1.12)
			end.y += _rng.randf_range(-0.16, 0.18)
			var tip := end + ray * 0.12 + UP * 0.07
			var tint := needle.lightened(_rng.randf_range(-0.045, 0.075))
			if distant:
				_face(apex, a, end, tint, ray + UP)
				_face(apex, end, b, tint.lightened(0.04), ray + UP)
				_face(center, a, b, needle.darkened(0.27), Vector3.DOWN)
				continue
			_face(apex, a, ridge, tint, ray + UP)
			_face(apex, ridge, b, tint.darkened(0.08), ray + UP)
			_face(center, a, b, needle.darkened(0.24), Vector3.DOWN)
			for side: int in [-1, 1]:
				var inner := a if side < 0 else b
				var fork := end - ray * 0.24 + spread * side * 0.54
				var shoot := end - ray * 0.14 + spread * side - UP * 0.21
				_face(ridge, inner, shoot, tint, ray + UP)
				_face(ridge, shoot, fork, tint.darkened(0.08), ray + UP)
				_face(ridge, fork, tip, tint.lightened(0.085), ray + UP)
				_face(center, inner, tip, needle.darkened(0.27), Vector3.DOWN)


func _crown(center: Vector3, size: Vector3, color: Color, sides: int) -> void:
	var rim := PackedVector3Array()
	var shoulder := PackedVector3Array()
	for i in sides:
		var angle := i * TAU / sides
		rim.append(center + size * (_dir(angle) * _rng.randf_range(0.8, 1.1) - 0.26 * UP))
		shoulder.append(center + size * (_dir(angle + 0.4) * 0.74 + UP * _rng.randf_range(0.40, 0.76)))
	for i in sides:
		var next := (i + 1) % sides
		var side := rim[i] - center
		var tint := color.lightened(_rng.randf_range(-0.1, 0.05))
		_face(center - UP * size.y, rim[i], rim[next], tint.darkened(0.21), side)
		_face(rim[i], rim[next], shoulder[i], tint.darkened(0.08), side)
		_face(shoulder[i], shoulder[next], rim[next], tint, side)
		_face(shoulder[i], shoulder[next], center + UP * size.y, tint.lightened(0.12), UP)


func _birch(distant := false) -> void:
	var bark := Color("f6e2bb")
	var knee := Vector3(0.16, 2.7, 0.08)
	_stem(UP * -0.65, knee, 0.19, 0.123, bark, 7)
	_stem(knee, UP * 7.2, 0.123, 0.052, bark)
	for i in 13:
		var t := _rng.randf()
		var base := knee * t
		var d := _dir(i * 2.4) * (0.201 - 0.064*t)
		var side := d.cross(UP) * 0.7
		_face(base + d - side, base + d + side, base + d + UP * _rng.randf_range(0.05, 0.17), Color("564038"), d)
	for i in 10:
		var base := knee.lerp(UP * 7.2, i / 10.0)
		var dir := _dir(i * 2.4)
		var tip := base + dir * (1.52 - i * 0.12) + UP * 1.3
		var gold := Color("df6621").lerp(Color("ffcf42"), i * 0.105)
		if distant:
			_crown(tip + dir * 0.1, Vector3(1.24, 1.4, 1.23), gold, 4)
		else:
			_stem(base, tip, 0.075, 0.018, bark.darkened(0.14), 4)
			_crown(tip, Vector3(1.14, 1.4, 1.13), gold, 6)
			_crown(tip + dir * 0.8 - UP * 0.41, Vector3(0.57, 0.81, 0.55), gold.lightened(0.08), 5)


func _rocks() -> void:
	_crown(UP * 0.05, Vector3(1.34, 1.1, 0.97), Color("827f82"), 7)
	_crown(Vector3(0.94, -0.07, 0.4), Vector3(0.68, 0.59, 0.65), Color("918e86"), 6)
	_crown(Vector3(-0.5, -0.12, 0.9), Vector3(0.57, 0.46, 0.49), Color("787773"), 5)


func _grass() -> void:
	for i in 15:
		var dir := _dir(i * 2.4)
		var base := dir * _rng.randf_range(0.025, 0.36) - UP * 0.12
		var side := _dir(i * 1.76) * _rng.randf_range(0.025, 0.055)
		var height := _rng.randf_range(0.25, 0.57)
		var tip := base + UP * height + dir * height * 0.54
		var mid := base + UP * height * 0.57 + dir * height * 0.16 + side * 0.7
		var hue := Color("599238").lerp(Color("e5c950"), _rng.randf())
		_face(base - side, base + side, mid, hue.darkened(0.32), UP, 1.7)
		_face(base - side, mid, tip, hue, UP, 1.7)


func _flowers() -> void:
	var petals := [Color("fff1cb"), Color("ffb519"), Color("fd5236")]
	for i in 6:
		var dir := _dir(i * 2.4)
		var base := dir * _rng.randf_range(0.03, 0.25) - UP * 0.11
		var tip := base + UP * _rng.randf_range(0.48, 0.79) + dir * 0.13
		var side := dir.cross(UP)
		_face(base - side * 0.022, base + side * 0.022, tip, Color("5b8b34"), UP, 0.9)
		_face(base, base + UP * 0.24, base + side * 0.15 + UP * 0.34, Color("92b43b"), UP, 0.9)
		for j in 5:
			var d := _dir(j * TAU / 5.0)
			var edge := tip + d * 0.098 + UP * 0.048
			_face(tip, edge + d.cross(UP) * 0.043, edge - d.cross(UP) * 0.043, petals[i % 3], UP, 0.9)
		_face(tip + UP * 0.055, tip + side * 0.04, tip - side * 0.04, Color("ffd52c"), dir, 0.9)


func _fern() -> void:
	for i in 7:
		var dir := _dir(i * 2.4)
		var height := _rng.randf_range(0.32, 0.74)
		var length := 1.08 - height * 0.82
		var prev := UP * -0.14
		for j in 6:
			var t := (j + 1) / 6.0
			var p := dir * t * length + UP * height * sin(t * 2.35)
			var leaf := Color("236544").lerp(Color("a2c74c"), t)
			var wing := dir.cross(UP) * (0.17 - t * 0.127)
			for side: int in [-1, 1]:
				_face(prev, p, p + wing * side + dir * 0.082, leaf, UP, 0.62)
			prev = p
