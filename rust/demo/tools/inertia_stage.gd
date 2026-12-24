extends "res://tools/room_stage.gd"
## Cutaway of the harbour loft with an off-centre iron load.
const Piece = preload("res://tools/inertia_body.gd")
const CARGO := AABB(Vector3(1.,2.75,.75),Vector3(1.5,1.5,1.25))
var hoist := Node3D.new()


func rig() -> void:
	_harbour()
	add_child(camera)
	camera.current = true
	camera.fov = 44.
	for j in 3:
		_show(self,Art.new().house(2*j,true),Vector3(11.+6.5*j,0.,-5.))
	var posts := Art.new()
	for side in [-1.,1.]:
		var foot := Vector3(side*7,0,-3.75)
		posts.box(foot+Y*6.4,Vector3(.58,12.8,.58),Art.BEAM)
		posts.box(foot+Y*.5,Vector3(1.25,1.,1.25),Art.STONE)
		posts.spar(foot+Y*9.,foot+Y*12.3-X*side*3,.32,Art.OAK)
		for y in [1.1,8.9,11.8]:
			posts.box(foot+Y*y,Vector3(.66,.32,.66),Art.TAR)
	posts.box(Vector3(0,12.42,-3.75),Vector3(15,.68,.68),Art.OAK)
	posts.box(Vector3(0,12.53,-1.7),Vector3(.6,.65,5.),Art.BEAM)
	_show(self,posts.finish())
	add_child(hoist)
	var lines := Art.new()
	for x in [-2.7,2.7]:
		for z in [-2.,2.]:
			lines.spar(Vector3(0,12.3,0),Vector3(x,9.25,z),.055,Art.TAR)
	lines.box(Y*12.07,Vector3(.85,.65,.82),Art.GOLD)
	_show(hoist,lines.finish())
	view(0)


func _panel(a: Art, region: AABB, box: AABB, tint: Color) -> void:
	var b := region.intersection(box)
	if b.has_volume():
		a.box(b.get_center(),b.size,tint)


func decorate(piece: Piece, region: AABB, bake: Bake) -> void:
	var art := Art.new()
	for id in ["deck","cap","loft_west","loft_east","loft_back"]:
		var timber := Art.OAK if id=="deck" else Art.LIME
		_panel(art,region,bake.bounds(id),Art.COPPER if id=="cap" else timber)
	for i in 17:
		_panel(art,region,AABB(Vector3(-2.87+.35*i,5.25,-2.52),Vector3(.06,.068,5.04)), Color("338783"))
	for y in [2.51,5.01]:
		_panel(art,region,AABB(Vector3(-3.06,y,2.46),Vector3(6.12,.23,.15)),Art.BEAM)
	for x in [-2.88,-1.48,0.,1.48,2.88]:
		_panel(art,region,AABB(Vector3(x-.085,2.75,-2.26),Vector3(.17,2.25,.17)),Art.BEAM)
	for x in [-2.16,-.72,.72,2.16]:
		_panel(art,region,AABB(Vector3(x-.5,3.33,-2.25),Vector3(1.,1.2,.12)),Art.GLASS)
		for side in [-1.,1.]:
			_panel(art,region,AABB(Vector3(x+side*.208-.175,3.43,-2.115),Vector3(.35,.99,.05)),Art.GOLD)
	for x in [-3.02,2.76]:
		for z in [-2.26,2.1]:
			_panel(art,region,AABB(Vector3(x,2.75,z),Vector3(.26,2.25,.18)),Art.BEAM)
		for y in [2.65,4.87]:
			_panel(art,region,AABB(Vector3(x-.04,y,-2.55),Vector3(.32,.19,5.1)),Art.BEAM)
	_panel(art,region,CARGO,Color("d97529"))
	for y in [2.85,3.96]:
		_panel(art,region,AABB(Vector3(.97,y,.718),Vector3(1.56,.18,1.31)),Art.TAR)
	for x in [1.18,2.17]:
		_panel(art,region,AABB(Vector3(x,2.74,.708),Vector3(.15,1.54,1.33)),Art.GOLD)
	var mesh := MeshInstance3D.new()
	mesh.mesh = art.finish()
	mesh.material_override = paint
	mesh.transform = piece.model_to_body
	piece.add_child(mesh)


func view(t: int) -> void:
	var orbit := smoothstep(0.,148.,t)
	var fall := smoothstep(144.,282.,t)
	var target := Vector3(0.,lerpf(7.84,1.65,fall),0.)
	var yaw := lerpf(.44,-.13,orbit)+smoothstep(230.,444.,t)*.57
	var radius := 11.6+smoothstep(130.,230.,t)*9.1-smoothstep(327.,444.,t)*2.
	camera.position = target+Vector3(sin(yaw)*radius,2.2+fall*6.,cos(yaw)*radius)
	camera.look_at(target)
	hoist.position.y = smoothstep(83.,112.,t)*4.
