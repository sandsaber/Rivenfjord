extends "res://tools/gallery.gd"
## Keep every tower part resident. The ordinary cache stays on in both runs.
const TOWERS := ["Raven","Beacon","Crown","Salt","Watch"]
const FRAMES := 264
const FIRST := 48
const SECOND := 138
const RELOAD := 212
const PATH := "user://tower-storage95.bin"
var fields := {}
var pristine := {}
var previous: RivenVolume
var camera := Camera3D.new()
var compact := true


func _terrain(generator: VoxelGeneratorFjord, sky: Node3D) -> void:
	var tool := SurfaceTool.new()
	tool.begin(Mesh.PRIMITIVE_TRIANGLES)
	for z in range(-120, 10, 2):
		for x in range(-120, 16, 2):
			for p in [Vector2(x,z),Vector2(x+2,z),Vector2(x,z+2),
					Vector2(x+2,z),Vector2(x+2,z+2),Vector2(x,z+2)]:
				tool.add_vertex(Vector3(p.x,generator.height_at(p.x,p.y),p.y))
	tool.index()
	tool.generate_normals()
	var land := MeshInstance3D.new()
	land.mesh = tool.commit()
	land.material_override = sky.terrain_material
	add_child(land)


func _view() -> void:
	var pull := smoothstep(8.,48.,float(tick))
	var near := smoothstep(56.,122.,float(tick))
	var angle := smoothstep(124.,201.,float(tick))
	var eye := Vector3(-104,67,-101).lerp(Vector3(-86,45,-96),pull)
	var target := Vector3(-56,35,-55).lerp(Vector3(-68,32,-66),pull)
	camera.position = eye.lerp(Vector3(-74+angle*5,32.5,-78),near)
	camera.fov = lerpf(43.,27.,pull) + 10.*near
	camera.look_at(target.lerp(Vector3(-69,30.7,-68),near))


func _build() -> bool:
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
	var begin := Time.get_ticks_usec()
	for source in castle.get_children():
		var id := String(source.name)
		if not source is MeshInstance3D or not TOWERS.any(func(prefix): return id.begins_with(prefix)):
			continue
		var field := RivenVolume.new()
		if not field.prepare(source.mesh,source.global_basis.get_scale(),.25,2,true,false,compact) or field.poll() != 1:
			_error(id + " " + field.error_message())
			return false
		fields[id] = field
		report.hits += int(field.stats().cache_hit)
	report.prepare_us = Time.get_ticks_usec()-begin
	for id in fields:
		var field: RivenVolume = fields[id]
		pristine[id] = field.delta()
		var size: Vector3i = field.stats().size
		report.parts[id] = [size.x*size.y*size.z*2,field.solid_count(),field.prepared_data().hex_encode().sha256_text()]
	return _attach({})


# The actor forks the measured template on both the first hit and reload.
func fork_preparation(_pitch: float, _margin: int, _adaptive: bool, _threaded: bool):
	return fields.Raven.fork_edit()


func _attach(saved: Dictionary) -> bool:
	actor.margin = 2
	actor.managed = true
	actor.threaded = false
	actor.preparation_source = func(_mesh,_scale): return self
	actor.debris_source_id = "Raven"
	actor.debris_pool = pool
	actor.surface_chips = true
	actor.effect_budget_us = 10000
	actor.interior_material = castle.stone_core()
	actor.failed.connect(_error)
	add_child(actor)
	return actor.setup(castle.get_node("Raven"),saved) and actor.prepare() and _drain()


func _drain() -> bool:
	for i in 512:
		if not actor.is_busy() and not pool.is_busy():
			return report.errors.is_empty()
		pool.advance_reservations(Time.get_ticks_usec()+50000)
		actor.advance_work()
		if not report.errors.is_empty():
			return false
	_error("Publication did not drain")
	return false


func _record(label: String) -> void:
	var live := fields.values()
	live.append(actor.volume)
	var total := actor.solid_count()
	var fragments := []
	for body in pool.members():
		live.append(body.volume)
		total += body.volume.solid_count()
		fragments.append(body.snapshot().delta.sha256_text())
	var stats := RivenVolume.field_storage(live)
	if previous:
		live.append(previous)
	var held := RivenVolume.field_storage(live)
	var affected := []
	for id in fields:
		if fields[id].delta() != pristine[id] or not fields[id].matches_source() \
				or fields[id].prepared_data().hex_encode().sha256_text() != report.parts[id][2]:
			affected.append(id)
	var digest: String = actor.volume.delta_base64().sha256_text()
	report.stages.append({"name":label,"tick":tick,"live":stats,"held":held,"wall":actor.solid_count(),
		"total":total,"delta":digest,"fragments":fragments,"changed_sources":affected,
		"previous":previous.delta_base64().sha256_text() if previous else ""})
	print("TOWERS ",label," ",held," ",total," ",fragments.size()," ",affected)
	if not affected.is_empty() or total != fields.Raven.solid_count():
		_error("Changed tower ownership")


