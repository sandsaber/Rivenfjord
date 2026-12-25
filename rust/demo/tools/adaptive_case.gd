extends "res://tools/support_lab.gd"
## One fresh scene per geometry. All support modes share these strokes.
const Art = preload("res://tools/town_art.gd")
const EDITS := [18,24,30,36,42,48,54,60,66,72,78,84,92,100,108,116,124]
var fixture := ""


func _ready() -> void:
	# The suite owns the clock and the transport.
	pass


func _mode(v: RivenVolume) -> bool:
	return trial=="default" or super._mode(v)


func start(kind: String, mode: String) -> bool:
	# Publish the entire stroke before reading back a frame. The timed
	# path calls the native volume directly and excludes drawing.
	Actor.frame_budget_us = 500000
	actor.apply_budget_us = 50000
	fixture = kind
	trial = mode
	report = {"fixture":kind,"stages":[],"runs":[],"errors":[]}
	if kind == "tower":
		if not _fixture():
			return false
	else:
		if not _quay():
			return false
	for i in actions.size():
		actions[i][0] = EDITS[i]
	return actions.size() == EDITS.size()


func _view() -> void:
	if fixture == "tower":
		var now := tick
		tick *= 2
		super._view()
		tick = now
		return
	var pan := smoothstep(0.,135.,tick)
	var height := 4.6 if fixture == "house" else 4.
	var distance := 17. if fixture == "house" else (14. if fixture == "bridge" else 10.)
	var focus := Vector3(0,height,0)
	camera.position = focus + Vector3(.35-.55*pan,.29,1.)*distance
	camera.fov = 34.-pan*3.
	camera.look_at(focus)


func _cut(at: Vector3, extent: Vector3) -> void:
	actions.append([0,0,at,extent,1])


func _bridge() -> ArrayMesh:
	var art := Art.new()
	art.box(Vector3(0,3.8,0),Vector3(11,.5,2.6),Art.OAK)
	for x in [-4.6,-1.5,1.5,4.6]:
		art.box(Vector3(x,1.8,0),Vector3(.66,3.6,1.65),Art.STONE)
		art.box(Vector3(x,3.4,0),Vector3(1.12,.4,2.25),Art.BEAM)
		art.box(Vector3(x,.23,0),Vector3(1.2,.46,2.),Art.STONE)
	for side in [-1,1]:
		art.box(Vector3(0,3.6,side*1.14),Vector3(11,.43,.28),Art.BEAM)
		art.box(Vector3(0,4.84,side*1.14),Vector3(11,.2,.2),Art.OAK)
		for x in range(-5,6):
			art.box(Vector3(x,4.4,side*1.14),Vector3(.19,1.,.19),Art.BEAM)
	for i in 12:
		actions.append([0,0,Vector3(-3.85+.7*i,3.85,1.27),Vector3.ONE*.39,0])
	actions.append([0,2,Vector3(.35,3.85,1.27),Vector3.ONE*.5,0])
	for x in [-1.5,1.5,-4.6,4.6]:
		_cut(Vector3(x,1.7,0),Vector3(.67,.45,1.35))
	return art.finish()


func _house() -> ArrayMesh:
	var surface := SurfaceTool.new()
	surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	surface.append_from(Art.new().upper_room(0),0,Transform3D.IDENTITY)
	for i in 4:
		var side := -1. if i < 2 else 1.
		var at := Vector3.UP*1.575 + side*(Vector3.BACK*2.64 if i%2==0 else Vector3.RIGHT*2.29)
		surface.append_from(Art.new().fragment(0,i),0,Transform3D(Basis.IDENTITY,at))
	# Tie the prefabricated roof to the upper side walls at the eaves.
	var frame := Art.new()
	for side in [-1,1]:
		frame.box(Vector3(side*2.24,5.34,0),Vector3(.34,.85,5.38),Art.BEAM)
	surface.append_from(frame.finish(),0,Transform3D.IDENTITY)
	for i in 12:
		actions.append([0,0,Vector3(-2.04+.37*i,1.55,2.7),Vector3.ONE*.39,0])
	actions.append([0,2,Vector3(.18,1.55,2.7),Vector3.ONE*.66,0])
	for z in [2.64,-2.64]:
		_cut(Vector3(0,1.46,z),Vector3(2.8,.4,.55))
	for x in [-2.29,2.29]:
		_cut(Vector3(x,1.46,0),Vector3(.56,.4,2.9))
	return surface.commit()


func _solid() -> ArrayMesh:
	var art := Art.new()
	art.box(Vector3(0,2,0),Vector3(3,4,3),Art.STONE)
	for i in 12:
		actions.append([0,0,Vector3(-1.22+.22*i,2.35,1.5),Vector3.ONE*.32,0])
	actions.append([0,2,Vector3(.1,2.35,1.5),Vector3.ONE*.48,0])
	# Leave a narrow alternate path, restore it, then break both sides.
	_cut(Vector3(0,.5,0),Vector3(1.34,.13,2.1))
	actions.append([0,2,Vector3(0,.5,0),Vector3(1.6,.25,2.2),1])
	for x in [-.75,.75]:
		_cut(Vector3(x,1.3,0),Vector3(.83,.46,1.8))
	return art.finish()


func _quay() -> bool:
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	var generator := VoxelGeneratorFjord.new()
	generator.seed = 731
	castle.position = Vector3(69,-25,19)
	add_child(castle)
	castle.setup(generator)
	castle.get_node("Raven").name = "BackgroundTower"
	add_child(camera)
	_view()
	var quay := StaticBody3D.new()
	add_child(quay)
	_box(quay,Vector3(0,.45,0),Vector3(15,2.1,8),"granite")
	_shape(quay,Vector3(15,2.1,8),Vector3(0,.45,0))
	for x in [-6.6,6.6]:
		_box(quay,Vector3(x,1.97,-2.8),Vector3(1.,1.,1.),"pale")
	var source := MeshInstance3D.new()
	source.name = "Raven"
	castle.add_child(source)
	source.global_position = Vector3(0,1.1 if fixture == "house" else 1.5,0)
	source.mesh = _house() if fixture == "house" else (_bridge() if fixture == "bridge" else _solid())
	var paint := StandardMaterial3D.new()
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	source.mesh.surface_set_material(0,paint)
	add_child(pool)
	pool.lifetime = 0
	pool.substrates["Raven"] = 1
	pool.failed.connect(_error)
	return _prepare_field(source)
