extends "res://mine/mine.gd"
## Walkable surface and light checks are outside the measured camera runs.
const FRAMES := 70
var socket := StreamPeerTCP.new()


func _send(index: int, data: PackedByteArray) -> void:
	socket.put_32(index)
	socket.put_u32(data.size())
	if socket.put_data(data)!=OK:
		get_tree().quit(2)


func _route_checks() -> void:
	await get_tree().physics_frame
	var space := get_world_3d().direct_space_state
	var shape := CapsuleShape3D.new()
	shape.height = 1.8
	shape.radius = .34
	var query := PhysicsShapeQueryParameters3D.new()
	query.shape = shape
	query.collision_mask = 15
	var paths := {}
	for name_id in layout.paths:
		var curve: Curve3D = layout.paths[name_id]
		var count := ceili(curve.get_baked_length()/.48)
		var bad := []
		var narrow := []
		var reachable: Array[int] = [-3,-2,-1,0,1,2,3]
		var minimum := INF
		for i in count+1:
			var s := curve.get_baked_length()*i/count
			var pose := Layout.frame(curve,s)
			for y in [.6,1.7]:
				var p: Vector3 = pose.origin+Vector3.UP*y
				minimum = minf(minimum,world.field.sdf_at(p.x,p.y,p.z))
			var options: Array[int] = []
			for k in range(-3,4):
				var p := pose.origin+pose.basis.x*k*.46
				var ground := space.intersect_ray(PhysicsRayQueryParameters3D.create(
					p+Vector3.UP*.43,p-Vector3.UP*.74,15))
				if ground.is_empty() or ground.normal.y<.64:
					continue
				query.transform = Transform3D(Basis.IDENTITY,ground.position+Vector3.UP*1.07)
				if space.intersect_shape(query,1).is_empty():
					options.append(k)
			if options.is_empty():
				bad.append(snappedf(s,.01))
			var next: Array[int] = []
			for k in options:
				if k in reachable or k-1 in reachable or k+1 in reachable:
					next.append(k)
			if next.is_empty():
				narrow.append(snappedf(s,.01))
				reachable.assign(options if options else [-3,-2,-1,0,1,2,3])
			else:
				reachable = next
		paths[name_id] = {"samples":count+1,"sdf":minimum,"blocked":bad.size(),"gaps":narrow.size()}
		print("MINE WALK ",name_id," sdf=",minimum," blocked=",bad," gaps=",narrow)
	report.walk = paths


func _entrance() -> void:
	_home()
	for i in 148:
		await get_tree().physics_frame
		elapsed += get_physics_process_delta_time()
		_walk(Vector2.UP,get_physics_process_delta_time())
	report.entry = START.x-camera.global_position.x
	report.grounded = player.is_on_floor() and inside
	_shot(3,.45)
	var energy := []
	for state in [false,true]:
		light_on = state
		_shot(3,.45)
		await RenderingServer.frame_post_draw
		var frame := get_viewport().get_texture().get_image()
		frame.resize(32,18,Image.INTERPOLATE_LANCZOS)
		var total := 0.
		for x in range(8,24):
			for y in range(4,14):
				total += frame.get_pixel(x,y).get_luminance()
		energy.append(total/160.)
	report.lamp_delta = energy[1]-energy[0]
	print("MINE ENTRY ",report.entry," grounded=",report.grounded," lamp=",report.lamp_delta)


func _measure(index: int) -> void:
	_shot(index,0.)
	for j in 9:
		await RenderingServer.frame_post_draw
		await get_tree().process_frame
	var frames := []
	var started := Time.get_ticks_usec()
	var last := started
	var minimum := INF
	var meshes: int = world.terrain.get_statistics().meshes_built
	while last-started<2500000:
		_shot(index,(last-started)/2500000.)
		await RenderingServer.frame_post_draw
		var now := Time.get_ticks_usec()
		frames.append(now-last)
		last = now
		var p := camera.global_position
		minimum = minf(minimum,world.field.sdf_at(p.x,p.y,p.z))
		await get_tree().process_frame
	var changes: int = world.terrain.get_statistics().meshes_built-meshes
	report.runs.append({"shot":index,"frames":frames,"clearance":minimum,"rebuilt":changes})
	print("MINE SHOT ",index," frames=",frames.size()," clearance=",minimum," changes=",changes)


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


func _begin() -> void:
	var request := await _request()
	if request.x<0:
		return
	var film := request.y==1
	if not await _setup():
		get_tree().quit(1)
		return
	await _route_checks()
	await _entrance()
	var preview := OS.has_environment("RV_MINE_SCOUT")
	if not preview:
		for index in TITLES.size():
			await _measure(index)
	if film:
		var count := 4 if preview else FRAMES
		for i in TITLES.size():
			for j in count:
				_shot(i,float(j)/(count-1))
				await RenderingServer.frame_post_draw
				_send(2*(i*count+j),get_viewport().get_texture().get_image().save_jpg_to_buffer(.92))
				await get_tree().process_frame
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	world.stop(0)