func _impact(first: bool) -> bool:
	var axis := Vector3(-.72,0,-.69).normalized() if first else Vector3.FORWARD
	var point := Vector3.UP*(2.15 if first else 3.2) + axis*3.48
	var begin := Time.get_ticks_usec()
	if not actor.impact(actor.to_global(point),actor.to_global(point-axis*1.1),
			1.32 if first else 1.48,6,-axis*24500.) or not _drain():
		return false
	report.impacts.append({"us":Time.get_ticks_usec()-begin,"chips":actor.stats().visual_chips,
		"effects_us":actor.stats().effects_us,"distance":camera.position.distance_to(actor.to_global(point))})
	return true


func _save() -> bool:
	var begin := Time.get_ticks_usec()
	previous = actor.volume.fork_edit()
	report.fork_us = Time.get_ticks_usec()-begin
	var data := var_to_bytes([actor.snapshot(),pool.snapshot()])
	var file := FileAccess.open(PATH,FileAccess.WRITE)
	if not previous or not file or not file.store_buffer(data):
		return false
	file.close()
	report.save_us = Time.get_ticks_usec()-begin
	return true


func _resolve(_id: String) -> Dictionary:
	return {"volume":fields.Raven,"materials":actor.material_for,"layer":8}


func _reload() -> bool:
	var begin := Time.get_ticks_usec()
	var saved = bytes_to_var(FileAccess.get_file_as_bytes(PATH))
	if not saved is Array or saved.size() != 2:
		return false
	actor.free()
	pool.clear()
	actor = Actor.new()
	if not _attach(saved[0]) or not pool.restore(saved[1],_resolve):
		return false
	report.reload_us = Time.get_ticks_usec()-begin
	DirAccess.remove_absolute(PATH)
	return true


func _bench() -> void:
	for i in 33:
		var start := Time.get_ticks_usec()
		var copy: RivenVolume = fields.Raven.fork_edit()
		var forked := Time.get_ticks_usec()
		var changed := copy.edit(0,0,Vector3(0,3,-3.3),Vector3.ONE*1.4,Vector3.ZERO,1,null)
		var edited := Time.get_ticks_usec()
		var delta := copy.delta()
		var encoded := Time.get_ticks_usec()
		if changed <= 0 or delta.is_empty():
			_error("Empty benchmark stroke")
		if i:
			report.costs.append([forked-start,edited-forked,encoded-edited])


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var probe := "--storage-audit" in args
	compact = "--dense" not in args
	if probe:
		if socket.connect_to_host("127.0.0.1",42910) != OK:
			get_tree().quit(2)
			return
		var until := Time.get_ticks_msec()+10000
		while socket.get_status() != StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes() < 2:
			socket.poll()
			if Time.get_ticks_msec() > until:
				get_tree().quit(2)
				return
			OS.delay_msec(1)
		compact = socket.get_u8() == 1
		film = socket.get_u8() == 1
	trial = "shared" if compact else "dense"
	report = {"trial":trial,"platform":OS.get_name(),"godot":Engine.get_version_info().string,
		"revision":VoxelEngine.get_version_git_hash(),"parts":{},"stages":[],"hits":0,
		"impacts":[],"costs":[],"errors":[]}
	if not _build():
		_error("Tower setup failed")
		get_tree().quit(2)
		return
	await get_tree().process_frame
	var clock := Engine.get_physics_frames()
	for step in FRAMES:
		tick = step
		_view()
		if Engine.get_physics_frames() != clock+step:
			_error("Clock drift")
			break
		match step:
			0:
				_record("intact")
			FIRST:
				if not _impact(true) or not _save():
					_error("First impact or checkpoint failed")
				_record("first")
			SECOND:
				if not _impact(false):
					_error("Second impact failed")
				_record("second")
			RELOAD:
				if not _reload():
					_error("Reload failed")
				_record("reload")
		if not report.errors.is_empty():
			break
		if film and tick%2 == 0:
			await RenderingServer.frame_post_draw
			_send(tick,get_viewport().get_texture().get_image().save_jpg_to_buffer(.9))
		await get_tree().process_frame
	if not film:
		_bench()
	print("STORAGE ",trial," ",report.hits," ",report.impacts," ",report.errors)
	if probe:
		_send(-1,JSON.stringify(report).to_utf8_buffer())
		await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
