extends SceneTree
## Exercise staged fracture in an otherwise empty add-on installation.
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const Pool = preload("res://addons/rivenfjord/debris.gd")

var actor := Actor.new()
var pool := Pool.new()
var source := MeshInstance3D.new()
var errors: Array[String] = []
var failed := false
var events := 0
var released := 0


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _published(parts: Array) -> void:
	events += 1
	var seen := 0
	for body in pool.get_children():
		if pool.owns(body) and body.volume in parts:
			seen += 1
			released += body.volume.solid_count()
			_check(not body.freeze and body.collision_layer == actor.layer, "Missing dynamic collision")
			_check(body.global_transform.is_equal_approx(actor.global_transform), "Piece changed model frame")
			_check(body.linear_velocity.length() > 0.0, "Impact impulse was lost")
	_check(seen == parts.size() and source.layers == 0, "Missing bodies at publication")
	_check(actor.solid_count() + released == actor.initial_solid_count, "Material lost at publication")


func _visible() -> Array:
	var result := [source.layers, actor.has_node("Intact")]
	var tiles := actor.get_node_or_null("Tiles")
	if tiles:
		for node in tiles.get_children():
			if node is MeshInstance3D and node.is_visible_in_tree():
				result.append(node.mesh.get_rid())
			elif node is CollisionShape3D and not node.disabled and tiles.collision_layer:
				result.append(node.shape.get_rid())
	return result


func _strike(x: float, pieces: int) -> bool:
	return actor.impact(actor.to_global(Vector3(x, 0, 0.4)), actor.to_global(Vector3(x, 0, -0.5)),
		0.72, pieces, -actor.global_basis.z * 12000.0)


func _wait(previous: Array = []) -> int:
	var staged := 0
	var deadline := Time.get_ticks_msec() + 10000
	while actor.is_busy() and Time.get_ticks_msec() < deadline:
		if pool.stats().staged > 0:
			staged += 1
			_check(actor.snapshot().is_empty() and pool.is_busy(), "Incomplete batch can be saved")
			if not previous.is_empty():
				_check(_visible() == previous, "Static geometry changed before the handoff")
			for body in pool.get_children():
				if body.volume and not pool.owns(body):
					_check(body.freeze and not body.visible and not body.collision_layer and not body.collision_mask,
						"Staged body is visible or collidable")
		await process_frame
	_check(not actor.is_busy() and not pool.is_busy(), "Handoff stalled")
	return staged


func _resolve(id: String) -> Dictionary:
	if id != "wall":
		return {}
	return {"volume": actor.volume, "materials": actor.material_for, "layer": actor.layer}


func _blocked(x: float) -> bool:
	var start := actor.to_global(Vector3(x, 0, 1.5))
	var end := actor.to_global(Vector3(x, 0, -1.5))
	var query := PhysicsRayQueryParameters3D.create(start, end, actor.layer)
	return not root.world_3d.direct_space_state.intersect_ray(query).is_empty()


func _shared_pool() -> void:
	var shared := Pool.new()
	shared.max_bodies = 6
	shared.spawns_per_frame = 1
	root.add_child(shared)
	var missed := Actor.new()
	missed.debris_pool = shared
	root.add_child(missed)
	var untouched := MeshInstance3D.new()
	untouched.mesh = source.mesh
	root.add_child(untouched)
	_check(missed.setup(untouched) and missed.impact(Vector3(100, 0, 0), Vector3(101, 0, 0), 0.5, 3),
		"Could not dispatch a first-hit miss")
	while missed.is_busy():
		await process_frame
	_check(not missed.is_eager() and shared.available_count() == 6, "First-hit miss retained priority or debris")
	missed.free()
	untouched.free()
	var walls: Array[Actor] = []
	for i in 2:
		var mesh := MeshInstance3D.new()
		mesh.mesh = source.mesh
		mesh.position.x = 15.0 + i * 10
		root.add_child(mesh)
		var wall := Actor.new()
		wall.threaded = false
		wall.support_faces = -1
		wall.debris_pool = shared
		wall.debris_source_id = str(i)
		wall.effect_budget_us = 0
		root.add_child(wall)
		walls.append(wall)
		_check(wall.setup(mesh) and wall.impact(mesh.position, mesh.position, 0.8, 3),
			"Could not stage parallel hits")
	_check(shared.available_count() == 0 and shared.active_count() == 0, "Batch reservation was lost")
	await process_frame
	walls[0].free()
	_check(shared.available_count() == 3, "Freeing an actor did not release its reservation")
	while walls[1].is_busy() or shared.is_busy():
		await process_frame
	_check(shared.active_count() == 3 and not shared.stats().evictions, "Shared handoff dropped a body")
	for record in shared.snapshot():
		_check(record.source_id == "1", "A cancelled actor leaked into the next batch")
	shared.clear()
	_check(shared.available_count() == 6, "Shared pool did not drain")


