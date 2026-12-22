extends "res://tools/gallery.gd"
## Two airborne masonry blocks. Force opposite worker orders by dispatching
## the next branch only after the previous one has completed.
const Deferred = preload("res://addons/rivenfjord/deferred_debris.gd")
const PATH := "user://deferred-probe94.bin"
const CASES := ["ordered", "reverse", "interrupt", "resume"]
const SAVE := 60
const STOP := 72
const END := 204
const HIT := [Vector3(.375,0,.625), Vector3(-.375,0,.625)]
var cuts := Deferred.new()
var field := RivenVolume.new()
var targets := []
var order := []
var markers := []


func material_for(slot: int) -> Material:
	return castle._finish.paint.pale if slot < 0 else castle._finish.paint.brick


func _resolve(_id: String) -> Dictionary:
	return {"volume":field, "materials":material_for, "layer":8}


func _fixture() -> bool:
	actor.free()
	pool.free()
	_harbour([])
	var camera := get_viewport().get_camera_3d()
	camera.position = Vector3(2., 7.3, 16.8)
	camera.fov = 35
	camera.look_at(Vector3(1.,5.6,0))
	add_child(cuts)
	cuts.failed.connect(_error)
	cuts.moving_split.connect(_split)
	cuts.lifetime = 0
	cuts.max_bodies = 10
	# Install the two starting bodies together before the simulation clock starts.
	cuts.activation_budget_us = 50000
	cuts.substrates["A"] = 3
	cuts.substrates["B"] = 3
	var mesh := castle._solids.box(Vector3(3,2,1.25))
	if not field.prepare(mesh, Vector3.ONE, .125, 1, false, false) or field.poll() != 1:
		return false
	if trial == "resume":
		var start := Time.get_ticks_usec()
		var saved := Deferred.read_checkpoint(PATH)
		if saved.get("tick") != SAVE or not FileAccess.file_exists(PATH + ".part") \
				or not cuts.resume(saved, _resolve) or saved.cursor != 1 or saved.commands.size() != 1:
			return false
		report.restore_us = Time.get_ticks_usec() - start
		report.reloaded = _ledger()
		order = cuts.pending_ids()
	else:
		for i in 2:
			var pose := Transform3D(Basis.IDENTITY, Vector3(-2.2 + 5*i, 7.2, 0))
			cuts.spawn([field.fork_edit()], pose, material_for, 8, ["A","B"][i])
		for i in 2:
			if cuts.active_count() < 2:
				cuts._process(0.)
		if cuts.active_count() != 2:
			_error("Failed to install both targets")
			return false
		for i in 2:
			var body := cuts.members()[i]
			body.linear_velocity = Vector3(1.7, 5., 0)
			body.angular_velocity = Vector3(0,0,1.2 if i == 0 else -.95)
		order = [1,2] if trial == "ordered" else [2,1]
	targets = cuts.members().slice(0,2)
	for i in 2:
		var marker := Node3D.new()
		add_child(marker)
		markers.append(marker)
		for a in 12:
			var angle := a*TAU/12
			var dot := _box(marker, Vector3(cos(angle),sin(angle),0)*.24, Vector3(.085,.085,.045), "copper")
			dot.rotation.z = angle
	return true


func _ledger() -> Dictionary:
	var counts := [0,0]
	var masses := [0.,0.]
	var hashes := []
	for body in cuts.members():
		var i := int(body.source_id == "B")
		counts[i] += body.volume.solid_count()
		masses[i] += body.mass
		hashes.append([body.source_id,body.snapshot().delta.sha256_text()])
	return {"counts":counts, "kg":masses, "parts":hashes}


func _split(_extra: int) -> void:
	var snap := cuts.checkpoint(tick)
	if snap.is_empty():
		_error("Split checkpoint rejected")
		return
	report.splits.append({"tick":tick, "cursor":snap.cursor, "pending":snap.commands.size(),
		"ledger":_ledger()})


