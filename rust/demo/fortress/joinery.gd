extends RefCounted
## Keep ornaments batched until their structural owner fractures. Record
## index ranges and a fastening point for each beam or joined assembly.

const Finish = preload("res://fortress/finishes.gd")
const UP := Vector3.UP
const X := Vector3.RIGHT
const Z := Vector3.BACK

var _finish: Finish
var _tool := SurfaceTool.new()
var _pennon: ArrayMesh
var _owner: MeshInstance3D
var _points := PackedVector3Array()
var _ends := PackedInt32Array()
var _count := 0


func _init(materials: Finish) -> void:
	_finish = materials
	_pennon = _fabric()


func begin(part: MeshInstance3D) -> void:
	_owner = part
	_points = PackedVector3Array()
	_ends = PackedInt32Array()
	_count = 0
	_tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	_tool.set_smooth_group(-1)


func end() -> void:
	_tool.generate_normals()
	_tool.index()
	# Keep the CPU arrays with the original mesh. Fetching them back from
	# the rendering server can stall the entire physics handoff on Vulkan.
	var arrays := _tool.commit_to_arrays()
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	mesh.set_meta("joinery_arrays", arrays)
	var trim := _child("Joinery", mesh, _finish.trim)
	trim.set_meta("original", trim.mesh)
	trim.set_meta("points", _points)
	trim.set_meta("ends", _ends)


func _pin(first: int, point: Vector3) -> void:
	# A shutter, hanging or lantern is one assembly, even if its pieces
	# span several cells. Keep all of its faces on the same body.
	_points.resize(first)
	_ends.resize(first)
	_points.append(point)
	_ends.append(_count)


func _child(label: String, mesh: Mesh, material: Material) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.name = label
	part.mesh = mesh
	part.material_override = material
	_owner.add_child(part, true)
	return part


func beam(a: Vector3, b: Vector3, width: float, thickness: float, color: Color) -> void:
	var axis := (b - a).normalized()
	var side := (X if absf(axis.y) > .999 else UP.cross(axis).normalized()) * width * .5
	var face := axis.cross(side).normalized() * thickness * .5
	var offsets := [side + face, face - side, -side - face, side - face]
	for i in 4:
		var u: Vector3 = offsets[i - 1]
		var v: Vector3 = offsets[i]
		_quad(a + u, b + u, b + v, a + v, color)
	_quad(a + offsets[0], a + offsets[1], a + offsets[2], a + offsets[3], color)
	_quad(b + offsets[3], b + offsets[2], b + offsets[1], b + offsets[0], color)
	_pin(_points.size(), (a + b) * 0.5)


func _quad(a: Vector3, b: Vector3, c: Vector3, d: Vector3, color: Color) -> void:
	_count += 6
	_tool.set_color(color)
	for point in [a, b, c, c, d, a]:
		_tool.add_vertex(point)


func lantern(p: Vector3) -> void:
	var first := _points.size()
	beam(p - UP * .46, p - UP * .31, .76, .76, Finish.INK)
	beam(p + UP * .31, p + UP * .46, .78, .78, Finish.INK)
	beam(p + UP * .46, p + UP * .58, .48, .48, Finish.BRASS)
	for x in [-.27, .27]:
		for z in [-.27, .27]:
			var edge := p + Vector3(x, 0, z)
			beam(edge - UP * .31, edge + UP * .31, .069, .069, Finish.INK)
	var core := BoxMesh.new()
	core.size = Vector3(.51, .62, .51)
	var ember := _child("Ember", core, _finish.flame)
	ember.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	ember.position = p
	var lamp := OmniLight3D.new()
	lamp.light_color = Color("ffac56")
	lamp.omni_range = 7.5
	lamp.light_energy = 3.6
	lamp.distance_fade_enabled = true
	lamp.distance_fade_begin = 44
	lamp.distance_fade_length = 18
	ember.add_child(lamp)
	ember.set_meta("pin", p)
	_pin(first, p)


func banner(base: Vector3, yaw: float) -> void:
	var first := _points.size()
	var top := base + UP * 4.7
	beam(base, top, .15, .15, Finish.TAR)
	beam(top, top + UP * .28, .27, .27, Finish.BRASS)
	var flag := _child("Pennon", _pennon, null)
	flag.position = top - UP * .09
	flag.rotation.y = yaw
	flag.extra_cull_margin = .65
	flag.set_meta("pin", base)
	_pin(first, base)


func _fabric() -> ArrayMesh:
	_tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	_tool.set_normal(Z)
	# Concave fly edge forms a swallowtail without fragment discard.
	for i in 12:
		for j in 4:
			for corner: Vector2 in [Vector2.ZERO, Vector2.RIGHT, Vector2.ONE,
					Vector2.ONE, Vector2.DOWN, Vector2.ZERO]:
				var uv := (Vector2(i, j) + corner) / Vector2(12, 4)
				var notch := (1.0 - absf(uv.y * 2 - 1)) * smoothstep(.7, 1, uv.x)
				_tool.set_uv(uv)
				_tool.add_vertex(Vector3(4.7 * uv.x - notch, -2.35 * uv.y, 0))
	var cloth := ShaderMaterial.new()
	cloth.shader = preload("res://fortress/pennon.gdshader")
	_tool.set_material(cloth)
	_tool.index()
	return _tool.commit()


