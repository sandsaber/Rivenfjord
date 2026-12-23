extends "res://tools/gallery.gd"
## Local compute probe. The runner compiles the shader in a disposable copy.
const BYTECODE := ""
const SIDES := [32,64,128]
const SAMPLES := 12
const PASSES := 9
const FRAMES := 120
var rd: RenderingDevice
var shader: RID
var pipeline: RID
var buffers: Array[RID] = []
var bindings: Array[RID] = []
var eye: Camera3D


func _device() -> bool:
	if not RenderingServer.get_rendering_device() or BYTECODE.is_empty():
		return false
	if RenderingServer.get_video_adapter_type() == RenderingDevice.DEVICE_TYPE_CPU:
		return false
	var start := Time.get_ticks_usec()
	rd = RenderingServer.create_local_rendering_device()
	if not rd:
		return false
	var created := Time.get_ticks_usec()
	var code := RDShaderSPIRV.new()
	code.bytecode_compute = Marshalls.base64_to_raw(BYTECODE)
	shader = rd.shader_create_from_spirv(code)
	if not shader.is_valid():
		return false
	pipeline = rd.compute_pipeline_create(shader)
	report.device_us = created-start
	report.pipeline_us = Time.get_ticks_usec()-created
	return pipeline.is_valid() and rd.compute_pipeline_is_valid(pipeline)


func _free_buffers() -> void:
	for rid in bindings:
		rd.free_rid(rid)
	for rid in buffers:
		rd.free_rid(rid)
	bindings.clear()
	buffers.clear()


func _allocate(bytes: int) -> bool:
	for i in 2:
		var buffer := rd.storage_buffer_create(bytes)
		if not buffer.is_valid():
			return false
		buffers.append(buffer)
	for i in 2:
		var uniforms: Array[RDUniform] = []
		for j in 2:
			var u := RDUniform.new()
			u.uniform_type = RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
			u.binding = j
			u.add_id(buffers[i^j])
			uniforms.append(u)
		var pair := rd.uniform_set_create(uniforms,shader,0)
		if not pair.is_valid():
			return false
		bindings.append(pair)
	return true


func _dispatch(side: int, copy: bool, passes: int) -> Array:
	var params := PackedInt32Array([side,0 if copy else 1,0,0]).to_byte_array()
	var groups := (side*side*side+63)/64
	var start := Time.get_ticks_usec()
	var list := rd.compute_list_begin()
	rd.compute_list_bind_compute_pipeline(list,pipeline)
	rd.compute_list_set_push_constant(list,params,16)
	for i in passes:
		if i:
			rd.compute_list_add_barrier(list)
		rd.compute_list_bind_uniform_set(list,bindings[i%2 if copy else 0],0)
		rd.compute_list_dispatch(list,groups,1,1)
	rd.compute_list_end()
	rd.submit()
	var submitted := Time.get_ticks_usec()
	rd.sync()
	var finished := Time.get_ticks_usec()
	return [submitted-start,finished-submitted]


