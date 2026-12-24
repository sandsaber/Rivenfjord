extends "res://tools/nav_lab.gd"
## Match two policies on the same pair of collapses and individual market destinations.
const COLS := 45
const ROWS := 54
const PEOPLE := [1,10,50,100,1000]
const SHOTS_PER_TRIP := 90
const WINDOW := 8000000
const GATES := [Vector2i(22,25),Vector2i(15,12)]
const CUTS := [1,11]
const COLOURS := ["cd4225","2177a4","ecaa34"]
var base := Vector3(1.,9.,-130.)
var labels := PackedByteArray()
var outbound := false


func _point(cell: int) -> Vector3:
	return Vector3(cell%COLS-22,0,cell/COLS-26)*PITCH


func _place_crowd(_passage: bool) -> void:
	var art := Crowd.Art.new()
	# Leave open water underneath the two sets of falling walls.
	for z in ROWS:
		for x in COLS:
			var p := _point(z*COLS+x)
			base.y = maxf(base.y,ceilf(city.field.height_at(base.x+p.x,base.z+p.z))+3.)
			var gap := false
			for gate in GATES:
				var dx := absi(x-gate.x)
				if dx>=3 and dx<=6 and absi(z-gate.y)<=3:
					gap = true
			if gap:
				continue
			var colour := Color("ac927c").lightened(.024*posmod(x*13+z*23+x*z,5))
			if z==0:
				colour = Color(COLOURS[x/15])
			elif x==0 or x==COLS-1 or z==ROWS-1:
				colour = Color("e6c998")
			art.box(p-Vector3.UP*.16,Vector3(PITCH-.004,.32,PITCH-.004),colour)
	for i in 3:
		for k in range(-1,2):
			Square._stall(art,Vector3((i-1)*16.5+4.4*k,0,-31),Color(COLOURS[i]))
	art.box(Vector3(0,-.17,-31),Vector3(49.5,.32,3.7),Crowd.Art.OAK)
	for s in [-1,1]:
		for i in 15:
			var p := Vector3(s*24.7,.45,i*4.-28.)
			art.box(p,Vector3(.34,1.3,.34),Crowd.Art.BEAM)
			if i<14:
				art.box(p+Vector3(0,.3,2),Vector3(.11,.18,4),Crowd.Art.OAK)
		for j in 7:
			var house := MeshInstance3D.new()
			house.mesh = Crowd.Art.new().house(j+2,true)
			house.material_override = town._material
			house.position = base+Vector3(s*28.9,0,j*8.-25.)
			house.rotation.y = -s*PI*.5
			city.add_child(house)
		art.box(Vector3(s*28.9,-4.,0),Vector3(8,8,59),Crowd.Art.STONE)
	art.box(Vector3(0,-4,30.5),Vector3(49.5,8,1.6),Crowd.Art.STONE)
	var paving := MeshInstance3D.new()
	paving.mesh = art.finish()
	paving.material_override = town._material
	paving.position = base
	city.add_child(paving)
	city.add_child(crowd)
	crowd.position = base
	crowd.build(PEOPLE.back())


func _view(t: float) -> void:
	var wide := smoothstep(.5,5.,t)
	var far := smoothstep(7.,14.,t)
	var eye := Vector3(12,21,30).lerp(Vector3(6,63,18),wide).lerp(Vector3(-7,60,8),far)
	var aim := Vector3(0,0,10).lerp(Vector3(0,0,1),wide).lerp(Vector3(0,0,-3),far)
	city.explorer.place(base+eye,base+aim)
	city.atmosphere.follow(base+eye)


func _building(seconds: float) -> void:
	for i in GATES.size():
		var gate: Vector2i = GATES[i]
		var at := base+_point(gate.y*COLS+gate.x)
		_move_room(seconds-CUTS[i]*.5+.5,at,3*i)


func _field_at(step: int) -> bool:
	var directions := PackedByteArray()
	var goals := PackedByteArray()
	directions.resize(COLS*ROWS)
	goals.resize(COLS*ROWS)
	for x in COLS:
		goals[x] = 1+x/15
	for z in range(1,ROWS):
		var lane := (1 if outbound else 3) | (8 if z%2==0 else 4)
		for x in COLS:
			directions[z*COLS+x] = lane
	for j in GATES.size():
		var gate: Vector2i = GATES[j]
		for z in range(gate.y-3,gate.y+4):
			for x in range(gate.x-6,gate.x+7):
				if step>=CUTS[j] or absi(x-gate.x)>=2:
					directions[z*COLS+x] = 0
	return field.configure_routes(COLS,directions,goals)


func _marker(index: int) -> float:
	return 1.+labels[index]