func _step_cuts() -> void:
	var start := Time.get_ticks_usec()
	if tick == 6:
		for i in 2:
			var body = targets[i]
			var point: Vector3 = body.to_global(HIT[i])
			report.points.append([point.x,point.y,point.z])
			if cuts.queue_cut({"collider":body, "position":point, "normal":body.global_basis.z},
					.96, 150., 42., [48,82][i]) != i+1:
				_error("Cut admission failed")
	if tick >= 6 and not order.is_empty():
		var id: int = order[0]
		if not cuts.prepare_cut(id):
			_error("Dispatch failed")
			return
		if cuts.cut_status(id) == 1:
			report.ready.append([tick,id])
			order.pop_front()
	var receipt := cuts.advance_cut(tick)
	if receipt != 0:
		var i := absi(receipt)-1
		var body = targets[i]
		var point: Vector3 = body.to_global(HIT[i])
		report.receipts.append([tick,receipt,point.x,point.y,point.z,
			is_inf(body.volume.attachment_distances(PackedVector3Array([HIT[i] - Vector3.BACK*.125]))[0]),body.global_basis.x.y])
	report.step_us.append(Time.get_ticks_usec()-start)
	if tick == SAVE and trial != "resume":
		start = Time.get_ticks_usec()
		if not Deferred.save_checkpoint(PATH, cuts.checkpoint(tick)):
			_error("Checkpoint failed")
		report.save_us = Time.get_ticks_usec()-start
		report.saved = _ledger()
	for i in 2:
		markers[i].visible = tick >= 6 and targets[i].volume.matches_source()
		markers[i].global_transform = targets[i].global_transform.translated_local(HIT[i] + Vector3.BACK*.04)


# Measure individual publications without recording, checkpoint observers
# or the deliberate tick delay. Reuse the same source and pool for each run.
func _benchmark() -> void:
	cuts.moving_split.disconnect(_split)
	report.costs = []
	for i in 124:
		cuts.clear()
		cuts.spawn([field.fork_edit()], Transform3D(Basis.IDENTITY, Vector3(0,7,0)), material_for, 8, "A")
		cuts._process(0.)
		var body := cuts.members()[0]
		body.linear_velocity = Vector3(2,1,0)
		body.angular_velocity = Vector3(0,0,1.2)
		var start := Time.get_ticks_usec()
		var id := cuts.queue_cut({"collider":body, "position":body.to_global(HIT[0]),
			"normal":body.global_basis.z}, .96, 150., 42., 0)
		if id != 1 or not cuts.prepare_cut(id):
			_error("Benchmark dispatch failed")
			return
		var dispatch := Time.get_ticks_usec()-start
		while cuts.cut_status(id) == 0:
			await get_tree().process_frame
		var ready := Time.get_ticks_usec()
		var receipt := cuts.advance_cut(0)
		var finish := Time.get_ticks_usec()
		if receipt != 1 or cuts.active_count() < 2 or _ledger().counts != [3840,0]:
			_error("Benchmark missed a split")
			return
		if i >= 4:
			report.costs.append([dispatch,finish-ready,finish-start])


func _run() -> void:
	var args := OS.get_cmdline_user_args()
	var probe := "--deferred-audit" in args
	trial = "reverse"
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
		trial = CASES[socket.get_u8()]
		film = socket.get_u8() == 1
	elif "--ordered" in args:
		trial = "ordered"
	report = {"trial":trial, "platform":OS.get_name(), "godot":Engine.get_version_info().string,
		"revision":VoxelEngine.get_version_git_hash(), "solver":get_world_3d().direct_space_state.get_class(),
		"ready":[], "splits":[], "step_us":[], "receipts":[], "points":[], "errors":[]}
	await get_tree().process_frame
	if not _fixture():
		_error("Deferred fixture rejected")
		get_tree().quit(2)
		return
	if trial == "resume":
		# Newly restored bodies join the physics space on the next sync.
		await get_tree().process_frame
	var first := SAVE if trial == "resume" else 0
	var last := STOP if trial == "interrupt" else END
	var clock := Engine.get_physics_frames()
	for step in range(first,last):
		tick = step
		if Engine.get_physics_frames() != clock+step-first:
			_error("Clock drift")
			break
		_step_cuts()
		if not report.errors.is_empty():
			break
		if film and tick%2 == 0:
			await RenderingServer.frame_post_draw
			_send(tick-first,get_viewport().get_texture().get_image().save_jpg_to_buffer(.9))
		await get_tree().process_frame
	report.final = _ledger()
	if trial == "interrupt":
		report.staged = Deferred.stage_checkpoint(PATH, cuts.checkpoint(STOP))
	else:
		var state := cuts.checkpoint(END)
		if state.is_empty() or state.cursor != 2 or not state.commands.is_empty() or cuts.is_busy():
			_error("Incomplete journal")
		else:
			cuts.clear()
			if not cuts.resume(state,_resolve) or cuts.advance_cut(END) != 0:
				_error("Final reload failed")
			report.replay = _ledger()
	if trial == "reverse" and not film and probe:
		await _benchmark()
	print("DEFERRED ",trial," ",report.ready," ",report.receipts," ",report.errors)
	if probe:
		_send(-1,JSON.stringify(report).to_utf8_buffer())
		if trial == "interrupt":
			# Wait inside the save protocol for the external process kill.
			while socket.get_status() == StreamPeerTCP.STATUS_CONNECTED:
				socket.poll()
				OS.delay_msec(10)
		await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))