func _sample(field: PackedInt32Array, row: Dictionary, index: int) -> PackedInt32Array:
	var side: int = row.side
	# Alternate an isolated boundary sample so stale results cannot match.
	field[0] = 0 if index%2 == 0 else -1
	var start := Time.get_ticks_usec()
	var reference := RivenVolume.cube_face_masks(field,side)
	var cpu := Time.get_ticks_usec()-start
	if reference.size()!=field.size():
		return PackedInt32Array()
	start = Time.get_ticks_usec()
	var packed := field.to_byte_array()
	var encoded := Time.get_ticks_usec()
	if rd.buffer_update(buffers[0],0,packed.size(),packed)!=OK:
		return PackedInt32Array()
	var updated := Time.get_ticks_usec()
	var full := _dispatch(side,false,1)
	var synced := Time.get_ticks_usec()
	var bytes := rd.buffer_get_data(buffers[1])
	var read := Time.get_ticks_usec()
	var result := bytes.to_int32_array()
	var finished := Time.get_ticks_usec()
	if result != reference:
		return PackedInt32Array()
	row.checks += 1
	if film:
		return result
	# An odd number of dependent copies leaves the source in buffer 1.
	# Each verification read below is outside the measured interval.
	var copy := _dispatch(side,true,PASSES)
	if rd.buffer_get_data(buffers[1]) != packed:
		return PackedInt32Array()
	row.checks += 1
	var resident := _dispatch(side,false,1)
	if rd.buffer_get_data(buffers[1]).to_int32_array()!=reference:
		return PackedInt32Array()
	row.checks += 1
	# Reuse both buffers and submit nine identical surface passes together.
	# Barriers keep the writes ordered. Only the last result is read.
	var batch := _dispatch(side,false,PASSES)
	if rd.buffer_get_data(buffers[1]).to_int32_array()!=reference:
		return PackedInt32Array()
	row.checks += 1
	var metrics := {"cpu":cpu,"pack":encoded-start,"update":updated-encoded,
		"submit":full[0],"wait":full[1],"read":read-synced,"unpack":finished-read,
		"total":finished-start,"resident_submit":resident[0],"resident_wait":resident[1],
		"copy_submit":copy[0],"copy_wait":copy[1],
		"batch_submit":batch[0],"batch_wait":batch[1]}
	if index == 0:
		row.warmup = metrics
	else:
		row.samples.append(metrics)
	return result


func _case(k: int) -> bool:
	var n: int = SIDES[k]
	var field := _fortress(n)
	var start := Time.get_ticks_usec()
	if not _allocate(field.size()*4):
		return false
	var row := {"side":n,"alloc":Time.get_ticks_usec()-start,"samples":[],"checks":0}
	var masks := PackedInt32Array()
	for i in (1 if film else SAMPLES+1):
		masks = _sample(field,row,i)
		if masks.is_empty():
			return false
	_free_buffers()
	var hash := HashingContext.new()
	hash.start(HashingContext.HASH_SHA256)
	hash.update(field.to_byte_array())
	hash.update(masks.to_byte_array())
	row.hash = hash.finish().hex_encode()
	row.solid = field.size()-field.count(0)
	row.visible = masks.size()-masks.count(0)
	report.runs.append(row)
	if film:
		await _show(k,field,masks,row.visible)
	return true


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
	socket.get_u8()
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":"compute","passes":PASSES,"runs":[],"errors":[]}
	if film:
		var sky := Atmosphere.new()
		add_child(sky)
		sky.setup(true)
		eye = Camera3D.new()
		add_child(eye)
	await get_tree().process_frame
	report.hardware = _device()
	if report.hardware:
		for k in SIDES.size():
			if not await _case(k):
				_error("Failed allocation, dispatch or result check at side %d" % SIDES[k])
				break
	else:
		_error("Hardware compute unavailable")
	if rd:
		_free_buffers()
		if pipeline.is_valid():
			rd.free_rid(pipeline)
		if shader.is_valid():
			rd.free_rid(shader)
		rd.free()
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))