func _next(a: Array) -> Array:
	var positions := PackedInt32Array()
	var goals := PackedByteArray()
	for i in a.size():
		if a[i]>=COLS:
			positions.append(a[i])
			goals.append(labels[i])
	var result := field.advance_assigned(positions,goals)
	if result.size()!=positions.size():
		return []
	var b := []
	var k := 0
	for cell in a:
		if cell>=COLS:
			b.append(result[k])
			k += 1
		else:
			b.append(-1)
	return b


func _trip(n: int, forward: bool) -> void:
	outbound = forward
	_start_people(n)
	var a := []
	labels.clear()
	for i in n:
		var col := (22+i*17)%COLS
		a.append((30+i/COLS)*COLS+col)
		labels.append(1+clampi(col+(i*11)%13-6,0,COLS-1)/15)
	_building(0.)
	_view(0.)
	_pose(a,a,0.)
	for j in 10:
		await RenderingServer.frame_post_draw
		await get_tree().process_frame
	var trace := [a]
	var planning := []
	var spans := []
	var host := []
	var uploads := 0
	var built: int = city.terrain.get_statistics().meshes_built
	var started := Time.get_ticks_usec()
	var last := started
	var step := 0
	while a.any(func(cell): return cell>=COLS):
		if step>=320:
			_error("Pedestrian queue stalled")
			return
		var before := Time.get_ticks_usec()
		if step==0 or step in CUTS:
			if not _field_at(step):
				_error("Invalid routes")
				return
		var b := _next(a)
		if b.is_empty():
			_error("Destination unreachable at step "+str(step))
			return
		planning.append(Time.get_ticks_usec()-before)
		trace.append(b)
		while last-started<mini(WINDOW,(step+1)*STEP_US):
			var t := (last-started)*.000001
			_view(t)
			_building(t)
			var pose_start := Time.get_ticks_usec()
			_pose(a,b,clampf(t*2.-step,0.,1.))
			host.append(Time.get_ticks_usec()-pose_start)
			await RenderingServer.frame_post_draw
			var now := Time.get_ticks_usec()
			spans.append(now-last)
			last = now
			uploads += int(city.terrain.get_statistics().render_uploads)
			await get_tree().process_frame
		if step%8==0 and last-started>=WINDOW:
			await get_tree().process_frame
		_finish_step(a,b)
		a = b
		step += 1
	var changes: int = city.terrain.get_statistics().meshes_built-built
	report.runs.append({"n":n,"outbound":outbound,"trace":trace,"planning":planning,
		"frames":spans,"host":host,"meshes":changes,"uploads":uploads,"labels":Array(labels)})
	print("CROSSING ",n," outbound=",forward," steps=",step," frames=",spans.size()," uploads=",uploads)


func _film_trip(index: int, row: Dictionary, end: float) -> void:
	_start_people(row.n)
	labels = PackedByteArray(row.labels)
	var steps: int = row.trace.size()-1
	var current := 0
	for i in SHOTS_PER_TRIP:
		var t := i*.125 if i<60 else lerpf(7.5,end,(i-60)/29.)
		var target := mini(steps-1,floori(t*2.))
		while current<target:
			_finish_step(row.trace[current],row.trace[current+1])
			current += 1
		if t>steps*.5:
			crowd.select(0,true)
		else:
			_pose(row.trace[current],row.trace[current+1],t*2.-current)
		_view(t)
		_building(t)
		await RenderingServer.frame_post_draw
		_send(2*(index*SHOTS_PER_TRIP+i),get_viewport().get_texture().get_image().save_jpg_to_buffer(.87))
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
	report = {"platform":OS.get_name(),"trial":"crossing","runs":[],"errors":[]}
	if not await _start_city(true):
		_error("Town did not settle")
		city.stop(1)
		return
	_room()
	for k in 3:
		var copy: MeshInstance3D = panels[k].duplicate()
		panels.append(copy)
		city.add_child(copy)
	falling = true
	report.drop = motion[0][2].origin.y-motion.back()[2].origin.y
	for i in PEOPLE.size():
		for forward in [i%2==1,i%2==0]:
			await _trip(PEOPLE[i],forward)
			if not report.errors.is_empty():
				city.stop(1)
				return
	if film:
		for i in range(0,report.runs.size(),2):
			var a: Dictionary = report.runs[i]
			var b: Dictionary = report.runs[i+1]
			var end := (maxi(a.trace.size(),b.trace.size())-1)*.5
			await _film_trip(i,b if a.outbound else a,end)
			await _film_trip(i+1,a if a.outbound else b,end)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	city.stop(int(not report.errors.is_empty()))
