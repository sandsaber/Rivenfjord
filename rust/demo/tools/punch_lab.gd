extends "res://tools/slice_lab.gd"
## Same Voronoi pieces and guided rigid punch. Only fit and reduction vary.
const POLICIES := ["tight", "clearance", "deferred"]
const QUIET_TICKS := 40
const LIMIT := 4
var policies := POLICIES
var upload_budget_us := 0
var pacing := preload("res://addons/rivenfjord/cut_upload_budget.gd").new()
var queue := {}
var surfaces := {}
var shots: Array[RigidBody3D] = []
var last_cut := 0
var latest: Dictionary


func _mount(v: RivenVolume, body: Node3D, tint: int, row: Dictionary) -> void:
	var paint := finish
	if tint >= 0:
		paint = finish.duplicate()
		paint.albedo_color = Color(PALETTE[tint%PALETTE.size()])
	var views := {}
	surfaces[v] = views
	var defer := trial in ["deferred", "adaptive"]
	if defer:
		queue[v] = row
	var start := Time.get_ticks_usec()
	while v.tiles_left() > 0:
		for tile in v.take_tiles(64, false, false, defer, trial == "adaptive"):
			if not tile.mesh:
				continue
			var view := MeshInstance3D.new()
			view.mesh = tile.mesh
			body.add_child(view)
			views[tile.coord] = view
			for i in tile.slots.size():
				view.set_surface_override_material(i,core_finish if tile.slots[i] == -1 else paint)
				row.raw += view.mesh.surface_get_array_len(i)/3
	row.upload += Time.get_ticks_usec()-start


func _pump() -> void:
	var start := Time.get_ticks_usec()
	var left := LIMIT
	if trial == "adaptive":
		pacing.begin_frame(upload_budget_us)
	for v: RivenVolume in queue.keys():
		var row: Dictionary = queue[v]
		var remaining := 0
		var count := left
		var before := 0
		if trial == "adaptive":
			count = pacing.allowance(left)
			remaining = pacing.remaining_us()
			if count <= 0 or remaining <= 0:
				break
			before = Time.get_ticks_usec()
		var answer := v.reduce_cuts(count, remaining)
		if answer.failed:
			_error("Failed cut reduction")
		row.bytes += answer.bytes
		row.worker += answer.worker_us
		for tile in answer.tiles:
			var view: MeshInstance3D = surfaces[v][tile.coord]
			var old := view.mesh
			var saved := 0
			for i in tile.slots.size():
				saved += (old.surface_get_array_len(i)-tile.mesh.surface_get_array_len(i))/3
			if saved <= 0:
				_error("Redundant replacement")
			view.mesh = tile.mesh
			row.saved += saved
			row.swaps += 1
			left -= 1
		if trial == "adaptive":
			pacing.observe(answer.tiles.size(), Time.get_ticks_usec()-before)
		if answer.done:
			queue.erase(v)
		if left == 0:
			break
	var elapsed := Time.get_ticks_usec()-start
	# Each pump is charged only once, to the last stroke in the burst.
	latest.pump += elapsed
	latest.peak = maxi(latest.peak,elapsed)
	latest.polls += 1
	if trial == "adaptive" and elapsed > upload_budget_us:
		latest.overruns += 1


func _record(v: RivenVolume, row: Dictionary) -> void:
	var digest := HashingContext.new()
	digest.start(HashingContext.HASH_SHA256)
	for coord in surfaces[v]:
		var mesh: Mesh = surfaces[v][coord].mesh
		digest.update(var_to_bytes(coord))
		for i in mesh.get_surface_count():
			row.final += mesh.surface_get_array_len(i)/3
			digest.update(var_to_bytes(mesh.surface_get_arrays(i)))
	row.hashes.append(digest.finish().hex_encode())


func _contact(v: RivenVolume, body: PhysicsBody3D, row: Dictionary) -> void:
	var friction := PhysicsMaterial.new()
	friction.friction = .3
	body.physics_material_override = friction
	var props := v.cut_boxes(512, 0. if trial == "tight" else PITCH*.16)
	if props.is_empty():
		_error("Exact collider budget exceeded")
		return
	row.boxes += props.boxes.size()
	if body is RigidBody3D:
		body.mass = v.solid_count()*PITCH*PITCH*PITCH*400.
		body.center_of_mass_mode = RigidBody3D.CENTER_OF_MASS_MODE_CUSTOM
		body.center_of_mass = props.center
		body.inertia = props.inertia*body.mass
	for box: AABB in props.boxes:
		_shape(body,box.size,box.get_center())


