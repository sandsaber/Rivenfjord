extends "res://tools/gallery.gd"
## Disposable, local debris. No game state, replication or Jolt handles.
const Solver = preload("res://tools/debris_gpu.gd")
const Art = preload("res://tools/town_art.gd")
const STEPS_PER_RUN := 180
const SCALE := [[64,8,4,true],[32,16,4,true],[16,32,4,true]]
const EXTRA := [[32,16,4,false],[8,16,4,true],[4,16,4,true]]
const SURGE := [[16,32,16,true]]
const BUDGET := [[64,8,16,true],[32,16,16,true]]
var eye := Camera3D.new()
var shard: ArrayMesh
var solver: Solver
var metrics_per_tick := 8
var batch: RID
var visual: RID
signal drained(value)


func _render(work: Callable) -> Variant:
	RenderingServer.call_on_render_thread(func():
		var result = work.call()
		drained.emit.call_deferred(result))
	return await drained


func _model(mesh: ArrayMesh, at: Vector3) -> void:
	var model := MeshInstance3D.new()
	model.mesh = mesh
	var finish := StandardMaterial3D.new()
	finish.vertex_color_use_as_albedo = true
	finish.vertex_color_is_srgb = true
	finish.roughness = .86
	model.material_override = finish
	model.position = at
	add_child(model)


func _prism() -> ArrayMesh:
	# The Voronoi bisectors between the four sites are the diagonals
	# of a square. Rotate this cell in quarter turns to tile the square.
	var art := Art.new()
	var a := Vector3(-1,-.5,-1./3.)
	var b := Vector3(1,-.5,-1./3.)
	var c := Vector3(0,-.5,2./3.)
	var up := Vector3.UP
	art._triangle(a,b,c,Color.WHITE)
	art._triangle(a+up,c+up,b+up,Color.WHITE)
	for edge in [[b,a],[c,b],[a,c]]:
		var v: Vector3 = edge[0]
		var w: Vector3 = edge[1]
		art._face(v,w,w+up,v+up,Color.WHITE)
	var mesh := art.finish()
	var finish := ShaderMaterial.new()
	finish.shader = Shader.new()
	finish.shader.code = """
shader_type spatial;
varying vec3 mineral;
void vertex() {
	float t = INSTANCE_CUSTOM.x;
	vec3 limestone = vec3(0.94,0.65,0.34);
	vec3 ore = vec3(0.47,0.12,0.055);
	vec3 copper = vec3(0.045,0.39,0.40);
	mineral = (mod(INSTANCE_CUSTOM.y, 3.0)==1.0 ? copper :
		(mod(INSTANCE_CUSTOM.y, 3.0)==2.0 ? ore : limestone)) * (0.50+0.65*t);
}
void fragment() {
	ALBEDO = mineral;
	ROUGHNESS = 0.81;
}
"""
	mesh.surface_set_material(0,finish)
	return mesh


func _harbour_scene() -> void:
	actor.free()
	castle.free()
	pool.free()
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	sky.water.position.y = -1.2
	var paving := Art.new()
	paving.box(Vector3(0,-.68,0),Vector3(11.25,1.22,8.25),Color("40485b"))
	for x in 22:
		for z in 16:
			var tone := Color("637382").lightened(.025*((x*11+z*13)%5))
			paving.box(Vector3(x*.5-5.25,-.045,z*.5-3.75),Vector3(.496,.09,.496),tone)
	for k in [-1,1]:
		for z in [-3.94,3.94]:
			paving.box(Vector3(0,.015,z),Vector3(11,.06,.12),Color("e1b45e"))
		paving.box(Vector3(k*5.44,.015,0),Vector3(.12,.06,8),Color("e1b45e"))
		for j in 3:
			var p := Vector3(5.62*k,0,j*3.65-3.65)
			paving.box(p,Vector3(.27,1.35,.27),Art.OAK)
			paving.box(p+Vector3.UP*.48,Vector3(.31,.16,.31),Art.GOLD)
	_model(paving.finish(),Vector3.ZERO)
	for row in 2:
		var bank := Art.new()
		bank.box(Vector3(0,-.97,0),Vector3(65,1.6,8),Color("797985"))
		_model(bank.finish(),Vector3(0,row*2.,-13.-row*9.))
		for x in 9:
			_model(Art.new().house((x+row*7)%12,true),Vector3((x-4)*7.+row*3.,row*2.-.18,-13.-row*9.))
	add_child(eye)
	eye.fov = 43
	shard = _prism()


func _camera(t: float) -> void:
	var zoom := smoothstep(.0,.63,t)
	var theta := -.27+.96*t
	var distance := 4.65+zoom*2.35
	if trial in ["surge","budget"]:
		distance += 1.65
	eye.position = Vector3(sin(theta)*distance,1.72+zoom*4.65+(2.0 if trial in ["surge","budget"] else 0.),cos(theta)*distance)
	eye.look_at(Vector3(0,.68+.76*sin(PI*t),0))


