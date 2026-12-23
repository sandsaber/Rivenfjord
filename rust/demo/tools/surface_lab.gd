extends "res://tools/compute_lab.gd"
## Only the offline audit reads the generated surface. Film and timing
## submit work to the main rendering device and draw the result in place.
const SURFACE_CODE := ""
const Direct = preload("res://tools/direct_surface.gd")
const STEPS_PER_VIEW := 96
var gpu := Direct.new()
var quad := QuadMesh.new()
var multi: RID
var instance: RID
var size := 0
var budget := 0
var loaded := 0
signal completed(value)


func _material() -> void:
	var mat := ShaderMaterial.new()
	mat.shader = Shader.new()
	mat.shader.code = """
shader_type spatial;
uniform vec3 palette[10];
varying vec3 paint;
void vertex() {
	int cell = int(INSTANCE_CUSTOM.x);
	int n = max(1,int(INSTANCE_CUSTOM.w));
	int tone = (cell*17+(cell/n)*13+cell/(n*n)*7)%5;
	paint = palette[clamp(int(INSTANCE_CUSTOM.z),0,9)]*(1.0-0.078*float(tone));
}
void fragment() {
	ALBEDO = paint;
	ROUGHNESS = 0.83;
}
"""
	var colours := PackedVector3Array()
	for hex in ["000000","536174","549475","d8bd94","ffdfaa","167e85","ffbd38","d64631","443747","a66740"]:
		var c := Color(hex).srgb_to_linear()
		colours.append(Vector3(c.r,c.g,c.b))
	mat.set_shader_parameter("palette",colours)
	quad.material = mat


func _on_render(work: Callable) -> Variant:
	RenderingServer.call_on_render_thread(func():
		var result = work.call()
		completed.emit.call_deferred(result))
	return await completed


func _attach(n: int, indirect: bool, capacity: int) -> bool:
	size = n
	budget = capacity
	multi = RenderingServer.multimesh_create()
	RenderingServer.multimesh_allocate_data(multi,capacity,RenderingServer.MULTIMESH_TRANSFORM_3D,false,true,indirect)
	RenderingServer.multimesh_set_mesh(multi,quad.get_rid())
	RenderingServer.multimesh_set_custom_aabb(multi,AABB(Vector3.ZERO,Vector3.ONE*n))
	instance = RenderingServer.instance_create2(multi,get_world_3d().scenario)
	RenderingServer.instance_set_transform(instance,Transform3D(Basis.IDENTITY.scaled(Vector3.ONE*(11./n)),Vector3(-5.5,0,-5.5)))
	RenderingServer.instance_set_visible(instance,false)
	loaded = -1
	if indirect:
		gpu = Direct.new()
		return await _on_render(gpu.open.bind(multi,Marshalls.base64_to_raw(SURFACE_CODE),n,capacity))
	return true


func _release_surface() -> void:
	RenderingServer.instance_set_visible(instance,false)
	await _on_render(func():
		gpu.close()
		return true)
	RenderingServer.free_rid(instance)
	RenderingServer.free_rid(multi)


func _cpu(materials: PackedInt32Array) -> int:
	var packed := RivenVolume.cube_face_instances(materials,size)
	var count := packed.size()/16
	if count <= 0 or count > budget:
		_error("CPU surface outside capacity")
		return 0
	if count != loaded:
		RenderingServer.multimesh_allocate_data(multi,count,RenderingServer.MULTIMESH_TRANSFORM_3D,false,true)
		RenderingServer.multimesh_set_custom_aabb(multi,AABB(Vector3.ZERO,Vector3.ONE*size))
		loaded = count
	RenderingServer.multimesh_set_buffer(multi,packed)
	return count


func _emit(data: PackedByteArray) -> void:
	var ok := gpu.rebuild(data)
	if not ok:
		_error.call_deferred("Failed surface update")


func _camera(t: float) -> void:
	var angle := -.70+1.4*t
	eye.position = Vector3(23.5*sin(angle),11.+2.7*sin(PI*t),23.5*cos(angle))
	eye.look_at(Vector3(0,4.15,0))


