extends SceneTree
## Release two adjacent sources on the same physics boundary, retaining their
## own samples, shape hits, mass properties and reversible rigid motion.
const Pool = preload("res://addons/rivenfjord/debris.gd")
const Body = preload("res://addons/rivenfjord/debris_body.gd")
const Assembly = preload("res://addons/rivenfjord/debris_assembly.gd")
const State = preload("res://addons/rivenfjord/debris_state.gd")

class Source extends Node3D:
	var layer := 8
	var material_id := 1
	var released := false
	var volume

	func material_for(_slot: int) -> Material:
		return null

	func release_only() -> bool:
		return released

var pool := Pool.new()
var sources := {}
var broken := false


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if not ok:
		broken = true
		push_error(label)
	else:
		print("PASS ", label)


func _source(id: String, size: Vector3, pos: Vector3, material: int) -> Source:
	var source := Source.new()
	source.material_id = material
	root.add_child(source)
	source.position = pos
	var mesh := BoxMesh.new()
	mesh.size = size
	source.volume = ClassDB.instantiate("RivenVolume")
	_check(source.volume.prepare(mesh, Vector3.ONE, 0.125, 1, false, false) and source.volume.poll() == 1,
		"prepare " + id)
	sources[id] = source
	pool.substrates[id] = material
	return source


func _resolve(id: String) -> Dictionary:
	var source: Source = sources.get(id)
	return {} if not source else {"volume": source.volume, "materials": source.material_for, "layer": source.layer}


func _stage(id: String):
	var source: Source = sources[id]
	return pool.stage([source.volume.fork_edit()], source, id, 0)


func _wait() -> void:
	while pool.is_busy():
		await process_frame


func _shape_count(body: RigidBody3D) -> int:
	var total := 0
	for owner in body.get_shape_owners():
		total += body.shape_owner_get_shape_count(owner)
	return total


func _heavy_field(source: Source):
	var field = source.volume.fork_edit()
	_check(field.edit(0, 0, Vector3.ZERO, Vector3.ONE * 1.15, Vector3.ZERO, 1, null) > 0
		and field.rebuild(false, -1, 0, 0, []) and field.poll() == 1, "bake heavy fragmented section")
	return field


func _check_reinstall(body: Body, field: RivenVolume, budget: int) -> void:
	var original := body._boxes.duplicate()
	var bias := pool.structural_bias
	var first := body.shape_owner_get_shape(body._owners[0], 0)
	# Force new allocations on a miss so the reuse check cannot pass
	# simply by returning the same BoxShape3D from the shared pool.
	body.install(field, field.solid_count(), budget, pool.density, {}, false, 0, bias)
	_check(body.shape_owner_get_shape(body._owners[0], 0) == first
		and body._boxes == original and _shape_count(body) == original.size(),
		"identical moving geometry keeps every shape in place")
	var smaller: Array = original.slice(0, original.size() - 1)
	var retained := body._prepare_boxes({"boxes": smaller}, body._box_bias)
	_check(retained == smaller.size() and _shape_count(body) == retained,
		"shorter geometry removes only the old tail")
	var longer := smaller.duplicate()
	longer.append(original.back())
	retained = body._prepare_boxes({"boxes": longer}, body._box_bias)
	_check(retained == smaller.size(), "longer geometry keeps the short prefix")
	for i in range(retained, longer.size()):
		body._install_box(longer[i], i, {}, body._box_bias)
	var changed := longer.duplicate()
	var middle := changed.size() / 2
	var box: AABB = changed[middle]
	box.position.x += 0.125
	changed[middle] = box
	retained = body._prepare_boxes({"boxes": changed}, body._box_bias)
	_check(retained == middle and _shape_count(body) == middle
		and body.shape_owner_get_shape(body._owners[0], 0) == first,
		"equal box count with one moved box keeps only the exact prefix")
	for i in range(retained, changed.size()):
		body._install_box(changed[i], i, {}, body._box_bias)
	_check(body.shape_owner_get_transform(body._owners[middle]).origin == box.get_center(),
		"replacement box is at the new centre")
	_check(body._prepare_boxes({"boxes": changed}, body._box_bias + 0.01) == 0
		and _shape_count(body) == 0, "a different solver bias invalidates every cached owner")
	body.install(field, field.solid_count(), budget, pool.density, {}, false, 0, bias)
	_check(_shape_count(body) == original.size(), "box geometry restored after a bias change")
	for i in original.size():
		var owner := body._owners[i]
		_check(body.shape_owner_get_shape_index(owner, 0) == i
			and body.shape_owner_get_shape(owner, 0).size == original[i].size
			and body.shape_owner_get_transform(owner).origin == original[i].get_center(),
			"reinstall preserves shape indices and dimensions")


