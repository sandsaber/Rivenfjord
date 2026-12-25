extends "res://mine/haul.gd"
## Capture and timing use separate launches of the same 60 Hz replay.
var socket := StreamPeerTCP.new()
var rows := []
var clearance := []


func _ready() -> void:
	set_physics_process(false)
	set_process_input(false)
	_start.call_deferred()


func _probe() -> void:
	var probe := PhysicsShapeQueryParameters3D.new()
	probe.shape = cart.get_child(1).shape
	probe.transform = Transform3D(Basis.IDENTITY,Vector3(3.2,1.105,28.))
	probe.motion = Vector3.BACK*6.
	probe.collision_mask = cart.collision_mask
	var sweep := get_world_3d().direct_space_state.cast_motion(probe)
	clearance.append([tick,sweep[0]])


func _run(film: bool) -> bool:
	if not depart():
		return false
	for i in 30:
		await get_tree().physics_frame
		if player:
			player.velocity = Vector3.DOWN
			player.move_and_slide()
	await RenderingServer.frame_post_draw
	var previous := Time.get_ticks_usec()
	for i in END:
		await get_tree().physics_frame
		var start := Time.get_ticks_usec()
		var attach := attach_us
		if not advance_route():
			return false
		var total := Time.get_ticks_usec()-start
		if cart and tick in [342,470]:
			_probe()
		var foot := roundi(player.position.z*1000.) if player else 0
		var wagon := roundi(cart.position.z*1000.) if cart else 0
		var grounded := player.is_on_floor() and absf(player.position.y-.164)<.01 if player else true
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		rows.append([tick,foot,wagon,grounded,contact,resident,loaded,evicted,attach_us-attach,
			stream_us,motion_us,edit_us,total,now-previous,roundi(camera.position.z*1000.)])
		previous = now
		if film and i%3==0:
			_send(2*(i/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
	return true


func _start() -> void:
	var request := await _request()
	if request.x<0 or request.x>=MODES.size():
		get_tree().quit(2)
		return
	mode = MODES[request.x]
	var ok := await _run(request.y==1)
	var report := {"trial":mode,"platform":OS.get_name(),"failed":not ok,
		"solver":get_world_3d().direct_space_state.get_class(),"rows":rows,"clearance":clearance}
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not ok))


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