func _partition(limit: int, chips: int, generation := 0, distance := 0.0) -> Dictionary:
	var mesh := MeshInstance3D.new()
	mesh.mesh = source.mesh
	mesh.position = Vector3(30, 20, 0)
	root.add_child(mesh)
	var debris := Pool.new()
	root.add_child(debris)
	var wall := Actor.new()
	wall.pitch = .125
	wall.support_faces = -1
	var camera: Camera3D
	if distance > 0:
		camera = Camera3D.new()
		camera.position = mesh.position + Vector3.BACK * distance
		root.add_child(camera)
		camera.make_current()
		wall.surface_chips = true
	wall.direct_piece_limit = limit
	wall.effect_budget_us = 10000
	wall.dust_count = 0
	wall.chip_count = chips
	wall.debris_pool = debris
	wall.debris_source_id = "panel"
	root.add_child(wall)
	_check(wall.setup(mesh) and wall.collide(mesh.position + Vector3.BACK * .4,
		Vector3.FORWARD, 30000, 10, 1.4, 8, generation), "Partition hit refused")
	while wall.is_busy() or debris.is_busy():
		await process_frame
	var info := wall.stats()
	var count := debris.active_count()
	var saved := debris.snapshot()
	var pieces := []
	var samples := wall.solid_count()
	for member in debris.members():
		samples += member.volume.solid_count()
		pieces.append(member.volume.delta())
	_check(samples == wall.initial_solid_count and count == info.impact_pieces, "Partition lost solids")
	_check(count == saved.size(), "A visual chip entered the save")
	var emitters := wall.get_node_or_null("Impacts")
	var shown := 0
	var points := 0
	if emitters:
		for emitter in emitters.get_children():
			_check(emitter is CPUParticles3D and emitter.one_shot, "Chip acquired physics")
			shown += emitter.amount
			if emitter.emission_shape == CPUParticles3D.EMISSION_SHAPE_POINTS:
				points += emitter.emission_points.size()
	if camera:
		camera.free()
	_check(shown == info.visual_chips and (shown > 0) == (chips > 0), "Wrong chip budget")
	var result := {"count":count, "chips":shown, "pieces":pieces, "parent":wall.snapshot(), "points":points}
	debris.clear()
	var resolve := func(_id: String): return {"volume":wall.volume, "materials":wall.material_for, "layer":wall.layer}
	_check(debris.restore(saved, resolve) and debris.active_count() == count, "Split reload failed")
	for i in debris.active_count():
		_check(debris.members()[i].volume.delta() == pieces[i], "Reload changed an impact fragment")
	wall.free()
	debris.free()
	mesh.free()
	return result


func _split_debris() -> void:
	var baseline := await _partition(16, 12)
	var split := await _partition(5, 12)
	var silent := await _partition(5, 0)
	var secondary := await _partition(5, 12, 1)
	var close := await _partition(5, 12, 0, 5.)
	var far := await _partition(5, 12, 0, 80.)
	_check(close.points > 0 and close.points <= 12 and close.chips == split.chips, "Missing nearby face samples")
	_check(far.points == 0 and far.chips == 6, "Distant chips exceeded their budget")
	for trial in [close, far]:
		_check(trial.parent == split.parent and trial.pieces == split.pieces, "Camera changed fracture geometry")
	print("SURFACE ", close.points, " points, ", close.chips, " near and ", far.chips, " far chips")
	_check(baseline.count > 5 and split.count == 5 and split.chips > baseline.chips, "No physical reduction")
	_check(baseline.parent == split.parent, "The static opening changed")
	_check(split.parent == silent.parent and split.pieces == silent.pieces, "Rendering affected physics")
	_check(secondary.pieces == baseline.pieces and secondary.chips == baseline.chips, "Secondary cut capped")
	print("PARTITION ", baseline.count, " -> ", split.count, " bodies, ", baseline.chips, " -> ", split.chips, " local chips")


