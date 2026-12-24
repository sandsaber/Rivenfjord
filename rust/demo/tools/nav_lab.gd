extends "res://tools/walk_lab.gd"
## Recorded Jolt poses are common input. The live route field runs on each device.
const ROOM_TRACE := ""
const WIDTH := 21
const PITCH := 1.1
const STEP_US := 500000
const SAMPLES := 100
const CASES := [1,-1,-10,10,50,-50,-100,100] # negative means collapse
var field := RivenCrowdGrid.new()
var panels: Array[MeshInstance3D] = []
var motion: Array = []
var angles := PackedFloat32Array()
var distance := PackedFloat32Array()
var falling := false
var balanced := false


func _room() -> void:
	var rows = JSON.parse_string(ROOM_TRACE)
	var origin := Transform3D.IDENTITY
	for row in rows:
		var frame: Array[Transform3D] = []
		for pose in row:
			var q := Quaternion(pose[3],pose[4],pose[5],pose[6]).normalized()
			frame.append(Transform3D(Basis(q),Vector3(pose[0],pose[1],pose[2])))
		if motion.is_empty():
			origin = frame[2].affine_inverse()
		for j in 3:
			frame[j] = origin*frame[j]
		motion.append(frame)
	var finish := StandardMaterial3D.new()
	finish.vertex_color_use_as_albedo = true
	finish.vertex_color_is_srgb = true
	var kind: int = town._kinds[117]
	for j in [1,3,4]:
		var part := MeshInstance3D.new()
		part.mesh = Crowd.Art.new().upper_room(kind) if j==4 else Crowd.Art.new().fragment(kind,j,false)
		part.material_override = finish
		panels.append(part)
		city.add_child(part)


func _building(seconds: float) -> void:
	_move_room(seconds,Square.CENTRE,0)


func _move_room(seconds: float, base: Vector3, offset: int) -> void:
	var frame := clampf((seconds-.5)*20.+1.,0.,motion.size()-1.) if falling else 0.
	var at := floori(frame)
	for j in 3:
		var start: Transform3D = motion[at][j]
		var pose := start.interpolate_with(motion[mini(at+1,motion.size()-1)][j],frame-at)
		if j<2:
			pose.basis = pose.basis.scaled_local(Vector3(1.,2.55/2.32,1.))
		pose.origin += base
		panels[offset+j].transform = pose


func _configure(closed: bool) -> bool:
	var blocked := PackedByteArray()
	blocked.resize(WIDTH*18)
	var exits := PackedInt32Array()
	for col in WIDTH:
		exits.append(col)
		var x := absi(col-10)
		if x<=6 and (closed or x>=2):
			for row in range(5,12):
				blocked[row*WIDTH+col] = 1
	return field.configure(WIDTH,blocked,exits)


func _start_people(n: int) -> void:
	crowd.select(n,true)
	crowd.material.set_shader_parameter("seconds",0.)
	angles.resize(n)
	angles.fill(PI)
	distance.resize(n)
	distance.fill(0.)


func _point(cell: int) -> Vector3:
	return Vector3(cell%WIDTH-10,0,cell/WIDTH-8)*PITCH


func _marker(_index: int) -> float:
	return 1.


func _pose(a: Array, b: Array, fraction: float) -> void:
	for i in a.size():
		var mesh: MultiMesh = crowd.batches[i%crowd.batches.size()]
		var slot := i/crowd.batches.size()
		if b[i]<0:
			mesh.set_instance_transform(slot,Transform3D(Basis.IDENTITY,Vector3.DOWN*100.))
			continue
		var start := _point(a[i])
		var delta := _point(b[i])-start
		var yaw := atan2(delta.x,delta.z) if a[i]!=b[i] else angles[i]
		var facing := lerp_angle(angles[i],yaw,smoothstep(0.,.45,fraction))
		var height := crowd.routes[i].w
		var phase := (distance[i]+fraction*delta.length())/(1.2*height)
		mesh.set_instance_custom_data(slot,Color(0.,fposmod(phase+i*.618,1.),float(i),_marker(i)))
		mesh.set_instance_transform(slot,Transform3D(Basis(Vector3.UP,facing).scaled(Vector3.ONE*height),
			start+delta*fraction))


func _finish_step(a: Array, b: Array) -> void:
	for i in a.size():
		if b[i]>=0 and b[i]!=a[i]:
			var direction := _point(b[i])-_point(a[i])
			angles[i] = atan2(direction.x,direction.z)
			distance[i] += PITCH


func _camera_at(t: float) -> void:
	var pull := smoothstep(.5,4.,t)
	var eye := Vector3(7,11,17).lerp(Vector3(6,25,10),pull)
	var target := Vector3(0,1.4,2.7).lerp(Vector3(0,0,.4),pull)
	city.explorer.place(Square.CENTRE+eye,Square.CENTRE+target)
	city.atmosphere.follow(city.explorer.camera.global_position)


