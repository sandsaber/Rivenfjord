extends Node3D
## Shared artwork for the local gate test and the live castle client.
## The network renderer receives a mask, water levels and a crate pose.
const CRATE := Vector3(1.12,1.12,1.12)
const LOW := Vector3(.35,1.35,0)
const Citadel = preload("res://fortress/citadel.gd")
var castle: Citadel
var source: MeshInstance3D
var cargo: RigidBody3D
var basin: MeshInstance3D
var tank: MeshInstance3D
var stream: MeshInstance3D
var foam: CPUParticles3D
var _intact: Mesh
var _opened := false


func _box(parent: Node3D, at: Vector3, size: Vector3, finish: String) -> MeshInstance3D:
	var part := MeshInstance3D.new()
	part.mesh = castle._solids.box(size)
	part.material_override = castle._finish.paint[finish]
	part.position = at
	parent.add_child(part)
	return part


func _shape(parent: CollisionObject3D, size: Vector3, at := Vector3.ZERO) -> void:
	var shape := CollisionShape3D.new()
	var box := BoxShape3D.new()
	box.size = size
	shape.shape = box
	shape.position = at
	parent.add_child(shape)


func build(art, live := false) -> void:
	castle = art
	var room := StaticBody3D.new()
	add_child(room)
	_box(room,Vector3(0,-.17,-.5),Vector3(8.7,.34,7.8),"oak")
	_shape(room,Vector3(8.7,.34,7.8),Vector3(0,-.17,-.5))
	_shape(room,Vector3(8.4,5.,.15),Vector3(0,2.5,3.15))
	_shape(room,Vector3(8.4,5.,.15),Vector3(0,2.5,-4.1))
	for sign_x in [-1,1]:
		var x: float = 3.125*sign_x
		var wall := _box(room,Vector3(x,2.4,0),Vector3(2.,4.8,.54),"brick")
		_shape(room,Vector3(2.,4.8,.54),Vector3(x,2.4,0))
		_box(room,Vector3(4.14*sign_x,2.4,0),Vector3(.32,4.8,7.1),"granite")
		_shape(room,Vector3(.32,4.8,7.1),Vector3(4.14*sign_x,2.4,0))
		for y in [.16,3.9,4.6]:
			_box(room,Vector3(x,y,.23),Vector3(2.,.18,.36),"pale")
		_box(room,Vector3(2.2*sign_x,2.1,.19),Vector3(.24,4.2,.34),"cedar")
		for y in [.39,3.68]:
			_box(room,Vector3(2.2*sign_x,y,.19),Vector3(.3,.18,.4),"copper")
		castle._trim.begin(wall)
		castle._trim.lantern(Vector3(0,.55,.49))
		castle._trim.end()
		var lamp := OmniLight3D.new()
		lamp.position = Vector3(x,2.95,.87)
		lamp.light_color = Color("ffac51")
		lamp.omni_range = 2.7
		lamp.light_energy = 3.
		room.add_child(lamp)
	_box(room,Vector3(0,4.3,0),Vector3(4.35,1.,.55),"granite")
	_box(room,Vector3(0,3.94,.27),Vector3(4.77,.25,.5),"oak")
	_box(room,Vector3(0,.15,0),Vector3(4.3,.3,.62),"pale")
	_shape(room,Vector3(4.3,.3,.62),Vector3(0,.15,0))
	_box(room,Vector3(0,4.8,1.6),Vector3(9.,.45,3.6),"oak")
	for x in [-3.6,-1.8,0.,1.8,3.6]:
		_box(room,Vector3(x,4.5,1.8),Vector3(.28,.35,3.8),"tar")
	_box(room,Vector3(0,1.35,-4.1),Vector3(8.4,2.7,.3),"granite")
	for x in [-3.1,-2.62,-3.58]:
		_box(room,Vector3(x,.45,1.85+cos(x*12.)*.4),Vector3(.42,.9,.42),"cedar")
	for i in 12:
		var w := .32 if i%2 == 0 else .19
		_box(room,Vector3(2.52,.12+i*.22,.31),Vector3(w,.044,.055),"pale")
	source = _box(self,Vector3(0,2.05,0),Vector3(4.25,3.5,.1875),"window")
	var glass := StandardMaterial3D.new()
	glass.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	glass.albedo_color = Color(.28,.83,.98,.46)
	glass.metallic = .24
	glass.roughness = .14
	glass.cull_mode = BaseMaterial3D.CULL_DISABLED
	glass.emission_enabled = true
	glass.emission = Color(.035,.19,.28)
	glass.render_priority = 1
	source.material_override = glass
	cargo = RigidBody3D.new()
	_intact = source.mesh
	cargo.freeze = live
	cargo.mass = 425.
	cargo.position = Vector3(-1.77,.57,1.92)
	cargo.lock_rotation = true
	cargo.axis_lock_linear_x = true
	cargo.axis_lock_linear_z = true
	cargo.can_sleep = false
	add_child(cargo)
	_shape(cargo,CRATE)
	_box(cargo,Vector3.ZERO,CRATE,"cedar")
	for side in [-1,1]:
		_box(cargo,Vector3(side*.45,0,0),Vector3(.09,1.16,1.16),"iron")
		var slat := _box(cargo,Vector3(0,0,.57),Vector3(1.33,.105,.07),"pine")
		slat.rotation.z = side*.79
	_liquid()



