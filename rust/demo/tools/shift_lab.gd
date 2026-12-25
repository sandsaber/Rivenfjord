extends "res://mine/shift.gd"
## Crash boundaries use independent generation names and a disposable profile.
const MODES := ["resident","stream","torn","rollback","committed","resume"]
const END := 1800
const STOP := 378
const PREVIOUS := 369
var socket := StreamPeerTCP.new()
var report := {"activation":[],"paging":[],"failed":false,"live":[],"frames":[],"probes":[],"saves":[],"markers":{}}


var split_probe := false
var costs := [0,0,0,0]

func _activate(node: Node3D) -> void:
	if not split_probe:
		super._activate(node)
		return
	# Split only in a diagnostic pass. Timed runs attach the intact subtree.
	var body := node.get_child(0)
	var shape := body.get_child(1)
	body.remove_child(shape)
	var host = node.get_child(1) if node.get_child_count()>1 else null
	if host:
		node.remove_child(host)
		for lamp in host.lamps:
			host.remove_child(lamp)
	var start := Time.get_ticks_usec()
	add_child(node)
	costs[0] += Time.get_ticks_usec()-start
	start = Time.get_ticks_usec()
	body.add_child(shape)
	costs[1] += Time.get_ticks_usec()-start
	if host:
		start = Time.get_ticks_usec()
		node.add_child(host)
		costs[2] += Time.get_ticks_usec()-start
		start = Time.get_ticks_usec()
		for lamp in host.lamps:
			host.add_child(lamp)
		costs[3] += Time.get_ticks_usec()-start


func _ready() -> void:
	report_flow = true
	_start.call_deferred()


func _centre(t: int) -> float:
	if t<100:
		return 25.+7.*smoothstep(15.,35.,t)-16.*smoothstep(43.,70.,t)+14.*smoothstep(76.,100.,t)
	if t<240:
		return 30.+18.*smoothstep(100.,129.,t)-8.*smoothstep(175.,212.,t)
	if t<420:
		return 40.+40.*smoothstep(242.,330.,t)
	if t<780:
		return 80.+35.*smoothstep(420.,630.,t)
	if t<1320:
		return 115.-99.*smoothstep(780.,1300.,t)
	return 16.+76.*smoothstep(1320.,1780.,t)


func _view(t: int, centre: float) -> void:
	var side := smoothstep(176.,225.,t)-smoothstep(265.,334.,t)
	side += smoothstep(718.,900.,t)-smoothstep(1060.,1200.,t)
	side += smoothstep(1400.,1520.,t)-smoothstep(1650.,1800.,t)
	var aim_at := Vector3(3.2+side*3.1,1.35,centre*STEP)
	var lift := smoothstep(78.,126.,t)-smoothstep(175.,212.,t)
	lift += smoothstep(305.,344.,t)-smoothstep(406.,490.,t)
	var angle := sin(t*.016)
	camera.position = aim_at+Vector3(3.8*angle+side*3.,4.7+side*2.9+lift*1.6,6.6-side*.95)
	camera.look_at(aim_at)


func _cut(t: int) -> int:
	match t:
		12: return mine.dig(Vector3i(7,1,22),Vector3i(9,7,24))
		21: return mine.dig(Vector3i(6,1,22),Vector3i(10,7,24))
		30: return mine.dig(Vector3i(7,1,31),Vector3i(9,7,33))
		42: return mine.dig(Vector3i(6,1,31),Vector3i(10,7,33))
		60: return mine.dig(Vector3i(5,1,16),Vector3i(11,7,17))
		72: return mine.dig(Vector3i(5,1,15),Vector3i(11,7,17))
		120,330:
			var z := 48 if t==120 else 80
			return mine.dig(Vector3i(3,1,z-1),Vector3i(5,9,z+1))
		150,360:
			var z := 48 if t==150 else 80
			return mine.dig(Vector3i(11,1,z-1),Vector3i(13,9,z+1))
		215: return mine.dig(Vector3i(15,1,36),Vector3i(16,8,44))
		240: return mine.dig(Vector3i(15,1,36),Vector3i(17,8,44))
		375: return mine.dig(Vector3i(15,1,68),Vector3i(17,8,76))
	return 0


func _clear(at: Vector3, motion: Vector3, cart: bool, side: bool) -> bool:
	var q := PhysicsShapeQueryParameters3D.new()
	if cart:
		var box := BoxShape3D.new()
		box.size = Vector3(1.45,1.8,1.94)
		q.shape = box
	else:
		var capsule := CapsuleShape3D.new()
		capsule.height = 1.8
		capsule.radius = .34
		q.shape = capsule
	q.collision_mask = 6
	q.transform = Transform3D(Basis(Vector3.UP,PI/2.) if side else Basis.IDENTITY,at)
	q.margin = .005
	var space := get_world_3d().direct_space_state
	if not space.intersect_shape(q,1).is_empty():
		return false
	q.motion = motion
	var result := space.cast_motion(q)
	return result.size()==2 and result[0]>=1.


