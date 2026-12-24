extends Node3D
## The room moves as one Jolt compound after the volume releases it.
const Art = preload("res://tools/town_art.gd")
const SkyRig = preload("res://art/atmosphere.gd")
const Bake = preload("res://tools/room_bake.gd")
const X := Vector3.RIGHT
const Y := Vector3.UP
const Z := Vector3.BACK
var camera := Camera3D.new()
var paint := StandardMaterial3D.new()
var upper: RigidBody3D
var bearings: Array[RigidBody3D] = []


func _show(parent: Node3D, mesh: Mesh, p := Vector3.ZERO) -> void:
	var model := MeshInstance3D.new()
	model.mesh = mesh
	model.material_override = paint
	model.position = p
	parent.add_child(model)


func _shape(body: PhysicsBody3D, box: AABB) -> void:
	var shape := BoxShape3D.new()
	shape.size = box.size
	var col := CollisionShape3D.new()
	col.shape = shape
	col.position = box.get_center()
	body.add_child(col)


func _body(parent: Node3D, p: Vector3) -> RigidBody3D:
	var b := RigidBody3D.new()
	b.position = p
	b.freeze = true
	b.collision_layer = 2
	b.collision_mask = 1
	parent.add_child(b)
	return b


func _loft(bake: Bake) -> ArrayMesh:
	var a := Art.new()
	for id in bake.members:
		if id in Bake.WALLS:
			continue
		var b := bake.bounds(id)
		a.box(b.get_center(),b.size,Art.BEAM if id in ["deck","cap"] else Art.LIME)
	for s in [-1.,1.]:
		var rot := Basis(Z,-s*.55)
		var center := Vector3(1.69*s,6.18,0)
		a.box(center,Vector3(4.05,.26,6.1),Art.COPPER,rot)
		for j in 9:
			a.box(center+rot.x*(j-4)*.437+rot.y*.14,Vector3(.09,.06,6.14),Color("489489"),rot)
		var edge := Vector3(0,5.18,2.49*s)
		a._triangle(edge-X*3*s,edge+X*3*s,edge+Y*1.85,Art.LIME)
		a.box(edge+Y*.64+Z*s*.04,Vector3(.64,.85,.14),Art.GLASS)
		for x in [-2.9,-1.,1.,2.9]:
			a.box(Vector3(x,3.88,2.51*s),Vector3(.16,2.32,.16),Art.BEAM)
		for x in [-1.94,0.,1.94]:
			var p := Vector3(x,3.94,2.54*s)
			a.box(p,Vector3(1.05,1.35,.17),Art.BEAM)
			a.box(p+Z*s*.05,Vector3(.83,1.12,.15),Color("ffa949"))
			a.box(p+Z*s*.14,Vector3(.075,1.14,.07),Art.BEAM)
			a.box(p+Z*s*.14,Vector3(.84,.08,.07),Art.BEAM)
			a.box(p-Y*.68,Vector3(1.28,.13,.48),Art.OAK)
			for k in 6:
				a.box(p+Vector3(k*.16-.42,-.49+.05*(k%2),s*.21),Vector3(.18,.22,.21),
					Color("65864c") if k%2 else Art.RED)
		for j in [-1.,1.]:
			a.spar(Vector3(3*s,2.8,j*2.35),Vector3(3*s,4.97,j*.2),.16,Art.BEAM)
			a.spar(Vector3(j*3.,5.18,2.57*s),Vector3(0,7.01,2.57*s),.17,Art.BEAM)
			a.box(Vector3(3*s,3.88,j*2.38),Vector3(.2,2.38,.2),Art.BEAM)
	a.box(Vector3(0,7.22,0),Vector3(.33,.31,6.26),Art.BEAM)
	a.box(Vector3(1.8,6.38,-1.3),Vector3(.65,2.38,.65),Art.RED)
	a.box(Vector3(1.8,7.58,-1.3),Vector3(.82,.22,.82),Art.STONE)
	a.box(Y*2.61,Vector3(6.38,.26,5.38),Art.BEAM)
	a.box(Y*5.1,Vector3(6.32,.21,5.35),Art.BEAM)
	return a.finish()


