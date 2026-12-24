extends "res://tools/room_stage.gd"
## Replace only a changed wall's visual and disjoint Jolt boxes. The
## original owner stays in the space until the room accepts its ticket.
var runner := CharacterBody3D.new()
var original_center: Vector3
var crossed := false
var stopped := false


func arrange(bake: Bake) -> void:
	setup(bake)
	original_center = bearings[0].position
	runner.collision_layer = 0
	runner.collision_mask = 2
	add_child(runner)
	_shape(runner,AABB(Vector3(-.44,-.75,-.175),Vector3(.88,1.5,.35)))
	var art := Art.new()
	art.box(Vector3.ZERO,Vector3(.86,1.10,.34),Art.OAK)
	for y in [-.44,.44]:
		art.box(Vector3(0,y,0),Vector3(.88,.1,.35),Art.GOLD)
	for x in [-.32,.32]:
		art.box(Vector3(x,0,0),Vector3(.08,1.14,.35),Art.BEAM)
		art.box(Vector3(x,-.64,0),Vector3(.19,.21,.24),Art.TAR)
	art.box(Vector3(0,.64,0),Vector3(.32,.16,.28),Art.COPPER)
	_show(runner,art.finish())
	runner.position = Vector3(0,.81,4.4)
	runner.visible = false


func path_clear(x: float) -> bool:
	var q := PhysicsShapeQueryParameters3D.new()
	q.shape = runner.get_child(0).shape
	q.collision_mask = 2
	q.transform = Transform3D(Basis.IDENTITY,Vector3(x,.81,3.8))
	q.motion = Vector3(0,0,-2.8)
	var result := get_world_3d().direct_space_state.cast_motion(q)
	return result.size()==2 and result[0]>=1.


func ray_clear(x: float) -> bool:
	var ray := PhysicsRayQueryParameters3D.create(Vector3(x,.81,3.8),Vector3(x,.81,1.),2)
	return get_world_3d().direct_space_state.intersect_ray(ray).is_empty()


func replacement(rows: PackedInt32Array) -> Array:
	var art := Art.new()
	var next := []
	var volume := 0.
	for i in range(0,rows.size(),6):
		var lo := Vector3(rows[i],rows[i+1],rows[i+2])*Bake.PITCH
		var hi := Vector3(rows[i+3],rows[i+4],rows[i+5])*Bake.PITCH
		var box := AABB(lo-original_center,hi-lo)
		var col := CollisionShape3D.new()
		col.shape = BoxShape3D.new()
		col.shape.size = box.size
		col.position = box.get_center()
		next.append(col)
		volume += box.get_volume()
		# Clip the original stone courses to the replacement boxes.
		for y in 8:
			for x in 5:
				var p := Vector3(x*.8-2.,y*.3125,2.)
				var a := p.max(lo)
				var b := (p+Vector3(.8,.3125,.375)).min(hi)
				if b.x>a.x and b.y>a.y and b.z>a.z:
					art.box((a+b)*.5-original_center,b-a-Vector3.ONE*.006,
						Color("9d9290").darkened(((y*7+x*3)%5)*.044))
	var mesh := MeshInstance3D.new()
	mesh.mesh = art.finish()
	mesh.material_override = paint
	next.append(mesh)
	return [next,250.*volume/3.75]


func commit_wall(job: Array) -> void:
	var wall := bearings[0]
	for part in wall.get_children():
		part.free()
	for part in job[0]:
		wall.add_child(part)
	wall.mass = job[1]


func advance(t: int) -> void:
	if t==160:
		runner.visible = true
	if t>=160 and t<208 and not stopped:
		stopped = runner.move_and_collide(Vector3(0,0,-.076))!=null
		crossed = runner.position.z<1.6
	if t==210:
		runner.visible = false
		runner.position = Vector3(0,.81,4.4)
	var close := smoothstep(0.,100.,t)-smoothstep(258.,368.,t)
	var angle := lerpf(.34,-.38,smoothstep(30.,316.,t))
	var target := Vector3(3.96,3.18,0).lerp(Vector3(0,1.8,1.7),close)
	target.y -= .95*smoothstep(302.,372.,t)
	var r := lerpf(17.6,8.5,close)
	camera.position = target+Vector3(sin(angle)*r,lerpf(4.35,.61,close),cos(angle)*r)
	camera.look_at(target)
