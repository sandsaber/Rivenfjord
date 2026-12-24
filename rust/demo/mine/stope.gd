extends Node3D
## Only the marked timber set carries this pocket of fractured rock.
const Art = preload("res://tools/town_art.gd")
const Works = preload("res://mine/works.gd")
const Effects = preload("res://addons/rivenfjord/fracture_effects.gd")
const Vein = preload("res://mine/vein.gd")
const REACH := 6.5
const POSTS := [-1.85,1.85]
const ENTRY := Vector3(0,1.62,3.55)
const SILL := 3.05
const RUNNERS := 6
var vein: Vein
var members: Array[RigidBody3D] = []
var links := PackedInt32Array()
var broken := PackedInt32Array()
var health := [2,2]
var falling: Array[RigidBody3D] = []
var origins := PackedVector3Array()
var cooldown := 0.
var released := 0
var _strata := ShaderMaterial.new()
var _paint: Material
var _rng := RandomNumberGenerator.new()


func _body(at: Vector3, size: Vector3, art: Art, density: float) -> RigidBody3D:
	var body := RigidBody3D.new()
	body.position = at
	body.freeze = true
	body.mass = size.x*size.y*size.z*density
	body.collision_mask = 15
	body.continuous_cd = true
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = size
	shape.shape = box
	body.add_child(shape)
	var visual := MeshInstance3D.new()
	visual.mesh = art.finish()
	visual.material_override = _paint
	body.add_child(visual)
	add_child(body)
	return body


func _member(at: Vector3, size: Vector3, art: Art, supports: Array, density: float) -> RigidBody3D:
	var body := _body(at,size,art,density)
	for id in supports:
		links.append(id)
		links.append(members.size())
	members.append(body)
	return body


func _post(x: float) -> void:
	var a := Art.new()
	var size := Vector3(.43,SILL,.47)
	a.box(Vector3.ZERO,size,Works.WOOD)
	for y in [-1.24,-.45,.45,1.27]:
		a.box(Vector3.UP*y,Vector3(.5,.12,.54),Works.IRON)
		for edge in [-.15,.15]:
			a.box(Vector3(edge,y,.28),Vector3.ONE*.065,Works.BRASS)
	for y in [-.11,.11]:
		a.box(Vector3.UP*y,Vector3(.45,.095,.49),Color("f4b433"))
	_member(Vector3(x,SILL*.5,.34),size,a,[],650.)


func _rock(at: Vector3, size: Vector3, parent: int) -> void:
	# Two irregular rings give each block a chipped edge and distinct facets.
	var a := Art.new()
	var sides := [Vector2(-.76,-1),Vector2(.71,-1),Vector2(1,-.72),Vector2(1,.79),
		Vector2(.68,1),Vector2(-.74,1),Vector2(-1,.74),Vector2(-1,-.71)]
	var tint := Color("635769").lightened(_rng.randf_range(0.,.26))
	var rings: Array[PackedVector3Array] = []
	for row in 3:
		var ring := PackedVector3Array()
		for q: Vector2 in sides:
			var r := _rng.randf_range(.92,1.) if row==1 else _rng.randf_range(.45,.99)
			var y := (row-1)*.5 if row!=1 else _rng.randf_range(-.27,.13)
			var facing := .5 if q.y<.5 or at.z<.5 else _rng.randf_range(.42,.91)
			ring.append(Vector3(q.x*r*.5,y,q.y*r*facing)*size)
		rings.append(ring)
	for j in 8:
		var k := (j+1)%8
		for row in 2:
			a._face(rings[row][j],rings[row+1][j],rings[row+1][k],rings[row][k],
				tint.darkened(_rng.randf_range(.03,.31)))
		a._triangle(Vector3.DOWN*size.y*.5,rings[0][j],rings[0][k],tint)
		a._triangle(Vector3.UP*size.y*.5,rings[2][k],rings[2][j],tint)
	var rock := _member(at,size,a,[parent],2450.)
	var skin := rock.get_child(1) as MeshInstance3D
	skin.material_override = _strata
	var collider := rock.get_child(0) as CollisionShape3D
	collider.shape = skin.mesh.create_convex_shape()
	skin.set_instance_shader_parameter("offset",at)
	origins.append(at)
	falling.append(rock)