func _masonry(size: Vector3) -> ArrayMesh:
	var a := Art.new()
	var along_x := size.x>size.z
	var count := 5 if along_x else 4
	var width := maxf(size.x,size.z)/count
	for row in 8:
		for i in count:
			var u := (i-(count-1)*.5)*width
			var p := Vector3(u if along_x else 0.,(row-3.5)*.3125,0. if along_x else u)
			var ext := Vector3(width-.012,.303,.374) if along_x else Vector3(.374,.303,width-.012)
			a.box(p,ext,Color("9d9290").darkened(((row*7+i*3)%5)*.044))
	return a.finish()


func _harbour() -> void:
	paint.vertex_color_use_as_albedo = true
	paint.vertex_color_is_srgb = true
	var sky := SkyRig.new()
	add_child(sky)
	sky.setup(true)
	sky.water.position.y = -1.05
	var quay := StaticBody3D.new()
	add_child(quay)
	_shape(quay,AABB(Vector3(-10,-2,-9),Vector3(28,2,17)))
	var base := Art.new()
	base.box(Vector3(4,-1.06,-.5),Vector3(28,2.,17),Art.STONE)
	for i in 28:
		for j in 17:
			base.box(Vector3(i-9.5,-.05,j-8.5),Vector3(.991,.1,.991),
				Color("b9a796").darkened(((i*37+j*13)%7)*.018))
	for i in 16:
		var x := i*6.9-48.
		_show(self,Art.new().house(i%6,true),Vector3(x,-.5,-23.-i%3))
		base.box(Vector3(x,-1.35,-23),Vector3(7,2,10),Art.STONE)
	for i in 14:
		base.box(Vector3(-9.+i*2.,.36,-8.),Vector3(.35,.91,.35),Art.OAK)
	base.box(Vector3(4.,.54,-8.),Vector3(26.4,.15,.18),Art.BEAM)
	_show(self,base.finish())


func setup(bake: Bake) -> void:
	_harbour()
	var loft := _loft(bake)
	for instance in 2:
		var parent := Node3D.new()
		parent.position = Vector3(8.7*instance,0,-1.4*instance)
		add_child(parent)
		var top := _body(parent,Vector3.ZERO)
		top.mass = 1500.
		_show(top,loft)
		if instance==0:
			upper = top
		for id in bake.members:
			var b := bake.bounds(id)
			if id in Bake.WALLS:
				continue
			_shape(top,b)
		for id in Bake.WALLS:
			var b := bake.bounds(id)
			var body := _body(parent,b.get_center())
			body.mass = 250.
			_shape(body,bake.members[id].box)
			_show(body,_masonry(b.size))
			if instance==0:
				bearings.append(body)
	add_child(camera)
	camera.current = true
	camera.fov = 43.
	view(0)


func release(index: int, detached: bool) -> void:
	var b := bearings[index]
	var direction := b.position
	direction.y = 0.
	direction = direction.normalized()
	b.freeze = false
	b.linear_velocity = direction*3.2+Y*.42
	b.angular_velocity = Y.cross(direction)*2.5
	if detached:
		upper.freeze = false


func view(t: int) -> void:
	var close := smoothstep(0.,126.,t)-smoothstep(335.,441.,t)
	var angle := lerpf(.34,-.53,smoothstep(78.,287.,t))
	var target := Vector3(3.96,3.18,0).lerp(Vector3(0,3.05,0),close)
	target.y -= .58*smoothstep(288.,342.,t)
	var r := lerpf(17.6,13.7,close)
	camera.position = target+Vector3(sin(angle)*r,lerpf(4.35,1.27,close),cos(angle)*r)
	camera.look_at(target)
