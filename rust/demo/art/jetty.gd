extends Node3D
## Static scenery. Only the walkable boards participate in physics.

const BOAT := Vector3(4.95, 0, -36)
const YAW := -.135
const BOW := Vector3(.44, .68, 2.03)
const STERN := Vector3(.51, .6, -2.29)
const IVORY := Color("ffeec3")
const OAK := Color("87533b")
const TAR := Color("423239")
const ROPE := Color("d6a86a")
const PAINT := Color("ed4b23")
const UP := Vector3.UP

var _skiff: MeshInstance3D
var _surface := SurfaceTool.new()


func setup() -> void:
	var deck := StaticBody3D.new()
	deck.name = "Boardwalk"
	deck.collision_layer = 4
	deck.collision_mask = 0
	add_child(deck)
	_surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	_surface.set_smooth_group(-1)
	var joint := Vector3(8, 1.1, -27.45)
	_boards(deck, Vector3(8, 1.1, -40.05), joint, 35)
	# Extend past the steep shoreline until the walking capsule can climb off.
	_boards(deck, joint, Vector3(8, 4.95, -23.10), 16)
	_pilings()
	_pennant()
	var lamp := Vector3(6.78, 3.11, -39.7)
	_beam(lamp - UP * 1.5, lamp, .16, .16, OAK)
	_beam(lamp, lamp + UP * .1, .49, .49, TAR, 8)
	_beam(lamp + UP * .57, lamp + UP * .63, .54, .54, TAR, 8)
	_beam(lamp + UP * .63, lamp + UP * .87, .55, .55, Color("326263"), 8, .2)
	for i in 4:
		var foot := lamp + Vector3(.195, 0, 0).rotated(UP, i * PI / 2)
		_beam(foot, foot + UP * .61, .04, .04, TAR)
	_finish("Landing")
	_beam(lamp + UP * .1, lamp + UP * .57, .365, .365, IVORY, 8)
	_finish("Lantern", true)
	_boat()
	_skiff = _finish("Skiff")
	_skiff.position = BOAT
	_skiff.rotation.y = YAW


func _process(_delta: float) -> void:
	var camera := get_viewport().get_camera_3d()
	if not camera or camera.global_position.distance_squared_to(_skiff.global_position) > 90 * 90:
		return
	# Match the swell and cross wave in tide.gdshader, damping short waves along the keel.
	var t := Time.get_ticks_msec() * .001
	var swell := BOAT.x * .66 + BOAT.z * .41 + t * 1.2
	var cross_wave := BOAT.z * .89 - t
	_skiff.position.y = .054 * sin(swell) + .018 * sin(cross_wave)
	_skiff.rotation = Vector3(-.022 * cos(swell) - .016 * cos(cross_wave), YAW, .041 * cos(swell))


func _finish(label: String, glowing := false) -> MeshInstance3D:
	var paint := StandardMaterial3D.new()
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	paint.roughness = .86
	if glowing:
		paint.emission_enabled = true
		paint.emission = Color("ffa42e")
		paint.emission_energy_multiplier = 4
	_surface.generate_normals()
	_surface.index()
	var part := MeshInstance3D.new()
	part.name = label
	part.mesh = _surface.commit()
	part.material_override = paint
	part.visibility_range_end = 210
	if glowing:
		part.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(part)
	_surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	_surface.set_smooth_group(-1)
	return part


func _triangle(a: Vector3, b: Vector3, c: Vector3, tint: Color) -> void:
	_surface.set_color(tint)
	_surface.add_vertex(a)
	_surface.add_vertex(b)
	_surface.add_vertex(c)


func _quad(a: Vector3, b: Vector3, c: Vector3, d: Vector3, tint: Color) -> void:
	_triangle(a, b, c, tint)
	_triangle(c, d, a, tint)


# Four sides give rectangular lumber. More sides give posts, fittings and cordage.
func _beam(a: Vector3, b: Vector3, width: float, height: float, tint: Color, sides := 4, taper := 1.0) -> void:
	var axis := (b - a).normalized()
	var across := Vector3.RIGHT if absf(axis.y) > .999 else UP.cross(axis).normalized()
	var vertical := axis.cross(across)
	var ring := PackedVector3Array()
	for i in sides:
		var angle := TAU * (i + .5) / sides
		ring.append((across * width * cos(angle) + vertical * height * sin(angle)) / (2 * cos(PI / sides)))
	for i in sides:
		var u := ring[i - 1]
		var v := ring[i]
		_quad(a + u, b + u * taper, b + v * taper, a + v, tint)
		_triangle(a, a + u, a + v, tint)
		_triangle(b, b + v * taper, b + u * taper, tint)


func _boards(body: StaticBody3D, a: Vector3, b: Vector3, count: int) -> void:
	var step := (b - a) / count
	var normal := step.cross(Vector3.RIGHT).normalized()
	var shape := BoxShape3D.new()
	shape.size = Vector3(2.46, .16, a.distance_to(b))
	var floor_shape := CollisionShape3D.new()
	floor_shape.shape = shape
	floor_shape.position = (a + b) * .5 - normal * .08
	floor_shape.rotation.x = -atan2(step.y, step.z)
	body.add_child(floor_shape)
	for x in [-.94, .94]:
		var offset := Vector3(x, 0, 0) - normal * .29
		_beam(a + offset, b + offset, .22, .29, Color("67433a"))
	for i in count:
		var base := a + step * i - normal * .08
		var tint := Color("ba8661").lightened(.068 * sin(i * 83.1))
		_beam(base, base + step * .953, 2.5 + .065 * sin(i * 41.3), .16, tint)
		for x in [-.94, .94]:
			var peg := base + step * .47 + Vector3(x, 0, 0)
			_beam(peg + normal * .079, peg + normal * .085, .048, .048, TAR, 6)


