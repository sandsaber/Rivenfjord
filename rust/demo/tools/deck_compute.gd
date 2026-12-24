extends RefCounted
## Blocking compute for exact current-tick consumers. The runner compiles
## the shader into its private copy. A skipped dispatch is a failed trial.
const BYTECODE := ""
const MAX_WORDS := 8192*64
var rd: RenderingDevice
var shader: RID
var pipeline: RID
var buffers: Array[RID] = []
var bindings: RID
var ticket := 0
var metrics: Array = []
var collecting := false
var packets := [[],[],[]]
var answers := [[],[],[]]


func reset() -> void:
	metrics = []
	for i in 3:
		var counters := PackedInt64Array()
		counters.resize(8)
		metrics.append(counters)


func setup() -> bool:
	reset()
	if BYTECODE.is_empty() or not RenderingServer.get_rendering_device() \
			or RenderingServer.get_video_adapter_type()==RenderingDevice.DEVICE_TYPE_CPU:
		return false
	rd = RenderingServer.create_local_rendering_device()
	if not rd:
		return false
	var code := RDShaderSPIRV.new()
	code.bytecode_compute = Marshalls.base64_to_raw(BYTECODE)
	shader = rd.shader_create_from_spirv(code)
	if not shader.is_valid():
		return false
	pipeline = rd.compute_pipeline_create(shader)
	if not pipeline.is_valid() or not rd.compute_pipeline_is_valid(pipeline):
		return false
	var uniforms: Array[RDUniform] = []
	for i in 2:
		var buffer := rd.storage_buffer_create(4*(MAX_WORDS if i==0 else 32769))
		if not buffer.is_valid():
			return false
		buffers.append(buffer)
		var u := RDUniform.new()
		u.uniform_type = RenderingDevice.UNIFORM_TYPE_STORAGE_BUFFER
		u.binding = i
		u.add_id(buffer)
		uniforms.append(u)
	bindings = rd.uniform_set_create(uniforms,shader,0)
	return bindings.is_valid()


func close() -> void:
	if rd:
		if bindings.is_valid():
			rd.free_rid(bindings)
		for rid in buffers:
			rd.free_rid(rid)
		for rid in [pipeline,shader]:
			if rid.is_valid():
				rd.free_rid(rid)
		rd.free()
		rd = null


func compute(kind: int, words: PackedInt32Array, count: int) -> PackedInt32Array:
	var start := Time.get_ticks_usec()
	if not rd or count<=0 or count>32768 or words.size()>MAX_WORDS:
		return PackedInt32Array()
	ticket += 1
	var params := PackedInt32Array([kind,count,ticket,0]).to_byte_array()
	var input := words.to_byte_array()
	var packed := Time.get_ticks_usec()
	if rd.buffer_update(buffers[0],0,input.size(),input)!=OK:
		return PackedInt32Array()
	var uploaded := Time.get_ticks_usec()
	var list := rd.compute_list_begin()
	rd.compute_list_bind_compute_pipeline(list,pipeline)
	rd.compute_list_bind_uniform_set(list,bindings,0)
	rd.compute_list_set_push_constant(list,params,16)
	rd.compute_list_dispatch(list,(count+63)/64,1,1)
	rd.compute_list_end()
	rd.submit()
	var submitted := Time.get_ticks_usec()
	rd.sync()
	var ready := Time.get_ticks_usec()
	var bytes := rd.buffer_get_data(buffers[1],0,4*(count+1))
	var read := Time.get_ticks_usec()
	if bytes.size()!=4*(count+1) or bytes.decode_s32(0)!=ticket:
		return PackedInt32Array()
	var output := bytes.to_int32_array().slice(1)
	var end := Time.get_ticks_usec()
	var m: PackedInt64Array = metrics[kind]
	m[0] += 1
	m[1] += packed-start
	m[2] += uploaded-packed
	m[3] += submitted-uploaded
	m[4] += ready-submitted
	m[5] += read-ready
	m[6] += end-read
	m[7] += end-start
	if collecting and kind!=0 and packets[kind].size()<64 and words.size()>0:
		packets[kind].append(words)
		answers[kind].append(output)
	return output


func batch(kind: int, count: int) -> Array:
	if packets[kind].size()<count:
		return []
	var expected := PackedInt32Array()
	var input := PackedInt32Array()
	for i in count:
		input.append_array(packets[kind][i])
		expected.append_array(answers[kind][i])
	reset()
	for i in 5:
		if compute(kind,input,expected.size())!=expected:
			return []
	return Array(metrics[kind])
