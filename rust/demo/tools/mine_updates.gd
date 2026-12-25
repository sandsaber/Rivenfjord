extends "res://tools/shift_lab.gd"
## All pages start resident. Publication, the 30 Hz water solver and Jolt
## clearance checks use the same path for all three edit policies.
const POLICIES := ["full","independent","shared","dispatch"]
const ORDERS := [[0,1,2],[1,2,0],[2,0,1],[0,2,1],[2,1,0],[1,0,2]]
const REPLICAS := 32
const BRUSHES := {
	12:[Vector3i(6,1,22),Vector3i(10,7,24)],
	24:[Vector3i(6,1,31),Vector3i(10,7,33)],
	48:[Vector3i(5,1,16),Vector3i(11,7,17)],
	60:[Vector3i(5,1,15),Vector3i(11,7,16)],
	62:[Vector3i(5,1,15),Vector3i(11,7,16)],
	150:[Vector3i(3,1,47),Vector3i(5,9,49)],
	300:[Vector3i(11,4,47),Vector3i(13,5,49)],
	346:[Vector3i(15,1,36),Vector3i(16,8,44)],
	362:[Vector3i(15,1,36),Vector3i(17,8,44)],
	396:[Vector3i(3,1,79),Vector3i(5,9,81)],
	422:[Vector3i(11,1,79),Vector3i(13,9,81)],
	458:[Vector3i(15,1,68),Vector3i(17,8,76)]
}


func _batch_cost(policy: int) -> Array:
	var worlds: Array[RivenMineStream] = []
	for i in REPLICAS:
		var world := RivenMineStream.new()
		world.focus(0,true)
		worlds.append(world)
	var times := []
	for brush in BRUSHES.values():
		var count := 0
		var start := Time.get_ticks_usec()
		for world in worlds:
			count += world.dig_tracked(brush[0],brush[1],policy)
		times.append([Time.get_ticks_usec()-start,count])
	return times


func _dispatch() -> void:
	# The CPU-only trial skips setup(), which normally parents the camera.
	camera.free()
	report.cycles = []
	for p in 3:
		_batch_cost(p)
		await get_tree().process_frame
	for order in ORDERS:
		var cycle := []
		for p in order:
			cycle.append([p,_batch_cost(p)])
			await get_tree().process_frame
		report.cycles.append(cycle)


func _geometry() -> String:
	# Audit the published surfaces and the actual Jolt input, outside timing.
	var digest := HashingContext.new()
	digest.start(HashingContext.HASH_SHA256)
	for id in 16:
		var body: StaticBody3D = pages[id].get_child(0)
		var mesh: ArrayMesh = body.get_child(0).mesh
		var shape: ConcavePolygonShape3D = body.get_child(1).shape
		for i in mesh.get_surface_count():
			digest.update(var_to_bytes(mesh.surface_get_arrays(i)))
		digest.update(shape.get_faces().to_byte_array())
	return digest.finish().hex_encode()


func _track(t: int) -> void:
	# Keep the front frame behind the lens during each failure.
	var first := smoothstep(68.,148.,t)
	var next := smoothstep(374.,410.,t)
	var side := smoothstep(330.,352.,t)-smoothstep(370.,394.,t)
	side += smoothstep(446.,474.,t)
	var z := 5.8+13.4*first+12.8*next
	var lift := 1.-smoothstep(80.,152.,t)+sin(next*PI)
	var target := Vector3(3.2+side*2.9,1.42,z-2.9*side)
	camera.position = Vector3(3.2+.65*cos(.035*t)+lift*3.+side*2.,2.55+lift*6.+side*6.4,z+2.72)
	camera.look_at(target)


func _replay(policy: int, film: bool) -> bool:
	var start := Time.get_ticks_usec()
	setup()
	camera.fov = 66.
	if not _sync(0,true):
		return false
	report.cold_us = Time.get_ticks_usec()-start
	report.audit = []
	_track(0)
	for i in 12:
		await RenderingServer.frame_post_draw
	var previous := Time.get_ticks_usec()
	for frame in 240:
		await get_tree().physics_frame
		var t := 2*(frame+1)
		var before := rebuilt
		var count := 0
		var mask := 0
		var edit := 0
		var publish := 0
		start = Time.get_ticks_usec()
		for step in [t-1,t]:
			if BRUSHES.has(step):
				var brush: Array = BRUSHES[step]
				var now := Time.get_ticks_usec()
				count = mine.dig(brush[0],brush[1]) if policy<0 else mine.dig_tracked(brush[0],brush[1],policy)
				edit = Time.get_ticks_usec()-now
				mask = mine.dirty_pages()
				now = Time.get_ticks_usec()
				if count<0 or not _publish():
					return false
				publish = Time.get_ticks_usec()-now
			if not _step():
				return false
			report.live.append(Array(last))
		_display()
		_track(t)
		var work := Time.get_ticks_usec()-start
		await RenderingServer.frame_post_draw
		var done := Time.get_ticks_usec()
		report.frames.append([t,count,mask,rebuilt-before,edit,publish,work,done-previous])
		previous = done
		if film:
			if BRUSHES.has(t) or t in [312,328,434,450,480]:
				report.audit.append([t,_geometry(),Store.digest(mine)])
			_send(2*frame,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		if t in [10,14,26,46,50,64,146,154,302,330,344,348,364,394,424,450,460,478]:
			var location := 23 if t<20 else (32 if t<40 else 16)
			if t>=146:
				location = 48 if t<344 else (40 if t<394 else (80 if t<460 else 72))
			_probe(t,location,location in [40,72],done)
	report.final_state = Store.digest(mine)
	return clock==480


func _start() -> void:
	var request := await _request()
	if request.x<0 or request.x>=POLICIES.size():
		get_tree().quit(2)
		return
	socket.put_u32(OS.get_process_id())
	report.trial = POLICIES[request.x]
	report.platform = OS.get_name()
	report.solver = get_world_3d().direct_space_state.get_class()
	if request.x==3:
		await _dispatch()
	else:
		report.failed = not await _replay(request.x,request.y==1)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(report.failed))
