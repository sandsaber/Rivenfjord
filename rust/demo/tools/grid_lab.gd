extends "res://tools/mine_lab.gd"
## A dry channel, three spillways, a settling interval, then a breach.
const STEPS := 1800
const CUTS := [1170,1200,1230,1260,1290,1320,1350,1380]
const AIMS := [Vector2(.1,1.3),Vector2(.1,1.3),Vector2(-.63,1.27),Vector2(-.63,1.27),
	Vector2(.81,1.3),Vector2(.81,1.3),Vector2(-.1,.69),Vector2(-.1,.69)]
var _solid_cells := PackedInt32Array()


func _sill() -> void:
	# A fixed partial obstruction isolates grid error from Jolt contact variation.
	var art := Drain.Art.new()
	for x in range(2,9):
		var height := .59+.12*((x+1)%3)
		var i := Drain.SECTION*Drain.WIDTH+x
		drain.field[4*i+1] = height
		_solid_cells.append(i)
		var at := Vector3((x-6.5)*.5,height*.5,12.25)
		var size := Vector3(.495,height,.49)
		art.box(at,size,Color("827676").lightened(.10*(x%2)))
		art.box(at+Vector3.UP*(.5*height-.055),Vector3(.51,.06,.51),Color("ad9276"))
		works._solid(Transform3D(Basis.IDENTITY,at),size,drain)
	works._batch(art,drain)


func _begin() -> void:
	var request := await _request()
	if request.x<0:
		return
	var film := request.y==1
	drain.rack.mode = "baseline"
	drain.adaptive_grid = request.x==1
	drain.hybrid.triple = true
	if not await _setup():
		get_tree().quit(1)
		return
	_sill()
	report.trial = "adaptive" if drain.adaptive_grid else "uniform"
	report.events = []
	report.rows = []
	report.times = []
	report.water_us = []
	report.grid_us = []
	report.peak_error = 0
	report.arrival = -1
	report.blocked = Array(_solid_cells)
	var walls := PackedByteArray()
	for i in drain.water.size():
		walls.append(int(drain.field[4*i]<0.))
	report.walls = Marshalls.raw_to_base64(walls)
	_view(0)
	for i in 12:
		await get_tree().process_frame
	var first := Engine.get_physics_frames()
	var now := Time.get_ticks_usec()
	for t in STEPS:
		_view(t)
		drain.hybrid.sluice = t<360
		if t in CUTS:
			var action := _strike()
			report.events.append([t,action,drain.seal.mined,drain.seal.outlets.size()])
		pick.pose(1./60.)
		var start := Time.get_ticks_usec()
		drain.advance(1./60.)
		report.water_us.append(Time.get_ticks_usec()-start)
		report.grid_us.append(drain.grid_us)
		if report.arrival<0 and drain.depth_at(Vector3(0,0,21))>.05:
			report.arrival = t
		_check(t)
		if film and t%3==0:
			await RenderingServer.frame_post_draw
			_send(2*(t/3),get_viewport().get_texture().get_image().save_jpg_to_buffer(.92))
		await get_tree().process_frame
		var end := Time.get_ticks_usec()
		report.times.append(end-now)
		now = end
	report.steps = Engine.get_physics_frames()-first
	report.failed = drain.error
	report.spill = Array(drain.hybrid.outlet_ml)
	report.rejected = drain.hybrid.rejected
	print("WATER GRID ",report.trial," arrival ",report.arrival," balance ",report.peak_error," spill ",report.spill)
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	world.stop(0)


func _check(t: int) -> void:
	var total := drain.store
	for ml in drain.water:
		total += ml
	for ml in drain.hybrid.flying:
		total += ml
	report.peak_error = maxi(report.peak_error,absi(Drain.FULL-total))
	if t%6!=0 and t!=STEPS-1:
		return
	var ml := PackedInt32Array(Array(drain.water))
	report.rows.append([t,drain.store,drain.through+drain.over+drain.clear+drain.bypass,
		Marshalls.raw_to_base64(ml.to_byte_array()),Marshalls.raw_to_base64(drain.detail)])
	if t%300==0:
		print("GRID ",t," blocks ",drain.detail.count(2)/4," front ",report.arrival)


func _view(t: int) -> void:
	var f := float(t)
	pick.visible = t>=1134 and t<1428
	camera.fov = 68.
	var eye := Vector3(7.86,1.74,10.73)
	var target := Vector3(7.2,1.45,6.6)
	if t<420:
		camera.fov = 86.
		eye = eye.lerp(Vector3(7.62,1.25,10.52),f/420.)
	elif t<780:
		eye = Vector3(1.17,2.77,8.2).lerp(Vector3(.5,1.88,9.86),(f-420.)/360.)
		target = Vector3(.1,.45,12.38)
	elif t<1134:
		eye = Vector3(.32,2.25,14.18).lerp(Vector3(-.69,1.69,20.18),(f-780.)/354.)
		target = Vector3(0,.35,22.72)
	elif t<1428:
		eye = Vector3(0,1.73,4.35)
		target = Vector3(.1,1.3,0)
		for j in AIMS.size():
			target = target.lerp(Vector3(AIMS[j].x,AIMS[j].y,0),smoothstep(CUTS[j]-20.,CUTS[j],f))
	else:
		eye = Vector3(.84,2.95,6.61).lerp(Vector3(-.3,2.31,9.62),(f-1428.)/372.)
		target = Vector3(.1,.57,12.5)
	player.place(drain.to_global(eye),drain.to_global(target))
	_lighting(f/60.,true)
