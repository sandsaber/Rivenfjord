extends Node3D
## Time the same four cuts on fresh forks. Hashing and capture stay outside the timers.
const Bake = preload("res://tools/room_bake.gd")
const Stage = preload("res://tools/room_stage.gd")
const MODES := ["full","tree","repair","blocks"]
const TICKS := [0,60,132,204,288]
const STEPS := 444
var socket := StreamPeerTCP.new()
var bake := Bake.new()
var twin: RivenVolume
var intact: PackedByteArray
var reports := {"failed":false,"groups":[],"states":[],"drop":[]}
var reference := {}


func _ready() -> void:
	_start.call_deferred()


func _fork(mode: int) -> RivenVolume:
	var v := bake.grid.fork_edit()
	var ok := true
	match mode:
		0: ok = v.set_incremental_support(false)
		1: ok = v.set_hierarchical_support(true)
		2: ok = v.set_incremental_support(true)
		3: ok = v.set_block_support(true)
	if not ok:
		reports.failed = true
	return v


func _drain(v: RivenVolume) -> void:
	while v.tiles_left()>0:
		v.take_tiles(128)


func _pass(v: RivenVolume, step: int, contacts: Array, audit := false) -> Array:
	var begin := Time.get_ticks_usec()
	if step==-2 or step==-3:
		# Open a 2 × 2 × 3 notch in one tile, then restore the panel.
		var at := Vector3(-.75,.75,2.1875)
		var extent := Vector3(.125,.125,.1875) if step==-2 else Vector3(.4,.4,.5)
		if v.edit(0 if step==-2 else 2,1,at,extent,Vector3.ZERO,1,null)<=0:
			reports.failed = true
	elif step>0 and not bake.cut(v,step-1):
		reports.failed = true
	if not v.rebuild(false,0,16,1,contacts) or v.poll()!=1:
		push_error(v.error_message())
		reports.failed = true
		return []
	var elapsed := Time.get_ticks_usec()-begin
	var stats := v.stats()
	var pieces := v.take_fragments()
	_drain(v)
	var state := [v.solid_count(),0]
	var bytes := []
	if audit:
		bytes.append(v.delta())
	for piece in pieces:
		_drain(piece)
		state[1] += piece.solid_count()
		if audit:
			bytes.append(piece.delta())
	if pieces.size()!=int(step==4 or step==-1) or stats.has("support_fallback"):
		reports.failed = true
	if audit:
		if reference.has(step) and reference[step]!=bytes:
			reports.failed = true
		reference[step] = bytes
	return [stats.support_ns,elapsed,stats.get("support_affected",0),stats.get("support_checks",0),
		stats.get("support_bytes",0),state[0],state[1]]


func _sequence(mode: int, audit: bool) -> Array:
	var v := _fork(mode)
	var contacts := bake.feet()
	var rows := []
	var resumed: RivenVolume
	for i in TICKS.size():
		var row := _pass(v,i,contacts,audit)
		if row.is_empty():
			return []
		if mode==3 and not v.stats().has("shared_blocks"):
			reports.failed = true
		rows.append(row)
		if audit:
			if i==2:
				resumed = bake.grid.fork_delta(v.delta())
				if not resumed or resumed.delta()!=v.delta():
					reports.failed = true
					return []
				if mode==1:
					resumed.set_hierarchical_support(true)
				else:
					resumed.set_incremental_support(false)
			elif i>2:
				_pass(resumed,i,contacts,true)
	# Withdraw all ground contacts without a brush. Warm the original
	# configuration first so this also exercises cache invalidation.
	v = _fork(mode)
	_pass(v,0,contacts)
	rows.append(_pass(v,-1,[],audit))
	v = _fork(mode)
	_pass(v,0,contacts)
	rows.append(_pass(v,-2,contacts,audit))
	rows.append(_pass(v,-3,contacts,audit))
	if v.delta()!=intact:
		reports.failed = true
	if audit and (twin.delta()!=intact or bake.grid.delta()!=intact):
		reports.failed = true
	return rows


func _measure(trial: int) -> void:
	for i in MODES.size():
		var rows := _sequence(i,true)
		if i==0:
			for row in rows:
				reports.states.append(row.slice(5))
		await get_tree().process_frame
	for group in 6:
		var runs := [[],[],[],[]]
		for k in 4:
			var mode := (k+group+6*trial)%4
			runs[mode] = _sequence(mode,false)
			await get_tree().process_frame
		reports.groups.append(runs)


func _film(trial: int) -> void:
	var stage := Stage.new()
	add_child(stage)
	stage.setup(bake)
	var v := _fork(trial)
	Engine.max_physics_steps_per_frame = 1
	var contacts := bake.feet()
	for tick in STEPS:
		await get_tree().physics_frame
		var step := TICKS.find(tick)
		if step>=0:
			var row := _pass(v,step,contacts,true)
			if row.is_empty():
				return
			reports.states.append(row.slice(5))
			if step>0:
				stage.release(step-1,row[6]>0)
		stage.view(tick)
		if tick%3==0:
			await RenderingServer.frame_post_draw
			reports.drop.append(roundi(-1000.*stage.upper.position.y))
			_send(2*(tick/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	if twin.delta()!=intact or bake.grid.delta()!=intact:
		reports.failed = true


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	reports.trial = MODES[request.x]
	reports.platform = OS.get_name()
	reports.solver = get_world_3d().direct_space_state.get_class()
	var begin := Time.get_ticks_usec()
	if not bake.bake():
		reports.failed = true
	reports.bake_us = Time.get_ticks_usec()-begin
	reports.bytes = bake.payload.size()
	begin = Time.get_ticks_usec()
	if not bake.open(bake.payload):
		reports.failed = true
	reports.load_us = Time.get_ticks_usec()-begin
	if not reports.failed:
		var wrong: Array = bytes_to_var(bake.payload)
		wrong[0][0] += 1
		if bake.open(var_to_bytes(wrong)):
			reports.failed = true
		twin = bake.grid.fork_edit()
		intact = twin.delta()
		reports.instance_bytes = intact.size()
		reports.samples = bake.grid.solid_count()
		if request.y==1:
			await _film(request.x)
		else:
			await _measure(request.x)
	_send(-1,JSON.stringify(reports).to_utf8_buffer())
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