func _rope(a: Vector3, b: Vector3, sag: float) -> void:
	var last := a
	for i in range(1, 9):
		var t := i / 8.0
		var end := a.lerp(b, t) - UP * sag * 4 * t * (1 - t)
		_beam(last, end, .047, .047, ROPE, 5)
		last = end


func _pilings() -> void:
	for x in [6.78, 9.22]:
		var last := Vector3.ZERO
		for i in 5:
			var p := Vector3(x, 0, -27.7 - 3 * i)
			var top := p + UP * (1.91 + .067 * sin(i * 5.3))
			_beam(p - UP * [2.4, 3.2, 4, 6, 8.5][i], p + UP * .31, .3, .3, TAR, 8)
			_beam(p + UP * .31, top, .3, .3, OAK, 8)
			_beam(top, top + UP * .022, .298, .298, Color("c48f60"), 8)
			for j in 3:
				var tie := p + UP * (1.57 + .055 * j)
				_beam(tie, tie + UP * .049, .346, .346, ROPE, 8)
			var knot := p + UP * 1.65
			if i > 0 and (x > 8 or i == 1):
				_rope(last, knot, .32)
			last = knot
	_rope(Vector3(6.78, 1.65, -33.7), BOAT + BOW.rotated(UP, YAW) + UP * .1, .26)
	_rope(Vector3(6.78, 1.65, -39.7), BOAT + STERN.rotated(UP, YAW) + UP * .1, .3)


func _pennant() -> void:
	var root := Vector3(9.22, 4.86, -39.7)
	_beam(root - UP * 3.1, root + UP * .19, .13, .13, OAK, 8, .63)
	_beam(root + UP * .19, root + UP * .32, .15, .15, ROPE, 8)
	# Fold a tapered Nordic cross banner around the breeze.
	var folds := [Vector3.ZERO, Vector3(.37, -.06, .13), Vector3(.55, -.04, .16),
		Vector3(1.0, .04, -.01), Vector3(1.52, -.11, -.16), Vector3(2.03, -.25, .02)]
	var lanes: Array[float] = [0.0, .41, .59, 1.0]
	for i in range(1, folds.size()):
		var a: Vector3 = folds[i - 1]
		var b: Vector3 = folds[i]
		var left := UP * (1.06 - .43 * a.x)
		var right := UP * (1.06 - .43 * b.x)
		for j in 3:
			var tint := IVORY if j == 1 or i == 2 else Color("de3023")
			var u := root + a - left * lanes[j]
			var v := root + b - right * lanes[j]
			var w := root + b - right * lanes[j + 1]
			var y := root + a - left * lanes[j + 1]
			_quad(u, v, w, y, tint)
			_quad(y, w, v, u, tint)


func _boat() -> void:
	# Half breadth, rail height and distance along the keel. Mirror around the stem.
	var stations := [Vector3(.51, .6, -2.35), Vector3(.82, .5, -1.6), Vector3(.97, .44, -.45),
		Vector3(.93, .46, .6), Vector3(.77, .54, 1.39), Vector3(.47, .68, 2.03), Vector3(.06, .88, 2.56)]
	var hull: Array[PackedVector3Array] = []
	for side in [-1, 1]:
		for i in stations.size():
			var p: Vector3 = stations[i if side < 0 else -1 - i]
			p.x *= side
			hull.append(PackedVector3Array([
				Vector3(p.x * .49, -.34, p.z * .87), Vector3(p.x * .84, -.075, p.z * .96),
				Vector3(p.x * .94, p.y - .23, p.z * .99), Vector3(p.x * .97, p.y - .17, p.z),
				p - UP * .074, p, Vector3(p.x * .91, p.y, p.z * .97),
				Vector3(p.x * .9, p.y - .09, p.z * .97), Vector3(p.x * .7, .116, p.z * .87)
			]))
	var colors := [TAR, PAINT, IVORY, PAINT, Color("ff6c30"), IVORY, OAK, Color("934329")]
	for i in hull.size():
		var a := hull[i - 1]
		var b := hull[i]
		for k in colors.size():
			_quad(a[k], a[k + 1], b[k + 1], b[k], colors[k])
		_triangle(UP * .116, b[-1], a[-1], OAK)
		_triangle(UP * -.34, a[0], b[0], TAR)
	for pin: Vector3 in [BOW, STERN]:
		_beam(pin - UP * .06, pin + UP * .2, .12, .12, OAK, 6)
		_beam(pin + UP * .19, pin + UP * .23, .16, .16, IVORY, 6)
	for plank: Vector2 in [Vector2(-1.22, .74), Vector2(.15, .81), Vector2(1.32, .645)]:
		var seat := Vector3(0, .336, plank.x)
		_beam(seat - Vector3.RIGHT * plank.y, seat + Vector3.RIGHT * plank.y, .33, .079, Color("dd9855"))
	for side in [-1, 1]:
		var grip := Vector3(.22 * side, .415, -1.65 * side)
		var blade := Vector3(.42 * side, .407, .98 * side)
		_beam(grip, blade, .076, .076, ROPE, 7)
		_beam(blade, blade + Vector3.BACK * (.77 * side), .092, .031, Color("f5ab40"), 4, 2.23)
		_beam(grip.lerp(blade, .45), grip.lerp(blade, .54), .089, .089, TAR, 7)
