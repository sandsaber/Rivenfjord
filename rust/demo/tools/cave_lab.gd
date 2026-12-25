extends "res://mine/cave.gd"
const MODES := ["resident","stream","interrupt","resume"]
const LAB := "user://rift-probe.bin"
const STOP := 64
var socket := StreamPeerTCP.new()
var report := {"rows":[],"samples":[],"rays":[]}


func _ready() -> void:
	_start.call_deferred()


func _digest() -> String:
	var sha := HashingContext.new()
	sha.start(HashingContext.HASH_SHA256)
	sha.update(world.snapshot())
	return sha.finish().hex_encode()


func _row() -> Array:
	var upper := world.measure(Vector3i(0,15,0),SIZE)
	var shaft := world.measure(Vector3i(31,8,2),Vector3i(33,15,6))
	var lower := world.measure(Vector3i(20,0,0),Vector3i(43,8,6))
	var pocket := world.measure(Vector3i(43,0,0),Vector3i(44,8,6))
	var side := world.measure(Vector3i(48,0,0),Vector3i(64,12,6))
	var path := world.region(Vector3i(31,16,5))==world.region(Vector3i(31,3,5))
	return [tick,upper[0],shaft[0],lower[0],lower[1],pocket[0],side[0],world.regions(),int(path),_digest()]


func _ray(x: float) -> int:
	var query := PhysicsRayQueryParameters3D.create(Vector3(x,9.,2.77),Vector3(x,.1,2.77),2)
	var hit := get_world_3d().direct_space_state.intersect_ray(query)
	return -1 if hit.is_empty() else roundi(hit.position.y*1000.)


func _run(mode: int, film: bool) -> bool:
	full = mode==0
	if mode==3:
		if not _load(LAB) or tick!=STOP:
			return false
		report.loaded_digest = _digest()
	_setup()
	if not _focus(16.):
		return false
	_display()
	for i in 6:
		await get_tree().physics_frame
	var frame := 0
	var prior := Time.get_ticks_usec()
	while tick < (STOP if mode==2 else 600):
		var solve := 0
		var prev := loaded
		var target := tick+2
		var pan := smoothstep(210.,278.,target)-smoothstep(292.,360.,target)
		pan += smoothstep(384.,446.,target)-smoothstep(456.,528.,target)
		if not _focus(16.+20.6*pan):
			return false
		for i in 2:
			var t := tick+1
			if t==30 and _edit(Vector3i(31,8,2),Vector3i(33,14,6),false)!=48:
				return false
			if t in [60,100,180] and _edit(Vector3i(31,14,2),Vector3i(33,15,6),t==100)!=8:
				return false
			var start := Time.get_ticks_usec()
			if world.advance(tick)!=t:
				return false
			solve += Time.get_ticks_usec()-start
			tick = t
			report.rows.append(_row())
		_display(.64*(smoothstep(14.,55.,tick)-smoothstep(112.,160.,tick))+.24*pan)
		if film:
			if OS.get_name()=="macOS":
				RenderingServer.force_draw(false,1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(2*frame,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		frame += 1
		await get_tree().physics_frame
		var now := Time.get_ticks_usec()
		var mask := 0
		for id in pages:
			mask |= 1<<id
		report.samples.append([tick,solve,now-prior,mask,loaded-prev,evicted])
		if tick in [2,30,60,64,100,180,280,360,450,528,600]:
			report.rays.append([tick,_ray(15.75),_ray(16.25)])
		prior = Time.get_ticks_usec()
	if mode==2:
		if not _save(LAB):
			return false
		report.staged = true
	return true


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	socket.put_u32(OS.get_process_id())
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
