extends "res://tools/mine_lab.gd"
## Vary only the catcher strength or presence of loose material.
const STEPS := 1440
const CUTS := [36,66,96,126,156,186,216,246]
const AIMS := [Vector2(.1,1.3),Vector2(.1,1.3),Vector2(-.63,1.27),Vector2(-.63,1.27),
	Vector2(.81,1.3),Vector2(.81,1.3),Vector2(-.1,.69),Vector2(-.1,.69)]


func _begin() -> void:
	var request := await _request()
	if request.x<0:
		return
	var film := request.y==1
	var rack := drain.rack
	rack.mode = ["empty","braced","break"][request.x]
	drain.hybrid.enabled = false
	if not await _setup():
		get_tree().quit(1)
		return
	var stride := 30 if OS.has_environment("RV_JAM_SCOUT") else 3
	report.trial = rack.mode
	report.solver = get_world_3d().direct_space_state.get_class()
	report.limit = rack.limit
	report.events = []
	report.rows = []
	report.times = []
	report.water_us = []
	report.peak_error = 0
	_view(0)
	for i in 12:
		await get_tree().process_frame
	var first := Engine.get_physics_frames()
	var now := Time.get_ticks_usec()
	for t in STEPS:
		_view(t)
		if t in CUTS:
			var action := _strike()
			report.events.append([t,action,drain.seal.mined,drain.seal.outlets.size()])
		pick.pose(1./60.)
		var start := Time.get_ticks_usec()
		drain.advance(1./60.)
		report.water_us.append(Time.get_ticks_usec()-start)
		if t%6==0 or t==STEPS-1:
			_measure_rack(t)
		if film and t%stride==0:
			await RenderingServer.frame_post_draw
			_send(2*(t/stride),get_viewport().get_texture().get_image().save_jpg_to_buffer(.91))
		await get_tree().process_frame
		var end := Time.get_ticks_usec()
		report.times.append(end-now)
		now = end
	report.steps = Engine.get_physics_frames()-first
	report.failed = drain.error
	report.jam = rack.jam_tick
	report.failure = rack.failure_tick
	report.failure_n = rack.failure_n
	report.contact = rack.failure_contact
	report.head = rack.failure_head
	report.ids = rack.crossing_ids
	report.jam_ids = rack.jam_ids
	report.crossing = rack.crossing_tick
	report.prior_n = rack.previous_force
	report.timber_travel = rack.max_timber_travel
	report.stone_travel = rack.max_stone_travel
	report.peak_n = rack.peak_n
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	world.stop(0)


func _measure_rack(t: int) -> void:
	var rack := drain.rack
	var total := drain.store
	var downstream := 0
	for i in drain.water.size():
		total += drain.water[i]
		if i>=(Drain.SECTION+1)*Drain.WIDTH:
			downstream += drain.water[i]
	var balance := downstream-drain.clear-drain.through-drain.over-drain.bypass
	report.peak_error = maxi(report.peak_error,maxi(absi(balance),absi(total-Drain.FULL)))
	var row := [t,rack.caught,rack.passed,rack.open_width,rack.upstream,rack.downstream,
		rack.load_n,rack.filtered,rack.rate,rack.net_ml,int(rack.released),drain.bypass,drain.store,int(rack.touching)]
	report.rows.append(row)
	if t%120==0 or t==STEPS-1:
		print("JAM ",row," stone ",rack.max_stone_travel)


func _view(t: int) -> void:
	var f := float(t)
	pick.visible = t<270
	var eye := Vector3(0,1.73,4.35)
	var focus := Vector3(.1,1.3,0)
	if t<270:
		for j in AIMS.size():
			focus = focus.lerp(Vector3(AIMS[j].x,AIMS[j].y,0),smoothstep(CUTS[j]-20.,CUTS[j],f))
	elif t<360:
		eye = Vector3(1.2,3.65,10.3).lerp(Vector3(-.4,3.85,10.),(f-270.)/90.)
		focus = Vector3(0,.05,6.6)
	elif t<510:
		eye = Vector3(.6,3.05,5.15).lerp(Vector3(-.83,3.47,6.1),(f-360.)/150.)
		focus = Vector3(0,.75,10.3)
	elif t<900:
		eye = Vector3(-.7,2.42,14.4).lerp(Vector3(.44,2.68,15.9),(f-510.)/390.)
		focus = Vector3(0,1.12,10.9)
	elif t<1080:
		eye = Vector3(.45,3.68,5.34).lerp(Vector3(-1.23,3.55,7.3),(f-900.)/180.)
		focus = Vector3(0,.72,10.9)
	else:
		eye = Vector3(.7,3.48,15.8).lerp(Vector3(-.65,3.1,20.45),(f-1080.)/360.)
		focus = Vector3(0,.87,13.2).lerp(Vector3(0,1.1,16.),(f-1080.)/360.)
	player.place(drain.to_global(eye),drain.to_global(focus))
	_lighting(f/60.,true)
