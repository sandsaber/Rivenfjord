extends "res://tools/gallery.gd"
## The same two tests run on desktop and Android in fresh processes.
const Boulder = preload("res://addons/rivenfjord/boulder.gd")
const Gate = preload("res://addons/rivenfjord/flood_gate.gd")
const FRAMES := 360
const ROCK := Vector3(16,7.15,0)
const BED := Vector3i(8,-4,-8)
const SDF := VoxelBuffer.CHANNEL_SDF
const HIGH := Vector3(-1.1,3.2,0)
const LOW := Vector3(.35,1.35,0)
const AREAS := Vector2(32.,24.)
const START := 81600000
const CRATE := Vector3(1.12,1.12,1.12)
var camera := Camera3D.new()
var sky := Atmosphere.new()
var source: MeshInstance3D
var terrain: VoxelLodTerrain
var tool
var probe := false
var gate := Gate.new()
var control := Gate.new()
var restored := false
var basin: MeshInstance3D
var tank: MeshInstance3D
var stream: MeshInstance3D
var foam: CPUParticles3D
var flow_reference := []
var checkpoint := ""


func _attach(saved := {}) -> bool:
	actor.managed = true
	actor.threaded = false
	actor.debris_source_id = trial
	actor.debris_pool = pool
	actor.material_id = pool.substrates[trial]
	actor.pitch = .125 if terrain else .0625
	actor.pattern_seed = 731
	actor.support_faces = 0 if terrain else 15
	actor.max_fragments = 1 if terrain else 6
	actor.min_samples = 4
	actor.interior_material = castle.stone_core() if terrain else source.material_override
	actor.failed.connect(_error)
	if terrain:
		actor.ground = weakref(terrain)
	add_child(actor)
	return actor.setup(source,saved) and actor.prepare() and _drain()


func _drain() -> bool:
	for i in 512:
		if not actor.is_busy() and not pool.is_busy():
			return report.errors.is_empty()
		pool.advance_reservations(Time.get_ticks_usec()+50000)
		actor.advance_work()
		if not report.errors.is_empty():
			return false
	_error("Failed to publish")
	return false


func _resolve(_id: String) -> Dictionary:
	return {"volume":actor.volume,"materials":actor.material_for,"layer":8}


func _ledger() -> Dictionary:
	var total := actor.solid_count()
	var fragments := []
	var mass := 0.
	for body in pool.members():
		total += body.volume.solid_count()
		mass += body.mass
		fragments.append([body.paint,body.volume.solid_count(),body.snapshot().delta.sha256_text()])
	return {"wall":actor.solid_count(),"total":total,"pieces":fragments,"mass":mass,
		"delta":actor.volume.delta_base64().sha256_text()}


func _ray(point: Vector3) -> String:
	var query := PhysicsRayQueryParameters3D.create(point+Vector3.BACK*2.,point+Vector3.FORWARD*2.,8)
	var hit := get_world_3d().direct_space_state.intersect_ray(query)
	if hit.is_empty():
		return "open"
	return "debris" if pool.owns(hit.collider) else "static"


func _bed_data() -> PackedByteArray:
	var buffer := VoxelBuffer.new()
	buffer.create(16,16,16)
	tool.copy(BED,buffer,1<<SDF,false)
	return buffer.get_channel_as_byte_array(SDF)


func _save() -> bool:
	var state := {"actor":actor.snapshot(),"bodies":pool.snapshot()}
	if terrain:
		state.bed = _bed_data()
	else:
		state.water = gate.snapshot()
		state.pose = cargo.global_transform
		state.velocity = cargo.linear_velocity
	var file := FileAccess.open(checkpoint,FileAccess.WRITE)
	if not file or state.actor.is_empty() or not file.store_buffer(var_to_bytes(state)):
		return false
	file.close()
	report.saved = _ledger()
	return true


func _reload() -> bool:
	var state = bytes_to_var(FileAccess.get_file_as_bytes(checkpoint))
	if not state is Dictionary:
		return false
	var old_actor = actor
	if terrain:
		var buffer := VoxelBuffer.new()
		buffer.set_channel_depth(SDF,VoxelBuffer.DEPTH_32_BIT)
		buffer.create(16,16,16)
		if not buffer.set_channel_from_byte_array(SDF,state.bed):
			return false
		# Disturb the removed bed before loading so a no-op restore fails.
		tool.mode = VoxelTool.MODE_ADD
		tool.do_sphere(Vector3(16,5,0),1.2)
		if _bed_data() == state.bed:
			return false
		tool.paste(BED,buffer,1<<SDF)
		report.bed_equal = _bed_data() == state.bed
		actor = Boulder.new()
	else:
		control = gate
		report.resume_ml = Array(control.volumes())
		for i in range(tick,FRAMES):
			flow_reference.append(control.advance(actor,1./60.))
		gate = Gate.new()
		if not gate.setup(AREAS,0.,[START,0]) or not gate.restore(state.water):
			return false
		if Array(gate.volumes()) != report.resume_ml:
			return false
		cargo.global_transform = state.pose
		cargo.linear_velocity = state.velocity
		actor = Actor.new()
	old_actor.free()
	pool.clear()
	if not _attach(state.actor) or not pool.restore(state.bodies,_resolve):
		return false
	report.loaded = _ledger()
	restored = true
	DirAccess.remove_absolute(checkpoint)
	return report.saved == report.loaded


