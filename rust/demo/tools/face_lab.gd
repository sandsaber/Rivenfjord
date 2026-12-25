extends "res://tools/grouping_lab.gd"
## F, P and H all use independent change tracking and the same GPU owner.
const PATHS := ["full","partial","adaptive"]
var batch: MultiMesh
var visible_faces := 0
var measured_writes := 0
var measured_bytes := 0
var upload_us := 0
var failed_write := false
signal finished(value: Variant)


func _write(target: MultiMesh, offsets: PackedInt32Array, data: Array) -> void:
	var start := Time.get_ticks_usec()
	var rd := RenderingServer.get_rendering_device()
	var buffer := RenderingServer.multimesh_get_buffer_rd_rid(target.get_rid())
	if not rd or not buffer.is_valid():
		failed_write = true
		return
	for i in data.size():
		var bytes: PackedByteArray = data[i]
		if rd.buffer_update(buffer,offsets[i]*64,bytes.size(),bytes)!=OK:
			failed_write = true
			return
		measured_bytes += bytes.size()
		measured_writes += 1
	upload_us += Time.get_ticks_usec()-start


func _barrier(readback: bool) -> void:
	var records := PackedFloat32Array()
	if readback and visible_faces>0:
		var rd := RenderingServer.get_rendering_device()
		var buffer := RenderingServer.multimesh_get_buffer_rd_rid(batch.get_rid())
		if rd and buffer.is_valid():
			records = rd.buffer_get_data(buffer,0,visible_faces*64).to_float32_array()
	finished.emit.call_deferred([records,measured_bytes,measured_writes,upload_us,failed_write])
	measured_bytes = 0
	measured_writes = 0
	upload_us = 0
	failed_write = false


func _drain(readback: bool) -> Array:
	RenderingServer.call_on_render_thread(_barrier.bind(readback))
	return await finished


func _publish(stage: Stage, world: RivenEditJournal, tick: int, path: int) -> Array:
	var begin := Time.get_ticks_usec()
	var capacity := batch.instance_count if batch else 0
	var patch: Dictionary
	if path==0:
		var all := world.coupled_instances()
		var count := all.size()/16
		patch = {"count":count,"offsets":PackedInt32Array([0]) if count else PackedInt32Array(),
			"blocks":[all] if count else [],"generated":count,"relocated":0,"changed":count,
			"runs":int(count>0),"rebuilt":true,"fallback":false,"cache_bytes":0,"build_ns":-1}
	else:
		patch = world.coupled_face_update(tick,capacity,path==2)
		if patch.is_empty():
			report.failed = true
			return []
	var built := Time.get_ticks_usec()
	visible_faces = patch.count
	var growth := visible_faces>capacity
	if growth or not batch:
		if visible_faces>0 and (patch.blocks.size()!=1 or patch.offsets[0]!=0 or patch.blocks[0].size()!=visible_faces*16):
			report.failed = true
			return []
		var next := MultiMesh.new()
		next.transform_format = MultiMesh.TRANSFORM_3D
		next.use_custom_data = true
		next.mesh = stage.quad
		next.custom_aabb = AABB(Vector3.ZERO,Vector3.ONE*64)
		next.instance_count = maxi(visible_faces,maxi(1,capacity+capacity/4))
		next.visible_instance_count = 0
		stage.view_mesh.multimesh = next
		batch = next
	var blocks := []
	var size := 0
	for block: PackedFloat32Array in patch.blocks:
		blocks.append(block.to_byte_array())
		size += block.size()*4
	var packed := Time.get_ticks_usec()
	if not blocks.is_empty():
		# Keep the resource alive through this render-thread command. Fetch
		# its current device buffer only after any allocation has run.
		RenderingServer.call_on_render_thread(_write.bind(batch,patch.offsets,blocks))
	batch.visible_instance_count = visible_faces
	return [visible_faces,batch.instance_count,patch.generated,patch.relocated,patch.changed,
		patch.runs,blocks.size(),size,int(growth),int(patch.rebuilt),int(patch.fallback),
		patch.cache_bytes,built-begin,packed-built,Time.get_ticks_usec()-packed,patch.build_ns]


func _present() -> void:
	if OS.get_name()=="macOS":
		RenderingServer.force_draw(false,1./60.)
	else:
		await RenderingServer.frame_post_draw


func _check(reference: RivenEditJournal, expected_bytes: int, expected_writes: int) -> bool:
	var checked := await _drain(true)
	return not checked[4] and checked[1]==expected_bytes and checked[2]==expected_writes \
		and batch.visible_instance_count==visible_faces and checked[0].size()==visible_faces*16 \
		and reference.coupled_faces_match(checked[0])


