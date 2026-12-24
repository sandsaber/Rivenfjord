extends Node3D
## Run the authored seam control, dense reference and hybrid in the same Jolt space.
const Bake = preload("res://tools/room_bake.gd")
const Stage = preload("res://tools/hybrid_room_stage.gd")
const MODES := ["authored","voxel","hybrid"]
const ORDERS := [[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]]
const TICKS := [27,54,81,114,147,219,252,282,312,326]
const STEPS := 438
const COMMANDS := [
	[0,1],[0,2],[0,3],
	[4,-3,12,17,4],
	[1,-6,0,16,6,16,19],
	[2,-6,0,16,6,8,19],
	[1,-6,0,16,6,16,19],
	[1,10,19,16,16,20,19],
	[0,0],[4,-12,11,17,3]]
var socket := StreamPeerTCP.new()
var bake := Bake.new()
var asset := RivenHybridRoom.new()
var twin: RivenHybridRoom
var intact: PackedInt32Array
var report := {"failed":false,"groups":[],"frames":[],"audit":[],"drop":[]}
var reference := []
var stage: Stage


func _ready() -> void:
	_start.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		report.failed = true
		push_error(label)


func _bake() -> bool:
	var start := Time.get_ticks_usec()
	if not bake.bake() or not bake.open(bake.payload):
		return false
	report.source_us = Time.get_ticks_usec()-start
	report.source_bytes = bake.payload.size()
	var rows := PackedInt32Array()
	for id in Bake.WALLS+["deck","loft_front","loft_east","loft_back","loft_west","cap"]:
		var b := bake.bounds(id)
		for p in [b.position,b.end]:
			for axis in 3:
				rows.append(roundi(p[axis]/Bake.PITCH))
	start = Time.get_ticks_usec()
	report.template_bytes = asset.bake_bounds(rows)
	report.prepare_us = Time.get_ticks_usec()-start
	if report.template_bytes<=0:
		return false
	twin = asset.instance(2)
	intact = twin.partition()
	return intact.size()==bake.grid.solid_count() and intact.size()==20448 and intact.count(1)==20448


func _fresh() -> void:
	if stage:
		stage.free()
	stage = Stage.new()
	add_child(stage)
	stage.arrange(bake)


func _check_modes() -> void:
	for mode in 3:
		var room := asset.instance(mode)
		var commands := []
		var stats := []
		for i in COMMANDS.size():
			var cmd := PackedInt32Array(COMMANDS[i])
			commands.append(cmd)
			var row := room.change(i,cmd)
			_check(row.size()==12 and room.accept(row[0]),"Invalid room ticket")
			var snapshot := room.partition()
			var state := [snapshot,row.slice(3,6),row.slice(8),room.member_boxes(0)]
			if mode==1:
				reference.append(state)
			elif mode==2:
				_check(reference[i]==state,"Different occupancy, support, sections or collision")
			if i==5:
				var save := var_to_bytes(commands)
				var start := Time.get_ticks_usec()
				var restored := asset.instance(mode)
				var replay: Array = bytes_to_var(save)
				for k in replay.size():
					var step := restored.change(k,replay[k])
					_check(restored.accept(step[0]),"Replay rejected")
				var elapsed := Time.get_ticks_usec()-start
				_check(snapshot==restored.partition() and state[3]==restored.member_boxes(0),"Replay drift")
				stats = [save.size(),elapsed]
				for j in range(i+1,COMMANDS.size()):
					var step := restored.change(j,PackedInt32Array(COMMANDS[j]))
					_check(restored.accept(step[0]),"Replay continuation rejected")
				stats.append(restored.partition())
		_check(stats.pop_back()==room.partition(),"Restore changed later release")
		for last in 4:
			room = asset.instance(mode)
			for k in 4:
				var id := (last+k+1)%4
				var row := room.change(k,PackedInt32Array([0,id]))
				_check(room.accept(row[0]) and ((row[5]&16)!=0)==(k==3),"Wrong last wall")
			room = asset.instance(mode)
			var lost := room.change(0,PackedInt32Array([3,0]))
			_check(lost[3]==20448 and lost[4]==0 and room.accept(lost[0]),"Stale terrain support")
		report.audit.append(stats)
	reference.clear()


