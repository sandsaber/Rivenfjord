extends Node3D
## Calibrate on small grids. The two fixed arms provide the hindsight
## planner with kernel prices only after the online runs have finished.
const Trace = preload("res://tools/selection_trace.gd")
const Stage = preload("res://tools/selection_stage.gd")
const MODES := ["full","adaptive"]
const ORDERS := [[0,3,4],[0,4,3],[3,0,4],[3,4,0],[4,0,3],[4,3,0]]
var socket := StreamPeerTCP.new()
var solver := RivenEditJournal.new()
var report := {"failed":false,"groups":[],"frames":[],"train":[],"fit":[],"probe_us":0}


func _ready() -> void:
	_start.call_deferred()


func _train() -> bool:
	for n in [16,32,48]:
		var train := Trace.training(n)
		for order in 2:
			if report.probe_us>=500000:
				break
			var start := Time.get_ticks_usec()
			if not solver.selection_reset(n,train[0]):
				return false
			for i in train[1].size():
				var arm: int = 6+(i+order)%2
				var row := solver.selection_step(i,train[1][i],arm)
				if row.size()!=16:
					return false
				report.train.append([n,order,i,Array(row)])
			report.probe_us += Time.get_ticks_usec()-start
	var start := Time.get_ticks_usec()
	report.fit = Array(solver.selection_fit())
	report.probe_us += Time.get_ticks_usec()-start
	return report.fit.size()==64


func _replay(trace: Array, arm: int, audit: bool, path := PackedInt32Array()) -> Array:
	var results := []
	var a: PackedByteArray = trace[0].duplicate()
	if not solver.selection_reset(Trace.SIDE,a):
		report.failed = true
		return []
	for i in trace[1].size():
		var edits: PackedInt32Array = trace[1][i]
		var row := solver.selection_step(i,edits,path[i] if arm==-1 else arm)
		if row.size()!=16:
			report.failed = true
			return []
		results.append(Array(row))
		if audit:
			Trace.paint(a,edits)
			if not solver.selection_matches(a):
				report.failed = true
				return []
	return results


func _group(traces: Array, order: Array, audit: bool) -> Array:
	var runs := []
	for trace in traces:
		var answers := {}
		for arm in order:
			answers[arm] = _replay(trace,arm,audit)
			if report.failed:
				return []
		var extended := _replay(trace,5,audit)
		var prices := PackedInt64Array()
		for i in trace[1].size():
			for arm in [0,3]:
				var row: Array = answers[arm][i]
				prices.append(row[9])
				prices.append(row[10])
		var path := solver.selection_offline(prices)
		if path.size()!=trace[1].size():
			report.failed = true
			return []
		var offline := _replay(trace,-1,audit,path)
		runs.append([answers[0],answers[3],answers[4],extended,offline])
	return runs


func _measure(trial: int) -> void:
	var traces := Trace.trials()
	_group(traces,ORDERS[trial],true)
	if report.failed:
		return
	var stage := Stage.new()
	add_child(stage)
	stage.setup()
	var movie := Trace.movie()
	await _render_run(stage,movie,0)
	var random := RandomNumberGenerator.new()
	random.seed = 43073+trial
	var indices := [0,1,2,3,4,5]
	for i in range(5,0,-1):
		var j := random.randi_range(0,i)
		var temp: int = indices[i]
		indices[i] = indices[j]
		indices[j] = temp
	for index in indices:
		var group := _group(traces,ORDERS[index],false)
		var draw := {}
		for arm in ORDERS[index]:
			draw[arm] = await _render_run(stage,movie,arm)
		report.groups.append([index,group,[draw[0],draw[3],draw[4]]])
		await get_tree().process_frame


func _render_run(stage: Stage, trace: Array, arm: int) -> Array:
	var times := []
	var a: PackedByteArray = trace[0].duplicate()
	if not solver.selection_reset(Trace.SIDE,a):
		report.failed = true
		return []
	for i in Trace.TICKS.size():
		var edits: PackedInt32Array = trace[1][i]
		stage.view(Trace.TICKS[i])
		await get_tree().process_frame
		var begin := Time.get_ticks_usec()
		var result := solver.selection_step(i,edits,arm)
		var records := solver.selection_instances()
		stage.draw_faces(records)
		if OS.get_name()=="macOS":
			RenderingServer.force_draw(false,1./60.)
		else:
			await RenderingServer.frame_post_draw
		times.append(Time.get_ticks_usec()-begin)
		Trace.paint(a,edits)
		if result.size()!=16 or records.is_empty() or not solver.selection_matches(a):
			report.failed = true
			return []
	return times


func _film(trial: int) -> void:
	var stage := Stage.new()
	add_child(stage)
	stage.setup()
	var movie := Trace.movie()
	var a: PackedByteArray = movie[0]
	if not solver.selection_reset(Trace.SIDE,a):
		report.failed = true
		return
	for tick in Trace.STEPS:
		var step := Trace.TICKS.find(tick)
		if step>=0:
			var begin := Time.get_ticks_usec()
			var edits: PackedInt32Array = movie[1][step]
			var row := solver.selection_step(step,edits,0 if trial==0 else 4)
			var records := solver.selection_instances()
			if row.size()!=16 or records.is_empty():
				report.failed = true
				return
			stage.draw_faces(records)
			Trace.paint(a,edits)
			if not solver.selection_matches(a):
				report.failed = true
				return
			var blocked := solver.selection_occupied(Vector3i(32,3,44))
			report.frames.append([tick,Array(row),records.size()/16,blocked,Time.get_ticks_usec()-begin])
		stage.view(tick)
		if tick%3==0:
			if OS.get_name()=="macOS":
				await get_tree().process_frame
				RenderingServer.force_draw(false,1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(2*(tick/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		await get_tree().process_frame


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.trial = MODES[request.x]
	report.platform = OS.get_name()
	if not _train():
		report.failed = true
	elif request.y==1:
		await _film(request.x)
	else:
		await _measure(request.x)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(0)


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
