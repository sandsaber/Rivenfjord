extends "res://tools/scheduler_lab.gd"
## Timed crossover with live OS telemetry. Capture runs only after recovery.
const WINDOW_MS := 20000
const RECOVERY_MS := 20000
const CYCLE := "abcbcacab"
const CONTROL := {"a":0,"b":3,"c":4}
var compare_probes := false
var origin_ms := 0
var last_ms := 0
var idle_skin := 0
var idle_load := 0
var current_level := 0
var current_ratio := 0
var power_save := false
var aborted := false


func _poll_sensors() -> void:
	socket.poll()
	var now := Time.get_ticks_msec()
	while socket.get_available_bytes()>=20:
		var status := socket.get_32()
		var saver := socket.get_32()
		var skin := socket.get_32()
		var battery := socket.get_32()
		var load_value := socket.get_32()
		current_level = mini(2,status)
		if skin>0 and idle_skin>0:
			if skin-idle_skin >= 50:
				current_level = 2
			elif skin-idle_skin >= 20:
				current_level = maxi(1,current_level)
		current_ratio = roundi(1000.*load_value/idle_load) if idle_load>0 else 0
		power_save = saver==1
		report.sensors.append([now-origin_ms,status,saver,skin,battery,load_value,current_level,current_ratio])
		last_ms = now
		if status>=3 or (OS.get_name()=="macOS" and status>=2):
			aborted = true
	if now-last_ms>12000:
		aborted = true


func _calibrate(router: RivenSurfaceScheduler, states: Array[PackedInt32Array], row: Dictionary) -> void:
	# Establish steady costs for each path. The alternating sequence then
	# measures the incremental cost of each switch before updating it.
	await RenderingServer.frame_post_draw
	var previous := Time.get_ticks_usec()
	await get_tree().process_frame
	for i in 30:
		var field := states[0 if i<18 else ((i-18)/2+1)%3]
		var policy := 1 if i<6 or (i>=18 and i%2==0) else 2
		var revision := mini(i,11) if i<18 else i
		var pick := router.request(revision,true,0,0,0,TARGET_US,policy)
		var start := Time.get_ticks_usec()
		_build(pick.path,field)
		var host := Time.get_ticks_usec()-start
		await RenderingServer.frame_post_draw
		if pick.path!="cpu":
			_ack()
		var now := Time.get_ticks_usec()
		row.calibration.append([pick.path,host,now-previous,int(pick.switched)])
		router.finish(pick.ticket,true,host,now-previous)
		previous = now
		await get_tree().process_frame


func _edit(states: Array[PackedInt32Array], rev: int) -> PackedInt32Array:
	var cells := states[(rev/16)%3]
	# Change a real roof cell eight times per second even between cuts.
	cells[(63*128+63)*128+105] = 5 if rev%2==0 else 6
	return cells