func _probe(t: int, location: int, side: bool, usec: int) -> void:
	var lead := 1.4 if location==23 else 2.2
	var p := Vector3(4.,1.02,location*STEP) if side else Vector3(3.2,1.02,location*STEP-lead)
	var move := Vector3(4.8,0,0) if side else Vector3(0,0,2.*lead)
	var walk := _clear(p,move,false,side)
	var cart := _clear(p,move,true,side)
	report.probes.append([t,location,walk,cart,Time.get_ticks_usec()-usec])


func _run(mode: int, film: bool) -> bool:
	var full := mode==0
	var stop := mode in [2,4]
	var recovery := mode in [3,5]
	var path := "user://shift-lab-"+("before" if mode<4 else "after")
	var start := Time.get_ticks_usec()
	setup()
	if recovery:
		var read := Time.get_ticks_usec()
		var restored := Store.recover(path,mine)
		report.recover_us = Time.get_ticks_usec()-read
		clock = restored.x
		if clock!=(PREVIOUS if mode==3 else STOP):
			return false
		report.loaded_digest = Store.digest(mine)
		if mode==3 and (not FileAccess.file_exists(path+".1.tmp") or not Store.read(path+".1.tmp").is_empty()):
			return false
	report.start = clock
	if not _sync(int(_centre(clock)),full):
		return false
	_view(clock,_centre(clock))
	report.setup_us = Time.get_ticks_usec()-start
	for i in 6:
		await get_tree().physics_frame
	var frame := 0
	var prior := Time.get_ticks_usec()
	while clock<(STOP if stop else END):
		var begin := Time.get_ticks_usec()
		var steps := 3 if clock<450 else 9
		var goal := clock+steps
		var centre := _centre(goal)
		costs = [0,0,0,0]
		var counters := [hits,prepared,rejected,staging_us,scenery_us,terrain_us]
		var before := [warmed,warm_us,reused,attach_us,shape_hits]
		var fresh := loaded
		var old := evicted
		var rebuilds := rebuilt
		if not _sync(int(centre),full):
			return false
		var sync_us := Time.get_ticks_usec()-begin
		report.paging.append([goal,hits-counters[0],prepared-counters[1],rejected-counters[2],
			staging_us-counters[3],scenery_us-counters[4],terrain_us-counters[5],sync_us,staged.size()])
		report.activation.append([goal,warmed-before[0],warm_us-before[1],reused-before[2],
			attach_us-before[3],scenery.size(),shape_hits-before[4]]+costs)
		for j in steps:
			var count := _cut(clock+1)
			if count<0 or (count>0 and not _publish()) or not _step():
				return false
			report.live.append(Array(last))
		_display()
		_view(clock,centre)
		var work := Time.get_ticks_usec()-begin
		if film:
			if OS.get_name()=="macOS":
				RenderingServer.force_draw(false,1./60.)
			else:
				await RenderingServer.frame_post_draw
			_send(2*frame,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
		frame += 1
		await get_tree().physics_frame
		var now := Time.get_ticks_usec()
		report.frames.append([clock,resident,pages.size(),loaded-fresh,evicted-old,rebuilt-rebuilds,work,now-prior])
		prior = now
		if clock in [9,12,21]:
			_probe(clock,23,false,begin)
		if clock in [27,30,42]:
			_probe(clock,32,false,begin)
		if clock in [117,120,150,180]:
			_probe(clock,48,false,begin)
		if clock in [216,240]:
			_probe(clock,40,true,begin)
		if clock in [330,360,378,390]:
			_probe(clock,80,false,begin)
		if clock in [369,375,396]:
			_probe(clock,72,true,begin)
		if clock==1080:
			_probe(clock,48,false,begin)
		if clock==1170:
			_probe(clock,32,false,begin)
		if clock in [PREVIOUS,STOP,END]:
			report.markers[str(clock)] = Store.digest(mine)
		if stop and clock in [PREVIOUS,STOP]:
			if clock==STOP:
				# Drop all materialised data for the just-edited region.
				if not _sync(122,false) or resident&0x0f00 or roofs.has(1):
					return false
				report.offscreen = resident
			var write := Time.get_ticks_usec()
			var n := Store.save(path,int(clock==STOP),mine,mode==2 and clock==STOP)
			report.saves.append([clock,n,Time.get_ticks_usec()-write])
			if n<=0:
				return false
	report.loaded = loaded
	report.evicted = evicted
	report.rebuilt = rebuilt
	report.staged = stop
	return true


func _start() -> void:
	var request := await _request()
	if request.x<0:
		return
	var policy := request.x/MODES.size()
	prefetch_enabled = policy>=1
	early_activation = policy in [2,4]
	split_probe = policy in [3,4]
	report.early = early_activation
	report.split = split_probe
	request.x %= MODES.size()
	report.prefetch = prefetch_enabled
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
