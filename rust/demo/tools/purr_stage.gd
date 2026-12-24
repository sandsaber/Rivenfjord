extends "res://tools/room_stage.gd"
## Five independent carved panels on the quay.
var panels: Array[Node3D] = []
var glaze := StandardMaterial3D.new()
var edge := StandardMaterial3D.new()
var metal := StandardMaterial3D.new()


func setup_panels() -> void:
	_harbour()
	add_child(camera)
	camera.current = true
	camera.fov = 40.
	glaze.albedo_color = Color("175564")
	edge.albedo_color = Color("e6ad53")
	metal.albedo_color = Color("c25632")
	var backing := StandardMaterial3D.new()
	backing.albedo_color = Color("ffa829")
	backing.emission_enabled = true
	backing.emission = Color("ff9f20")
	backing.emission_energy_multiplier = 1.8
	for i in 5:
		var frame := Node3D.new()
		frame.position = Vector3(4.+(i-2)*4.76,2.85,-3.)
		add_child(frame)
		var a := Art.new()
		for s in [-1.,1.]:
			a.box(X*s*2.15,Vector3(.34,5.64,.94),Art.BEAM)
			a.box(X*s*2.01+Z*.30,Vector3(.1,4.14,.11),Art.GOLD)
			a.box(Y*s*2.04+Z*.27,Vector3(4.14,.1,.16),Art.GOLD)
			for y in [-2.46,2.33]:
				a.box(Vector3(s*2.15,y,0),Vector3(.48,.35,1.14),Art.STONE)
			for y in [-1.76,0.,1.76]:
				a.box(Vector3(s*2.16,y,.47),Vector3(.17,.17,.1),Art.GOLD,Basis(Z,.785))
			var roof := Basis(Z,-.39*s)
			a.box(Vector3(1.19*s,2.94,0),Vector3(2.62,.21,1.57),Art.COPPER,roof)
			for k in 6:
				a.box(Vector3(1.19*s,2.94,0)+roof.x*(k-2.5)*.44+roof.y*.11,
					Vector3(.075,.08,1.65),Color("50a294"),roof)
			a.spar(Vector3(0,3.37,.35),Vector3(2.28*s,2.46,.35),.17,Art.BEAM)
		a.box(Y*2.22,Vector3(4.71,.29,1.1),Art.BEAM)
		a.box(Y*2.69+Z*.44,Vector3(.47,.47,.12),Art.GOLD,Basis(Z,.785))
		a.box(Y*3.47,Vector3(.27,.26,1.84),Art.OAK)
		a.box(Y*-2.48,Vector3(4.74,.81,1.24),Art.STONE)
		a.box(Y*-2.14,Vector3(4.75,.16,1.38),Art.LIME)
		a.box(Y*-2.68,Vector3(4.75,.28,1.52),Art.BEAM)
		_show(frame,a.finish())
		var lamp := MeshInstance3D.new()
		var box := BoxMesh.new()
		box.size = Vector3(4.07,4.07,.1)
		lamp.mesh = box
		lamp.position.z = -.35
		lamp.material_override = backing
		frame.add_child(lamp)
		var panel := Node3D.new()
		panels.append(panel)
		frame.add_child(panel)
	view(0)


func publish(i: int, field: RivenVolume) -> bool:
	var panel := panels[i]
	for old in panel.get_children():
		old.queue_free()
	field.invalidate_all()
	if not field.rebuild(false,-1,0,1,[]) or field.poll()!=1:
		return false
	while field.tiles_left()>0:
		for tile in field.take_tiles(128):
			if not tile.mesh:
				continue
			var mesh := MeshInstance3D.new()
			mesh.mesh = tile.mesh
			for k in tile.slots.size():
				var slot: int = tile.slots[k]
				mesh.set_surface_override_material(k,glaze if slot==0 else (edge if slot==-1 else metal))
			panel.add_child(mesh)
	return true


func view(t: int) -> void:
	var close := smoothstep(0.,54.,t)-smoothstep(66.,128.,t)
	var follow := smoothstep(133.,192.,t)-smoothstep(272.,341.,t)
	var target := Vector3(4,2.95,-3)
	var angle := lerpf(.29,-.29,smoothstep(0.,400.,t))
	var dist := lerpf(20.8,8.7,close+follow)
	camera.position = target+Vector3(sin(angle)*dist,lerpf(3.,.5,close+follow),cos(angle)*dist)
	camera.look_at(target)