func _strike_profile(kind: String, stroke: int, frame: int) -> Dictionary:
	last_cut = frame
	# Record the outgoing wall before the second cut replaces its batch.
	if stroke:
		_record(current,latest)
		latest.interim = latest.final
		latest.hashes.clear()
		queue.erase(current)
	var points := _contour(kind,stroke)
	if kind == "slashes":
		# The punch travels along Z, so the blade must also clear along Z.
		for i in points.size():
			points[i] = Basis(Vector3.UP,-.23)*points[i]
	var before := current.solid_count()
	current.invalidate_all()
	var start := Time.get_ticks_usec()
	if not current.rebuild_slice(points,1.12,8 if kind=="star" else 6,false,4,8,4,[],731+stroke) or current.poll()!=1:
		_error("Slice failed "+current.error_message())
		return {}
	var us := Time.get_ticks_usec()-start
	var released := current.take_fragments()
	var count: int = current.stats().impact_pieces
	var row := {"case":kind,"stroke":stroke,"us":us,"before":before,"wall":current.solid_count(),
		"pieces":count,"sizes":[],"fragments":[],"parent":current.delta_base64().sha256_text(),
		"raw":0,"final":0,"saved":0,"hashes":[],"boxes":0,"upload":0,"worker":0,"bytes":0,
		"interim":0,"clear_count":0,"pump":0,"peak":0,"polls":0,"overruns":0,"swaps":0,"hits":0,"escaped":0,"contacts":0,"released":released}
	latest = row
	if slab:
		slab.free()
	slab = StaticBody3D.new()
	slab.position = CENTER
	add_child(slab)
	_mount(current,slab,-1,row)
	if film:
		_contact(current,slab,row)
	for i in released.size():
		var part: RivenVolume = released[i]
		var body := RigidBody3D.new()
		row.sizes.append(part.solid_count())
		row.fragments.append(part.delta_base64().sha256_text())
		body.position = CENTER
		body.freeze = true
		if film:
			_contact(part,body,row)
			body.max_contacts_reported = 32
			body.contact_monitor = true
			body.body_entered.connect(func(other: Node):
				row.contacts += 1
				if other is RigidBody3D and other in shots:
					row.hits += 1)
			body.set_meta("piece",i<count)
			body.set_meta("row",row)
		add_child(body)
		moving.append(body)
		_mount(part,body,i if i<count else -1,row)
	if film:
		_punch(kind,stroke)
	return row


func _punch(kind: String, stroke: int) -> void:
	# Rotation and lateral translation are constrained by a guide. Jolt
	# controls the axial motion, including deceleration and rebound.
	var punch := RigidBody3D.new()
	punch.lock_rotation = true
	punch.axis_lock_linear_x = true
	punch.axis_lock_linear_y = true
	punch.gravity_scale = 0.
	punch.mass = 7000.
	punch.position = CENTER - Vector3.BACK*1.52
	punch.linear_velocity = Vector3.BACK*8.
	var heads := [Vector2.ZERO]
	var width := .53
	if kind == "star":
		for i in 5:
			heads.append(Vector2.DOWN.rotated(i*TAU/5.)*1.04)
			heads.append(Vector2.DOWN.rotated(i*TAU/5.)*.52)
	elif kind == "slashes":
		heads = []
		width = .23
		for x in [-1.6,-1.2,-.8,-.4,0.,.4,.8,1.2,1.6]:
			heads.append(Vector2(x,.68 if stroke==0 else -.68).rotated(.29))
	elif kind == "beam":
		heads = [Vector2(-1.2,-.74),Vector2(-.33,-.03),Vector2(.89,-.95)]
		width = .34
	for xy in heads:
		var size := Vector3(width,width,2.4)
		var at := Vector3(xy.x,xy.y,-.88)
		_shape(punch,size,at)
		_box(punch,at,size,"copper")
	punch.set_meta("start",last_cut)
	add_child(punch)
	shots.append(punch)
	for body in moving:
		if body.freeze:
			body.freeze = false
			body.sleeping = false


func _return_stroke(frame: int) -> void:
	for shot in shots:
		# A damped actuator retracts the ram. Only contacts move the debris.
		if shot.position.z >= .15 or frame-shot.get_meta("start") >= 33:
			shot.set_meta("return",true)
		if shot.has_meta("return"):
			var accel := -120.*(shot.position.z+1.52)-21.*shot.linear_velocity.z
			shot.apply_central_force(Vector3.BACK*accel*shot.mass)
	for body in moving:
		if body.has_meta("clear") or not body.get_meta("piece"):
			continue
		var clear := true
		for child in body.get_children():
			if child is MeshInstance3D and (child.global_transform*child.get_aabb()).position.z <= SIZE.z/2:
				clear = false
				break
		if clear:
			body.set_meta("clear",true)
			body.get_meta("row").clear_count += 1