func _next(a: Array) -> Array:
	var positions := PackedInt32Array()
	for cell in a:
		if cell>=WIDTH:
			positions.append(cell)
	var result := field.advance_balanced(positions) if balanced else field.advance(positions)
	if result.size()!=positions.size():
		return []
	var b := []
	var k := 0
	for cell in a:
		if cell>=WIDTH:
			b.append(result[k])
			k += 1
		else:
			b.append(-1)
	return b


func _trial(spec: int) -> void:
	var n := absi(spec)
	falling = spec<0
	_start_people(n)
	var a := []
	for i in n:
		a.append((13+i/WIDTH)*WIDTH+(10+i*8)%WIDTH)
	_building(0.)
	_camera_at(0.)
	_pose(a,a,0.)
	for j in 8:
		await RenderingServer.frame_post_draw
		await get_tree().process_frame
	var trace := [a]
	var planning := []
	var spans := []
	var uploads := 0
	var built: int = city.terrain.get_statistics().meshes_built
	var started := Time.get_ticks_usec()
	var last := started
	var step := 0
	while a.any(func(cell): return cell>=WIDTH):
		if step>=100:
			_error("Pedestrian queue stalled")
			return
		var before := Time.get_ticks_usec()
		if step==0 or (step==1 and falling):
			if not _configure(step>0):
				_error("Invalid square")
				return
		var b := _next(a)
		if b.is_empty():
			_error("No exit from current cells")
			return
		planning.append(Time.get_ticks_usec()-before)
		trace.append(b)
		while last-started<(step+1)*STEP_US:
			var t := (last-started)*.000001
			_pose(a,b,clampf(t*2.-step,0.,1.))
			_building(t)
			_camera_at(t)
			await RenderingServer.frame_post_draw
			var now := Time.get_ticks_usec()
			spans.append(now-last)
			last = now
			uploads += int(city.terrain.get_statistics().render_uploads)
			await get_tree().process_frame
		_finish_step(a,b)
		a = b
		step += 1
	var changes: int = city.terrain.get_statistics().meshes_built-built
	report.runs.append({"spec":spec,"balanced":balanced,"trace":trace,"planning":planning,"frames":spans,
		"meshes":changes,"uploads":uploads,"drop":motion[0][2].origin.y-motion.back()[2].origin.y if falling else 0.})
	print("ROUTES ",spec," balanced=",balanced," steps=",step," frames=",spans.size()," uploads=",uploads)


func _record(index: int, row: Dictionary, duration := 0.) -> void:
	_start_people(absi(row.spec))
	falling = row.spec<0
	var steps: int = row.trace.size()-1
	var current := 0
	for i in SAMPLES:
		# Two seconds at real speed, then sample the whole remaining evacuation.
		var t := i*.05 if i<40 else lerpf(2.,maxf(duration,steps*.5),(i-40)/59.)
		var target := mini(steps-1,floori(t*2.))
		while current<target:
			_finish_step(row.trace[current],row.trace[current+1])
			current += 1
		if t>steps*.5:
			crowd.select(0,true)
		else:
			_pose(row.trace[current],row.trace[current+1],t*2.-current)
		_building(t)
		_camera_at(t)
		await RenderingServer.frame_post_draw
		_send(2*(index*SAMPLES+i),get_viewport().get_texture().get_image().save_jpg_to_buffer(.86))
		await get_tree().process_frame


func _run() -> void:
	actor.free()
	castle.free()
	pool.free()
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return
	var until := Time.get_ticks_msec()+12000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until or socket.get_status()==StreamPeerTCP.STATUS_ERROR:
			get_tree().quit(2)
			return
		await get_tree().process_frame
	socket.get_u8()
	film = socket.get_u8()==1
	var compare := OS.get_cmdline_user_args().has("--compare-flow")
	report = {"platform":OS.get_name(),"trial":"flow" if compare else "routes","runs":[],"errors":[]}
	if not await _start_city(true):
		_error("Town did not settle")
		city.stop(1)
		return
	_room()
	for i in CASES.size():
		var first := i%2==1
		for policy in ([first,not first] if compare else [false]):
			balanced = policy
			await _trial(CASES[i])
			if not report.errors.is_empty():
				city.stop(1)
				return
	if film and compare:
		var pair := 0
		for i in range(0,report.runs.size(),2):
			var a: Dictionary = report.runs[i]
			var b: Dictionary = report.runs[i+1]
			if a.spec>0:
				continue
			var end := (maxi(a.trace.size(),b.trace.size())-1)*.5
			await _record(pair,b if a.balanced else a,end)
			await _record(pair+1,a if a.balanced else b,end)
			pair += 2
	elif film:
		for i in report.runs.size():
			await _record(i,report.runs[i])
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	city.stop(int(not report.errors.is_empty()))