func _window(code: String, states: Array[PackedInt32Array]) -> void:
	var router := RivenSurfaceScheduler.new()
	var row := {"mode":code,"frames":[],"calibration":[]}
	var routing: int = CONTROL[code]
	if compare_probes:
		routing = 3
		row.probe_mode = "abc".find(code)
		if not router.configure_probes(row.probe_mode):
			_error("Unsupported probe mode")
			return
	await _calibrate(router,states,row)
	var delay := 0
	var last_sample := -1
	var view := get_viewport().get_viewport_rid()
	var previous := Time.get_ticks_usec()
	var begin := previous
	var eco := false
	row.start_ms = begin/1000-origin_ms
	var field := PackedInt32Array()
	var last_rev := -1
	while not aborted:
		var ms := (Time.get_ticks_usec()-begin)/1000
		if ms>=WINDOW_MS:
			break
		_poll_sensors()
		if aborted:
			return
		var sensor: int = report.sensors.size()-1
		var saving := not compare_probes and ms >= WINDOW_MS*7/10
		if last_sample!=sensor or saving!=eco:
			router.environment(current_level,saving or power_save,current_ratio)
			last_sample = sensor
			eco = saving
		_camera(.15+.7*(.5-.5*cos(TAU*ms/WINDOW_MS)))
		var revision := ms/125
		if revision!=last_rev:
			field = _edit(states,revision)
		var draw := roundi(RenderingServer.viewport_get_measured_render_time_gpu(view)*1000.)
		var start := Time.get_ticks_usec()
		var pick := router.request(100+revision,true,0,delay,draw,TARGET_US,routing)
		if pick.is_empty() or (pick.get("keep",false) and last_rev!=revision):
			_error("Failed to refresh a new revision")
			aborted = true
			return
		var path: String = "keep" if pick.get("keep",false) else pick.path
		if path!="keep":
			_build(path,field)
		var host := Time.get_ticks_usec()-start
		await RenderingServer.frame_post_draw
		var done := Time.get_ticks_usec()
		var active := done-previous
		delay = _ack() if path in ["resident","upload"] else delay/2
		if not router.finish(pick.ticket,true,host,active):
			_error("Stale completion")
			aborted = true
			return
		var pressure: int = pick.get("pressure",0)
		var target: int = [0,16667,33333][pressure]
		if target>active:
			OS.delay_usec(target-active)
		var now := Time.get_ticks_usec()
		row.frames.append([ms,revision,["cpu","upload","resident","keep"].find(path),
				int(pick.switched),host,active,now-previous,pressure,int(pick.get("probe",false)),
				pick.get("penalty_us",0),pick.get("baseline_us",0),sensor])
		previous = now
		last_rev = revision
		await get_tree().process_frame
	row.end_ms = Time.get_ticks_msec()-origin_ms
	report.runs.append(row)


func _capture(states: Array[PackedInt32Array]) -> void:
	# Rebuild one snapshot per second of the recorded sequence, outside
	# the timers. Re-upload on GPU so skipped intermediate edits are safe.
	for w in report.runs.size():
		var frames: Array = report.runs[w].frames
		var cursor := 0
		var backend := "cpu"
		for sec in 20:
			var at := (sec+.5)*WINDOW_MS/20.
			while cursor<frames.size() and frames[cursor][0]<=at:
				if frames[cursor][2]!=3:
					backend = "cpu" if frames[cursor][2]==0 else "upload"
				cursor += 1
			var sample: Array = frames[maxi(0,cursor-1)]
			_camera(.15+.7*(.5-.5*cos(TAU*sample[0]/WINDOW_MS)))
			eye.reset_physics_interpolation()
			_build(backend,_edit(states,sample[1]))
			await RenderingServer.frame_post_draw
			if backend!="cpu":
				_ack()
			_send(2*(20*w+sec),get_viewport().get_texture().get_image().save_jpg_to_buffer(.93))
			await get_tree().process_frame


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
	compare_probes = socket.get_u8()==1
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":"probes" if compare_probes else "sustained","runs":[],"errors":[],"sensors":[]}
	origin_ms = Time.get_ticks_msec()
	last_ms = origin_ms
	while report.sensors.size()<3 and not aborted:
		_poll_sensors()
		OS.delay_msec(50)
		await get_tree().process_frame
	if aborted:
		get_tree().quit(2)
		return
	for metric in [3,5]:
		var readings := []
		for sample in report.sensors.slice(0,3):
			readings.append(sample[metric])
		readings.sort()
		if metric==3:
			idle_skin = readings[1]
		else:
			idle_load = readings[1]
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	eye = Camera3D.new()
	add_child(eye)
	eye.fov = 37.
	_camera(.15)
	_material()
	await get_tree().process_frame
	RenderingServer.viewport_set_measure_render_time(get_viewport().get_viewport_rid(),true)
	var states := _states(128)
	if not await _open_pair(128):
		get_tree().quit(2)
		return
	for code in CYCLE:
		await _window(code,states)
		if aborted or not report.errors.is_empty():
			break
	RenderingServer.instance_set_visible(instance,false)
	RenderingServer.instance_set_visible(gpu_instance,false)
	var recovery := Time.get_ticks_msec()
	while not aborted and Time.get_ticks_msec()-recovery<RECOVERY_MS:
		_poll_sensors()
		OS.delay_msec(100)
		await get_tree().process_frame
	report.recovery_ms = Time.get_ticks_msec()-recovery
	if aborted:
		_error("Telemetry missing or thermal stop")
	elif film and report.errors.is_empty():
		await _capture(states)
	await _close_pair()
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