func present(state: PackedByteArray) -> void:
	if state.is_empty():
		show_water(Vector2(2.55,0),0,0)
		return
	var open := state.decode_u32(4) != 0
	if _opened != open:
		_opened = open
		source.mesh = _cut_mesh(state.slice(28)) if open else _intact
		if open and state.decode_u32(0)-state.decode_u32(4) < 12:
			preload("res://addons/rivenfjord/fracture_effects.gd").burst(self,LOW,6,.85,30,false,Vector3.BACK,.5)
	cargo.position.y = state.decode_u32(20)/1e6
	var levels := Vector2(state.decode_u32(8)/32e6,state.decode_u32(12)/24e6)
	show_water(levels,state.decode_u32(16),state.decode_u32(0))


# Merge contiguous solid samples in each row into a single rectangle.
# The opening comes from the authority, including its irregular rim.
func _cut_mesh(mask: PackedByteArray) -> Mesh:
	var surface := SurfaceTool.new()
	surface.begin(Mesh.PRIMITIVE_TRIANGLES)
	for row in 56:
		var start := 0
		for col in 69:
			var bit := row*68+col
			if col < 68 and not (mask[bit>>3] & (1<<(bit&7))):
				continue
			if col > start:
				for corner in [0,2,3,0,3,1]:
					var x: int = col if corner & 1 else start
					var y: int = row + (corner>>1)
					surface.set_normal(Vector3.BACK)
					surface.add_vertex(Vector3((x-34)*.0625,(y-28)*.0625,.09375))
			start = col+1
	return surface.commit()


func _liquid() -> void:
	var water := ShaderMaterial.new()
	water.shader = preload("res://tools/sluice_water.gdshader")
	for index in 2:
		var block := MeshInstance3D.new()
		block.mesh = BoxMesh.new()
		block.material_override = water
		block.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		add_child(block)
		if index:
			basin = block
		else:
			tank = block
	stream = MeshInstance3D.new()
	stream.mesh = ImmediateMesh.new()
	stream.material_override = water.duplicate()
	stream.material_override.set_shader_parameter("jet",true)
	stream.material_override.render_priority = 2
	stream.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	add_child(stream)
	foam = CPUParticles3D.new()
	foam.amount = 114
	foam.lifetime = .44
	foam.emission_shape = CPUParticles3D.EMISSION_SHAPE_BOX
	foam.emission_box_extents = Vector3(.56,.04,.14)
	foam.direction = Vector3(0,1,.6)
	foam.spread = 61.
	foam.initial_velocity_min = .7
	foam.initial_velocity_max = 2.8
	foam.gravity = Vector3.DOWN*10.
	foam.emitting = false
	var drop := BoxMesh.new()
	drop.size = Vector3(.045,.065,.045)
	var white := StandardMaterial3D.new()
	white.albedo_color = Color("b6faff")
	drop.material = white
	white.emission_enabled = true
	white.emission = Color(.43,.88,.94)
	foam.mesh = drop
	add_child(foam)


func show_water(levels: Vector2, flow: int, tick: int) -> void:
	tank.scale = Vector3(8.,levels.x,4.)
	tank.position = Vector3(0,levels.x*.5,-2.1)
	basin.visible = levels.y > 0.
	basin.scale = Vector3(8.,maxf(.001,levels.y),3.)
	basin.position = Vector3(0,levels.y*.5,1.6)
	tank.material_override.set_shader_parameter("clock",tick/60.)
	stream.visible = flow > 0
	foam.emitting = stream.visible
	if not stream.visible:
		return
	# Draw the lower breach jet from its wetted section. The model
	# transfers water directly between basins, with no third inventory.
	var lower := maxf(levels.y,LOW.y-.84)
	var upper := minf(levels.x,LOW.y+.84)
	var y := (lower+upper)*.5
	var speed := sqrt(19.62*maxf(.01,levels.x-y))
	var time := sqrt(2.*maxf(.001,y-levels.y+.20)/9.81)
	foam.position = Vector3(LOW.x,levels.y,.12+time*speed)
	stream.material_override.set_shader_parameter("clock",tick/60.)
	var mesh := stream.mesh as ImmediateMesh
	mesh.clear_surfaces()
	mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES)
	for j in 10:
		for i in 12:
			for corner in [Vector2.ZERO,Vector2.RIGHT,Vector2.DOWN,Vector2.RIGHT,Vector2.ONE,Vector2.DOWN]:
				var u: float = (i+corner.x)/12.
				var v: float = (j+corner.y)/10.
				var phase := u*TAU
				var radius := .72*(1.-.39*v) + .075*sin(phase*5.+v*9.-tick*.2)
				var h := .42*(upper-lower)*(1.-.48*v)
				mesh.surface_set_uv(Vector2(u,v))
				mesh.surface_set_normal(Vector3(cos(phase),sin(phase),.1).normalized())
				mesh.surface_add_vertex(Vector3(LOW.x+radius*cos(phase),
					y+h*sin(phase)-4.905*time*time*v*v,.12+speed*time*v))
	mesh.surface_end()
