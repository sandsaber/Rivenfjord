extends Node3D
## The two routes meet in the court at 28 metres. The west road descends
## through the natural skylight to the old gallery. The east road ends at sea.
## All load-bearing parts are ordinary, independently addressable MeshInstance3Ds.

const Finish = preload("res://fortress/finishes.gd")
const Joinery = preload("res://fortress/joinery.gd")
const Solids = preload("res://fortress/solids.gd")
const UP := Vector3.UP
const X := Vector3.RIGHT
const Z := Vector3.BACK
const SIDE := PI * .5
const COURT := 28.0
const WALK := 34.0

var _field: VoxelGeneratorFjord
var _solids := Solids.new()
var _finish := Finish.new()
var _trim := Joinery.new(_finish)
var _legacy_layout := false
var _hollow := true


func setup(field: VoxelGeneratorFjord, layout := preload("structure.gd").CURRENT_LAYOUT) -> void:
	_legacy_layout = layout == 1
	_hollow = layout >= 3
	_field = field
	_bridge()
	_gallery()
	_harbour()
	_fort()
	_hall()


# Append after the original castle. Names are persistent source IDs.
# The same actor, graph and body resolver own both the yard and its debris.
func timber_yard() -> void:
	var supports := []
	for side in [-1, 1]:
		var id := "YardPostW" if side < 0 else "YardPostE"
		var post := _foot(id, Vector3(16 + side * 2.5, 15, -12), .9, 1.15, "pine")
		supports.append(id)
		_trim.begin(post)
		var top := post.get_aabb().end.y
		for h in [top - .26, top - .53]:
			_trim.beam(UP * h, UP * (h + .11), .96, 1.21, Finish.INK)
		_trim.end()
	var beam := _block("YardLintel", Vector3(16, 15.43, -12), Vector3(7, .86, 1.2), "cedar", supports)
	_trim.begin(beam)
	for x in [-2.5, 2.5]:
		_trim.beam(Vector3(x, -.44, 0), Vector3(x, .44, 0), .22, 1.24, Finish.INK)
	_trim.end()
	_block("YardCap", Vector3(16, 16.06, -12), Vector3(7.5, .4, 1.55), "copper", ["YardLintel"])
	for index in 3:
		var x := 11.0 + index * 1.85
		var z := -9.0
		var name_id := "YardCargo%d" % index
		var crate := _foot(name_id, Vector3(x, 13.25, z), 1.72, 1.75, "cedar")
		_trim.begin(crate)
		var lid := crate.get_aabb().end.y
		for h in [lid - .15, lid - 1.35]:
			_trim.beam(UP * h, UP * (h + .10), 1.78, 1.81, Finish.TAR)
		for face in [-.89, .89]:
			_trim.beam(Vector3(-.78, lid - 1.22, face), Vector3(.78, lid - .15, face), .075, .13, Finish.PINE)
		_trim.end()
		var drum := _part("YardBarrel%d" % index, _solids.drum(.66, .66, 1.55), Vector3(x, 14.025, z),
			"pine", [name_id])
		_trim.begin(drum)
		for h in [-.61, .52]:
			for i in 12:
				var p := Vector3.RIGHT.rotated(UP, TAU * (i - .5) / 12)
				var q := Vector3.RIGHT.rotated(UP, TAU * (i + .5) / 12)
				_trim.beam(p * .705 + UP * h, q * .705 + UP * h, .055, .105, Finish.INK)
		_trim.end()


func charred_wood() -> Material:
	return _finish.paint["charred"]


func cut_finish(id: int) -> Material:
	match id:
		1: return stone_core()
		2: return _finish.paint.wood_core
		3: return _finish.paint.brick_core
		4: return _finish.paint.concrete_core
	return null


func stone_core() -> Material:
	return _finish.paint["rubble"]


## Supports point to earlier siblings. A part with no dependencies is bedded
## into the rock. Decorative children are local to the part they adorn.
func _part(label: String, mesh: Mesh, position_m: Vector3, finish: String,
		rests_on: Array, yaw := 0.0) -> MeshInstance3D:
	var piece := MeshInstance3D.new()
	piece.name = label
	piece.position = position_m
	piece.rotation.y = yaw
	piece.mesh = mesh
	piece.material_override = _finish.paint[finish]
	piece.set_meta("destructible", Finish.TYPES[finish])
	if rests_on.is_empty():
		piece.set_meta("foundation", true)
	else:
		piece.set_meta("supports", PackedStringArray(rests_on))
	add_child(piece)
	return piece


## A piece with legs or boards thinner than a sample of the walls. The
## district samples it finer.
func _furniture(label: String, mesh: Mesh, position_m: Vector3, finish: String,
		rests_on: Array, yaw: float) -> MeshInstance3D:
	var piece := _part(label, mesh, position_m, finish, rests_on, yaw)
	piece.set_meta("furniture", true)
	return piece


func _block(label: String, center: Vector3, size: Vector3, finish: String,
		rests_on: Array, yaw := 0.0) -> MeshInstance3D:
	return _part(label, _solids.box(size), center, finish, rests_on, yaw)


func _bed(x: float, z: float, width: float, depth: float) -> float:
	var low := INF
	for dx in [-.5, 0, .5]:
		for dz in [-.5, 0, .5]:
			low = minf(low, _field.height_at(x + width * dx, z + depth * dz))
	return floorf(low) - .5


func _foot(label: String, top: Vector3, width: float, depth: float, finish := "granite") -> MeshInstance3D:
	var height := maxf(.5, top.y - _bed(top.x, top.z, width, depth))
	return _block(label, top - UP * height * .5, Vector3(width, height, depth), finish, [])


## Extrude a stone spandrel with a real open soffit. The origin is at the
## centre of its bounding box, and the springing line passes through its base.
func _arch(label: String, top: Vector3, width: float, rise: float, radius: float,
		depth: float, rests_on: Array, yaw := 0.0) -> MeshInstance3D:
	var half := width * .5
	var h := rise * .5
	var profile := PackedVector2Array([Vector2(-half, -h)])
	for i in 17:
		var theta := PI * i / 16.0
		profile.append(Vector2(-radius * cos(theta), radius * sin(theta) - h))
	profile.append_array([Vector2(half, -h), Vector2(half, h), Vector2(-half, h)])
	var arch := _part(label, _solids.extrude(profile, depth), top - UP * h, "granite", rests_on, yaw)
	_trim.begin(arch)
	for side: int in [-1, 1]:
		var origin := Vector3(0, -h, side * depth * .5)
		for i in 16:
			var a := origin + Vector3(-1, 0, 0).rotated(Z, -PI * i / 16.0) * (radius + .22)
			var b := origin + Vector3(-1, 0, 0).rotated(Z, -PI * (i + 1) / 16.0) * (radius + .22)
			_trim.beam(a.lerp(b, .016), b.lerp(a, .016), .24, .45,
				Color("d2b999") if i % 2 else Color("b69f87"))
		var lip := origin + UP * (rise - .16)
		_trim.beam(lip - X * half, lip + X * half, .34, .27, Color("d2b999"))
	_trim.end()
	return arch


