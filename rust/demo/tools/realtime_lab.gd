extends "res://tools/debris_lab.gd"
## Time each complete flight first. Rebuild the recorded choices for a separate film.
const DURATION_US := 1500000
const PLAN := ["legacy","paced","near","near","pan","near","memory","saver","stall","near"]
const MIB := 1048576
var budget := RivenDebrisBudget.new()
var sample_ms := 0
var available_kib := 0
var thermal := 0
var saving := false
var sensor_stop := false


func _poll() -> void:
	socket.poll()
	while socket.get_available_bytes()>=20:
		thermal = socket.get_32()
		saving = socket.get_32()!=0
		var skin := socket.get_32()
		socket.get_32()
		available_kib = socket.get_32()
		sample_ms = Time.get_ticks_msec()
		report.sensors.append([thermal,saving,skin,available_kib])
		if thermal>=3 or (OS.get_name()=="macOS" and thermal>=2):
			sensor_stop = true
	if sample_ms and Time.get_ticks_msec()-sample_ms>12000:
		sensor_stop = true


func _view_burst(t: float, action: String) -> void:
	_camera(t)
	if action=="pan":
		eye.position.x += 3.*sin(TAU*t)
		eye.look_at(Vector3(0,.68+.76*sin(PI*t),0))


func _admit(action: String) -> Dictionary:
	_view_burst(0.,action)
	var height := get_viewport().get_visible_rect().size.y
	var pixel := ceili(2000.*eye.position.distance_to(Vector3(0,.68,0))*tan(deg_to_rad(eye.fov)*.5)/height)
	var speed := ceili(3000.*TAU/1.5) if action=="pan" else 0
	var free := available_kib*1024 if available_kib>0 else int(OS.get_memory_info().get("available",0))
	var limit := mini(32*MIB,free/16) if free>0 else 8*MIB
	if action=="memory":
		limit = mini(limit,2*MIB)
	var pressure := 2 if saving or action=="saver" else mini(thermal,2)
	var pick := budget.begin(16,pixel,speed,limit,pressure)
	if not pick.is_empty():
		pick.merge({"pixel":pixel,"speed":speed,"limit":limit,"pressure":pressure,"action":action,"sensor":report.sensors.size()-1})
	return pick


func _start_burst(row: Dictionary) -> bool:
	var start := Time.get_ticks_usec()
	var mm := int(row.pitch_mm)
	if not await _open(mm,512/mm,16,STEPS_PER_RUN,true):
		_error("Failed to allocate admitted burst")
		await _close()
		return false
	solver.contact_mode = row.get("mode",1)
	_view_burst(0.,row.action)
	RenderingServer.call_on_render_thread(solver.reset)
	RenderingServer.instance_set_visible(visual,true)
	await RenderingServer.frame_post_draw
	row.setup_us = Time.get_ticks_usec()-start
	return true


func _measure_flight(action: String) -> void:
	var row := _admit(action)
	if row.is_empty():
		_error("No tier fits this burst")
		return
	if not await _start_burst(row):
		return
	var started := Time.get_ticks_usec()
	var previous := started
	var frames := []
	var spans := []
	var completed := 0
	var stalled := false
	while completed<STEPS_PER_RUN and not sensor_stop:
		await get_tree().process_frame
		_poll()
		# The two controls get identical 30 Hz pacing. Keep the induced
		# pauses in elapsed time, away from admission training.
		if action in ["legacy","paced"]:
			var remaining := started+(frames.size()+1)*1000000/30-Time.get_ticks_usec()
			if remaining>0:
				OS.delay_usec(remaining)
		if action=="stall" and not stalled and completed>=60:
			OS.delay_usec(100000)
			stalled = true
		var elapsed := Time.get_ticks_usec()-started
		var steps := 1 if action=="legacy" else int(budget.advance(mini(elapsed,DURATION_US)))
		if steps:
			RenderingServer.call_on_render_thread(solver.advance_batch.bind(completed,steps))
			completed += steps
		_view_burst(float(completed)/STEPS_PER_RUN,action)
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		frames.append([elapsed,steps,budget.pending(),now-started])
		spans.append(now-previous)
		previous = now
		if completed>STEPS_PER_RUN or now-started>15000000:
			_error("Invalid flight duration")
			break
	if not sensor_stop and completed==STEPS_PER_RUN:
		spans.sort()
		row.p95 = spans[ceili(.95*spans.size())-1]
		if action not in ["legacy","paced"] and not budget.finish(row.p95):
			_error("Missing feedback")
		row.frames = frames
		row.result = await _render(solver.results)
		row.coverage = await _coverage()
		report.runs.append(row)
		print("BURST ",action," pieces=",row.fragments," frames=",frames.size()," us=",previous-started)
	await _close()


func _record_flight(index: int, row: Dictionary) -> void:
	if not await _start_burst(row.duplicate()):
		return
	for i in range(0,STEPS_PER_RUN,6):
		await get_tree().process_frame
		_poll()
		if sensor_stop:
			break
		RenderingServer.call_on_render_thread(solver.advance_batch.bind(i,6))
		_view_burst(float(i+6)/STEPS_PER_RUN,row.action)
		await RenderingServer.frame_post_draw
		_send(index*60+i/3,get_viewport().get_texture().get_image().save_jpg_to_buffer(.84))
	var check: Dictionary = await _render(solver.results)
	row.replay = check.ticks
	row.film_coverage = await _coverage()
	await _close()


func _experiment() -> String:
	return "realtime"


func _sequence() -> Array:
	return PLAN


func _run() -> void:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return
	var until := Time.get_ticks_msec()+12000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<22:
		socket.poll()
		if Time.get_ticks_msec()>until:
			get_tree().quit(2)
			return
		OS.delay_msec(10)
		await get_tree().process_frame
	socket.get_u8()
	film = socket.get_u8()==1
	trial = "budget"
	report = {"platform":OS.get_name(),"trial":_experiment(),"runs":[],"sensors":[],"errors":[]}
	metrics_per_tick = 10
	_poll()
	_harbour_scene()
	_camera(0.)
	await get_tree().process_frame
	await _oracle()
	var start := Time.get_ticks_usec()
	for action in _sequence():
		_poll()
		if sensor_stop or not report.errors.is_empty():
			break
		await _measure_flight(action)
	report.sequence_us = Time.get_ticks_usec()-start
	if film and report.errors.is_empty():
		for i in report.runs.size():
			if sensor_stop or not report.errors.is_empty():
				break
			await _record_flight(i,report.runs[i])
	if sensor_stop:
		_error("Thermal stop or missing telemetry")
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
