extends "res://tools/mine_lab.gd"
## Play identical mining strokes through the actual aim ray before changing supports.
const TICKS := 840
const CUTS := [126,162,198,234,270,306,342]
const TARGETS := [Vector2(-.82,1.42),Vector2(-.52,1.64),Vector2(-.18,1.68),Vector2(.16,1.49),
	Vector2(.53,1.45),Vector2(.85,1.63),Vector2(.12,1.45)]
const HITS := [444,480,576,612]


# Keep the old implementation in the probe only. All variants use the same
# buffer, aim ray, effects and Jolt world in independent scene launches.
class TimedVein extends "res://mine/vein.gd":
	var legacy := false
	var rebuild_us := 0

	func _rebuild() -> void:
		var start := Time.get_ticks_usec()
		if legacy:
			var mesh := mesher.build_mesh(cells,[],{})
			surface.mesh = mesh
			collider.shape = mesh.create_trimesh_shape() if mesh else null
		else:
			super()
		rebuild_us = Time.get_ticks_usec()-start


var prime := true


func _prime_stope() -> Node3D:
	return super() if prime else null


func _begin() -> void:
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
	var trial := socket.get_u8()
	var film := socket.get_u8()==1
	var vein := TimedVein.new()
	vein.legacy = trial==0
	prime = trial>=2
	stope.vein = vein
	var setup_start := Time.get_ticks_usec()
	if not await _setup():
		get_tree().quit(1)
		return
	report.setup_us = Time.get_ticks_usec()-setup_start
	report.trial = ["legacy","paired","held","ore","reverse"][trial]
	report.primed = prime
	report.readback = vein.legacy
	report.rebuild_us = []
	report.solver = get_world_3d().direct_space_state.get_class()
	report.events = []
	report.checks = []
	report.initial = stope.vein.initial
	report.times = []
	report.pick_us = []
	var preview := OS.has_environment("RV_ORE_SCOUT")
	var stride := 30 if preview else 3
	_to_stope()
	pick.visible = true
	for i in 12:
		await get_tree().process_frame
	var far := stope.to_global(Vector3(0,1.6,6.65))
	report.miss = stope.strike(far,-stope.global_basis.z).is_empty() and stope.vein.mined==0
	report.cooldown = true
	var first := Engine.get_physics_frames()
	var now := Time.get_ticks_usec()
	for tick in TICKS:
		_view(tick,report.trial=="reverse")
		if tick in CUTS or (report.trial!="held" and tick in HITS):
			var start := Time.get_ticks_usec()
			var action := _strike()
			report.pick_us.append(Time.get_ticks_usec()-start)
			if tick in CUTS:
				report.rebuild_us.append(vein.rebuild_us)
			if not _strike().is_empty():
				report.cooldown = false
			var event := [tick,action,stope.vein.mined,stope.vein.collected,stope.released]
			report.events.append(event)
			print("ORE HIT ",event)
		pick.pose(1./60.)
		if tick in [0,414,540,611,620,696,839]:
			_check(tick)
		if film and tick%stride==0:
			await RenderingServer.frame_post_draw
			_send(2*(tick/stride),get_viewport().get_texture().get_image().save_jpg_to_buffer(.93))
		await get_tree().process_frame
		var end := Time.get_ticks_usec()
		report.times.append(end-now)
		now = end
	report.steps = Engine.get_physics_frames()-first
	if "--edit-journal" in OS.get_cmdline_user_args():
		var edits := vein.journal.since(0)
		report.journal = [edits.cursor,edits.changes.size()/7]
	report.remaining = stope.vein.remaining()
	report.broken = Array(stope.broken)
	report.released = stope.released
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	world.stop(0)


func _check(tick: int) -> void:
	var moved := 0
	var total := 0.
	var lowest := INF
	var frozen := 0
	for i in stope.falling.size():
		var rock := stope.falling[i]
		var drop := stope.origins[i].y-rock.position.y
		moved += int(drop>1.)
		total += drop
		lowest = minf(lowest,rock.position.y)
		frozen += int(rock.freeze)
	var origin := stope.to_global(Vector3(0,2.1,3.))
	var end := stope.to_global(Vector3(0,.15,-.45))
	var hit := get_world_3d().direct_space_state.intersect_ray(PhysicsRayQueryParameters3D.create(origin,end,15))
	var blocked := not hit.is_empty() and hit.collider is RigidBody3D
	var row := [tick,moved,total/stope.falling.size(),lowest,frozen,blocked]
	report.checks.append(row)
	print("ORE CHECK ",row)


func _view(tick: int, reverse: bool) -> void:
	var f := float(tick)
	var s := -1. if reverse else 1.
	var eye := Vector3(-.72,1.72,6.45).lerp(Vector3(.08,1.64,1.94),smoothstep(0.,126.,f))
	var aim := Vector3(0,2.52,0).lerp(Vector3(TARGETS[0].x,TARGETS[0].y,-1.96),smoothstep(48.,126.,f))
	for i in range(1,CUTS.size()):
		aim = aim.lerp(Vector3(TARGETS[i].x,TARGETS[i].y,-1.96),smoothstep(CUTS[i]-29.,CUTS[i],f))
	eye = eye.lerp(Vector3(0.,1.62,4.87),smoothstep(354.,436.,f))
	aim = aim.lerp(Vector3(-1.85*s,1.56,.34),smoothstep(366.,438.,f))
	aim = aim.lerp(Vector3(1.85*s,1.56,.34),smoothstep(496.,565.,f))
	aim = aim.lerp(Vector3(0,2.61,0),smoothstep(612.,636.,f))
	eye = eye.lerp(Vector3(.73,1.82,5.48),smoothstep(612.,674.,f))
	aim = aim.lerp(Vector3(0,1.32,-.4),smoothstep(644.,700.,f))
	eye = eye.lerp(Vector3(-.95,2.32,4.45),smoothstep(694.,840.,f))
	player.place(stope.to_global(eye),stope.to_global(aim))
	_lighting(f/60.,true)