func _bridge() -> void:
	for i in 4:
		var p := Vector3(-100 + i * 10, 22.5, -60)
		var pier := "Pier%d" % i
		_foot(pier, p, 2.4, 4.8)
		_block("Capital%d" % i, p + UP * .375, Vector3(3.35, .75, 5), "pale", [pier])
	for i in 3:
		var p := Vector3(-95 + i * 10, COURT, -60)
		var span := "Span%d" % i
		var arch := _arch(span, p, 10, 4.75, 3.8, 4, ["Capital%d" % i, "Capital%d" % (i + 1)])
		# An end let into the bank is held by the rock around it.
		for side: int in [-1, 1]:
			var low := p + Vector3(side * 4.5, -4, 0)
			if _field.sdf_at(low.x, low.y, low.z) < 0.0:
				arch.set_meta("bank", AABB(Vector3(-5 if side < 0 else 4, -2.375, -2), Vector3(1, 4.75, 4)))
		for side: int in [-1, 1]:
			var rail := _block("Rail%d_%d" % [i, side], p + Vector3(0, .5, side * 1.73),
				Vector3(10, 1, .53), "pale", [span])
			_trim.begin(rail)
			_trim.beam(Vector3(-5, .52, 0), Vector3(5, .52, 0), .63, .18, Finish.INK)
			for x in [-4.6, 4.6]:
				_trim.beam(Vector3(x, -.5, 0), Vector3(x, .92, 0), .75, .75, Color("ad9380"))
			if i != 1:
				_trim.lantern(Vector3(-4.6 if i == 0 else 4.6, 1.38, 0))
			_trim.end()


## Smooth collision follows the nosings. Individual treads are part of the trim
## batch so the walking capsule never needs to jump a vertical riser.
func _flight(label: String, a: Vector3, b: Vector3, width: float, rests_on: Array, rails := true) -> void:
	var delta := b - a
	var length := Vector2(delta.x, delta.z).length()
	var half := length * .5
	var h := delta.y * .5
	var profile := PackedVector2Array([
		Vector2(-half, -h - .3), Vector2(half, h - .3),
		Vector2(half, h + .3), Vector2(-half, -h + .3)
	])
	var flight := _part(label, _solids.extrude(profile, width), (a + b) * .5 - UP * .3,
		"tar", rests_on, atan2(-delta.z, delta.x))
	var start := Vector3(-half, .3 - h, 0)
	var end := Vector3(half, .3 + h, 0)
	var count := ceili(absf(delta.y) / .2)
	_trim.begin(flight)
	for i in count:
		var step := start.lerp(end, (i + .5) / count)
		var edge := Z * (width * .5 + .045)
		_trim.beam(step - edge, step + edge, length / count * .98, .16,
			Finish.PINE if i % 3 else Color("d58b54"))
	if rails:
		for side: int in [-1, 1]:
			var offset := Z * (width * .5 - .08) * side
			var posts := ceili(length / 2)
			for i in posts + 1:
				var p := start.lerp(end, float(i) / posts) + offset
				_trim.beam(p - UP * .25, p + UP, .15, .15, Finish.TAR)
			for y: float in [.47, 1.0]:
				var lift := offset + UP * y
				_trim.beam(start + lift, end + lift, .14, .14, Finish.PINE)
	_trim.end()


func _gallery() -> void:
	# Two lit ribs pick up the visitor before the hole in the mountain.
	for i in 2:
		var x := -73 - 14 * i
		var z := -34 if i == 0 else -39
		var legs := []
		for side: int in [-1, 1]:
			var label := "Crypt%d_%d" % [i, side]
			var pillar := _block(label, Vector3(x, 6, z + side * 4), Vector3(1.5, 5, 1.5), "brick", [])
			legs.append(label)
			_trim.begin(pillar)
			for y: float in [-.89, 2.26]:
				_trim.beam(UP * (y - .21), UP * (y + .21), 1.84, 1.84, Finish.INK)
			_trim.beam(Vector3(0, .45, side * -.7), Vector3(0, .45, side * -1.32), .25, .2, Finish.TAR)
			_trim.lantern(Vector3(0, 1, side * -1.32))
			_trim.end()
		_arch("CryptArch%d" % i, Vector3(x, 12.5, z), 9.5, 4, 3.25, 1.4, legs, SIDE)

	# Switch back inside the skylight before climbing over the north lip.
	_block("CellarLanding", Vector3(-112.5, 7.55, -37.75), Vector3(3, 8.7, 5), "brick", [])
	_block("Lightwell", Vector3(-101.5, 11.6, -39.25), Vector3(3, 15.6, 2.5), "brick", [])
	_foot("WestLanding", Vector3(-101.5, COURT, -60), 3, 4)
	_flight("CryptSteps", Vector3(-103, 4.4, -36.5), Vector3(-111, 11.9, -36.5), 2.5, [])
	_flight("ReturnSteps", Vector3(-111, 11.9, -39), Vector3(-103, 19.4, -39), 2.5,
		["CellarLanding", "Lightwell"])
	_flight("WestStair", Vector3(-101.5, 19.4, -40.5), Vector3(-101.5, COURT, -58), 2.5,
		["Lightwell", "WestLanding"])


