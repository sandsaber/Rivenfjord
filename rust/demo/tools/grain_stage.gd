extends Node3D
## A mine test bench. Only the view is clipped in the second half.
const Works = preload("res://mine/works.gd")
const Art = preload("res://tools/town_art.gd")
var works := Works.new()
var camera := Camera3D.new()
var grains := MultiMeshInstance3D.new()
var mineral := ShaderMaterial.new()
var front := Node3D.new()
var hatch := Node3D.new()


func setup(kind: int, count: int) -> void:
	add_child(works)
	works.pool.free()
	add_child(front)
	add_child(hatch)
	add_child(camera)
	camera.current = true
	camera.fov = 40.
	var sky := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("10192a")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("adc6ed")
	env.ambient_light_energy = .56
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	sky.environment = env
	add_child(sky)
	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-48.,-34.,0.)
	sun.light_energy = 1.18
	sun.light_color = Color("ffe9c9")
	add_child(sun)
	works.rng.seed = 596
	works.paint.vertex_color_use_as_albedo = true
	works.paint.vertex_color_is_srgb = true
	works.gem.shader = preload("res://mine/geode.gdshader")
	works.flame.emission_enabled = true
	works.flame.emission = Color("ff9c31")
	works.flame.emission_energy_multiplier = 5.
	works.flame.albedo_color = Color("f6c87d")
	_build_gallery()
	var cube := BoxMesh.new()
	cube.size = Vector3.ONE*.989
	mineral.shader = preload("res://tools/grain.gdshader")
	mineral.set_shader_parameter("tint",Color("d5903e") if kind==1 else Color("7896ae"))
	cube.material = mineral
	var batch := MultiMesh.new()
	batch.transform_format = MultiMesh.TRANSFORM_3D
	batch.mesh = cube
	batch.instance_count = count
	grains.multimesh = batch
	grains.position = Vector3(-4.8,0,-4.8)
	grains.scale = Vector3.ONE*.10
	grains.custom_aabb = AABB(Vector3.ZERO,Vector3(96,64,96))
	add_child(grains)


func _build_gallery() -> void:
	var a := Art.new()
	a.box(Vector3(0,-.21,0),Vector3(14,.42,13),Color("322f3a"))
	for i in 72:
		var p := Vector3((i%12-5.5)*1.31,(floori(i/12.)+.4)*1.36,-5.7+sin(i)*.27)
		a.box(p,Vector3(1.63,1.81,1.8),Color("343645").lightened(.022*(i%4)),Basis(Vector3.BACK,.2*cos(i)))
	for x in [-6.,-3.,0.,3.,6.]:
		a.box(Vector3(x,3.8,-4.3),Vector3(.32,8.,.32),Works.WOOD)
		for y in [1.32,3.6,6.17]:
			a.box(Vector3(x,y,-4.3),Vector3(.39,.14,.39),Works.IRON)
		a.spar(Vector3(x,4.86,-4.3),Vector3(x+1.3,6.33,-4.3),.20,Works.END_GRAIN)
		works._lantern(self,Vector3(x,4.8,-4.04),4.6)
	a.box(Vector3(0,6.42,-4.3),Vector3(14,.4,.4),Works.WOOD)
	for side in [-1,1]:
		var x: float = side*4.85
		works._geode(Vector3(x,.0,-3.3),1.85,Works.ICE)
		works._light(self,Vector3(x,2.4,-2.36),Color("42e8ff"),5.8,4.6)
		works._lantern(self,Vector3(side*4.62,1.68,-.52),3.7)
		a.box(Vector3(x,1.1,0),Vector3(.24,2.22,10.),Works.TAR)
		a.box(Vector3(side*3.86,.6,-.26),Vector3(.38,1.2,.35),Works.WOOD)
		a.spar(Vector3(side*3.86,.13,-.25),Vector3(side*2.9,1.14,-.25),.17,Works.END_GRAIN)
		a.box(Vector3(side*2.80,1.25,-2.4),Vector3(4.,.1,4.8),Color("524154"))
		a.box(Vector3(side*2.80,1.15,-.09),Vector3(4.,.14,.18),Works.IRON)
		for j in 17:
			a.box(Vector3(side*(.8+j*.245),1.19,.01),Vector3(.037,.135 if j%4==0 else .071,.016),Works.BRASS)
	a.box(Vector3(0,1.25,-2.8),Vector3(1.6,.1,4.),Color("524154"))
	for j in range(4,20):
		a.box(Vector3(0,1.302,-.12-j*.24),Vector3(9.6,.005,.014),Works.TAR)
	works._batch(a)
	var cover := Art.new()
	cover.box(Vector3(0,1.25,2.4),Vector3(9.6,.10,4.8),Color("524154"))
	for j in 20:
		cover.box(Vector3(0,1.302,.12+j*.24),Vector3(9.6,.005,.014),Works.TAR)
	works._batch(cover,front)
	var door := Art.new()
	door.box(Vector3(0,1.23,-.4),Vector3(1.6,.14,.8),Works.BRASS)
	for j in 8:
		door.box(Vector3(-.69+.195*j,1.225,.014),Vector3(.097,.14,.04),Works.TAR,Basis(Vector3.BACK,-.36))
	works._batch(door,hatch)


func show_tick(t: int, opening: int, buffer: PackedFloat32Array) -> void:
	grains.multimesh.buffer = buffer
	var cut := smoothstep(318.,387.,t)
	front.visible = t<375
	hatch.visible = t<opening
	mineral.set_shader_parameter("edge_z",lerpf(5.,0.,cut))
	var settle := smoothstep(0.,267.,t)
	var reveal := smoothstep(420.,510.,t)-.65*smoothstep(570.,709.,t)
	var eye := Vector3(lerpf(3.2,-1.7,settle),lerpf(6.7,4.52,settle),lerpf(10.3,9.21,settle))
	eye = eye.lerp(Vector3(0,2.58,8.95),cut)
	camera.position = eye.lerp(Vector3(.29,1.59,6.27),reveal)
	var height := lerpf(3.02,2.12,settle)
	camera.look_at(Vector3(0,lerpf(height,1.54,reveal),0))