func _rock() -> bool:
	actor.free()
	actor = Boulder.new()
	var flat := VoxelGeneratorFlat.new()
	flat.channel = SDF
	flat.height = 0.
	terrain = VoxelLodTerrain.new()
	terrain.voxel_bounds = AABB(Vector3(-128,-64,-128),Vector3(256,128,256))
	terrain.set_generator(flat)
	terrain.set_stream(VoxelStreamMemory.new())
	terrain.set_lod_count(2)
	terrain.set_collision_lod_count(1)
	terrain.set_collision_update_delay(0)
	terrain.set_material(sky.terrain_material)
	var viewer := VoxelViewer.new()
	viewer.position = ROCK
	viewer.view_distance = 48
	viewer.requires_collisions = true
	terrain.add_child(viewer)
	add_child(terrain)
	tool = terrain.get_voxel_tool()
	tool.channel = SDF
	sky.water.position.y = .48
	camera.position = ROCK + Vector3(-5,1.35,15)
	camera.fov = 39.
	camera.look_at(ROCK-Vector3.UP*3.)
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	castle.position = Vector3(73,-23,14)
	add_child(castle)
	castle.setup(field)
	var sphere := SphereMesh.new()
	sphere.radius = 1.
	sphere.height = 2.
	sphere.radial_segments = 12
	sphere.rings = 6
	var mesh := SurfaceTool.new()
	mesh.begin(Mesh.PRIMITIVE_TRIANGLES)
	mesh.set_smooth_group(-1)
	for p in sphere.get_faces():
		var radial := 1.+.12*sin(5.*p.x+3.*p.y+2.*p.z)
		mesh.add_vertex(p*Vector3(1.9,1.48,1.62)*radial)
	mesh.generate_normals()
	source = MeshInstance3D.new()
	source.mesh = mesh.commit()
	source.position = ROCK
	source.material_override = castle.stone_core()
	add_child(source)
	if not _attach():
		return false
	for i in 250:
		await get_tree().process_frame
		OS.delay_msec(2)
		if tool.is_area_editable(AABB(Vector3(BED),Vector3.ONE*16)) and terrain.get_mesh_block_count()>0:
			break
	if not tool.is_area_editable(AABB(Vector3(BED),Vector3.ONE*16)):
		return false
	tool.mode = VoxelTool.MODE_ADD
	# A ridge crosses the x=16 block boundary beneath the authored stone.
	tool.do_sphere(Vector3(16,1.85,0),4.4)
	tool.do_sphere(Vector3(20,1,-1.7),3.3)
	tool.do_sphere(Vector3(12.6,.6,-1.8),2.6)
	tool.do_sphere(Vector3(19,.5,3.8),2.15)
	tool.mode = VoxelTool.MODE_REMOVE
	for i in 250:
		await get_tree().process_frame
		OS.delay_msec(2)
		var anchors: int = actor.check_excavation()
		if anchors > 0:
			report.anchors = [[0,anchors]]
			return true
	return false