func _run() -> void:
	# The worker runs in real time. Fixed-step headless runs can advance
	# thousands of simulated frames during a single asynchronous bake.
	var deadline := Time.get_ticks_msec() + 50000
	process_frame.connect(func():
		if Time.get_ticks_msec() >= deadline:
			push_error("Impact check timed out waiting for workers")
			quit(2))
	var box := BoxMesh.new()
	box.size = Vector3(7, 3, 0.8)
	source.mesh = box
	source.rotation.y = 0.45
	source.scale = Vector3(1.2, 1.0, 1.0)
	source.position = Vector3(4, 2, -2)
	root.add_child(source)
	pool.spawns_per_frame = 1
	pool.max_bodies = 12
	pool.lifetime = 0.0
	root.add_child(pool)
	actor.pitch = 0.125
	actor.tiles_per_frame = 1
	actor.effect_budget_us = 0
	actor.support_faces = -1
	actor.debris_source_id = "wall"
	actor.failed.connect(func(reason: String): errors.append(reason))
	actor.fragments_ready.connect(_published)
	root.add_child(actor)
	_check(actor.setup(source) and not _strike(-1.7, 4), "An impact without a pool should be refused")
	actor.debris_pool = pool
	actor.material_id = 0
	_check(not _strike(0, 4), "Invalid material accepted")
	actor.material_id = 1
	actor.prepared.connect(func(): actor.switch_mode(1), CONNECT_ONE_SHOT)
	_check(not _strike(0, 17) and not _strike(NAN, 4), "Invalid impact accepted")
	var initial := _visible()
	_check(_strike(-1.7, 4) and not _strike(1.7, 5), "Overlapping impacts accepted")
	_check(await _wait(initial) >= 3, "First impact skipped its activation budget")
	_check(events == 1 and pool.active_count() == 4, "Expected four first-hit pieces")
	_check(actor.volume.get_mode() == 1, "The prepared callback lost the mode switch")
	_check(actor.switch_mode(0), "Could not switch to smooth")
	await _wait()
	var first := _visible()
	_check(_strike(1.7, 5), "Second impact refused")
	_check(await _wait(first) >= 4, "Repeat impact skipped its activation budget")
	_check(events == 2 and pool.active_count() == 9, "Second impact did not add five bodies")
	_check(errors.is_empty(), "Unexpected impact failure")
	var state := actor.snapshot()
	var saved := pool.snapshot()
	var malformed := saved.duplicate(true)
	malformed[0].impact_hull = "true"
	_check(not pool.restore(malformed, _resolve) and pool.active_count() == 9, "Invalid shape flag accepted")
	var published := _visible()
	_check(_strike(0, 5), "Failed to dispatch overflow test")
	await _wait()
	_check(errors.size() == 1 and actor.snapshot() == state and _visible() == published
		and pool.active_count() == 9 and not pool.stats().evictions, "Overflow must preserve the previous scene")
	pool.clear()
	_check(pool.restore(saved, _resolve) and pool.active_count() == 9, "Could not restore impact debris")
	var solids := actor.solid_count()
	for body in pool.get_children():
		if pool.owns(body):
			solids += body.volume.solid_count()
	_check(solids == actor.initial_solid_count, "Round trip lost material")
	for record in saved:
		record.erase("impact_hull")
	_check(pool.restore(saved, _resolve), "Could not read a legacy body record")
	for record in pool.snapshot():
		_check(not record.impact_hull, "Legacy bodies should use compound collision")
	pool.clear()
	await physics_frame
	await physics_frame
	_check(not _blocked(-1.7) and _blocked(0) and not _blocked(1.7), "Published holes or intact collider disagree")
	_check(_strike(0, 5), "Failed to dispatch cancellation test")
	while actor.is_busy() and pool.stats().staged == 0:
		await process_frame
	await process_frame
	pool.clear()
	await _wait()
	_check(errors.size() == 2 and actor.snapshot() == state and _visible() == published
		and pool.available_count() == pool.max_bodies, "Cancel failed to roll back the batch")
	_check(_blocked(0), "Cancelled hit removed static collision")
	_check(_strike(100, 4) and actor.switch_mode(1), "Could not queue a mode switch during a miss")
	await _wait()
	state = actor.snapshot()
	_check(events == 2 and errors.size() == 2 and actor.volume.get_mode() == 1
		and state.mode == RivenVolume.delta_mode(Marshalls.base64_to_raw(state.delta), false),
		"Grazing contact left the saved and visible modes inconsistent")
	actor.mode = 0
	_check(_strike(100, 5), "Could not dispatch a miss after changing mode")
	await _wait()
	_check(actor.volume.get_mode() == 0 and actor.snapshot().mode == 0, "Previous tiles survived mode switch")
	published = _visible()
	state = actor.snapshot()
	_check(actor.release_supports(), "Failed to dispatch support release")
	pool.free()
	while actor.is_busy():
		await process_frame
	_check(errors.size() == 3 and _visible() == published and actor.snapshot() == state,
		"Unloading the destination lost an ordinary detached piece")
	await _shared_pool()
	await _split_debris()
	if not failed:
		print("IMPACT PASS, repeat hits, overflow, replay, cancel, miss and shared reservations")
	quit(1 if failed else 0)