## Heraldic hangings are separate from the pennons above. A ridged fold in
## the cloth catches the sunlight. The centre carries the same lozenge.
func standard(top: Vector3, normal: Vector3) -> void:
	var first := _points.size()
	var right := UP.cross(normal)
	var crossbar := top + normal * .31
	beam(crossbar - right * 1.24, crossbar + right * 1.24, .12, .12, Finish.INK)
	for side: int in [-1, 1]:
		var pin := right * side
		beam(top + pin - normal * .21, crossbar + pin, .15, .16, Finish.BRASS)
		beam(crossbar + pin * 1.17, crossbar + pin * 1.38, .23, .23, Finish.BRASS)
	var shape := PackedFloat32Array([-.93, -.82, -.47, 0, .47, .82, .93])
	for j in range(1, shape.size()):
		var u := shape[j - 1]
		var v := shape[j]
		var a := crossbar + right * u
		var b := crossbar + right * v
		var c := b - UP * (6.6 - absf(v) * 1.44) + normal * (.33 + sin(v * 7) * .16)
		var d := a - UP * (6.6 - absf(u) * 1.44) + normal * (.33 + sin(u * 7) * .16)
		var cloth := Finish.BRASS if j == 1 or j == shape.size() - 1 else Finish.RED
		_quad(a, b, b.lerp(c, .94), a.lerp(d, .94), cloth)
		_quad(a.lerp(d, .94), b.lerp(c, .94), c, d, Finish.BRASS)
	var middle := crossbar - UP * 2.45 + normal * .17
	for sign_x: int in [-1, 1]:
		for sign_y: int in [-1, 1]:
			var a := middle + UP * 1.11 * sign_y
			var b := middle + right * .61 * sign_x
			beam(a, b, .067, .14, Finish.IVORY)
	beam(middle - UP * .34, middle + UP * .34, .18, .16, Finish.BRASS)
	_pin(first, top)


func belt(center: Vector3, radius: float, color: Color) -> void:
	for i in 12:
		var outward := X.rotated(UP, TAU * i / 12)
		var edge := center + outward * radius
		var half := UP.cross(outward) * (radius * tan(PI / 12) + .034)
		beam(edge - half, edge + half, .32, .36, color)


## A narrow, iron-shuttered slit set in dressed stone.
func shutter(p: Vector3, radial: Vector3) -> void:
	var first := _points.size()
	var lateral := UP.cross(radial)
	for side: int in [-1, 1]:
		var lintel := p + UP * side * 1.06
		beam(lintel - lateral * .59, lintel + lateral * .59, .47, .22, Color("ceb292"))
		var stile := p + lateral * side * .34
		beam(stile - UP, stile + UP, .27, .27, Color("78655f"))
	beam(p - lateral * .24, p + lateral * .24, .16, 2, Finish.INK)
	for h: float in [-.54, .54]:
		var hinge := p + UP * h + radial * .119
		beam(hinge - lateral * .23, hinge + lateral * .23, .072, .084, Finish.BRASS)
	_pin(first, p)


# Small fittings share the parent's material split and attachment pins.
func writing_set() -> void:
	beam(Vector3(-.43, .888, -.03), Vector3(.28, .888, -.03), .45, .023, Finish.IVORY)
	for i in 4:
		var p := Vector3(-.34, .902, i * .065 - .14)
		beam(p, p + X * (.46 if i < 3 else .22), .012, .008, Finish.TAR)
	for i in 5:
		var p := Vector3(.46 + i * .085, .87, .16)
		beam(p, p + UP * (.30 + .04 * (i % 3)), .075, .26,
			[Finish.INK, Finish.RED, Finish.TAR, Color("26626c"), Finish.RED][i])
		beam(p + UP * .07, p + UP * .09, .08, .27, Finish.BRASS)
	beam(Vector3(-.54, .87, -.22), Vector3(-.54, 1.03, -.22), .15, .15, Finish.INK)
	beam(Vector3(-.54, 1.03, -.22), Vector3(-.67, 1.37, -.17), .04, .07, Finish.IVORY)


func chest_bands() -> void:
	for x: float in [-.56, .56]:
		beam(Vector3(x, -.36, 0), Vector3(x, .36, 0), .12, .78, Finish.INK)
		for y: float in [-.25, .26]:
			beam(Vector3(x, y, .38), Vector3(x, y, .4), .045, .045, Finish.BRASS)
	beam(Vector3(-.77, .12, 0), Vector3(.77, .12, 0), .76, .045, Finish.TAR)
	beam(Vector3(0, -.06, .39), Vector3(0, .2, .39), .17, .05, Finish.BRASS)
	beam(Vector3(0, .03, .42), Vector3(0, .1, .42), .04, .02, Finish.INK)


