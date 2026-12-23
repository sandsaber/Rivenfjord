extends RefCounted
## Render-thread owner. The renderer owns the borrowed MultiMesh instance buffer.
const BYTECODE := ""
const GROUP := 64
var metrics := 8
var grid := 128
var rd: RenderingDevice
var shader: RID
var pipeline: RID
var bindings: Array[RID] = []
var buffers: Array[RID] = []
var output: RID
var count := 0
var pitch := 0
var side := 0
var sites := 0
var steps := 0
var contacts := true
var contact_mode := 1


func open(multimesh: RID, mm: int, width: int, towers: int, ticks: int, collide: bool) -> bool:
	rd = RenderingServer.get_rendering_device()
	if not rd or BYTECODE.is_empty() or RenderingServer.get_video_adapter_type()==RenderingDevice.DEVICE_TYPE_CPU:
		return false
	pitch = mm
	side = width
	sites = towers
	steps = ticks
	count = 2*width*width*width*towers
	contacts = collide
	grid = 512 if count>262144 else (256 if count>32768 else 128)
	output = RenderingServer.multimesh_get_buffer_rd_rid(multimesh)
	if not output.is_valid():
		return false
	var code := RDShaderSPIRV.new()
	code.bytecode_compute = Marshalls.base64_to_raw(BYTECODE)
	shader = rd.shader_create_from_spirv(code)
	if not shader.is_valid():
		return false
	pipeline = rd.compute_pipeline_create(shader)
	if not pipeline.is_valid():
		return false
	for length in [32*count,32*count,4*grid*16*grid,4*count,4*metrics*steps]:
		var buffer := rd.storage_buffer_create(length)
		if not buffer.is_valid():
			return false
		buffers.append(buffer)
	for slot in 2:
		var uniforms: Array[RDUniform] = []
		for buffer in [buffers[slot],buffers[1-slot],buffers[2],buffers[3],output,buffers[4]]:
			var binding := RDUniform.new()
			binding.uniform_type = RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
			binding.binding = uniforms.size()
			binding.add_id(buffer)
			uniforms.append(binding)
		var group := rd.uniform_set_create(uniforms,shader,0)
		if not group.is_valid() or not rd.uniform_set_is_valid(group):
			return false
		bindings.append(group)
	return true


func reset() -> void:
	rd.buffer_clear(buffers[4],0,steps*metrics*4)
	var list := _begin(1)
	_dispatch(list,0,0,count)
	rd.compute_list_end()


func _begin(slot: int) -> int:
	var list := rd.compute_list_begin()
	rd.compute_list_bind_compute_pipeline(list,pipeline)
	rd.compute_list_bind_uniform_set(list,bindings[slot],0)
	return list


func _dispatch(list: int, phase: int, step: int, n: int) -> void:
	var args := PackedInt32Array([count,phase,step,contact_mode if contacts else 0,pitch,side,sites,grid-1]).to_byte_array()
	rd.compute_list_set_push_constant(list,args,32)
	rd.compute_list_dispatch(list,(n+GROUP-1)/GROUP,1,1)


func advance(step: int) -> void:
	if contacts:
		rd.buffer_clear(buffers[2],0,4*grid*16*grid)
	var list := _begin(step&1)
	if contacts:
		_dispatch(list,1,step,count)
		rd.compute_list_add_barrier(list)
	_dispatch(list,2,step,count)
	rd.compute_list_end()


func advance_batch(first: int, amount: int) -> void:
	# Keep every substep in the same list. A transfer clear between
	# independent lists cannot express all the read-after-write edges.
	var list := _begin(first&1)
	for step in range(first, first+amount):
		if step!=first:
			rd.compute_list_add_barrier(list)
			rd.compute_list_bind_uniform_set(list,bindings[step&1],0)
		_dispatch(list,3,step,grid*16*grid)
		rd.compute_list_add_barrier(list)
		_dispatch(list,1,step,count)
		rd.compute_list_add_barrier(list)
		_dispatch(list,2,step,count)
	rd.compute_list_end()


func results() -> Dictionary:
	# Drain only after the timed interval. Sample one state and its draw transform.
	var fragment := rd.buffer_get_data(buffers[steps&1],0,32).to_float32_array()
	var draw := rd.buffer_get_data(output,0,64).to_float32_array()
	return {"ticks":Array(rd.buffer_get_data(buffers[4]).to_int32_array()),
		"state":Array(fragment),"draw":Array(draw)}


func reference_step(input: PackedByteArray) -> void:
	# Untimed one-step oracle, including a pair straddling a bin boundary.
	rd.buffer_clear(buffers[4],0,steps*metrics*4)
	if input.size()!=count*32 or rd.buffer_update(buffers[0],0,input.size(),input)!=OK:
		push_error("Reference upload failed")
		return
	advance(0)


func reference_results() -> Dictionary:
	return {"state":Array(rd.buffer_get_data(buffers[1]).to_float32_array()),
		"draw":Array(rd.buffer_get_data(output).to_float32_array()),
		"ticks":Array(rd.buffer_get_data(buffers[4],0,32).to_int32_array())}


func close() -> void:
	if rd:
		for rid in bindings+buffers+[pipeline,shader]:
			if rid.is_valid():
				rd.free_rid(rid)
	rd = null