func _dig() -> void:
	var pan := smoothstep(0.,200.,float(tick))
	camera.position = ROCK + Vector3(-5.+pan*7.,1.35+pan*1.25,15.-pan*2.)
	camera.look_at(ROCK-Vector3.UP*(3.+pan*.7))
	if tick == 36:
		tool.do_sphere(Vector3(13.9,5.25,.25),2.1)
	if tick == 96:
		tool.do_sphere(Vector3(16,5.4,.62),3.52)
	if (tick >= 36 and report.anchors.size() == 1) or (tick >= 96 and report.anchors.size() == 2):
		var anchors: int = actor.check_excavation()
		if anchors >= 0:
			report.anchors.append([tick,anchors])
			if anchors == 0:
				if not _drain() or pool.active_count() != 1:
					_error("Rock handoff failed")
					return
				report.release = tick
		else:
			OS.delay_msec(2)
	if tick == 242:
		if not _save() or not _reload():
			_error("Rock save failed")
	if tick in [20,85,220,265]:
		report.rays.append([tick,_ray(ROCK)])
	var pos := ROCK
	if pool.active_count():
		var body := pool.members()[0]
		pos = body.to_global(body.center_of_mass)
		if tick == 265:
			report.body_ray = _ray(pos)
	report.track.append([pos.x,pos.y,pos.z])


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	probe = "--sluice-audit" in args
	trial = "rock" if "--cellar" not in args else "cellar"
	if probe:
		if socket.connect_to_host("127.0.0.1",42910) != OK:
			get_tree().quit(2)
			return
		var until := Time.get_ticks_msec()+10000
		while socket.get_status() != StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
			socket.poll()
			if Time.get_ticks_msec()>until:
				get_tree().quit(2)
				return
			OS.delay_msec(1)
		trial = ["rock","cellar"][socket.get_u8()]
		film = socket.get_u8()==1
	checkpoint = "user://sluice-%d.bin" % OS.get_process_id()
	report = {"trial":trial,"platform":OS.get_name(),"godot":Engine.get_version_info().string,
		"revision":VoxelEngine.get_version_git_hash(),"solver":get_world_3d().direct_space_state.get_class(),
		"strikes":[],"rays":[],"track":[],"errors":[]}
	add_child(camera)
	add_child(sky)
	sky.setup(true)
	add_child(pool)
	pool.lifetime = 0
	pool.threaded = false
	pool.structural_bias = .02 if trial == "cellar" else 0.
	pool.substrates[trial] = 1 if trial == "rock" else 6
	pool.failed.connect(_error)
	var ok := await _rock() if trial == "rock" else _cellar()
	if not ok:
		_error("Could not start " + trial)
		get_tree().quit(2)
		return
	report.initial = actor.solid_count()
	await get_tree().process_frame
	var clock := Engine.get_physics_frames()
	for step in FRAMES:
		tick = step
		if Engine.get_physics_frames() != clock+step:
			_error("Clock drift")
			break
		if terrain:
			_dig()
		else:
			_flood()
		if not report.errors.is_empty():
			break
		if film and tick%2 == 0:
			await RenderingServer.frame_post_draw
			_send(tick,get_viewport().get_texture().get_image().save_jpg_to_buffer(.9))
		await get_tree().process_frame
	report.final = _ledger()
	if not restored or report.final.total != report.initial:
		_error("Missing restore or material imbalance")
	if probe:
		_send(-1,JSON.stringify(report).to_utf8_buffer())
		await get_tree().process_frame
	print("SLUICE ",trial," ",report.get("anchors",[])," ",report.rays," ",report.track.back()," ",report.get("bed_equal")," ",report.get("body_ray")," ",report.errors)
	get_tree().quit(int(not report.errors.is_empty()))


func _cellar() -> bool:
	# Shards collide with the room and cargo. Ignore the pane and sibling hulls
	# whose convex approximations overlap along a fresh radial fracture.
	pool.collision_mask = 1
	sky.water.visible = false
	camera.position = Vector3(2.4,3.55,11.8)
	camera.fov = 30.
	camera.look_at(Vector3(0,1.93,0))
	var field := VoxelGeneratorFjord.new()
	field.seed = 731
	castle.position = Vector3(57,-28,25)
	add_child(castle)
	castle.setup(field)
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
	return gate.setup(AREAS,0.,[START,0]) and _attach({})


func _break_window() -> void:
	if tick == 16:
		report.weak = actor.collide(HIGH,Vector3.FORWARD,1.,3.,.5)
	if tick == 44 or tick == 100:
		var high := tick == 44
		var point := HIGH if high else LOW
		var radius := .45 if high else .98
		if not actor.collide(point+Vector3.FORWARD*.09,Vector3.BACK,145.,25.,radius,12) or not _drain():
			_error("Failed to fracture pane")
			return
		report.strikes.append(_ledger())
	if tick in [30,85,155,248]:
		report.rays.append([tick,_ray(HIGH),_ray(LOW)])


func _flood() -> void:
	camera.position.x = lerpf(2.4,-1.55,smoothstep(0.,345.,float(tick)))
	camera.look_at(Vector3(0,1.93,0))
	_break_window()
	if tick == 206:
		if not _save() or not _reload():
			_error("Pane save failed")
	var flow := gate.advance(actor,1./60.)
	if restored and flow != flow_reference[tick-206]:
		_error("Reload changed water transfer")
	gate.float_box(cargo,CRATE,9.8)
	var levels := gate.levels()
	_show_water(levels,flow)
	var amounts := gate.volumes()
	var area := 0.
	for row in gate.openings():
		area += row.y*row.z
	report.track.append([amounts[0],amounts[1],flow,cargo.position.y,area])
	if tick == FRAMES-1:
		report.checked_steps = flow_reference.size()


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


func _show_water(levels: Vector2, flow: int) -> void:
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
