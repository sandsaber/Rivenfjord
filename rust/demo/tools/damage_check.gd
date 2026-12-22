extends SceneTree
## Drop a real detached block onto a separate actor. No injected contacts.
const Actor = preload("res://addons/rivenfjord/fracture.gd")
const Pool = preload("res://addons/rivenfjord/debris.gd")
var pool := Pool.new()
var failed := false
var events := 0


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		failed = true
		push_error(label)


func _wall(id: String, size: Vector3, pos: Vector3, material: int) -> Actor:
	var mesh := BoxMesh.new()
	mesh.size = size
	var source := MeshInstance3D.new()
	source.mesh = mesh
	source.position = pos
	root.add_child(source)
	var wall := Actor.new()
	wall.pitch = 0.125
	wall.debris_pool = pool
	wall.debris_source_id = id
	wall.structural_material = material
	wall.effect_budget_us = 0
	wall.failed.connect(func(reason: String): _check(false, reason))
	root.add_child(wall)
	_check(wall.setup(source), "Setup failed")
	return wall


func _hit(source: String, target: String, generation: int) -> void:
	events += 1
	_check(source == "block" and target == "slab" and generation == 1, "Unexpected chain")


func _idle(wall: Actor) -> void:
	while wall.is_busy() or pool.is_busy():
		await process_frame


func _check_energy(parts: Array) -> void:
	var kinetic := 0.0
	for body in pool.get_children():
		if pool.owns(body) and body.volume in parts:
			var spin: Vector3 = body.global_basis.transposed() * body.angular_velocity
			kinetic += 0.5 * (body.mass * body.linear_velocity.length_squared() + body.inertia.dot(spin * spin))
	_check(kinetic > 0 and kinetic <= 6000.1, "Chip motion exceeded the incident energy")


func _run() -> void:
	create_timer(35.0).timeout.connect(func(): quit(2))
	pool.chain_depth = 1
	pool.control_contacts = "--control-contacts" in OS.get_cmdline_user_args()
	pool.filter_chips = "--filter-chips" in OS.get_cmdline_user_args()
	pool.spawns_per_frame = 1
	pool.secondary_hit.connect(_hit)
	root.add_child(pool)
	var floor_actor := _wall("slab", Vector3(6, 0.5, 6), Vector3.ZERO, 3)
	var block := _wall("block", Vector3.ONE, Vector3(0, 6, 0), 1)
	_check(not floor_actor.collide(Vector3.ZERO, Vector3.DOWN, 10, 0.5, 1.0)
		and floor_actor.volume == null, "A weak contact started a bake")
	_check(block.release_supports(), "Block release failed")
	await _idle(block)
	var airborne: Dictionary = pool.snapshot()[0]
	for i in 145:
		await physics_frame
		if events:
			break
	await _idle(floor_actor)
	_check(events == 1 and floor_actor.solid_count() > 0
		and floor_actor.solid_count() < floor_actor.initial_solid_count, "Falling block missed the slab")
	var count := floor_actor.solid_count()
	var chips := 0
	for body in pool.get_children():
		if not pool.owns(body):
			continue
		if body.source_id == "slab":
			count += body.volume.solid_count()
			chips += 1
			_check(body.generation == 1 and not body.max_contacts_reported, "Secondary limit lost")
		else:
			_check(body.spent, "Resting block can strike twice")
	_check(chips > 0 and count == floor_actor.initial_solid_count, "Secondary hit lost material")
	for i in 30:
		await physics_frame
	_check(events == 1, "Repeated contact")
	print("SECONDARY ", events, " hits, ", chips, " chips, ", count, " samples")
	pool.clear()
	# The first body would land within one tick if it were activated while
	# subsequent bodies were still loading. Check a spent copy as well.
	var target := _wall("slab", Vector3(6, 0.5, 6), Vector3(30, 0, 0), 3)
	var resolver := func(_id: String):
		return {"volume": block.volume, "layer": block.layer, "materials": block.material_for}
	airborne.pose[9] = 30.0
	airborne.pose[10] = 0.84
	airborne.linear = [0.0, -11.0, 0.0]
	airborne.sleeping = false
	var invalid := airborne.duplicate(true)
	invalid.generation = 1.5
	_check(not pool.restore([invalid], resolver), "Invalid contact generation accepted")
	for used in [true, false]:
		airborne.spent = used
		var records := [airborne]
		for i in 4:
			var extra := airborne.duplicate(true)
			extra.pose[9] += (i + 1) * 10
			records.append(extra)
		var batch := pool.stage_restore(records, resolver)
		while not batch.ready() and not batch.cancelled:
			await physics_frame
			_check(not pool.active_count(), "Partial restore activated debris")
		_check(pool.publish(batch), "Could not publish restored batch")
		for i in 15:
			await physics_frame
		await _idle(target)
		_check(events == (1 if used else 2), "Restored contact was skipped or repeated")
		pool.clear()
	var panel := _wall("panel", Vector3(3, 3, 0.5), Vector3(45, 0, 0), 1)
	panel.fragments_ready.connect(_check_energy)
	panel.material_id = 6
	_check(not panel.collide(panel.position, Vector3.FORWARD, 100, 1, 0.5),
		"Selecting glass changed the stone substrate")
	_check(panel.collide(panel.to_global(Vector3(0, 0, 0.25)), Vector3.FORWARD, 12000, 1, 0.5),
		"Failed to dispatch a slow heavy contact")
	await _idle(panel)
	_check(pool.active_count() > 0, "Slow heavy contact did not reach stone")
	pool.clear()
	var post := _wall("post", Vector3(2, 4, 1), Vector3(12, 0, 0), 1)
	_check(post.stroke(0, Vector3(12.125, 0, 0), Vector3(1.0, 0.2, 1), 1), "Neck cut failed")
	await _idle(post)
	var before := post.solid_count()
	_check(post.load_ratio() < 1 and post.load_ratio(30000) > 1, "Incorrect load ratio")
	_check(post.crush_overload(30000), "Overload request failed")
	await _idle(post)
	var total := post.solid_count()
	for body in pool.get_children():
		if pool.owns(body):
			total += body.volume.solid_count()
	_check(total == before and post.solid_count() < before and pool.active_count() > 1, "Lost top or crushed layer")
	if not failed:
		print("DAMAGE PASS ", root.world_3d.direct_space_state.get_class())
	quit(int(failed))