func _run() -> void:
	actor.free()
	pool.free()
	castle.free()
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
	trial = ["cpu_first","gpu_first"][socket.get_u8()]
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":trial,"runs":[],"errors":[]}
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	eye = Camera3D.new()
	add_child(eye)
	eye.fov = 37.
	_camera(.2)
	_material()
	await get_tree().process_frame
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(),true)
	for k in SIDES.size():
		await _exercise(k)
		if not report.errors.is_empty():
			break
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))

func _states(n: int) -> Array[PackedInt32Array]:
	var whole := _fortress(n)
	var breached := whole.duplicate()
	var scale := 128/n
	for z in range(n/2,n):
		for x in range(n/2,n):
			var dx := (x+.5)*scale-101.
			var dz := (z+.5)*scale-105.
			for y in range(n/4,n):
				var dy := (y+.5)*scale-61.
				if dx*dx+dy*dy+dz*dz < 27.*27.:
					breached[(z*n+x)*n+y] = 0
	var section := breached.duplicate()
	for z in range(n/2,n):
		for x in range(n/2,n):
			for y in range(n/8,n):
				section[(z*n+x)*n+y] = 0
	return [whole,breached,section]


# Audit only. Neither the timed path nor film reads the command or faces.
func _read_for_check() -> Dictionary:
	var draw := gpu.rd.buffer_get_data(gpu.command).to_int32_array()
	var count := gpu.rd.buffer_get_data(gpu.counter).decode_u32(0)
	var records := PackedFloat32Array()
	if count > 0 and count <= budget:
		records = gpu.rd.buffer_get_data(gpu.instances,0,count*64).to_float32_array()
	return {"count":count,"draw":draw,"records":records}


func _same_faces(reference: PackedFloat32Array, actual: PackedFloat32Array) -> bool:
	if reference.size() != actual.size():
		return false
	# Workgroup order is unspecified. The cell and face pair is unique.
	var by_key := {}
	for i in range(0,reference.size(),16):
		by_key[int(reference[i+12])*6+int(reference[i+13])] = i
	for i in range(0,actual.size(),16):
		var key := int(actual[i+12])*6+int(actual[i+13])
		var pos: int = by_key.get(key,-1)
		if pos < 0:
			return false
		for j in 16:
			if reference[pos+j] != actual[i+j]:
				return false
		by_key.erase(key)
	return by_key.is_empty()


func _check(states: Array[PackedInt32Array], row: Dictionary) -> void:
	for f in states:
		var ref := RivenVolume.cube_face_instances(f,size)
		RenderingServer.call_on_render_thread(_emit.bind(f.to_byte_array()))
		await RenderingServer.frame_post_draw
		var audit: Dictionary = await _on_render(_read_for_check)
		if ref.is_empty() or audit.draw[0]!=6 or audit.draw[1]!=audit.count or not _same_faces(ref,audit.records):
			_error("Surface audit failed at %d with %d faces" % [size,audit.count])
			return
		row.faces.append(audit.count)
	# Checkerboard stress exceeds the same capacity without reallocating.
	var stripes := PackedInt32Array()
	stripes.resize(size*size*size)
	for i in range(0,stripes.size(),2):
		stripes[i] = 1
	RenderingServer.call_on_render_thread(_emit.bind(stripes.to_byte_array()))
	await RenderingServer.frame_post_draw
	var excess: Dictionary = await _on_render(_read_for_check)
	if excess.count <= budget or excess.draw[1]!=0:
		_error("Unbounded draw")
		return
	row.overflow = excess.count
	RenderingServer.call_on_render_thread(_emit.bind(states[0].to_byte_array()))
	await RenderingServer.frame_post_draw
	var restored: Dictionary = await _on_render(_read_for_check)
	if restored.draw[1] != row.faces[0] or not _same_faces(RivenVolume.cube_face_instances(states[0],size),restored.records):
		_error("Stale draw after overflow")


