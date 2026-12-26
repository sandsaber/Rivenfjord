extends Node3D
## The person the player walks with, 1.76 m tall. Every limb is a small prism
## painted by vertex colour, and the walk is a swing of four joints.
const SKIN := Color("e9b18a")
const HOOD := Color("b5432f")
const COAT := Color("2f5d62")
const COAT_DARK := Color("23474d")
const LEATHER := Color("6b4530")
const CLOTH := Color("d9c08e")
const BOOT := Color("3a2a26")
const STRIDE := 1.55

var _points := PackedVector3Array()
var _normals := PackedVector3Array()
var _colors := PackedColorArray()
var _material := StandardMaterial3D.new()
var _torso := Node3D.new()
var _head: MeshInstance3D
var _arms: Array[Node3D] = []
var _legs: Array[Node3D] = []
var _shins: Array[Node3D] = []
var _phase := 0.0
var _gait := 0.0
var _air := 0.0


func _ready() -> void:
	_material.vertex_color_use_as_albedo = true
	_material.vertex_color_is_srgb = true
	_material.roughness = .9
	add_child(_torso)
	_torso.position.y = .86
	_coat()
	_satchel()
	_head = _limb(_torso, Vector3(0, .60, 0), func():
		_prism([[-.06, .07, .07, SKIN], [.03, .10, .11, SKIN], [.15, .125, .135, SKIN], [.25, .10, .11, SKIN]], 8)
		# The hood is open in front, so it is built from the back of a ring.
		_prism([[-.12, .235, .20, HOOD], [-.02, .19, .175, HOOD], [.13, .185, .185, HOOD.lightened(.05)],
			[.24, .145, .155, HOOD.lightened(.09)], [.30, .04, .07, HOOD]], 9, Vector3(0, 0, .035), 5)
		_prism([[.105, .022, .02, BOOT], [.135, .022, .02, BOOT]], 4, Vector3(-.047, 0, -.125))
		_prism([[.105, .022, .02, BOOT], [.135, .022, .02, BOOT]], 4, Vector3(.047, 0, -.125))
		_prism([[.055, .018, .02, SKIN.darkened(.06)], [.11, .012, .012, SKIN]], 4, Vector3(0, 0, -.142)))
	for side in [-1.0, 1.0]:
		var arm := _limb(_torso, Vector3(.255 * side, .49, 0), func():
			_prism([[-.30, .064, .07, COAT_DARK], [-.03, .086, .09, COAT], [.055, .055, .065, COAT]], 6)
			_prism([[-.50, .05, .054, LEATHER], [-.28, .056, .062, LEATHER.lightened(.08)]], 6)
			_prism([[-.60, .036, .048, SKIN], [-.49, .044, .048, SKIN]], 6))
		_arms.append(arm)
		var leg := _limb(self, Vector3(.105 * side, .84, 0), func():
			_prism([[-.42, .068, .075, LEATHER], [.04, .095, .105, LEATHER]], 6))
		_legs.append(leg)
		_shins.append(_limb(leg, Vector3(0, -.40, 0), func():
			_prism([[-.36, .06, .068, BOOT], [-.06, .083, .09, BOOT], [.02, .086, .092, BOOT.lightened(.12)]], 6)
			_prism([[-.44, .072, .15, BOOT.darkened(.2)], [-.36, .066, .13, BOOT], [-.31, .05, .07, BOOT]], 6,
				Vector3(0, 0, -.05))))


func _coat() -> void:
	_limb(_torso, Vector3.ZERO, func():
		_prism([[-.30, .235, .205, COAT_DARK], [-.02, .17, .145, COAT], [.05, .165, .14, COAT],
			[.36, .225, .155, COAT], [.54, .175, .125, COAT.lightened(.06)], [.58, .08, .08, COAT]], 8)
		_prism([[.0, .177, .152, LEATHER], [.065, .177, .152, LEATHER]], 8)
		_prism([[.46, .17, .15, HOOD], [.56, .15, .135, HOOD.lightened(.05)], [.62, .10, .10, HOOD]], 8))


func _satchel() -> void:
	_limb(_torso, Vector3(0, .14, .20), func():
		_prism([[.0, .13, .07, LEATHER], [.24, .14, .08, LEATHER.lightened(.06)], [.31, .11, .06, LEATHER]], 6)
		_prism([[.30, .17, .06, CLOTH], [.40, .17, .06, CLOTH.darkened(.08)]], 6))