func _harbour() -> void:
	_trestle("EastLanding", Vector3(-32, 20, -56), 4.5, 4)
	_trestle("QuayLanding", Vector3(-32, 5.5, -75.5), .7, 1)
	_flight("EastStair", Vector3(-42.5, COURT, -56), Vector3(-33.5, 20, -56), 2.9, ["EastLanding"])
	_flight("CliffStair", Vector3(-32, 20, -57.5), Vector3(-32, 5.5, -74), 2.8,
		["EastLanding", "QuayLanding"])
	var posts := []
	for x in [-26, -20]:
		for z in [-77, -74]:
			var post := "Mooring%d_%d" % [-x, -z]
			var bottom := _bed(x, z, .6, .6)
			var height := 1.05 - bottom
			_part(post, _solids.drum(.37, .31, height, 8), Vector3(x, bottom + height * .5, z), "tar", [])
			posts.append(post)
	var pier := _block("Quay", Vector3(-23.25, 1.35, -75.5), Vector3(7.5, .6, 3.8), "pine", posts)
	_trim.begin(pier)
	for x in [-2.75, 3.25]:
		for z in [-1.5, 1.5]:
			var p := Vector3(x, .3, z)
			_trim.beam(p, p + UP * .91, .46, .46, Finish.TAR)
			for i in 3:
				_trim.beam(p + UP * (.6 + .065 * i), p + UP * (.65 + .065 * i), .52, .52, Finish.BRASS)
			if z > 0:
				_trim.lantern(p + UP * 1.37)
	_trim.end()
	_flight("QuaySteps", Vector3(-30.5, 5.5, -75.5), Vector3(-27, 1.65, -75.5), 2.8,
		["QuayLanding", "Quay"])


func _trestle(label: String, deck: Vector3, tide_line: float, bays: int) -> void:
	var shoe := label + "Shoe"
	var pier := _foot(shoe, Vector3(deck.x, tide_line, deck.z), 3, 3, "render")
	_trim.begin(pier)
	var lip := pier.get_aabb().end.y
	_trim.beam(UP * (lip - .4), UP * lip, 3.24, 3.24, Finish.INK)
	_trim.beam(UP * (lip - .46), UP * (lip - .37), 3.21, 3.21, Finish.BRASS)
	_trim.end()
	var legs := []
	var height := deck.y - .7 - tide_line
	var dy := UP * (height / bays)
	for i in 4:
		var outward := X.rotated(UP, SIDE * i)
		var across := Z.rotated(UP, SIDE * i)
		var foot := (outward - across) * 1.16
		var leg := label + "Leg%d" % i
		legs.append(leg)
		var post := _block(leg, deck + foot - UP * (.7 + height * .5), Vector3(.53, height, .53),
			"tar", [shoe])
		_trim.begin(post)
		for j in bays:
			var start := -UP * (height * .5) + dy * j
			var end := start + across * 2.32 + dy
			_trim.beam(start, start + UP * .35, .63, .63, Finish.INK)
			_trim.beam(start + UP * .29, start + UP * .35, .66, .66, Finish.BRASS)
			_trim.beam(start + UP * .19, end - dy + UP * .19, .28, .25, Finish.PINE)
			_trim.beam(start + UP * .27, end - UP * .09, .29, .26, Finish.PINE)
			_trim.beam(end - dy + UP * .27, start + dy - UP * .09, .25, .26, Finish.PINE)
		_trim.end()
	var landing := _block(label, deck - UP * .35, Vector3(3, .7, 3), "pine", legs)
	_trim.begin(landing)
	var edge := 1.22 if bays > 1 else -1.22
	var corner := Vector3(edge, .35, edge)
	_trim.beam(corner, corner + UP, .26, .26, Finish.TAR)
	_trim.lantern(corner + UP * 1.46)
	_trim.end()


# The tower plinth owns the corner. Cut the exact mating profile out
# of the courtyard instead of stacking two solids in the same space.
const TOWER_RADIUS := 3.5
const TOWER_CENTRES := [Vector2(-68, -66), Vector2(-44, -66), Vector2(-68, -44), Vector2(-44, -44), Vector2(-68, -54)]


func _court(label: String, top: Vector3) -> void:
	if _legacy_layout:
		_foot(label, top, 7, 9.5, "pale")
		return
	var profile := PackedVector2Array([Vector2(-3.5, -4.75), Vector2(3.5, -4.75),
		Vector2(3.5, 4.75), Vector2(-3.5, 4.75)])
	for centre: Vector2 in TOWER_CENTRES:
		var offset := centre - Vector2(top.x, top.z)
		if absf(offset.x) > 7.5 or absf(offset.y) > 8.75:
			continue
		var footprint := PackedVector2Array()
		for i in 12:
			var angle := TAU * (i + 0.5) / 12
			footprint.append(offset + Vector2(cos(angle), sin(angle)) * (TOWER_RADIUS / cos(PI / 12)))
		var result := Geometry2D.clip_polygons(profile, footprint)
		assert(result.size() == 1)
		profile = result[0]
	var height := maxf(.5, top.y - _bed(top.x, top.z, 7, 9.5))
	_part(label, _solids.extrude(profile, height, true), top - UP * height * .5, "pale", [])


func _fort() -> void:
	for i in 3:
		for j in 2:
			var p := Vector3(-63 + i * 7, COURT, -59.75 + j * 9.5)
			_court("Court%d_%d" % [i, j], p)

	_tower("Raven", -68, -66, 4.0, 7.5)
	_tower("Beacon", -44, -66, 0, 0)
	_tower("Crown", -68, -44, 9.0, 11.0)
	_tower("Salt", -44, -44, 5.5, 8.75)
	_tower("Watch", -68, -54, 0, 0)
	_curtain("North", Vector3(-56, COURT, -66), 17, 0)
	_curtain("South", Vector3(-56, COURT, -44), 17, PI)
	_curtain("East", Vector3(-44, COURT, -60.5), 4, -SIDE)
	_curtain("EastReturn", Vector3(-44, COURT, -50.5), 6, -SIDE)
	_curtain("West", Vector3(-68, COURT, -49), 3, SIDE)
	for x in [-62, -56, -50]:
		_buttress("NorthButtress%d" % -x, Vector3(x, COURT, -67.5), SIDE)
	for z in [-60.5, -50.5]:
		_buttress("EastButtress%d" % -z, Vector3(-42.5, COURT, z), 0)
	_gate("CaveGate", Vector3(-68, COURT, -60), 3.5)
	_gate("SeaGate", Vector3(-44, COURT, -56), 3)
	_flight("WallSteps", Vector3(-62, COURT, -63.25), Vector3(-53, WALK, -63.25), 2.5,
		["Court0_0", "NorthWall1"], false)
	_block("WallLanding", Vector3(-51.5, WALK - .4, -63.25), Vector3(3, .8, 2.5),
		"pine", ["NorthWall1"])


