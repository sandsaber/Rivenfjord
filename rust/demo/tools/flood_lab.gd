extends "res://tools/mine_lab.gd"
## Match the camera, contact times and lake head on both routes.
const STEPS := 1560
const POSTS := [100,124,165,189]
const CUTS := [337,373,409,445,481,517,553,589]
const AIMS := [Vector2(.1,1.3),Vector2(.1,1.3),Vector2(-.63,1.27),Vector2(-.63,1.27),
	Vector2(.81,1.3),Vector2(.81,1.3),Vector2(-.1,.69),Vector2(-.1,.69)]


func _begin() -> void:
	var request := await _request()
	if request.x<0:
		return
	var rubble := request.x==1
	var film := request.y==1
	drain.rack.mode = "baseline"
	drain.hybrid.enabled = false
	if not await _setup():
		get_tree().quit(1)
		return
	var preview := OS.has_environment("RV_FLOOD_SCOUT")
	var stride := 39 if preview else 3
	report.trial = "rubble" if rubble else "clear"
	report.events = []
	report.rows = []
	report.times = []
	report.water_us = []
	report.peak_error = 0
	report.arrival = -1
	report.solver = get_world_3d().direct_space_state.get_class()
	_view(0)
	for i in 12:
		await get_tree().process_frame
	var first := Engine.get_physics_frames()
	var now := Time.get_ticks_usec()
	for t in STEPS:
		_view(t)
		if (rubble and t in POSTS) or t in CUTS:
			var action := _strike()
			var event := [t,action,drain.seal.mined,drain.seal.outlets.size(),drain.roof.released]
			report.events.append(event)
			print("FLOOD HIT ",event)
		pick.pose(1./60.)
		var start := Time.get_ticks_usec()
		drain.advance(1./60.)
		report.water_us.append(Time.get_ticks_usec()-start)
		if report.arrival<0 and drain.depth_at(Vector3(0,0,21))>.05:
			report.arrival = t
		if t%15==0 or t==STEPS-1:
			_measure_water(t)
		if film and t%stride==0:
			await RenderingServer.frame_post_draw
			_send(2*(t/stride),get_viewport().get_texture().get_image().save_jpg_to_buffer(.91))
		await get_tree().process_frame
		var end := Time.get_ticks_usec()
		report.times.append(end-now)
		now = end
	report.steps = Engine.get_physics_frames()-first
	report.failed = drain.error
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	world.stop(0)


func _measure_water(t: int) -> void:
	var sum := drain.store
	var downstream := 0
	for i in drain.water.size():
		var ml := drain.water[i]
		sum += ml
		if i>=(Drain.SECTION+1)*Drain.WIDTH:
			downstream += ml
	var balance := downstream-drain.clear-drain.through-drain.over-drain.bypass
	report.peak_error = maxi(report.peak_error,maxi(absi(balance),absi(sum-Drain.FULL)))
	var row := [t,Drain.FULL-drain.store,drain.through,drain.over,drain.clear,drain.bypass,
		downstream,drain.obstructed,drain.depth_at(Vector3(0,0,10)),drain.depth_at(Vector3(0,0,21))]
	report.rows.append(row)
	if t%240==0 or t==STEPS-1:
		print("FLOOD ",row)


func _view(t: int) -> void:
	var f := float(t)
	pick.visible = t>=78 and t<624
	if t<78:
		_shot(9,f/78.)
		return
	var eye := Vector3(0,1.8,16.9)
	var focus := Vector3(0,2.1,12.)
	if t<288:
		focus.x = lerpf(-1.85,1.85,smoothstep(130.,161.,f))
		focus.y = 1.53+smoothstep(191.,208.,f)*1.12-smoothstep(220.,260.,f)*1.32
		focus.x *= 1.-smoothstep(191.,208.,f)
		eye.x = -.87*smoothstep(194.,282.,f)
	elif t<624:
		eye = Vector3(0,1.73,4.35)
		focus = Vector3(.1,1.3,0)
		for j in AIMS.size():
			focus = focus.lerp(Vector3(AIMS[j].x,AIMS[j].y,0),smoothstep(CUTS[j]-20.,CUTS[j],f))
	elif t<876:
		eye = Vector3(.9,2.82,10.53).lerp(Vector3(.15,2.06,9.85),(f-624.)/252.)
		focus = Vector3(0,.65,4.2).lerp(Vector3(0,1.2,1.3),(f-624.)/252.)
	elif t<1128:
		eye = Vector3(.22,3.34,6.1).lerp(Vector3(1.35,3.02,9.3),(f-876.)/252.)
		focus = Vector3(0,1.,12.3)
	elif t<1302:
		eye = Vector3(9.7,2.72,8.48).lerp(Vector3(6.6,2.42,8.4),(f-1128.)/174.)
		focus = Vector3(0,.53,8.)
	else:
		eye = Vector3(-.86,2.55,15.92).lerp(Vector3(.42,3.13,21.5),(f-1302.)/258.)
		focus = Vector3(.06,.98,11.7).lerp(Vector3(.17,.8,15.4),(f-1302.)/258.)
	player.place(drain.to_global(eye),drain.to_global(focus))
	_lighting(f/60.,true)
