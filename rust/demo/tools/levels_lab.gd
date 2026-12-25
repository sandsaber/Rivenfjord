extends "res://mine/levels.gd"
const MODES := ["sealed","cascade","interrupt","resume"]
const LAB_SAVE := "user://levels-probe"
const STOP := 87
var socket := StreamPeerTCP.new()
var report := {"rows":[],"samples":[],"markers":{},"rays":[]}


func _ready() -> void:
	_start.call_deferred()


func _digest() -> String:
	var sha := HashingContext.new()
	sha.start(HashingContext.HASH_SHA256)
	sha.update(world.snapshot())
	return sha.finish().hex_encode()


func _view() -> void:
	var first := smoothstep(0.,39.,tick)-smoothstep(102.,180.,tick)
	var second := smoothstep(180.,257.,tick)-smoothstep(322.,428.,tick)
	var close := first+second
	var centre := Vector3(8.-3.8*first+3.7*second,6.65+2.6*first-2.6*second,3.)
	camera.position = centre+Vector3(sin(tick*.012)*3.,3.2+close*.25,20.8-9.2*close)
	camera.look_at(centre)


func _depth(level: int) -> int:
	var x := 3.78 if level==0 else 12.28
	var from := Vector3(x,_height(level)+1.,4.31)
	var query := PhysicsRayQueryParameters3D.create(from,from-Vector3.UP*2.5,2<<level)
	var result := get_world_3d().direct_space_state.intersect_ray(query)
	if result.is_empty():
		return -1
	return roundi((_height(level)-result.position.y)*1000.)


func _run(mode: int, film: bool) -> bool:
	if mode==3:
		if not _load(LAB_SAVE) or tick!=STOP:
			return false
		report.loaded = _digest()
	if not _setup():
		return false
	_view()
	for i in 5:
		await get_tree().physics_frame
	var frame := 0
	var prior := Time.get_ticks_usec()
	while tick<(STOP if mode==2 else 600):
		var begin := Time.get_ticks_usec()
		var solver := 0
		for i in 3:
			var t := tick+1
			if t==30 or (t==72 and mode!=0):
				if not _hit(0,Vector2i(6,8)):
					return false
			if t==243 or (t==285 and mode!=0):
				if not _hit(1,Vector2i(23,8)):
					return false
			var start := Time.get_ticks_usec()
			if not _step():
				return false
			solver += Time.get_ticks_usec()-start
			report.rows.append(Array(state))
		_display()
		_view()
		var cost := Time.get_ticks_usec()-begin
		if film:
			if OS.get_name()=="macOS":
				RenderingServer.force_draw(false,1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(2*frame,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		frame += 1
		await get_tree().physics_frame
		var now := Time.get_ticks_usec()
		report.samples.append([tick,solver,cost,now-prior,jets.visible_instance_count])
		if tick in [3,30,72,87,90,102,243,285,300,315,600]:
			report.rays.append([tick,_depth(0),_depth(1)])
			report.markers[str(tick)] = _digest()
		prior = Time.get_ticks_usec()
	if mode==2:
		if not _save(LAB_SAVE):
			return false
		report.staged = true
	return true


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	report.trial = MODES[request.x]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	report.failed = not await _run(request.x,request.y==1)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	if report.get("staged",false):
		while socket.get_status()==StreamPeerTCP.STATUS_CONNECTED:
			socket.poll()
			OS.delay_msec(10)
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