func _check_staged_install() -> void:
	pool.max_bodies = 4
	pool.activation_budget_us = 1
	pool.spawns_per_frame = 1
	var heavy := _source("heavy", Vector3(6, 4, 4), Vector3(30, 20, 0), 0)
	var field = _heavy_field(heavy)
	var tiles: int = field.tiles_left()
	var batch = pool.stage([field], heavy, "heavy", 0)
	while not batch.installing and not batch.ready():
		await process_frame
	var partial: RigidBody3D = batch.installing
	_check(partial and not batch.ready() and partial.freeze and not partial.visible
		and not PhysicsServer3D.body_get_space(partial.get_rid()).is_valid()
		and pool.active_count() == 0 and pool.available_count() == 3,
		"partial member owns one hidden reservation outside physics space")
	if not partial:
		pool.cancel(batch)
		return
	while field.tiles_left() == tiles and not batch.ready():
		await process_frame
	_check(field.tiles_left() > 0 and field.tiles_left() < tiles and not pool.publish(batch),
		"tile upload spans frames and cannot publish partial geometry")
	pool.cancel(batch)
	_check(batch.cancelled and partial.volume == null and pool.available_count() == 4
		and PhysicsServer3D.body_get_space(partial.get_rid()) == root.world_3d.space,
		"cancel returns the partially installed body and its slot")
	field = _heavy_field(heavy)
	var expected: Dictionary = field.mass_boxes(pool.shape_budget, false, 0, pool.density,
		minf(0.08, field.actual_pitch() * 0.32))
	_check(expected.boxes.size() > 1, "heavy fixture needs multiple shapes")
	batch = pool.stage([field], heavy, "heavy", 0)
	while not batch.installing and not batch.ready():
		await process_frame
	var body: RigidBody3D = batch.installing
	_check(body == partial, "reuse the cancelled body for the next install")
	if not body:
		pool.cancel(batch)
		return
	while _shape_count(body) == 0 and not batch.ready():
		await process_frame
	_check(not batch.ready() and _shape_count(body) < expected.boxes.size()
		and not PhysicsServer3D.body_get_space(body.get_rid()).is_valid(),
		"multi-shape geometry remains unpublished while owners are installed")
	while not batch.ready():
		await process_frame
	_check(PhysicsServer3D.body_get_space(body.get_rid()) == root.world_3d.space
		and _shape_count(body) == expected.boxes.size() and field.tiles_left() == 0,
		"complete member reattaches with every tile and collider")
	var actual := []
	for owner in body.get_shape_owners():
		for i in body.shape_owner_get_shape_count(owner):
			var shape := body.shape_owner_get_shape(owner, i) as BoxShape3D
			var p := body.shape_owner_get_transform(owner).origin
			actual.append(AABB(p - shape.size * 0.5, shape.size))
	var exact: bool = actual.size() == expected.boxes.size()
	for i in mini(actual.size(), expected.boxes.size()):
		exact = exact and actual[i].is_equal_approx(expected.boxes[i])
	_check(exact and body.mass > 0.0, "time-sliced owners preserve the exact box layout")
	await physics_frame
	var ray := PhysicsRayQueryParameters3D.create(body.to_global(Vector3(2, 0, 4)),
		body.to_global(Vector3(2, 0, 0)), heavy.layer)
	_check(root.world_3d.direct_space_state.intersect_ray(ray).is_empty() and pool.publish(batch),
		"ready body stays noncolliding until publication")
	await physics_frame
	ray.from = body.to_global(Vector3(2, 0, 4))
	ray.to = body.to_global(Vector3(2, 0, 0))
	_check(pool.member_at_contact(root.world_3d.direct_space_state.intersect_ray(ray)) == body,
		"published body has a physical ray hit")
	_check(pool.snapshot()[0].delta == Marshalls.raw_to_base64(field.delta()), "staged archive preserves the exact volume")
	_check_reinstall(body, field, pool.shape_budget)
	pool.clear()
	batch = pool.stage([_heavy_field(heavy)], heavy, "heavy", 0)
	while not batch.installing and not batch.ready():
		await process_frame
	if batch.installing:
		batch.installing.free()
	_check(batch.cancelled and pool.available_count() == 4 and not pool.is_busy(),
		"freeing a partially installed member cancels its reservation")
	field = _heavy_field(heavy)
	batch = pool.stage([field], heavy, "heavy", 0)
	while not batch.installing and not batch.ready():
		await process_frame
	pool.clear()
	_check(batch.cancelled and pool.available_count() == 4 and not pool.is_busy(),
		"clear cancels a partially installed member")
	batch = pool.stage([_heavy_field(heavy)], heavy, "heavy", 0)
	while not batch.installing and not batch.ready():
		await process_frame
	root.remove_child(pool)
	pool.clear()
	root.add_child(pool)
	_check(batch.cancelled and pool.available_count() == 4 and not pool.is_busy(),
		"pool exit and reentry cancels partial preparation safely")


