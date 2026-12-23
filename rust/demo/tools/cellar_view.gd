extends Node3D
## Shared artwork for the local gate test and the live castle client.
## The network renderer receives a mask, water levels and a crate pose.
const CRATE := Vector3(1.12,1.12,1.12)
const LOW := Vector3(.35,1.35,0)
const Citadel = preload("res://fortress/citadel.gd")
var castle: Citadel
var source: MeshInstance3D
var cargo: RigidBody3D
var _items: Array[Node3D] = []
var _last_depth := 0.
var _wet := 0
var basin: MeshInstance3D
var tank: MeshInstance3D
var stream: MeshInstance3D
var foam: CPUParticles3D
var _intact: Mesh
var _jets := 0
var _mask := PackedByteArray()
var _holes: Array[Rect2] = []
var _sprays: Array[CPUParticles3D] = []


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


func build(art, live := false, multi := false, drift := false) -> void:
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
	for x in ([] if drift else ([-3.23,-3.68] if multi else [-3.1,-2.62,-3.58])):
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
	cargo.position = Vector3(-2.31 if multi else -1.77,.57,1.92)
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
	if drift:
		_build_cargo()


# Close the sight lines at the edges of the cutaway when the exterior
# is culled. These three static faces replace the distant masonry only.
func cutaway_walls() -> Node3D:
	var walls := Node3D.new()
	walls.visible = false
	add_child(walls)
	# Overlap the jambs behind the opening. The near plane slices through
	# the front corners as the camera pans on a wide phone display.
	for side in [-1,1]:
		_box(walls,Vector3(side*7.,2.4,-.65),Vector3(8.,12.,.5),"granite")
	_box(walls,Vector3(0,4.7,-4.1),Vector3(8.4,4.,.3),"granite")
	return walls


func _build_cargo() -> void:
	var chest := _box(self,Vector3.ZERO,Vector3(.88,.72,.76),"oak")
	_box(chest,Vector3(0,.27,0),Vector3(.91,.18,.79),"pine")
	for side in [-1,1]:
		_box(chest,Vector3(.31*side,0,0),Vector3(.08,.75,.81),"iron")
	_box(chest,Vector3(0,.12,.41),Vector3(.18,.22,.07),"copper")
	var board := _box(self,Vector3.ZERO,Vector3(1.55,.16,.39),"pine")
	var beam := _box(self,Vector3.ZERO,Vector3(1.52,.24,.34),"cedar")
	for side in [-1,1]:
		_box(beam,Vector3(.57*side,0,0),Vector3(.09,.26,.36),"iron")
	_items = [cargo,chest,board,beam,
		_box(self,Vector3.ZERO,Vector3(.55,.44,.48),"pale"),
		_box(self,Vector3.ZERO,Vector3(.50,.36,.49),"brick")]
	for item in _items:
		item.visible = false
	basin.material_override = tank.material_override.duplicate()
	basin.material_override.set_shader_parameter("drift",true)


func _place_cargo(state: PackedByteArray, level: float) -> void:
	var wet := 0
	for i in _items.size():
		var at := 40+i*28
		var p := Vector3(state.decode_float(at),state.decode_float(at+4),state.decode_float(at+8))
		var q := Quaternion(state.decode_float(at+12),state.decode_float(at+16),state.decode_float(at+20),state.decode_float(at+24))
		var item := _items[i]
		var falling := item.visible and item.position.y > _last_depth and p.y <= level
		item.transform = Transform3D(Basis(q.normalized()),p)
		item.visible = i < 3 or state.decode_u32(4) != 0
		if p.y <= level and item.visible:
			wet |= 1<<i
			if i >= 3 and falling and not (_wet & (1<<i)):
				var splash := foam.duplicate() as CPUParticles3D
				splash.one_shot = true
				splash.emission_box_extents = Vector3(.23,.04,.18)
				splash.amount = 42
				splash.position = Vector3(p.x,level,p.z)
				splash.finished.connect(splash.queue_free)
				add_child(splash)
				splash.restart()
		if i < 4:
			var at_surface := clampf(1.-absf(p.y-level)*2.,0.,1.) if item.visible else 0.
			basin.material_override.set_shader_parameter("cargo"+str(i),Vector3(item.global_position.x,item.global_position.z,at_surface))
	_last_depth = level
	_wet = wet


func present(state: PackedByteArray, external_pane := false) -> void:
	if state.is_empty():
		show_water(Vector2(2.55,0),0,0)
		return
	var drift := not _items.is_empty()
	var multi := drift or state.size() == 36 or state.size() == 512
	var mask := state.slice(208 if drift else (36 if multi else 28))
	if _mask != mask:
		_mask = mask
		if not external_pane:
			source.mesh = _cut_mesh(mask) if not mask.is_empty() else _intact
		if multi:
			_update_holes(state)
		elif not mask.is_empty() and state.decode_u32(0)-state.decode_u32(4) < 12:
			preload("res://addons/rivenfjord/fracture_effects.gd").burst(self,LOW,6,.85,30,false,Vector3.BACK,.5)
	var levels := Vector2(state.decode_u32(8)/32e6,state.decode_u32(12)/24e6)
	if drift:
		levels.y += state.decode_u32(36)/24e6
		_place_cargo(state,levels.y)
	else:
		cargo.position.y = state.decode_u32(20)/1e6
	show_water(levels,state.decode_u32(16),state.decode_u32(0))