func build(works: Works, supports_only := false) -> void:
	_paint = works.paint
	_strata.shader = preload("res://mine/strata.gdshader")
	_rng.seed = 419
	if not supports_only:
		if not vein:
			vein = Vein.new()
		vein.position = Vector3(-2.8,.01,-4.18)
		add_child(vein)
	for x in POSTS:
		_post(x)
	var beam := Art.new()
	var size := Vector3(5.1,.37,.52)
	beam.box(Vector3.ZERO,size,Works.WOOD)
	for x in POSTS:
		beam.box(Vector3(x,0,0),Vector3(.27,.39,.55),Works.IRON)
	_member(Vector3(0,SILL+.185,.34),size,beam,[0,1],650.)
	for i in RUNNERS:
		var plank := Art.new()
		var p := Vector3((i-2.5)*.81,3.54,.12)
		var board := Vector3(.78,.24,3.24)
		plank.box(Vector3.ZERO,board,Works.WOOD.lightened(.035*(i%3)))
		plank.box(Vector3(0,0,1.48),Vector3(.81,.26,.1),Works.IRON)
		var supporter := members.size()
		_member(p,board,plank,[2],610.)
		for j in 3:
			var h := _rng.randf_range(1.09,1.43)
			_rock(Vector3(p.x,3.66+h*.5,1.18-j*1.04),Vector3(.798,h,1.026),supporter)
	works._lantern(self,Vector3(-2.82,2.1,1.42),6.)
	works._light(self,Vector3(2.85,2.64,-.6),Color("5af4e9"),5.6,3.)
	# The cracked upper stratum remains attached to the walls above the loose blocks.
	var crown := Art.new()
	for i in 12:
		var x := (i-5.5)*.51
		var h := _rng.randf_range(1.05,1.53)
		crown.box(Vector3(x,5.25,.15),Vector3(.69,h,3.5),Color("70616c"),
			Basis.from_euler(Vector3(.045*sin(i),.03,.15*cos(i))))
	works._batch(crown,self,_strata)
	var detail := Art.new()
	for i in 54:
		var r := _rng.randf_range(.08,.38)
		var x := _rng.randf_range(2.52,3.54)*(-1 if i%2 else 1)
		detail.box(Vector3(x,.08,_rng.randf_range(-2.,2.6)),Vector3(r,.85*r,1.3*r),
			Color("5a5360").lightened(.045*(i%4)),Basis.from_euler(Vector3(i*.21,i,.38)))
	detail.box(Vector3(-2.82,1.,1.42),Vector3(.23,1.83,.24),Works.WOOD)
	works._batch(detail,self)
	works._solid(Transform3D(Basis.IDENTITY,Vector3(-2.82,1.,1.42)),Vector3(.23,2.,.24),self)
	detail = Art.new()
	detail.box(Vector3(0,3.22,.63),Vector3(2.15,.32,.1),Works.TAR)
	works._batch(detail,members[2]).position = -members[2].position
	var signboard := works._sign("DRAIN   /   03" if supports_only else "A U   /   0 7",to_global(Vector3(0,3.22,.695)),global_basis.z,.0028)
	signboard.reparent(members[2])


func _physics_process(delta: float) -> void:
	cooldown = maxf(0.,cooldown-delta)


func strike(eye: Vector3, direction: Vector3) -> String:
	if cooldown>0. or direction.is_zero_approx():
		return ""
	var ray := PhysicsRayQueryParameters3D.create(eye,eye+direction.normalized()*REACH,15)
	var hit := get_world_3d().direct_space_state.intersect_ray(ray)
	if hit.is_empty():
		return ""
	var at: Vector3 = hit.position
	var id := members.find(hit.collider) if hit.collider is RigidBody3D else -1
	if hit.collider==vein:
		if vein.extract(at,hit.normal)==0:
			return ""
	elif id in [0,1] and health[id]>0:
		health[id] -= 1
		if health[id]==0:
			_break_post(id)
		else:
			var notch := Art.new()
			notch.box(Vector3(0,0,.24),Vector3(.425,.14,.04),Works.TAR,Basis(Vector3.BACK,.29))
			var mark := MeshInstance3D.new()
			mark.mesh = notch.finish()
			mark.material_override = _paint
			members[id].add_child(mark)
	else:
		return ""
	cooldown = .28
	var material := 1 if id<0 else 2
	Effects.burst(self,at,material,.49,18,false,hit.normal,.35)
	Effects.burst(self,at,material,.44,9,true,hit.normal,.16)
	return "rock" if id<0 else "post"+str(id)


func _break_post(id: int) -> void:
	broken.append(id)
	var post := members[id]
	post.collision_layer = 0
	post.collision_mask = 0
	post.hide()
	for y in [.6,2.32]:
		var chunk := Art.new()
		var size := Vector3(.39,1.16,.41)
		chunk.box(Vector3.ZERO,size,Works.WOOD)
		chunk.box(Vector3.UP*.29,Vector3(.42,.12,.46),Works.IRON)
		var splinter := _body(Vector3(POSTS[id],y,.34),size,chunk,620.)
		splinter.freeze = false
		splinter.linear_velocity = global_basis*Vector3(signf(POSTS[id]),.12,y)
		splinter.angular_velocity = global_basis*Vector3(y,.16,.41)
	# Resolve support from surviving foundations. Jolt owns subsequent contacts.
	for wave in RivenVolume.support_waves(members.size(),PackedInt32Array([0,1]),links,broken):
		for index in wave:
			var body := members[index]
			if body.freeze:
				body.freeze = false
				released += 1
				if index==2:
					Effects.burst(self,body.global_position,1,1.32,38,true,Vector3.DOWN,.45)
