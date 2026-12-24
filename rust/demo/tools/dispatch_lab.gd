extends "res://tools/wet_deck_lab.gd"
## Freeze the live Jolt inputs locally, then replay identical point samples
## through each schedule. Only the visual pass advances the physical bodies.
const Compute = preload("res://tools/deck_compute.gd")
const PATHS := ["direct","pair","gpu"]
var gpu := Compute.new()
var inputs: Array[PackedFloat32Array] = []
var send_compute := Callable()


func _fresh(path: int) -> RivenWetDeck:
	var d := _new(false,true,0,false,false)
	if path==1 and not d.start_helper():
		report.failed = true
	return d


func _valid(r: PackedInt64Array) -> bool:
	if r.size()!=36 or r[27]!=0:
		report.failed = true
		return false
	return true


func _visual(path: int, film: bool) -> void:
	var d := _fresh(path)
	_build(false)
	var released := false
	var grains := d.particles()
	stage.show_tick(0,d.surface(),grains,false,false)
	for i in 4:
		await get_tree().physics_frame
	gpu.reset()
	var last := Time.get_ticks_usec()
	for t in range(1,STEPS+1):
		var begin := Time.get_ticks_usec()
		var force := Vector3.ZERO
		if released:
			_sample()
		var positions := samples if released else no_samples
		if not film:
			inputs.append(positions.duplicate())
		var row := d.dispatch_step(positions,path,send_compute,false)
		if not _valid(row):
			return
		if released:
			force = _push(d.forces())
		if row[1]==t:
			_release(row[5])
			released = true
		if released and (row[12]+row[14]>0 or t==420):
			grains = d.particles()
			_bed(d.bed())
		var draw := Time.get_ticks_usec()
		stage.show_tick(t-1,d.surface(),grains,false,t>=420)
		var submission := Time.get_ticks_usec()-draw
		var mean := Vector3.ZERO
		for piece in pieces:
			mean += piece.position/12.
		var owner := Time.get_ticks_usec()-begin
		if film and (t-1)%3==0:
			if OS.get_name()=="macOS":
				RenderingServer.force_draw(false,1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(2*((t-1)/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		await get_tree().physics_frame
		var now := Time.get_ticks_usec()
		report.live.append([Array(row.slice(0,27)),roundi(mean.x*1000),roundi(mean.y*1000),
			roundi(force.x),roundi(force.y),owner,now-last])
		report.visual.append([submission,Array(row.slice(27))])
		last = now
	report.gpu_live = gpu.metrics
	gpu.reset()
	stage.free()


func _audit() -> void:
	var reference := _fresh(0)
	var solvers := [_fresh(0),_fresh(1),_fresh(2),_fresh(3)]
	for i in STEPS:
		gpu.collecting = i>=125 and i%6==0
		var ref := reference.step(inputs[i])
		var observed: Array = report.live[i][0]
		for k in 27:
			if k!=23 and k!=24 and ref[k]!=observed[k]:
				report.failed = true
				return
		for d: RivenWetDeck in solvers:
			var mode := solvers.find(d)
			var r := d.dispatch_step(inputs[i],mode,send_compute,true)
			if not _valid(r) or not reference.same_state(d) or reference.forces()!=d.forces() \
					or reference.surface()!=d.surface() or r.slice(0,23)!=ref.slice(0,23):
				report.failed = true
				return
		report.checked += 1
		if i%45==0:
			await get_tree().process_frame
	gpu.collecting = false


func _run_solver(path: int) -> Array:
	var start := Time.get_ticks_usec()
	var d := _fresh(path)
	var setup := Time.get_ticks_usec()-start
	gpu.reset()
	var durations := PackedInt64Array()
	durations.resize(STEPS)
	var counters := PackedInt64Array()
	counters.resize(9)
	var volume := 0
	var last := PackedInt64Array()
	start = Time.get_ticks_usec()
	for i in STEPS:
		var tick := Time.get_ticks_usec()
		last = d.dispatch_step(inputs[i],path,send_compute,false)
		durations[i] = Time.get_ticks_usec()-tick
		if not _valid(last):
			return []
		for k in 9:
			counters[k] += last[k+27]
		volume += last[21]
	var elapsed := Time.get_ticks_usec()-start
	durations.sort()
	return [setup,elapsed,durations[512],durations[539],Array(counters),gpu.metrics,
		[volume,last[18],last[2],last[15],last[25],last[26]]]


func _compare(mode: int) -> void:
	await _audit()
	if report.failed:
		return
	for kind in [1,2]:
		for count in [1,8,64]:
			var batch := gpu.batch(kind,count)
			if batch.is_empty():
				report.failed = true
				return
			report.batch.append([kind,count,batch])
	var orders := [[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]]
	orders.append_array(orders.duplicate(true))
	var random := RandomNumberGenerator.new()
	random.seed = 4507
	for i in range(11,0,-1):
		var j := random.randi_range(0,i)
		var swap: Array = orders[i]
		orders[i] = orders[j]
		orders[j] = swap
	for index in range(4*mode,4*mode+4):
		var order: Array = orders[index]
		order.insert(index%4,3)
		var runs := [[],[],[],[]]
		for path in order:
			runs[path] = _run_solver(path)
			if report.failed:
				return
			await get_tree().process_frame
		report.groups.append([order,runs])


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	Engine.max_physics_steps_per_frame = 1
	report.trial = PATHS[request.x]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	report.visual = []
	report.checked = 0
	report.batch = []
	var mesh := BoxMesh.new()
	mesh.size = Vector3(4.,.25,.25)
	pack = FileAccess.get_file_as_string("res://mine/timber.json")
	if not source.prepare(mesh,Vector3.ONE,.125,0,false,false) or source.poll()!=1:
		report.failed = true
	var begin := Time.get_ticks_usec()
	report.hardware = gpu.setup()
	report.setup_us = Time.get_ticks_usec()-begin
	if not report.hardware:
		report.failed = true
	send_compute = gpu.compute
	if not report.failed:
		await _visual(request.x,request.y==1)
	if not report.failed and request.y==0:
		await _compare(request.x)
	gpu.close()
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(0)
