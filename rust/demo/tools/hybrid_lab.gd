extends "res://tools/mine_lab.gd"
## Match the same eight picks, rack and spillway controls in both runs.
const STEPS := 1200
const CUTS := [36,66,96,126,156,186,216,246]
const AIMS := [Vector2(.1,1.3),Vector2(.1,1.3),Vector2(-.63,1.27),Vector2(-.63,1.27),
	Vector2(.81,1.3),Vector2(.81,1.3),Vector2(-.1,.69),Vector2(-.1,.69)]


func _begin() -> void:
	var request := await _request()
	if request.x<0:
		return
	var film := request.y==1
	var h := drain.hybrid
	h.enabled = request.x!=0
	h.adaptive = request.x==2
	if not await _setup():
		get_tree().quit(1)
		return
	var stride := 30 if OS.has_environment("RV_HYBRID_SCOUT") else 3
	report.trial = ["grid","hybrid","adaptive"][request.x]
	report.solver = get_world_3d().direct_space_state.get_class()
	report.events = []
	report.rows = []
	report.times = []
	report.water_us = []
	report.peak_error = 0
	report.peak = 0
	report.particle_steps = 0
	report.fall_steps = 0
	report.budget = h.budget
	report.first_drop = -1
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
		if t==720 or t==1110:
			h.sluice = t==720
		pick.pose(1./60.)
		var start := Time.get_ticks_usec()
		drain.advance(1./60.)
		report.water_us.append(Time.get_ticks_usec()-start)
		_check(t)
		if film and t%stride==0:
			await RenderingServer.frame_post_draw
			_send(2*(t/stride),get_viewport().get_texture().get_image().save_jpg_to_buffer(.92))
		await get_tree().process_frame
		var end := Time.get_ticks_usec()
		report.times.append(end-now)
		now = end
	report.steps = Engine.get_physics_frames()-first
	report.failed = drain.error
	report.rejected = h.rejected
	report.failure = drain.rack.failure_tick
	report.jam = drain.rack.jam_tick
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	world.stop(0)


func _check(t: int) -> void:
	var h := drain.hybrid
	var total := drain.store
	for ml in drain.water:
		total += ml
	for kind in 3:
		total += h.flying[kind]
		report.peak_error = maxi(report.peak_error,absi(h.emitted[kind]-h.flying[kind]-h.returned[kind]))
	report.peak_error = maxi(report.peak_error,absi(total-Drain.FULL))
	var count: int = h.particles.size()/8
	report.peak = maxi(report.peak,count)
	report.particle_steps += count
	if t>=720 and t<1110:
		report.fall_steps += count
	if h.returned[1]>0 and report.first_drop<0:
		report.first_drop = t
	if t%6==0 or t==STEPS-1:
		var row := [t,h.particles.size()/8,drain.store,h.diverted,Array(h.flying),Array(h.emitted),
			Array(h.returned),drain.rack.caught,drain.rack.passed,drain.depth_at(Vector3(0,0,10)),
			h.merged,h.split,h.deferred]
		report.rows.append(row)
		if t%120==0 or t==STEPS-1:
			print("HYBRID ",row," error ",report.peak_error)


func _view(t: int) -> void:
	var f := float(t)
	pick.visible = t<258
	var eye := Vector3(0,1.73,4.35)
	var focus := Vector3(.1,1.3,0)
	if t<258:
		for j in AIMS.size():
			focus = focus.lerp(Vector3(AIMS[j].x,AIMS[j].y,0),smoothstep(CUTS[j]-20.,CUTS[j],f))
	elif t<402:
		eye = Vector3(1.3,2.1,10.43).lerp(Vector3(-.84,3.51,10.24),(f-258.)/144.)
		focus = Vector3(0,.35,5.63).lerp(Vector3(0,.5,7.36),(f-258.)/144.)
	elif t<510:
		eye = Vector3(.52,2.82,5.7).lerp(Vector3(-.9,3.24,6.6),(f-402.)/108.)
		focus = Vector3(0,.87,10.8)
	elif t<720:
		eye = Vector3(-.74,2.13,14.55).lerp(Vector3(.5,2.44,15.95),(f-510.)/210.)
		focus = Vector3(0,1.07,11.3)
	elif t<945:
		eye = Vector3(7.74,1.42,9.82).lerp(Vector3(6.6,1.88,9.63),(f-720.)/225.)
		focus = Vector3(7,1.37,6.45)
	else:
		eye = Vector3(4.05,1.55,8.48).lerp(Vector3(5.58,2.12,9.45),(f-945.)/255.)
		focus = Vector3(7,1.31,6.5)
	player.place(drain.to_global(eye),drain.to_global(focus))
	_lighting(f/60.,true)