func _film(k: int, indirect: bool, states: Array[PackedInt32Array], row: Dictionary) -> void:
	for frame in STEPS_PER_VIEW:
		var t := frame/float(STEPS_PER_VIEW-1)
		_camera(.12+.86*smoothstep(0.,1.,t))
		if frame in [0,32,62]:
			var which := int(frame>=32)+int(frame>=62)
			var f := states[which]
			if indirect:
				RenderingServer.call_on_render_thread(_emit.bind(f.to_byte_array()))
			else:
				row.faces.append(_cpu(f))
			RenderingServer.instance_set_visible(instance,true)
		if frame%2==0:
			await RenderingServer.frame_post_draw
			_send((2*k+int(indirect))*STEPS_PER_VIEW+frame,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		await get_tree().process_frame


# Render-thread timestamps return a few frames later. Match each one by
# its marker, independently of the visible frame being sampled now.
var intervals := {}
var viewport_intervals := {}


func _collect() -> void:
	var device := gpu.rd
	var start := 0
	var key := ""
	for i in device.get_captured_timestamps_count():
		var marker := device.get_captured_timestamp_name(i)
		if marker.begins_with("surface/"):
			key = marker
			start = device.get_captured_timestamp_gpu_time(i)
		elif marker.begins_with("vp_begin_"):
			start = device.get_captured_timestamp_gpu_time(i)
		elif marker.begins_with("vp_end_") and start>0 and not key.is_empty():
			viewport_intervals[key] = device.get_captured_timestamp_gpu_time(i)-start
			start = 0
		elif marker == "surface_end" and start>0:
			var delta := device.get_captured_timestamp_gpu_time(i)-start
			if delta>0:
				intervals[key] = delta
			start = 0


func _timed_emit(data: PackedByteArray, key: String) -> void:
	_collect()
	gpu.rd.capture_timestamp(key)
	_emit(data)
	gpu.rd.capture_timestamp("surface_end")


func _sample_mode(mode: String, block: int, f: PackedInt32Array, row: Dictionary) -> void:
	var view := get_viewport().get_viewport_rid()
	var previous := Time.get_ticks_usec()
	for i in range(-8,12):
		var key := "surface/%d/%s/%d/%d" % [size,mode,block,i]
		var start := Time.get_ticks_usec()
		if mode=="cpu":
			_cpu(f)
		else:
			var data := f.to_byte_array() if mode=="upload" else PackedByteArray()
			RenderingServer.call_on_render_thread(_timed_emit.bind(data,key))
		var submit := Time.get_ticks_usec()-start
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		if i>=0:
			row.samples.append({"mode":mode,"block":block,"sample":i,"key":key,
				"host_us":submit,"frame_us":now-previous,
				"draw_ms":RenderingServer.viewport_get_measured_render_time_gpu(view)})
		previous = now
		await get_tree().process_frame


func _exercise(k: int) -> void:
	var n: int = SIDES[k]
	var states := _states(n)
	var capacity := 24*n*n
	var row := {"side":n,"capacity":capacity,"faces":[],"samples":[]}
	report.runs.append(row)
	_camera(.25)
	for indirect in ([true,false] if trial=="gpu_first" else [false,true]):
		if not await _attach(n,indirect,capacity):
			_error("Indirect surface unavailable")
			await _release_surface()
			return
		if film:
			await _film(k,indirect,states,row)
		elif indirect:
			RenderingServer.call_on_render_thread(_emit.bind(states[0].to_byte_array()))
			RenderingServer.instance_set_visible(instance,true)
			for block in 2:
				for mode in (["upload","resident"] if block==0 else ["resident","upload"]):
					await _sample_mode(mode,block,states[0],row)
			for i in 10:
				RenderingServer.call_on_render_thread(_collect)
				await get_tree().process_frame
			var times: Array = await _on_render(func():
				return [intervals.duplicate(),viewport_intervals.duplicate()])
			for sample in row.samples:
				if sample.mode != "cpu":
					sample.gpu_ns = times[0].get(sample.key,0)
					sample.viewport_ns = times[1].get(sample.key,0)
					sample.erase("key")
			await _check(states,row)
		else:
			_cpu(states[0])
			RenderingServer.instance_set_visible(instance,true)
			for block in 2:
				await _sample_mode("cpu",block,states[0],row)
			for sample in row.samples:
				if sample.mode == "cpu":
					sample.erase("key")
		await _release_surface()