func _check_joint_failure() -> void:
	pool.max_bodies = 5
	var source := _source("beam", Vector3.ONE, Vector3(0, 40, 0), 2)
	var batches := []
	for i in 5:
		source.position.x = i
		var batch = _stage("beam")
		batch.jobs[0].joints = PackedInt32Array([i + 1] if i < 4 else [])
		batches.append(batch)
	var pieces: Array[Body] = []
	for batch in batches:
		while not batch.ready():
			await process_frame
		pieces.append(batch.bodies[0])
	_check(pool.publish_all(batches, [pieces]), "publish a chain at capacity")
	var host := pieces[0].assembly as Assembly
	var builtin := root.world_3d.direct_space_state.get_class() == "GodotPhysicsDirectSpaceState3D"
	_check(host.max_contacts_reported == (256 if builtin else 64),
		"multi-member host reserves contact reports for simultaneous bearings")
	host.linear_velocity = Vector3(0.1, -0.5, 0.3)
	host.angular_velocity = Vector3(0.1, 0.25, 0.5)
	await physics_frame
	var before: Array = JSON.parse_string(JSON.stringify(pool.snapshot(), "", true, true))
	var poses := []
	var velocities := []
	var spin := host.angular_velocity
	var initial := pool.stats()
	for part in pieces:
		poses.append(part.global_transform)
		velocities.append(pool.member_velocity(part))
	pool.queue_assembly_break(host, pieces[2])
	pool._physics_process(1.0 / 60)
	_check(pool.active_count() == 5 and pool.available_count() == 0 and pool.stats().assemblies == 2,
		"two subassemblies and a single free piece consume five slots")
	_check(pool.stats().retained_groups == initial.retained_groups + 2 and pool.stats().splits == initial.splits + 1,
		"one impact kept both undamaged pairs")
	_check(pieces[0].assembly == pieces[1].assembly and pieces[3].assembly == pieces[4].assembly
		and pieces[0].assembly != pieces[3].assembly and pieces[2].assembly == null,
		"losing the middle member preserves only the real connections")
	for i in 5:
		var body := pieces[i]
		_check(poses[i].is_equal_approx(body.global_transform)
			and velocities[i].distance_to(pool.member_velocity(body)) < 0.0001
			and spin.distance_to(pool.physical_body(body).angular_velocity) < 0.0001
			and body.volume.solid_count() == source.volume.solid_count(),
			"split retains each mass, pose and velocity at its own centre")
		_check(body.freeze == (i != 2) and (i == 2 or body.collision_layer == 0),
			"exactly one live collision owner per piece")
	var after: Array = JSON.parse_string(JSON.stringify(pool.snapshot(), "", true, true))
	_check(State.valid_groups(after), "joint remap survives JSON")
	for bad in [[0], [1, 1], [1.5], [5], []]:
		var damaged := before.duplicate(true)
		damaged[0].joints = bad
		_check(not pool.restore(damaged, _resolve) and pool.stats().assemblies == 2,
			"reject malformed or disconnected graph before clearing the live pool")
	var repeated := before.duplicate(true)
	repeated[2].joint_slot = 0
	_check(not State.valid_groups(repeated), "duplicate local slot rejected")
	await physics_frame
	for piece in pieces:
		var ray := PhysicsRayQueryParameters3D.create(piece.to_global(Vector3(0, 0, 2)),
			piece.global_position, 8)
		_check(pool.member_at_contact(root.world_3d.direct_space_state.intersect_ray(ray)) == piece,
			"post-split collision identifies the correct island even with repeated source IDs")
	pool.clear()
	_check(not pool.stage_restore(repeated, _resolve) and pool.available_count() == 5,
		"reject malformed staged restore before reserving")
	var queued := pool.stage_restore(before, _resolve)
	_check(queued != null, "stage a chain with repeated source IDs")
	if not queued:
		return
	while not queued.ready():
		await process_frame
	_check(pool.publish(queued), "publish a restored chain")
	var chain := pool.members()
	var middle := chain[2]
	pool.queue_assembly_break(middle.assembly, chain[0])
	pool.queue_assembly_break(middle.assembly, chain[4])
	pool._physics_process(1.0 / 60)
	_check(middle.assembly and middle.assembly.members.size() == 3 and not chain[0].freeze
		and not chain[4].freeze, "simultaneous end impacts leave one connected middle section")
	pool.clear()
	after.reverse()
	_check(pool.restore(after, _resolve) and pool.stats().assemblies == 2, "reload does not weld severed bonds")
	var restored := pool.members()
	_check(restored[0].assembly == restored[1].assembly and restored[3].assembly == restored[4].assembly,
		"member order on disk does not affect links")
	pool.queue_assembly_break(restored[0].assembly, restored[0])
	pool._physics_process(1.0 / 60)
	_check(pool.stats().assemblies == 1 and not restored[0].freeze and not restored[1].freeze,
		"a later impact breaks a surviving connection")
	pool.clear()
	_check(pool.restore(before, _resolve), "reload for a real moving edit")
	await physics_frame
	var tip := pool.members()[0]
	var query := PhysicsRayQueryParameters3D.create(tip.to_global(Vector3(0, 0, 2)), tip.global_position, 8)
	var hit := root.world_3d.direct_space_state.intersect_ray(query)
	_check(pool.sculpt(hit, 0.25, false), "edit an end member on a full pool")
	await _wait()
	_check(not tip.assembly and pool.stats().assemblies == 1 and pool.active_count() == 5
		and pool.members()[1].assembly.members.size() == 4, "moving edit keeps the other four linked")
	pool.clear()
	for item in before:
		item.erase("joints")
		item.erase("joint_slot")
	_check(pool.restore(before, _resolve), "restore a legacy assembly without joint metadata")
	var legacy := pool.members()[2]
	pool.queue_assembly_break(legacy.assembly, legacy)
	pool._physics_process(1.0 / 60)
	_check(pool.stats().assemblies == 0 and pool.active_count() == 5, "legacy groups still break as a whole")
	pool.clear()