func _finish_case(run: Array) -> void:
	if not queue.is_empty():
		_error("Unfinished reductions")
	_record(current,latest)
	for row in run:
		if row.has("released"):
			for part in row.released:
				_record(part,row)
			row.erase("released")
	for body in moving:
		if film:
			if body.collision_mask != 1 or body.collision_layer != 1 or body.freeze:
				_error("Disabled fragment contacts")
			if body.get_meta("piece") and body.to_global(body.center_of_mass).z > SIZE.z/2:
				body.get_meta("row").escaped += 1
		body.free()
	for shot in shots:
		shot.free()
	shots.clear()
	moving.clear()
	surfaces.clear()
	slab.free()
	slab = null


func _check_stale() -> bool:
	# Leave work in flight, then supersede the output without polling it.
	var probe := template.fork_edit()
	if not probe.set_mode(1) or not probe.rebuild_slice(_contour("star",0),1.12,8,false,4,8,4,[],731):
		return false
	probe.take_fragments()
	while probe.tiles_left() > 0:
		probe.take_tiles(64,false,false,true)
	var first := probe.reduce_cuts(1)
	if first.failed or first.bytes == 0 or first.done:
		return false
	if not probe.rebuild_slice(_contour("beam",0),1.12,6,false,4,8,4,[],-1):
		return false
	probe.take_fragments()
	while probe.tiles_left() > 0:
		probe.take_tiles(64)
	var result := probe.reduce_cuts(1)
	return result.done and not result.failed and result.tiles.is_empty()


func _run() -> void:
	var port := int(OS.get_environment("RV_GALLERY_PORT")) if OS.has_environment("RV_GALLERY_PORT") else 42910
	if socket.connect_to_host("127.0.0.1",port)!=OK:
		get_tree().quit(2)
		return
	var until := Time.get_ticks_msec()+10000
	while socket.get_status()!=StreamPeerTCP.STATUS_CONNECTED or socket.get_available_bytes()<2:
		socket.poll()
		if Time.get_ticks_msec()>until:
			get_tree().quit(2)
			return
		OS.delay_msec(1)
	trial = policies[socket.get_u8()]
	film = socket.get_u8()==1
	report = {"platform":OS.get_name(),"trial":trial,"runs":[],"errors":[]}
	if not _prepare():
		_error("Preparation failed "+template.error_message())
		get_tree().quit(2)
		return
	await get_tree().process_frame
	report["solver"] = get_world_3d().direct_space_state.get_class()
	await _run_trials()
	_send(-1,JSON.stringify(report).to_utf8_buffer())
	await get_tree().process_frame
	get_tree().quit(int(not report.errors.is_empty()))


func _run_trials() -> void:
	for repeat in (1 if film else 6):
		var run := []
		for k in CASES.size():
			var kind: String = CASES[k]
			if not _reset(kind) or not current.set_simplify_cuts(trial in ["tight","clearance"]):
				_error("Reset failed")
				break
			if film:
				for i in FRAMES:
					var f := smoothstep(30.,115.,i)
					eye.position = CENTER + Vector3(2.3+6.*f,1.25+2.7*f,10.6+1.9*f)
					eye.fov = 34.
					eye.look_at(CENTER+Vector3(0,-.17-.8*f,.65+1.8*f))
					_return_stroke(i)
					if i==30 or (i==66 and kind=="slashes"):
						run.append(_strike_profile(kind,int(i>30),i))
					if not queue.is_empty() and i-last_cut >= QUIET_TICKS:
						_pump()
					if i%2==0:
						await RenderingServer.frame_post_draw
						_send(k*FRAMES+i,get_viewport().get_texture().get_image().save_jpg_to_buffer(.94))
					await get_tree().process_frame
			else:
				run.append(_strike_profile(kind,0,30))
				if kind=="slashes":
					run.append(_strike_profile(kind,1,66))
				var until := Time.get_ticks_msec()+10000
				while not queue.is_empty() and Time.get_ticks_msec()<until:
					_pump()
					if not queue.is_empty():
						OS.delay_usec(500)
			_finish_case(run)
		report.runs.append(run)
	if not film and trial == "deferred" and not _check_stale():
		_error("Failed to discard a superseded reduction")
