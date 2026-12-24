extends Node3D
const Trace = preload("res://tools/grouping_trace.gd")
const Stage = preload("res://tools/grouping_stage.gd")
const ORDERS := [[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]]
@export var transient_trial := false
@export var settle_capture := false
var names := ["independent","coordinated"]
var capture_arms := [5,7]
var timed_arms := [5,6,7]
var audit_arms := [0,1,2,3,4,5,6,7]
var socket := StreamPeerTCP.new()
var report := {"failed":false,"groups":[],"frames":[],"audit":[],"cold":[]}


func _ready() -> void:
	if transient_trial:
		names = ["independent","retained","transient"]
		timed_arms = [5,7,8]
		capture_arms = timed_arms
		audit_arms = [0,5,7,8]
	report.arms = timed_arms
	_start.call_deferred()


func _fresh(trace: Array) -> RivenEditJournal:
	var world := RivenEditJournal.new()
	if not world.coupled_reset(trace[0],trace[1],trace[2]):
		report.failed = true
	return world


func _audit(trace: Array, scene: bool) -> bool:
	var worlds := []
	var outcomes := []
	var cold := []
	for arm in audit_arms:
		var start := Time.get_ticks_usec()
		worlds.append(_fresh(trace))
		cold.append(Time.get_ticks_usec()-start)
	report.cold.append(cold)
	var ref: RivenEditJournal = worlds[0]
	for i in trace[3].size():
		var expected := PackedInt64Array()
		for slot in audit_arms.size():
			var arm: int = audit_arms[slot]
			var world: RivenEditJournal = worlds[slot]
			var row := world.coupled_step(i,trace[3][i],arm,scene and i==Trace.RELOAD)
			if row.size()!=19:
				return false
			if arm==0:
				expected = row.slice(0,9)
				outcomes.append(Array(expected))
			elif row.slice(0,9)!=expected or not world.coupled_matches(ref):
				return false
	report.audit.append(outcomes)
	return not report.failed


func _cpu(trace: Array, arm: int, scene: bool) -> Array:
	var world := _fresh(trace)
	var rows := []
	var start := Time.get_ticks_usec()
	for i in trace[3].size():
		var row := world.coupled_step(i,trace[3][i],arm,scene and i==Trace.RELOAD)
		if row.size()!=19:
			report.failed = true
			return []
		rows.append(row)
	return [Time.get_ticks_usec()-start,rows]


func _draw(stage: Stage, trace: Array, scene: int, arm: int, film: bool) -> Array:
	var world := _fresh(trace)
	stage.draw_faces(world.coupled_instances())
	stage.show_step(0,1000000)
	if film and settle_capture:
		# Diagnostic only. Hold the initial state through eight draws
		# without advancing the simulation or skipping a captured step.
		for i in 8:
			await RenderingServer.frame_post_draw
			await get_tree().process_frame
	await get_tree().process_frame
	var frames := []
	var start := Time.get_ticks_usec()
	var prior := start
	for i in Trace.STEPS:
		var before := Time.get_ticks_usec()
		var row := world.coupled_step(i,trace[3][i],arm,i==Trace.RELOAD)
		if row.size()!=19:
			report.failed = true
			return []
		var size := 0
		if row[1]>0 or i==Trace.RELOAD:
			var records := world.coupled_instances()
			if records.is_empty():
				report.failed = true
				return []
			stage.draw_faces(records)
			size = records.size()*4
		stage.show_step(i,row[8])
		if OS.get_name()=="macOS":
			RenderingServer.force_draw(false,1./60.)
		else:
			await RenderingServer.frame_post_draw
		var done := Time.get_ticks_usec()
		var sample := [Array(row.slice(0,9)),size,done-before,done-prior]
		if transient_trial:
			sample.append(row[13])
		frames.append(sample)
		prior = done
		if film:
			for sub in 3:
				if sub>0:
					await get_tree().process_frame
					stage.show_step(i+sub/3.,row[8])
					if OS.get_name()=="macOS":
						RenderingServer.force_draw(false,1./60.)
					else:
						await RenderingServer.frame_post_draw
				_send(2*((scene*Trace.STEPS+i)*3+sub),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		if i<Trace.STEPS-1:
			await get_tree().process_frame
	return [Time.get_ticks_usec()-start,frames]


func _measure(traces: Array, trial: int) -> void:
	for i in traces.size():
		if not _audit(traces[i],i<2):
			report.failed = true
			return
		await get_tree().process_frame
	var random := RandomNumberGenerator.new()
	random.seed = 47031+trial
	var indices := [0,1,2,3,4,5]
	for i in range(5,0,-1):
		var j := random.randi_range(0,i)
		var temp: int = indices[i]
		indices[i] = indices[j]
		indices[j] = temp
	for index in indices:
		var order: Array = ORDERS[index]
		var runs := []
		for k in traces.size():
			var arms := []
			var isolated := 0 if transient_trial else 5
			arms.resize(isolated+timed_arms.size())
			for offset in isolated:
				var arm: int = (offset+index+trial)%5
				arms[arm] = _cpu(traces[k],arm,k<2)
			for slot in order:
				arms[isolated+slot] = _cpu(traces[k],timed_arms[slot],k<2)
			runs.append(arms)
			await get_tree().process_frame
		report.groups.append([index,runs,[]])
	for k in 2:
		var stage := Stage.new()
		add_child(stage)
		stage.arrange(k==1)
		for arm in timed_arms:
			await _draw(stage,traces[k],k,arm,false)
		for group in report.groups:
			var times := [[],[],[]]
			for slot in ORDERS[group[0]]:
				times[slot] = await _draw(stage,traces[k],k,timed_arms[slot],false)
			group[2].append(times)
		stage.free()
		await get_tree().process_frame


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.trial = names[request.x]
	report.platform = OS.get_name()
	var scenes := [Trace.scene(false),Trace.scene(true)]
	if request.y==1:
		for k in 2:
			var stage := Stage.new()
			add_child(stage)
			stage.arrange(k==1)
			report.frames.append(await _draw(stage,scenes[k],k,capture_arms[request.x],true))
			stage.free()
			await get_tree().process_frame
	else:
		for n in [16,32,64]:
			scenes.append(Trace.scale_trial(n,1))
		for spread in [8,64]:
			scenes.append(Trace.scale_trial(64,spread))
		await _measure(scenes,request.x)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	var status := socket.put_data(data)
	if status!=OK:
		push_error("Capture packet %d failed with %d" % [index,status])
		get_tree().quit(2)


func _request() -> Vector2i:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return Vector2i(-1,0)
	var until := Time.get_ticks_msec()+12000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until or socket.get_status()==StreamPeerTCP.STATUS_ERROR:
			get_tree().quit(2)
			return Vector2i(-1,0)
		await get_tree().process_frame
	return Vector2i(socket.get_u8(),socket.get_u8())
