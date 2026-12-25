extends "res://tools/tower_storage.gd"
## Local computation on each device. The host only requests a trial and receives the evidence.
const LENGTH := 300
const PITCH := .125
var actions := []
var audit_projection := false
var block_trial := ""
var block_probe := preload("res://tools/block_probe.gd").new()


func _view() -> void:
	var zoom := smoothstep(0.,74.,tick)
	var sweep := smoothstep(62.,270.,tick)
	var focus := Vector3(-68.,30.6,-68.5)
	camera.position = Vector3(-89.,45.,-97.).lerp(Vector3(-74.+sweep*6.,32.6,-79.),zoom)
	camera.fov = lerpf(39.,35.,zoom)
	camera.look_at(focus)


func _fixture() -> bool:
	var sky := Atmosphere.new()
	add_child(sky)
	sky.setup(true)
	var generator := VoxelGeneratorFjord.new()
	generator.seed = 731
	castle.setup(generator)
	add_child(castle)
	add_child(camera)
	_view()
	_terrain(generator,sky)
	add_child(pool)
	pool.lifetime = 0
	pool.substrates["Raven"] = 1
	pool.failed.connect(_error)
	var source: MeshInstance3D = castle.get_node("Raven")
	if not _prepare_field(source):
		return false
	_tower_strokes()
	return true


func _mode(v: RivenVolume) -> bool:
	# Dynamic dispatch keeps the baseline library loadable.
	if block_trial == "after":
		return v.call("set_block_support",true)
	if trial == "adaptive":
		return v.set_adaptive_support(true)
	return v.set_incremental_support(trial == "incremental")


func _prepare_field(source: MeshInstance3D) -> bool:
	var field := RivenVolume.new()
	if not field.prepare(source.mesh,source.global_basis.get_scale(),PITCH,2,true,false,true) or field.poll()!=1:
		_error(field.error_message())
		return false
	fields["Raven"] = field
	var size: Vector3i = field.stats().size
	report.samples = size.x*size.y*size.z
	report.initial = field.solid_count()
	report.pitch = field.actual_pitch()
	actor.pitch = PITCH
	return _attach({}) and _mode(actor.volume)


func _tower_strokes() -> void:
	# Strokes along a curved wall, a repair, then a cut through the last bridge.
	for j in 12:
		var angle := -.86+.114*j
		actions.append([48+12*j,0,Vector3(sin(angle)*3.14,2.1,-cos(angle)*3.14),Vector3.ONE*.59,0])
	actions.append([198,2,Vector3(.58,2.1,-3.15),Vector3.ONE*.73,0])
	actions.append([218,0,Vector3(-1.35,3.54,-2.87),Vector3(.22,1.52,1.25),1])
	actions.append([236,0,Vector3(1.38,3.54,-2.87),Vector3(.22,1.52,1.25),1])
	actions.append([246,0,Vector3(0,4.84,-2.82),Vector3(1.63,.24,1.26),1])
	actions.append([254,0,Vector3(0,2.12,-2.87),Vector3(1.7,.26,1.3),1])


func _stats_for(v: RivenVolume) -> Dictionary:
	var s := v.stats()
	return {"fallback":s.get("support_fallback",""),"ns":s.support_ns,"cold":s.get("support_cold",false),
		"affected":s.get("support_affected",report.samples),"checks":s.get("support_checks",0),
		"flips":s.get("support_flips",0),"detached":s.get("support_detached",0)}


func _stroke(a: Array) -> void:
	if not actor.stroke(a[1],actor.to_global(a[2]),a[3],a[4]) or not _drain():
		_error("Failed stroke "+str(tick))
		return
	var row := _stats_for(actor.volume)
	row["tick"] = tick
	row["digest"] = actor.volume.delta_base64().sha256_text()
	row["wall"] = actor.solid_count()
	row["fragments"] = []
	for body in pool.members():
		row.fragments.append(body.snapshot().delta.sha256_text())
	if block_trial != "":
		block_probe.publish(actor,pool,row)
	report.stages.append(row)


# Read back the same arrays the renderer receives. Do this after the timer.
func _drain_mesh(v: RivenVolume, audit: HashingContext) -> int:
	var vertices := 0
	if audit:
		audit.update(var_to_bytes(v.tiles_left()))
	while v.tiles_left()>0:
		for tile in v.take_tiles(128):
			if not audit:
				continue
			audit.update(var_to_bytes([tile.coord,tile.slots]))
			var mesh: ArrayMesh = tile.mesh
			if mesh:
				for i in mesh.get_surface_count():
					vertices += mesh.surface_get_array_len(i)
					audit.update(var_to_bytes(mesh.surface_get_arrays(i)))
	return vertices


func _measure() -> void:
	# Repeat a warm sequence on fresh forks. Include the first index build
	# and the final disconnection as separate samples.
	for run in 6:
		var v: RivenVolume = fields.Raven.fork_edit()
		if not _mode(v):
			_error("Missing support mode")
			return
		var cycle := []
		for a in actions:
			# Match the actor's world-space stroke, including float rounding.
			var local := actor.to_local(actor.to_global(a[2]))
			var start := Time.get_ticks_usec()
			var changed := v.edit(a[1],a[4],local,a[3],Vector3.ZERO,1,null)
			if changed < 0 or not v.rebuild(false,4,12,8,[]) or v.poll()!=1:
				_error("Rebuild failed "+v.error_message())
				return
			var us := Time.get_ticks_usec()-start
			var row := _stats_for(v)
			row["rebuild_us"] = us
			row["changed"] = changed
			row["tick"] = a[0]
			row["wall"] = v.solid_count()
			row["fragments"] = []
			var audit: HashingContext
			if audit_projection:
				audit = HashingContext.new()
				audit.start(HashingContext.HASH_SHA256)
			var pieces := v.take_fragments()
			if block_trial != "":
				block_probe.measure(v,pieces,row)
			var vertices := _drain_mesh(v,audit)
			for piece in pieces:
				if audit:
					vertices += _drain_mesh(piece,audit)
				row.fragments.append(piece.delta_base64().sha256_text())
			if audit:
				row["mesh"] = audit.finish().hex_encode()
				row["vertices"] = vertices
			row["digest"] = v.delta_base64().sha256_text()
			cycle.append(row)
		report.runs.append(cycle)


func _run() -> void:
	if socket.connect_to_host("127.0.0.1",42910)!=OK:
		get_tree().quit(2)
		return
	var until := Time.get_ticks_msec()+10000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until:
			get_tree().quit(2)
			return
		OS.delay_msec(1)
	var incremental := socket.get_u8()==1
	film = socket.get_u8()==1
	trial = "incremental" if incremental else "full"
	report = {"platform":OS.get_name(),"trial":trial,"stages":[],"runs":[],"errors":[]}
	await _exercise()
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))


func _exercise() -> void:
	if not _fixture():
		_error("Tower preparation failed")
		return
	await get_tree().process_frame
	if film:
		var cursor := 0
		for i in LENGTH:
			tick = i
			_view()
			if cursor<actions.size() and actions[cursor][0]==tick:
				_stroke(actions[cursor])
				cursor+=1
			if tick%2==0:
				await RenderingServer.frame_post_draw
				_send(tick,get_viewport().get_texture().get_image().save_jpg_to_buffer(.93))
			await get_tree().process_frame
	else:
		_measure()