func _gate(label: String, p: Vector3, width: float) -> void:
	var base := label + "Base"
	_foot(base, p - X * ((width - 3) * .5), width, 5)
	var jambs := []
	for side: int in [-1, 1]:
		var name_plate := label + "Post%d" % side
		var jamb := _block(name_plate, p + Vector3(0, 1.5, 2.25 * side), Vector3(3, 3, .5), "pale", [base])
		var tip := X * (2 if width == 3 else -2)
		_trim.begin(jamb)
		_trim.beam(tip * .74, tip, .25, .21, Finish.INK)
		_trim.lantern(tip + UP * .56)
		_trim.end()
		jambs.append(name_plate)
	_arch(label, p + UP * 6, 5, 3, 2, 3, jambs, SIDE)
	_merlons(label, p + UP * 6, 5, SIDE if width > 3 else -SIDE)


func _buttress(label: String, p: Vector3, yaw: float) -> void:
	var forward := X.rotated(UP, yaw)
	var outer := p + forward * 3
	var half := (p.y - _bed(outer.x, outer.z, 1.6, 1.6)) * .5
	var outline := PackedVector2Array([
		Vector2(-1.5, -half), Vector2(1.5, -half), Vector2(1.5, -1.65),
		Vector2(.65, -.55), Vector2(.65, half - 2), Vector2(-.42, half), Vector2(-1.5, half)
	])
	var buttress := _part(label, _solids.extrude(outline, 1.55), p + forward * 1.5 - UP * half, "pale", [], yaw)
	_trim.begin(buttress)
	_trim.beam(Vector3(1.61, -1.75, 0), Vector3(-1.5, -1.75, 0), 1.78, .35, Color("77635b"))
	_trim.beam(Vector3(.8, half - 2, 0), Vector3(-1.5, half - 2, 0), 1.78, .32, Color("77635b"))
	_trim.beam(Vector3(.74, half - 2, 0), Vector3(-.39, half + .05, 0), 1.75, .16, Finish.INK)
	_trim.end()


func _curtain(label: String, p: Vector3, length: float, yaw: float) -> void:
	var count := ceili(length / 9)
	var span := length / count
	for i in count:
		var axis := Basis(UP, yaw)
		var center := p + axis.x * (span * (i + .5) - length * .5)
		var extent := (axis * Vector3(span, 0, 3)).abs()
		var base := label + "Foot%d" % i
		var wall := label + "Wall%d" % i
		_foot(base, center, extent.x, extent.z)
		var panel: MeshInstance3D
		if span > 7:
			panel = _window_wall(wall, base, center, span, yaw)
		else:
			panel = _block(wall, center + UP * 3, Vector3(span, 6, 3), "granite", [base], yaw)
		_trim.begin(panel)
		var h := panel.get_aabb().end.y
		for y: float in [.16 - h, h - .18]:
			for z: float in [-1.52, 1.52]:
				for lintel in 8:
					var a := Vector3(span * (lintel / 8.0 - 0.5), y, z)
					_trim.beam(a, a + X * (span / 8.0), .23, .29, Color("c2ae94"))
		for j in 4:
			var corbel := Vector3(span * ((j + .5) / 4 - .5), h - .23, -1.6)
			_trim.beam(corbel, corbel - UP * .65, .35, .39, Color("877872"))
		if span > 7:
			for x: float in [-2.1, 2.1]:
				for z: float in [-1.5, 1.5]:
					var sill := Vector3(x, -h, z)
					for side: int in [-1, 1]:
						var jamb := sill + X * side * .69
						_trim.beam(jamb, jamb + UP * 2.25, .27, .27, Color("a2896e"))
					for j in 8:
						var a := X.rotated(Z, PI * j / 8) * .69
						var b := X.rotated(Z, PI * (j + 1) / 8) * .69
						var apex := sill + UP * 2.25
						_trim.beam(apex + a, apex + b, .34, .27, Color("e1c49b"))
		else:
			_trim.standard(Vector3(0, 1.9, -1.5), -Z)
		_trim.end()
		_merlons(wall, center + UP * 6, span, yaw)


func _window_wall(label: String, base: String, p: Vector3, width: float, yaw: float) -> MeshInstance3D:
	# Splitting the sill off keeps the extrusion simple even with two open windows.
	var sill := label + "Sill"
	_block(sill, p + UP * .75, Vector3(width, 1.5, 3), "pale", [base], yaw)
	var outline := PackedVector2Array([Vector2(-width * .5, -2.25)])
	for x: float in [-2.1, 2.1]:
		outline.append(Vector2(x - .55, -2.25))
		for i in 9:
			var a := PI * i / 8
			outline.append(Vector2(x - cos(a) * .55, sin(a) * .55))
		outline.append(Vector2(x + .55, -2.25))
	outline.append_array([Vector2(width * .5, -2.25), Vector2(width * .5, 2.25), Vector2(-width * .5, 2.25)])
	return _part(label, _solids.extrude(outline, 3), p + UP * 3.75, "granite", [sill], yaw)


func _merlons(wall: String, p: Vector3, width: float, yaw: float) -> void:
	var count := maxi(2, roundi(width / 2.3))
	var step := width / count
	var edge := width * .5
	var profile := PackedVector2Array([Vector2(-edge, -.95), Vector2(edge, -.95), Vector2(edge, -.17)])
	for j in count:
		var x := edge - (j + .5) * step
		var r := step * .27
		profile.append_array([Vector2(x + r, -.17), Vector2(x + r, .84), Vector2(x + r - .095, .95),
			Vector2(x - r + .095, .95), Vector2(x - r, .84), Vector2(x - r, -.17)])
	profile.append(Vector2(-edge, -.17))
	var center := p + UP * .95 - Z.rotated(UP, yaw) * 1.08
	_part(wall + "Crown", _solids.extrude(profile, .84), center, "pale", [wall], yaw)