# Hollow curtain walls, vaulted gate, a keep and four corner towers.
# All construction and instance generation are outside the timers.
func _fortress(n: int) -> PackedInt32Array:
	var field := PackedInt32Array()
	field.resize(n*n*n)
	var scale := 128/n
	for iz in n:
		var z := (iz+.5)*scale-64.
		var b := absf(z)
		for ix in n:
			var x := (ix+.5)*scale-64.
			var a := absf(x)
			var r := Vector2(a-38,b-38).length()
			var island := maxi(0,roundi(15.-maxf(0.,maxf(a,b)-46.)*.98
					- maxf(0.,Vector2(a,b).length()-62.)*1.6+sin(x*.6)*cos(z*.7)*1.6))
			var start := (iz*n+ix)*n
			var edge := maxf(a,b)
			var keep := maxf(a,absf(z+6.))
			var roof := 92. if z < 0 else 69.
			var arch := z>30 and a<9.
			for iy in n:
				var y := (iy+.5)*scale
				var mat := 0
				if y < island:
					mat = 2 if y>island-3 else 1
				if edge<44 and y>=12. and y<18.:
					mat = 3
				if edge>=35 and edge<42 and y>=16. and y<45.:
					if y<40. or int(minf(a,b)/5.)%2==0:
						mat = 4 if y>37. else 3
					if arch and y<26.+sqrt(81.-a*a):
						mat = 0
				if z>32 and z<45 and a<14 and y>=15 and y<51:
					if not arch or y>=26.+sqrt(81.-a*a):
						mat = 4 if a>11 or y>48 else 3
						if a<2.5 and z>41 and y>37 and y<46:
							mat = 7
				if keep<21 and y>=16 and y<79:
					if keep>=17 or int(y)%18<3:
						mat = 4 if int(y)%18<3 else 3
						if int(y)%18>=6 and int(y)%18<14 and int(minf(a,absf(z+6.))+2)%10<4:
							mat = 8
				if y>=79 and keep<24-(y-79)*.77:
					mat = 5
				if keep<2 and y>=107 and y<124:
					mat = 6
				if absf(z+6.)<2 and x>=0 and x<16 and y>115 and y<123-x*.35:
					mat = 7
				if r<15 and y>7 and y<roof:
					if r>10 or int(y)%16<3:
						mat = 3
						if y>roof-17 and y<roof-8 and minf(absf(a-38),absf(b-38))<2.4:
							mat = 8
				if r<17 and y>=roof-5 and y<roof:
					mat = 4
				if y>=roof and r<18.-(y-roof)*.72:
					mat = 5
				if r<2.5 and y>=roof+22 and y<roof+29:
					mat = 6
				if z>=43 and a<10 and y>9 and y<15:
					mat = 9
				field[start+iy] = mat
	return field


func _show(k: int, field: PackedInt32Array, masks: PackedInt32Array, count: int) -> void:
	var colours := ["000000","536174","549475","d8bd94","ffdfaa","167e85","ffbd38","d64631","443747","a66740"]
	var n: int = SIDES[k]
	var pitch := 11./n
	var material := StandardMaterial3D.new()
	material.vertex_color_use_as_albedo = true
	material.roughness = .83
	var cube := BoxMesh.new()
	cube.size = Vector3.ONE*pitch
	cube.material = material
	var mm := MultiMesh.new()
	mm.transform_format = MultiMesh.TRANSFORM_3D
	mm.use_colors = true
	mm.mesh = cube
	mm.instance_count = count
	var curr := 0
	for i in masks.size():
		if masks[i] == 0:
			continue
		var cell := Vector3((i/n)%n+.5-n*.5,i%n+.5,i/(n*n)+.5-n*.5)
		var tint := Color(colours[field[i]]).darkened(.035*((i*17+(i/n)*13+i/(n*n)*7)%5))
		mm.set_instance_transform(curr,Transform3D(Basis.IDENTITY,cell*pitch))
		mm.set_instance_color(curr,tint.srgb_to_linear())
		curr += 1
	var tower := MultiMeshInstance3D.new()
	tower.multimesh = mm
	add_child(tower)
	eye.fov = 37.
	for frame in FRAMES:
		var t := frame/float(FRAMES)
		var angle := -.70+1.40*(t if k%2==0 else 1.-t)
		eye.position = Vector3(23.5*sin(angle),11.+2.7*sin(PI*t),23.5*cos(angle))
		eye.look_at(Vector3(0,4.15,0))
		if frame%2==0:
			await RenderingServer.frame_post_draw
			_send(k*FRAMES+frame,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		await get_tree().process_frame
	tower.free()
