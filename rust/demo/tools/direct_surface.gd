extends RefCounted
## Owned by the render thread. Borrow the MultiMesh buffers and the
## engine's RenderingDevice. Never submit or synchronize that device.
var rd: RenderingDevice
var shader: RID
var pipeline: RID
var field: RID
var counter: RID
var bindings: RID
var instances: RID
var command: RID
var side: int
var capacity: int


func open(multimesh: RID, bytecode: PackedByteArray, n: int, limit: int) -> bool:
	rd = RenderingServer.get_rendering_device()
	if not rd or n < 1 or n > 128 or limit <= 0 or bytecode.is_empty():
		return false
	side = n
	capacity = limit
	instances = RenderingServer.multimesh_get_buffer_rd_rid(multimesh)
	command = RenderingServer.multimesh_get_command_buffer_rd_rid(multimesh)
	if not instances.is_valid() or not command.is_valid():
		return false
	var code := RDShaderSPIRV.new()
	code.bytecode_compute = bytecode
	shader = rd.shader_create_from_spirv(code)
	if not shader.is_valid():
		return false
	pipeline = rd.compute_pipeline_create(shader)
	field = rd.storage_buffer_create(n*n*n*4)
	counter = rd.storage_buffer_create(4)
	if not pipeline.is_valid() or not field.is_valid() or not counter.is_valid():
		return false
	var uniforms: Array[RDUniform] = []
	for buffer in [field, instances, command, counter]:
		var binding := RDUniform.new()
		binding.uniform_type = RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
		binding.binding = uniforms.size()
		binding.add_id(buffer)
		uniforms.append(binding)
	bindings = rd.uniform_set_create(uniforms,shader,0)
	return bindings.is_valid() and rd.uniform_set_is_valid(bindings)


func rebuild(data: PackedByteArray) -> bool:
	if not data.is_empty():
		if data.size() != side*side*side*4 or rd.buffer_update(field,0,data.size(),data)!=OK:
			return false
	var list := rd.compute_list_begin()
	rd.compute_list_bind_compute_pipeline(list,pipeline)
	rd.compute_list_bind_uniform_set(list,bindings,0)
	# Reset, compact, then publish the complete draw or zero on overflow.
	for phase in 3:
		if phase:
			rd.compute_list_add_barrier(list)
		var args := PackedInt32Array([side,capacity,phase,0]).to_byte_array()
		rd.compute_list_set_push_constant(list,args,16)
		rd.compute_list_dispatch(list,(side*side*side+63)/64 if phase==1 else 1,1,1)
	rd.compute_list_end()
	return true


func close() -> void:
	if rd:
		for rid in [bindings,counter,field,pipeline,shader]:
			if rid.is_valid():
				rd.free_rid(rid)
	rd = null
