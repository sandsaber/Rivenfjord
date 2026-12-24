extends Node3D
## Dry grains at a four-block junction. Both schedules receive identical inputs.
const Stage = preload("res://tools/grain_stage.gd")
const SIDE := 96
const SEED := 73191
const DECK := 12
const FILM_TICKS := 720
const OPEN := 480
var socket := StreamPeerTCP.new()
var kind := 0
var report := {"cases":[],"pairs":[],"frames":[],"failed":false}
var dense := RivenGrains.new()
var active := RivenGrains.new()


func _ready() -> void:
	_start.call_deferred()


func _seed(radius: int, height: int) -> bool:
	return dense.release_pile(SIDE,SEED,false,kind,radius,height,DECK) \
		and active.release_pile(SIDE,SEED,true,kind,radius,height,DECK) and dense.same_cells(active)


func _open_gate(sim: RivenGrains, width: int) -> bool:
	var start := (SIDE-width)/2
	return sim.set_rock(Vector3i(start,DECK,start),Vector3i(width,1,width),false)


func _check(a: PackedInt32Array, b: PackedInt32Array, before: PackedInt64Array) -> bool:
	var now := active.inventory()
	return dense.same_cells(active) and a[0]==b[0] and a[3]==b[3] and b[1]<=a[1] \
		and now[0]==before[0] and now[1]==before[1] and before[2]-now[2]==a[0]


func _audit(radius: int, height: int) -> bool:
	if not _seed(radius,height):
		return false
	var row := {"radius":radius,"height":height,"initial":Array(active.inventory()),"moves":0,
		"checks":0,"visits":0,"conflicts":0,"ticks":0,"wake":[]}
	var quiet := 0
	for tick in range(1,3601):
		var before := active.inventory()
		var a := dense.step(false)
		var b := active.step()
		if not _check(a,b,before):
			return false
		row.ticks = tick
		row.moves += a[0]
		row.checks += a[1]
		row.visits += b[1]
		row.conflicts += a[3]
		quiet = quiet+1 if a[0]==0 else 0
		if quiet>1 and (b[1]!=0 or b[2]!=0):
			return false
		if quiet==60:
			break
		if tick%24==0:
			await get_tree().process_frame
	if quiet!=60:
		return false
	row.profile = Array(active.profile())
	row.final = Array(active.inventory())
	for i in 120:
		var b := active.step()
		if dense.step(false)[0]!=0 or b[0]!=0 or b[1]!=0 or b[2]!=0 or not active.same_cells(dense):
			return false
		if i%30==29:
			await get_tree().process_frame
	if not _open_gate(dense,4) or not _open_gate(active,4):
		return false
	quiet = 0
	for tick in range(1,3601):
		var before := active.inventory()
		var a := dense.step(false)
		var b := active.step()
		if not _check(a,b,before):
			return false
		if tick==1:
			row.wake = Array(b)
		quiet = quiet+1 if a[0]==0 else 0
		if quiet==60:
			row.restored = tick
			row.after = Array(active.inventory())
			report.cases.append(row)
			return true
		if tick%24==0:
			await get_tree().process_frame
	return false


func _measure(sim: RivenGrains, ticks: int) -> Array:
	# The first quiet tick ends the release timer. Confirm sleep and then
	# time a separate 120-tick interval without inventory or render reads.
	var start := Time.get_ticks_usec()
	var result: PackedInt32Array
	for i in ticks:
		result = sim.step(false)
	var elapsed := Time.get_ticks_usec()-start
	if result[0]!=0:
		report.failed = true
	for i in 59:
		sim.step(false)
	start = Time.get_ticks_usec()
	for i in 120:
		sim.step(false)
	var idle := Time.get_ticks_usec()-start
	if not _open_gate(sim,4):
		report.failed = true
	start = Time.get_ticks_usec()
	result = sim.step(false)
	var wake := Time.get_ticks_usec()-start
	if result[0]!=16:
		report.failed = true
	return [elapsed,idle,wake]


func _timings() -> bool:
	for r in [8,16]:
		for h in [r/2,r,r*3]:
			if not await _audit(r,h):
				return false
	var ticks: int = report.cases[2].ticks-59
	for run in range(-1,12):
		if not _seed(8,24):
			return false
		var results := [[],[]]
		for i in [0,1] if run%2==0 else [1,0]:
			results[i] = _measure(dense if i==0 else active,ticks)
		if not dense.same_cells(active):
			return false
		if run>=0:
			report.pairs.append(results)
		await get_tree().process_frame
	return true


func _film() -> bool:
	if not _seed(16,48):
		return false
	var stage := Stage.new()
	add_child(stage)
	stage.setup(kind,active.inventory()[kind-1])
	stage.show_tick(0,OPEN,active.instance_buffer())
	for i in 3:
		await RenderingServer.frame_post_draw
		await get_tree().process_frame
	var quiet := 0
	for t in FILM_TICKS:
		if t==OPEN:
			if quiet<180 or not _open_gate(dense,16) or not _open_gate(active,16):
				return false
		var before := active.inventory()
		var a := dense.step(false)
		var b := active.step()
		if not _check(a,b,before):
			return false
		quiet = quiet+1 if a[0]==0 else 0
		if t==OPEN and b[0]!=256:
			return false
		if t%3==0:
			report.frames.append([t,b[0],b[1],b[2],quiet])
			stage.show_tick(t,OPEN,active.instance_buffer())
			await RenderingServer.frame_post_draw
			_send(2*(t/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
			await get_tree().process_frame
	return true


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	kind = request.x+1
	report.trial = "sand" if kind==1 else "gravel"
	report.platform = OS.get_name()
	report.seed = SEED
	var ok: bool
	if request.y==1:
		ok = await _film()
	else:
		ok = await _timings()
	report.failed = report.failed or not ok
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(0)


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	if socket.put_data(data)!=OK:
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