func _check_priority() -> void:
	pool.max_bodies = 4
	sources.b.released = true
	var ordinary_a = _stage("a")
	var priority_a = _stage("b")
	var ordinary_b = _stage("a")
	var priority_b = _stage("b")
	_check(priority_a.priority and not ordinary_a.priority and pool._next_batch() == priority_a
		and pool._next_batch() == priority_a and pool._next_batch() == priority_a
		and pool._next_batch() == ordinary_a, "release priority is FIFO and an ordinary batch gets the fourth turn")
	pool.cancel(priority_a)
	_check(pool._next_batch() == priority_b, "next release follows priority FIFO")
	pool.cancel(priority_b)
	_check(pool._next_batch() == ordinary_a, "older ordinary batch remains first")
	pool.cancel(ordinary_a)
	_check(pool._next_batch() == ordinary_b, "next ordinary batch follows FIFO")
	pool.cancel(ordinary_b)
	sources.b.released = false
	pool.clear()


# Start just inside a one-sided terrain triangle, as can happen under
# solver compression. A ray from the previous point alone misses it.
func _check_ground_segment() -> void:
	var floor_node := StaticBody3D.new()
	floor_node.collision_layer = 16
	var collider := CollisionShape3D.new()
	var surface := ConcavePolygonShape3D.new()
	surface.set_faces(PackedVector3Array([Vector3(-10, 0, -10), Vector3(10, 0, -10), Vector3(0, 0, 10)]))
	collider.shape = surface
	floor_node.add_child(collider)
	root.add_child(floor_node)
	var piece := Body.new()
	piece.freeze = false
	piece.gravity_scale = 0.0
	piece.position = Vector3(0, -0.006, 0)
	root.add_child(piece)
	await physics_frame
	await physics_frame
	var state := PhysicsServer3D.body_get_direct_state(piece.get_rid())
	_check(state != null, "direct state for a terrain crossing")
	if state:
		piece._terrain_sweep = PhysicsRayQueryParameters3D.create(Vector3.ZERO, Vector3.ZERO, 16)
		piece._terrain_sweep.hit_back_faces = false
		piece._last_center = Vector3(0, -0.003, 0)
		state.linear_velocity = Vector3(1, -0.2, 0)
		piece._sweep_ground(state)
		_check(state.transform.origin.y > 0.0 and state.transform.origin.y <= 0.006,
			"shallow compression cannot cross the one-sided surface")
		_check(state.linear_velocity.is_equal_approx(Vector3.RIGHT), "ground correction preserves sliding without a bounce")
		# A mostly horizontal slide gains too little height by extending
		# the segment backwards along its velocity alone.
		state.transform = Transform3D(Basis.IDENTITY, Vector3(0.08, -0.0035, 0))
		state.linear_velocity = Vector3(4.8, -0.03, 0)
		piece._last_center = Vector3(0, -0.003, 0)
		piece._sweep_ground(state)
		_check(state.transform.origin.y > 0.0 and state.transform.origin.y < 0.002
			and state.linear_velocity.is_equal_approx(Vector3(4.8, 0, 0)),
			"catch grazing compression while retaining tangential speed")
		state.transform = Transform3D(Basis.IDENTITY, Vector3(0.08, -0.0025, 0))
		state.linear_velocity = Vector3(4.8, 0.03, 0)
		piece._last_center = Vector3(0, -0.003, 0)
		piece._sweep_ground(state)
		_check(state.transform.origin.y < 0.0 and state.linear_velocity.y > 0.0,
			"do not push a piece already moving out of the surface")
		var beyond := Transform3D(Basis.IDENTITY, Vector3(20, -0.006, 0))
		state.transform = beyond
		state.linear_velocity = Vector3.DOWN
		piece._last_center = Vector3(20, 0.003, 0)
		piece._sweep_ground(state)
		_check(state.transform == beyond and state.linear_velocity == Vector3.DOWN,
			"the crossing guard leaves genuine openings free")
	piece.free()
	floor_node.free()