func _tower(label: String, x: float, z: float, loft: float, roof: float) -> void:
	# The rock at Crown reaches 32 m. Enter from the west wall walk.
	var raised := _hollow and label == "Crown"
	var center := Vector3(x, WALK if raised else COURT, z)
	if raised:
		loft = 4.
	var bottom := _bed(x, z, 7, 7)
	var base := label + "Base"
	if _hollow and not raised:
		# Bed tall coastal piers against the actual polygon, not the
		# unoccupied seaward corners of the square around it.
		bottom = INF
		for i in 12:
			var edge := X.rotated(UP, TAU * (i + .5) / 12) * (TOWER_RADIUS / cos(PI / 12))
			bottom = minf(bottom, _field.height_at(x + edge.x, z + edge.z))
		bottom = floorf(bottom * 2.) * .5
	var rise := COURT - bottom
	var plinth := _part(base, _solids.drum(3.75 if _legacy_layout else TOWER_RADIUS, TOWER_RADIUS, rise), Vector3(x, COURT - rise * .5, z), "granite", [])
	var outward := {"Beacon": 1, "Raven": 5, "Crown": 8, "Watch": 6, "Salt": 11}
	var face: int = outward[label]
	_trim.begin(plinth)
	_trim.belt(UP * (rise * .5 - .27), 3.52, Color("c9ac87"))
	if rise > 9:
		_trim.belt(UP * (rise * .5 - 7), 3.52 + 1.75 / rise, Color("796862"))
		if _hollow:
			var outward_axis := X.rotated(UP, TAU * face / 12)
			_trim.standard(outward_axis * TOWER_RADIUS + UP * (rise * .5 - .72), outward_axis)
		else:
			for i in [-2, 0, 2]:
				var radial := X.rotated(UP, TAU * (face + i) / 12)
				_trim.shutter(radial * (3.53 + 1.55 / rise) + UP * (rise * .5 - 5.26), radial)
	_trim.end()
	var rim := label + "Gallery"
	var yaw: float = {"Raven": 0., "Beacon": -SIDE, "Crown": SIDE, "Salt": PI, "Watch": 0.}[label]
	if _hollow:
		if raised:
			# Keep the buried footing separate from the masonry above the court.
			_part("CrownPedestal", _solids.drum(TOWER_RADIUS, TOWER_RADIUS, WALK - COURT),
				center - UP * (WALK - COURT) * .5, "granite", [base])
			base = "CrownPedestal"
		_tower_room(label, center, yaw, base)
	else:
		var drum := _part(label, _solids.drum(3.5, 3.5, 5), center + UP * 2.5, "granite", [base])
		_trim.begin(drum)
		for i in 12:
			var radial := X.rotated(UP, TAU * i / 12)
			var foot := radial * 3.55 + UP * 1.8
			_trim.beam(foot + UP * .33, foot + radial * .44 + UP * .67, .37, .43, Color("ab917b"))
			var offset := posmod(i - face + 6, 12) - 6
			if offset == 0:
				_trim.standard(radial * 3.5 + UP * 1.95, radial)
			elif absi(offset) in [1, 3] and label != "Watch":
				_trim.shutter(radial * 3.5, radial)
		_trim.end()
		# Raise the lip just above the wall walk where the corbels overlap it.
		_part(rim, _solids.drum(3.63 if _legacy_layout else TOWER_RADIUS, 4.05 if _legacy_layout else TOWER_RADIUS, 1.03), center + UP * 5.515, "pale", [label])
	var walk := center + UP * 6.03
	if loft == 0:
		if _hollow:
			_parapet(rim, walk, x > -55)
		else:
			_battlement(rim, walk, x > -55)
		return

	var spring := walk
	var rests := [rim]
	if loft > 4:
		var belfry := label + "Belfry"
		var height := loft - 4
		if _hollow:
			_part(belfry, _solids.tower_wall(3.1, height, 8, 15), walk, "brick", rests, yaw)
		else:
			_part(belfry, _solids.drum(3.1, 3.1, height, 8), walk + UP * height * .5, "brick", rests)
		spring.y += height
		rests = [belfry]
	var posts := []
	for i in 4:
		var post := label + "Stave%d" % i
		var offset := Vector3(1.95, 2, 1.95).rotated(UP, i * SIDE)
		var timber := _block(post, spring + offset, Vector3(.65, 4, .65), "cedar", rests)
		posts.append(post)
		_trim.begin(timber)
		for y: float in [-1.75, 1.72]:
			_trim.beam(UP * (y - .21), UP * (y + .21), .86, .86, Finish.INK)
			_trim.beam(UP * (y - .04), UP * (y + .04), .88, .88, Finish.BRASS)
		for axis: Vector3 in [X, Z]:
			var direction := -signf(offset.dot(axis)) * axis
			_trim.beam(UP, UP * 2 + direction * 1.05, .26, .26, Finish.PINE)
		_trim.end()
	var eave := label + "Eaves"
	var cap := spring + UP * 4
	var eaves := _solids.roof_shell(4.55, 3.26, 1.5, true) if _hollow else _solids.drum(4.55, 3.26, 1.5, 8)
	var skirt := _part(eave, eaves, cap + UP * .75, "copper", posts)
	_trim.begin(skirt)
	if _hollow:
		for axis in [X, Z]:
			_trim.beam(axis * -2.54 - UP * .6, axis * 2.54 - UP * .6, .24, .3, Finish.TAR)
	_trim.beam(-UP * .75, -UP * 1.38, .11, .11, Finish.INK)
	_trim.lantern(-UP * 1.96)
	for i in 8:
		var radial := X.rotated(UP, PI * i / 4)
		var side := radial.cross(UP)
		var edge := radial * 4.56 - UP * .75
		_trim.beam(edge - side * 1.89, edge + side * 1.89, .22, .25, Finish.PINE)
	_trim.end()
	var tiles := _solids.roof_shell(3.43, .23, roof, false) if _hollow else _solids.drum(3.43, .23, roof, 8)
	var spire := _part(label + "Spire", tiles,
		cap + UP * (1.5 + roof * .5), "copper", [eave])
	_trim.begin(spire)
	for i in 8:
		var rib := X.rotated(UP, PI * (i + .5) / 4)
		if _hollow:
			_trim.beam(rib * 2.83 - UP * roof * .5, rib * .38 + UP * roof * .26, .18, .2, Finish.PINE)
		_trim.beam(rib * 3.71 - UP * roof * .5, rib * .25 + UP * roof * .5, .15, .16, Finish.INK)
	_trim.banner(UP * roof * .5, -.43)
	_trim.end()


