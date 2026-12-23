extends "res://tools/surface_lab.gd"
## Keep both publishers warm. Only the selected backend rebuilds a batch.
const ORDERS := ["abc","bca","cab"]
const POLICIES := {"a":1,"b":2,"c":0}
const FRAMES_PER_RUN := 48
const TARGET_US := 16667
var gpu_multi: RID
var gpu_instance: RID
var fence := Mutex.new()
var wait_us := -1
var submitted := false


func _render_job(data: PackedByteArray, queued: int) -> void:
	var latency := Time.get_ticks_usec()-queued
	var ok := gpu.rebuild(data)
	fence.lock()
	wait_us = latency
	submitted = ok
	fence.unlock()


func _build(path: String, field: PackedInt32Array) -> void:
	if path == "cpu":
		_cpu(field)
	else:
		var data := field.to_byte_array() if path == "upload" else PackedByteArray()
		fence.lock()
		wait_us = -1
		submitted = false
		fence.unlock()
		RenderingServer.call_on_render_thread(_render_job.bind(data,Time.get_ticks_usec()))
	RenderingServer.instance_set_visible(instance,path=="cpu")
	RenderingServer.instance_set_visible(gpu_instance,path!="cpu")


func _ack() -> int:
	fence.lock()
	var delay := wait_us if submitted else -1
	fence.unlock()
	if delay < 0:
		_error("Missing render callback or failed upload")
	return maxi(0,delay)


func _guard(states: Array[PackedInt32Array]) -> bool:
	var router := RivenSurfaceScheduler.new()
	var stale := router.request(1,true,0,0,0,TARGET_US,2)
	var fallback := router.request(2,false,0,0,0,TARGET_US,2)
	if router.is_current(stale.ticket) or router.finish(stale.ticket,true,1,1):
		return false
	if fallback.path!="cpu" or not router.is_current(fallback.ticket):
		return false
	_build(fallback.path,states[1])
	await RenderingServer.frame_post_draw
	if not router.finish(fallback.ticket,true,0,0) or not router.request(1,true,0,0,0,TARGET_US).is_empty():
		return false
	var recovery := router.request(2,true,0,0,0,TARGET_US,2)
	if recovery.path!="upload":
		return false
	_build(recovery.path,states[1])
	await RenderingServer.frame_post_draw
	_ack()
	var audit: Dictionary = await _on_render(_read_for_check)
	return router.finish(recovery.ticket,true,0,0) and audit.draw[1]==audit.count and \
			_same_faces(RivenVolume.cube_face_instances(states[1],size),audit.records)


# Change only the queue estimates. These probes are outside the replay
# timings and never train the model or sleep to manufacture a slowdown.
func _pressure(router: RivenSurfaceScheduler, states: Array[PackedInt32Array]) -> Array:
	var result := []
	for i in 6:
		var cpu_busy := i%2==1
		var field := states[i%3]
		var start := Time.get_ticks_usec()
		var pick := router.request(6+i,true,50000 if cpu_busy else 0,0 if cpu_busy else 50000,0,TARGET_US)
		if pick.is_empty() or pick.path != ("upload" if cpu_busy else "cpu"):
			_error("Failed queue pressure check")
			return []
		_build(pick.path,field)
		var host := Time.get_ticks_usec()-start
		await RenderingServer.frame_post_draw
		if cpu_busy:
			_ack()
		if not router.finish(pick.ticket,true,0,0):
			_error("Failed switch")
		result.append([pick.path,int(pick.switched),host])
		await get_tree().process_frame
	return result


func _open_pair(n: int) -> bool:
	if not await _attach(n,true,24*n*n):
		_error("Indirect surface unavailable for paired comparison")
		await _release_surface()
		return false
	gpu_multi = multi
	gpu_instance = instance
	return await _attach(n,false,24*n*n)


func _close_pair() -> void:
	RenderingServer.instance_set_visible(gpu_instance,false)
	await _release_surface()
	RenderingServer.free_rid(gpu_instance)
	RenderingServer.free_rid(gpu_multi)


func _exercise(k: int) -> void:
	var n: int = SIDES[k]
	var states := _states(n)
	var row := {"side":n,"batches":[],"faces":[]}
	report.runs.append(row)
	if not await _open_pair(n):
		return
	_camera(.35)
	for state in states:
		row.faces.append(RivenVolume.cube_face_instances(state,n).size()/16)
	var adaptive: RivenSurfaceScheduler
	for code in trial:
		# Warm both publishers without giving the scheduler a timing history.
		for i in 8:
			var path := "cpu" if i<4 else ("upload" if i==4 else "resident")
			_build(path,states[0])
			await RenderingServer.frame_post_draw
			if i>=4:
				_ack()
			await get_tree().process_frame
		var router := RivenSurfaceScheduler.new()
		if code=="c":
			adaptive = router
		var view := get_viewport().get_viewport_rid()
		var delay := 0
		await RenderingServer.frame_post_draw
		var previous := Time.get_ticks_usec()
		await get_tree().process_frame
		for i in FRAMES_PER_RUN:
			var revision := i/8
			var state := revision%3
			var draw := roundi(RenderingServer.viewport_get_measured_render_time_gpu(view)*1000.)
			var start := Time.get_ticks_usec()
			var pick := router.request(revision,true,0,delay,draw,TARGET_US,POLICIES[code])
			var decision := Time.get_ticks_usec()-start
			if pick.is_empty() or not router.is_current(pick.ticket):
				_error("Invalid surface request")
				break
			_build(pick.path,states[state])
			var host := Time.get_ticks_usec()-start
			await RenderingServer.frame_post_draw
			var now := Time.get_ticks_usec()
			var elapsed := now-previous
			var queued := 0 if pick.path=="cpu" else _ack()
			if not router.finish(pick.ticket,true,host,elapsed):
				_error("Lost surface revision")
			row.batches.append([code,i,revision,pick.path,int(pick.switched),host,elapsed,
					draw,delay,queued,decision])
			delay = queued if pick.path!="cpu" else delay/2
			previous = now
			await get_tree().process_frame
	row.pressure = await _pressure(adaptive,states)
	row.guard = await _guard(states)
	if not row.guard:
		_error("Stale result or fallback regression")
	await _close_pair()


func _replay(k: int) -> void:
	var n: int = SIDES[k]
	var states := _states(n)
	if not await _open_pair(n):
		return
	# Film the exact choices from this process without feeding JPEG time
	# back into the selector. The three panels share a camera trajectory.
	var batches: Array = report.runs[k].batches
	for j in 3:
		for i in FRAMES_PER_RUN:
			_camera(.16+.73*smoothstep(0.,47.,i))
			eye.reset_physics_interpolation()
			var sample: Array = batches[j*FRAMES_PER_RUN+i]
			var path: String = sample[3]
			_build(path,states[int(sample[2])%3])
			await RenderingServer.frame_post_draw
			if path!="cpu":
				_ack()
			if i%2==0:
				var at := (3*k+j)*FRAMES_PER_RUN+i
				_send(at,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
			await get_tree().process_frame
	await _close_pair()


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
	trial = ORDERS[socket.get_u8()]
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":trial,"runs":[],"errors":[]}
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	eye = Camera3D.new()
	add_child(eye)
	eye.fov = 37.
	_camera(.35)
	_material()
	await get_tree().process_frame
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(),true)
	for k in SIDES.size():
		await _exercise(k)
		if not report.errors.is_empty():
			break
	if film and report.errors.is_empty():
		for k in SIDES.size():
			await _replay(k)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