# The three targets occupy disjoint column bands. Measure each broken
# rim only when the server replaces the mask, including on a late join.
func _update_holes(state: PackedByteArray) -> void:
	var holes: Array[Rect2] = [Rect2(),Rect2(),Rect2()]
	for bit in _mask.size()*8:
		if _mask[bit>>3] & (1<<(bit&7)):
			var col := bit%68
			var index := 0 if col < 23 else (1 if col < 45 else 2)
			var cell := Rect2((col-34)*.0625,.3+floori(bit/68.)*.0625,.0625,.0625)
			holes[index] = holes[index].merge(cell) if holes[index].has_area() else cell
	for i in 3:
		if not holes[i].has_area() or (_holes.size() and _holes[i].has_area()):
			continue
		var age := state.decode_u32(0)-state.decode_u32([28,32,4][i])
		if age < 12:
			var c := holes[i].get_center()
			preload("res://addons/rivenfjord/fracture_effects.gd").burst(self,Vector3(c.x,c.y,.1),6,.55,22,false,Vector3.BACK,.45)
	_holes = holes
	if _sprays.is_empty():
		if _items.is_empty():
			basin.material_override = tank.material_override.duplicate()
		_sprays.append(foam)
		for i in 2:
			var spray := foam.duplicate() as CPUParticles3D
			add_child(spray)
			_sprays.append(spray)
		for spray in _sprays:
			spray.amount = 65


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
	if not _holes.is_empty():
		_show_jets(levels,flow,tick)
		return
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

# Only the part between the free surfaces produces an airborne jet.
# Submerged rows still contribute to the server's basin transfer.
func _show_jets(levels: Vector2, flow: int, tick: int) -> void:
	var mesh := stream.mesh as ImmediateMesh
	mesh.clear_surfaces()
	stream.material_override.set_shader_parameter("clock",tick/60.)
	var active := false
	var jets := 0
	# Decorative spreading in the first few centimetres. The server
	# remains the only source of water depth and crate displacement.
	var spread := minf(8.,sqrt(levels.y)*43.)
	basin.material_override.set_shader_parameter("clock",tick/60.)
	basin.material_override.set_shader_parameter("spread",spread)
	for i in 3:
		var hole := _holes[i]
		var lo := maxf(levels.y,hole.position.y)
		var hi := minf(levels.x,hole.end.y)
		var spray := _sprays[i]
		var impact := Vector3.ZERO
		if flow > 0 and hi-lo > .002:
			jets |= 1<<i
			if not active:
				mesh.surface_begin(Mesh.PRIMITIVE_TRIANGLES)
				active = true
			var center := hole.get_center()
			var y := (lo+hi)*.5
			var speed := sqrt(19.62*(levels.x-y))
			var travel := sqrt(2.*(y-levels.y)/9.81)
			var half := hole.size*.5
			var radius := half.x*sqrt(maxf(0.,1.-pow((y-center.y)/half.y,2.)))*.83
			var depth := (hi-lo)*.43
			var reach := speed*travel
			spray.position = Vector3(center.x,levels.y,.12+reach)
			spray.emission_box_extents = Vector3(radius*.75,.04,.12)
			var power := clampf(radius*depth*speed*3.,0.,1.)
			spray.initial_velocity_max = 1.+1.8*power
			impact = Vector3(spray.global_position.x,spray.global_position.z,power)
			_draw_jet(mesh,Vector3(center.x,y,.12),radius,depth,reach,y-levels.y,tick)
		spray.emitting = impact.z > .02
		basin.material_override.set_shader_parameter("impact"+str(i),impact)
	if jets != _jets:
		_jets = jets
		print("CASTLE JETS tick=",tick," mask=",jets)
	stream.visible = active
	if active:
		mesh.surface_end()


func _draw_jet(mesh: ImmediateMesh, at: Vector3, width: float, height: float, reach: float, fall: float, tick: int) -> void:
	for j in 8:
		for i in 10:
			for corner in [Vector2.ZERO,Vector2.RIGHT,Vector2.DOWN,Vector2.RIGHT,Vector2.ONE,Vector2.DOWN]:
				var u: float = (i+corner.x)/10.
				var v: float = (j+corner.y)/8.
				var phase := u*TAU
				var scale_at_v := (1.-.29*v)*(1.+.08*sin(phase*5.+v*9.-tick*.2))
				mesh.surface_set_uv(Vector2(u,v))
				mesh.surface_set_normal(Vector3(cos(phase),sin(phase),.1).normalized())
				mesh.surface_add_vertex(at+Vector3(width*scale_at_v*cos(phase),
					height*scale_at_v*sin(phase)-fall*v*v,reach*v))