func _delayed() -> void:
	_fresh()
	var room := asset.instance(2)
	await get_tree().physics_frame
	var first := room.change(0,PackedInt32Array(COMMANDS[3]))
	var old := stage.replacement(room.member_boxes(0))
	var next := room.change(1,PackedInt32Array(COMMANDS[4]))
	var ready := stage.replacement(room.member_boxes(0))
	await get_tree().physics_frame
	_check(not stage.path_clear(0.) and not stage.ray_clear(0.),"Old wall went away early")
	_check(room.accept(next[0]),"Fresh door rejected")
	stage.commit_wall(ready)
	_check(not room.accept(first[0]) and not room.accept(next[0]),"A stale result overwrote a newer one")
	for node in old[0]:
		node.free()
	await get_tree().physics_frame
	_check(stage.path_clear(0.) and stage.ray_clear(0.) and not stage.path_clear(1.47),"Late door blocked")
	var start := Time.get_ticks_usec()
	for i in 128:
		_check(stage.path_clear(0.) and not stage.path_clear(1.47),"Idle query changed")
	report.sweeps_us = Time.get_ticks_usec()-start


func _hit(room: RivenHybridRoom, index: int) -> Array:
	var cmd := PackedInt32Array(COMMANDS[index])
	var begin := Time.get_ticks_usec()
	var row := room.change(index,cmd)
	var solve := Time.get_ticks_usec()-begin
	if row.size()!=12:
		_check(false,"Missing fracture response")
		return []
	var job := []
	if row[2]:
		_check(row[2]==1,"Unexpected changed member")
		job = stage.replacement(room.member_boxes(0))
	if not room.accept(row[0]):
		_check(false,"Stale publication")
		return []
	if not job.is_empty():
		stage.commit_wall(job)
	if cmd[0]==0:
		_check((row[5]&(1<<cmd[1]))!=0,"Seam left the wall attached")
		stage.release(cmd[1],(row[5]&16)!=0)
	if index==9:
		var wall := stage.bearings[0]
		_check(not wall.freeze and wall.linear_velocity.length()>.1,"Second hit missed motion")
		wall.apply_impulse(Vector3(185,30,0),wall.global_basis*Vector3(-1,.125,0))
	var elapsed := Time.get_ticks_usec()-begin
	var mass := 0.
	for wall in stage.bearings:
		mass += wall.mass
	return [solve,elapsed,Array(row.slice(1)),roundi(1000.*mass),int(not stage.upper.freeze)]


func _passage(index: int,mode: int) -> bool:
	var clear := stage.path_clear(0.)
	var expected := mode!=0 and index in [4,6,7]
	_check(clear==expected and stage.ray_clear(0.)==expected and not stage.path_clear(1.47)
			and not stage.ray_clear(1.47),"Unexpected passage at %d/%d" % [mode,index])
	return clear


func _sequence(mode: int) -> Array:
	_fresh()
	var begin := Time.get_ticks_usec()
	var room := asset.instance(mode)
	var creation := Time.get_ticks_usec()-begin
	await get_tree().physics_frame
	_check(not stage.path_clear(0.),"Initial wall missing")
	var events := []
	for i in COMMANDS.size():
		var start := Time.get_ticks_usec()
		var result := _hit(room,i)
		if report.failed:
			return []
		await get_tree().physics_frame
		var clear := _passage(i,mode) if i<8 else false
		events.append([Time.get_ticks_usec()-start,clear,result])
	return [creation,events]


func _measure(trial: int) -> void:
	_check_modes()
	await _delayed()
	if report.failed:
		return
	for i in 3:
		await _sequence(i)
	for k in 6:
		var order: Array = ORDERS[(k+trial*2)%6]
		var runs := [[],[],[]]
		for mode in order:
			runs[mode] = await _sequence(mode)
			if report.failed:
				return
		report.groups.append([order,runs])


func _film(mode: int) -> void:
	_fresh()
	var room := asset.instance(mode)
	var last := -1
	for tick in STEPS:
		await get_tree().physics_frame
		if last>=0 and last<8 and tick==TICKS[last]+1:
			_passage(last,mode)
		var i := TICKS.find(tick)
		if i>=0:
			last = i
			var result := _hit(room,i)
			report.frames.append([tick,result])
		stage.advance(tick)
		if tick%3==0:
			await RenderingServer.frame_post_draw
			report.drop.append(roundi(-stage.upper.position.y*1000.))
			_send(2*(tick/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	report.crossed = stage.crossed
	report.stopped = stage.stopped
	_check(stage.crossed==(mode!=0) and stage.stopped==(mode==0),"Cart traversal disagreed with Jolt sweep")


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	Engine.max_physics_steps_per_frame = 1
	report.trial = MODES[request.x]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	var start := Time.get_ticks_usec()
	var table := RivenHybridRoom.bond_controls()
	report.bond_us = Time.get_ticks_usec()-start
	report.bonds = Array(table)
	if not _bake():
		report.failed = true
	elif request.y==1:
		await _film(request.x)
	else:
		await _measure(request.x)
	_check(twin!=null and twin.partition()==intact,"Shared template changed")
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