# Three corner doors face the court. Watch opens east, Crown north.
# Quarter turns preserve the footprint.
func _tower_room(label: String, center: Vector3, yaw: float, base: String) -> void:
	var door := 0 if label in ["Watch", "Crown"] else 3
	var wall := _part(label, _solids.tower_wall(TOWER_RADIUS, 5.53, 12, door),
		center, "granite", [base], yaw)
	_trim.begin(wall)
	var normal := X.rotated(UP, -door * PI / 12.)
	var side := UP.cross(normal)
	var head := normal * 3.53 + UP * 2.85
	_trim.beam(head - side * 1.21, head + side * 1.21, .46, .26, Finish.IVORY)
	for sign_x: int in [-1, 1]:
		var post := head + side * (1.04 * sign_x)
		_trim.beam(post - UP * 2.85, post, .27, .27, Finish.IVORY)
		_trim.beam(post - UP * .48, post - UP * .31, .33, .33, Finish.BRASS)
	for i in 12:
		var radial := X.rotated(UP, TAU * i / 12)
		var p := radial * 3.55 + UP * 4.65
		_trim.beam(p, p + radial * .44 + UP * .69, .37, .43, Color("ab917b"))
		for y: float in [2.91, 5.34]:
			var end := radial.cross(UP) * .75
			_trim.beam(radial * 2.72 + UP * y - end, radial * 2.72 + UP * y + end, .16, .21, Finish.TAR)
	# Window reveals, capstones and timber sills. Match the open courses.
	for slot: int in [5, 12, 19]:
		var outward := X.rotated(UP, -(door + slot) * PI / 12.)
		var edge := UP.cross(outward)
		for y: float in [1., 3.5]:
			var sill := outward * 2.74 + UP * (y - .045)
			_trim.beam(sill - edge * .85, sill + edge * .85, .4, .10, Finish.PINE)
			var lintel := outward * 3.51 + UP * (2.34 if y == 1. else 4.59)
			_trim.beam(lintel - edge * 1.03, lintel + edge * 1.03, .32, .16, Color("d2b999"))
	_trim.shelves(label)
	_trim.beam(Vector3(0, 3.84, 2.77), Vector3(0, 3.84, 2.15), .14, .14, Finish.INK)
	_trim.lantern(Vector3(0, 3.26, 2.15))
	_trim.end()
	var rim := label + "Gallery"
	_part(rim, _solids.gallery(TOWER_RADIUS), center + UP * 5.53, "pine", [label], yaw)
	_furnish_tower(label, center, yaw, base)
	var stairs := _part(label + "Stairs", _solids.tower_stairs(), center, "oak", [rim, base], yaw)
	_trim.begin(stairs)
	for flight in 2:
		var z := -.15 if flight == 0 else -1.2
		var a := Vector3(1.5, .05, z) if flight == 0 else Vector3(-1.4, 3.015, z)
		var b := Vector3(-1.4, 3.015, z) if flight == 0 else Vector3(1.5, 6.03, z)
		var rail := Z * (.43 if flight == 0 else -.43)
		_trim.beam(a + rail + UP * .88, b + rail + UP * .88, .085, .11, Finish.TAR)
		for post in 5:
			var p := a.lerp(b, post * .25) + rail
			_trim.beam(p, p + UP * .88, .085, .085, Finish.PINE)
			_trim.beam(p + UP * .84, p + UP * .96, .105, .105, Finish.BRASS)
		for i in 16:
			var step := a.lerp(b, (i + .5) / 16.)
			_trim.beam(step - Z * .47, step + Z * .47, .19, .16,
				Finish.PINE if i % 3 else Color("d58b54"))
	_trim.end()


func _battlement(rim: String, walk: Vector3, east: bool) -> void:
	# Leave both wall-walk entrances open and guard the exposed facets.
	for i in 12:
		if i in ([0, 1, 2, 3, 4, 5] if east else [4, 5, 6, 7, 8]):
			var yaw := TAU * i / 12
			var radial := X.rotated(UP, yaw)
			# Fit inside the gallery and meet neighbours at the inner edge.
			var radius := 3.65 if _legacy_layout else TOWER_RADIUS - .365
			var width := 1.97 if _legacy_layout else 2.0 * (radius - .365) * tan(PI / 12)
			var part := _block(rim + "Guard%d" % i, walk + radial * radius + UP * .4,
				Vector3(.73, .8, width), "granite", [rim], yaw)
			_trim.begin(part)
			_trim.beam(UP * .4, UP * 1.32, .78, 1, Color("b9a792"))
			_trim.beam(UP * 1.32, UP * 1.44, .9, 1.1, Finish.INK)
			if i == 4:
				_trim.banner(UP * 1.44, -.43 - yaw)
			_trim.end()