func _run() -> void:
	# A fixed-FPS headless run can advance hundreds of frames while a
	# background bake is still running. Bound the wait by real time.
	var deadline := Time.get_ticks_msec() + 15000
	process_frame.connect(func():
		if Time.get_ticks_msec() >= deadline:
			push_error("Assembly check exceeded 15 seconds")
			quit(2)
	)
	var stave := AABB(Vector3(-0.25, -2, 0.5), Vector3(0.5, 4, 0.5))
	var corners := PackedVector3Array()
	for i in 8:
		corners.append(stave.get_endpoint(7 - i))
	_check(Body._exact_source_box(corners) == stave, "exact off-centre timber box")
	corners[0] += Vector3(0.001, 0, 0)
	_check(not Body._exact_source_box(corners).has_volume(), "retain the hull for a skewed corner")
	corners[0] = corners[1]
	_check(not Body._exact_source_box(corners).has_volume(), "retain the hull for a missing corner")
	Engine.physics_ticks_per_second = 60
	await _check_ground_segment()
	root.add_child(pool)
	pool.max_bodies = 2
	pool.structural_bias = 0.05
	var a := _source("a", Vector3(1, 2, 1), Vector3(0, 8, 0), 1)
	var b := _source("b", Vector3(2, 1, 1), Vector3(1.5, 8.5, 0), 2)
	var first = _stage("a")
	var second = _stage("b")
	if not first or not second:
		_check(false, "stage both bodies")
		quit(1)
		return
	while not first.ready() or not second.ready():
		await process_frame
	await physics_frame
	var members := [first.bodies[0], second.bodies[0]]
	var part: RigidBody3D = members[0]
	var shape := part.shape_owner_get_shape(part.get_shape_owners()[0], 0)
	var native_boxes := root.world_3d.direct_space_state.get_class() == "GodotPhysicsDirectSpaceState3D"
	_check((shape is BoxShape3D if native_boxes else shape is ConvexPolygonShape3D),
		"rectangular contacts use the tested backend shape")
	_check(pool.can_publish_all([first, second]) and not pool.can_publish_all([first, first]), "validate atomic batch")
	_check(not pool.publish_all([first, second], [[members[0], members[0]]]) and pool.active_count() == 0,
		"reject invalid group without publishing")
	first.jobs[0].linear = Vector3(1, 0, 0)
	second.jobs[0].linear = Vector3(0, 0, 1)
	var expected_momentum: Vector3 = members[0].mass * first.jobs[0].linear + members[1].mass * second.jobs[0].linear
	pool.spawns_per_frame = 1
	_check(pool.prepare_groups([first, second], [members]) == 0, "prepare incrementally")
	var prepared_host := pool.physical_body(members[0]) as Assembly
	_check(prepared_host and prepared_host.freeze and prepared_host.collision_layer == 0 and not prepared_host.visible
		and not members[0].is_visible_in_tree() and pool.active_count() == 0 and pool.available_count() == 0,
		"staged host is invisible, noncolliding and still reserved")
	pool.discard_groups()
	_check(first.ready() and second.ready() and members[0].get_parent() == pool and not members[0].visible
		and members[0].global_position == a.position, "discard leaves reusable staged batches")
	_check(pool.prepare_groups([first, second], [members]) == 0, "restart compound preparation")
	prepared_host = pool.physical_body(members[0]) as Assembly
	await process_frame
	_check(pool.prepare_groups([first, second], [members]) == 1, "finish compound preparation")
	await physics_frame
	var staged_hit := root.world_3d.direct_space_state.intersect_ray(PhysicsRayQueryParameters3D.create(
		members[0].to_global(Vector3(0, 0, 3)), members[0].to_global(Vector3.ZERO), 8))
	_check(staged_hit.is_empty(), "prepared compound has no physical ray hit")
	_check(pool.publish_all([first, second], [members]), "publish connected group")
	_check(pool.members().size() == 2 and pool.available_count() == 0, "each source consumes one slot")
	var one: RigidBody3D = members[0]
	var two: RigidBody3D = members[1]
	var host := pool.physical_body(one) as Assembly
	if not host:
		quit(1)
		return
	_check(host == prepared_host, "commit activates cached host")
	_check(pool.physical_body(two) == host and pool.source_ids(host).size() == 2, "one physical host")
	_check(is_equal_approx(host.mass, one.mass + two.mass), "aggregate sample mass")
	_check((host.linear_velocity * host.mass).is_equal_approx(expected_momentum), "aggregate linear momentum")
	var center := (one.mass * one.to_global(one.center_of_mass) + two.mass * two.to_global(two.center_of_mass)) / host.mass
	_check(host.to_global(host.center_of_mass).distance_to(center) < 0.0001, "aggregate center of mass")
	var world_moment := Assembly.tensor(members, center)
	var local_moment := host.global_basis.transposed() * world_moment * host.global_basis
	_check(absf(local_moment.x.y) / host.inertia.length() < 0.0001 and absf(local_moment.x.z) / host.inertia.length() < 0.0001
		and absf(local_moment.y.z) / host.inertia.length() < 0.0001, "inertia uses principal axes")
	var offset := one.global_transform.affine_inverse() * two.global_transform
	var pose := host.global_transform
	host.linear_velocity = Vector3(0.5, 0.2, 0.1)
	host.angular_velocity = Vector3(0.2, 0.3, 0.4)
	for i in 12:
		await physics_frame
	_check(host.global_position.distance_to(pose.origin) > 0.03 and one.global_position.distance_to(a.position) > 0.03,
		"real dynamic motion follows the host")
	_check(offset.is_equal_approx(one.global_transform.affine_inverse() * two.global_transform), "source joint stays rigid")
	var saved: Array = JSON.parse_string(JSON.stringify(pool.snapshot(), "", true, true))
	_check(saved.size() == 2 and saved[0].assembly == saved[1].assembly and State.valid_record(saved[0]), "save per-source group")
	pool.clear()
	_check(pool.active_count() == 0 and pool.stats().assemblies == 0, "retire compound")
	var restored = pool.stage_restore(saved, _resolve)
	if not restored:
		_check(false, "stage compound restore")
		quit(1)
		return
	while not restored.ready():
		await process_frame
	await physics_frame
	_check(pool.publish(restored), "publish staged compound restore")
	one = pool.members()[0]
	two = pool.members()[1]
	host = pool.physical_body(one) as Assembly
	if not host:
		quit(1)
		return
	_check(pool.physical_body(two) == host and offset.is_equal_approx(one.global_transform.affine_inverse() * two.global_transform),
		"restore connected poses")
	await physics_frame
	var hit := root.world_3d.direct_space_state.intersect_ray(PhysicsRayQueryParameters3D.create(
		two.to_global(Vector3(0, 0, 3)), two.to_global(Vector3.ZERO), 8))
	_check(pool.member_at_contact(hit) == two, "ray identifies actual member")
	_check(pool.member_at_contact({"collider": host, "shape": 65535}) == null, "reject invalid shape index")
	var pose_a := one.global_transform
	var pose_b := two.global_transform
	var v_a := pool.member_velocity(one)
	var v_b := pool.member_velocity(two)
	var w := host.angular_velocity
	pool._separate(host)
	_check(one.global_transform.is_equal_approx(pose_a) and two.global_transform.is_equal_approx(pose_b), "release preserves poses")
	_check(one.linear_velocity.is_equal_approx(v_a) and two.linear_velocity.is_equal_approx(v_b)
		and one.angular_velocity.is_equal_approx(w) and two.angular_velocity.is_equal_approx(w), "release preserves rigid velocity field")
	_check(one.volume.solid_count() == a.volume.solid_count() and two.volume.solid_count() == b.volume.solid_count(), "source samples unchanged")
	pool.clear()
	_check(pool.restore(saved, _resolve), "restore for member edit")
	one = pool.members()[0]
	two = pool.members()[1]
	await physics_frame
	hit = root.world_3d.direct_space_state.intersect_ray(PhysicsRayQueryParameters3D.create(
		two.to_global(Vector3(0, 0, 3)), two.to_global(Vector3.ZERO), 8))
	_check(pool.member_at_contact(hit) == two and pool.sculpt(hit, 0.3, false), "edit a compound member by its collision shape")
	await _wait()
	_check(pool.stats().assemblies == 0 and pool.active_count() == 2, "committed edit releases rigid connection")
	_check(one.volume.solid_count() == a.volume.solid_count() and two.volume.solid_count() < b.volume.solid_count(), "only struck source edited")
	pool.clear()
	_check(pool.restore(saved, _resolve), "restore for external member removal")
	one = pool.members()[0]
	two = pool.members()[1]
	one.free()
	_check(pool.active_count() == 1 and pool.stats().assemblies == 0 and not two.freeze, "freeing one member releases the other")
	pool.clear()
	_check(pool.restore(saved, _resolve), "restore for external host removal")
	host = pool.physical_body(pool.members()[0]) as Assembly
	host.free()
	_check(pool.active_count() == 0 and pool.stats().assemblies == 0 and pool.available_count() == 2, "freeing host returns every member slot")
	_check(pool.restore(saved, _resolve), "restore for real impact")
	one = pool.members()[0]
	host = pool.physical_body(one) as Assembly
	host.linear_velocity = Vector3.DOWN * 10
	host.angular_velocity = Vector3.ZERO
	var floor_body := StaticBody3D.new()
	floor_body.position.y = -0.5
	var box := BoxShape3D.new()
	box.size = Vector3(30, 1, 30)
	var collider := CollisionShape3D.new()
	collider.shape = box
	floor_body.add_child(collider)
	root.add_child(floor_body)
	print("Backend ", root.world_3d.direct_space_state.get_class())
	for i in 90:
		await physics_frame
		if pool.stats().assemblies == 0:
			break
	_check(pool.stats().assemblies == 0 and pool.active_count() == 2, "strong physical impact parts the connection")
	pool.clear()
	first = _stage("a")
	second = _stage("b")
	while not first.ready() or not second.ready():
		await process_frame
	members = [first.bodies[0], second.bodies[0]]
	_check(pool.prepare_groups([first, second], [members]) == 0, "prepare for external cancellation")
	members[0].free()
	_check(first.cancelled and second.ready() and members[1].get_parent() == pool and not members[1].visible,
		"freeing staged member rolls back group without cancelling unrelated batch")
	pool.cancel(second)
	_check(pool.available_count() == 2 and not pool.is_busy(), "all staged reservations released")
	_check_priority()
	await _check_staged_install()
	await _check_joint_failure()
	print("ASSEMBLY ", "FAIL" if broken else "PASS")
	quit(int(broken))