## Rings from the lowest up: height, half width, half depth and colour. With
## `sides_drawn` the front of the ring stays open.
func _prism(rings: Array, sides: int, offset := Vector3.ZERO, sides_drawn := 0) -> void:
	var open := sides_drawn > 0
	var first := 0.0 if not open else -PI * sides_drawn / sides
	for i in (sides_drawn if open else sides):
		for r in rings.size() - 1:
			var a := _ring(rings[r], first + TAU * i / sides, offset)
			var b := _ring(rings[r], first + TAU * (i + 1) / sides, offset)
			var c := _ring(rings[r + 1], first + TAU * (i + 1) / sides, offset)
			var d := _ring(rings[r + 1], first + TAU * i / sides, offset)
			_face(a, b, c, d, rings[r][3], open)
	if not open:
		for end in [0, rings.size() - 1]:
			var ring: Array = rings[end]
			var middle := offset + Vector3.UP * float(ring[0])
			for i in sides:
				var p := _ring(ring, TAU * i / sides, offset)
				var q := _ring(ring, TAU * (i + 1) / sides, offset)
				_triangle(middle, p, q, Vector3.UP if end else Vector3.DOWN, ring[3])


func _ring(ring: Array, angle: float, offset: Vector3) -> Vector3:
	return offset + Vector3(sin(angle) * float(ring[1]), ring[0], cos(angle) * float(ring[2]))


func _face(a: Vector3, b: Vector3, c: Vector3, d: Vector3, color: Color, both: bool) -> void:
	var middle := (a + b + c + d) * .25
	var outward := Vector3(middle.x, 0, middle.z)
	for side in ([1.0, -1.0] if both else [1.0]):
		_triangle(a, b, c, outward * side, color if side > 0 else color.darkened(.35))
		_triangle(a, c, d, outward * side, color if side > 0 else color.darkened(.35))


func _triangle(a: Vector3, b: Vector3, c: Vector3, outward: Vector3, color: Color) -> void:
	var normal := (c - a).cross(b - a).normalized()
	if normal.dot(outward) < 0:
		normal = -normal
		var swap := b
		b = c
		c = swap
	for point: Vector3 in [a, b, c]:
		_points.append(point)
		_normals.append(normal)
		_colors.append(color)


func _limb(parent: Node3D, joint: Vector3, paint: Callable) -> MeshInstance3D:
	paint.call()
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = _points.duplicate()
	arrays[Mesh.ARRAY_NORMAL] = _normals.duplicate()
	arrays[Mesh.ARRAY_COLOR] = _colors.duplicate()
	_points.clear()
	_normals.clear()
	_colors.clear()
	var limb := MeshInstance3D.new()
	limb.mesh = ArrayMesh.new()
	limb.mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	limb.material_override = _material
	limb.position = joint
	parent.add_child(limb)
	return limb


## `speed` is over the ground in metres per second.
func animate(delta: float, speed: float, grounded: bool, climb: float) -> void:
	_gait = lerpf(_gait, clampf(speed / 4.7, 0.0, 1.5) if grounded else 0.0, 1.0 - exp(-10.0 * delta))
	_air = lerpf(_air, 0.0 if grounded else 1.0, 1.0 - exp(-9.0 * delta))
	_phase = fmod(_phase + speed / STRIDE * PI * delta, TAU)
	var swing := sin(_phase)
	var breath := sin(Time.get_ticks_msec() * .0016)
	for i in 2:
		var side := 1.0 if i else -1.0
		var forward := swing * side
		_legs[i].rotation.x = forward * .62 * _gait - _air * (.35 if i else -.10)
		# The knee bends while the leg comes forward and is straight under load.
		var lift := maxf(0.0, cos(_phase) * side)
		_shins[i].rotation.x = -lift * .95 * minf(_gait, 1.1) - _air * .55
		_arms[i].rotation.x = -forward * .55 * _gait + _air * clampf(climb * .06, -.4, .7)
		_arms[i].rotation.z = side * (.10 + .55 * _air + .012 * breath)
	_torso.position.y = .86 + absf(cos(_phase)) * .035 * _gait - .02 * _gait
	_torso.rotation = Vector3(-.05 - .085 * _gait, swing * .07 * _gait, 0)
	_head.rotation = Vector3(.04 + .06 * _gait + .012 * breath, -swing * .05 * _gait, 0)