## A stave hall. Leave the double doors open into a single high room, with
## glazed sides, a brick hearth and a raised central roof above the rafters.
func _hall() -> void:
	var slab := Vector3(-56, COURT, -50.5)
	var feet := ["Court0_1", "Court1_1", "Court2_1"]
	var front := slab - Z * 3.5
	var rear := slab + Z * 3.5
	var flanks := []
	for side: int in [-1, 1]:
		var suffix := "L" if side < 0 else "R"
		var column := "Door" + suffix
		var face := _block(column, front + Vector3(side * 3.4, 2, 0), Vector3(4.2, 4, .5),
			"cedar", [feet[side + 1], "Court1_1"])
		_trim.begin(face)
		for edge: int in [-1, 1]:
			var p := X * (edge * 1.94) - Z * .29
			_trim.beam(p - UP * 2, p + UP * 2, .37, .34, Finish.TAR)
			_trim.beam(p - UP * 1.92, p - UP * 1.44, .47, .44, Finish.INK)
			_trim.beam(p + UP * 1.68, p + UP * 1.91, .46, .42, Finish.BRASS)
		for y: float in [-1.77, 1.75]:
			_trim.beam(Vector3(-2, y, -.28), Vector3(2, y, -.28), .26, .32, Finish.PINE)
		_trim.beam(Vector3(0, .03, -.25), Vector3(0, .03, -1), .2, .2, Finish.TAR)
		_trim.lantern(Vector3(0, .59, -1))
		_trim.end()

		var center := slab + X * side * 5.25
		var sill := "Sill" + suffix
		_block(sill, center + UP * .55, Vector3(.5, 1.1, 6.5), "cedar", [feet[side + 1]])
		var studs := []
		for i in 3:
			var stud := "Stud%s%d" % [suffix, i]
			studs.append(stud)
			_block(stud, center + Vector3(0, 2, (i - 1) * 2.85), Vector3(.5, 1.8, .8), "tar", [sill])
		for j in 2:
			var pane := _block("Glass%s%d" % [suffix, j], center + Vector3(0, 2, (j - .5) * 2.85),
				Vector3(.35, 1.8, 2.05), "window", [sill])
			_trim.begin(pane)
			for z: float in [-.98, 0, .98]:
				_trim.beam(Vector3(0, -.9, z), Vector3(0, .9, z), .54, .12, Finish.IVORY)
			for y: float in [-.84, 0, .84]:
				_trim.beam(Vector3(0, y, -1.02), Vector3(0, y, 1.02), .55, .12, Finish.IVORY)
			_trim.end()
		var lintel := "Lintel" + suffix
		_block(lintel, center + UP * 3.45, Vector3(.5, 1.1, 6.5), "cedar", studs)
		flanks.append(lintel)
	_block("Doorhead", front + UP * 3.6, Vector3(2.6, .8, .5), "tar", ["DoorL", "DoorR"])
	_block("HallRear", rear + UP * 2, Vector3(11, 4, .5), "cedar", feet)

	var low := PackedVector2Array([
		Vector2(-5.5, -1.35), Vector2(5.5, -1.35), Vector2(2.45, 1.35), Vector2(-2.45, 1.35)
	])
	var peak := PackedVector2Array([Vector2(-2.45, -1.9), Vector2(2.45, -1.9),
		Vector2(2.45, -.75), Vector2(0, 1.9), Vector2(-2.45, -.75)])
	for side: int in [-1, 1]:
		var suffix := "Front" if side == -1 else "Rear"
		var origin := front if side < 0 else rear
		var base := ["DoorL", "DoorR", "Doorhead"] if side < 0 else ["HallRear"]
		_part("Gable" + suffix, _solids.extrude(low, .5), origin + UP * 5.35, "cedar", base)
		var upper := _part("Loft" + suffix, _solids.extrude(peak, .5), origin + UP * 8.6,
			"cedar", ["Gable" + suffix])
		_trim.begin(upper)
		var crest := Z * side * .27
		_trim.beam(crest - UP * 1.9, crest + UP * 1.82, .22, .24, Finish.PINE)
		for y: float in [-1.7, -.83]:
			_trim.beam(crest + Vector3(-2.48, y, 0), crest + Vector3(2.48, y, 0), .22, .22, Finish.TAR)
		for sign_x: int in [-1, 1]:
			_trim.beam(crest + Vector3(sign_x * 1.59, -.83, 0), crest + UP * .96,
				.22, .16, Finish.IVORY)
		_trim.end()

	for side: int in [-1, 1]:
		var suffix := "L" if side < 0 else "R"
		var lower := "Skirt" + suffix
		_roof_half(lower, slab, side, Vector2(6.31, 3.28), Vector2(2.45, 6.7),
			[flanks[0 if side < 0 else 1], "GableFront", "GableRear"])
		var clerestory := "Upper" + suffix
		_block(clerestory, slab + Vector3(side * 2.25, 7.275, 0),
			Vector3(.4, 1.15, 6.5), "tar", [lower, "GableFront", "GableRear"])
		_roof_half("HighRoof" + suffix, slab, side, Vector2(3.2, 7.04), Vector2(0, 10.5),
			[clerestory, "LoftFront", "LoftRear"])
	var ridge := _block("DragonBeam", slab + UP * 11.08, Vector3(.41, .47, 9.56), "tar",
		["HighRoofL", "HighRoofR"])
	_trim.begin(ridge)
	for side: int in [-1, 1]:
		var end := Z * side * 4.65
		var horn := end + Vector3(0, 1.26, side * .7)
		_trim.beam(end, horn, .35, .37, Finish.PINE)
		_trim.beam(horn, horn + Z * side * .58, .36, .34, Finish.BRASS)
		_trim.beam(horn, horn + Vector3(0, .56, -side * .14), .16, .21, Finish.TAR)
	_trim.end()

	if _hollow:
		_hall_interior(slab)
	else:
		var fireplace := _block("Hearth", slab + Vector3(0, 1.4, 2.56), Vector3(3.2, 2.8, 1.38),
			"brick", ["Court1_1"])
		_trim.begin(fireplace)
		_trim.beam(Vector3(-1, -.59, -.7), Vector3(1, -.59, -.7), .04, 1.56, Finish.INK)
		_trim.beam(Vector3(-1.83, .4, -.79), Vector3(1.83, .4, -.79), .49, .25, Finish.PINE)
		_trim.lantern(Vector3(0, -.9, -1))
		_trim.end()
	for side: int in [-1, 1]:
		if _hollow:
			_table("Feast%d" % side, slab + X * side * 2.17 - Z * .4, 3.8, 1.14, ["Court1_1"], -side * SIDE)
			var bench := _furniture("Bench%d" % side, _solids.table(3.92, .63, .49, .21),
				slab + X * side * 3.28 - Z * .4, "tar", [feet[side + 1], "Court1_1"], SIDE)
			_trim.begin(bench)
			for seat: float in [-1.22, 0., 1.22]:
				_trim.beam(Vector3(seat - .52, .53, 0), Vector3(seat + .52, .53, 0), .62, .09, Color("26626c"))
			_trim.end()
		else:
			_block("Bench%d" % side, slab + X * side * 3.43 + UP * .31, Vector3(.72, .62, 4),
				"pine", [feet[side + 1], "Court1_1"])


func _hall_interior(slab: Vector3) -> void:
	var profile := PackedVector2Array([Vector2(-1.6, 0), Vector2(-1, 0), Vector2(-1, 1.04),
		Vector2(-.73, 1.47), Vector2(.73, 1.47), Vector2(1, 1.04), Vector2(1, 0),
		Vector2(1.6, 0), Vector2(1.6, 2.2), Vector2(.82, 3.2), Vector2(-.82, 3.2), Vector2(-1.6, 2.2)])
	var fireplace := _part("Hearth", _solids.extrude(profile, 1.12), slab + Z * 2.5, "brick", ["Court1_1"])
	_trim.begin(fireplace)
	_trim.beam(Vector3(-1, .74, .55), Vector3(1, .74, .55), .08, 1.48, Finish.INK)
	_trim.beam(Vector3(-1.76, 1.67, -.64), Vector3(1.76, 1.67, -.64), .43, .22, Finish.TAR)
	for i in 4:
		var log_at := Vector3(0, .12 + .14 * (i % 2), -.41 + .18 * i)
		_trim.beam(log_at - X * .77, log_at + X * .77, .2, .2, Finish.TAR)
	for x: float in [-1.23, 1.23]:
		_trim.vessel(Vector3(x, 1.78, -.64), [Vector2(.16, 0), Vector2(.21, .29),
			Vector2(.12, .43), Vector2(.15, .48), Vector2(.12, .48)], Color("315e61"))
	_trim.end()
	var fire := preload("combustion.gd").flames(.69)
	fire.position = Vector3(0, .42, -.14)
	fire.set_meta("pin", Vector3(-1.12, .16, 0))
	fire.local_coords = true
	fireplace.add_child(fire)
	_block("Flue", slab + Vector3(0, 5.85, 2.5), Vector3(1.36, 5.3, .92), "brick", ["Hearth"])
	for z: int in [-2, 1]:
		var tie := _block("Tie%d" % z, slab + Vector3(0, 4.2, z), Vector3(10.3, .4, .4),
			"tar", ["LintelL", "LintelR"])
		_trim.begin(tie)
		for side: int in [-1, 1]:
			_trim.beam(X * (4.72 * side), Vector3(2.36 * side, 2.28, 0), .32, .3, Finish.PINE)
			_trim.beam(X * (3.44 * side) - UP * .24, X * (3.44 * side) + UP * .24, .24, .46, Finish.BRASS)
		_trim.beam(Vector3(0, .18, 0), Vector3(0, 3.18, 0), .27, .32, Finish.TAR)
		_trim.beam(Vector3(0, -.2, 0), Vector3(0, -.6, 0), .08, .08, Finish.INK)
		_trim.lantern(Vector3(0, -1.13, 0))
		_trim.end()
	var court := get_node("Court1_1") as MeshInstance3D
	_trim.begin(court)
	_trim.runner(slab - Z * .83 - court.position)
	_trim.end()