func _probe(stage: Stage, path: int) -> bool:
	var cells := PackedByteArray()
	cells.resize(4096)
	for i in [0,32,64]:
		cells[i] = 3
	var test := _fresh([16,5,cells])
	var ref := _fresh([16,5,cells])
	batch = null
	var edits := [[],[32<<8],[(64<<8)|5],[(32<<8)|2,(96<<8)|4],[],[0,32<<8,64<<8,96<<8],[3]]
	for i in edits.size():
		if i>0:
			var cmd := PackedInt32Array(edits[i])
			if test.coupled_step(i-1,cmd,5,i==4).is_empty() or ref.coupled_step(i-1,cmd,0,false).is_empty():
				return false
		var m := _publish(stage,test,i,path)
		await _present()
		if m.is_empty() or not await _check(ref,m[7],m[6]):
			return false
		if m[0]!=[18,12,12,24,24,0,6][i] or (i==3 and m[8]!=1):
			return false
		if path>0 and ((i==1 and m[3]!=6) or (i==2 and m[2]!=6) or (i==4 and m[9]!=1)):
			return false
		await get_tree().process_frame
	return true


func _play(stage: Stage, trace: Array, scene: int, path: int, audit: bool, film: bool) -> Array:
	var ref: RivenEditJournal = _fresh(trace) if audit else null
	var setup := Time.get_ticks_usec()
	var world := _fresh(trace)
	batch = null
	var initial := _publish(stage,world,0,path)
	var setup_us := Time.get_ticks_usec()-setup
	if report.failed:
		return []
	stage.show_step(0,1000000)
	await _present()
	if not await _check(world,initial[7],initial[6]):
		report.failed = true
		return []
	await get_tree().process_frame
	var frames := []
	var bytes := 0
	var calls := 0
	var start := Time.get_ticks_usec()
	var prior := start
	for i in Trace.STEPS:
		var before := Time.get_ticks_usec()
		var row := world.coupled_step(i,trace[3][i],5,i==Trace.RELOAD)
		if row.size()!=19:
			report.failed = true
			return []
		var info := []
		if row[1]>0 or i==Trace.RELOAD:
			info = _publish(stage,world,i+1,path)
			if report.failed:
				return []
			bytes += info[7]
			calls += info[6]
		stage.show_step(i,row[8])
		await _present()
		var done := Time.get_ticks_usec()
		frames.append([Array(row.slice(0,9)),info,done-before,done-prior,row[18]])
		prior = done
		if audit:
			var base := ref.coupled_step(i,trace[3][i],0,false)
			if base.slice(0,9)!=row.slice(0,9) or not ref.coupled_matches(world) or not await _check(ref,bytes,calls):
				report.failed = true
				return []
			bytes = 0
			calls = 0
		if film:
			for sub in 3:
				if sub>0:
					await get_tree().process_frame
					stage.show_step(i+sub/3.,row[8])
					await _present()
				_send(2*((scene*Trace.STEPS+i)*3+sub),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		if i<Trace.STEPS-1:
			await get_tree().process_frame
	var total := Time.get_ticks_usec()-start
	var counters := await _drain(false)
	if counters[4] or counters[1]!=bytes or counters[2]!=calls:
		report.failed = true
	return [total,frames,setup_us,initial,bytes,calls,counters[3]]


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.trial = PATHS[request.x]
	report.platform = OS.get_name()
	report.probes = 0
	var film := request.y==1
	if not film:
		var random := RandomNumberGenerator.new()
		random.seed = 47031+request.x
		var ids := [0,1,2,3,4,5]
		for i in range(5,0,-1):
			var j := random.randi_range(0,i)
			var tmp: int = ids[i]
			ids[i] = ids[j]
			ids[j] = tmp
		for index in ids:
			report.groups.append([index,[]])
	for k in 2:
		var stage := Stage.new()
		add_child(stage)
		stage.arrange(k==1)
		var trace := Trace.scene(k==1)
		for _warm in 5:
			await get_tree().process_frame
		if film:
			report.frames.append(await _play(stage,trace,k,request.x,false,true))
		else:
			var audits := []
			for path in 3:
				if k==0:
					if not await _probe(stage,path):
						report.failed = true
						break
					report.probes += 1
				audits.append(await _play(stage,trace,k,path,true,false))
				if report.failed:
					break
			report.audit.append(audits)
			if not report.failed:
				for group in report.groups:
					var times := [[],[],[]]
					for path in ORDERS[group[0]]:
						times[path] = await _play(stage,trace,k,path,false,false)
						if report.failed:
							break
					group[1].append(times)
					if report.failed:
						break
		batch = null
		stage.free()
		if report.failed:
			break
		await get_tree().process_frame
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
