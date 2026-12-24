extends StaticBody3D
## Bronze gate in the lower mine. Only the voxel field blocks the cart probe.
const Works = preload("res://mine/works.gd")
const Art = preload("res://tools/town_art.gd")
var works := Works.new()
var camera := Camera3D.new()
var surface := MeshInstance3D.new()
var collider := CollisionShape3D.new()
var cart: Node3D


func setup() -> void:
	add_child(works)
	works.pool.free()
	add_child(camera)
	camera.current = true
	camera.fov = 52.
	add_child(surface)
	add_child(collider)
	collision_layer = 4
	for node in [surface,collider]:
		node.position = Vector3(-3.2,0,-3.2)
		node.scale = Vector3.ONE*.1
	var sky := WorldEnvironment.new()
	var env := Environment.new()
	env.background_mode = Environment.BG_COLOR
	env.background_color = Color("10192a")
	env.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	env.ambient_light_color = Color("adc6ed")
	env.ambient_light_energy = .51
	env.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	sky.environment = env
	add_child(sky)
	works.rng.seed = 923
	works.paint.vertex_color_use_as_albedo = true
	works.paint.vertex_color_is_srgb = true
	works.gem.shader = preload("res://mine/geode.gdshader")
	works.flame.emission_enabled = true
	works.flame.emission = Color("ff9c31")
	works.flame.emission_energy_multiplier = 5.
	works.flame.albedo_color = Color("f6c87d")
	var a := Art.new()
	a.box(Vector3(0,-.17,0),Vector3(10,.25,20),Color("352c39"))
	a.box(Vector3(0,2.4,-7.2),Vector3(10,6.,1.),Works.TAR)
	for side in [-1,1]:
		for i in 14:
			var p := Vector3((3.91+.13*sin(i))*side,2.5,-6.5+i*1.23)
			a.box(p,Vector3(1.48,6.,1.4),Color("484456").lightened(.04*(i%3)),Basis(Vector3.BACK,.08*sin(i)))
		for z in [-5.,-2.,.57,3.8,6.8]:
			var x: float = side*2.99
			a.box(Vector3(x,2.57,z),Vector3(.32,5.2,.35),Works.WOOD)
			a.spar(Vector3(x,4.0,z),Vector3(x*.65,5.07,z),.2,Works.END_GRAIN)
			for y in [.21,1.93,4.25]:
				a.box(Vector3(x,y,z),Vector3(.37,.14,.41),Works.IRON)
		works._lantern(self,Vector3(side*2.78,2.76,.91),5.2)
		works._geode(Vector3(side*1.62,0.,-3.7),2.87,Works.ICE)
		works._light(self,Vector3(side*1.5,2.13,-1.28),Color("35edeb"),4.6,5.)
		a.spar(Vector3(side*.342,.045,-7.),Vector3(side*.342,.045,7.),.061,Works.STEEL)
	for z in [-5.,-2.,.57,3.8,6.8]:
		a.box(Vector3(0,5.13,z),Vector3(6.42,.27,.39),Works.WOOD)
	for i in 48:
		a.box(Vector3(0,-.011,-6.8+i*.29),Vector3(1.16,.06,.134),Works.TRACK)
	works._batch(a)
	works._light(self,Vector3(0,3.3,2.9),Color("ddc7ac"),5.,1.45)
	cart = works._cart(Transform3D.IDENTITY,true)
	cart.scale = Vector3.ONE*.56
	cart.collision_layer = 0
	cart.collision_mask = 0
	view(0)


func view(t: int) -> void:
	var close := smoothstep(0.,77.,t)-smoothstep(90.,164.,t)
	var ride := smoothstep(172.,246.,t)-smoothstep(340.,412.,t)
	camera.position = Vector3(.35,2.64,6.58).lerp(Vector3(.46,3.83,2.23),close).lerp(Vector3(1.05,1.17,4.1),ride)
	camera.look_at(Vector3(0,lerpf(lerpf(2.49,4.,close),1.42,ride),0))
	cart.position = Vector3(0,-.065,lerpf(3.96,-4.2,smoothstep(220.,378.,t)))


func clear_path() -> bool:
	var query := PhysicsShapeQueryParameters3D.new()
	var box := BoxShape3D.new()
	box.size = Vector3(1.09,1.16,.43)
	query.shape = box
	query.collision_mask = 4
	query.transform = Transform3D(Basis.IDENTITY,Vector3(0,.61,1.64))
	query.motion = Vector3(0,0,-3.4)
	var hit := get_world_3d().direct_space_state.cast_motion(query)
	return hit.size()==2 and hit[0]>=1.