func _roof_half(label: String, origin: Vector3, side: int, low: Vector2, high: Vector2, rests: Array) -> void:
	var midpoint := (low + high) * .5
	var start := Vector3(low.x - midpoint.x, low.y - midpoint.y, 0)
	var offset := Vector2(start.x, start.y)
	var profile := PackedVector2Array([-offset - Vector2(0, .25), offset - Vector2(0, .25),
		offset + Vector2(0, .25), -offset + Vector2(0, .25)])
	var roof := _part(label, _solids.extrude(profile, 9), origin + Vector3(side * midpoint.x, midpoint.y + .25, 0),
		"copper", rests, PI if side < 0 else 0.0)
	_trim.begin(roof)
	for z: float in [-4.5, 4.5]:
		_trim.beam(start + Z * z, -start + Z * z, .29, .57, Finish.PINE)
		_trim.beam(start + Z * z + UP * .24, -start + Z * z + UP * .24, .33, .11, Finish.IVORY)
	_trim.beam(start - Z * 4.6, start + Z * 4.6, .19, .39, Finish.INK)
	_trim.end()


func _furnish_tower(label: String, center: Vector3, yaw: float, base: String) -> void:
	var axis := Basis(UP, yaw)
	var place := center + axis * Vector3(-.44, 0, 2.06)
	if label in ["Watch", "Crown", "Beacon"]:
		_table(label + "Desk", place, 2.04, .81, [base], yaw)
		var seat := _furniture(label + "Seat", _solids.table(.54, .52, .48, .16),
			place + axis * Vector3(.26, 0, -.77), "tar", [base], yaw)
		_trim.begin(seat)
		_trim.beam(Vector3(-.26, .51, 0), Vector3(.26, .51, 0), .5, .08, Color("427071"))
		for x: float in [-.21, .21]:
			_trim.beam(Vector3(x, .41, -.23), Vector3(x, .99, -.23), .085, .085, Finish.TAR)
		_trim.beam(Vector3(-.27, .88, -.23), Vector3(.27, .88, -.23), .08, .18, Finish.PINE)
		_trim.end()
	else:
		var cot := _furniture(label + "Bunk", _solids.table(2.06, .84, .43, .22), place, "tar", [base], yaw)
		_trim.begin(cot)
		_trim.blankets(UP * .51)
		for x: float in [-.98, .98]:
			_trim.beam(Vector3(x, .36, 0), Vector3(x, .81, 0), .1, .84, Finish.PINE)
		_trim.end()
	var chest := _furniture(label + "Chest", _solids.box(Vector3(1.5, .7, .75)),
		center + axis * Vector3(-.18, .35, -2.13), "cedar", [base], yaw)
	_trim.begin(chest)
	_trim.chest_bands()
	_trim.end()


func _table(id: String, foot: Vector3, width: float, depth: float, rests: Array, yaw: float) -> void:
	var r := width * .5
	var table := _furniture(id, _solids.table(width, depth, .87, .24), foot, "oak", rests, yaw)
	_trim.begin(table)
	for x: float in [-r + .12, r - .12]:
		for z: float in [-depth * .5 + .12, depth * .5 - .12]:
			_trim.beam(Vector3(x, .08, z), Vector3(x, .14, z), .26, .26, Finish.TAR)
	if id.begins_with("Feast"):
		_trim.beam(Vector3(-r, .88, 0), Vector3(r, .88, 0), .27, .02, Finish.RED)
		for seat: float in [-1.22, 0., 1.22]:
			_trim.place_setting(Vector3(seat, .89, .33))
		_trim.bouquet(Vector3(.64, .89, -.03))
		_trim.vessel(Vector3(-.68, .89, -.05), [Vector2(.12, 0), Vector2(.17, .23),
			Vector2(.09, .36), Vector2(.1, .4), Vector2(.075, .4)], Finish.TAR)
	else:
		_trim.writing_set()
		_trim.bouquet(Vector3(-.79, .87, .13))
	_trim.end()


func _parapet(rim: String, walk: Vector3, east: bool) -> void:
	# A continuous knee wall leaves the pool room for the furnishings.
	var start := 0 if east else 5
	var last := 5 if east else 7
	var profile := PackedVector2Array()
	for i in range(start, last + 2):
		var angle := TAU * (i - .5) / 12
		var point := Vector2(cos(angle), sin(angle)) / cos(PI / 12)
		profile.append(point * TOWER_RADIUS)
		profile.insert(0, point * (TOWER_RADIUS - .73))
	var part := _part(rim + "Guard", _solids.extrude(profile, .8, true), walk + UP * .4, "granite", [rim])
	_trim.begin(part)
	for i in range(start, last + 1):
		var p := X.rotated(UP, TAU * i / 12) * (TOWER_RADIUS - .365)
		_trim.beam(p + UP * .4, p + UP * 1.32, .78, .78, Color("b9a792"))
		_trim.beam(p + UP * 1.32, p + UP * 1.44, .9, .9, Finish.INK)
		if i == (4 if east else 6):
			_trim.banner(p + UP * 1.44, -.43)
	_trim.end()