func _open(mm: int, width: int, sites: int, steps: int, collide: bool) -> bool:
	solver = Solver.new()
	solver.metrics = metrics_per_tick
	batch = RenderingServer.multimesh_create()
	RenderingServer.multimesh_allocate_data(batch,2*width*width*width*sites,
		RenderingServer.MULTIMESH_TRANSFORM_3D,false,true,false)
	RenderingServer.multimesh_set_mesh(batch,shard.get_rid())
	RenderingServer.multimesh_set_custom_aabb(batch,AABB(Vector3(-6,-1,-5),Vector3(12,10,10)))
	visual = RenderingServer.instance_create2(batch,get_world_3d().scenario)
	RenderingServer.instance_set_visible(visual,false)
	return await _render(solver.open.bind(batch,mm,width,sites,steps,collide))


func _close() -> void:
	RenderingServer.instance_set_visible(visual,false)
	await _render(func():
		solver.close()
		return true)
	RenderingServer.free_rid(visual)
	RenderingServer.free_rid(batch)


func _oracle() -> void:
	if not await _open(32,2,4,1,true):
		_error("Debris compute unavailable")
	else:
		var input := PackedFloat32Array()
		for i in 64:
			var x := -.012 if i%2==0 else .012
			var speed := 1. if i%2==0 else -1.
			if i>=32:
				speed *= -1.
			input.append_array(PackedFloat32Array([x,1.,(i/2-16)*.125,0.,speed,0.,0.,0.]))
		print("DEBRIS oracle dispatch")
		RenderingServer.call_on_render_thread(solver.reference_step.bind(input.to_byte_array()))
		await RenderingServer.frame_post_draw
		report.oracle = await _render(solver.reference_results)
		print("DEBRIS oracle ",report.oracle.ticks)
		if report.oracle.ticks != [64,32,16,0,0,0,0,64]:
			_error("Failed contact preflight")
	await _close()


# Instance counters alone do not prove that the draw produced any pixels.
# Sample the centre of the quay at the end of each run, outside the timer.
func _coverage() -> int:
	var with_shards := get_viewport().get_texture().get_image()
	RenderingServer.instance_set_visible(visual,false)
	await get_tree().process_frame
	await RenderingServer.frame_post_draw
	var empty := get_viewport().get_texture().get_image()
	var changed := 0
	for j in 64:
		for i in 128:
			var x := with_shards.get_width()*(i+32)/192
			var y := with_shards.get_height()*(j+16)/96
			var difference := with_shards.get_pixel(x,y)-empty.get_pixel(x,y)
			if absf(difference.r)+absf(difference.g)+absf(difference.b)>.24:
				changed += 1
	return changed


func _burst(spec: Array, index: int, steps: int) -> void:
	print("DEBRIS trial ",spec)
	if not await _open(spec[0],spec[1],spec[2],steps,spec[3]):
		_error("Cannot allocate debris buffers")
		await _close()
		return
	_camera(0.)
	RenderingServer.call_on_render_thread(solver.reset)
	RenderingServer.instance_set_visible(visual,true)
	# Exercise the exact pipeline before resetting to the same launch.
	for j in 8:
		RenderingServer.call_on_render_thread(solver.advance.bind(j))
		await RenderingServer.frame_post_draw
		await get_tree().process_frame
	RenderingServer.call_on_render_thread(solver.reset)
	await RenderingServer.frame_post_draw
	var previous := Time.get_ticks_usec()
	var intervals := []
	var triangles := []
	for i in steps:
		await get_tree().process_frame
		_camera(float(i)/steps)
		RenderingServer.call_on_render_thread(solver.advance.bind(i))
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		intervals.append(now-previous)
		triangles.append(get_viewport().get_render_info(Viewport.RENDER_INFO_TYPE_VISIBLE,Viewport.RENDER_INFO_PRIMITIVES_IN_FRAME))
		previous = now
		if film and i%2==0:
			_send(index*steps+i,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	var result: Dictionary = await _render(solver.results)
	result.changed_pixels = await _coverage()
	print("DEBRIS coverage ",result.changed_pixels)
	result.spec = spec
	result.triangles = triangles
	result.frames_us = [] if film else intervals
	result.count = solver.count
	report.runs.append(result)
	await _close()


func _run() -> void:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return
	var until := Time.get_ticks_msec()+10000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until:
			get_tree().quit(2)
			return
		OS.delay_msec(1)
	var scenarios := {"scale":SCALE,"detail":EXTRA,"surge":SURGE,"budget":BUDGET}
	var index := socket.get_u8()
	if index >= scenarios.size():
		get_tree().quit(2)
		return
	trial = scenarios.keys()[index]
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":trial,"runs":[],"errors":[]}
	_harbour_scene()
	_camera(0.)
	await get_tree().process_frame
	await _oracle()
	var cases: Array = scenarios[trial]
	for i in cases.size():
		if not report.errors.is_empty():
			break
		await _burst(cases[i],i,STEPS_PER_RUN)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