func place_setting(at: Vector3) -> void:
	beam(at - X * .17, at + X * .17, .34, .03, Finish.IVORY)
	beam(at - X * .1 + UP * .04, at + X * .1 + UP * .04, .17, .07, Finish.BRASS)
	var mug := at + Vector3(.22, 0, -.22)
	beam(mug, mug + UP * .19, .14, .14, Color("196469"))
	beam(mug + UP * .17, mug + UP * .19, .16, .16, Finish.BRASS)


# Turned pottery and tableware share the timber's draw call. A fastening
# point at the foot keeps each arrangement together after a fracture.
func vessel(at: Vector3, profile: Array, glaze: Color) -> void:
	var first := _points.size()
	for i in 12:
		var a := X.rotated(UP, -TAU * i / 12)
		var b := X.rotated(UP, -TAU * (i + 1) / 12)
		for j in range(1, profile.size()):
			var low: Vector2 = profile[j - 1]
			var high: Vector2 = profile[j]
			var p := at + UP * low.y
			var q := at + UP * high.y
			_quad(p + a * low.x, p + b * low.x, q + b * high.x, q + a * high.x,
				Finish.BRASS if j == profile.size() - 2 else glaze)
	_pin(first, at)


func bouquet(at: Vector3) -> void:
	var first := _points.size()
	vessel(at, [Vector2(.095, 0), Vector2(.105, .04), Vector2(.15, .16),
		Vector2(.14, .22), Vector2(.065, .31), Vector2(.08, .35), Vector2(.045, .35)], Color("197b80"))
	for i in 13:
		var dir := X.rotated(UP, i * 2.4)
		var length := .22 + .18 * sin(i * 3.7)
		var bud := at + dir * length + UP * (.86 - .62 * length + .09 * cos(i * 1.8))
		var root := at + UP * .32
		beam(root, bud, .014, .014, Color("3c6b38"))
		var leaf := root.lerp(bud, .36)
		beam(leaf, leaf + dir * .13 + UP * .085, .06, .018, Color("699747"))
		var flower: Color = [Color("ff7b5f"), Color("fff7de"), Color("f1ac35"), Color("b595db")][i % 4]
		var normal := (dir + UP * .55).normalized()
		for j in 5:
			var petal := dir.cross(UP).rotated(normal, TAU * j / 5)
			beam(bud, bud + petal * .067 + normal * .018, .046, .025, flower)
		beam(bud, bud + normal * .035, .043, .043, Finish.BRASS)
	_pin(first, at)


func blankets(at: Vector3) -> void:
	beam(at - X * .93, at + X * .93, .78, .16, Finish.IVORY)
	beam(at - X * .91 + UP * .12, at + X * .43 + UP * .12, .83, .11, Color("205768"))
	for x: float in [-.82, -.72, .29, .38]:
		beam(at + X * x - Z * .42 + UP * .18, at + X * x + Z * .42 + UP * .18, .045, .02, Color("dbad61"))
	beam(at + X * .51 + UP * .16, at + X * .89 + UP * .16, .63, .18, Color("f4d8ac"))


func runner(p: Vector3) -> void:
	var top := p + UP * .014
	beam(top - Z * 2.22, top + Z * 2.22, 1.95, .022, Color("8c2930"))
	for x: float in [-.89, -.78, .78, .89]:
		var center := top + UP * .014 + X * x
		beam(center - Z * 2.18, center + Z * 2.18, .042, .01, Finish.BRASS)
	for i in range(-2, 3):
		var mid := top + UP * .014 + Z * (.81 * i)
		for j in 4:
			beam(mid + X.rotated(UP, j * PI * .5) * .36,
				mid + X.rotated(UP, (j+1) * PI * .5) * .36, .059, .01, Finish.IVORY)
		beam(mid - X * .12, mid + X * .12, .22, .014, Finish.BRASS)


func shelves(room: String) -> void:
	# Two bays on the west-facing inner facet, above the seat or bed.
	var radial := Vector3(-.5, 0, .8660254) if room in ["Watch", "Crown"] else Z
	var side := UP.cross(radial)
	for row in 2:
		var mid := radial * 2.58 + UP * (1.69 + row * .54)
		beam(mid - side * .65, mid + side * .65, .38, .08, Finish.TAR)
		for end: float in [-.53, .53]:
			var p := mid + side * end
			beam(p + radial * .16 - UP * .29, p - radial * .13, .07, .07, Finish.PINE)
		for i in 6:
			var p := mid + side * (i * .104 - .49) + UP * .04
			var h := .23 + .035 * posmod(i * 7 + row + room.length(), 5)
			var binding: Color = [Finish.RED, Color("275756"), Finish.TAR, Finish.INK][(i + row) % 4]
			beam(p, p + UP * h, .09, .12, binding)
			beam(p + UP * .045, p + UP * .066, .096, .126, Finish.BRASS)
		vessel(mid + side * .32 + UP * .04, [Vector2(.095, 0), Vector2(.14, .14),
			Vector2(.07, .23), Vector2(.08, .27), Vector2(.055, .27)], Finish.IVORY if row else Color("246272"))
